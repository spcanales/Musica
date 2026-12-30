//! Settings → Appearance → Arrange: order, hide and place the parts of the window.

use super::widgets::section_title;
use crate::app::{Action, App};
use crate::i18n::tr;
use crate::layout::{self, Layout};
use egui::{RichText, Ui};

pub fn label(name: &str) -> &str {
    tr(match name {
        "filters" => "Filter buttons",
        "shortcuts" => "Quick picks",
        "made_for" => "Made For",
        "top_mixes" => "Your top mixes",
        "recents" => "Recents",
        "stations" => "Recommended Stations",
        "cover" => "Cover",
        "related" => "Related music videos",
        "in_video" => "In this video",
        "artist" => "About the artist",
        "credits" => "Credits",
        "liked" => "Liked Songs",
        "local" => "Local files",
        "downloads" => "Downloads",
        "history" => "Listening history",
        "song" => "Current song",
        "controls" => "Controls",
        "extras" => "Extras",
        "shuffle" => "Shuffle",
        "prev" => "Previous",
        "next" => "Next",
        "repeat" => "Repeat",
        "heart" => "Like",
        "volume" => "Volume",
        "queue" => "Queue",
        "lyrics" => "Lyrics",
        "panel" => "Now playing view",
        "arrows" => "Back and forward",
        _ => "Home",
    })
}

/// One list: drag the handle or press the arrows to move, untick to hide.
fn list(ui: &mut Ui, l: &mut Layout, title: &str, id: &'static str, saved: fn(&mut Layout) -> &mut Vec<String>, all: &[&'static str], hideable: bool) {
    ui.label(RichText::new(title).strong());
    let mut order = layout::order(saved(l), all);
    let mut moved: Option<(usize, usize)> = None;
    for (i, name) in order.iter().enumerate() {
        let row = ui.horizontal(|ui| {
            ui.dnd_drag_source(egui::Id::new((id, *name)), (id, i), |ui| {
                ui.label("≡");
            });
            if ui.add_enabled(i > 0, egui::Button::new("▲").small()).clicked() {
                moved = Some((i, i - 1));
            }
            if ui.add_enabled(i + 1 < order.len(), egui::Button::new("▼").small()).clicked() {
                moved = Some((i, i + 1));
            }
            if hideable {
                let mut on = !l.is_hidden(id, name);
                if ui.checkbox(&mut on, label(name)).changed() {
                    l.set_hidden(id, name, !on);
                }
            } else {
                ui.label(label(name));
            }
        });
        if let Some(p) = row.response.dnd_release_payload::<(&'static str, usize)>() {
            if p.0 == id {
                moved = Some((p.1, i));
            }
        }
    }
    if let Some((from, to)) = moved {
        let item = order.remove(from);
        order.insert(to, item);
        *saved(l) = order.iter().map(|s| s.to_string()).collect();
    }
    ui.add_space(8.0);
}

pub fn arrange(ui: &mut Ui, app: &mut App) {
    section_title(ui, tr("Arrange"));
    if ui.button(crate::i18n::keys("Drag panels on screen (Ctrl+E)")).clicked() {
        super::dock::set_arranging(ui.ctx(), true);
    }
    ui.add_space(6.0);
    let open_id = egui::Id::new("layout_editor_open");
    let mut open: bool = ui.data(|d| d.get_temp(open_id)).unwrap_or(false);
    if ui.selectable_label(open, tr("Sections and buttons")).clicked() {
        open = !open;
    }
    ui.data_mut(|d| d.insert_temp(open_id, open));
    ui.add_space(8.0);
    if !open {
        return;
    }
    let before = app.store.settings.layout.clone();
    let mut l = before.clone();
    ui.label(tr("Drag ≡ or use the arrows. Untick to hide."));
    ui.add_space(8.0);
    list(ui, &mut l, tr("Home page"), "home", |l| &mut l.home, &layout::HOME, true);
    list(ui, &mut l, tr("Now playing panel"), "now", |l| &mut l.now, &layout::NOW, true);
    list(ui, &mut l, tr("Library shortcuts"), "pinned", |l| &mut l.pinned, &layout::PINNED, true);
    list(ui, &mut l, tr("Player bar"), "player", |l| &mut l.player, &layout::PLAYER, false);
    ui.label(RichText::new(tr("Buttons shown")).strong());
    ui.horizontal_wrapped(|ui| {
        for name in layout::BUTTONS {
            let mut on = l.button(name);
            if ui.checkbox(&mut on, label(name)).changed() {
                l.set_hidden("button", name, !on);
            }
        }
    });
    ui.add_space(8.0);
    if ui.button(tr("Reset layout")).clicked() {
        l = Layout::default();
    }
    ui.add_space(10.0);
    if l != before {
        layout::set(&l);
        app.store.settings.layout = l;
        app.actions.push(Action::SaveSettings);
    }
}
