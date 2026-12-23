//! iOS's bookmarks, for the iPad app. There the access to a file comes with the address that the
//! system's document picker gave, and only a bookmark of that very address brings it back in a later
//! run, so the addresses are kept.
#![allow(unsafe_code)]

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError, mpsc};
use std::time::Duration;

use objc2::rc::Retained;
use objc2::runtime::Bool;
use objc2_foundation::{NSData, NSString, NSURL, NSURLBookmarkCreationOptions, NSURLBookmarkResolutionOptions};

use crate::{Backend, Started};

pub(crate) struct System;

/// How long to wait for one file's access. Files are asked for as the app starts, and iOS ends an app
/// that takes long to start, while the app that provides a file may take its time to answer.
const WAIT: Duration = Duration::from_millis(500);

/// How long to wait for the next one: half as long after each wait in vain, down to [`LEAST`], so that
/// a provider that doesn't answer holds up the start by little more than a second, however many of
/// the recent designs it keeps.
static PATIENCE: Mutex<Duration> = Mutex::new(WAIT);

/// Long enough for a provider that is awake.
const LEAST: Duration = Duration::from_millis(50);

/// The addresses this run was granted. Their access stays on until the app ends.
static GRANTED: Mutex<Vec<Retained<NSURL>>> = Mutex::new(Vec::new());

/// `path` as it compares: the system spells the same place with and without `/private`.
fn plain(path: &Path) -> &Path {
    path.strip_prefix("/private").or_else(|_| path.strip_prefix("/")).unwrap_or(path)
}

/// Take the access that comes with an address from the document picker, until the app ends, and
/// answer with its path. Bookmark that path ([`crate::remember`]) to have the access back after.
pub fn granted(url: Retained<NSURL>) -> Option<PathBuf> {
    let path = PathBuf::from(url.path()?.to_string());
    let mut granted = GRANTED.lock().unwrap_or_else(PoisonError::into_inner);
    // The same file picked again is granted already.
    if !granted.contains(&url) {
        // SAFETY: a plain method of a live NSURL. `false` means the file needs no grant (it is in
        // the app's own folder); a refused one fails when it is read, with the system's reason.
        unsafe { url.startAccessingSecurityScopedResource() };
        granted.push(url);
    }
    Some(path)
}

/// Where the bookmarked file is now, with its access started, and whether the system asks for a fresh
/// bookmark.
fn resolved(bookmark: &[u8]) -> Option<(PathBuf, bool)> {
    let data = NSData::with_bytes(bookmark);
    let mut stale = Bool::NO;
    let options = NSURLBookmarkResolutionOptions::WithoutUI | NSURLBookmarkResolutionOptions::WithoutMounting;
    // SAFETY: `stale` is a valid pointer for the duration of the call.
    let url = unsafe { NSURL::URLByResolvingBookmarkData_options_relativeToURL_bookmarkDataIsStale_error(&data, options, None, &mut stale) }.ok()?;
    Some((granted(url)?, stale.as_bool()))
}

/// The last granted address whose path `fits`.
fn find(fits: impl Fn(&Path) -> bool) -> Option<Retained<NSURL>> {
    let granted = GRANTED.lock().unwrap_or_else(PoisonError::into_inner);
    granted.iter().rfind(|url| url.path().is_some_and(|p| fits(plain(Path::new(&p.to_string()))))).cloned()
}

/// The address of a file that was picked, or that is in a folder that was. None for any other, such
/// as a design saved in the app's own folder.
pub(crate) fn address(path: &Path) -> Option<Retained<NSURL>> {
    let path = plain(path);
    find(|picked| picked == path)
        .or_else(|| find(|folder| path.starts_with(folder)).map(|_| NSURL::fileURLWithPath(&NSString::from_str(&format!("/{}", path.display())))))
}

impl Backend for System {
    fn create(&self, path: &Path) -> Option<Vec<u8>> {
        // Of a picked file or folder alone: the files in a folder come back with the folder.
        let url = find(|picked| picked == plain(path))?;
        let data = url
            .bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(NSURLBookmarkCreationOptions::MinimalBookmark, None, None)
            .ok()?;
        Some(data.to_vec())
    }

    fn start(&self, bookmark: &[u8]) -> Option<Started> {
        let bookmark = bookmark.to_vec();
        let (done, answer) = mpsc::channel();
        // An answer that comes after the wait still brings the access.
        std::thread::Builder::new().name("bookmark".into()).spawn(move || done.send(resolved(&bookmark))).ok()?;
        let mut patience = PATIENCE.lock().unwrap_or_else(PoisonError::into_inner);
        let answered = answer.recv_timeout(*patience);
        *patience = if answered.is_ok() { WAIT } else { (*patience / 2).max(LEAST) };
        drop(patience);
        let (path, stale) = answered.ok()??;
        Some(Started { path, stale, access: Box::new(()) })
    }
}
