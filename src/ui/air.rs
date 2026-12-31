//! Musica • macOS library and file import.
use super::{
    screens::{action_row, track_list},
    widgets::*,
};
use crate::{
    app::{Action, App, Route, SearchTab},
    i18n::{tr, trf},
    model::{Item, ItemKind},
    theme,
};
use egui::{pos2, vec2, Align2, Color32, Rect, RichText, Sense, Stroke, Ui};

fn choose(app: &mut App, folder: bool) {
    let dialog = rfd::FileDialog::new();
    let files = if folder {
        dialog
            .set_title(tr("Choose a music folder"))
            .pick_folder()
            .map(|p| vec![p])
    } else {
        dialog
            .set_title(tr("Choose music files"))
            .add_filter(tr("Audio"), &crate::local::EXTENSIONS)
            .pick_files()
    };
    if let Some(files) = files {
        app.actions.push(Action::ImportFiles(files));
        app.navigate(Route::LocalFiles);
        app.local_query.clear();
    }
}

pub fn files(ctx: &egui::Context, app: &mut App) {
    let (drop, hover, open, folder) = ctx.input(|i| {
        (
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect::<Vec<_>>(),
            !i.raw.hovered_files.is_empty(),
            i.modifiers.command && i.key_pressed(egui::Key::O),
            i.modifiers.shift,
        )
    });
    if !drop.is_empty() {
        app.actions.push(Action::ImportFiles(drop));
        app.navigate(Route::LocalFiles);
        app.local_query.clear();
    } else if open {
        choose(app, folder);
    }
    if hover {
        let p = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::new("air_drop"),
        ));
        let r = ctx.screen_rect().shrink(12.);
        p.rect_filled(r, 18., Color32::from_black_alpha(212));
        p.rect_stroke(r, 18., Stroke::new(2., theme::accent()));
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            tr("Drop to import"),
            bold(30.),
            Color32::WHITE,
        );
    }
}

pub fn timer(ui: &mut Ui, app: &mut App) {
    let text = match app.sleep_until {
        Some(end) => format!(
            "{} min",
            end.saturating_duration_since(std::time::Instant::now())
                .as_secs()
                .div_ceil(60)
        ),
        None => tr("Sleep timer").into(),
    };
    ui.menu_button(
        RichText::new(text).color(if app.sleep_until.is_some() {
            theme::accent()
        } else {
            theme::muted()
        }),
        |ui| {
            for mins in [15, 30, 45, 60, 90] {
                if ui.button(format!("{mins} min")).clicked() {
                    app.sleep_until =
                        Some(std::time::Instant::now() + std::time::Duration::from_secs(60 * mins));
                    ui.close_menu();
                }
            }
            if app.sleep_until.is_some() && ui.button(tr("Cancel")).clicked() {
                app.sleep_until = None;
                ui.close_menu();
            }
        },
    );
}

pub fn app_icon(ui: &Ui, rect: Rect) {
    let id = egui::Id::new("musica-mark");
    let handle = ui
        .ctx()
        .data(|d| d.get_temp::<egui::TextureHandle>(id))
        .unwrap_or_else(|| {
            let rgba = image::load_from_memory(include_bytes!("../../assets/icon-128.png"))
                .unwrap()
                .to_rgba8();
            let handle = ui.ctx().load_texture(
                "Musica",
                egui::ColorImage::from_rgba_unmultiplied([128, 128], &rgba),
                egui::TextureOptions::LINEAR,
            );
            ui.ctx().data_mut(|d| d.insert_temp(id, handle.clone()));
            handle
        });
    ui.painter().image(
        handle.id(),
        rect,
        Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
        Color32::WHITE,
    );
}

pub fn brand(ui: &mut Ui, x: f32, y: f32) {
    app_icon(ui, Rect::from_center_size(pos2(x + 20., y), vec2(42., 42.)));
    ui.painter().text(
        pos2(x + 46., y),
        Align2::LEFT_CENTER,
        "Musica",
        bold(21.),
        theme::text(),
    );
}

// The artwork does not animate. Build the antialiased gradient curves once
// per size and DPI instead of submitting 4,368 separate segments per frame.
fn banner_waves(span: f32, h: f32, scale: f32, thickness: f32) -> egui::Mesh {
    use egui::epaint::{PathStroke, Tessellator};
    let mut painter = Tessellator::new(scale, Default::default(), [1, 1], Vec::new());
    let mut mesh = egui::Mesh::default();
    let orange = Color32::from_rgb(255, 155, 70);
    let pink = Color32::from_rgb(255, 50, 130);
    let lilac = Color32::from_rgb(192, 79, 255);
    for k in 0..39 {
        let f = k as f32 / 38.;
        let points = (0..=112).map(|i| {
            let x = i as f32 / 112.;
            let u = x * 12.57 - 1.6 * f;
            let y = 0.57
                + (0.27 * u.cos() - 0.045 * (u * 2.).cos()) * (x * 6.).min(1.)
                + (f - 0.5) * 0.19;
            pos2(x * span, y * h)
        }).collect();
        let stroke = PathStroke::new_uv(thickness, move |_, pos| {
            let x = (pos.x / span).clamp(0., 1.);
            let color = if x < 0.5 {
                theme::mix(orange, pink, x * 2.)
            } else {
                theme::mix(pink, lilac, x * 2. - 1.)
            };
            theme::mix(color, Color32::WHITE, 0.30 * (1. - f).powi(5))
                .gamma_multiply(1. - f * 0.55)
        });
        painter.tessellate_shape(egui::Shape::line(points, stroke), &mut mesh);
    }
    mesh
}

