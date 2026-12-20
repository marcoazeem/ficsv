//! In-window menus: the menu bar on Windows and Linux (macOS uses the system menu bar,
//! see `native_menu.rs`) and the right-click menus everywhere.
//!
//! * A menu always opens *below* its title and is never taller than the room under it;
//!   when the window is too short, arrows at its top and bottom scroll it. (A menu that
//!   doesn't fit used to be pushed up over the bar and the cursor, where the click that
//!   opened it also closed it.)
//! * Menus are glass surfaces that unfold from the corner they hang from; the highlight
//!   glides from row to row on a spring.

use egui::containers::menu::{find_menu_root, MenuState, SubMenu};
use egui::scroll_area::ScrollBarVisibility;
use egui::{pos2, vec2, Align2, Color32, Context, CornerRadius, FontId, Id, Margin, Popup, Rect, Response, ScrollArea, Sense, Shape, Stroke, Style, TextStyle, Ui};

use crate::ui_kit::{self, glass, icon, motion};

/// Height of a menu row.
pub const ROW_H: f32 = 26.0;
/// Height of a scroll arrow.
const ARROW_H: f32 = 18.0;
/// Padding inside a row, left and right.
const PAD: f32 = 10.0;
/// Room for a check mark, in menus that have any.
const GUTTER: f32 = 20.0;
/// Space between a row's label and its shortcut or arrow.
const HINT_GAP: f32 = 28.0;
/// Labels longer than this are cut short with an ellipsis.
const MAX_LABEL: f32 = 420.0;
/// A menu stays this far from the window's edge.
const EDGE: f32 = 8.0;
/// Gap between the bar and an open menu.
const GAP: f32 = 4.0;
/// Speed of the scroll arrows, points per second.
/// Height of the fade at an edge of a list that scrolls on.
const FADE: f32 = 18.0;
const SCROLL_SPEED: f32 = 520.0;
/// Margin inside the menu's frame.
const MARGIN: i8 = 5;
/// A menu closes when a row is chosen or on a click outside it; clicks on its arrows,
/// separators and padding leave it open.
const CLOSE: egui::PopupCloseBehavior = egui::PopupCloseBehavior::CloseOnClickOutside;

/// What the menu last knew about its scrolling (one frame old).
#[derive(Clone, Copy, Default)]
struct Scroll {
    overflow: bool,
    offset: f32,
    max: f32,
}

/// The look of a menu popup: glass, with rows that touch so the highlight can glide.
fn popup_style(style: &mut Style) {
    egui::containers::menu::menu_style(style);
    style.spacing.item_spacing = vec2(0.0, 0.0);
    style.spacing.menu_margin = Margin::same(MARGIN);
    let v = &mut style.visuals;
    v.window_fill = glass::face(v);
    v.window_stroke = Stroke::new(1.0, glass::edge(v.dark_mode));
    v.menu_corner_radius = CornerRadius::same(10);
}

fn accent(ui: &Ui) -> Color32 {
    ui.visuals().selection.stroke.color
}

/// Fill of the gliding highlight.
fn tint(ui: &Ui, strength: f32) -> Color32 {
    accent(ui).gamma_multiply(if ui.visuals().dark_mode { 0.26 } else { 0.18 } * strength)
}

// ---------------------------------------------------------------------------
// The bar
// ---------------------------------------------------------------------------

