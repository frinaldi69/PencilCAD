# Input sources

**Rule: never normalize away where input came from.** A mouse, a pen, a pen's eraser and a finger are different tools. Keep the source and everything the platform reports about each contact, so tools and navigation can treat each one differently, now and on platforms still to come.

## The stream

egui gets its usual events for widgets. Beside them, each platform fills a raw pointer stream and hands it to the app before each frame. The types live in `crates/ui-egui/src/input_sources.rs`:

- `PointerEvent`: `source` (mouse, pen, eraser, touch, unknown), the platform's pointer `id`, `is_primary`, `phase` (down, move, up, cancel, hover enter, hover leave), `buttons` and the `button` that changed, `on_canvas`, and a `Sample`: position in canvas points, timestamp, pressure, tangential pressure, tilt (x/y degrees and altitude/azimuth radians), twist and contact width and height. Each event also carries its coalesced and predicted samples. A reading the platform doesn't have is `None`. The app never fills in a guess.
- `PointerFrame`: one frame's events, the egui touches whose source the platform named (`touch_sources`), the gestures made with the pen itself (`pen_gestures`: a double tap on its side, a squeeze), whether every contact was lost (window blur, page hidden), and how many events were dropped.
- `Pointers` (`SolveApp::pointers`) follows the contacts from frame to frame: which are down, whether a pen tip is down, and the latest source. Pen and finger taps (`pencil::PlatformTaps`) are worked out from it.

The input is hostile. An event whose position is not finite is dropped. Every other reading is clamped to its documented range. A frame holds at most `MAX_EVENTS` moves plus `MAX_STATE_EVENTS` downs, ups and cancels, so a contact's start and end survive a flood. If even an end doesn't fit, the frame is marked lost and every contact is let go, so no contact stays reported down. Each event keeps at most `MAX_SAMPLES` coalesced and `MAX_PREDICTED` predicted samples.

## What each platform provides

| | Web (`apps/solidcraft-web/src/pointer_stream.rs`) | Desktop (`apps/solidcraft/src/winit_pointers.rs`) | iPad (the same file, and `hover.rs` and `pencil.rs` in `apps/solidcraft-ios/src`) |
|---|---|---|---|
| Mouse | yes, with buttons | yes, with buttons | no: a trackpad's click is a touch |
| Touch | yes, with pressure and contact size | yes, with force | yes |
| Pen | tip, eraser, pressure, tangential pressure, tilt, altitude/azimuth, twist, hover | X11: tip, eraser device, pressure, tilt and buttons through XInput2; elsewhere not from winit 0.30 (see below) | Apple Pencil: tip, pressure, altitude, hover, double tap, squeeze |
| Coalesced / predicted samples | yes, where the browser has them | coalesced: a frame's moves of one pointer are joined into one move, as a browser does; predicted: no | coalesced: as on the desktop; predicted: no |

The web app reads the canvas's PointerEvents (`pointerdown`, `pointermove`, `pointerup`, `pointercancel`, `pointerover`, `pointerleave`, `getCoalescedEvents`, `getPredictedEvents`) in the window's capture phase, before eframe's listeners run a frame. It also reads Safari's `touchType` to tell which egui touches are an Apple Pencil's. The canvas has `touch-action: none`, so the browser doesn't take pen or finger gestures for scrolling or zooming the page. Button tracking for eframe (`mouse_buttons.rs`) is a separate problem and stays there.

The desktop app gets every main-window event from eframe (`App::repaint_on_window_event`). winit 0.30 has no pen events. On Windows a pen's `WM_POINTER` messages arrive as touches, with the pen's pressure as their force. On macOS a tablet pen moves the mouse, and Wayland's tablet protocol isn't read. So there the pen's tilt, twist, barrel buttons, eraser and hover are missing, and on Windows a pen shows up as a touch. Fixing that needs native pen input, without patching winit or egui.

