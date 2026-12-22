//! Open, save and folder dialogs with iOS's own document picker, for `Services`' file pickers.
//!
//! - Open works in place: the app reads and saves the picked file itself, in iCloud Drive or
//!   another app's folder too. The system grants each picked file to this run of the app; a bookmark
//!   of it brings the grant back in the next ones (`solidcraft_bookmarks`), for the recent designs and
//!   linked files.
//! - A file in iCloud Drive or another cloud folder may not be on the iPad yet: the answer waits until
//!   it is, and a notice says so when that takes long.
//! - iOS has no dialog that only names a new file: its export dialog places a file that exists. So
//!   a save hands it an empty file of the right name, and the app then writes the real one there.

#![allow(unsafe_code)] // UIKit's delegate protocol has no safe API.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSString, NSURL};
use objc2_ui_kit::{
    UIAdaptivePresentationControllerDelegate, UIAlertAction, UIAlertActionStyle, UIAlertController, UIAlertControllerStyle, UIApplication,
    UIDocumentPickerDelegate, UIDocumentPickerViewController, UIPresentationController, UIViewController,
};
use objc2_uniform_type_identifiers::{UTTypeFolder, UTTypeItem};
use solidcraft_bookmarks::Fetch;
use solidcraft_ui_egui::tr;

/// A dialog's answer: the picked paths, none when it was cancelled.
#[derive(Default)]
struct Answer {
    paths: Option<Vec<String>>,
    waker: Option<Waker>,
}

type SharedAnswer = Rc<RefCell<Answer>>;

fn give(answer: &SharedAnswer, paths: Vec<String>) {
    let waker = {
        let mut answer = answer.borrow_mut();
        answer.paths = Some(paths);
        answer.waker.take()
    };
    if let Some(waker) = waker {
        waker.wake();
    }
}

/// Take the grant that comes with a picked address, for the next runs too, and answer with its path.
fn granted_path(url: Retained<NSURL>) -> Option<String> {
    let path = solidcraft_bookmarks::granted(url)?;
    solidcraft_bookmarks::remember(&path);
    Some(path.to_string_lossy().into_owned())
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and the class has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PencilCADPickerDelegate"]
    #[ivars = SharedAnswer]
    struct PickerDelegate;

    // SAFETY: NSObjectProtocol has no requirements.
    unsafe impl NSObjectProtocol for PickerDelegate {}

    // SAFETY: the signatures are the protocol's.
    unsafe impl UIDocumentPickerDelegate for PickerDelegate {
        #[unsafe(method(documentPicker:didPickDocumentsAtURLs:))]
        fn picked(&self, _picker: &UIDocumentPickerViewController, urls: &NSArray<NSURL>) {
            give(self.ivars(), urls.iter().filter_map(granted_path).collect());
        }

        #[unsafe(method(documentPickerWasCancelled:))]
        fn cancelled(&self, _picker: &UIDocumentPickerViewController) {
            self.closed();
        }
    }

    // SAFETY: as above.
    unsafe impl UIAdaptivePresentationControllerDelegate for PickerDelegate {
        /// The person swept the dialog off the screen: the picker itself need not say so
        /// (https://developer.apple.com/forums/thread/705166).
        #[unsafe(method(presentationControllerDidDismiss:))]
        fn swept_away(&self, _dialog: &UIPresentationController) {
            self.closed();
        }
    }
);

impl PickerDelegate {
    fn new(mtm: MainThreadMarker, answer: SharedAnswer) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(answer);
        // SAFETY: NSObject's `init` has this signature.
        unsafe { msg_send![super(this), init] }
    }

    /// Without a file, unless one was picked just before.
    fn closed(&self) {
        if self.ivars().borrow().paths.is_none() {
            give(self.ivars(), Vec::new());
        }
    }
}

/// How long a dialog that is not on the screen may take to come there, or to answer.
const LATE: Duration = Duration::from_secs(10);

/// A file dialog. The picker keeps only a weak reference to its delegate, so it lives here.
struct Picking {
    answer: SharedAnswer,
    dialog: Option<(Retained<UIDocumentPickerViewController>, Retained<PickerDelegate>)>,
    /// Whether it was put on the screen.
    shown: bool,
    /// Since when it has been off the screen.
    away: Option<Instant>,
}

