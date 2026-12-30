//! Settings → Appearance: pick a theme, change anything in it, keep it as your own.

use crate::app::{Action, App};
use crate::i18n::tr;
use crate::layout::Layout;
use crate::theme::{self, Theme};
use super::widgets::{section_title, settings_row};
use egui::{Color32, RichText, Ui};

fn colour(ui: &mut Ui, label: &str, c: &mut Color32) {
    settings_row(ui, label, "", |ui| {
        egui::color_picker::color_edit_button_srgba(ui, c, egui::color_picker::Alpha::Opaque);
    });
}

fn slider(ui: &mut Ui, label: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, step: f64) {
    settings_row(ui, label, "", |ui| {
        ui.add(egui::Slider::new(v, range).step_by(step));
    });
}

fn choice(ui: &mut Ui, label: &str, v: &mut u8, options: [&str; 3]) {
    settings_row(ui, label, "", |ui| {
        egui::ComboBox::from_id_source(("theme_choice", label)).selected_text(tr(options[*v as usize % 3])).width(170.0).show_ui(ui, |ui| {
            for (i, o) in options.iter().enumerate() {
                ui.selectable_value(v, i as u8, tr(o));
            }
        });
    });
}

fn file(ui: &mut Ui, label: &str, path: &mut String, kind: &str, extensions: &[&str]) {
    let shown = std::path::Path::new(path.as_str()).file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
    settings_row(ui, label, &shown, |ui| {
        if ui.button(tr("Choose…")).clicked() {
            if let Some(f) = rfd::FileDialog::new().add_filter(kind, extensions).pick_file() {
                *path = f.to_string_lossy().into_owned();
            }
        }
        if !path.is_empty() && ui.button(tr("Remove")).clicked() {
            path.clear();
        }
    });
}

/// The picture behind the window. A copy is kept with the themes, so moving the original changes nothing.
fn background(ui: &mut Ui, app: &mut App, t: &mut Theme) {
    let before = t.wallpaper.clone();
    file(ui, tr("Background image"), &mut t.wallpaper, "Image", &["png", "jpg", "jpeg", "webp"]);
    if t.wallpaper != before && !t.wallpaper.is_empty() {
        match theme::keep_background(std::path::Path::new(&t.wallpaper)) {
            Ok(copy) => t.wallpaper = copy.to_string_lossy().into_owned(),
            Err(e) => {
                app.toast(crate::i18n::trf("Couldn't use that picture ({})", &[&e]));
                t.wallpaper = before;
            }
        }
    }
    if !t.wallpaper.is_empty() {
        slider(ui, tr("Wallpaper strength"), &mut t.wallpaper_opacity, 0.05..=1.0, 0.05);
    }
}

fn choose(app: &mut App, name: String) {
    theme::select(&name);
    app.store.settings.theme = name;
    app.actions.push(Action::SaveSettings);
}

/// Another theme comes as it was designed: every panel back in its place and at its own size.
fn switch_to(app: &mut App, name: String) {
    app.store.settings.layout = Layout::default();
    crate::layout::set(&app.store.settings.layout);
    choose(app, name);
}

