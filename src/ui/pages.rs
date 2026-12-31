//! Pages: local files, downloads, history, queue, lyrics, now playing and settings.

use crate::theme;
use super::screens::{action_row, header, track_list, Header};
use super::widgets::*;
use crate::app::{Action, App, Loadable, LyricsState, Route};
use crate::model::*;
use crate::store::{AltStream, Quality};
use egui::{pos2, vec2, Color32, Rect, RichText, Sense, Ui};

// ---------------------------------------------------------------- downloads

pub fn downloads(ui: &mut Ui, app: &mut App) {
    let list: Vec<Track> = app.store.downloads.iter().filter(|d| app.downloads.state(&d.track) == crate::app::downloads::State::Saved).map(|d| d.track.clone()).collect();
    let line = crate::i18n::trf("{} downloaded • saved in {}", &[&(list.len()), &(app.store.settings.download_dir)]);
    header(ui, app, Header { kind: "Playlist", title: crate::i18n::tr("Downloads"), line, cover: None, round: false, special: Some("downloads") });
    let item = Item { kind: ItemKind::Playlist, id: "downloads".into(), title: crate::i18n::tr("Downloads").into(), subtitle: String::new(), thumb: None, track: None };
    action_row(ui, app, &list, item.clone(), |_, _| {});
    if !app.downloads.pending().is_empty() {
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new().color(theme::accent()));
            ui.label(RichText::new(crate::i18n::trf("Downloading {} …", &[&(app.downloads.pending().len())])).color(theme::muted()));
            if app.downloads.pending().len() > 1 && ui.button(crate::i18n::trf("Cancel all downloads ({})", &[&(app.downloads.pending().len() - 1)])).clicked() {
                app.actions.push(Action::CancelDownloads);
            }
        });
        for t in app.downloads.pending() {
            ui.label(RichText::new(format!("   {} · {} — {}", super::downloads::label(app.downloads.state(t)), t.title, t.artist)).color(theme::muted()));
        }
        ui.add_space(10.0);
    }
    if list.is_empty() && app.downloads.pending().is_empty() {
        ui.label(RichText::new(crate::i18n::tr("Nothing downloaded yet")).font(bold(18.0)));
        ui.label(RichText::new(crate::i18n::tr("Right-click a song and choose Download, or use the download button on an album or playlist.")).color(theme::muted()));
        return;
    }
    track_list(ui, app, &list, true, true, item, |_| RowContext::Plain);
}

// ---------------------------------------------------------------- history

pub fn history(ui: &mut Ui, app: &mut App) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(crate::i18n::tr("Listening history")).font(bold(32.0)).color(theme::text()));
        ui.add_space(20.0);
        if !app.store.history.is_empty() && ui.button(crate::i18n::tr("Clear all")).clicked() {
            app.actions.push(Action::ClearHistory);
        }
    });
    ui.label(RichText::new(crate::i18n::trf("{} plays logged", &[&(app.store.history.len())])).color(theme::muted()));
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if pill(ui, crate::i18n::tr("History"), !app.history_stats).clicked() {
            app.history_stats = false;
        }
        if pill(ui, crate::i18n::tr("Stats"), app.history_stats).clicked() {
            app.history_stats = true;
        }
    });
    ui.add_space(10.0);
    if app.store.history.is_empty() {
        ui.label(RichText::new(crate::i18n::tr("Songs you play will show up here.")).color(theme::muted()));
        return;
    }
    if app.history_stats {
        stats(ui, app);
        return;
    }
    let entries = app.store.history.clone();
    let all: Vec<Track> = entries.iter().map(|h| h.track.clone()).collect();
    let mut last_day = String::new();
    let row_w = ui.available_width() - 44.0 - 28.0 - 24.0;
    for (i, h) in entries.iter().enumerate() {
        let dt = chrono::DateTime::from_timestamp_millis(h.ts).map(|d| d.with_timezone(&chrono::Local));
        let day = dt.map(|d| d.format("%A, %B %-d").to_string()).unwrap_or_default();
        if day != last_day {
            ui.add_space(8.0);
            ui.label(RichText::new(&day).font(bold(16.0)).color(theme::text()));
            last_day = day;
        }
        let time = dt.map(|d| d.format("%H:%M").to_string()).unwrap_or_default();
        let clicked = ui
            .horizontal(|ui| {
                ui.add_sized(vec2(44.0, 56.0), egui::Label::new(RichText::new(time).color(theme::muted()).size(12.0)));
                let w = row_w;
                let r = ui.allocate_ui(vec2(w, 56.0), |ui| {
                    ui.set_width(w);
                    track_row(ui, app, &h.track, RowOpts { number: None, show_cover: true, show_album: true, ctx: RowContext::Plain })
                });
                if icon_button(ui, Icon::Close, 28.0, theme::dim(), crate::i18n::tr("Remove")).clicked() {
                    app.actions.push(Action::RemoveHistory(h.ts));
                }
                r.inner
            })
            .inner;
        if clicked {
            app.actions.push(Action::PlayTracks { tracks: all.clone(), start: i, shuffle: false, context: None });
        }
    }
}

