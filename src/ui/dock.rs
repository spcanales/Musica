//! Panels anywhere: on an edge or floating, and the arrange mode where they are dragged there.

use super::widgets::{bold, paint_cover, reg, text_trunc};
use crate::app::{Action, App, Route};
use crate::i18n::tr;
use crate::layout::{Dock, Layout};
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, Id, Rect, Sense, Stroke, Ui};

pub fn arranging(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(Id::new("arranging"))).unwrap_or(false)
}

pub fn set_arranging(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(Id::new("arranging"), on));
    ctx.request_repaint();
}

/// Remembers where a panel was drawn, for the arrange mode's handles.
pub fn seen(ctx: &egui::Context, panel: &str, rect: Rect) {
    let frame = ctx.frame_nr();
    ctx.data_mut(|d| d.insert_temp(Id::new(("dock_rect", panel)), (frame, rect)));
}

fn name(panel: &str) -> &str {
    tr(match panel {
        "library" => "Your Library",
        "now" => "Now playing view",
        "player" => "Player bar",
        _ => "Search bar",
    })
}

#[derive(Clone, Copy, PartialEq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
    /// A floating panel's lower right corner.
    Corner,
}

pub fn edge_mark(ui: &Ui, grip: Rect, edge: Edge, hot: bool) {
    let size = if matches!(edge, Edge::Left | Edge::Right) { vec2(4.0, 44.0) } else { vec2(44.0, 4.0) };
    let color = if hot { theme::accent() } else { theme::overlay(90) };
    ui.painter().rect_filled(Rect::from_center_size(grip.center(), size), 2.0, color);
}

/// A handle to drag a panel bigger or smaller; a double-click gives it its usual size back.
pub fn resizer(ui: &mut Ui, app: &mut App, panel: &str, rect: Rect, edge: Edge, now: [f32; 2]) {
    let grip = match edge {
        Edge::Left => Rect::from_min_max(rect.left_top(), pos2(rect.left() + 8.0, rect.bottom())),
        Edge::Right => Rect::from_min_max(pos2(rect.right() - 8.0, rect.top()), rect.right_bottom()),
        Edge::Top => Rect::from_min_max(rect.left_top(), pos2(rect.right(), rect.top() + 6.0)),
        Edge::Bottom => Rect::from_min_max(pos2(rect.left(), rect.bottom() - 6.0), rect.right_bottom()),
        Edge::Corner => Rect::from_min_max(rect.right_bottom() - vec2(22.0, 22.0), rect.right_bottom()),
    };
    let resp = ui.interact(grip, Id::new(("resize_panel", panel)), Sense::click_and_drag());
    let hot = resp.hovered() || resp.dragged();
    if hot {
        ui.ctx().set_cursor_icon(match edge {
            Edge::Left | Edge::Right => egui::CursorIcon::ResizeHorizontal,
            Edge::Top | Edge::Bottom => egui::CursorIcon::ResizeVertical,
            Edge::Corner => egui::CursorIcon::ResizeNwSe,
        });
    }
    // A floating panel's corner has no mark: the resize cursor shows it can be pulled.
    if edge != Edge::Corner && (hot || ui.ctx().pointer_hover_pos().is_some_and(|p| rect.contains(p))) {
        // A short bar in the middle of the edge shows where to pull.
        edge_mark(ui, grip, edge, hot);
    }
    let l = &mut app.store.settings.layout;
    if resp.double_clicked() {
        l.sizes.remove(panel);
    } else if resp.dragged() {
        let d = resp.drag_delta();
        // Carry on from what is drawn, so a size past its limit does not need dragging back first.
        let [w, h] = now;
        let size = match edge {
            Edge::Left => [w - d.x, h],
            Edge::Right => [w + d.x, h],
            Edge::Top => [w, h - d.y],
            Edge::Bottom => [w, h + d.y],
            // A floating panel is placed by its middle: it grows twice as far as the pointer moves.
            Edge::Corner => [w + d.x * 2.0, h + d.y * 2.0],
        };
        l.sizes.insert(panel.to_string(), size);
    } else if !resp.drag_stopped() {
        return;
    }
    crate::layout::set(l);
    if resp.drag_stopped() || resp.double_clicked() {
        app.actions.push(Action::SaveSettings);
    }
}