fn banner(ui: &mut Ui, empty: bool, line: &str) {
    let w = ui.available_width();
    let h = if empty { 204. } else { 124. };
    let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let p = ui.painter_at(r);
    if !ui.is_rect_visible(r) {
        return;
    }
    p.rect_filled(r, 18., Color32::from_rgb(44, 17, 48));
    if w > 470. {
        let span = (w * 0.56).min(w - 310.);
        let scale = ui.ctx().pixels_per_point();
        let key = (span, h, scale);
        let mut mesh = ui.data_mut(|d| {
            let cached = d.get_temp_mut_or_default::<Option<((f32, f32, f32), egui::Mesh)>>(
                egui::Id::new("local_banner_waves"),
            );
            if let Some((size, mesh)) = cached {
                if *size == key {
                    return mesh.clone();
                }
            }
            let mesh = banner_waves(span, h, scale, if empty { 1.65 } else { 1.2 });
            *cached = Some((key, mesh.clone()));
            mesh
        });
        mesh.translate(vec2(r.right() - span, r.top()));
        p.add(egui::Shape::mesh(mesh));
    }
    let x = r.left() + 26.;
    let y = r.center().y;
    p.text(
        pos2(x, y - if empty { 58. } else { 38. }),
        Align2::LEFT_CENTER,
        tr("On this Mac").to_uppercase(),
        bold(12.),
        Color32::from_rgb(255, 155, 120),
    );
    p.text(
        pos2(x, y - 6.),
        Align2::LEFT_CENTER,
        tr("Your music"),
        bold(if empty && w > 590. { 45. } else { 30. }),
        Color32::WHITE,
    );
    p.text(
        pos2(x, y + if empty { 45. } else { 36. }),
        Align2::LEFT_CENTER,
        line,
        reg(14.),
        Color32::from_rgb(231, 208, 234),
    );
}

fn services(ui: &mut Ui, app: &mut App) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 14.;
        let w = ((ui.available_width() - 14.) / 2.).max(210.);
        for tab in [SearchTab::Youtube, SearchTab::SoundCloud] {
            let (r, resp) = ui.allocate_exact_size(vec2(w, 78.), Sense::click());
            let p = ui.painter();
            let yt = tab == SearchTab::Youtube;
            let color = if yt {
                Color32::from_rgb(255, 60, 86)
            } else {
                Color32::from_rgb(255, 129, 53)
            };
            p.rect_filled(
                r,
                14.,
                theme::mix(
                    theme::panel(),
                    color,
                    if resp.hovered() { 0.21 } else { 0.09 },
                ),
            );
            let center = pos2(r.left() + 40., r.center().y);
            if yt {
                p.circle_filled(center, 20., color);
                p.circle_stroke(center, 14., Stroke::new(1.3, Color32::WHITE));
                paint_icon(
                    p,
                    Rect::from_center_size(center, vec2(21., 21.)),
                    Icon::Play,
                    Color32::WHITE,
                );
            } else {
                for (i, h) in [4., 8., 13., 10., 16., 18., 12., 9., 12., 8., 4.]
                    .iter()
                    .enumerate()
                {
                    let mid = center + vec2((i as f32 - 5.) * 3.7, 0.);
                    p.line_segment(
                        [mid - vec2(0., *h), mid + vec2(0., *h)],
                        Stroke::new(2.6, color),
                    );
                }
            }
            p.text(
                pos2(r.left() + 75., center.y),
                Align2::LEFT_CENTER,
                tab.label(),
                bold(16.),
                theme::text(),
            );
            if w > 240. {
                paint_icon(
                    p,
                    Rect::from_center_size(pos2(r.right() - 28., center.y), vec2(18., 18.)),
                    Icon::Forward,
                    theme::muted(),
                );
            }
            if resp
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                app.search_query.clear();
                app.search_text.clear();
                app.search_tab = tab;
                app.navigate(Route::Search);
                ui.ctx()
                    .data_mut(|d| d.insert_temp(egui::Id::new("focus_search"), true));
            }
        }
    });
}

