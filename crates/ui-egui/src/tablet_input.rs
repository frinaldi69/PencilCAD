//! A tablet's contacts as egui's one pointer, for a platform that reports every contact as a
//! touch and says which are a pen's (the iPad app, docs/input-sources.md).
//!
//! egui-winit gives egui's pointer to whichever contact lands first, so a hand resting on the
//! screen would keep the pen from it. [`TabletInput::apply`] makes the frame's pointer and touch
//! events again from the platform's own stream (`input_sources`):
//!
//! - The pen always has the pointer: a finger that had it gives it up without a click. The pen is
//!   no egui touch, as in the web app, so navigation, which follows the touches, never takes it
//!   for a finger. Held over the screen it moves the pointer.
//! - Every finger is an egui touch, and the first one down has the pointer while no pen is down.
//! - A second finger that lands right after the first makes a gesture of both, which presses
//!   nothing. The two tapped together are a right-click between them.
//! - One finger already on the screen as the pen lands is the hand that holds it: it is left out
//!   until it lifts. (One that lands while the pen is down is Pencil mode's palm, `pencil`.)
//!
//! What is small on the screen is also easier to hit than with a mouse, and looks the same: see
//! [`reach`].

use std::cell::Cell;
use std::collections::VecDeque;

use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, TouchDeviceId, TouchId, TouchPhase, vec2};

use crate::input_sources::{MAX_CONTACTS, Phase, PointerEvent, PointerFrame, Source};

/// How far a finger may slide and still be held still, in points: a fingertip rolls as it lands.
const STILL: f32 = 12.0;
/// The longest time between two fingers' landings that makes one gesture of them, in seconds.
const TOGETHER: f64 = 0.35;
/// The longest a two-finger tap lasts, from the first landing to the last lift, in seconds.
const TAP: f64 = 0.5;
/// [`reach`] for a pen, whose tip shakes a little and hides nothing.
const PEN_REACH: f32 = 1.4;
/// [`reach`] for a finger, which covers what it points at.
const FINGER_REACH: f32 = 2.2;
/// How far from a button a mouse still presses it: egui's own distance, in points.
const WIDGET_RADIUS: f32 = 5.0;

thread_local! {
    static REACH: Cell<f32> = const { Cell::new(1.0) };
}

/// How much further than from a mouse something small on the screen (a vertex, an edge, a curve, a
/// constraint, a button) is picked from, for the contact that has or last had the pointer. 1 where
/// there is a mouse.
pub(crate) fn reach() -> f32 {
    REACH.with(Cell::get)
}

/// A finger on the screen.
#[derive(Clone, Copy, Debug)]
struct Finger {
    id: i64,
    start: Pos2,
    at: Pos2,
    since: f64,
    /// It hasn't slid since it landed.
    still: bool,
}

/// Two fingers that landed together and may still be a tap.
#[derive(Clone, Copy, Debug)]
struct Pair {
    ids: [i64; 2],
    middle: Pos2,
    since: f64,
}

/// The contacts on the screen and who has egui's pointer, followed from frame to frame.
#[derive(Debug, Default)]
pub struct TabletInput {
    /// The pen whose tip is down. It has the pointer.
    pen: Option<i64>,
    /// The finger that has the pointer.
    pointer: Option<i64>,
    fingers: Vec<Finger>,
    /// Fingers left out until they lift: the hand that holds the pen.
    hands: Vec<i64>,
    pair: Option<Pair>,
    /// What the next frames get: a right-click, a step a frame as a mouse makes it, and after a
    /// lift that nothing points any more. (The interface looks for the pointer where a press ends
    /// in the frame it ends in.)
    coming: VecDeque<Vec<Event>>,
    /// This frame took back a press that egui had from an earlier one.
    took_back: bool,
}

/// An event egui-winit makes of a touch. A tablet has no other source of them.
fn of_a_touch(event: &Event) -> bool {
    matches!(event, Event::Touch { .. } | Event::PointerMoved(_) | Event::PointerButton { .. } | Event::PointerGone)
}

fn button(pos: Pos2, button: PointerButton, pressed: bool, modifiers: Modifiers) -> Event {
    Event::PointerButton { pos, button, pressed, modifiers }
}

/// Let go of a press at `pos` so far from it that nothing takes it for a click, as
/// `window_chrome::release_stale_input` does.
fn give_up(pos: Pos2, modifiers: Modifiers, out: &mut Vec<Event>) {
    let away = pos + vec2(1000.0, 1000.0);
    out.extend([Event::PointerMoved(away), button(away, PointerButton::Primary, false, modifiers), Event::PointerGone]);
}

fn touch(id: i64, phase: TouchPhase, pos: Pos2, force: Option<f32>) -> Event {
    // The platform's own bits, so every contact keeps an id of its own.
    Event::Touch { device_id: TouchDeviceId(0), id: TouchId(u64::from_ne_bytes(id.to_ne_bytes())), phase, pos, force }
}

