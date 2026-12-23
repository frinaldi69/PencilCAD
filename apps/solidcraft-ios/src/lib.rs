//! The iPadOS app: the desktop's own interface (`solidcraft-ui-egui`) in winit's UIKit window,
//! drawn with Metal. Xcode links this static library into the app and calls [`pencilcad_main`]
//! (`xcode/main.m`). Nothing here starts another program: iOS apps can't, so the command line, the
//! slicers, the agent processes and the updater are not offered. Empty on other systems.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

#[cfg(target_os = "ios")]
mod app;
#[cfg(any(target_os = "ios", test))]
mod container;
#[cfg(target_os = "ios")]
mod edges;
#[cfg(target_os = "ios")]
mod hover;
#[cfg(target_os = "ios")]
mod keyboard;
#[cfg(target_os = "ios")]
mod paths;
#[cfg(target_os = "ios")]
mod pencil;
#[cfg(target_os = "ios")]
mod pickers;
// The desktop app's reader of winit's pointer events: touches with their force and pen angle.
#[cfg(target_os = "ios")]
#[path = "../../solidcraft/src/winit_pointers.rs"]
#[allow(dead_code)]
mod winit_pointers;

/// The app's entry point, called once from `main` on the main thread; UIKit's event loop never
/// returns from it unless the window could not open.
#[cfg(target_os = "ios")]
#[allow(unsafe_code)] // An exported symbol; no other crate in the app has this name.
#[unsafe(no_mangle)]
pub extern "C" fn pencilcad_main() {
    paths::log_panics();
    if let Err(e) = app::run() {
        solidcraft_engine::note!("PencilCAD: the window could not open: {e}");
        paths::write_report(&format!("The window could not open: {e}"));
    }
}
