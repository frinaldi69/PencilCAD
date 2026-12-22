# Installing and hosting reference

This page holds the details left out of [Getting started](getting-started.md): installer options,
upgrade notes for each system, the web app's builds and links, self-hosting and browser quirks.

## Windows

An update keeps the choice: the installer, and PencilCAD's own **Install** button, update an
install for all users for all users and an install just for you just for you. Both can be on one
computer; each is updated and uninstalled on its own, and while both are there your own
`.sc` files and `solidcraft://` links open the copy installed just for you.

Silent installs, for scripts and deployment tools:

```bat
:: For all users (run as administrator), as before
msiexec /i solidcraft-windows-x64.msi /qn
:: Just for me, no administrator
msiexec /i solidcraft-windows-x64.msi ALLUSERS=2 MSIINSTALLPERUSER=1 /qn
:: Uninstall an install just for me
msiexec /x solidcraft-windows-x64.msi ALLUSERS=2 MSIINSTALLPERUSER=1 /qn
```

A silent update of an install just for you needs the same two properties. Without them a silent
install is for all users, as it always was. One version can be installed only one way for a
given person: to switch, uninstall it first, or install a newer version the other way. Windows
Server lets only administrators run installers unless the `DisableMsi` policy allows it, so there
"just for me" needs that policy set to 0.

## macOS

From a terminal, remove the quarantine flag from a copy macOS blocks, instead of using
**Open Anyway**:

```sh
xattr -dr com.apple.quarantine /Applications/SolidCraft.app
```

Tip: For command line convenience, symlink the executable to your `usr/local/bin`, or other location in your `PATH`.

```
sudo ln -s /Applications/SolidCraft.app/Contents/MacOS/SolidCraft /usr/local/bin/SolidCraft
sudo ln -s /Applications/SolidCraft.app/Contents/MacOS/solidcraft-cli /usr/local/bin/solidcraft-cli
```
`PencilCAD` and `solidcraft-cli` will now work natively in the terminal.

## Linux AppImage

