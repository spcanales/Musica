use super::*;
use crate::audio::equalizer::{Settings, BANDS, HZ, LIMIT};
use egui::{RichText, Ui};

const PRESETS: [(&str, [f32; BANDS]); 8] = [
    ("Rock", [4., 2., -2., -1., 2., 4., 3.]),
    ("Hip hop", [6., 4., 1., 0., 2., 1., 3.]),
    ("House", [5., 3., -2., -2., 1., 3., 5.]),
    ("Pop", [1., 2., 1., 3., 3., 1., 2.]),
    ("Jazz", [3., 1., -1., 1., 0., 2., 3.]),
    ("Clásica", [2., 1., 0., -1., 0., 2., 3.]),
    ("Acústica", [1., 0., 2., 2., 1., 3., 1.]),
    ("Voz", [-5., -3., -1., 2., 4., 2., 0.]),
];

pub(super) fn button(ui: &mut Ui, app: &mut App, size: f32) {
    let id = egui::Id::new("musica_eq");
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let resp = resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Ecualizador");
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(id));
    }
    let active = app.store.settings.equalizer.active() || ui.memory(|m| m.is_popup_open(id));
    let color = if active {
        theme::accent()
    } else if resp.hovered() {
        theme::text()
    } else {
        theme::muted()
    };
    let c = rect.center();
    let p = ui.painter();
    if active || resp.hovered() {
        p.circle_filled(
            c,
            size * 0.49,
            if active {
                color.gamma_multiply(0.16)
            } else {
                theme::overlay(16)
            },
        );
    }
    for (x, y) in [(-6., -3.), (0., 3.), (6., -1.)] {
        p.line_segment([c + vec2(x, -8.), c + vec2(x, 8.)], Stroke::new(1.6, color));
        p.circle_filled(c + vec2(x, y), 2.4, color);
    }
    let side = if rect.top() > 400. {
        egui::AboveOrBelow::Above
    } else {
        egui::AboveOrBelow::Below
    };
    // Leave a small margin even when volume is at the far right of the bar.
    let mut anchor = resp;
    let left =
        (rect.center().x - 202.).clamp(12., (ui.ctx().screen_rect().right() - 418.).max(12.));
    anchor.rect = rect.translate(vec2(
        left - rect.left(),
        if side == egui::AboveOrBelow::Above {
            -8.
        } else {
            8.
        },
    ));
    egui::popup::popup_above_or_below_widget(
        ui,
        id,
        &anchor,
        side,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            egui::Frame::none()
                .inner_margin(egui::Margin::symmetric(12., 10.))
                .show(ui, |ui| {
                    let old = app.store.settings.equalizer;
                    let mut eq = old;
                    let finished = panel(ui, &mut eq);
                    if old != eq {
                        app.store.settings.equalizer = eq;
                        app.engine.set_equalizer(eq);
                    }
                    if finished || (old != eq && !ui.ctx().is_using_pointer()) {
                        app.store.save();
                    }
                });
        },
    );
}

