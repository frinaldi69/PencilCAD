//! What is done with the Pencil itself: a double tap on its side and, on a Pencil Pro, a squeeze.
//! winit 0.30 reports only touches. What each of them does is a preference
//! (`solidcraft_ui_egui::pen_buttons`).
//!
//! The iPad's Settings offer what a drawing app would do on them. The app has none of that, so it
//! follows only the two choices that leave nothing to an app: Off, and a shortcut.

#![allow(unsafe_code)] // UIKit's delegate protocol has no safe API.

use std::cell::Cell;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{NSObject, NSObjectProtocol};
use objc2_ui_kit::{
    UIPencilInteraction, UIPencilInteractionDelegate, UIPencilInteractionPhase, UIPencilInteractionSqueeze, UIPencilInteractionTap,
    UIPencilPreferredAction,
};
use solidcraft_ui_egui::pen_buttons::PenButton;

struct Ivars {
    /// What was done since it was last asked, in order.
    made: Cell<Vec<PenButton>>,
    ctx: egui::Context,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and the class has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PencilCADPencilDelegate"]
    #[ivars = Ivars]
    struct Delegate;

    // SAFETY: NSObjectProtocol has no requirements.
    unsafe impl NSObjectProtocol for Delegate {}

    // SAFETY: the signatures are the protocol's.
    unsafe impl UIPencilInteractionDelegate for Delegate {
        /// Before iPadOS 17.5; from then on the next one is called in its place.
        #[unsafe(method(pencilInteractionDidTap:))]
        fn did_tap(&self, _interaction: &UIPencilInteraction) {
            self.note(PenButton::DoubleTap, UIPencilInteraction::preferredTapAction(self.mtm()));
        }

        #[unsafe(method(pencilInteraction:didReceiveTap:))]
        fn tapped(&self, _interaction: &UIPencilInteraction, _tap: &UIPencilInteractionTap) {
            self.note(PenButton::DoubleTap, UIPencilInteraction::preferredTapAction(self.mtm()));
        }

        #[unsafe(method(pencilInteraction:didReceiveSqueeze:))]
        fn squeezed(&self, _interaction: &UIPencilInteraction, squeeze: &UIPencilInteractionSqueeze) {
            // It begins and ends; one that the system takes over is cancelled.
            if squeeze.phase() == UIPencilInteractionPhase::Ended {
                self.note(PenButton::Squeeze, UIPencilInteraction::preferredSqueezeAction(self.mtm()));
            }
        }
    }
);

impl Delegate {
    fn note(&self, gesture: PenButton, chosen: UIPencilPreferredAction) {
        if matches!(chosen, UIPencilPreferredAction::Ignore | UIPencilPreferredAction::RunSystemShortcut) {
            return;
        }
        let mut made = self.ivars().made.take();
        made.push(gesture);
        self.ivars().made.set(made);
        self.ivars().ctx.request_repaint();
    }
}

/// Listens on the window's view.
pub struct Pencil(Retained<Delegate>);

impl Pencil {
    /// `None` while there is no window.
    pub fn listen(ctx: &egui::Context) -> Option<Self> {
        let mtm = MainThreadMarker::new()?;
        let view = crate::pickers::root(mtm)?.view()?;
        let delegate = Delegate::alloc(mtm).set_ivars(Ivars { made: Cell::default(), ctx: ctx.clone() });
        // SAFETY: NSObject's `init` has this signature.
        let delegate: Retained<Delegate> = unsafe { msg_send![super(delegate), init] };
        let interaction = UIPencilInteraction::new(mtm);
        // It keeps only a weak reference to its delegate: `Pencil` holds it, for as long as the
        // window lives.
        interaction.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        view.addInteraction(ProtocolObject::from_ref(&*interaction));
        Some(Self(delegate))
    }

    /// What was done since the last call, in order.
    pub fn made(&self) -> Vec<PenButton> {
        self.0.ivars().made.take()
    }
}