pub fn appearance(ui: &mut Ui, app: &mut App) {
    section_title(ui, tr("Appearance"));
    let current = if app.store.settings.theme.is_empty() { theme::DEFAULT_NAME.to_string() } else { app.store.settings.theme.clone() };
    let mut picked = None;
    settings_row(ui, tr("Theme"), "", |ui| {
        egui::ComboBox::from_id_source("theme").selected_text(&current).width(260.0).height(420.0).show_ui(ui, |ui| {
            for e in theme::all() {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(36.0, 14.0), egui::Sense::hover());
                    for (i, c) in [e.theme.panel, e.theme.raised, e.theme.accent].into_iter().enumerate() {
                        ui.painter().rect_filled(egui::Rect::from_min_size(r.min + egui::vec2(i as f32 * 12.0, 0.0), egui::vec2(12.0, 14.0)), 0.0, c);
                    }
                    if ui.selectable_label(e.name == current, &e.name).clicked() {
                        picked = Some(e.name.clone());
                    }
                });
            }
        });
    });
    if let Some(name) = picked {
        switch_to(app, name);
    }

    let open_id = egui::Id::new("theme_editor_open");
    let mut open: bool = ui.data(|d| d.get_temp(open_id)).unwrap_or(false);
    ui.horizontal(|ui| {
        if ui.selectable_label(open, tr("Customize")).clicked() {
            open = !open;
        }
        // Back to the chosen theme as it comes: its colours, and every panel where and as big as it puts them.
        let original = theme::all().into_iter().find(|e| e.name == current).map(|e| e.theme).unwrap_or_default();
        let moved = app.store.settings.layout != Layout::default();
        if ui.add_enabled(moved || theme::get() != original, egui::Button::new(tr("Reset theme"))).clicked() {
            theme::set(original);
            app.store.settings.layout = Layout::default();
            crate::layout::set(&app.store.settings.layout);
            app.actions.push(Action::SaveSettings);
            ui.ctx().request_repaint();
        }
        if ui.button(tr("Import theme")).clicked() {
            if let Some(f) = rfd::FileDialog::new().add_filter("Theme", &["css", "ini"]).pick_file() {
                match theme::import(&f) {
                    Some(name) => switch_to(app, name),
                    None => app.toast(tr("That file has no theme")),
                }
            }
        }
        if ui.button(tr("Open themes folder")).clicked() {
            crate::sys::open_url(&theme::folder().to_string_lossy());
        }
    });
    ui.data_mut(|d| d.insert_temp(open_id, open));
    ui.add_space(10.0);
    if !open {
        return;
    }

    let before = theme::get();
    let mut t: Theme = before.clone();
    background(ui, app, &mut t);
    ui.label(RichText::new(tr("Colors")).strong());
    colour(ui, tr("Window background"), &mut t.bg);
    colour(ui, tr("Panels"), &mut t.panel);
    colour(ui, tr("Cards"), &mut t.card);
    colour(ui, tr("Buttons"), &mut t.raised);
    colour(ui, tr("Hover"), &mut t.hover);
    colour(ui, tr("Menus"), &mut t.popup);
    colour(ui, tr("Text"), &mut t.text);
    colour(ui, tr("Secondary text"), &mut t.muted);
    colour(ui, tr("Accent"), &mut t.accent);
    colour(ui, tr("Play button"), &mut t.play_bg);
    colour(ui, tr("Play icon"), &mut t.play_color);
    colour(ui, tr("Panel border"), &mut t.panel_border);
    ui.label(RichText::new(tr("Shapes")).strong());
    slider(ui, tr("Panel corners"), &mut t.panel_radius, 0.0..=40.0, 1.0);
    slider(ui, tr("Card corners"), &mut t.card_radius, 0.0..=30.0, 1.0);
    slider(ui, tr("Button corners"), &mut t.button_radius, 0.0..=30.0, 1.0);
    slider(ui, tr("Cover corners"), &mut t.cover_radius, 0.0..=40.0, 1.0);
    slider(ui, tr("Spacing"), &mut t.gap, 4.0..=28.0, 1.0);
    slider(ui, tr("Row height"), &mut t.row_height, 46.0..=68.0, 1.0);
    slider(ui, tr("Card size"), &mut t.cover_size, 120.0..=260.0, 2.0);
    ui.label(RichText::new(tr("Layout")).strong());
    slider(ui, tr("Page color wash"), &mut t.page_tint, 0.0..=1.0, 0.05);
    // Applied when released: resizing under the pointer would move the slider away from it.
    let scale_id = egui::Id::new("theme_text_scale");
    let mut scale: f32 = ui.data(|d| d.get_temp(scale_id)).unwrap_or(t.text_scale);
    settings_row(ui, tr("Text size"), "", |ui| {
        let r = ui.add(egui::Slider::new(&mut scale, 0.8..=1.5).step_by(0.05));
        if r.dragged() {
            ui.data_mut(|d| d.insert_temp(scale_id, scale));
        } else {
            if r.changed() || r.drag_stopped() {
                t.text_scale = scale;
            }
            ui.data_mut(|d| d.remove::<f32>(scale_id));
        }
    });
    choice(ui, tr("Titles"), &mut t.title_case, ["Normal", "UPPERCASE", "lowercase"]);
    choice(ui, tr("Song lists"), &mut t.lists, ["Plain", "Lines", "Stripes"]);
    settings_row(ui, tr("Glass panels"), "", |ui| {
        ui.checkbox(&mut t.glass, "");
    });
    if t.glass {
        colour(ui, tr("Background glow"), &mut t.glow);
    }
    settings_row(ui, tr("Floating player"), "", |ui| {
        ui.checkbox(&mut t.player_float, "");
    });
    settings_row(ui, tr("Navigation in library"), "", |ui| {
        ui.checkbox(&mut t.nav_sidebar, "");
    });
    settings_row(ui, tr("Player on top"), "", |ui| {
        ui.checkbox(&mut t.player_top, "");
    });
    settings_row(ui, tr("Library on the right"), "", |ui| {
        ui.checkbox(&mut t.library_right, "");
    });
    file(ui, tr("Font file"), &mut t.font_file, "Font", &["ttf", "otf"]);
    if t != before {
        theme::set(t.clone());
        ui.ctx().request_repaint();
    }

    let name_id = egui::Id::new("theme_name");
    let mut name: String = ui.data(|d| d.get_temp(name_id)).unwrap_or_default();
    let own = theme::all().into_iter().find(|e| e.name == current).and_then(|e| e.file);
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut name).hint_text(tr("Theme name")).desired_width(220.0));
        if ui.add_enabled(!name.trim().is_empty(), egui::Button::new(tr("Save theme"))).clicked() {
            match theme::save(&name, &t) {
                Ok(saved) => {
                    name.clear();
                    choose(app, saved);
                    app.toast(tr("Theme saved"));
                }
                Err(e) => app.toast(e.to_string()),
            }
        }
        // Only a single-theme file of your own that you made here or imported as CSS.
        if let Some(f) = own.filter(|f| f.extension().is_some_and(|e| e == "css")) {
            if ui.button(tr("Delete theme")).clicked() && std::fs::remove_file(f).is_ok() {
                choose(app, String::new());
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(name_id, name));
    ui.add_space(10.0);
}
