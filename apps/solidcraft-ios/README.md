# PencilCAD for iPad

The iPadOS app: the desktop interface (`crates/ui-egui`) in winit's UIKit window, drawn with Metal.
`src/lib.rs` is a static library; the Xcode project in `xcode/` links it and adds only `main`.

Build on a Mac with Xcode 26 and [XcodeGen](https://github.com/yonaskolb/XcodeGen):

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim   # x86_64-apple-ios on an Intel Mac
apps/solidcraft-ios/xcode/build.sh iphonesimulator   # or iphoneos
```

Without a Mac: the **iPadOS app** workflow (`.github/workflows/ipados.yml`) builds both and keeps an
unsigned `.ipa` for a few days, to sign while installing (Sideloadly, AltStore).
It compiles the library on Linux (`build.sh iphoneos rust`, which needs only clang there) and links
the app on a Mac (`build.sh iphoneos app`), since GitHub's Macs are few and slow.

`apps/solidcraft-ios/xcode/try-simulator.sh <folder>` starts the simulator build on an 11-inch iPad and
uses it as fingers would (`xcode/Fingers.swift`): a STEP file, the gestures, a sketch and an extrusion,
the keyboard, iOS's file dialogs. It leaves a picture of each step in the folder; the workflow prints
them in its log too. Nothing can play an Apple Pencil there.

Use the iOS 26 SDK: an app built with the iOS 27 SDK has to use UIKit scenes, which winit 0.30 does
not.

What differs from the desktop app, all under `target_os = "ios"`:

- An Apple Pencil and fingers share the interface's one pointer, and two fingers or a still hold are
  its right button: "A tablet" in [docs/input-sources.md](../../docs/input-sources.md).
- A double tap on the Pencil's side is Undo. A squeeze of a Pencil Pro changes to the sketch's Trim
  tool, and the next one back to the tool before. Both can be given other jobs on Preferences' Pen
  page, and do nothing where the iPad's own Settings have them off (`src/pencil.rs`).
- The Browser and the other side panels, and the History, fold away and come back with a tap on their
  buttons at the view's top left, which the desktop shows only in a small window
  (`crates/ui-egui/src/small_window.rs`).
- The interface stays inside the screen's safe area. In a window that doesn't fill the screen the
  application bar starts beside the window's own buttons (`src/edges.rs`). When the keyboard would
  cover the field being typed in, all of it moves up by as much as that field needs
  (`src/keyboard.rs`).
- Files go through iOS's document picker (`src/pickers.rs`). A file picked outside the app's folder is
  written in place, with no backup beside it, since iOS grants that one file only. A bookmark keeps the
  grant for the next runs (`crates/bookmarks`, as in the Mac App Store build), so a recent design opens
  again. A design's linked files there need a pick of their own, or of the folder they are in.
- A file that iCloud Drive, OneDrive or another cloud folder keeps elsewhere is fetched before it is
  read, and a notice says so when that takes long. The app that keeps the folder is told of each save
  there, so that it sends the file on (`crates/bookmarks/src/cloud.rs`).
- Not there: plugins (they need executable memory), TypeScript scripts (no QuickJS bindings), and
  whatever starts another program: slicers, agent processes, the updater, a second window.
- `Documents/PencilCAD error report.txt` holds the message of the last crash the app saw itself.
