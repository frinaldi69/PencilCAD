//! The on-screen keyboard on a tablet or a phone (#24022). A field that takes the keyboard by
//! itself (a sketch tool's value box, a dialog's first value) asks the platform for text input,
//! and on a touch screen that brings up the system keyboard over half the screen. While the app
//! is used with a finger or a pen, a focused field asks for nothing until you tap it; then a
//! value field gets the number pad under it, and any other text field the system keyboard. The
//! pad's Keyboard key hands that field over to the system keyboard. A mouse keeps today's
//! behaviour, and so does a hardware keyboard (its keys still reach the focused field).
//!
//! The pad's keys reach the field as the keys they stand for, next frame, so every field edits
//! as if they were typed. The sketch dimension box draws its own pad (`dim_view`).
//!
//! A value box in the view goes along with the shape as its value grows, so its pad is in a corner
//! of the view, where it stays. Enter goes from a typed box of a shape being drawn to its next one,
//! as Tab does on a keyboard, and places the shape once they all are.
//!
//! The tap that brings up the pad selects the whole value, so the first key replaces it. The next
//! tap in the field places the cursor.

use egui::{Event, Key, Modifiers, Pos2, Rect, Vec2, vec2};

use crate::SolveApp;
use crate::input_sources::Source;
use crate::ui_kit::{Container, PadKey, Surface};
use solidcraft_theme::Tokens;

/// How wide the pad's keys are together: four that a fingertip can hit.
const PAD_WIDTH: f32 = 220.0;
/// The pad's size before it is first drawn, a little more than it takes.
const PAD_SIZE: Vec2 = vec2(PAD_WIDTH + 12.0, 8.0 * 44.0);

#[derive(Clone, Copy, Default)]
struct State {
    /// The focused field tapped with a finger or a pen: it may have its pad or the keyboard.
    tapped: Option<egui::Id>,
    /// Its first tap isn't over yet: that one selects the whole value.
    first: bool,
    /// The value field whose pad gave way to the system keyboard.
    keyboard: Option<egui::Id>,
    /// egui's focus rule from before the pad showed: a tap on the pad keeps the field's keyboard.
    surrender_before: Option<egui::SurrenderFocusOn>,
    /// The field whose pad shows, and where the pad is.
    pad: Option<(egui::Id, Pos2)>,
}

fn state_id() -> egui::Id {
    egui::Id::unique("sc_touch_keyboard")
}

/// Let the focused field `id` have the system keyboard, as if it had been tapped (the dimension
/// box's own pad handing over).
pub(crate) fn allow(ctx: &egui::Context, id: egui::Id) {
    ctx.data_mut(|data| data.get_temp_mut_or_default::<State>(state_id()).tapped = Some(id));
}