impl TabletInput {
    /// Make this frame's pointer and touch events again from `frame`. Call it before anything else
    /// reads or changes them. Returns whether a finger's press was taken back: what it began since
    /// it landed is not to be.
    pub(crate) fn apply(&mut self, ctx: &egui::Context, raw: &mut RawInput, frame: &PointerFrame) -> bool {
        let modifiers = raw
            .events
            .iter()
            .rev()
            .find_map(|e| if let Event::ModifiersChanged(modifiers) = e { Some(*modifiers) } else { None })
            .unwrap_or_else(|| ctx.input(|i| i.modifiers));
        let at = raw.events.iter().position(of_a_touch).unwrap_or(raw.events.len());
        raw.events.retain(|e| !of_a_touch(e));
        let at = at.min(raw.events.len());
        let made = self.events(frame, modifiers);
        raw.events.splice(at..at, made);
        if reach() == 1.0 {
            // Until a pen shows, what is drawn is ready for a finger.
            REACH.with(|reach| reach.set(FINGER_REACH));
        }
        let radius = WIDGET_RADIUS * reach();
        if ctx.global_style().interaction.interact_radius != radius {
            ctx.global_style_mut(|style| style.interaction.interact_radius = radius);
        }
        if !self.coming.is_empty() {
            ctx.request_repaint();
        }
        std::mem::take(&mut self.took_back)
    }

    /// Right-click at `pos` from the next frame on.
    pub(crate) fn right_click(&mut self, pos: Pos2, modifiers: Modifiers) {
        self.coming.extend([
            vec![Event::PointerMoved(pos), button(pos, PointerButton::Secondary, true, modifiers)],
            vec![button(pos, PointerButton::Secondary, false, modifiers)],
            vec![Event::PointerGone],
        ]);
    }

    fn events(&mut self, frame: &PointerFrame, modifiers: Modifiers) -> Vec<Event> {
        let mut out = self.coming.pop_front().unwrap_or_default();
        if frame.events.iter().any(|e| e.phase == Phase::Down) {
            // The next contact comes after the whole click.
            out.extend(self.coming.drain(..).flatten());
        }
        for e in &frame.events {
            match e.source {
                Source::Pen | Source::Eraser => self.pen(e, modifiers, &mut out),
                Source::Touch => self.finger(e, modifiers, &mut out),
                Source::Mouse | Source::Unknown => {}
            }
        }
        if frame.lost {
            // No lift will be heard, and what egui holds down is let go when the focus returns.
            *self = Self::default();
        }
        out
    }

    fn pen(&mut self, e: &PointerEvent, modifiers: Modifiers, out: &mut Vec<Event>) {
        let pos = e.sample.pos;
        let mine = self.pen == Some(e.id);
        REACH.with(|reach| reach.set(PEN_REACH));
        match e.phase {
            Phase::Down => {
                if self.pen.replace(e.id).is_some() {
                    // Its lift was never heard.
                    give_up(pos, modifiers, out);
                }
                self.pair = None;
                self.take_pointer(modifiers, out);
                if let [hand] = self.fingers.as_slice() {
                    out.push(touch(hand.id, TouchPhase::Cancel, hand.at, None));
                    self.hands.push(hand.id);
                    self.fingers.clear();
                }
                out.extend([Event::PointerMoved(pos), button(pos, PointerButton::Primary, true, modifiers)]);
            }
            // The joined samples end with the event's own.
            Phase::Move if mine && !e.coalesced.is_empty() => out.extend(e.coalesced.iter().map(|s| Event::PointerMoved(s.pos))),
            Phase::Move if mine => out.push(Event::PointerMoved(pos)),
            Phase::Up if mine => {
                self.pen = None;
                self.lift(pos, modifiers, out);
            }
            Phase::Cancel if mine => {
                self.pen = None;
                give_up(pos, modifiers, out);
            }
            // Over the screen, with nobody holding the pointer.
            Phase::Enter | Phase::Move if self.pen.is_none() && self.pointer.is_none() => out.push(Event::PointerMoved(pos)),
            Phase::Leave if self.pen.is_none() && self.pointer.is_none() => out.push(Event::PointerGone),
            _ => {}
        }
    }

    /// The contact that has the pointer lifts at `pos`.
    fn lift(&mut self, pos: Pos2, modifiers: Modifiers, out: &mut Vec<Event>) {
        out.extend([Event::PointerMoved(pos), button(pos, PointerButton::Primary, false, modifiers)]);
        self.coming.push_back(vec![Event::PointerGone]);
    }