fn stats(ui: &mut Ui, app: &mut App) {
    let mut tracks: Vec<(Track, usize)> = vec![];
    let mut artists: Vec<(String, usize)> = vec![];
    for h in &app.store.history {
        match tracks.iter_mut().find(|x| x.0.key() == h.track.key()) {
            Some(x) => x.1 += 1,
            None => tracks.push((h.track.clone(), 1)),
        }
        for a in h.track.artist.split(", ").filter(|a| !a.is_empty()) {
            match artists.iter_mut().find(|x| x.0 == a) {
                Some(x) => x.1 += 1,
                None => artists.push((a.to_string(), 1)),
            }
        }
    }
    tracks.sort_by(|a, b| b.1.cmp(&a.1));
    artists.sort_by(|a, b| b.1.cmp(&a.1));
    section_title(ui, crate::i18n::tr("Top tracks"));
    let top: Vec<Track> = tracks.iter().take(10).map(|t| t.0.clone()).collect();
    let row_w = ui.available_width() - 110.0;
    for (i, (t, n)) in tracks.iter().take(10).enumerate() {
        let clicked = ui
            .horizontal(|ui| {
                let w = row_w;
                let r = ui.allocate_ui(vec2(w, 56.0), |ui| {
                    ui.set_width(w);
                    track_row(ui, app, t, RowOpts { number: Some(i + 1), show_cover: true, show_album: false, ctx: RowContext::Plain })
                });
                ui.label(RichText::new(crate::i18n::trf("{} plays", &[&n])).color(theme::muted()));
                r.inner
            })
            .inner;
        if clicked {
            app.actions.push(Action::PlayTracks { tracks: top.clone(), start: i, shuffle: false, context: None });
        }
    }
    section_title(ui, crate::i18n::tr("Top artists"));
    for (i, (a, n)) in artists.iter().take(10).enumerate() {
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{}.", i + 1)).color(theme::muted()).size(15.0));
            let r = ui.add(egui::Label::new(RichText::new(a).size(15.0).color(theme::text())).sense(Sense::click()));
            ui.label(RichText::new(crate::i18n::trf("— {} plays", &[&n])).color(theme::muted()).size(14.0));
            if r.clicked() {
                let t = Track { source: Source::Local(String::new()), title: String::new(), artist: a.clone(), artist_id: None, album: String::new(), album_id: None, genre: None, duration_ms: 0, thumb: None };
                app.actions.push(Action::GoArtist(t));
            }
        });
    }
}

// ---------------------------------------------------------------- queue

fn arrow(ui: &Ui, rect: Rect, up: bool, col: Color32) {
    let c = rect.center();
    let s = 6.0;
    let d = if up { -1.0 } else { 1.0 };
    ui.painter().line_segment([pos2(c.x - s, c.y - d * 3.0), pos2(c.x, c.y + d * 3.0)], egui::Stroke::new(1.8_f32, col));
    ui.painter().line_segment([pos2(c.x + s, c.y - d * 3.0), pos2(c.x, c.y + d * 3.0)], egui::Stroke::new(1.8_f32, col));
}

fn small_button(ui: &mut Ui, tip: &str) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    if resp.hovered() {
        ui.painter().circle_filled(r.center(), 14.0, theme::overlay(14));
    }
    resp.on_hover_text(tip)
}

pub fn queue(ui: &mut Ui, app: &mut App) {
    ui.label(RichText::new(crate::i18n::tr("Queue")).font(bold(28.0)).color(theme::text()));
    ui.add_space(8.0);
    let Some(cur) = app.current.clone() else {
        ui.label(RichText::new(crate::i18n::tr("Nothing playing. Pick a song to start.")).color(theme::muted()));
        return;
    };
    ui.label(RichText::new(crate::i18n::tr("Now playing")).font(bold(16.0)).color(theme::muted()));
    track_row(ui, app, &cur, RowOpts { number: None, show_cover: true, show_album: true, ctx: RowContext::Plain });
    ui.add_space(12.0);
    let from = if app.playing_from.is_empty() { crate::i18n::tr("Next up").to_string() } else { crate::i18n::trf("Next from: {}", &[&(app.playing_from)]) };
    ui.label(RichText::new(from).font(bold(16.0)).color(theme::muted()));
    let q = app.queue.clone();
    let start = app.index + 1;
    let upcoming: Vec<_> = app.upcoming_indices().collect();
    if upcoming.is_empty() {
        ui.label(RichText::new(if !app.dj.enabled && app.store.settings.autoplay_radio { crate::i18n::tr("Similar songs will play next.") } else { crate::i18n::tr("The queue ends here.") }).color(theme::muted()));
    }
    let row_w = ui.available_width() - 3.0 * 28.0 - 4.0 * 8.0 - 8.0;
    for (position,i) in upcoming.into_iter().enumerate() {
        let t = &q[i];
        let clicked = ui
            .horizontal(|ui| {
                let w = row_w;
                let r = ui.allocate_ui(vec2(w, 56.0), |ui| {
                    ui.set_width(w);
                    track_row(ui, app, t, RowOpts { number: Some(position + 1), show_cover: true, show_album: true, ctx: RowContext::Queue(i) })
                });
                if app.dj.enabled {
                    let bpm=app.dj.beat(t).map(|v|format!("{:.0} BPM",v.bpm)).unwrap_or_else(||"–".into());
                    ui.add_sized(vec2(64.,26.),egui::Label::new(RichText::new(bpm).size(12.).color(theme::accent())));
                } else {
                let up = small_button(ui, crate::i18n::tr("Move up"));
                arrow(ui, up.rect, true, if up.hovered() { theme::text() } else { theme::dim() });
                if up.clicked() && i > start {
                    app.actions.push(Action::MoveQueue(i, i - 1));
                }
                let down = small_button(ui, crate::i18n::tr("Move down"));
                arrow(ui, down.rect, false, if down.hovered() { theme::text() } else { theme::dim() });
                if down.clicked() && i + 1 < q.len() {
                    app.actions.push(Action::MoveQueue(i, i + 1));
                }
                }
                if icon_button(ui, Icon::Close, 28.0, theme::dim(), crate::i18n::tr("Remove")).clicked() {
                    app.actions.push(Action::RemoveFromQueue(i));
                }
                r.inner
            })
            .inner;
        if clicked {
            app.actions.push(Action::PlayQueueIndex(i));
        }
    }
}

