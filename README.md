<p align="center">
  <img src="assets/branding/logo/pencilcad-mark.svg" width="120" alt="PencilCAD" />
</p>

<h1 align="center">PencilCAD</h1>

<p align="center">
  <strong>Open-source parametric 3D CAD for the iPad, with Apple Pencil. In development.</strong>
</p>

PencilCAD is a modified version of the open-source CAD application SolidCraft, being ported to
iPadOS. It is a separate project: it is not affiliated with, sponsored by or endorsed by
SolidCraft or its maintainers. Please report PencilCAD's problems here, not to them.

There are no published packages yet: see [downloads](docs/downloads.md) for how to build it.

## Features

- **Part modelling:** constrained sketches, extrude, revolve, sweep, loft, fillet, shell, holes, threads and patterns on an editable timeline, driven by parameters.
- **Surfaces:** lofts, boundaries, patches, blends, trim, stitch and thicken, plus freeform Forms.
- **Sheet metal, plastic parts and weldments:** flanges and flat patterns, bosses and snap fits, frame members and welds.
- **Assemblies:** joints, gears and cams, motion studies, interference checks and a bill of materials.
- **Drawings:** views, sections, dimensions, balloons and title blocks, out to PDF, SVG, PNG or DXF.
- **Files:** STEP, IGES, 3MF, STL, OBJ, glTF and OpenUSD in and out; FreeCAD and Rhino files in.

## For developers

- **Build:** install Rust and run `cargo run --release -p solidcraft`. More in [docs/building.md](docs/building.md).
- **Docs:** the [user and developer guide](docs/book/src/introduction.md); every command is listed in [docs/features.md](docs/features.md).
- **Internal names:** crates, programs, environment variables, settings folders and file types keep their original `solidcraft` names, so that SolidCraft's changes can still be merged and designs stay compatible.
- **After merging from SolidCraft**, run `python3 scripts/pencilcad/rebrand.py`: it puts PencilCAD's name and links in the new texts.
- **The app icon** is generated: see [assets/branding/README.md](assets/branding/README.md).

## Disclaimer

Provided as is, without warranty, liability or indemnity: read [DISCLAIMER.md](DISCLAIMER.md).

## Licence

The code is MIT OR Apache-2.0, at your option ([LICENSE-MIT](LICENSE-MIT),
[LICENSE-APACHE](LICENSE-APACHE)), copyright the SolidCraft contributors and PencilCAD's.
PencilCAD's name, logo and app icon are its own. The interface and document icons come from
SolidCraft and are under [LICENSE-BRAND](LICENSE-BRAND): using them outside SolidCraft needs its
maintainers' written permission. [ATTRIBUTION.md](ATTRIBUTION.md) lists the licence of every asset
file, and [NOTICE](NOTICE) the third-party material.