fn panel(ui: &mut Ui, eq: &mut Settings) -> bool {
    ui.set_width(372.);
    ui.spacing_mut().item_spacing = vec2(6., 7.);
    ui.visuals_mut().selection.bg_fill = theme::accent().gamma_multiply(0.18);
    ui.visuals_mut().selection.stroke = Stroke::new(1., theme::accent());
    let mut commit = false;
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Ecualizador")
                .font(bold(19.))
                .color(theme::text()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label = if eq.enabled { "Activo" } else { "Inactivo" };
            commit |= ui.toggle_value(&mut eq.enabled, label).clicked();
        });
    });
    ui.add_space(1.);
    for row in PRESETS.chunks(4) {
        ui.horizontal(|ui| {
            for &(label, db) in row {
                let selected = eq.db == db;
                if ui
                    .add_sized(
                        [88.5, 26.],
                        egui::Button::new(RichText::new(label).font(bold(12.5)).color(
                            if selected {
                                theme::accent()
                            } else {
                                theme::text()
                            },
                        ))
                        .rounding(13.)
                        .fill(if selected {
                            theme::accent().gamma_multiply(0.16)
                        } else {
                            theme::mix(theme::panel(), theme::text(), 0.09)
                        })
                        .stroke(Stroke::NONE),
                    )
                    .clicked()
                {
                    *eq = Settings { enabled: true, db };
                    commit = true;
                }
            }
        });
    }
    ui.add_space(3.);
    let (area, _) = ui.allocate_exact_size(vec2(372., 178.), Sense::hover());
    let w = area.width() / BANDS as f32;
    let center = area.center().y;
    let h = 58.;
    for step in [-1., -0.5, 0., 0.5, 1.] {
        let y = center + step * h;
        ui.painter().hline(
            area.x_range(),
            y,
            Stroke::new(1., theme::overlay(if step == 0. { 44 } else { 14 })),
        );
    }
    for (i, db) in eq.db.iter_mut().enumerate() {
        let x = area.left() + (i as f32 + 0.5) * w;
        let rect = Rect::from_center_size(pos2(x, center), vec2(w - 4., 2. * h + 20.));
        let resp = ui
            .interact(rect, ui.id().with(("gain", i)), Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::ResizeVertical);
        let old = *db;
        if resp.double_clicked() {
            *db = 0.;
        } else if let Some(p) = resp.interact_pointer_pos() {
            if resp.is_pointer_button_down_on() || resp.clicked() || resp.drag_stopped() {
                *db = (((center - p.y) / h).clamp(-1., 1.) * LIMIT * 2.).round() / 2.;
            }
        }
        if resp.has_focus() {
            let delta = ui.input(|k| {
                k.key_pressed(egui::Key::ArrowUp) as i8 - k.key_pressed(egui::Key::ArrowDown) as i8
            });
            *db = (*db + delta as f32 * 0.5).clamp(-LIMIT, LIMIT);
            commit |= delta != 0;
        }
        if *db != old {
            eq.enabled = true;
        }
        commit |= resp.drag_stopped() || resp.clicked();
        let y = center - *db / LIMIT * h;
        let hot = resp.hovered() || resp.dragged() || resp.has_focus();
        let ink = if eq.enabled {
            theme::accent()
        } else {
            theme::muted()
        };
        let p = ui.painter();
        p.vline(
            x,
            center - h..=center + h,
            Stroke::new(4., theme::overlay(42)),
        );
        p.vline(x, center.min(y)..=center.max(y), Stroke::new(4., ink));
        if hot {
            p.circle_filled(pos2(x, y), 11., ink.gamma_multiply(0.24));
        }
        p.circle_filled(pos2(x, y), 7., if hot { ink } else { theme::text() });
        let amount = if *db == 0. {
            "0".into()
        } else if db.fract() == 0. {
            format!("{db:+.0}")
        } else {
            format!("{db:+.1}")
        };
        p.text(
            pos2(x, area.top() + 9.),
            Align2::CENTER_CENTER,
            &amount,
            bold(13.),
            if *db != 0. { ink } else { theme::muted() },
        );
        let freq = if HZ[i] >= 1000 {
            format!("{}k", HZ[i] as f32 / 1000.)
        } else {
            HZ[i].to_string()
        };
        p.text(
            pos2(x, area.bottom() - 9.),
            Align2::CENTER_CENTER,
            freq,
            bold(12.),
            theme::text(),
        );
        resp.on_hover_text(format!(
            "{} Hz  ·  {amount} dB\nDoble clic para volver a 0 dB",
            HZ[i]
        ));
    }
    let (labels, _) = ui.allocate_exact_size(vec2(372., 15.), Sense::hover());
    for (i, name) in [(1., "Graves"), (3.5, "Medios"), (6., "Agudos")] {
        ui.painter().text(
            pos2(labels.left() + w * i, labels.center().y),
            Align2::CENTER_CENTER,
            name,
            reg(12.),
            theme::muted(),
        );
    }
    ui.separator();
    ui.horizontal(|ui| {
        let name = PRESETS
            .iter()
            .find(|p| p.1 == eq.db)
            .map(|p| p.0)
            .unwrap_or(if eq.db == [0.; BANDS] {
                "Plano"
            } else {
                "Personalizado"
            });
        ui.label(
            RichText::new(format!("{name}  ·  ±12 dB"))
                .color(theme::muted())
                .size(13.),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if outline_button(ui, "Restablecer").clicked() {
                *eq = Settings::default();
                commit = true;
            }
        });
    });
    commit
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, Pos2};

    #[test]
    fn presets_live_drag_bypass_and_reset() {
        let ctx = egui::Context::default();
        setup_style(&ctx);
        let mut eq = Settings::default();
        let frame = |eq: &mut Settings, events: Vec<Event>| {
            let mut id = egui::Id::NULL;
            let input = egui::RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600., 600.))),
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    id = ui.id().with(("gain", 0usize));
                    panel(ui, eq);
                });
            });
            (id, output)
        };
        let (id, initial) = frame(&mut eq, vec![]);
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let click = |eq: &mut Settings, label: &str| {
            let pos = initial
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == label => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {label}"));
            frame(eq, vec![Event::PointerMoved(pos), button(pos, true)]);
            frame(eq, vec![button(pos, false)]);
        };
        click(&mut eq, "Rock");
        assert_eq!(eq.db, PRESETS[0].1);
        let start = ctx.read_response(id).unwrap().rect.center();
        let end = start - vec2(0., 40.);
        frame(
            &mut eq,
            vec![Event::PointerMoved(start), button(start, true)],
        );
        frame(&mut eq, vec![Event::PointerMoved(end)]);
        assert!(eq.db[0] > 7. && eq.active());
        frame(&mut eq, vec![button(end, false)]);
        let saved = eq.db;
        click(&mut eq, "Inactivo");
        assert!(!eq.active());
        assert_eq!(eq.db, saved);
        click(&mut eq, "House");
        assert!(eq.active());
        assert_eq!(eq.db, PRESETS[2].1);
        click(&mut eq, "Restablecer");
        assert_eq!(eq, Settings::default());
    }
}
