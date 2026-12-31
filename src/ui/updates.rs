//! A single update flow shared by Settings and the startup notice.
use super::widgets::{bold, outline_button};
use crate::app::{Action, App, Route, UpdateState};
use crate::i18n::{tr, trf};
use crate::{theme, update};
use egui::{vec2, Align, Align2, Button, Frame, Margin, RichText, Stroke, Ui};
use std::sync::atomic::Ordering;

fn platform() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => "Apple Silicon",
        ("linux", "aarch64") => "Linux ARM64",
        ("linux", "x86_64") => "Linux AMD64",
        _ => std::env::consts::OS,
    }
}

fn status(state: &UpdateState) -> String {
    match state {
        UpdateState::Idle => String::new(),
        UpdateState::Checking => tr("Looking for a new version…").into(),
        UpdateState::UpToDate => tr("Musica is up to date").into(),
        UpdateState::Available(r) => match &r.asset {
            Some(a) => format!(
                "{}  ·  {:.1} MB",
                trf("Musica {} is available", &[&r.version]),
                a.size as f64 / 1_048_576.0
            ),
            None => trf("No compatible package for Musica {} yet.", &[&r.version]),
        },
        UpdateState::Downloading(r, got) => {
            let total = r.asset.as_ref().map_or(1, |a| a.size.max(1));
            let pct = (got.load(Ordering::Relaxed) * 100 / total).min(100);
            if pct == 100 {
                tr("Verifying and installing…").into()
            } else {
                trf("Downloading version {}… {}%", &[&r.version, &pct])
            }
        }
        UpdateState::Done(text) => text.clone(),
        UpdateState::Failed(e) => trf("Couldn't update: {}", &[e]),
    }
}

fn controls(ui: &mut Ui, app: &mut App) {
    match &app.update {
        UpdateState::Checking | UpdateState::Downloading(..) => {
            ui.add(egui::Spinner::new().color(theme::accent()));
        }
        UpdateState::Available(r) if r.asset.is_some() => {
            let button = Button::new(
                RichText::new(tr("Update and restart"))
                    .font(bold(13.))
                    .color(theme::on_accent()),
            )
            .fill(theme::accent())
            .rounding(16.)
            .min_size(vec2(158., 32.));
            if ui.add(button).clicked() {
                app.actions.push(Action::DownloadUpdate);
            }
        }
        UpdateState::Done(_) => {}
        _ => {
            if outline_button(ui, tr("Check for updates")).clicked() {
                app.actions.push(Action::CheckUpdate);
            }
        }
    }
}

fn frame() -> Frame {
    Frame::none()
        .fill(theme::grey(0x22))
        .stroke(Stroke::new(1., theme::overlay(22)))
        .rounding(14.)
        .inner_margin(Margin::symmetric(16., 14.))
}

fn detail(ui: &mut Ui, app: &App, text: &str) {
    ui.label(RichText::new(text).size(13.).color(theme::text()));
    if let UpdateState::Downloading(rel, got) = &app.update {
        let total = rel.asset.as_ref().map_or(1, |a| a.size.max(1));
        ui.add_space(4.);
        ui.add(
            egui::ProgressBar::new(got.load(Ordering::Relaxed) as f32 / total as f32)
                .fill(theme::accent())
                .desired_width(ui.available_width())
                .desired_height(4.),
        );
    }
}

pub(super) fn settings(ui: &mut Ui, app: &mut App) {
    frame().show(ui, |ui| {
        let w = ui.available_width();
        ui.set_min_width(w);
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(48., 48.), egui::Sense::hover());
            super::air::app_icon(ui, rect);
            ui.vertical(|ui| {
                ui.set_width(if w > 540. { w - 289. } else { w - 70. });
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(tr("About Musica"))
                            .font(bold(17.))
                            .color(theme::text()),
                    );
                    ui.label(
                        RichText::new("by sp001")
                            .font(bold(13.))
                            .color(theme::accent()),
                    );
                });
                ui.label(
                    RichText::new(format!(
                        "{}  ·  {}  ·  GPL-3.0",
                        update::CURRENT,
                        platform()
                    ))
                    .size(12.5)
                    .color(theme::muted()),
                );
            });
            if w > 540. {
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    controls(ui, app)
                });
            }
        });
        if w <= 540. {
            ui.add_space(4.);
            ui.horizontal(|ui| controls(ui, app));
        }
        let text = status(&app.update);
        if !text.is_empty() {
            ui.add_space(5.);
            detail(ui, app, &text);
        }
        ui.add_space(6.);
        let mut check = app.store.settings.check_updates;
        let hint = tr("No updates are installed without your confirmation.");
        if ui
            .checkbox(&mut check, tr("Check GitHub for updates on startup"))
            .on_hover_text(hint)
            .changed()
        {
            app.store.settings.check_updates = check;
            app.actions.push(Action::SaveSettings);
            if check {
                app.actions.push(Action::CheckUpdate);
            }
        }
    });
    ui.add_space(12.);
}