impl Future for Picking {
    type Output = Vec<String>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        {
            let mut answer = self.answer.borrow_mut();
            if let Some(paths) = answer.paths.take() {
                return Poll::Ready(paths);
            }
            answer.waker = Some(cx.waker().clone());
        }
        // Asked again every 50 ms (`file_picker`), so it opens once the dialog before it has gone.
        if !self.shown
            && let Some((picker, _)) = &self.dialog
            && let Some(over) = MainThreadMarker::new().and_then(free)
        {
            over.presentViewController_animated_completion(picker, true, None);
            self.shown = true;
        }
        // The app takes no touch until it has an answer, so it must not wait for a dialog that iOS
        // never showed or closed without a word.
        if self.dialog.as_ref().is_some_and(|(picker, _)| picker.presentingViewController().is_some()) {
            self.away = None;
        } else if self.away.get_or_insert_with(Instant::now).elapsed() > LATE {
            log::warn!("the file dialog went away without an answer");
            return Poll::Ready(Vec::new());
        }
        Poll::Pending
    }
}

/// A dialog with the picker `make` builds.
fn show(make: impl FnOnce(MainThreadMarker) -> Retained<UIDocumentPickerViewController>) -> Picking {
    let answer = SharedAnswer::default();
    let dialog = MainThreadMarker::new().map(|mtm| {
        let picker = make(mtm);
        let delegate = PickerDelegate::new(mtm, answer.clone());
        picker.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        if let Some(dialog) = picker.presentationController() {
            // SAFETY: a weak reference, to a delegate with the methods UIKit asks it for.
            unsafe { dialog.setDelegate(Some(ProtocolObject::from_ref(&*delegate))) };
        }
        picker.setShouldShowFileExtensions(true);
        (picker, delegate)
    });
    Picking { answer, dialog, shown: false, away: None }
}

/// The controller of the app's one window.
pub fn root(mtm: MainThreadMarker) -> Option<Retained<UIViewController>> {
    #[allow(deprecated)]
    let window = UIApplication::sharedApplication(mtm).keyWindow()?;
    window.rootViewController()
}

/// The same, once nothing is shown over it. iOS drops a dialog that is shown while another closes.
fn free(mtm: MainThreadMarker) -> Option<Retained<UIViewController>> {
    root(mtm).filter(|root| root.presentedViewController().is_none())
}

/// Ask for files to open, several when `many`. Every kind of file can be picked: iOS knows few of
/// the CAD formats by name, and a type it can't match would leave the file greyed out. The app says
/// so when it can't read one.
pub fn open(many: bool) -> impl Future<Output = Vec<String>> {
    let picking = show(|mtm| {
        // SAFETY: a constant of the framework the app links.
        let types = NSArray::from_slice(&[unsafe { UTTypeItem }]);
        let picker = UIDocumentPickerViewController::initForOpeningContentTypes(UIDocumentPickerViewController::alloc(mtm), &types);
        picker.setAllowsMultipleSelection(many);
        picker
    });
    async move { here(picking.await).await }
}

/// How long the picked files may take to come before a notice says that the app waits for them.
const SOON: Duration = Duration::from_millis(700);

/// `files`, once they are on this device; none when the person stops waiting. One that can't come (no
/// network, say) is answered too: the app says why when it reads it.
async fn here(files: Vec<String>) -> Vec<String> {
    if files.is_empty() {
        return files;
    }
    let fetch = Arc::new(Fetch::default());
    let came = Arc::new(Mutex::new((false, None::<Waker>)));
    let (waiting, done, paths) = (fetch.clone(), came.clone(), files.clone());
    let thread = std::thread::Builder::new().name("fetch".into()).spawn(move || {
        for path in &paths {
            waiting.wait_for(Path::new(path));
        }
        let mut done = done.lock().unwrap_or_else(PoisonError::into_inner);
        done.0 = true;
        if let Some(waker) = done.1.take() {
            waker.wake();
        }
    });
    if thread.is_err() {
        return files;
    }
    let began = Instant::now();
    let mut notice = None::<Notice>;
    std::future::poll_fn(|cx| {
        let mut came = came.lock().unwrap_or_else(PoisonError::into_inner);
        if notice.as_ref().map_or(came.0, |notice| notice.stopped() || came.0 && notice.open()) {
            return Poll::Ready(());
        }
        // The app asks again every 50 ms while a dialog is open.
        came.1 = Some(cx.waker().clone());
        if notice.is_none() && began.elapsed() > SOON {
            notice = Notice::show(&files, &fetch);
        }
        Poll::Pending
    })
    .await;
    match notice {
        Some(notice) if notice.stopped() => Vec::new(),
        Some(notice) => {
            notice.close();
            files
        }
        None => files,
    }
}