// ---------------------------------------------------------------- lyrics

fn current_line(lines: &[crate::lyrics::Line], pos: u64) -> Option<usize> {
    let mut idx = None;
    for (i, l) in lines.iter().enumerate() {
        if l.time_ms <= pos + 300 {
            idx = Some(i);
        } else {
            break;
        }
    }
    idx
}

pub fn lyrics_page(ui: &mut Ui, app: &mut App) {
    let Some(t) = app.current.clone() else {
        ui.label(RichText::new(crate::i18n::tr("Play a song to see its lyrics.")).color(theme::muted()));
        return;
    };
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(crate::shaping::for_display(&t.title).into_owned()).font(bold(28.0)).color(theme::text()));
            ui.label(RichText::new(crate::shaping::for_display(&t.artist).into_owned()).size(15.0).color(theme::muted()));
        });
        ui.add_space(30.0);
        let on = app.show_translation;
        if outline_button(ui, if on { crate::i18n::tr("Stop translating lyrics") } else { crate::i18n::tr("Translate lyrics") }).clicked() {
            app.actions.push(Action::Translate(!on));
        }
    });
    ui.add_space(18.0);
    lyrics_body(ui, app, &t, 30.0, true);
}

pub fn lyrics_body(ui: &mut Ui, app: &mut App, t: &Track, size: f32, follow: bool) {
    let key = t.key();
    app.load_lyrics(t);
    let offset = app.lyric_offset_ms();
    let pos = app.status.position_ms.saturating_sub(offset);
    let l = match app.lyrics.get(&key) {
        Some(LyricsState::Found(l, _)) => l.clone(),
        Some(LyricsState::Missing(_)) => {
            ui.label(RichText::new(crate::i18n::tr("No lyrics found for this track")).font(bold(20.0)).color(theme::muted()));
            return;
        }
        _ => return spinner_text(ui, crate::i18n::tr("Loading lyrics…")),
    };
    let lang = app.translate_lang();
    let translations = if app.show_translation {
        app.request_translation(&key, l.lines.iter().map(|x| x.text.clone()).collect());
        match app.translations.get(&(key.clone(), lang)) {
            Some(Loadable::Ready(v)) => Some(v.clone()),
            Some(Loadable::Loading) => {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().color(theme::accent()));
                    ui.label(RichText::new(crate::i18n::tr("Translating…")).color(theme::muted()));
                });
                None
            }
            Some(Loadable::Failed(e)) => {
                ui.label(RichText::new(crate::i18n::trf("Couldn't translate: {}", &[&e])).color(theme::muted()));
                None
            }
            None => None,
        }
    } else {
        None
    };
    let cur = if l.synced { current_line(&l.lines, pos) } else { None };
    for (i, line) in l.lines.iter().enumerate() {
        let text = if line.text.is_empty() { "♪".to_string() } else { line.text.clone() };
        let col = match cur {
            Some(c) if i == c => theme::text(),
            Some(c) if i < c => theme::overlay(140),
            _ if !l.synced => theme::text(),
            _ => theme::grey(0x6E),
        };
        let r = ui.add(egui::Label::new(RichText::new(crate::shaping::for_display(&text).into_owned()).font(bold(size)).color(col)).sense(Sense::click()));
        if let Some(tr) = translations.as_ref().and_then(|v| v.get(i)).filter(|s| !s.is_empty() && **s != line.text) {
            ui.label(RichText::new(crate::shaping::for_display(tr).into_owned()).size(size * 0.55).color(theme::overlay(170)));
        }
        if l.synced {
            let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
            if r.clicked() {
                app.actions.push(Action::Seek(line.time_ms + offset));
            }
            if follow && Some(i) == cur && app.status.playing {
                r.scroll_to_me(Some(egui::Align::Center));
            }
        }
        ui.add_space(size * 0.25);
    }
    if !l.synced {
        ui.add_space(10.0);
        ui.label(RichText::new(crate::i18n::tr("These lyrics aren't synced to the song yet.")).color(theme::muted()));
    }
}

