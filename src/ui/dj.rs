use super::*;
use egui::{RichText, Ui};

pub(super) fn button(ui: &mut Ui, app: &mut App, size: f32) {
    let id = egui::Id::new("musica_dj");
    let (rect, disc) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let on = app.dj.enabled;
    let c = rect.center();
    let r = size * 0.306;
    let p = ui.painter();
    let color = if on {
        theme::accent()
    } else if disc.hovered() {
        theme::text()
    } else {
        theme::muted()
    };
    if on || disc.hovered() {
        p.circle_filled(
            c,
            size * 0.49,
            if on {
                color.gamma_multiply(0.18)
            } else {
                theme::overlay(16)
            },
        );
    }
    p.circle_stroke(c, r, Stroke::new(1.8, color));
    p.circle_filled(c, r * 0.42, color);
    p.circle_filled(c, r * 0.14, theme::bg());
    let angle = if on && app.status.playing {
        app.status.position_ms as f32 * 0.0027
    } else {
        0.0
    };
    for start in [0.28, 3.42] {
        let arc = (0..=11)
            .map(|i| c + egui::Vec2::angled(angle + start + i as f32 * 0.1) * r * 0.72)
            .collect();
        p.add(egui::Shape::line(arc, Stroke::new(1.4, color)));
    }
    if on {
        p.circle_filled(c + vec2(0., r + 4.), 1.6, color);
    }
    let disc = disc.on_hover_text(if on {
        "Desactivar DJ · Clic derecho para ajustar"
    } else {
        "Activar DJ · Clic derecho para ajustar"
    });
    if disc.clicked() {
        app.set_dj(!on);
        ui.memory_mut(|m| {
            if on {
                m.close_popup()
            } else {
                m.open_popup(id)
            }
        });
    }
    if disc.secondary_clicked() {
        ui.memory_mut(|m| m.toggle_popup(id));
    }
    egui::popup::popup_above_or_below_widget(
        ui,
        id,
        &disc,
        egui::AboveOrBelow::Above,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            egui::Frame::none()
                .inner_margin(egui::Margin::symmetric(11., 8.))
                .show(ui, |ui| {
                    ui.set_width(294.);
                    ui.visuals_mut().selection.bg_fill = theme::accent().gamma_multiply(0.21);
                    ui.visuals_mut().selection.stroke = Stroke::new(1., theme::accent());
                    ui.spacing_mut().item_spacing = vec2(7., 8.);
                    ui.add_space(4.);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Modo DJ")
                                .font(bold(18.))
                                .color(theme::text()),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let mut active = app.dj.enabled;
                            if ui
                                .toggle_value(
                                    &mut active,
                                    if app.dj.enabled { "Activo" } else { "Inactivo" },
                                )
                                .clicked()
                            {
                                app.set_dj(active);
                                if !active {
                                    ui.memory_mut(|m| m.close_popup());
                                }
                            }
                        });
                    });
                    let s = &app.store.settings;
                    let (mut seconds, mut fade) = (s.dj_seconds, s.dj_fade);
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Tiempo por canción").font(bold(14.)));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{}:{:02}", seconds / 60, seconds % 60))
                                    .font(bold(15.))
                                    .color(theme::accent()),
                            );
                        });
                    });
                    ui.horizontal(|ui| {
                        for (n, label) in [
                            (30, "30 s"),
                            (60, "1 min"),
                            (90, "1:30"),
                            (120, "2 min"),
                            (180, "3 min"),
                        ] {
                            if ui.selectable_label(n == seconds, label).clicked() {
                                seconds = n;
                            }
                        }
                    });
                    ui.spacing_mut().slider_width = 206.;
                    let duration_slider =
                        ui.add(egui::Slider::new(&mut seconds, 10..=600).suffix(" s"));
                    ui.label(RichText::new("Fundido entre pistas").font(bold(14.)));
                    let max_fade = 12.min(seconds / 2);
                    fade = fade.min(max_fade);
                    let fade_slider =
                        ui.add(egui::Slider::new(&mut fade, 1..=max_fade).suffix(" s"));
                    let changed = (seconds, fade) != (s.dj_seconds, s.dj_fade);
                    if changed {
                        app.dj_configure(seconds, fade);
                    }
                    // The store includes the whole library. Commit only once per drag.
                    if duration_slider.drag_stopped()
                        || fade_slider.drag_stopped()
                        || (changed && !duration_slider.dragged() && !fade_slider.dragged())
                    {
                        app.store.save();
                    }
                    ui.separator();
                    if app.dj.enabled && app.current.is_some() && app.queue.len() > 1 {
                        let a = app.current.as_ref().and_then(|t| app.dj.beat(t));
                        let next = app.dj.next.and_then(|i| app.queue.get(i));
                        let b = next.and_then(|t| app.dj.beat(t));
                        let desc = match (a, b) {
                            (Some(a), Some(b)) => format!("{:.0} → {:.0} BPM", a.bpm, b.bpm),
                            _ if app.dj.scanning() => "Analizando el ritmo…".into(),
                            _ if next.is_none() => "Fin de la lista".into(),
                            _ => "Sin BPM · Orden de la cola".into(),
                        };
                        ui.label(RichText::new(desc).font(bold(14.)).color(theme::accent()));
                        if let Some(t) = next {
                            ui.add(egui::Label::new(format!("Sigue · {}", t.title)).truncate());
                        }
                    } else {
                        ui.label(
                            RichText::new("Reproduce una lista para mezclar por BPM.")
                                .color(theme::muted())
                                .size(13.),
                        );
                    }
                    if app.dj.large_online {
                        let mut all = app.dj.scan_all;
                        if ui
                            .checkbox(&mut all, "Analizar toda la lista en línea")
                            .changed()
                        {
                            app.set_dj_scan_all(all);
                        }
                    }
                    let note = if app.dj.large_online && !app.dj.scan_all {
                        "Hasta 8 análisis nuevos por pista. El análisis en línea usa datos."
                    } else {
                        "El tiempo incluye el fundido. El análisis en línea usa datos."
                    };
                    ui.label(RichText::new(note).size(12.).color(theme::muted()));
                    ui.add_space(4.);
                });
        },
    );
}