pub(super) fn notice(ctx: &egui::Context, app: &mut App) {
    if app.route == Route::Settings || app.update_notice_hidden {
        return;
    }
    let title = match &app.update {
        UpdateState::Available(r) if r.asset.is_some() => status(&app.update),
        UpdateState::Downloading(..) | UpdateState::Done(_) | UpdateState::Failed(_) => {
            tr("Musica update").to_string()
        }
        _ => return,
    };
    egui::Area::new(egui::Id::new("update_notice"))
        .order(egui::Order::Foreground)
        .anchor(Align2::RIGHT_BOTTOM, vec2(-16., -100.))
        .movable(false)
        .show(ctx, |ui| {
            frame().show(ui, |ui| {
                ui.set_width(310.);
                ui.label(RichText::new(title).font(bold(15.)).color(theme::text()));
                ui.add_space(3.);
                if matches!(app.update, UpdateState::Available(_)) {
                    ui.label(
                        RichText::new(tr(
                            "Musica will save your queue and restart after installing.",
                        ))
                        .size(13.)
                        .color(theme::muted()),
                    );
                } else {
                    detail(ui, app, &status(&app.update));
                }
                if !matches!(app.update, UpdateState::Downloading(..)) {
                    ui.add_space(9.);
                    ui.horizontal(|ui| {
                        controls(ui, app);
                        let label = if matches!(app.update, UpdateState::Available(_)) {
                            tr("Later")
                        } else {
                            tr("Close")
                        };
                        if ui.button(label).clicked() {
                            app.actions.push(Action::DismissUpdate);
                        }
                    });
                }
            });
        });
}

/// Optional online smoke test. Use a fresh MUSICA_HOME without a real library.
/// The click is inspected before dispatch: this test must never install an update.
#[test]
#[ignore = "requires GitHub and an isolated MUSICA_HOME"]
fn startup_and_update_buttons() {
    use egui::{Event, PointerButton, Pos2, Rect};
    use std::time::{Duration, Instant};
    let home = std::path::PathBuf::from(std::env::var_os("MUSICA_HOME").unwrap());
    assert!(home.is_absolute() && !home.join("data/library.json").exists());
    let ctx = egui::Context::default();
    super::widgets::setup_style(&ctx);
    let mut app = App::new(ctx.clone(), false, None);
    app.route = Route::LocalFiles;
    assert!(matches!(app.update, UpdateState::Checking));
    let started = Instant::now();
    while matches!(app.update, UpdateState::Checking) && started.elapsed() < Duration::from_secs(20)
    {
        std::thread::sleep(Duration::from_millis(25));
        app.update();
    }
    assert!(matches!(
        app.update,
        UpdateState::UpToDate | UpdateState::Available(_)
    ));
    let release = update::check_from(&app.update_kind, "1.4.0")
        .unwrap()
        .unwrap();
    assert!(release.asset.is_some());
    app.update = UpdateState::Available(release);
    let mut tick = 0;
    let mut frame = |a: &mut App, events: Vec<Event>| {
        tick += 1;
        ctx.run(
            egui::RawInput {
                time: Some(tick as f64 / 30.),
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1190., 735.))),
                ..Default::default()
            },
            |ctx| {
                if a.route == Route::Settings {
                    egui::CentralPanel::default().show(ctx, |ui| settings(ui, a));
                }
                notice(ctx, a);
            },
        )
    };
    let mut click = |a: &mut App, label: &str| {
        for _ in 0..6 {
            frame(a, vec![]);
        }
        let out = frame(a, vec![]);
        let pos = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == label => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing button {label}"));
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(a, vec![Event::PointerMoved(pos), button(true)]);
        frame(a, vec![button(false)]);
        a.actions.pop()
    };
    assert!(matches!(
        click(&mut app, tr("Update and restart")),
        Some(Action::DownloadUpdate)
    ));
    assert!(matches!(
        click(&mut app, tr("Later")),
        Some(Action::DismissUpdate)
    ));
    app.actions.push(Action::DismissUpdate);
    app.apply_actions();
    assert!(app.update_notice_hidden);
    app.route = Route::Settings;
    assert!(matches!(
        click(&mut app, tr("Update and restart")),
        Some(Action::DownloadUpdate)
    ));
    app.update = UpdateState::UpToDate;
    assert!(matches!(
        click(&mut app, tr("Check for updates")),
        Some(Action::CheckUpdate)
    ));
}