/// Says that the app waits for a file, and lets the person stop.
struct Notice {
    alert: Retained<UIAlertController>,
    stopped: Rc<Cell<bool>>,
}

impl Notice {
    /// None while the file dialog is still closing.
    fn show(files: &[String], fetch: &Arc<Fetch>) -> Option<Self> {
        let mtm = MainThreadMarker::new()?;
        let over = free(mtm)?;
        let name = files.iter().filter_map(|f| Path::new(f).file_name()).map(|n| n.to_string_lossy()).collect::<Vec<_>>().join(", ");
        let (title, name) = (NSString::from_str(tr!("file_load.reading")), NSString::from_str(&name));
        let alert = UIAlertController::alertControllerWithTitle_message_preferredStyle(Some(&title), Some(&name), UIAlertControllerStyle::Alert, mtm);
        let stopped = Rc::new(Cell::new(false));
        let (stop, fetch) = (stopped.clone(), fetch.clone());
        let handler = RcBlock::new(move |_: NonNull<UIAlertAction>| {
            stop.set(true);
            fetch.cancel();
        });
        let cancel = NSString::from_str(tr!("ui.cancel"));
        alert.addAction(&UIAlertAction::actionWithTitle_style_handler(Some(&cancel), UIAlertActionStyle::Cancel, Some(&handler), mtm));
        over.presentViewController_animated_completion(&alert, true, None);
        Some(Self { alert, stopped })
    }

    /// Whether it is fully open: iOS may ignore a call that closes it sooner.
    fn open(&self) -> bool {
        !self.alert.isBeingPresented()
    }

    /// Whether the person stopped waiting, which closed it already.
    fn stopped(&self) -> bool {
        self.stopped.get()
    }

    fn close(self) {
        self.alert.dismissViewControllerAnimated_completion(true, None);
    }
}

/// Ask for a folder; the app may read and write everything in it.
pub fn folder() -> impl Future<Output = Vec<String>> {
    show(|mtm| {
        // SAFETY: a constant of the framework the app links.
        let types = NSArray::from_slice(&[unsafe { UTTypeFolder }]);
        UIDocumentPickerViewController::initForOpeningContentTypes(UIDocumentPickerViewController::alloc(mtm), &types)
    })
}

/// Ask where to keep a new file called `name` (a folder when `exts` is empty), and answer with its path.
pub fn save(name: &str, exts: &[&str]) -> impl Future<Output = Option<String>> + use<> {
    let placeholder = placeholder(name, exts);
    if let Err(e) = &placeholder {
        log::warn!("the save dialog could not open: {e}");
    }
    let picking = placeholder.ok().map(|path| {
        show(|mtm| {
            let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
            // Moved, not copied, so nothing is left in the temporary folder.
            UIDocumentPickerViewController::initForExportingURLs_asCopy(
                UIDocumentPickerViewController::alloc(mtm),
                &NSArray::from_retained_slice(&[url]),
                false,
            )
        })
    });
    async move { picking?.await.into_iter().next() }
}

/// The empty file the export dialog places, alone in a temporary folder so any name is free.
fn placeholder(name: &str, exts: &[&str]) -> std::io::Result<PathBuf> {
    let dir = std::env::temp_dir().join("saving");
    // What a cancelled dialog left behind.
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(file_name(name, exts));
    if exts.is_empty() {
        std::fs::create_dir(&path)?;
    } else {
        std::fs::File::create(&path)?;
    }
    Ok(path)
}

/// `name` as one file name, with the first of `exts` when it has none of them.
fn file_name(name: &str, exts: &[&str]) -> String {
    let name = Path::new(name).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Untitled".into());
    let has_one = exts.iter().any(|ext| name.to_lowercase().ends_with(&format!(".{}", ext.to_lowercase())));
    match exts.first() {
        Some(ext) if !has_one => format!("{name}.{ext}"),
        _ => name,
    }
}
