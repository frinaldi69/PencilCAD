//! iOS's file coordination, for the files a cloud folder keeps (iCloud Drive, OneDrive, Google Drive).
//! Such a file may not be on the device, and a plain read of it then fails; a coordinated one waits
//! for it to come. The app that keeps it sends a new version on when a coordinated write ends, and
//! some never notice a plain one.
#![allow(unsafe_code)]

use std::cell::Cell;
use std::path::Path;
use std::ptr::NonNull;

use block2::StackBlock;
use objc2::rc::Retained;
use objc2_foundation::{NSFileCoordinator, NSFileCoordinatorReadingOptions, NSFileCoordinatorWritingOptions, NSURL};

/// Waits for files to be on this device.
pub struct Fetch(Retained<NSFileCoordinator>);

// SAFETY: Apple documents a coordinator's methods for any thread, and `cancel` for another one than
// the thread that waits in it.
unsafe impl Send for Fetch {}
unsafe impl Sync for Fetch {}

impl Default for Fetch {
    fn default() -> Self {
        Self(NSFileCoordinator::new())
    }
}

impl Fetch {
    /// Wait until the picked file at `path` is here. False when it does not come: without a network,
    /// say, or after [`Self::cancel`]. Not on the main thread, which it may hold for minutes.
    pub fn wait_for(&self, path: &Path) -> bool {
        let Some(url) = crate::ios::address(path) else { return true };
        let here = Cell::new(false);
        let reader = StackBlock::new(|_: NonNull<NSURL>| here.set(true));
        self.0.coordinateReadingItemAtURL_options_error_byAccessor(&url, NSFileCoordinatorReadingOptions::empty(), None, &reader);
        here.get()
    }

    /// Wait no longer, now or for another file.
    pub fn cancel(&self) {
        self.0.cancel();
    }
}

/// Say that the picked file at `path` was written. On a thread of its own, since the app that keeps
/// the file may be busy with it.
pub(crate) fn wrote(path: &Path) {
    let Some(url) = crate::ios::address(path) else { return };
    let _ = std::thread::Builder::new().name("cloud".into()).spawn(move || {
        let writer = StackBlock::new(|_: NonNull<NSURL>| {});
        NSFileCoordinator::new().coordinateWritingItemAtURL_options_error_byAccessor(&url, NSFileCoordinatorWritingOptions::empty(), None, &writer);
    });
}