// ---------------------------------------------------------------- now playing

pub fn now_playing(ui: &mut Ui, app: &mut App) {
    let Some(t) = app.current.clone() else {
        ui.add_space(40.0);
        ui.label(RichText::new(crate::i18n::tr("Nothing playing")).font(bold(28.0)));
        ui.label(RichText::new(crate::i18n::tr("Search for a song or open your library to start listening.")).color(theme::muted()));
        return;
    };
    if super::video_ui::active(app) {
        super::video_ui::video_page(ui, app, &t);
        return;
    }
    let w = ui.available_width();
    let side = (w * 0.42).clamp(260.0, 520.0);
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(side);
            ui.add_space(10.0);
            let from = if app.playing_from.is_empty() { crate::i18n::tr("Now Playing").to_string() } else { crate::i18n::trf("PLAYING FROM  {}", &[&(app.playing_from)]) };
            ui.label(RichText::new(from).size(12.0).color(theme::muted()));
            ui.add_space(8.0);
            if super::video_ui::active(app) {
                super::video_ui::video_block(ui, app, side, false);
            } else {
                let (cr, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
                let big = t.big_thumb();
                let have_big = big.as_deref().map(|k| app.images.get(k).is_some()).unwrap_or(false);
                let use_key = if have_big { big } else { track_cover_key(&t) };
                paint_cover(ui, &mut app.images, use_key.as_deref(), cr, 8.0, &t.title);
            }
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(side - 50.0);
                    ui.add(egui::Label::new(RichText::new(crate::shaping::for_display(&t.title).into_owned()).font(bold(24.0)).color(theme::text())).truncate());
                    let ar = ui.add(egui::Label::new(RichText::new(crate::shaping::for_display(&t.artist).into_owned()).size(16.0).color(theme::muted())).sense(Sense::click()).truncate());
                    if ar.clicked() {
                        app.actions.push(Action::GoArtist(t.clone()));
                    }
                });
                let liked = app.store.is_liked(&t);
                if icon_button(ui, if liked { Icon::HeartFilled } else { Icon::Heart }, 36.0, if liked { theme::accent() } else { theme::muted() }, crate::i18n::tr("Like")).clicked() {
                    app.actions.push(Action::ToggleLike(t.clone()));
                }
            });
            ui.add_space(6.0);
            let source = match (&t.source, app.store.alt_streams.get(&t.key())) {
                (_, Some(AltStream::Local(_))) => crate::i18n::tr("Alternative stream • local file").to_string(),
                (_, Some(AltStream::YouTube(_))) => crate::i18n::tr("Alternative stream • YouTube").to_string(),
                (Source::Local(p), _) => crate::i18n::trf("Local file • {}", &[&(std::path::Path::new(p).extension().and_then(|e| e.to_str()).unwrap_or("").to_uppercase())]),
                (Source::Url(u), _) => crate::i18n::trf("Link • {}", &[&(u.split('/').nth(2).unwrap_or("web"))]),
                (Source::Subsonic(_), _) => crate::i18n::tr("Your server").to_string(),
                (Source::Deezer(_), _) => {
                    if app.store.download_for(&t).is_some() {
                        crate::i18n::tr("Downloaded").to_string()
                    } else {
                        crate::i18n::trf("Streamed from YouTube Music • {}", &[&crate::i18n::tr(app.store.settings.stream_quality.label())])
                    }
                }
                (Source::Spotify(_), _) => {
                    if app.store.download_for(&t).is_some() {
                        crate::i18n::tr("From Spotify • downloaded").to_string()
                    } else {
                        crate::i18n::trf("From Spotify • streamed from YouTube Music • {}", &[&crate::i18n::tr(app.store.settings.stream_quality.label())])
                    }
                }
                (Source::YouTube(_), _) => {
                    if app.store.download_for(&t).is_some() {
                        crate::i18n::tr("Downloaded").to_string()
                    } else {
                        crate::i18n::trf("Streamed • {}", &[&crate::i18n::tr(app.store.settings.stream_quality.label())])
                    }
                }
            };
            ui.label(RichText::new(crate::i18n::trf("{}  •  Listening on {}", &[&source, &(app.engine.device_name)])).size(12.0).color(theme::muted()));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.menu_button(crate::i18n::tr("Alternative stream"), |ui| alt_stream_menu(ui, app, &t));
                ui.menu_button(crate::i18n::tr("More"), |ui| {
                    ui.set_min_width(210.0);
                    song_menu(ui, app, &t, &RowContext::Plain);
                });
                if ui.button(crate::i18n::tr("Queue")).clicked() {
                    app.actions.push(Action::Navigate(Route::Queue));
                }
            });
        });
        ui.add_space(28.0);
        ui.vertical(|ui| {
            ui.add_space(30.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::i18n::tr("Lyrics preview")).font(bold(20.0)).color(theme::text()));
                if ui.button(crate::i18n::tr("Show lyrics")).clicked() {
                    app.actions.push(Action::Navigate(Route::Lyrics));
                }
            });
            ui.add_space(8.0);
            egui::Frame::none().fill(Color32::from_black_alpha(70)).rounding(10.0).inner_margin(egui::Margin::same(18.0)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::vertical().id_source("np_lyrics").max_height(side * 0.8).auto_shrink([false, true]).show(ui, |ui| {
                    lyrics_body(ui, app, &t, 20.0, true);
                });
            });
            ui.add_space(14.0);
            let next: Vec<_> = app.upcoming_indices().take(3).filter_map(|i|app.queue.get(i).cloned().map(|t|(i,t))).collect();
            if !next.is_empty() {
                ui.label(RichText::new(crate::i18n::tr("Next in queue")).font(bold(16.0)).color(theme::text()));
                for (i, n) in &next {
                    if track_row(ui, app, n, RowOpts { number: None, show_cover: true, show_album: false, ctx: RowContext::Queue(*i) }) {
                        app.actions.push(Action::PlayQueueIndex(*i));
                    }
                }
            }
        });
    });
}