/// A panel floating over the page, centred where it was dropped and kept inside the window.
pub fn floating(ctx: &egui::Context, panel: &str, size: egui::Vec2, at: egui::Pos2, add: impl FnOnce(&mut Ui, Rect)) {
    let rect = float_rect(ctx.screen_rect(), size, at);
    let (min, size) = (rect.min, rect.size());
    seen(ctx, panel, rect);
    egui::Area::new(Id::new(("floating", panel))).order(egui::Order::Middle).fixed_pos(min).show(ctx, |ui| {
        ui.allocate_exact_size(size, Sense::click());
        let t = theme::get();
        let round = 30.0_f32.min(t.panel_radius * 1.4);
        for (grow, alpha) in [(14.0, 14), (8.0, 22), (3.0, 34)] {
            ui.painter().rect_filled(rect.translate(vec2(0.0, 6.0)).expand(grow), round + grow, Color32::from_black_alpha(alpha));
        }
        ui.painter().rect_filled(rect, round, Color32::from_rgba_unmultiplied(t.panel.r(), t.panel.g(), t.panel.b(), 255));
        ui.painter().rect_stroke(rect.shrink(0.5), round, Stroke::new(1.0_f32, theme::overlay(34)));
        ui.set_clip_rect(rect.expand(20.0));
        add(ui, rect);
    });
}

pub struct Shelf {
    pub title: String,
    pub sub: String,
    pub cover: Option<String>,
    /// "liked", "local", "downloads", "history", or empty for a cover of its own.
    pub id: &'static str,
    pub route: Route,
}

fn shelf_cover(ui: &mut Ui, app: &mut App, e: &Shelf, c: Rect) {
    match e.id {
        "liked" => super::widgets::liked_cover(ui, c, 4.0),
        "local" => super::widgets::simple_cover(ui, c, Color32::from_rgb(0x3A, 0x8D, 0xB5), "♫"),
        "downloads" => super::widgets::simple_cover(ui, c, Color32::from_rgb(0x1E, 0x32, 0x64), "↓"),
        "history" => super::widgets::simple_cover(ui, c, Color32::from_rgb(0x50, 0x3A, 0x8C), "⏱"),
        _ => paint_cover(ui, &mut app.images, e.cover.as_deref(), c, 6.0, &e.title),
    }
}

/// The library away from the sides, laid out to suit its shape: a row when low, a list when narrow,
/// else tiles that wrap.
pub fn library_fit(ui: &mut Ui, app: &mut App, entries: Vec<Shelf>) {
    let room = ui.available_size();
    if room.y < 170.0 {
        egui::ScrollArea::horizontal().id_source("library_row").auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                for e in &entries {
                    tile(ui, app, e);
                }
            });
        });
    } else if room.x < 460.0 {
        egui::ScrollArea::vertical().id_source("library_list").auto_shrink([false, false]).show(ui, |ui| {
            for e in &entries {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 60.0), Sense::click());
                if resp.hovered() || app.route == e.route {
                    ui.painter().rect_filled(r, theme::card_radius(), theme::veil(24));
                }
                let c = Rect::from_min_size(r.min + vec2(6.0, 6.0), vec2(48.0, 48.0));
                shelf_cover(ui, app, e, c);
                let (x, w) = (c.right() + 12.0, r.right() - c.right() - 20.0);
                text_trunc(ui, pos2(x, r.center().y - 1.0), &e.title, reg(15.0), theme::text(), w, Align2::LEFT_BOTTOM);
                text_trunc(ui, pos2(x, r.center().y + 2.0), &e.sub, reg(12.5), theme::muted(), w, Align2::LEFT_TOP);
                if resp.clicked() {
                    app.actions.push(Action::Navigate(e.route.clone()));
                }
            }
        });
    } else {
        egui::ScrollArea::vertical().id_source("library_grid").auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for e in &entries {
                    tile(ui, app, e);
                }
            });
        });
    }
}