fn imports(ui: &mut Ui, app: &mut App) {
    let b = egui::Button::new(
        RichText::new(tr("Add folder"))
            .font(bold(14.))
            .color(theme::on_accent()),
    )
    .min_size(vec2(150., 39.))
    .rounding(24.)
    .fill(theme::accent());
    if ui.add(b).on_hover_text("⌘ ⇧ O").clicked() {
        choose(app, true);
    }
    if outline_button(ui, tr("Add songs"))
        .on_hover_text("⌘ O")
        .clicked()
    {
        choose(app, false);
    }
    if !app.store.local_folders.is_empty()
        && icon_button(
            ui,
            Icon::Repeat,
            34.,
            theme::muted(),
            tr("Scan folders for new music"),
        )
        .clicked()
    {
        app.actions.push(Action::ImportFiles(
            app.store.local_folders.iter().map(Into::into).collect(),
        ));
    }
    if app.local_scanning {
        ui.add(egui::Spinner::new().color(theme::accent()));
    }
}

pub fn library(ui: &mut Ui, app: &mut App) {
    ui.add_space(12.);
    if app.store.local_tracks.is_empty() {
        banner(ui, true, tr("Drag files or folders from Finder"));
        ui.add_space(20.);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 14.;
            imports(ui, app);
        });
        ui.add_space(8.);
        ui.label(
            RichText::new(if app.local_scanning {
                tr("Reading your music…")
            } else {
                tr("Play directly from your Mac without copying files.")
            })
            .color(theme::muted()),
        );
        ui.add_space(24.);
        ui.label(RichText::new(tr("Listen online")).font(bold(20.)));
        ui.add_space(8.);
        services(ui, app);
        return;
    }
    let view = app
        .local_index
        .view(&app.store.local_tracks, &app.local_query, app.local_tab);
    let tracks = &view.tracks;
    let total = view.duration;
    banner(
        ui,
        false,
        &trf(
            "{} songs · {} h {} min",
            &[
                &tracks.len(),
                &(total / 3_600_000),
                &((total / 60_000) % 60),
            ],
        ),
    );
    ui.add_space(12.);
    let item = Item {
        kind: ItemKind::Playlist,
        id: "local".into(),
        title: tr("Local files").into(),
        subtitle: String::new(),
        thumb: None,
        track: None,
    };
    if !tracks.is_empty() {
        action_row(ui, app, tracks, item.clone(), imports);
    } else {
        ui.horizontal_wrapped(|ui| imports(ui, app));
    }
    ui.horizontal_wrapped(|ui| {
        for (i, l) in [tr("Songs"), tr("Albums"), tr("Artists")]
            .iter()
            .enumerate()
        {
            if pill(ui, l, app.local_tab == i).clicked() {
                app.local_tab = i;
            }
        }
        ui.add(
            egui::TextEdit::singleline(&mut app.local_query)
                .hint_text(tr("Search in local files"))
                .desired_width(215.),
        );
        if !app.local_query.is_empty()
            && icon_button(ui, Icon::Close, 24., theme::muted(), tr("Clear")).clicked()
        {
            app.local_query.clear();
        }
    });
    ui.add_space(8.);
    if tracks.is_empty() {
        ui.label(tr("No results"));
        return;
    }
    if app.local_tab == 0 {
        track_list(ui, app, tracks, true, true, item, |_| RowContext::Local);
        return;
    }
    let by_album = app.local_tab == 1;
    let stride = 64. + ui.spacing().item_spacing.y;
    let rows = super::screens::visible_rows(ui, view.groups.len(), stride);
    ui.add_space(rows.start as f32 * stride);
    ui.skip_ahead_auto_ids(rows.start);
    for (name, artist, list) in &view.groups[rows.clone()] {
        let name = if !name.is_empty() {
            name.as_str()
        } else if by_album {
            tr("Unknown album")
        } else {
            tr("Unknown artist")
        };
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 64.), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r, 6., theme::overlay(14));
        }
        let cover = Rect::from_min_size(pos2(r.left() + 8., r.top() + 6.), vec2(52., 52.));
        let key = track_cover_key(&tracks[list[0]]);
        paint_cover(
            ui,
            &mut app.images,
            key.as_deref(),
            cover,
            if by_album { 4. } else { 26. },
            name,
        );
        text_trunc(
            ui,
            pos2(cover.right() + 14., r.center().y - 1.),
            name,
            reg(15.),
            theme::text(),
            r.width() - 140.,
            Align2::LEFT_BOTTOM,
        );
        let sub = if by_album && !artist.is_empty() {
            trf("{} • {} songs", &[artist, &list.len()])
        } else {
            trf("{} songs", &[&list.len()])
        };
        text_trunc(
            ui,
            pos2(cover.right() + 14., r.center().y + 3.),
            &sub,
            reg(13.),
            theme::muted(),
            r.width() - 140.,
            Align2::LEFT_TOP,
        );
        if resp.on_hover_text(tr("Play")).clicked() {
            app.actions.push(Action::PlayTracks {
                tracks: list.iter().map(|&i| tracks[i].clone()).collect(),
                start: 0,
                shuffle: false,
                context: Some(Item {
                    kind: ItemKind::Album,
                    id: format!("local:{name}"),
                    title: name.into(),
                    subtitle: String::new(),
                    thumb: None,
                    track: None,
                }),
            });
        }
    }
    ui.add_space((view.groups.len() - rows.end) as f32 * stride);
}