On X11 (and XWayland, the default on KDE and GNOME) the mouse and pen come from `apps/solidcraft/src/x11_pointers.rs`. It opens its own X connection and selects motion and button events on the main window for every slave pointer device, because winit only sees the master pointer, where a pen and a mouse are one device. Each event keeps its device: a pen or eraser when XInput's device type says `TABLET`, `STYLUS` or `ERASER`, or the device has an absolute `Abs Pressure` axis and X doesn't call it a touchpad (`TOUCHPAD`, or `TOUCH` for a tablet's finger surface), and the mouse otherwise. Pressure is the pressure axis over its range, tilt is the tilt axes in degrees. Touchscreens stay with winit's touch events, and egui still gets its pointer from winit, so egui sees the pen as the mouse, like the web app's egui does. If the X server refuses any of it, the stream takes winit's mouse events as before.

The iPad app reads winit's touches through the desktop app's reader. winit gives a touch an angle only when iOS says that it is an Apple Pencil's, and that is how the reader knows a pen there. winit has no hover events, so the app adds a hover recognizer of its own to the window's view, and a pencil interaction for the double tap and the squeeze. Its `raw_input_hook` hands the frame over twice: first to `SolveApp::tablet_input_hook`, which makes egui's pointer and touch events again from it, then as everywhere to `raw_input_hook_with_input`.

## Behaviour that reads the source

- Pen selection uses the reported source, with Pencil mode on or off: taps toggle picks, empty taps clear, and double-taps select the whole body or sketch (`pencil.rs`, `viewport.rs`). Pencil mode controls finger navigation and double-taps. Pen presses and lifts, fingers going down and mirrored pen touches all come from the stream.
- Palm rejection (Pencil mode only): one touch that lands while the pen tip is down is a palm. It doesn't click, it doesn't move the view, and it isn't a finger tap, until it lifts. If a second touch lands while that palm is still down, both become fingers of one gesture, so two fingers still pan and pinch-zoom the view while the pen stays down. A palm that landed on a panel can't take the view this way. With Pencil mode off nothing changes.
- Sketch entry (`pencil::sketch_stroke`): with no tool or sketch open, a bare pen tip can start drawing on a picked planar face or visible plane. The pen starts drawing when egui recognizes a drag. Short taps still select. The first stroke becomes a line, and the view turns to face the sketch after lift. A stroke that starts in empty space still box-selects, even if it crosses a face later. This works without Pencil mode.
- A tablet (`SolveApp::tablet`, set by the iPad app; `tablet_input.rs`) has no mouse, so a pen and fingers share egui's pointer:
  - The pen always gets it. A finger that had it gives it up without a click, and one finger that was on the screen when the pen landed is the hand that holds the pen: it is left out until it lifts. (A palm that lands later is Pencil mode's.)
  - The first pen contact turns Pencil mode on, once. From then on no finger taps in the view while a tool is open, so only the pen draws.
  - Two fingers that land together press nothing. They pan and pinch-zoom the view in a tool or a dialog too, with or without a pen, and tapped together they right-click between them.
  - A pen or a finger held still right-clicks when it lifts, where elsewhere it opens Select Other, which the menu has too. In a dialog that wants a pick it still opens Select Other. A tool keeps the pen's hold as its click.
  - Without a pen, one finger is the tool's pointer. In a dialog it picks with taps and drags handles, and a drag anywhere else turns the view.
  - A finger's taps add to the selection and take out of it, as a pen's do, since nothing holds Shift.
  - A finger that slides on a list whose rows take the drags (the Browser, the History) scrolls it, and a flicked list runs on (`ui_kit::finger_scroll`). Held still first, the finger drags the row; the pen does at once.
  - A finger clicks as long as it slides no further than a pen may, and a tap near the last one is a second tap in the same place.
  - A double tap on the pen's side is Undo, by Undo's own key: it takes back what that key would, and leaves the tool in hand. A squeeze changes to the sketch's Trim tool and, from Trim, back to the tool before (`pen_buttons::gestures`). Neither does anything while the tip is on the screen. A tap of the tip in the same frame is done first.
  - What is small (vertices, edges, curves, constraints, values, handles, buttons) is taken from further away than with a mouse, by a pen and more so by a finger, and looks the same (`tablet_input::reach`). A pick widens in steps, so what lies right under the tip still comes first.
- Mouse behaviour is the same as before. egui's events for the mouse are untouched.

## Adding a platform (Android, a native pen)

1. Read the platform's own events (MotionEvent tool types and axes on Android) and build one `PointerEvent` per event, with positions in egui points.
2. Set `source` from the platform's own device type. Never infer it from position or timing. Use `Unknown` when the platform doesn't say.
3. Leave readings the platform doesn't have as `None`. Don't pass a platform's default value off as a reading.
4. Push each event into a `PointerFrame` (it sanitizes and caps). If the platform also turns contacts into egui touches, name their sources with `note_touch_source`. Add a gesture made with the pen itself (a double tap on its side, a squeeze) with `note_pen_gesture`. Set `lost` when contacts end without being heard.
5. Hand the frame over before each frame: `SolveApp::raw_input_hook_with_input`. Every app uses it, so Pencil mode, pen button jobs and the pen tip's click distance behave the same everywhere. On a tablet set `SolveApp::tablet` and call `tablet_input_hook` first.
6. Add conversion tests with synthetic platform events next to the platform's reader, as `pointer_stream.rs` and `winit_pointers.rs` do.

## Discovering pen buttons

Pointer Events describe each event's held buttons, not the buttons a pen could have. A hover
press with `buttons=2` or `4` and pressure zero is still evidence of a barrel button. The raw pen
listener requests a frame itself: eframe listens to compatibility mouse movement and recognised
mouse buttons, so a pen-only hover event must not wait for the next tip tap to drain the queue. Eraser bits
alone do not prove contact: an eraser with zero pressure can hover too. Some platforms report an
eraser button only when the tip touches, so there is no earlier pointer event to discover.

There is no browser-wide button inventory in Pointer Events. Its `persistentDeviceId` can
identify a pen within a browsing session, but does not enumerate capabilities.
[InputDeviceCapabilities](https://wicg.github.io/input-device-capabilities/) describes touch
compatibility events and scrolling, without a pen button list. See the
[Pointer Events interface](https://www.w3.org/TR/pointerevents4/).

Preferences offers **Detect my pen** when the host exposes WebHID. It asks the user to choose a
digitizer (`usagePage=0x0D`), then reads WebHID's parsed descriptor collections from every
returned interface. A touch interface can be listed before the pen interface on the same device. It never calls
`open`, receives input reports, sends reports, or uses vendor/product IDs. Input report usages
Barrel Switch (0x44), Secondary Barrel Switch (0x5A), Eraser (0x45), Invert (0x3C), In Range
(0x32), and Tip Pressure (0x30) describe capabilities before a button is pressed. Padding, finger and puck collections do not count as pen capabilities. A digitizer descriptor can describe several compatible pens;
these are supported capabilities, not proof that the pen in hand has every button. In Range
support is not proof of hover. Descriptor discovery never manufactures a last pen sample.

WebHID is an optional Chromium desktop capability (Chrome and Edge); browser policy and device
permissions can prevent detection. Linux uses hidraw; device permissions can limit access.
Chromium has no blanket Digitizers-page blocklist rule. Windows gives Raw Input Manager
exclusive input access to pen digitizers, so direct input reports cannot be relied on. Its HID
backend falls back to a handle with no read/write access and still obtains preparsed descriptor
information. Descriptor discovery does not need input access or an open WebHID connection.
If the selected interface exposes no pen usages, Preferences says it could not read a pen
descriptor; it never guesses from the device's name or a vendor interface.

Sources checked on 2026-12-03:

- [Chrome WebHID documentation](https://developer.chrome.com/docs/capabilities/hid)
- [USB HID Digitizer usage definitions](https://www.usb.org/sites/default/files/hut1_21_0.pdf)
- [WebHID blocklist](https://github.com/whatwg/hid/blob/main/blocklist.txt)
- [Chromium Windows HID enumeration and OpenDevice fallback](https://chromium.googlesource.com/chromium/src/+/main/services/device/hid/hid_service_win.cc)
- [Windows exclusive HID clients](https://learn.microsoft.com/en-us/windows-hardware/drivers/hid/hid-architecture#hid-clients-supported-in-windows)
- [WebHID discussion of Windows digitizer access](https://github.com/whatwg/hid/issues/125)

For a future native implementation, libinput's `libinput_tablet_tool_has_button(tool,
BTN_STYLUS)` and `BTN_STYLUS2` report supported barrel buttons before their first press, once
the tool enters proximity. `libinput_tablet_tool_get_type` identifies an eraser tool; eraser
button mode capabilities can distinguish firmware buttons that virtually invert the pen.
These capabilities still depend on what the driver and tool expose. No native discovery path
is implemented here. See [libinput tablet events](https://wayland.freedesktop.org/libinput/doc/latest/api/group__event__tablet.html)
and [tablet eraser buttons](https://wayland.freedesktop.org/libinput/doc/latest/tablet-support.html).