    /// The finger that has the pointer loses it, and its press does nothing.
    fn take_pointer(&mut self, modifiers: Modifiers, out: &mut Vec<Event>) {
        let Some(finger) = self.pointer.take().and_then(|id| self.fingers.iter().find(|f| f.id == id)) else { return };
        let its_press = |e: &Event| matches!(e, Event::PointerButton { pos, pressed: true, .. } if *pos == finger.start);
        if let Some(i) = out.iter().rposition(its_press) {
            // It landed in this very frame, so nothing has seen the press. The move there stays:
            // it says that the finger is over the view.
            out.remove(i);
        } else {
            give_up(finger.at, modifiers, out);
            self.took_back = true;
        }
    }

    fn finger(&mut self, e: &PointerEvent, modifiers: Modifiers, out: &mut Vec<Event>) {
        let (id, pos, now) = (e.id, e.sample.pos, e.sample.time);
        let ends = matches!(e.phase, Phase::Up | Phase::Cancel);
        if let Some(i) = self.hands.iter().position(|hand| *hand == id) {
            if ends {
                self.hands.swap_remove(i);
            }
            return;
        }
        let mut known = self.fingers.iter().position(|f| f.id == id);
        if e.phase == Phase::Down
            && let Some(i) = known.take()
        {
            // A new contact under the id of one whose lift was never heard.
            if self.pointer == Some(id) {
                self.take_pointer(modifiers, out);
            }
            self.fingers.swap_remove(i);
        }
        match (e.phase, known) {
            (Phase::Down, None) if self.fingers.len() < MAX_CONTACTS => {
                let first = match self.fingers.as_slice() {
                    [first] if now - first.since <= TOGETHER => Some(*first),
                    _ => None,
                };
                if first.is_some() && self.pointer.is_some() {
                    self.take_pointer(modifiers, out);
                    self.coming.push_back(vec![Event::PointerGone]);
                }
                self.pair = first.filter(|first| first.still).map(|first| Pair {
                    ids: [first.id, id],
                    middle: first.start + (pos - first.start) / 2.0,
                    since: first.since,
                });
                if self.fingers.is_empty() && self.pen.is_none() {
                    self.pointer = Some(id);
                    REACH.with(|reach| reach.set(FINGER_REACH));
                    out.extend([Event::PointerMoved(pos), button(pos, PointerButton::Primary, true, modifiers)]);
                }
                self.fingers.push(Finger { id, start: pos, at: pos, since: now, still: true });
                out.push(touch(id, TouchPhase::Start, pos, e.sample.pressure));
            }
            (Phase::Move, Some(i)) => {
                if let Some(finger) = self.fingers.get_mut(i) {
                    finger.at = pos;
                    finger.still &= finger.start.distance(pos) <= STILL;
                    if !finger.still {
                        self.pair = None;
                    }
                }
                if self.pointer == Some(id) {
                    out.push(Event::PointerMoved(pos));
                }
                out.push(touch(id, TouchPhase::Move, pos, e.sample.pressure));
            }
            (Phase::Up | Phase::Cancel, Some(i)) => {
                self.fingers.swap_remove(i);
                if self.pointer == Some(id) {
                    self.pointer = None;
                    if e.phase == Phase::Up {
                        self.lift(pos, modifiers, out);
                    } else {
                        give_up(pos, modifiers, out);
                    }
                }
                let phase = if e.phase == Phase::Up { TouchPhase::End } else { TouchPhase::Cancel };
                out.push(touch(id, phase, pos, e.sample.pressure));
                if let Some(pair) = self.pair {
                    if e.phase == Phase::Cancel || !pair.ids.contains(&id) || now - pair.since > TAP {
                        self.pair = None;
                    } else if self.fingers.is_empty() {
                        self.pair = None;
                        self.right_click(pair.middle, modifiers);
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    /// A frame of contacts: the source, its id, what it did, where and when.
    fn frame(events: &[(Source, i64, Phase, Pos2, f64)]) -> PointerFrame {
        let mut frame = PointerFrame::default();
        for (source, id, phase, pos, time) in events {
            frame.push(PointerEvent::new(*source, *id, *phase, *pos, *time));
        }
        frame
    }

    /// The primary and secondary buttons' changes and the touches, in order, in a few letters.
    fn told(events: &[Event]) -> String {
        let words = events.iter().filter_map(|e| match e {
            Event::PointerButton { pos, button, pressed, .. } => {
                let button = if *button == PointerButton::Primary { "left" } else { "right" };
                Some(format!("{button} {} {}", if *pressed { "down" } else { "up" }, pos.x))
            }
            Event::Touch { id, phase, .. } => Some(format!("touch {} {phase:?}", id.0)),
            _ => None,
        });
        words.collect::<Vec<_>>().join(", ")
    }

    const AT: Pos2 = pos2(100.0, 50.0);
    const BESIDE: Pos2 = pos2(160.0, 50.0);

    #[test]
    fn the_pen_takes_the_pointer_from_a_resting_hand() {
        let mut t = TabletInput::default();
        let mut run = |events: &[_]| told(&t.events(&frame(events), Modifiers::NONE));
        assert_eq!(run(&[(Source::Touch, 1, Phase::Down, AT, 0.0)]), "left down 100, touch 1 Start");
        // The finger's press is let go far away, where it clicks nothing.
        assert_eq!(run(&[(Source::Pen, 2, Phase::Down, BESIDE, 1.0)]), "left up 1100, touch 1 Cancel, left down 160");
        assert_eq!(run(&[(Source::Touch, 1, Phase::Move, BESIDE, 1.1)]), "", "the hand is left out");
        assert_eq!(run(&[(Source::Pen, 2, Phase::Up, BESIDE, 1.2)]), "left up 160");
        assert_eq!(run(&[(Source::Touch, 1, Phase::Up, AT, 1.3)]), "");
        // Lifted, it is a finger again.
        assert_eq!(run(&[(Source::Touch, 1, Phase::Down, AT, 2.0)]), "left down 100, touch 1 Start");
    }

    #[test]
    fn a_finger_beside_the_pen_is_only_a_touch() {
        let mut t = TabletInput::default();
        let mut run = |events: &[_]| told(&t.events(&frame(events), Modifiers::NONE));
        run(&[(Source::Pen, 1, Phase::Down, AT, 0.0)]);
        assert_eq!(run(&[(Source::Touch, 2, Phase::Down, BESIDE, 0.1)]), "touch 2 Start");
        assert_eq!(run(&[(Source::Pen, 1, Phase::Up, AT, 0.2)]), "left up 100");
        assert_eq!(run(&[(Source::Touch, 2, Phase::Up, BESIDE, 0.3)]), "touch 2 End", "no pointer came to it later");
    }

    #[test]
    fn two_fingers_press_nothing_and_their_tap_is_a_right_click() {
        let mut t = TabletInput::default();
        let mut run = |events: &[_]| told(&t.events(&frame(events), Modifiers::NONE));
        run(&[(Source::Touch, 1, Phase::Down, AT, 0.0)]);
        assert_eq!(run(&[(Source::Touch, 2, Phase::Down, BESIDE, 0.1)]), "left up 1100, touch 2 Start");
        assert_eq!(run(&[(Source::Touch, 1, Phase::Up, AT, 0.2)]), "touch 1 End");
        assert_eq!(run(&[(Source::Touch, 2, Phase::Up, BESIDE, 0.25)]), "touch 2 End");
        // As a mouse makes it, a step a frame.
        assert_eq!([run(&[]), run(&[]), run(&[])], ["right down 130", "right up 130", ""]);
        assert_eq!(run(&[]), "");
    }

    #[test]
    fn only_a_short_still_pair_is_a_right_click() {
        let away = AT + vec2(40.0, 0.0);
        let cases: [(&str, &[(Source, i64, Phase, Pos2, f64)]); 4] = [
            ("a pan", &[(Source::Touch, 1, Phase::Move, away, 0.15)]),
            ("a third finger", &[(Source::Touch, 3, Phase::Down, away, 0.15), (Source::Touch, 3, Phase::Up, away, 0.2)]),
            ("a pen", &[(Source::Pen, 9, Phase::Down, away, 0.15), (Source::Pen, 9, Phase::Up, away, 0.2)]),
            ("cancelled", &[(Source::Touch, 1, Phase::Cancel, AT, 0.15)]),
        ];
        let landed = [(Source::Touch, 1, Phase::Down, AT, 0.0), (Source::Touch, 2, Phase::Down, BESIDE, 0.1)];
        let lifted = |time| [(Source::Touch, 1, Phase::Up, AT, time), (Source::Touch, 2, Phase::Up, BESIDE, time)];
        for (name, between) in cases {
            let mut t = TabletInput::default();
            for events in [&landed, between, &lifted(0.3)] {
                t.events(&frame(events), Modifiers::NONE);
            }
            assert!(t.coming.is_empty(), "{name}");
        }
        let mut t = TabletInput::default();
        t.events(&frame(&landed), Modifiers::NONE);
        t.events(&frame(&lifted(0.8)), Modifiers::NONE);
        assert!(t.coming.is_empty(), "held too long");
    }

    #[test]
    fn a_late_second_finger_leaves_the_first_its_drag() {
        let mut t = TabletInput::default();
        let mut run = |events: &[_]| told(&t.events(&frame(events), Modifiers::NONE));
        run(&[(Source::Touch, 1, Phase::Down, AT, 0.0)]);
        assert_eq!(run(&[(Source::Touch, 2, Phase::Down, BESIDE, 1.0)]), "touch 2 Start");
        assert_eq!(run(&[(Source::Touch, 1, Phase::Up, AT, 1.1)]), "left up 100, touch 1 End");
    }

    /// Every press is let go, whatever is lost on the way.
    #[test]
    fn a_contact_whose_lift_was_never_heard_holds_nothing() {
        let mut t = TabletInput::default();
        let mut run = |events: &[_]| told(&t.events(&frame(events), Modifiers::NONE));
        run(&[(Source::Touch, 1, Phase::Down, AT, 0.0)]);
        assert_eq!(run(&[(Source::Touch, 1, Phase::Down, BESIDE, 5.0)]), "left up 1100, left down 160, touch 1 Start");
        run(&[(Source::Touch, 1, Phase::Up, BESIDE, 5.1)]);
        run(&[(Source::Pen, 2, Phase::Down, AT, 6.0)]);
        assert_eq!(run(&[(Source::Pen, 3, Phase::Down, BESIDE, 7.0)]), "left up 1160, left down 160");
        let mut lost = frame(&[]);
        lost.lost = true;
        t.events(&lost, Modifiers::NONE);
        assert!(t.pen.is_none() && t.fingers.is_empty());
    }

    /// Two fingers that land in one frame leave the pointer over the view, where navigation looks
    /// for it, and no press.
    #[test]
    fn two_fingers_in_one_frame_never_press() {
        let mut t = TabletInput::default();
        let landed = [(Source::Touch, 1, Phase::Down, AT, 0.0), (Source::Touch, 2, Phase::Down, BESIDE, 0.01)];
        let events = t.events(&frame(&landed), Modifiers::NONE);
        assert_eq!(events.first(), Some(&Event::PointerMoved(AT)));
        assert_eq!(told(&events), "touch 1 Start, touch 2 Start");
        assert!(!t.took_back, "nothing began with the press");
        assert_eq!(t.events(&frame(&[]), Modifiers::NONE), [Event::PointerGone]);
    }

    /// The window's own pointer events give way, and what is typed stays.
    #[test]
    fn egui_winits_events_are_replaced() {
        let mut t = TabletInput::default();
        let key = Event::Text("a".into());
        let mut raw = RawInput {
            events: vec![
                key.clone(),
                touch(7, TouchPhase::Start, AT, None),
                Event::PointerMoved(AT),
                button(AT, PointerButton::Primary, true, Modifiers::NONE),
            ],
            ..Default::default()
        };
        t.apply(&egui::Context::default(), &mut raw, &frame(&[(Source::Pen, 7, Phase::Down, AT, 0.0)]));
        assert_eq!(raw.events, [key, Event::PointerMoved(AT), button(AT, PointerButton::Primary, true, Modifiers::NONE)]);
    }

    // ---- with the whole window ----

    use crate::scenario::Harness;
    use serde_json::json;

    /// The next frame of a tablet's window, with these contacts in it, as the app hands them over.
    fn next(h: &mut Harness, contacts: &[(Source, i64, Phase, Pos2)]) {
        let now = h.ctx.input(|i| i.time) + 1.0 / 60.0;
        let mut input = PointerFrame::default();
        for (source, id, phase, pos) in contacts {
            let held = !matches!(phase, Phase::Up | Phase::Cancel);
            input.push(PointerEvent { buttons: u16::from(held), button: Some(0), ..PointerEvent::new(*source, *id, *phase, *pos, now) });
        }
        h.frame_with_input(Vec::new(), input);
    }

    fn wait(h: &mut Harness, frames: usize) {
        for _ in 0..frames {
            next(h, &[]);
        }
    }

    /// Down at `from`, `frames` frames held still, a drag to `to` where that is elsewhere, and up.
    fn contact(h: &mut Harness, source: Source, from: Pos2, frames: usize, to: Pos2) {
        next(h, &[(source, 1, Phase::Down, from)]);
        wait(h, frames);
        if to != from {
            for step in 1..=8 {
                next(h, &[(source, 1, Phase::Move, from + (to - from) * (step as f32 / 8.0))]);
            }
        }
        next(h, &[(source, 1, Phase::Up, to)]);
        wait(h, 8);
    }

    fn tap(h: &mut Harness, source: Source, at: Pos2) {
        contact(h, source, at, 3, at);
    }

    /// Two fingers on both sides of `at`, `apart` points from it, that spread to twice that when
    /// they `move`, and lift.
    fn two_fingers(h: &mut Harness, at: Pos2, apart: f32, moves: bool, together: bool) {
        let fingers = |spread: f32| [at - vec2(apart * spread, 0.0), at + vec2(apart * spread, 0.0)];
        let both = |phase, [a, b]: [Pos2; 2]| [(Source::Touch, 1, phase, a), (Source::Touch, 2, phase, b)];
        let landed = both(Phase::Down, fingers(1.0));
        if together {
            next(h, &landed);
        } else {
            next(h, &landed[..1]);
            wait(h, 3);
            next(h, &landed[1..]);
        }
        wait(h, 2);
        for step in 1..=if moves { 8 } else { 0 } {
            next(h, &both(Phase::Move, fingers(1.0 + step as f32 / 8.0)));
        }
        next(h, &both(Phase::Up, fingers(if moves { 2.0 } else { 1.0 })));
        wait(h, 8);
    }

    /// A tablet with a box, seen from its corner, and a place on the box and one beside it.
    fn with_a_box() -> (Harness, Pos2, Pos2) {
        let mut h = Harness::new();
        h.app.tablet = Some(TabletInput::default());
        h.app.preferences.touchscreen_navigation = true;
        h.app.set_origin_shown(false);
        h.app.run("solid.box", json!({"length": 40, "width": 40, "height": 20})).unwrap();
        h.app.fit_view();
        h.settle();
        let view = h.app.viewport.rect.unwrap();
        (h, view.center(), view.center() + vec2(-view.width() / 2.0 + 60.0, view.height() / 2.0 - 90.0))
    }

    /// A tablet with this sketch tool open, and a place in the empty sketch.
    fn drawing(tool: &str) -> (Harness, Pos2) {
        let mut h = Harness::new();
        h.app.tablet = Some(TabletInput::default());
        h.app.preferences.touchscreen_navigation = true;
        h.app.set_origin_shown(false);
        h.app.run("sketch.create", json!({"plane": "XY"})).unwrap();
        h.app.cam.distance = 100.0;
        h.app.start(tool);
        h.settle();
        let at = h.app.viewport.rect.unwrap().center() + vec2(-90.0, 70.0);
        (h, at)
    }

    fn placed(h: &Harness) -> Option<usize> {
        h.app.tool.as_ref().map(|tool| tool.pts.len())
    }

    fn curves(h: &Harness) -> usize {
        let sketch = h.app.session.active_sketch.unwrap();
        h.app.session.doc.sketch(sketch).unwrap().curves.len()
    }

    #[test]
    fn a_finger_draws_until_a_pen_has_touched() {
        let (mut h, at) = drawing("sketch.line");
        tap(&mut h, Source::Touch, at);
        assert_eq!(placed(&h), Some(1), "a finger is the only pointer");
        // The pen goes on with the line, and no finger draws from then on.
        tap(&mut h, Source::Pen, at + vec2(60.0, 0.0));
        assert!(h.app.preferences.pencil_mode && h.app.preferences.pen_offered);
        let (lines, points, before) = (curves(&h), placed(&h), h.app.cam);
        // Clear of the line's value boxes, which a finger may use.
        let clear = at + vec2(-200.0, 120.0);
        tap(&mut h, Source::Touch, clear);
        contact(&mut h, Source::Touch, clear, 60, clear);
        assert_eq!((curves(&h), placed(&h)), (lines, points), "neither a tap nor a hold draws");
        assert_eq!(h.app.cam, before);
        contact(&mut h, Source::Touch, clear, 0, clear + vec2(80.0, 30.0));
        assert_ne!(h.app.cam, before, "a drag turns the view");
        assert_eq!((curves(&h), placed(&h)), (lines, points));
    }

    #[test]
    fn a_pen_draws_with_a_hand_on_the_screen() {
        let (mut h, at) = drawing("sketch.rectangle.two_point");
        let before = h.app.cam;
        next(&mut h, &[(Source::Touch, 9, Phase::Down, at + vec2(150.0, 90.0))]);
        wait(&mut h, 10);
        contact(&mut h, Source::Pen, at, 0, at + vec2(90.0, -60.0));
        next(&mut h, &[(Source::Touch, 9, Phase::Move, at + vec2(170.0, 60.0))]);
        next(&mut h, &[(Source::Touch, 9, Phase::Up, at + vec2(170.0, 60.0))]);
        wait(&mut h, 4);
        assert_eq!(curves(&h), 4, "one rectangle, the pen's");
        assert_eq!(h.app.cam, before, "the hand moved nothing");
    }

    #[test]
    fn two_fingers_move_the_view_and_one_draws_without_a_pen() {
        for together in [false, true] {
            let (mut h, at) = drawing("sketch.rectangle.two_point");
            let before = h.app.cam;
            two_fingers(&mut h, at, 50.0, true, together);
            assert!(h.app.cam.distance < before.distance, "together: {together}: spreading zooms in");
            assert_eq!((curves(&h), placed(&h)), (0, Some(0)), "together: {together}: and draws nothing");
            let before = h.app.cam;
            contact(&mut h, Source::Touch, at, 0, at + vec2(90.0, -60.0));
            assert_eq!((curves(&h), h.app.cam), (4, before), "together: {together}: one finger draws");
        }
    }

    /// The first finger may slide enough to begin a shape before the second one lands.
    #[test]
    fn a_shape_begun_by_a_pinch_goes_away() {
        let (mut h, at) = drawing("sketch.rectangle.two_point");
        next(&mut h, &[(Source::Touch, 1, Phase::Down, at)]);
        for slid in [4.0, 9.0, 14.0] {
            next(&mut h, &[(Source::Touch, 1, Phase::Move, at + vec2(slid, 0.0))]);
        }
        wait(&mut h, 1);
        assert_eq!(placed(&h), Some(1), "the drag placed the first corner");
        next(&mut h, &[(Source::Touch, 2, Phase::Down, at + vec2(100.0, 0.0))]);
        wait(&mut h, 2);
        next(&mut h, &[(Source::Touch, 1, Phase::Up, at), (Source::Touch, 2, Phase::Up, at + vec2(100.0, 0.0))]);
        wait(&mut h, 4);
        assert_eq!((curves(&h), placed(&h)), (0, Some(0)));
    }

    #[test]
    fn a_still_finger_or_two_open_the_menu() {
        for (pencil, on_box) in [(false, true), (true, true), (false, false), (true, false)] {
            let (mut h, on, beside) = with_a_box();
            h.app.preferences.pencil_mode = pencil;
            let at = if on_box { on } else { beside };
            let menu = |h: &mut Harness, what: &str| {
                let opened = h.app.viewport.context_menu.take();
                assert!(opened.is_some_and(|p| p.distance(at) < 2.0), "Pencil mode {pencil}: {what}: {opened:?} near {at:?}");
                assert!(!crate::select_other::is_open(&h.app));
                crate::context_menu::close(&mut h.app);
                wait(h, 4);
            };
            contact(&mut h, Source::Touch, at, 40, at);
            menu(&mut h, "held still");
            two_fingers(&mut h, at, 40.0, false, false);
            menu(&mut h, "two fingers");
            two_fingers(&mut h, at, 40.0, false, true);
            menu(&mut h, "two fingers at once");
            let before = h.app.cam;
            two_fingers(&mut h, at, 40.0, true, false);
            assert!(h.app.viewport.context_menu.is_none(), "a pinch is no click");
            assert_ne!(h.app.cam, before);
        }
    }

    /// The pen's hold is a right-click too, which SolidCraft shows as the pen wheel.
    #[test]
    fn a_still_pen_opens_the_wheel() {
        let (mut h, on, _) = with_a_box();
        contact(&mut h, Source::Pen, on, 40, on);
        assert!(crate::pen_wheel::is_open(&h.app));
        assert!(!crate::select_other::is_open(&h.app));
    }

    /// A dialog's picks and handles stay a lone finger's, and off them it turns the view.
    #[test]
    fn a_finger_turns_the_view_in_a_dialog() {
        let (mut h, on, beside) = with_a_box();
        h.app.start("solid.fillet");
        h.settle();
        assert!(h.app.dialog.is_some());
        let before = h.app.cam;
        contact(&mut h, Source::Touch, beside, 0, beside + vec2(70.0, -40.0));
        assert_ne!(h.app.cam, before, "a drag on nothing");
        assert!(h.app.dialog.is_some());
        let before = h.app.cam;
        two_fingers(&mut h, on, 40.0, true, false);
        assert_ne!(h.app.cam, before, "two fingers");
        assert!(h.app.dialog.is_some());
    }

    /// An arrow follows the finger that takes its tip or its stem, and the view stays.
    #[test]
    fn a_finger_drags_an_arrow_in_a_dialog() {
        for along in [1.0, 0.6] {
            let mut h = Harness::new();
            h.app.tablet = Some(TabletInput::default());
            h.app.preferences.touchscreen_navigation = true;
            h.app.run("sketch.create", json!({"plane": "XY", "name": "Base"})).unwrap();
            h.app.run("sketch.rectangle.two_point", json!({"p0": [0, 0], "p1": [40, 40]})).unwrap();
            h.app.run("sketch.finish", json!({})).unwrap();
            h.app.run("solid.extrude", json!({"sketch": "Base", "distance": "20 mm", "operation": "new", "name": "Depth"})).unwrap();
            h.app.fit_view();
            h.app.cam.distance *= 1.5;
            h.settle();
            h.call("ui.editFeature", json!({"feature": "Depth"}));
            h.settle();
            let distance = |h: &Harness| match h.app.dialog.as_ref().map(|d| &d.kind) {
                Some(crate::dialogs::Kind::Extrude { distance, .. }) => distance.clone(),
                _ => panic!("the Extrude dialog"),
            };
            let (before, camera) = (distance(&h), h.app.cam);
            let tip = crate::scenario::handle_at("arrow").unwrap();
            let base = crate::scenario::handle_at("base_dot").unwrap();
            // A fingertip lands beside the arrow, further than a mouse may.
            let at = base + (tip - base) * along + vec2(12.0, 0.0);
            contact(&mut h, Source::Touch, at, 0, at + vec2(0.0, -60.0));
            assert_ne!(distance(&h), before, "{along} of the way up");
            assert_eq!(h.app.cam, camera, "{along} of the way up");
        }
    }

    /// What is small is picked from further by a pen, and from further yet by a finger; right
    /// under them the nearest still wins, and off everything small the face does.
    #[test]
    fn a_pen_and_a_finger_reach_further() {
        use crate::viewport::Hit;
        let (mut h, _, _) = with_a_box();
        h.app.preferences.pencil_mode = false;
        let proj = |h: &Harness| crate::viewport::projection(&h.app, h.app.viewport.rect.unwrap());
        // The middle of a top edge seen from the front corner, and the way straight off it into the
        // top face.
        let on_screen = |x: f64, y: f64| proj(&h).to_screen(cad_values::Vec3::new(x, y, 20.0)).unwrap();
        let edge = on_screen(20.0, 0.0);
        let off = (on_screen(40.0, 0.0) - on_screen(0.0, 0.0)).normalized().rot90();
        let inwards = off * off.dot(on_screen(20.0, 20.0) - edge).signum();
        let picked = |h: &Harness, away: f32| crate::viewport::pick(&h.app, &proj(h), edge + inwards * away).into_iter().next();
        let is_edge = |hit: &Option<Hit>| matches!(hit, Some(Hit::Edge { .. }));
        wait(&mut h, 1);
        assert_eq!(reach(), FINGER_REACH, "a tablet is ready for a finger");
        for (source, reaches, misses) in [(None, 5.0, 7.0), (Some(Source::Pen), 7.0, 10.0), (Some(Source::Touch), 12.0, 15.0)] {
            match source {
                Some(source) => next(&mut h, &[(source, 7, Phase::Down, pos2(5.0, 5.0))]),
                None => REACH.with(|reach| reach.set(1.0)),
            }
            assert!(is_edge(&picked(&h, reaches)), "{source:?} at {reaches}");
            let beyond = picked(&h, misses);
            assert!(matches!(beyond, Some(Hit::Face { .. })), "{source:?} at {misses}: {beyond:?}");
            if let Some(source) = source {
                next(&mut h, &[(source, 7, Phase::Cancel, pos2(5.0, 5.0))]);
            }
        }
    }

    /// Nothing on a tablet holds Shift: a finger's taps add to the selection and take out of it, as
    /// a pen's do, and a tap on nothing clears it.
    #[test]
    fn a_fingers_taps_add_to_the_selection() {
        let (mut h, _, beside) = with_a_box();
        let proj = crate::viewport::projection(&h.app, h.app.viewport.rect.unwrap());
        let on_top = |x: f64, y: f64| proj.to_screen(cad_values::Vec3::new(x, y, 20.0)).unwrap();
        let (edge, other, face) = (on_top(20.0, 0.0), on_top(40.0, 20.0), on_top(20.0, 20.0));
        let picked = |h: &Harness| h.app.session.selection.len();
        // Far enough apart that no two of them are a double-tap.
        let mut tapped = |at: Pos2| {
            tap(&mut h, Source::Touch, at);
            wait(&mut h, 30);
            picked(&h)
        };
        assert_eq!([edge, other, face].map(&mut tapped), [1, 2, 3]);
        assert_eq!([other, beside].map(&mut tapped), [2, 0]);
        // What a double-tap opens stays picked: here the edge's loop, which is the edge alone.
        tap(&mut h, Source::Touch, edge);
        tap(&mut h, Source::Touch, edge);
        assert_eq!(picked(&h), 1);
    }

    /// With SOLIDCRAFT_TABLET_EVIDENCE set to a folder: pictures of the interface on an 11-inch
    /// iPad, held both ways.
    #[test]
    fn pictures_of_a_tablet() {
        let Some(dir) = std::env::var_os("SOLIDCRAFT_TABLET_EVIDENCE") else { return };
        std::fs::create_dir_all(&dir).unwrap();
        for (width, height) in [(1194.0, 834.0), (834.0, 1194.0)] {
            let save = |h: &Harness, name: &str| h.picture().save(std::path::Path::new(&dir).join(format!("{width}x{height}-{name}.png"))).unwrap();
            let mut h = Harness::new();
            h.screen_scale = Some(2.0);
            h.app.tablet = Some(TabletInput::default());
            h.call("ui.resize", json!({"width": width, "height": height}));
            h.frames(6);
            save(&h, "start");
            h.app = Box::new(crate::test_support::sample_app());
            h.app.home.open = false;
            h.app.tablet = Some(TabletInput::default());
            h.app.preferences.touchscreen_navigation = true;
            h.app.fit_view();
            h.settle();
            save(&h, "design");
            let at = h.app.viewport.rect.unwrap().center();
            contact(&mut h, Source::Touch, at, 40, at);
            h.settle();
            save(&h, "menu");
            crate::context_menu::close(&mut h.app);
            h.settle();
            contact(&mut h, Source::Pen, at, 40, at);
            h.settle();
            save(&h, "wheel");
            crate::context_menu::close(&mut h.app);
            h.app.start("solid.extrude");
            h.settle();
            save(&h, "extrude");
            h.app.dialog = None;
            h.app.run("sketch.create", json!({"plane": "XY"})).unwrap();
            h.app.start("sketch.rectangle.two_point");
            h.settle();
            tap(&mut h, Source::Pen, at + vec2(-90.0, 70.0));
            save(&h, "sketch");
        }
    }
}