fn tile(ui: &mut Ui, app: &mut App, e: &Shelf) {
    let (r, resp) = ui.allocate_exact_size(vec2(86.0, 86.0), Sense::click());
    if resp.hovered() || app.route == e.route {
        ui.painter().rect_filled(r, theme::card_radius(), theme::veil(24));
    }
    let c = Rect::from_center_size(pos2(r.center().x, r.top() + 32.0), vec2(52.0, 52.0));
    shelf_cover(ui, app, e, c);
    text_trunc(ui, pos2(r.center().x, r.bottom() - 12.0), &e.title, reg(12.0), theme::text(), r.width() - 6.0, Align2::CENTER_CENTER);
    if resp.on_hover_text(&e.title).clicked() {
        app.actions.push(Action::Navigate(e.route.clone()));
    }
}

/// Below this width the player's parts are stacked.
pub const PLAYER_FLAT: f32 = 560.0;
const PLAYER_NARROWEST: f32 = 260.0;
const PLAYER_STANDING: f32 = 310.0;

/// How close to the window's edge the pointer must be for a panel to dock there; anywhere else it floats.
const EDGE: f32 = 28.0;

/// Where letting go at `p` would put a panel: docked on an edge, or floating.
pub fn target(screen: Rect, p: egui::Pos2, panel: &str) -> Dock {
    if panel == "bar" {
        return if p.y < screen.center().y { Dock::Top } else { Dock::Bottom };
    }
    let edges = [(p.x - screen.left(), Dock::Left), (screen.right() - p.x, Dock::Right), (p.y - screen.top(), Dock::Top), (screen.bottom() - p.y, Dock::Bottom)];
    let (d, dock) = edges.into_iter().fold((f32::MAX, Dock::Float), |a, b| if b.0 < a.0 { b } else { a });
    if d < EDGE { dock } else { Dock::Float }
}

/// A floating panel's size: the person's own, else the usual one for where they put it.
pub fn float_size(panel: &str, screen: Rect) -> egui::Vec2 {
    let (key, usual, min) = match panel {
        "player" => ("player_float", [760.0, 92.0], [PLAYER_NARROWEST, 84.0]),
        "library" => ("library", [420.0, 116.0], [220.0, 110.0]),
        _ => ("now_float", [364.0, 620.0], [260.0, 260.0]),
    };
    let max = [screen.width() - 16.0, screen.height() - 16.0];
    let [w, mut h] = crate::layout::get().size(key, usual, min, max);
    if panel == "player" {
        // Too narrow to lie flat, it stands: that needs the height for three parts.
        h = if w < PLAYER_FLAT { h.max(PLAYER_STANDING) } else { h.min(240.0) };
    }
    vec2(w, h)
}

/// The floating panel's rectangle for a middle at `at`, kept inside the window.
pub fn float_rect(screen: Rect, size: egui::Vec2, at: egui::Pos2) -> Rect {
    let screen = screen.shrink(8.0);
    let size = size.min(screen.size());
    let min = pos2(
        (at.x - size.x / 2.0).clamp(screen.left(), screen.right() - size.x),
        (at.y - size.y / 2.0).clamp(screen.top(), screen.bottom() - size.y),
    );
    Rect::from_min_size(min, size)
}

fn preview(screen: Rect, dock: Dock, floating: Rect) -> Rect {
    match dock {
        Dock::Left => Rect::from_min_size(screen.min, vec2(90.0, screen.height())),
        Dock::Right => Rect::from_min_size(pos2(screen.right() - 90.0, screen.top()), vec2(90.0, screen.height())),
        Dock::Top => Rect::from_min_size(screen.min, vec2(screen.width(), 70.0)),
        Dock::Bottom => Rect::from_min_size(pos2(screen.left(), screen.bottom() - 70.0), vec2(screen.width(), 70.0)),
        Dock::Float => floating,
    }
}