/// The menu bar: one title per entry of `titles`. `checks[i]` says whether menu `i`
/// has rows with check marks (they get a gutter), and `content(ui, i)` adds its rows.
pub fn bar(ui: &mut Ui, titles: &[&str], checks: &[bool], mut content: impl FnMut(&mut Ui, usize)) {
    let ctx = ui.ctx().clone();
    let mut tops: Vec<Response> = Vec::with_capacity(titles.len());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        // One pill under the titles, sliding to the hovered or open one.
        let slot = ui.painter().add(Shape::Noop);
        let font = TextStyle::Button.resolve(ui.style());
        for (i, title) in titles.iter().enumerate() {
            let galley = ui.painter().layout_no_wrap((*title).to_owned(), font.clone(), Color32::PLACEHOLDER);
            let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 16.0, 24.0), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, *title));
            let open = Popup::is_id_open(&ctx, Popup::default_response_id(&resp));
            let lit = motion::toggle(&ctx, resp.id.with("lit"), open || resp.hovered());
            let v = ui.visuals();
            let color = ui_kit::mix(v.weak_text_color(), v.text_color(), 0.55 + 0.45 * lit);
            ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
            let popup = Popup::menu(&resp).gap(GAP).style(popup_style).close_behavior(CLOSE).show(|ui| body(ui, Some(rect.bottom() + GAP), checks.get(i).copied().unwrap_or(false), |ui| content(ui, i)));
            if let Some(p) = &popup {
                motion::unfold(&ctx, p.response.id, &p.response);
            }
            tops.push(resp);
        }
        let open = tops.iter().position(|r| Popup::is_id_open(&ctx, Popup::default_response_id(r)));
        let target = open.or_else(|| tops.iter().position(|r| r.hovered())).map(|i| tops[i].rect);
        let id = ui.id().with("menu-bar-pill");
        let shown = motion::toggle(&ctx, id.with("a"), target.is_some());
        let last: Option<Rect> = ctx.data(|d| d.get_temp(id));
        if let Some(t) = target.or(last) {
            if target.is_some() {
                ctx.data_mut(|d| d.insert_temp(id, t));
            }
            // Coming from nothing, appear in place; otherwise slide over.
            if last.is_none() || shown <= 0.02 {
                motion::spring_set(&ctx, id.with("x"), t.left());
                motion::spring_set(&ctx, id.with("w"), t.width());
            }
            let x = motion::spring(&ctx, id.with("x"), t.left());
            let w = motion::spring(&ctx, id.with("w"), t.width()).max(8.0);
            if shown > 0.0 {
                let pill = Rect::from_min_size(pos2(x, t.top()), vec2(w, t.height()));
                let fill = if open.is_some() { tint(ui, 1.0) } else { ui.visuals().widgets.hovered.weak_bg_fill };
                ui.painter().set(slot, Shape::rect_filled(pill, CornerRadius::same(6), fill.gamma_multiply(shown)));
            }
        }
    });
    hover_switch(&ctx, &tops);
}

/// Like native menu bars: while one menu is open, moving onto another title switches to
/// it. Only when the pointer is really on the bar, not on something drawn over it.
pub fn hover_switch(ctx: &Context, tops: &[Response]) {
    let ids: Vec<Id> = tops.iter().map(Popup::default_response_id).collect();
    let Some(open) = ids.iter().position(|&id| Popup::is_id_open(ctx, id)) else { return };
    let Some(pointer) = ctx.pointer_hover_pos() else { return };
    let Some(k) = tops.iter().position(|r| r.rect.contains(pointer)) else { return };
    if k != open && ctx.layer_id_at(pointer) == Some(tops[k].layer_id) {
        Popup::close_id(ctx, ids[open]);
        Popup::open_id(ctx, ids[k]);
        ctx.request_repaint();
    }
}

/// A right-click menu on `response`, in the same style as the bar's menus.
pub fn context(response: &Response, add: impl FnOnce(&mut Ui)) {
    let popup = Popup::context_menu(response).style(popup_style).close_behavior(CLOSE).show(|ui| body(ui, None, false, add));
    if let Some(p) = &popup {
        motion::unfold(&response.ctx, p.response.id, &p.response);
    }
}

// ---------------------------------------------------------------------------
// A menu's contents
// ---------------------------------------------------------------------------