// ---------------------------------------------------------------- settings

/// "Your server (optional)": connect a Subsonic/Ampache-compatible server (Navidrome, Airsonic,
/// Nextcloud Music...). Its songs then show in search alongside YouTube Music's and SoundCloud's.
fn subsonic_section(ui: &mut Ui, app: &mut App) {
    let connected = crate::subsonic::connected();
    let status = if connected {
        let a = crate::subsonic::current().unwrap_or_default();
        crate::i18n::trf("Connected to {} as {}. Its songs show in search.", &[&(a.server), &(a.username)])
    } else {
        crate::i18n::tr("Optional. Your own Subsonic or Ampache-compatible server (Navidrome, Airsonic, Nextcloud Music...).").to_string()
    };
    settings_row(ui, crate::i18n::tr("Your server (optional)"), &status, |ui| {
        if connected {
            if ui.button(crate::i18n::tr("Disconnect")).clicked() {
                app.actions.push(Action::DisconnectSubsonic);
            }
        } else if ui.button(if app.subsonic_editing { crate::i18n::tr("Cancel") } else { crate::i18n::tr("Set up") }).clicked() {
            app.subsonic_editing = !app.subsonic_editing;
            app.subsonic_error = None;
        }
    });
    if !connected && app.subsonic_editing {
        egui::Frame::none().fill(theme::card()).rounding(8.0).inner_margin(egui::Margin::same(14.0)).show(ui, |ui| {
            ui.set_width(420.0);
            ui.label(RichText::new(crate::i18n::tr("Server address")).size(12.5).color(theme::muted()));
            ui.add(egui::TextEdit::singleline(&mut app.subsonic_server).hint_text("https://music.example.com").desired_width(f32::INFINITY));
            ui.add_space(6.0);
            ui.label(RichText::new(crate::i18n::tr("Username")).size(12.5).color(theme::muted()));
            ui.add(egui::TextEdit::singleline(&mut app.subsonic_user).desired_width(f32::INFINITY));
            ui.add_space(6.0);
            ui.label(RichText::new(crate::i18n::tr("Password")).size(12.5).color(theme::muted()));
            ui.add(egui::TextEdit::singleline(&mut app.subsonic_pass).password(true).desired_width(f32::INFINITY));
            ui.add_space(10.0);
            if let Some(e) = &app.subsonic_error {
                ui.label(RichText::new(e).size(12.0).color(Color32::from_rgb(0xE5, 0x73, 0x73)));
                ui.add_space(6.0);
            }
            let ready = !app.subsonic_server.trim().is_empty() && !app.subsonic_user.trim().is_empty();
            let label = if app.subsonic_busy { crate::i18n::tr("Connecting…") } else { crate::i18n::tr("Connect") };
            if ui.add_enabled(ready && !app.subsonic_busy, egui::Button::new(RichText::new(label).color(theme::on_accent())).fill(theme::accent())).clicked() {
                app.actions.push(Action::ConnectSubsonic {
                    server: app.subsonic_server.clone(),
                    username: app.subsonic_user.clone(),
                    password: app.subsonic_pass.clone(),
                });
            }
        });
        ui.add_space(10.0);
    }
}

fn language_row(ui: &mut Ui, choice: &mut String, changed: &mut bool) {
    use crate::i18n::{tr, trf, Lang};
    let detected = crate::i18n::detect();
    let auto = trf("Automatic ({})", &[&detected.unwrap_or(Lang::En).name()]);
    let hint = match (choice.is_empty(), detected) {
        (true, None) => tr("Your computer's language isn't available yet. Choose one from the list."),
        (true, Some(_)) => tr("Follows your computer's language"),
        _ => "",
    };
    settings_row(ui, tr("App language"), hint, |ui| {
        let current = Lang::ALL.iter().find(|l| l.code() == choice).map_or(auto.as_str(), |l| l.name());
        egui::ComboBox::from_id_source("app_language").selected_text(current).width(200.0).height(420.0).show_ui(ui, |ui| {
            if ui.selectable_label(choice.is_empty(), &auto).clicked() {
                choice.clear();
                *changed = true;
            }
            for lang in Lang::ALL {
                let name = if lang == Lang::En { "English (Default)" } else { lang.name() };
                if ui.selectable_label(choice == lang.code(), name).clicked() {
                    *choice = lang.code().to_string();
                    *changed = true;
                }
            }
        });
    });
}

