//! A Pencil held over the screen, on iPads that sense it: winit 0.30 reports only touches. With it
//! the view shows where the tip would land, as it does under a mouse.

#![allow(unsafe_code)] // UIKit's target and action have no safe API.

use std::cell::Cell;

use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_foundation::{NSArray, NSNumber, NSObject, NSObjectProtocol};
use objc2_ui_kit::{UIGestureRecognizerState, UIHoverGestureRecognizer, UITouchType};

/// Where the tip is over the window's view, in UIKit's points, and its angle to the screen.
#[derive(Clone, Copy)]
pub struct Over {
    pub at: egui::Pos2,
    pub altitude: f32,
}

struct Ivars {
    /// What happened since it was last asked: the tip moved there, or (`Some(None)`) went away.
    change: Cell<Option<Option<Over>>>,
    ctx: egui::Context,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and the class has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PencilCADHoverTarget"]
    #[ivars = Ivars]
    struct Target;

    // SAFETY: NSObjectProtocol has no requirements.
    unsafe impl NSObjectProtocol for Target {}

    impl Target {
        // SAFETY: a recognizer calls its action with itself.
        #[unsafe(method(hovered:))]
        fn hovered(&self, recognizer: &UIHoverGestureRecognizer) {
            let over = matches!(recognizer.state(), UIGestureRecognizerState::Began | UIGestureRecognizerState::Changed).then(|| {
                let at = recognizer.locationInView(recognizer.view().as_deref());
                Over { at: egui::pos2(at.x as f32, at.y as f32), altitude: recognizer.altitudeAngle() as f32 }
            });
            self.ivars().change.set(Some(over));
            self.ivars().ctx.request_repaint();
        }
    }
);

/// Listens to the window's view.
pub struct Hover(Retained<Target>);

impl Hover {
    /// `None` while there is no window.
    pub fn listen(ctx: &egui::Context) -> Option<Self> {
        let mtm = MainThreadMarker::new()?;
        let view = crate::pickers::root(mtm)?.view()?;
        let target = Target::alloc(mtm).set_ivars(Ivars { change: Cell::new(None), ctx: ctx.clone() });
        // SAFETY: NSObject's `init` has this signature.
        let target: Retained<Target> = unsafe { msg_send![super(target), init] };
        // SAFETY: the target has the method, with a recognizer's signature. The recognizer doesn't
        // keep its target: `Hover` does, for as long as the window lives.
        let recognizer =
            unsafe { UIHoverGestureRecognizer::initWithTarget_action(UIHoverGestureRecognizer::alloc(mtm), Some(&target), Some(sel!(hovered:))) };
        // A trackpad's pointer is no Pencil.
        recognizer.setAllowedTouchTypes(&NSArray::from_retained_slice(&[NSNumber::new_isize(UITouchType::Pencil.0)]));
        recognizer.setCancelsTouchesInView(false);
        view.addGestureRecognizer(&recognizer);
        Some(Self(target))
    }

    /// What happened since the last call; see [`Ivars::change`].
    pub fn change(&self) -> Option<Option<Over>> {
        self.0.ivars().change.take()
    }
}
