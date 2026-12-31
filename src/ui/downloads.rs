//! Download controls shared by album and playlist rows.
use super::widgets::{bold, paint_icon, reg, text_trunc, Icon};
use crate::app::{downloads::State, Action, App};
use crate::i18n::{tr, trf};
use crate::model::{Source, Track};
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Stroke, Ui};

pub(super) fn label(state: State) -> &'static str {
    tr(match state {
        State::Saved => "Downloaded",
        State::Downloading => "Downloading…",
        State::Queued => "Queued",
        State::Failed => "Retry download",
        State::Missing => "Not downloaded",
        State::Local => "Local file",
        State::OnlineOnly => "Online only",
    })
}

fn success() -> Color32 {
    let light = Color32::from_rgb(100, 218, 168);
    let dark = Color32::from_rgb(12, 119, 78);
    if theme::contrast(theme::panel(), light) > theme::contrast(theme::panel(), dark) {
        light
    } else {
        dark
    }
}

pub(super) fn summary(ui: &mut Ui, app: &mut App, tracks: &[Track]) {
    let p = app.downloads.progress(tracks);
    if p.total == 0 {
        return;
    }
    let complete = p.saved == p.total;
    let (rect, resp) = ui.allocate_exact_size(vec2(104., 40.), Sense::click());
    let hot = resp.hovered() && p.can_start();
    let color = if complete {
        success()
    } else if hot || p.pending > 0 {
        theme::accent()
    } else {
        theme::muted()
    };
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        20.,
        theme::mix(theme::panel(), color, if hot { 0.19 } else { 0.09 }),
    );
    let icon = Rect::from_center_size(rect.left_center() + vec2(19., 0.), vec2(24., 24.));
    if p.pending > 0 {
        egui::Spinner::new()
            .color(color)
            .paint_at(ui, icon.shrink(3.));
    } else {
        paint_icon(painter, icon, Icon::Download, color);
    }
    let x = rect.left() + 36.;
    let count = trf("{} of {}", &[&p.saved, &p.total]);
    text_trunc(
        ui,
        pos2(x + 28., rect.center().y - 4.),
        &count,
        bold(12.),
        theme::text(),
        60.,
        Align2::CENTER_CENTER,
    );
    let bar = Rect::from_min_size(pos2(x, rect.bottom() - 11.), vec2(56., 3.));
    painter.rect_filled(bar, 1.5, theme::overlay(45));
    if p.saved > 0 {
        painter.rect_filled(
            Rect::from_min_size(
                bar.min,
                vec2(bar.width() * p.saved as f32 / p.total as f32, 3.),
            ),
            1.5,
            if complete { color } else { theme::accent() },
        );
    }
    let mut tip = trf("{} of {} downloaded", &[&p.saved, &p.total]);
    if p.pending > 0 {
        tip += &format!("\n{}", trf("Pending: {}", &[&p.pending]));
    }
    if p.failed > 0 {
        tip += &format!("\n{}", trf("Failed: {}", &[&p.failed]));
    }
    if p.can_start() {
        tip += &format!("\n{}", tr("Download missing tracks"));
    }
    let resp = resp.on_hover_text(tip);
    if p.can_start()
        && resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    {
        let missing = tracks
            .iter()
            .filter(|t| app.downloads.state(t).can_start())
            .cloned()
            .collect();
        app.actions.push(Action::DownloadMany(missing));
    }
}

pub(super) fn column(row: Rect) -> Rect {
    let width = if row.width() >= 530. { 136. } else { 30. };
    Rect::from_center_size(
        pos2(row.right() - 152. - width * 0.5, row.center().y),
        vec2(width, 26.),
    )
}