fn quality_picker(ui: &mut Ui, id: &str, q: &mut Quality) -> bool {
    let mut changed = false;
    egui::ComboBox::from_id_source(id).selected_text(crate::i18n::tr(q.label())).width(170.0).show_ui(ui, |ui| {
        for opt in Quality::ALL {
            if ui.selectable_label(*q == opt, format!("{} — {}", crate::i18n::tr(opt.label()), crate::i18n::tr(opt.detail()))).clicked() {
                *q = opt;
                changed = true;
            }
        }
    });
    changed
}

pub fn settings(ui: &mut Ui, app: &mut App) {
    ui.label(RichText::new(crate::i18n::tr("Settings")).font(bold(32.0)).color(theme::text()));
    ui.add_space(14.0);
    let mut changed = false;
    super::theme_editor::appearance(ui, app);
    super::layout_editor::arrange(ui, app);
    {
        let s = &mut app.store.settings;
        section_title(ui, crate::i18n::tr("Language"));
        language_row(ui, &mut s.language, &mut changed);

        section_title(ui, crate::i18n::tr("Audio quality"));
        settings_row(ui, crate::i18n::tr("Streaming quality"), crate::i18n::tr("Used when a song plays from YouTube Music"), |ui| {
            changed |= quality_picker(ui, "stream_q", &mut s.stream_quality);
        });
        settings_row(ui, crate::i18n::tr("Download quality"), crate::i18n::tr("Used when you download songs"), |ui| {
            changed |= quality_picker(ui, "dl_q", &mut s.download_quality);
        });
        ui.label(RichText::new(crate::i18n::tr("YouTube Music doesn't offer FLAC, so Lossless plays the High quality stream. Your own FLAC files always play in full quality.")).size(12.0).color(theme::muted()));
        ui.add_space(10.0);

        section_title(ui, crate::i18n::tr("Playback"));
        settings_row(ui, crate::i18n::tr("Crossfade"), crate::i18n::tr("Blend the end of a song into the start of the next"), |ui| {
            let mut on = s.crossfade_on();
            if ui.checkbox(&mut on, "").changed() {
                s.crossfade_ms = if on { crate::store::CROSSFADE_DEFAULT_MS } else { 0 };
                changed = true;
            }
        });
        if s.crossfade_on() {
            settings_row(ui, crate::i18n::tr("Crossfade length"), crate::i18n::tr("0 to 12 seconds"), |ui| {
                let mut secs = s.crossfade_ms as f32 / 1000.0;
                if ui.add(egui::Slider::new(&mut secs, 0.5..=12.0).step_by(0.5).suffix(" s")).changed() {
                    s.crossfade_ms = (secs * 1000.0).round() as u32;
                    changed = true;
                }
            });
            settings_row(ui, "Filtro de transición", crate::i18n::tr("Sweep filters during the crossfade: the old song fades out its highs while the new one brings in its bass"), |ui| {
                changed |= ui.checkbox(&mut s.crossfade_dj, "").changed();
            });
        }
        settings_row(ui, crate::i18n::tr("Quick start"), crate::i18n::tr("Prepare the first search results, hovered tracks and next audio in memory."), |ui| {
            changed |= ui.checkbox(&mut s.fast_start, "").changed();
        });
        settings_row(ui, crate::i18n::tr("Preload the next song"), crate::i18n::tr("Gets the next song ready while this one plays, so it starts instantly"), |ui| {
            changed |= ui.checkbox(&mut s.preload, "").changed();
        });
        settings_row(ui, crate::i18n::tr("Autoplay similar songs"), crate::i18n::tr("When your queue ends, keep playing songs like the last one"), |ui| {
            changed |= ui.checkbox(&mut s.autoplay_radio, "").changed();
        });

        section_title(ui, crate::i18n::tr("Lyrics"));
        let lang_sub = if s.lyric_translate_lang.is_empty() { crate::i18n::tr("Using your computer's language") } else { "" };
        settings_row(ui, crate::i18n::tr("Translate lyrics into"), lang_sub, |ui| {
            let current = crate::lyrics::LANGUAGES.iter().find(|l| l.0 == s.lyric_translate_lang).map(|l| crate::i18n::tr(l.1)).unwrap_or(crate::i18n::tr("Computer language"));
            egui::ComboBox::from_id_source("lang").selected_text(current).width(180.0).show_ui(ui, |ui| {
                if ui.selectable_label(s.lyric_translate_lang.is_empty(), crate::i18n::tr("Computer language")).clicked() {
                    s.lyric_translate_lang.clear();
                    changed = true;
                }
                for (code, name) in crate::lyrics::LANGUAGES {
                    if ui.selectable_label(s.lyric_translate_lang == code, crate::i18n::tr(name)).clicked() {
                        s.lyric_translate_lang = code.to_string();
                        changed = true;
                    }
                }
            });
        });

        section_title(ui, crate::i18n::tr("Library"));
        settings_row(ui, crate::i18n::tr("Show library as a grid"), "", |ui| {
            changed |= ui.checkbox(&mut s.library_grid, "").changed();
        });
        let mut dl_dir = s.download_dir.clone();
        settings_row(ui, crate::i18n::tr("Download folder"), crate::i18n::tr("Where downloaded songs are saved"), |ui| {
            if ui.button(crate::i18n::tr("Choose…")).clicked() {
                if let Some(d) = rfd::FileDialog::new().pick_folder() {
                    dl_dir = d.to_string_lossy().into_owned();
                }
            }
            ui.add(egui::TextEdit::singleline(&mut dl_dir).desired_width(260.0));
        });
        if dl_dir != s.download_dir {
            s.download_dir = dl_dir;
            changed = true;
        }
    }
    if changed {
        app.actions.push(Action::SaveSettings);
    }

    section_title(ui, crate::i18n::tr("Accounts"));
    let g_connected = crate::providers::google_connected();
    let expired = g_connected && app.google_expired;
    let g_sub = if expired {
        crate::i18n::tr("YouTube no longer accepts the saved sign-in. Open music.youtube.com in your browser, make sure you're signed in, then press Reconnect.").to_string()
    } else if g_connected {
        crate::i18n::trf("Connected: {} liked songs, {} playlists, {} albums and {} artists are saved in Musica.", &[&(app.store.gl_liked.len()), &(app.store.gl_playlists.len()), &(app.store.gl_albums.len()), &(app.store.gl_artists.len())])
    } else {
        crate::i18n::tr("No API key and no Premium needed. Sign in to music.youtube.com in your browser, pick that browser, then connect.").to_string()
    };
    // The browser the person chose, else the system's default one (or the first found).
    let mut pick = if app.store.settings.youtube_browser.is_empty() {
        crate::helper::suggested_browser().map(String::from).unwrap_or_default()
    } else {
        app.store.settings.youtube_browser.clone()
    };
    let mut picked = false;
    settings_row(ui, crate::i18n::tr("Google account (YouTube Music)"), &g_sub, |ui| {
        if g_connected {
            if ui.button(crate::i18n::tr("Sign out")).clicked() {
                app.google_disconnect();
            }
            if expired {
                let label = if app.google_busy { crate::i18n::tr("Connecting…") } else { crate::i18n::tr("Reconnect") };
                if ui.add_enabled(!pick.is_empty() && !app.google_busy, egui::Button::new(RichText::new(label).color(theme::on_accent())).fill(theme::accent())).clicked() {
                    app.use_browser(&pick);
                    app.google_connect(&pick.clone());
                }
            } else if ui.button(if app.google_syncing { crate::i18n::tr("Refreshing…") } else { crate::i18n::tr("Refresh") }).clicked() {
                app.google_sync();
            }
        } else {
            let label = if app.google_busy { crate::i18n::tr("Connecting…") } else { crate::i18n::tr("Connect") };
            if ui.add_enabled(!pick.is_empty() && !app.google_busy, egui::Button::new(RichText::new(label).color(theme::on_accent())).fill(theme::accent())).clicked() {
                app.use_browser(&pick);
                app.google_connect(&pick.clone());
            }
        }
        // The browser list is only for connecting; once signed in it would crowd the row.
        if !g_connected || expired {
            picked = super::browser_picker(ui, "yt_browser", 190.0, &mut pick);
        }
    });
    // An old failed attempt is not shown once the account is connected.
    if let Some(e) = app.google_error.clone().filter(|_| !g_connected || expired) {
        ui.label(RichText::new(e).size(12.0).color(Color32::from_rgb(0xE5, 0x73, 0x73)));
    }
    if picked {
        app.use_browser(&pick);
    }
    let sp_status = if crate::spotify::logged_in() {
        crate::i18n::trf("Signed in as {}. Your Spotify library shows in the sidebar.", &[&(app.store.sp_user.as_ref().map(|u| u.name.clone()).unwrap_or_default())])
    } else {
        crate::i18n::tr("Optional. Spotify's API needs a free developer key from you (Spotify has no keyless sign-in).").to_string()
    };
    settings_row(ui, crate::i18n::tr("Spotify (optional)"), &sp_status, |ui| {
        if crate::spotify::logged_in() {
            if ui.button(crate::i18n::tr("Log out")).clicked() {
                app.spotify_logout();
            }
        } else if ui.button(crate::i18n::tr("Set up")).clicked() {
            app.actions.push(Action::Navigate(Route::SpotifyLogin));
        }
    });
    subsonic_section(ui, app);
    let mut hide = app.store.welcome_dismissed;
    settings_row(ui, crate::i18n::tr("Use without an account"), crate::i18n::tr("Hides the sign-in window and the Connect entries in the sidebar. You can still sign in from here at any time."), |ui| {
        if ui.checkbox(&mut hide, "").changed() {
            app.store.welcome_dismissed = hide;
            app.actions.push(Action::SaveSettings);
        }
    });

    if cfg!(any(target_os = "macos", target_os = "linux")) {
        section_title(ui, "Musica");
        let platform = match (std::env::consts::OS, std::env::consts::ARCH) {
            ("linux", "aarch64") => "Linux ARM64",
            ("linux", "x86_64") => "Linux x86-64",
            ("linux", _) => "Linux",
            _ => "Apple Silicon",
        };
        ui.label(format!("{platform}  ·  Musica {}  ·  GPL-3.0", env!("CARGO_PKG_VERSION")));
    } else {
        section_title(ui, crate::i18n::tr("Updates"));
        use crate::app::UpdateState;
        let kind = app.update_kind.label();
        let (status, busy): (String, bool) = match &app.update {
            UpdateState::Idle => (crate::i18n::trf("You have version {}. Installed as: {}.", &[&(crate::update::current()), &kind]), false),
            UpdateState::Checking => (crate::i18n::tr("Looking for a new version…").into(), true),
            UpdateState::UpToDate => (crate::i18n::trf("Musica {} is the newest version.", &[&(crate::update::current())]), false),
            UpdateState::Available(r) => (
                match &r.asset {
                    Some(a) => crate::i18n::trf("Version {} is available ({} MB, {}).", &[&(r.version), &format!("{:.0}", a.size as f64 / 1_048_576.0), &kind]),
                    None => crate::i18n::trf("Version {} is available. Get it from the releases page.", &[&(r.version)]),
                },
                false,
            ),
            UpdateState::Downloading(r, got) => {
                let total = r.asset.as_ref().map(|a| a.size).unwrap_or(0).max(1);
                let pct = (got.load(std::sync::atomic::Ordering::Relaxed) * 100 / total).min(100);
                (crate::i18n::trf("Downloading version {}… {}%", &[&(r.version), &pct]), true)
            }
            UpdateState::Done(text) => (text.clone(), false),
            UpdateState::Failed(e) => (crate::i18n::trf("Couldn't update: {}", &[&e]), false),
        };
        let available = matches!(app.update, UpdateState::Available(_));
        let has_package = matches!(&app.update, UpdateState::Available(r) if r.asset.is_some());
        settings_row(ui, crate::i18n::tr("Musica updates"), &status, |ui| {
            if busy {
                ui.add(egui::Spinner::new().color(theme::accent()));
            } else if available {
                if ui.button(if has_package { crate::i18n::tr("Download and install") } else { crate::i18n::tr("Open releases page") }).clicked() {
                    app.actions.push(Action::DownloadUpdate);
                }
            } else if !matches!(app.update, UpdateState::Done(_)) && ui.button(crate::i18n::tr("Check for updates")).clicked() {
                app.actions.push(Action::CheckUpdate);
            }
        });
        let mut check = app.store.settings.check_updates;
        settings_row(ui, crate::i18n::tr("Check for updates on start"), crate::i18n::tr("Asks GitHub for the newest release when Musica starts and tells you when there is one. Nothing is installed without you pressing the button."), |ui| {
            if ui.checkbox(&mut check, "").changed() {
                app.store.settings.check_updates = check;
                app.actions.push(Action::SaveSettings);
            }
        });
    }

    section_title(ui, crate::i18n::tr("Music source"));
    settings_row(ui, crate::i18n::tr("Musica Music Library"), crate::i18n::tr("Search, albums, artists and playlists come from several online music sources, and songs are streamed by the built-in Musica engine. No key or account needed."), |ui| {
        ui.label(RichText::new(crate::i18n::tr("Connected")).color(theme::accent()));
    });
    let mb = app.cache_bytes as f64 / 1_048_576.0;
    settings_row(ui, crate::i18n::tr("Song cache"), &crate::i18n::trf("{} MB used of {} MB. Songs you played recently start instantly.", &[&format!("{:.0}", mb), &(crate::helper::CACHE_LIMIT_BYTES / 1_048_576)]), |ui| {
        if ui.button(crate::i18n::tr("Clear cache")).clicked() {
            app.actions.push(Action::ClearCache);
        }
    });
    let folder = crate::helper::audio_cache().to_string_lossy().into_owned();
    let folder = if crate::helper::custom_cache_missing() {
        format!("{}\n{folder}", crate::i18n::tr("Your chosen folder is not available, so the default one is used."))
    } else {
        folder
    };
    settings_row(ui, crate::i18n::tr("Cache folder"), &folder, |ui| {
        if app.cache_moving {
            ui.label(RichText::new(crate::i18n::tr("Moving songs…")).color(theme::muted()));
            return;
        }
        if ui.button(crate::i18n::tr("Choose…")).clicked() {
            if let Some(d) = rfd::FileDialog::new().set_title(crate::i18n::tr("Choose where to keep the song cache")).pick_folder() {
                app.actions.push(Action::CacheFolder(Some(d)));
            }
        }
        if crate::helper::custom_cache().is_some() && ui.button(crate::i18n::tr("Use default")).clicked() {
            app.actions.push(Action::CacheFolder(None));
        }
    });
    ui.add_space(10.0);
    ui.label(RichText::new(crate::i18n::tr("Not included in this desktop version: the lossless servers and Soulseek.")).size(12.0).color(theme::muted()));
    ui.label(RichText::new(crate::i18n::trf("Sound output: {}", &[&(app.engine.device_name)])).size(12.0).color(theme::muted()));
    ui.add_space(6.0);
    ui.label(RichText::new(crate::i18n::keys("Shortcuts: Space play/pause • Ctrl+→ / Ctrl+← next / previous • Ctrl+F search • Alt+← / Alt+→ back / forward")).size(12.0).color(theme::muted()));
}
