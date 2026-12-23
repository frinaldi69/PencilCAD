//! Reordering chrome shared by the ribbon and editable navigation bar.
use solidcraft_theme::Tokens;

#[derive(Clone, Copy, Debug)]
pub struct ReorderPayload<T> {
    pub id: T,
    pub from_menu: bool,
}

pub fn insertion_marker(painter: &egui::Painter, x: f32, top: f32, bottom: f32) -> egui::Rect {
    insertion_marker_with_ink(painter, x, top, bottom, Tokens::get().accent)
}

pub fn insertion_marker_with_ink(painter: &egui::Painter, x: f32, top: f32, bottom: f32, ink: egui::Color32) -> egui::Rect {
    let rect = egui::Rect::from_min_max(egui::pos2(x - 1.0, top), egui::pos2(x + 1.0, bottom));
    painter.rect_filled(rect, 1, ink);
    rect
}

/// Points a second a list scrolls under a drag held at its very edge.
const HELD_DRAG_SCROLL_SPEED: f32 = 600.0;

/// A drag held near an end of the scroll area `ui` draws in scrolls it that way, faster the nearer
/// the end and at full speed past it: sideways along a strip (`vertical` false, the History bar,
/// #28536) or up and down a list (the Browser's rows and the side History, #30727), so a row can be
/// dropped where it was out of view. Only once egui has decided the press is a drag (it moved
/// farther than a click may, at any time since the press, or was held longer than a click lasts):
/// a click on something that drags at once (the History marker) by the edge scrolls nothing, and
/// neither does the frame the button is released on, where the drop lands. Where the pointer is
/// across that direction is the caller's to check. Returns whether it asked the list to scroll.
pub fn held_drag_scroll(ui: &egui::Ui, pointer: egui::Pos2, vertical: bool) -> bool {
    if !ui.input(|i| i.pointer.is_decidedly_dragging() && !i.pointer.any_released()) {
        return false;
    }
    let band = Tokens::get().space_24;
    let view = ui.clip_rect();
    let (at, start, end) = if vertical { (pointer.y, view.top(), view.bottom()) } else { (pointer.x, view.left(), view.right()) };
    let near = |depth: f32| (depth / band).clamp(0.0, 1.0);
    let pull = near(start + band - at) - near(at - (end - band));
    if pull == 0.0 || !pull.is_finite() {
        return false;
    }
    let step = pull * HELD_DRAG_SCROLL_SPEED * ui.input(|i| i.stable_dt).min(0.1);
    let delta = if vertical { egui::vec2(0.0, step) } else { egui::vec2(step, 0.0) };
    ui.scroll_with_delta_animation(delta, egui::style::ScrollAnimation::none());
    ui.ctx().request_repaint();
    true
}

/// Whether `pointer` is where a drag scrolls the list `ui` draws up and down
/// ([`held_drag_scroll`]): over the list's width, and from one edge band above its top to one below
/// its bottom (a drag that overshoots the edge a little still scrolls), so a drag carried on farther,
/// to another panel, leaves the list where it is.
pub fn in_held_drag_reach(ui: &egui::Ui, pointer: egui::Pos2) -> bool {
    ui.clip_rect().expand2(egui::vec2(0.0, Tokens::get().space_24)).contains(pointer)
}

/// A list with more rows than it shows. Its rows take the drags, so a finger, which has no wheel,
/// scrolls it by sliding on it ([`finger_scroll`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LongList {
    id: egui::Id,
    layer: egui::LayerId,
    rect: egui::Rect,
    /// It scrolls up and down, not sideways.
    pub vertical: bool,
}

/// The long lists of the last pass that drew one, and how far each is to move when next drawn.
#[derive(Clone, Default)]
struct LongLists {
    pass: u64,
    drawn: Vec<LongList>,
    asked: Vec<(egui::Id, f32)>,
}

impl LongLists {
    fn with<R>(ctx: &egui::Context, read: impl FnOnce(&mut Self) -> R) -> R {
        ctx.data_mut(|data| read(data.get_temp_mut_or_default(egui::Id::unique("sc_long_lists"))))
    }
}

/// Let a finger scroll the list `ui` draws in a scroll area whose rows take the drags. Call it once
/// the rows are laid out, as [`held_drag_scroll`]. What the finger does is the app's to tell, with
/// [`long_list_at`] and [`scroll_long_list`].
pub fn finger_scroll(ui: &egui::Ui, vertical: bool) {
    let (view, rows) = (ui.clip_rect(), ui.min_rect());
    let long = if vertical { rows.height() > view.height() + 1.0 } else { rows.width() > view.width() + 1.0 };
    let list = LongList { id: ui.scope_id(), layer: ui.layer_id(), rect: view, vertical };
    let pass = ui.ctx().cumulative_pass_nr();
    let by = LongLists::with(ui.ctx(), |lists| {
        if lists.pass != pass {
            lists.pass = pass;
            lists.drawn.clear();
        }
        if long {
            lists.drawn.push(list);
        }
        let mut by = 0.0;
        lists.asked.retain(|(id, asked)| {
            by += if *id == list.id { *asked } else { 0.0 };
            *id != list.id
        });
        by
    });
    if by != 0.0 {
        let by = if vertical { egui::vec2(0.0, by) } else { egui::vec2(by, 0.0) };
        ui.scroll_with_delta_animation(by, egui::style::ScrollAnimation::none());
    }
}

/// The long list at `at` as last drawn, where nothing covers it.
pub fn long_list_at(ctx: &egui::Context, at: egui::Pos2) -> Option<LongList> {
    let pass = ctx.cumulative_pass_nr();
    LongLists::with(ctx, |lists| if pass <= lists.pass + 1 { lists.drawn.clone() } else { Vec::new() })
        .into_iter()
        .find(|list| list.rect.contains(at) && ctx.layer_id_at(at).is_none_or(|top| top == list.layer))
}

/// Move the rows of `list` by `by` points when it is next drawn. False if it is gone, or short now.
pub fn scroll_long_list(ctx: &egui::Context, list: LongList, by: f32) -> bool {
    let pass = ctx.cumulative_pass_nr();
    LongLists::with(ctx, |lists| {
        let there = pass <= lists.pass + 1 && lists.drawn.iter().any(|drawn| drawn.id == list.id);
        if there && by.is_finite() {
            lists.asked.push((list.id, by));
        }
        there
    })
}

/// A gap before the first centre to the right of the pointer; hostile coordinates append.
pub fn drop_index(x: f32, centres: impl IntoIterator<Item = f32>) -> usize {
    let mut count = 0;
    for centre in centres {
        if x.is_finite() && centre.is_finite() && x < centre {
            return count;
        }
        count += 1;
    }
    count
}