The first time you open the AppImage it adds a menu entry and icons under `~/.local/share`
(`applications/io.tangencylabs.solidcraft.desktop`, `icons/hicolor`), so the desktop shows the
right name and icon. It adds nothing if [appimaged](https://github.com/probonopd/go-appimage)
already made an entry for the file, or if a launcher such as Gear Lever or AppImageLauncher
started it (and removes the entry PencilCAD added before). To
turn it off for good, create an empty file `~/.local/share/solidcraft/no-desktop-integration`, or
start the AppImage with `SOLIDCRAFT_NO_DESKTOP_INTEGRATION=1`.

If the AppImage doesn't start and prints a FUSE message followed by `execv error: No such file
or directory`, AppImageLauncher 2.x is intercepting it: it can't start AppImages built on the
static runtime, as PencilCAD's is. Update AppImageLauncher to 3.0 (so far only published as
betas; 3.0.0-beta-3 or newer works), or remove it.

## Linux Flatpak

Build the `.flatpak` file for your architecture and run
`flatpak install --user ./solidcraft-VERSION-linux-ARCH.flatpak`. The bundle supplies the
Flathub runtime repository address; installation still needs internet access to fetch any
missing runtime. Launch with `flatpak run io.tangencylabs.solidcraft`, rather than looking for
a host `solidcraft` binary. Files chosen through Open/Save use the desktop file-chooser portal;
command-line paths outside Documents may need a specific additional filesystem permission.

## Linux Snap

`--dangerous` is required for a local package without a Snap Store signature. These installs
do not update automatically. Check the [releases page](https://github.com/frinaldi69/PencilCAD/releases)
for newer packages.

After installation:

```sh
solidcraft                # or open PencilCAD from the app menu
solidcraft.cli --version  # the CLI, for scripts and `solidcraft.cli mcp`
```

The snap can open designs in your home folder (not hidden folders) and, through the file
chooser, anywhere else. For USB drives and other mounted disks, run
`sudo snap connect solidcraft:removable-media` once.

## Web app

`?sample` opens the sample part, and `?webgl` forces WebGL2 where WebGPU is missing or misbehaves;
the browser remembers it until `?webgpu`, and an app installed from Chrome or Edge starts with it
too. Designs are saved in the browser's private file storage, which needs HTTPS or localhost.

After the first visit the web app works offline: the browser keeps a copy of it. Online, each
launch gets the latest published build (the browser downloads it once when it changes); offline,
when the network doesn't answer within a few seconds, or when a new build can't be downloaded
whole, the kept copy starts (and the download carries on for the next launch).

Browsers that can install web apps add **Install app…** to the File menu: it installs PencilCAD
as an app with its own window and launcher icon, working offline like the page. In Chrome, Edge
and other Chromium browsers it shows the browser's install prompt, and once PencilCAD is
installed the item is gone. Safari has no such prompt, so the item shows its steps instead:
Share › Add to Home Screen on iPhone and iPad, File › Add to Dock on a Mac (Safari 17 or later).

To build it yourself:

```sh
rustup target add wasm32-unknown-unknown
cd apps/solidcraft-web && trunk serve --release --no-autoreload
```

Offline use needs `--no-autoreload`: Trunk's live reload changes the page as it serves it, so it
no longer matches the build the browser would keep. Debug builds (`trunk serve`) never keep a copy.

### Design links and embeds

Use `?open=<encoded HTTPS URL>` to open a hosted `.sc` design as an unsaved
copy, including its history, constraints, and joints. Encode the URL with
`encodeURIComponent` when it contains query parameters. The host must allow CORS
requests from the app's origin. Downloads, including redirected URLs, must use HTTPS
or stay on the app's own origin, and fit within the File > Open design size limit.
Failed downloads and invalid designs show an error and leave the empty design.

For self-hosting, `?open=/dutchman/jobs/abc/part.sc` resolves against the
page's origin, using its scheme and port, including plain HTTP on a LAN. A full URL
on that same origin is also accepted; other absolute URLs still require HTTPS.
For example, expose a reverse-proxy service in Compose, routing `/` to
`solidcraft:8080` and `/dutchman/` to a converter service. The converter can link to
`/?open=/dutchman/jobs/abc/part.sc` without a separate origin or CORS setup.
Paths must start with one `/`; protocol-relative paths (`//`), backslashes, control
characters, and decoded `..` segments are refused. Redirects must end at HTTPS or
the page's own origin. Embed mode and **Open in PencilCAD** preserve the path.

Add `embed` to show the viewport, timeline, browser tree, and joint controls without
the ribbon, file menus, or start page:

```html
<iframe src="https://cad.example.com/?embed&open=https://example.org/arm.sc"
        width="960" height="540" title="Arm design"></iframe>
```

Embedded designs do not save designs, preferences, or recovery copies to browser
storage and do not ask before unloading. **Open in PencilCAD** opens the same link
in the full app in a new tab. `?embed` without `open` keeps the normal app layout.

Use `embed=editor` instead for a page that keeps the designs itself and has people model in
the frame. It needs no `open`:

```html
<iframe src="https://cad.example.com/?embed=editor"
        width="1280" height="800" title="Modelling"></iframe>
```

The ribbon, browser tree, timeline and properties stay; the application bar and start page
do not. Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+W and Ctrl+, do nothing there, because those belong to
the page; Ctrl+Z and Ctrl+Y still undo and redo. As with `embed`, nothing is kept in browser
storage: the page moves the design in and out with the `document.export` and
`document.import` control methods.

### Self-hosting with Docker

The web app can also run as a container on Linux, x86_64 and ARM64. It serves the app with nginx
on port 8080 and keeps nothing on the server: designs stay in each visitor's browser. No image is
published, so build it from your checkout with Docker Compose, using
[`packaging/docker/compose.yaml`](https://github.com/frinaldi69/PencilCAD/blob/main/packaging/docker/compose.yaml)
(`SOLIDCRAFT_PORT` picks another port):

```sh
docker compose -f packaging/docker/compose.yaml up -d --build
```

Then open `http://localhost:8080/`. On another machine the browser only saves designs over HTTPS,
so put a reverse proxy with a certificate in front (Caddy, Traefik, nginx); the app works under
any URL path, such as `https://example.com/cad/`. To build the image without Compose, from the
repository root: `docker build -f packaging/docker/Dockerfile -t solidcraft-web .`

### 3D mouse in the browser

The web app reads a 3Dconnexion SpaceMouse or SpaceNavigator through the browser's Gamepad API,
with the same switch and speed in Preferences › Navigation as the desktop app. Edge and Chrome
read the device as it is. A browser shows a gamepad to a page only once it has been moved there,
so if nothing happens at first, push the cap firmly once. 3DxWare also turns the cap into
mouse-wheel zoom in browsers; while the cap moves, the web app ignores the wheel and reads the
cap itself. Before the browser shows the cap to the page, that zoom still gets through, so the
first push after opening the page may zoom a little.

Firefox doesn't list 3D mice ([Mozilla bug 1226575](https://bugzilla.mozilla.org/show_bug.cgi?id=1226575)).
On Windows it does list 3DxWare's virtual joystick, which can carry the cap instead. Save this
as `%APPDATA%\3Dconnexion\3DxWare\Cfg\Firefox.xml`, then restart Firefox (and 3DxWare, if the cap
still only zooms). It changes Firefox only: there 3DxWare sends the cap's six axes to the
joystick instead of the mouse wheel. Delete the file to undo it.

```xml
<?xml version="1.0" encoding="UTF-8"?>
<AppCfg Default="false" xmlns="" CfgFormatVersion="1.3" ThisFileVersion="1.1">
  <AppInfo>
    <Signature>
      <Name>STR_FIREFOX</Name>
      <ExecutableName>FIREFOX.EXE</ExecutableName>
      <Transport>KMJ</Transport>
    </Signature>
    <Options/>
  </AppInfo>
  <CfgProperties>
    <ID>ID_STR_FIREFOX</ID>
    <Name>STR_FIREFOX</Name>
    <InheritsFromID>ID_STR_FIREFOX</InheritsFromID>
  </CfgProperties>
  <Devices>
    <Device>
      <ID>ID_Standard_3D_Mouse</ID>
      <AxisBank>
        <Name>STR_DEFAULT_BANK</Name>
        <ID>Default</ID>
        <Axis><Enabled>true</Enabled><Input><ActionID>HIDMultiAxis_X</ActionID><Min>-512</Min><Max>511</Max><Deadband>0</Deadband></Input><Output><ActionID>HIDJoystick_X</ActionID></Output></Axis>
        <Axis><Enabled>true</Enabled><Input><ActionID>HIDMultiAxis_Y</ActionID><Min>-512</Min><Max>511</Max><Deadband>0</Deadband></Input><Output><ActionID>HIDJoystick_Y</ActionID></Output></Axis>
        <Axis><Enabled>true</Enabled><Input><ActionID>HIDMultiAxis_Z</ActionID><Min>-512</Min><Max>511</Max><Deadband>0</Deadband></Input><Output><ActionID>HIDJoystick_Z</ActionID></Output></Axis>
        <Axis><Enabled>true</Enabled><Input><ActionID>HIDMultiAxis_Rx</ActionID><Min>-512</Min><Max>511</Max><Deadband>0</Deadband></Input><Output><ActionID>HIDJoystick_Rx</ActionID></Output></Axis>
        <Axis><Enabled>true</Enabled><Input><ActionID>HIDMultiAxis_Ry</ActionID><Min>-512</Min><Max>511</Max><Deadband>0</Deadband></Input><Output><ActionID>HIDJoystick_Ry</ActionID></Output></Axis>
        <Axis><Enabled>true</Enabled><Input><ActionID>HIDMultiAxis_Rz</ActionID><Min>-512</Min><Max>511</Max><Deadband>0</Deadband></Input><Output><ActionID>HIDJoystick_Rz</ActionID></Output></Axis>
      </AxisBank>
    </Device>
  </Devices>
</AppCfg>
```

### Shift+right-click in Firefox

In Firefox, holding Shift while you right-click opens Firefox's own menu (Save Image As…,
Inspect and so on), and a web page can't stop it. PencilCAD opens no menu of its own under
Firefox's, and says on the status line that the browser took the click. On Linux, PencilCAD
doesn't see the click at all: the face isn't selected either. Chrome, Edge and the desktop app
aren't affected.

The gestures this blocks in Firefox, and what to use instead:

- **Shift+right drag** to snap to the nearest standard or diagonal view (every preset): click an
  axis on the axis view, or drag the axis view with Shift held, which snaps the same way.
- **Shift+right drag** to pan with **Tinkercad (Right orbit, Shift pan)**: middle drag pans too.
- **Shift+right drag** to zoom with **OpenSCAD (Left-drag orbit)**: Shift+middle drag or the wheel zooms too.
- **Shift+Alt+right drag** to zoom with **Alias (Shift+Alt mouse navigation)**: the wheel zooms too.

To have Firefox pass Shift+right-click to the page, open `about:config`, search for
`dom.event.contextmenu.shift_suppresses_event` and set it to `false`. It takes effect at once,
without a restart. It applies to every website, though: Shift+right-click will no longer get
past pages that block right-click. Firefox Sync doesn't copy it, so set it on each computer.
Setting it back to `true` undoes it.

## Name and compatibility

The desktop executable is `solidcraft`, the CLI is `solidcraft-cli`, and designs are saved as
`.sc`. PencilCAD is based on SolidCraft and keeps its names here, for the `SOLIDCRAFT_*`
environment variables, the settings folders and the `solidcraft` MCP server too, so designs, scripts
and settings work in both. Older file extensions still open: see the
[compatibility notes](https://github.com/frinaldi69/PencilCAD/blob/main/docs/compatibility.md).
