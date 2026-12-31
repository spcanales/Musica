use super::*;
use crate::{recommend::Pick, store::UserPlaylist};
use egui::{RichText, Ui};

pub(super) fn show(ui: &mut Ui, app: &mut App, p: &UserPlaylist) {
    app.playlist_suggestions(p, false);
    let columns = (ui.available_width() / 245.).floor().clamp(1., 4.) as usize;
    let state = &mut app.recommendations;
    let mut expand = false;
    ui.horizontal(|ui| {
        let label = ui.add(
            egui::Label::new(RichText::new("Sugerencias para esta lista").font(bold(17.)))
                .sense(Sense::click()),
        );
        let (r, toggle) = ui.allocate_exact_size(vec2(19., 22.), Sense::click());
        let c = r.center();
        if state.collapsed {
            paint_icon(ui.painter(), r, Icon::Forward, theme::muted());
        } else {
            let points = vec![c + vec2(-4., -2.), c + vec2(0., 2.), c + vec2(4., -2.)];
            ui.painter().add(egui::Shape::line(points, Stroke::new(1.7, theme::muted())));
        }
        if label.union(toggle).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            state.collapsed = !state.collapsed;
        }
        if state.collapsed { return; }
        if state.pending { ui.add(egui::Spinner::new().size(14.)); }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if state.picks.len() > columns && ui.link("Ver otras").clicked() {
                state.offset = if state.offset + columns >= state.picks.len() {0} else {state.offset + columns};
            }
            if !state.pending && (state.online_failed || state.picks.is_empty() || state.local_only) {
                let label = if state.online_failed && !state.local_only {"Reintentar"} else {"Buscar en línea"};
                expand = ui.link(label).on_hover_text(
                    "Buscar por título y artista de hasta tres canciones en YouTube Music. No se envían archivos."
                ).clicked();
            }
        });
    });
    if expand {
        app.playlist_suggestions(p, true);
    }
    let state = &app.recommendations;
    if state.collapsed {
        return;
    }
    if state.picks.is_empty() {
        let label = if state.pending {
            "Buscando canciones afines…"
        } else if state.online_failed {
            "El catálogo no devolvió coincidencias."
        } else {
            "Sin coincidencias por ahora. Prueba con más artistas en la lista."
        };
        ui.label(RichText::new(label).size(13.).color(theme::muted()));
    } else {
        let offset = state.offset;
        let picks: Vec<_> = state
            .picks
            .iter()
            .cycle()
            .skip(offset)
            .take(columns.min(state.picks.len()))
            .cloned()
            .collect();
        ui.add_space(2.);
        let width = (ui.available_width() - 10. * (columns - 1) as f32) / columns as f32;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.;
            for pick in &picks {
                card(ui, app, p, pick, width);
            }
        });
    }
    ui.add_space(9.);
}

fn card(ui: &mut Ui, app: &mut App, p: &UserPlaylist, pick: &Pick, width: f32) {
    let t = &pick.track;
    let (rect, _) = ui.allocate_exact_size(vec2(width, 76.), Sense::hover());
    let id = ui.id().with(("suggestion", t.key()));
    let button = Rect::from_center_size(pos2(rect.right() - 23., rect.center().y), vec2(36., 36.));
    let body = Rect::from_min_max(rect.min, pos2(button.left(), rect.bottom()));
    let play = ui
        .interact(body, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let add = ui
        .interact(button, id.with("add"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let hot = play.hovered();
    let paint = ui.painter();
    paint.rect_filled(
        rect,
        10.,
        theme::mix(
            theme::panel(),
            theme::text(),
            if hot { 0.13 } else { 0.065 },
        ),
    );
    let cover = Rect::from_min_size(rect.min + vec2(10., 10.), vec2(56., 56.));
    paint_cover(
        ui,
        &mut app.images,
        track_cover_key(t).as_deref(),
        cover,
        6.,
        &t.title,
    );
    let playing = app.current.as_ref().is_some_and(|x| x.source == t.source);
    if hot || playing {
        paint.rect_filled(cover, 6., Color32::from_black_alpha(140));
        paint_icon(
            paint,
            cover.shrink(11.),
            if playing && app.status.playing {
                Icon::Pause
            } else {
                Icon::Play
            },
            Color32::WHITE,
        );
    }
    let x = cover.right() + 11.;
    let text_width = (button.left() - x).max(1.);
    for (dy, text, font, color) in [
        (19., &t.title, bold(14.), theme::text()),
        (38., &t.artist, reg(13.), theme::muted()),
        (57., &pick.reason, reg(12.), theme::accent()),
    ] {
        text_trunc(
            ui,
            pos2(x, rect.top() + dy),
            text,
            font,
            color,
            text_width,
            Align2::LEFT_CENTER,
        );
    }
    let color = if add.hovered() {
        theme::accent()
    } else {
        theme::muted()
    };
    paint.circle_stroke(button.center(), 11., Stroke::new(1.5, color));
    paint_icon(paint, button.shrink(10.), Icon::Plus, color);
    if add.on_hover_text(format!("Añadir a {}", p.name)).clicked() {
        app.actions
            .push(Action::AddToPlaylist(p.id.clone(), t.clone()));
    }
    if play.clicked() {
        app.actions.push(if playing {
            Action::TogglePlay
        } else {
            Action::PlayTracks {
                tracks: vec![t.clone()],
                start: 0,
                shuffle: false,
                context: None,
            }
        });
    }
    play.on_hover_text(format!("{} · {}\n{}", t.title, t.artist, pick.reason))
        .context_menu(|ui| {
            song_menu(ui, app, t, &RowContext::Plain);
        });
}
