//! The on-screen keyboard: while it covers the field being typed in, the window's content moves up
//! by just enough, and back when the keyboard goes. The content keeps its size, so no panel folds
//! and nothing is laid out again.

#![allow(unsafe_code)] // UIKit's notifications have no safe API.

use std::cell::Cell;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_core_foundation::{CGAffineTransform, CGPoint, CGRect, CGSize};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSObject, NSObjectProtocol, NSValue};
use objc2_ui_kit::{
    NSValueUIGeometryExtensions, UIColor, UICoordinateSpace, UIKeyboardFrameEndUserInfoKey, UIKeyboardWillChangeFrameNotification,
    UIKeyboardWillHideNotification, UIView, UIViewAnimationOptions, UIViewAutoresizing,
};

/// What stays free between the field and the keyboard, in UIKit's points.
const GAP: f64 = 16.0;
/// How long the content takes to move, in seconds: as long as the keyboard itself.
const MOVE: f64 = 0.25;

struct Ivars {
    /// Where the keyboard is or is going, on the screen; `None` while there is none.
    frame: Cell<Option<CGRect>>,
    /// It went away since the last frame.
    went: Cell<bool>,
    ctx: egui::Context,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and the class has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PencilCADKeyboardObserver"]
    #[ivars = Ivars]
    struct Observer;

    // SAFETY: NSObjectProtocol has no requirements.
    unsafe impl NSObjectProtocol for Observer {}

    impl Observer {
        // SAFETY: the notification center calls an observer's method with the notification.
        #[unsafe(method(keyboardMoves:))]
        fn moves(&self, notification: &NSNotification) {
            // SAFETY: a constant string of UIKit.
            let key: &AnyObject = unsafe { UIKeyboardFrameEndUserInfoKey };
            let frame = notification.userInfo().and_then(|info| info.objectForKey(key)).and_then(|value| value.downcast::<NSValue>().ok());
            // SAFETY: this notification's value under this key holds a CGRect.
            self.ivars().frame.set(frame.map(|value| unsafe { value.CGRectValue() }));
            self.ivars().ctx.request_repaint();
        }

        // SAFETY: as above.
        #[unsafe(method(keyboardHides:))]
        fn hides(&self, _notification: &NSNotification) {
            self.ivars().frame.set(None);
            self.ivars().went.set(true);
            self.ivars().ctx.request_repaint();
        }
    }
);

/// Listens for the keyboard, for as long as the app runs.
pub struct Keyboard {
    observer: Retained<Observer>,
    /// How far up the content is, in UIKit's points.
    up: f64,
    /// Under the status bar while the content is up, so that what moves there doesn't show between
    /// the status bar's words.
    cover: Retained<UIView>,
}

impl Keyboard {
    pub fn listen(ctx: &egui::Context) -> Option<Self> {
        let mtm = MainThreadMarker::new()?;
        let observer = Observer::alloc(mtm).set_ivars(Ivars { frame: Cell::new(None), went: Cell::new(false), ctx: ctx.clone() });
        // SAFETY: NSObject's `init` has this signature.
        let observer: Retained<Observer> = unsafe { msg_send![super(observer), init] };
        let center = NSNotificationCenter::defaultCenter();
        // SAFETY: the observer has both methods, with a notification's signature; the center drops
        // an observer that is gone. UIKit posts these on the main thread.
        unsafe {
            center.addObserver_selector_name_object(&observer, sel!(keyboardMoves:), Some(UIKeyboardWillChangeFrameNotification), None);
            center.addObserver_selector_name_object(&observer, sel!(keyboardHides:), Some(UIKeyboardWillHideNotification), None);
        }
        let cover = UIView::new(mtm);
        cover.setUserInteractionEnabled(false);
        cover.setAlpha(0.0);
        cover.setAutoresizingMask(UIViewAutoresizing::FlexibleWidth);
        Some(Self { observer, up: 0.0, cover })
    }

    /// After a frame has been laid out: keep the field that takes the typing in sight, and let go
    /// of it when the person has put the keyboard away.
    pub fn after_frame(&mut self, ctx: &egui::Context) {
        let Some(mtm) = MainThreadMarker::new() else { return };
        let Some(view) = crate::pickers::root(mtm).and_then(|root| root.view()) else { return };
        let typing = ctx.output(|output| output.ime.map(|ime| (ime.rect, ime.cursor_rect)));
        // Its own key put the keyboard away, which took the typing from the view. Not so when a
        // hardware keyboard took over.
        if self.observer.ivars().went.take()
            && typing.is_some()
            && !view.isFirstResponder()
            && let Some(field) = ctx.memory(|memory| memory.focused())
        {
            ctx.memory_mut(|memory| memory.surrender_focus(field));
            ctx.request_repaint();
        }
        let zoom = f64::from(ctx.zoom_factor());
        let up = typing.zip(self.top(&view)).map_or(0.0, |((field, cursor), top)| {
            // A field taller than what is left shows the line being typed.
            let above = f64::from(ctx.content_rect().top());
            let seen = if f64::from(field.height()) * zoom + 2.0 * GAP <= top - above * zoom { field } else { cursor };
            (f64::from(seen.bottom()) * zoom + GAP - top).clamp(0.0, (view.bounds().size.height - top).max(0.0))
        });
        if (up - self.up).abs() < 0.5 {
            return;
        }
        self.up = up;
        self.place_cover(&view);
        let (moved, cover) = (view.clone(), self.cover.clone());
        let content_up = RcBlock::new(move || {
            moved.setTransform(CGAffineTransform { a: 1.0, b: 0.0, c: 0.0, d: 1.0, tx: 0.0, ty: -up });
            cover.setAlpha(if up > 0.0 { 1.0 } else { 0.0 });
        });
        // Touches go on meanwhile: a pen may already draw while the keyboard leaves.
        let options = UIViewAnimationOptions::AllowUserInteraction | UIViewAnimationOptions::BeginFromCurrentState;
        UIView::animateWithDuration_delay_options_animations_completion(MOVE, 0.0, options, &content_up, None, mtm);
    }

    /// The cover over the content, as high as the status bar and in the application bar's colour.
    fn place_cover(&self, view: &UIView) {
        let Some(window) = view.window() else { return };
        let size = CGSize { width: window.bounds().size.width, height: window.safeAreaInsets().top };
        self.cover.setFrame(CGRect { origin: CGPoint { x: 0.0, y: 0.0 }, size });
        let bar = solidcraft_theme::Tokens::get().app_bar;
        let [red, green, blue] = [bar.r(), bar.g(), bar.b()].map(|part| f64::from(part) / 255.0);
        self.cover.setBackgroundColor(Some(&UIColor::colorWithRed_green_blue_alpha(red, green, blue, 1.0)));
        window.addSubview(&self.cover);
    }

    /// The height, in the unmoved view, from which a keyboard along the window's bottom covers it.
    /// `None` without one, and for one that floats or is split.
    fn top(&self, view: &UIView) -> Option<f64> {
        let on_screen = self.observer.ivars().frame.get()?;
        let window = view.window()?;
        let covered = window.convertRect_fromCoordinateSpace(on_screen, &window.screen().coordinateSpace());
        let whole = window.bounds().size;
        let along_the_bottom = covered.origin.y + covered.size.height >= whole.height - 1.0 && covered.size.width >= whole.width * 0.75;
        (along_the_bottom && covered.origin.y < whole.height).then_some(covered.origin.y)
    }
}