/// The rows of a menu, in a list that scrolls with arrows when it can't all be shown.
/// `hangs_from`: the menu hangs from the bar at this height, so it has only the room
/// under it; other menus (submenus, right-click menus) may use the window's whole
/// height. (Measured from the bar, not from where the popup is: egui places a popup it
/// hasn't measured yet wherever a default-sized box fits.)
fn body(ui: &mut Ui, hangs_from: Option<f32>, checks: bool, add: impl FnOnce(&mut Ui)) {
    let ctx = ui.ctx().clone();
    let root = find_menu_root(ui).id;
    ctx.data_mut(|d| {
        d.insert_temp(root.with("checks"), checks);
        d.remove::<Rect>(root.with("hover"));
        d.remove::<Rect>(root.with("open"));
    });
    let screen = ctx.content_rect();
    let frame = f32::from(MARGIN) + 1.0;
    let limit = match hangs_from {
        Some(top) => screen.bottom() - EDGE - top - 2.0 * frame,
        None => screen.height() - 2.0 * (EDGE + frame),
    };
    let limit = limit.max(ROW_H * 3.0);
    // The popup is as tall as it was last frame; let the list use all the room there is.
    ui.set_max_height(limit);

    let mem = root.with("scroll");
    let last: Scroll = ctx.data(|d| d.get_temp(mem)).unwrap_or_default();
    let slot = ui.painter().add(Shape::Noop);
    let mut dir = 0.0;
    if last.overflow && arrow(ui, icon::CARET_UP, last.offset > 0.5) {
        dir -= 1.0;
    }
    let list_h = if last.overflow { limit - 2.0 * ARROW_H } else { limit };
    let mut out = ScrollArea::vertical()
        .id_salt("menu-rows")
        .max_height(list_h)
        .auto_shrink([true, true])
        .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
        .content_margin(Margin::ZERO)
        .show(ui, add);
    let max = (out.content_size.y - out.inner_rect.height()).max(0.0);
    if last.overflow && arrow(ui, icon::CARET_DOWN, last.offset < last.max - 0.5) {
        dir += 1.0;
    }
    if dir != 0.0 {
        let dt = ctx.input(|i| i.stable_dt).min(0.05);
        out.state.offset.y = (out.state.offset.y + dir * SCROLL_SPEED * dt).clamp(0.0, max);
        out.state.store(&ctx, out.id);
        ctx.request_repaint();
    }
    let now = Scroll { overflow: out.content_size.y > limit + 0.5, offset: out.state.offset.y.clamp(0.0, max), max };
    if now.overflow != last.overflow {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(mem, now));

    highlight(ui, root, slot, out.inner_rect);
    // Rows fade out at an edge that has more beyond it.
    let (list, fill) = (out.inner_rect, ui.visuals().window_fill);
    let painter = ui.painter().with_clip_rect(list);
    if now.offset > 0.5 {
        glass::fade(&painter, Rect::from_min_max(list.min, pos2(list.right(), list.top() + FADE)), fill, true);
    }
    if now.offset < now.max - 0.5 {
        glass::fade(&painter, Rect::from_min_max(pos2(list.left(), list.bottom() - FADE), list.max), fill, false);
    }
    // The lit rim of the glass, along the top of the popup's frame.
    let outer = ui.min_rect().expand(frame);
    glass::sheen(&ui.painter().with_clip_rect(outer.expand(2.0)), outer, 10.0, ui.visuals().dark_mode);
}

