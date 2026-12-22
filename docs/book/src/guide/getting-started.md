# Getting started

PencilCAD runs on your desktop (Windows, macOS and Linux) or in a web browser. Designs are saved
as `.sc` files.

## Desktop

PencilCAD has no published packages yet: [build it yourself](#building-it-yourself). When there are
some, they will be on the [releases page](https://github.com/frinaldi69/PencilCAD/releases); the steps for each
system are below.

### The start page

PencilCAD opens on the start page; the house at the top left brings it back.

<img class="dark-ui" src="../media/getting-started/start.png" alt="The start page, numbered 1 to 6">
<img class="light-ui" src="../media/getting-started/start.light.png" alt="The start page, numbered 1 to 6">

**1** A new design in millimetres (or inches, beside it) · **2** Open a saved design ·
**3** Import a STEP, IGES or mesh file as a new design · **4** Designs you opened recently ·
**5** Samples to explore · **6** The File menu: save, export, preferences, shortcuts

A sample opens as an ordinary design you can change; a click on its tile is enough.

<video src="../media/getting-started/sample.mp4" autoplay loop muted playsinline controls width="100%" aria-label="Clicking the Sample Plate tile on the start page: the sample opens, and the view turns to look round it"></video>

From there, [A tour of the window](ui-tour.md) shows what's where, and
[Sketching step by step](sketching.md#step-by-step) starts a part of your own.

### Installing on Windows

The installer (`solidcraft-windows-x64.msi`, also for ARM64 and 32-bit PCs) asks who PencilCAD
is for:

- **Install for all users (needs admin)**, the default: into `C:\Program Files\SolidCraft`, with
  the Start menu entry, `.sc` files and `solidcraft://` links set up for everyone on the computer.
  Windows asks for an administrator's permission.
- **Install just for me**: into `%LocalAppData%\Programs\SolidCraft`, with the Start menu entry,
  `.sc` files, `solidcraft://` links and `solidcraft-cli` on the PATH set up for your account
  only. No administrator is needed.

Silent installs, updates and having both kinds on one computer are covered in the
[installing reference](install-reference.md#windows).

### macOS

Open the `.dmg` for your Mac (`aarch64` for Apple silicon, `x86_64` for Intel) and drag
`SolidCraft.app` onto Applications.

PencilCAD is signed ad hoc and not notarized, so macOS blocks its first launch with "PencilCAD can't be opened, because Apple can't
verify if the app is vulnerable". Open **System Settings › Privacy & Security**, scroll down to the
message about PencilCAD, click **Open Anyway** and confirm: the app opens normally from then on.

### Linux AppImage

Make the downloaded `.AppImage` file executable and open it. The first time, it adds PencilCAD
to your desktop's menu. If it doesn't start, see the
[installing reference](install-reference.md#linux-appimage).

### Linux Snap and Flatpak

A `.snap` or `.flatpak` file you built is installed from the file: see the
[installing reference](install-reference.md#linux-snap).

### Building it yourself

To build PencilCAD from source, install
[rustup](https://rustup.rs/), which installs the Rust version the repository pins
(`rust-toolchain.toml`, 1.99.1) the first time you run `cargo` in it:

```sh
git clone https://github.com/frinaldi69/PencilCAD && cd PencilCAD
cargo run --release -p solidcraft -- --sample   # opens with a sample part
```

`solidcraft part.step` opens a STEP, IGES, 3MF, STL or OBJ file as a new design, and
`solidcraft design.sc` opens a saved design. Windows builds cross-compile from Linux with
`cargo xwin build --release --target x86_64-pc-windows-msvc -p solidcraft`.

## Web

The same app runs in the browser: there is no public address yet, so [host it yourself](install-reference.md#web-app). Designs are saved in the
browser's private file storage, which needs HTTPS or localhost. After the first visit it works
offline too.

Browsers that can install web apps add **Install app…** to the File menu: it installs PencilCAD
as an app with its own window and launcher icon, working offline like the page. In Chrome, Edge
and other Chromium browsers it shows the browser's install prompt, and once PencilCAD is
installed the item is gone. Safari has no such prompt, so the item shows its steps instead:
Share › Add to Home Screen on iPhone and iPad, File › Add to Dock on a Mac (Safari 17 or later).

Early builds to try, links that open a design, embedding in a page, self-hosting with Docker and
browser quirks are in the [installing and hosting reference](install-reference.md#web-app).

## CLI

`solidcraft-cli` runs the same commands without a window:

```sh
cargo run --release -p solidcraft-cli -- commands                       # every command, as JSON
cargo run --release -p solidcraft-cli -- run examples/bracket.json --out bracket.step
cargo run --release -p solidcraft-cli -- eval examples/bracket.json     # volume, area, faces…
cargo run --release -p solidcraft-cli -- snapshot examples/bracket.json --out bracket.png
cargo run --release -p solidcraft-cli -- exec solid.box '{"length": 20, "width": 10, "height": 5}'
cargo run --release -p solidcraft-cli -- run mechanism.json --in arm.sc  # with a motion.export_animation step: a GIF
```

A script is a list of commands:

```json
{"commands": [
  {"command": "sketch.create", "params": {"plane": "XY"}},
  {"command": "sketch.rectangle.two_point", "params": {"p0": [0, 0], "p1": [40, 30]}},
  {"command": "sketch.finish", "params": {}},
  {"command": "solid.extrude", "params": {"distance": 20}},
  {"command": "solid.fillet", "params": {"edges": [[0, 0, 10]], "radius": 3}}
]}
```

![The bracket example, rendered by solidcraft-cli snapshot](../generated/bracket.png)

Units are millimetres and degrees unless an expression says otherwise (`"1 in"`, `"30 deg"`),
and Z is up.

The [command-line reference](cli-reference.md) covers pictures with `snapshot`, exit status,
mesh quality, setting parameters for a run, timings, and turning a design into a script.