/// After the frame: the number pad under a tapped value field, and no system keyboard for a
/// field that hasn't been tapped, while the app is used with a finger or a pen.
pub(crate) fn hold(app: &mut SolveApp, ctx: &egui::Context) {
    let mut s = ctx.data(|data| data.get_temp::<State>(state_id())).unwrap_or_default();
    let by_hand = matches!(app.pointers.latest(), Some((Source::Touch | Source::Pen, _)));
    let focused = ctx.memory(|memory| memory.focused());
    if let (Some((from, at)), Some(to)) = (s.pad, focused)
        && from != to
        && shape_box(app, from).is_some()
        && shape_box(app, to).is_some()
    {
        // The pad stays for the shape's next box.
        (s.tapped, s.pad) = (Some(to), Some((to, at)));
    }
    s.tapped = s.tapped.filter(|id| Some(*id) == focused);
    s.first &= s.tapped.is_some();
    s.keyboard = s.keyboard.filter(|id| Some(*id) == focused);
    let mut pad = None;
    if let Some(id) = focused.filter(|_| by_hand) {
        // Not `read_response`: working out a response gives up the field's keyboard on a press
        // elsewhere, a press on the pad included.
        let drawn = |widgets: &egui::WidgetRects| widgets.get(id).map(|w| w.rect);
        let (now, before) = ctx.viewport(|v| (drawn(&v.this_pass.widgets), drawn(&v.prev_pass.widgets)));
        let field = now.or(before);
        // A sketch tool's box gets out from under the pointer as it is pressed: the press is where
        // it was, and the lift is its click.
        let on_field = |p: Pos2| [now, before].into_iter().flatten().any(|rect| rect.contains(p));
        let tap = ctx.input(|i| (i.pointer.any_pressed() || i.pointer.any_released()).then(|| i.pointer.interact_pos()).flatten());
        let clicked = ctx.interaction_snapshot(|i| i.clicked) == Some(id);
        if tap.is_some_and(on_field) || clicked {
            s.first |= s.tapped != Some(id);
            s.tapped = Some(id);
        }
        let value = shape_box(app, id).is_some() || crate::ui_kit::focused_value_field(ctx) == Some(id);
        let wants_pad = s.tapped == Some(id) && s.keyboard != Some(id) && value;
        if wants_pad && clicked && std::mem::take(&mut s.first) {
            app.synthetic.extend(press(Key::A, Modifiers::COMMAND));
            // egui keeps a key's modifiers until it hears of others: the next tap would have them.
            app.synthetic.push(Event::ModifiersChanged(ctx.input(|i| i.modifiers)));
        }
        if let Some(field) = field.filter(|_| wants_pad) {
            let last = s.pad.filter(|(of, _)| *of == id).map(|(_, at)| at);
            let (key, rect) = show_pad(ctx, pad_at(app, ctx, id, field, last));
            // What a press may land on and leave the field its keyboard.
            pad = Some([Some(rect), now, before]);
            s.pad = Some((id, rect.min));
            if key == Some(PadKey::Keyboard) {
                s.keyboard = Some(id);
            }
            let typed = shape_box(app, id).zip(app.tool.as_ref()).filter(|(i, tool)| tool.dims.get(*i).is_some_and(|value| value.locked));
            let goes_on = typed.is_some_and(|(_, tool)| tool.dims.iter().any(|value| !value.locked));
            app.synthetic.extend(match key {
                Some(PadKey::Enter) if goes_on => press(Key::Tab, Modifiers::NONE),
                key => key.map(pad_events).unwrap_or_default(),
            });
        }
        if s.tapped != Some(id) || pad.is_some() {
            ctx.output_mut(|o| o.ime = None);
        }
    }
    s.pad = s.pad.filter(|_| pad.is_some());
    // While the pad shows, a press on it doesn't take the keyboard from the field; a press
    // anywhere else does, as egui's own rule would.
    match (pad.is_some(), s.surrender_before) {
        (true, None) => {
            s.surrender_before = Some(ctx.options(|o| o.input_options.surrender_focus_on));
            ctx.options_mut(|o| o.input_options.surrender_focus_on = egui::SurrenderFocusOn::Never);
        }
        (false, Some(before)) => {
            s.surrender_before = None;
            ctx.options_mut(|o| o.input_options.surrender_focus_on = before);
        }
        _ => {}
    }
    if let (Some(kept), Some(id)) = (pad, focused)
        && let Some(p) = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten())
        && !kept.into_iter().flatten().any(|rect: Rect| rect.contains(p))
    {
        ctx.memory_mut(|memory| memory.surrender_focus(id));
    }
    ctx.data_mut(|data| data.insert_temp(state_id(), s));
}

/// Which value box of the shape being drawn `id` is.
fn shape_box(app: &SolveApp, id: egui::Id) -> Option<usize> {
    let boxes = app.tool.as_ref()?.dims.len();
    (0..boxes).find(|i| crate::sketch_dims::box_id(*i) == id)
}

fn pad_area() -> egui::Id {
    egui::Id::unique("sc_number_pad_area")
}

/// Where the pad of `field` goes: where it was (`last`) while that leaves the field in view; for a
/// box in the view in a lower corner, clear of the panels, the left one unless the box is there;
/// else under the field (above it when there's no room below), kept on screen.
fn pad_at(app: &SolveApp, ctx: &egui::Context, id: egui::Id, field: Rect, last: Option<Pos2>) -> Pos2 {
    let size = ctx.memory(|m| m.area_rect(pad_area())).map_or(PAD_SIZE, |r| r.size());
    let screen = ctx.content_rect();
    let clear = |at: &Pos2| {
        let pad = Rect::from_min_size(*at, size);
        !pad.intersects(field) && screen.expand(1.0).contains_rect(pad)
    };
    let in_view = shape_box(app, id).is_some() || crate::ui_kit::canvas_value_fields(ctx).iter().any(|(of, _)| *of == id);
    let corner = app.viewport.layout.as_ref().filter(|_| in_view).and_then(|layout| {
        let view = layout.viewport;
        [view.left_bottom() - vec2(0.0, size.y), view.right_bottom() - size]
            .map(|at| crate::dim_view::kept_in_usable(at, size, Some(layout.drawable), layout.usable.as_ref()))
            .into_iter()
            .find(clear)
    });
    last.filter(clear).or(corner).unwrap_or_else(|| {
        let gap = Tokens::get().space_4;
        let below = field.bottom() + gap;
        let y = if below + size.y <= screen.bottom() { below } else { (field.top() - gap - size.y).max(screen.top()) };
        Pos2::new(field.left().min(screen.right() - size.x).max(screen.left()), y)
    })
}