/// The highlight behind the row under the pointer (or the row whose submenu is open),
/// gliding between rows on a spring.
fn highlight(ui: &Ui, root: Id, slot: egui::layers::ShapeIdx, clip: Rect) {
    let ctx = ui.ctx();
    let target: Option<Rect> = ctx.data(|d| d.get_temp(root.with("hover")).or_else(|| d.get_temp(root.with("open"))));
    let id = root.with("hl");
    let shown = motion::toggle(ctx, id.with("a"), target.is_some());
    let last: Option<Rect> = ctx.data(|d| d.get_temp(id));
    let Some(t) = target.or(last) else { return };
    if target.is_some() {
        ctx.data_mut(|d| d.insert_temp(id, t));
    }
    if last.is_none() || shown <= 0.02 {
        motion::spring_set(ctx, id.with("y"), t.top());
    }
    let y = motion::spring(ctx, id.with("y"), t.top());
    if shown > 0.0 {
        let rect = Rect::from_min_size(pos2(t.left(), y), t.size());
        ui.painter().with_clip_rect(clip.intersect(ui.clip_rect())).set(slot, Shape::rect_filled(rect, CornerRadius::same(6), tint(ui, shown)));
    }
}

/// A scroll arrow. True while the pointer rests on it (and there is more that way).
fn arrow(ui: &mut Ui, glyph: &str, more: bool) -> bool {
    let (rect, resp) = ui.allocate_at_least(vec2(0.0, ARROW_H), Sense::hover());
    let over = more && resp.hovered();
    let v = ui.visuals();
    let t = motion::toggle(ui.ctx(), resp.id.with("over"), over);
    if t > 0.0 {
        ui.painter().rect_filled(rect, CornerRadius::same(6), v.widgets.hovered.weak_bg_fill.gamma_multiply(t));
    }
    let color = if more { ui_kit::mix(v.weak_text_color(), v.text_color(), t) } else { v.weak_text_color().gamma_multiply(0.3) };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, ui_kit::icon_font(12.0), color);
    over
}

// ---------------------------------------------------------------------------
// Rows
// ---------------------------------------------------------------------------

struct Row<'a> {
    label: &'a str,
    /// Quiet text on the right: a shortcut, or where a file lives.
    hint: &'a str,
    check: Option<bool>,
    /// Opens a submenu.
    chevron: bool,
    enabled: bool,
}

fn row(ui: &mut Ui, r: Row<'_>) -> Response {
    let root = find_menu_root(ui).id;
    let gutter = if ui.data(|d| d.get_temp::<bool>(root.with("checks"))).unwrap_or(false) { GUTTER } else { 0.0 };
    let font = TextStyle::Button.resolve(ui.style());
    let mut job = egui::text::LayoutJob::simple_singleline(r.label.to_owned(), font.clone(), Color32::PLACEHOLDER);
    job.wrap = egui::text::TextWrapping::truncate_at_width(MAX_LABEL);
    let label = ui.painter().layout_job(job);
    let hint = (!r.hint.is_empty()).then(|| ui.painter().layout_no_wrap(r.hint.to_owned(), FontId::proportional(font.size - 1.0), Color32::PLACEHOLDER));
    let tail = hint.as_ref().map_or(0.0, |g| HINT_GAP + g.size().x) + if r.chevron { HINT_GAP } else { 0.0 };
    let desired = vec2(PAD + gutter + label.size().x + tail + PAD, ROW_H);
    let (rect, resp) = ui.allocate_at_least(desired, if r.enabled { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, r.enabled, r.label));

    let open = r.chevron && MenuState::from_ui(ui, |s, _| s.open_item == Some(SubMenu::id_from_widget_id(resp.id)));
    let hot = r.enabled && (resp.hovered() || resp.has_focus());
    if hot {
        ui.data_mut(|d| d.insert_temp(root.with("hover"), rect));
    } else if open {
        ui.data_mut(|d| d.insert_temp(root.with("open"), rect));
    }
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let v = ui.visuals();
    let (text, weak) = (v.text_color(), v.weak_text_color());
    let lit = motion::toggle(ui.ctx(), resp.id.with("lit"), hot || open);
    let fg = if r.enabled { text } else { weak.gamma_multiply(0.7) };
    let p = ui.painter();
    let mid = rect.center().y;
    if r.check == Some(true) {
        p.text(pos2(rect.left() + PAD + 6.0, mid), Align2::CENTER_CENTER, icon::CHECK, ui_kit::icon_font(13.0), accent(ui));
    }
    p.galley(pos2(rect.left() + PAD + gutter, mid - label.size().y / 2.0), label, fg);
    let mut right = rect.right() - PAD;
    if r.chevron {
        p.text(pos2(right, mid), Align2::RIGHT_CENTER, icon::CARET_RIGHT, ui_kit::icon_font(11.0), ui_kit::mix(weak, text, lit));
        right -= 16.0;
    }
    if let Some(g) = hint {
        p.galley(pos2(right - g.size().x, mid - g.size().y / 2.0), g, ui_kit::mix(weak, text, lit * 0.6));
    }
    resp
}

