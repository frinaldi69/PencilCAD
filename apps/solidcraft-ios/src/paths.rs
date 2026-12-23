//! The app's folders in its container, and the report a crash leaves where the Files app shows it.

use std::path::PathBuf;

/// The app's container.
pub fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").filter(|h| !h.is_empty()).map(PathBuf::from)
}

/// `Documents`: what the Files app shows as "On My iPad › PencilCAD".
pub fn documents() -> Option<PathBuf> {
    home().map(|h| h.join("Documents"))
}

/// The settings folder, beside the engine's own data (`recovery::data_dir`).
pub fn settings() -> Option<PathBuf> {
    let dir = solidcraft_engine::recovery::data_dir()?;
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// Write `text` where the person can find it and send it on.
pub fn write_report(text: &str) {
    let Some(documents) = documents() else { return };
    let _ = std::fs::write(documents.join("PencilCAD error report.txt"), format!("{}\n{text}\n", env!("SOLIDCRAFT_SHORT_COMMIT")));
}

/// A panic ends the app with nothing on screen: keep its message and place in the report.
pub fn log_panics() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        write_report(&format!("{info}\n{}", std::backtrace::Backtrace::force_capture()));
        before(info);
    }));
}
