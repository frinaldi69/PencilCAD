# PencilCAD mark

`logo/pencilcad-mark.svg` is PencilCAD's logo: a cube drawn in teal lines, with an amber pencil as
its front edge. It is original artwork for this project, under MIT OR Apache-2.0, and shares
nothing with SolidCraft's logo, whose files this repository no longer holds.

The same drawing is made in two places, which must agree:

- `crates/viewport/src/app_icon.rs` draws the Windows and Linux icons (`cargo xtask app-icons`)
  and the icon of the app's window.
- `assets/icons/app/shared/source/mark.py` writes this SVG, the iPadOS icon
  (`assets/icons/app/ios/`) and the macOS one (`assets/icons/app/macos/exports/icon.icns`). It is
  an authoring tool, needs `pip install cairosvg pillow`, and packaging never runs it.

`crates/look/src/glyphs.rs` (`brand_mark`) draws the simplified one-size mark of the start page.
