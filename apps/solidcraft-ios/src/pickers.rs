//! Open, save and folder dialogs with iOS's own document picker, for `Services`' file pickers.
//!
//! - Open works in place: the app reads and saves the picked file itself, in iCloud Drive or
//!   another app's folder too. The system grants each picked file to this run of the app; the grant is
//!   kept until the app ends, so Save and a later reload go through.
//! - iOS has no dialog that only names a new file: its export dialog places a file that exists. So
//!   a save hands it an empty file of the right name, and the app then writes the real one there.

#![allow(unsafe_code)] // UIKit's delegate protocol and the grant calls have no safe API.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSString, NSURL};
use objc2_ui_kit::{UIApplication, UIDocumentPickerDelegate, UIDocumentPickerViewController, UIViewController};
use objc2_uniform_type_identifiers::{UTTypeFolder, UTTypeItem};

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

thread_local! {
    /// The picked files and folders this run was granted, kept so their grants last.
    static GRANTED: RefCell<Vec<Retained<NSURL>>> = const { RefCell::new(Vec::new()) };
}

/// Take the grant that comes with a picked address and answer with its path.
fn granted_path(url: Retained<NSURL>) -> Option<String> {
    let path = url.path()?.to_string();
    GRANTED.with_borrow_mut(|granted| {
        // The same file picked again is granted already.
        if !granted.contains(&url) {
            // SAFETY: a plain method of a live NSURL. `false` means the file needs no grant (it is
            // in the app's own folder); a refused one fails when it is read, with the system's reason.
            unsafe { url.startAccessingSecurityScopedResource() };
            granted.push(url);
        }
    });
    Some(path)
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
            give(self.ivars(), Vec::new());
        }
    }
);

impl PickerDelegate {
    fn new(mtm: MainThreadMarker, answer: SharedAnswer) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(answer);
        // SAFETY: NSObject's `init` has this signature.
        unsafe { msg_send![super(this), init] }
    }
}

/// An open dialog. The picker keeps only a weak reference to its delegate, so it lives here.
struct Picking {
    answer: SharedAnswer,
    _delegate: Option<Retained<PickerDelegate>>,
}

impl Future for Picking {
    type Output = Vec<String>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let mut answer = self.answer.borrow_mut();
        if let Some(paths) = answer.paths.take() {
            return Poll::Ready(paths);
        }
        answer.waker = Some(cx.waker().clone());
        Poll::Pending
    }
}

/// Show the picker `make` builds over whatever is on screen.
fn show(make: impl FnOnce(MainThreadMarker) -> Retained<UIDocumentPickerViewController>) -> Picking {
    let answer = SharedAnswer::default();
    let delegate = present(make, &answer);
    if delegate.is_none() {
        log::warn!("the file dialog could not open: no window to show it over");
        give(&answer, Vec::new());
    }
    Picking { answer, _delegate: delegate }
}

/// The controller of the app's one window.
pub fn root(mtm: MainThreadMarker) -> Option<Retained<UIViewController>> {
    #[allow(deprecated)]
    let window = UIApplication::sharedApplication(mtm).keyWindow()?;
    window.rootViewController()
}

fn present(
    make: impl FnOnce(MainThreadMarker) -> Retained<UIDocumentPickerViewController>,
    answer: &SharedAnswer,
) -> Option<Retained<PickerDelegate>> {
    let mtm = MainThreadMarker::new()?;
    let mut over = root(mtm)?;
    while let Some(shown) = over.presentedViewController() {
        over = shown;
    }
    let picker = make(mtm);
    let delegate = PickerDelegate::new(mtm, answer.clone());
    picker.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    picker.setShouldShowFileExtensions(true);
    over.presentViewController_animated_completion(&picker, true, None);
    Some(delegate)
}

/// Ask for files to open, several when `many`. Every kind of file can be picked: iOS knows few of
/// the CAD formats by name, and a type it can't match would leave the file greyed out. The app says
/// so when it can't read one.
pub fn open(many: bool) -> impl Future<Output = Vec<String>> {
    show(|mtm| {
        // SAFETY: a constant of the framework the app links.
        let types = NSArray::from_slice(&[unsafe { UTTypeItem }]);
        let picker = UIDocumentPickerViewController::initForOpeningContentTypes(UIDocumentPickerViewController::alloc(mtm), &types);
        picker.setAllowsMultipleSelection(many);
        picker
    })
}

/// Ask for a folder; the app may read and write everything in it for this run.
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