/// Panel moving: a grip on the panel under the pointer at any time; in arrange mode (Ctrl+E) the whole
/// panel is the handle, with a toolbar for panels that are not on screen.
pub fn overlay(ctx: &egui::Context, app: &mut App) {
    let arranging = arranging(ctx);
    let screen = ctx.screen_rect();
    let frame = ctx.frame_nr();
    let drag_id = Id::new("dock_drag");
    let mut dragged: Option<&'static str> = None;
    // Which panel is in the hand. Kept by us: the grip itself is gone once the pointer leaves its panel.
    let held_id = Id::new("dock_held");
    let grabbed: Option<(&'static str, egui::Pos2, egui::Vec2)> = ctx.data(|d| d.get_temp(held_id));
    let held = grabbed.map(|g| g.0);
    let mut dropped: Option<(&'static str, egui::Pos2, egui::Vec2)> = None;
    let mut handle = |ui: &mut Ui, rect: Rect, panel: &'static str, key: &str| {
        // Without this the overlay has no size, and presses fall through to what is under it.
        ui.expand_to_include_rect(rect);
        let resp = ui.interact(rect, Id::new((drag_id, key, panel)), Sense::click_and_drag());
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        // From the press on, not once it has moved: a quick drag has left the panel by then.
        if resp.is_pointer_button_down_on() {
            dragged = Some(panel);
        }
        resp.hovered()
    };
    for panel in crate::layout::PANELS {
        let at: Option<(u64, Rect)> = ctx.data(|d| d.get_temp(Id::new(("dock_rect", panel))));
        let Some((seen_at, rect)) = at else { continue };
        if frame > seen_at + 1 {
            continue;
        }
        if !arranging {
            // Where the grip does not cover a button: beside the arrows and the player's cover, else top middle.
            let x = match panel {
                "bar" => rect.left() + 112.0,
                "player" => rect.left() + 40.0,
                _ => rect.center().x,
            };
            let grip = Rect::from_center_size(pos2(x, rect.top() + 6.0), vec2(48.0, 12.0));
            let near = ctx.pointer_hover_pos().is_some_and(|p| rect.contains(p));
            if near || held == Some(panel) {
                egui::Area::new(Id::new(("dock_grip", panel))).order(egui::Order::Foreground).fixed_pos(grip.min).show(ctx, |ui| {
                    ui.set_clip_rect(screen);
                    let hot = handle(ui, grip, panel, "grip");
                    let color = if hot { theme::accent() } else { theme::overlay(90) };
                    ui.painter().rect_filled(Rect::from_center_size(grip.center(), vec2(36.0, 4.0)), 2.0, color);
                });
            }
            continue;
        }
        egui::Area::new(Id::new(("dock_handle", panel))).order(egui::Order::Foreground).fixed_pos(rect.min).show(ctx, |ui| {
            ui.set_clip_rect(screen);
            let hot = handle(ui, rect, panel, "panel");
            ui.painter().rect_filled(rect.shrink(2.0), 12.0, Color32::from_black_alpha(if hot { 70 } else { 120 }));
            ui.painter().rect_stroke(rect.shrink(2.0), 12.0, Stroke::new(2.0_f32, theme::accent()));
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, if rect.width() < 160.0 { "≡".to_string() } else { format!("≡  {}", name(panel)) }, bold(17.0), Color32::WHITE);
        });
    }
    let mut done = false;
    let mut reset = false;
    if arranging {
    egui::Area::new(Id::new("dock_toolbar")).order(egui::Order::Foreground).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
        egui::Frame::popup(ui.style()).inner_margin(egui::Margin::same(16.0)).show(ui, |ui| {
            ui.set_width(420.0);
            ui.label(tr("Drag a panel anywhere to let it float, or right to an edge to dock it. Drag home sections by their names."));
            ui.add_space(8.0);
            // Panels that are not on screen right now can be dragged from here.
            ui.horizontal_wrapped(|ui| {
                for panel in crate::layout::PANELS {
                    let text = format!("≡ {}", name(panel));
                    let (r, _) = ui.allocate_exact_size(vec2(200.0, 30.0), Sense::hover());
                    let hot = handle(ui, r, panel, "chip");
                    ui.painter().rect_filled(r, 8.0, theme::veil(if hot { 50 } else { 24 }));
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, text, reg(14.0), theme::text());
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                done = ui.button(tr("Done")).clicked();
                reset = ui.button(tr("Reset layout")).clicked();
            });
        });
    });
    }
    let pointer = ctx.input(|i| i.pointer.interact_pos().or(i.pointer.latest_pos()));
    let mut carried = None;
    if let (Some(panel), Some(p)) = (held.or(dragged), pointer) {
        let from = grabbed.map_or(p, |g| g.1);
        // A floating panel stays under the hand as it was grabbed; a docked one centres on the pointer.
        let offset = grabbed.map_or_else(
            || {
                let at: Option<(u64, Rect)> = ctx.data(|d| d.get_temp(Id::new(("dock_rect", panel))));
                match at {
                    Some((_, r)) if theme::place(panel).dock == Dock::Float && r.contains(p) => r.center() - p,
                    _ => vec2(0.0, 0.0),
                }
            },
            |g| g.2,
        );
        // A click that never moved drops nothing.
        let moved = from.distance(p) > 12.0;
        if ctx.input(|i| i.pointer.primary_down()) {
            ctx.data_mut(|d| d.insert_temp(held_id, (panel, from, offset)));
            carried = moved.then_some((panel, offset));
        } else {
            dropped = moved.then_some((panel, p, offset));
            ctx.data_mut(|d| d.remove::<(&'static str, egui::Pos2, egui::Vec2)>(held_id));
        }
    }
    if let (Some((panel, offset)), Some(p)) = (carried, pointer) {
        let dock = target(screen, p, panel);
        let r = preview(screen, dock, float_rect(screen, float_size(panel, screen), p + offset));
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new("dock_preview")));
        let a = theme::accent();
        painter.rect_filled(r, 16.0, Color32::from_rgba_unmultiplied(a.r(), a.g(), a.b(), 50));
        painter.rect_stroke(r, 16.0, Stroke::new(2.0_f32, a));
        painter.text(p + vec2(14.0, 14.0), Align2::LEFT_TOP, name(panel), bold(14.0), theme::text());
    }
    if let Some((panel, p, offset)) = dropped {
        let dock = target(screen, p, panel);
        let at = if dock == Dock::Float && panel != "bar" { float_rect(screen, float_size(panel, screen), p + offset).center() } else { p };
        let order = theme::panel_order();
        let l = &mut app.store.settings.layout;
        l.dock(panel, dock, (at.x - screen.left()) / screen.width(), (at.y - screen.top()) / screen.height(), true, &order);
        crate::layout::set(l);
        app.actions.push(Action::SaveSettings);
    }
    if reset {
        app.store.settings.layout = Layout::default();
        crate::layout::set(&app.store.settings.layout);
        app.actions.push(Action::SaveSettings);
    }
    if arranging && (done || ctx.input(|i| i.key_pressed(egui::Key::Escape))) {
        set_arranging(ctx, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_dock_only_at_the_very_edge() {
        let s = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0));
        assert_eq!(target(s, pos2(10.0, 300.0), "now"), Dock::Left);
        assert_eq!(target(s, pos2(500.0, 690.0), "library"), Dock::Bottom);
        assert_eq!(target(s, pos2(500.0, 600.0), "player"), Dock::Float);
        assert_eq!(target(s, pos2(60.0, 300.0), "player"), Dock::Float);
        assert_eq!(target(s, pos2(500.0, 500.0), "bar"), Dock::Bottom);
    }

    #[test]
    fn a_floating_panel_stays_inside_the_window() {
        let s = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0));
        let r = float_rect(s, vec2(760.0, 92.0), pos2(0.0, 900.0));
        assert_eq!((r.left(), r.bottom()), (8.0, 692.0));
    }
}