/// The pad at `at`; the key tapped, and where the pad is.
fn show_pad(ctx: &egui::Context, at: Pos2) -> (Option<PadKey>, Rect) {
    let t = Tokens::get();
    let shown = Container::new(ctx, Surface::Popup).area(pad_area()).fixed_pos(at).order(egui::Order::Foreground).show(ctx, |ui| {
        let frame = Container::popup_frame(ui.style()).fill(t.dialog_body).inner_margin(t.space_4);
        Container::show_backing(ui, frame, |ui| {
            ui.set_width(PAD_WIDTH);
            crate::ui_kit::number_pad(ui).0
        })
        .inner
    });
    (shown.inner, shown.response.rect)
}

fn press(key: Key, modifiers: Modifiers) -> Vec<Event> {
    [true, false].map(|pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }).to_vec()
}

/// The keys a pad key stands for.
fn pad_events(key: PadKey) -> Vec<Event> {
    match key {
        PadKey::Insert(text) => vec![Event::Text(text.to_owned())],
        PadKey::Backspace => press(Key::Backspace, Modifiers::NONE),
        PadKey::Clear => [press(Key::A, Modifiers::COMMAND), press(Key::Backspace, Modifiers::NONE)].concat(),
        PadKey::Enter => press(Key::Enter, Modifiers::NONE),
        PadKey::Cancel => press(Key::Escape, Modifiers::NONE),
        PadKey::Keyboard => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use crate::dialogs::Kind;
    use crate::input_sources::{Phase, PointerEvent, PointerFrame, Source};
    use crate::scenario::Harness;
    use serde_json::json;

    /// A finger lands on the screen (only the platform's pointer stream says so).
    fn finger(h: &mut Harness) {
        let mut frame = PointerFrame::default();
        for phase in [Phase::Down, Phase::Up] {
            frame.push(PointerEvent::new(Source::Touch, 7, phase, egui::pos2(4.0, 4.0), 0.0));
        }
        h.frame_with_input(vec![], frame);
    }

    fn pad_key(label: &str) -> Option<[f32; 2]> {
        let suffix = format!(":{label}");
        solidcraft_ui_registry::handles("dialog:button:").into_iter().find(|(k, _)| k.ends_with(&suffix)).map(|(_, at)| [at.x, at.y])
    }

    fn distance(h: &Harness) -> Option<String> {
        match &h.app.dialog.as_ref()?.kind {
            Kind::Extrude { distance, .. } => Some(distance.clone()),
            _ => None,
        }
    }

    /// With a finger, a dialog's value field asks for no system keyboard until it is tapped;
    /// tapped, it gets the number pad, whose keys type into it as typing would, and Keyboard hands
    /// it to the system keyboard. With a mouse the field asks for the keyboard as before.
    #[test]
    fn a_tapped_value_field_types_on_the_number_pad_and_asks_for_no_keyboard_before() {
        crate::dim_view::cancel();
        let mut h = Harness::new();
        h.app.home.open = false;
        h.app.run("sketch.create", json!({"plane":"XY"})).unwrap();
        h.app.run("sketch.rectangle.two_point", json!({"p0":[0,0],"p1":[50,30]})).unwrap();
        h.app.run("sketch.finish", json!({})).unwrap();
        h.call("ui.prefs", json!({"value_boxes_in_view": false}));
        h.call("ui.view", json!({"view":"top"}));
        h.call("ui.view", json!({"view":"fit"}));
        h.step(&json!({"start":"solid.extrude"})).unwrap();
        h.frames(8);
        if h.app.dialog.as_ref().is_some_and(|d| d.items().is_empty()) {
            h.step(&json!({"click": {"world": [15, 10, 0]}})).unwrap();
        }
        crate::test_support::click(&mut h, "dialog:Distance");
        h.frames(2);
        assert!(h.output.ime.is_some() && pad_key("8").is_none(), "a mouse: the keyboard, no pad");
        finger(&mut h);
        h.frames(2);
        assert!(h.output.ime.is_none() && pad_key("8").is_none(), "a finger: nothing until the field is tapped");
        crate::test_support::click(&mut h, "dialog:Distance");
        h.frames(2);
        assert!(h.output.ime.is_none() && pad_key("8").is_some(), "tapped: the pad, still no system keyboard");
        assert_eq!(h.ctx.input(|i| i.modifiers), egui::Modifiers::NONE, "the key that selected the whole value is let go");
        for (label, reads) in [("3", "3"), ("4", "34"), ("Clear", ""), ("1", "1"), ("2", "12")] {
            let at = pad_key(label).unwrap_or_else(|| panic!("the pad's {label} key"));
            h.step(&json!({"click": at})).unwrap();
            h.frames(1);
            assert_eq!(distance(&h).as_deref(), Some(reads), "after {label}: the first key replaces the value");
        }
        let at = pad_key("Keyboard").expect("the pad's Keyboard key");
        h.step(&json!({"click": at})).unwrap();
        h.frames(2);
        assert!(h.output.ime.is_some() && pad_key("8").is_none(), "Keyboard: the system keyboard instead of the pad");
        assert_eq!(distance(&h).as_deref(), Some("12"), "the field kept its value and the keyboard");
    }
}