/// A menu row: `label`, a quiet `hint` on the right (a shortcut), and a check mark
/// when `check` is `Some(true)`.
pub fn item(ui: &mut Ui, label: &str, hint: &str, check: Option<bool>) -> Response {
    row(ui, Row { label, hint, check, chevron: false, enabled: true })
}

/// A row that can't be chosen, e.g. "No Recent Files".
pub fn note(ui: &mut Ui, label: &str) {
    row(ui, Row { label, hint: "", check: None, chevron: false, enabled: false });
}

/// A row that opens a submenu. `checks`: the submenu has rows with check marks.
pub fn submenu(ui: &mut Ui, label: &str, checks: bool, add: impl FnOnce(&mut Ui)) {
    let resp = row(ui, Row { label, hint: "", check: None, chevron: true, enabled: true });
    // Hang the submenu from the part of the row that is on screen: a row scrolled out of
    // the list must not open (or keep open) its submenu.
    let seen = resp.rect.intersect(ui.clip_rect());
    if seen.height() < ROW_H * 0.5 {
        return;
    }
    // egui opens a submenu whenever the pointer is inside its row's rectangle, even when
    // the row only just appeared there, or something else is on top of it. A menu that
    // appears under the cursor would then open the submenu in the frame of the click that
    // opened the menu, take that click for one outside itself, and close everything.
    // So: only while it is open already, or the pointer is really on the row.
    let open = MenuState::from_ui(ui, |s, _| s.open_item == Some(SubMenu::id_from_widget_id(resp.id)));
    if !(open || resp.contains_pointer() || resp.clicked()) {
        return;
    }
    let mut anchor = resp.clone();
    anchor.rect = seen;
    anchor.interact_rect = seen;
    let popup = SubMenu::new().show(ui, &anchor, |ui| body(ui, None, checks, add));
    if let Some(p) = &popup {
        motion::unfold(ui.ctx(), p.response.id, &p.response);
    }
}

/// A hairline between groups of rows.
pub fn separator(ui: &mut Ui) {
    let (rect, _) = ui.allocate_at_least(vec2(0.0, 9.0), Sense::hover());
    let color = glass::edge(ui.visuals().dark_mode);
    ui.painter().hline((rect.left() + PAD - 4.0)..=(rect.right() - PAD + 4.0), rect.center().y, Stroke::new(1.0, color));
}

/// A path as a menu row: the file's name, and its folder as the quiet hint (with the
/// home folder as "~", and the middle left out when it is long).
pub fn path_parts(path: &str) -> (String, String) {
    let p = std::path::Path::new(path);
    let name = p.file_name().map_or_else(|| path.to_owned(), |n| n.to_string_lossy().into_owned());
    let mut dir = p.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let home = home.to_string_lossy().into_owned();
        if !home.is_empty() && dir.starts_with(&home) {
            dir = format!("~{}", &dir[home.len()..]);
        }
    }
    let chars: Vec<char> = dir.chars().collect();
    if chars.len() > 44 {
        let head: String = chars[..16].iter().collect();
        let tail: String = chars[chars.len() - 26..].iter().collect();
        dir = format!("{head}…{tail}");
    }
    (name, dir)
}