pub(super) fn badge(
    ui: &mut Ui,
    source: &Source,
    row: Rect,
    hidden: bool,
    state: State,
    error: Option<&str>,
) -> bool {
    let rect = column(row);
    let id = ui.id().with(("download", source, row.top() as i32));
    let response = ui.interact(rect, id, Sense::click());
    let actionable = state.can_start();
    let hot = actionable && response.hovered();
    let mut color = match state {
        State::Local | State::Saved => success(),
        State::Queued | State::Downloading => theme::accent(),
        State::Failed => Color32::from_rgb(238, 100, 100),
        _ if hot => theme::text(),
        _ => theme::muted(),
    };
    if hidden {
        color = color.gamma_multiply(0.5);
    }
    let text = if hot && state == State::Missing {
        tr("Download")
    } else {
        label(state)
    };
    let narrow = rect.width() < 100.;
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        13.,
        theme::mix(theme::panel(), color, if hot { 0.20 } else { 0.09 }),
    );
    let c = if narrow {
        rect.center()
    } else {
        rect.left_center() + vec2(16., 0.)
    };
    let icon = Rect::from_center_size(c, vec2(17., 17.));
    match state {
        State::Saved | State::Local => {
            painter.circle_stroke(c, 6.7, Stroke::new(1.4, color));
            painter.add(egui::Shape::line(
                vec![c + vec2(-3., 0.), c + vec2(-0.8, 2.), c + vec2(3.2, -2.2)],
                Stroke::new(1.5, color),
            ));
        }
        State::Queued => paint_icon(painter, icon, Icon::Timer, color),
        State::Downloading => egui::Spinner::new().color(color).paint_at(ui, icon),
        State::Failed => {
            painter.text(c, Align2::CENTER_CENTER, "!", bold(15.), color);
        }
        State::OnlineOnly => paint_icon(painter, icon, Icon::Radio, color),
        State::Missing => paint_icon(painter, icon, Icon::Download, color),
    }
    if !narrow {
        text_trunc(
            ui,
            c + vec2(14., 0.),
            text,
            reg(12.),
            color,
            rect.width() - 36.,
            Align2::LEFT_CENTER,
        );
    }
    let tip = match state {
        State::Failed => format!("{}\n{}", text, error.unwrap_or_default()),
        State::Missing if matches!(source, Source::Spotify(_) | Source::Deezer(_)) => {
            format!("{} · YouTube Music", tr("Download"))
        }
        State::Missing => format!("{} · {}", label(state), tr("Download")),
        _ => text.into(),
    };
    let response = response.on_hover_text(tip);
    if actionable {
        response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    } else {
        response.clicked()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, Pos2};

    #[test]
    fn status_click_is_separate_from_row_play_in_both_layouts() {
        for width in [460., 930.] {
            let ctx = egui::Context::default();
            crate::ui::widgets::setup_style(&ctx);
            let source = Source::YouTube("demo".into());
            let frame = |events: Vec<Event>, state: State| {
                let mut controls = None;
                let input = egui::RawInput {
                    events,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width + 20., 140.))),
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let (rect, row) = ui.allocate_exact_size(vec2(width, 56.), Sense::click());
                        let status = badge(ui, &source, rect, false, state, None);
                        controls = Some((
                            column(rect).center(),
                            status && state.can_start(),
                            row.clicked() && !status,
                        ));
                    });
                });
                controls.unwrap()
            };
            let click = |state: State, on_badge: bool| {
                let (mut pos, _, _) = frame(vec![], state);
                if !on_badge {
                    pos.x = 50.;
                }
                let press = |pressed| Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                };
                frame(vec![Event::PointerMoved(pos), press(true)], state);
                let (_, download, play) = frame(vec![press(false)], state);
                (download, play)
            };
            for state in [State::Missing, State::Failed] {
                assert_eq!(click(state, true), (true, false));
            }
            for state in [
                State::Queued,
                State::Downloading,
                State::Saved,
                State::Local,
                State::OnlineOnly,
            ] {
                assert_eq!(click(state, true), (false, false));
            }
            assert_eq!(click(State::Missing, false), (false, true));
        }
    }
}
