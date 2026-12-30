//! Where things are: the person's own arrangement, saved with the settings. Empty = Senthym's own.

use serde::{Deserialize, Serialize};
use std::sync::RwLock;

pub const HOME: [&str; 6] = ["filters", "shortcuts", "made_for", "top_mixes", "recents", "stations"];
pub const NOW: [&str; 5] = ["cover", "related", "in_video", "artist", "credits"];
pub const PINNED: [&str; 4] = ["liked", "local", "downloads", "history"];
pub const PLAYER: [&str; 3] = ["song", "controls", "extras"];
pub const BUTTONS: [&str; 11] = ["shuffle", "prev", "next", "repeat", "heart", "volume", "queue", "lyrics", "panel", "arrows", "home"];

/// The panels that can be moved around the window.
pub const PANELS: [&str; 4] = ["player", "bar", "library", "now"];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Dock {
    Left,
    Right,
    Top,
    Bottom,
    Float,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub panel: String,
    pub dock: Dock,
    /// A floating panel's middle, as a share of the window (0..1).
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub home: Vec<String>,
    pub now: Vec<String>,
    pub pinned: Vec<String>,
    pub player: Vec<String>,
    /// Sections and buttons that are switched off, as "list/name".
    pub hidden: Vec<String>,
    /// Panels the person has moved; the rest are where the theme puts them.
    pub docks: Vec<Place>,
    /// Which panel takes its edge first (the outermost), when panels were moved.
    pub panel_order: Vec<String>,
    /// Panels the person has resized: width and height in points.
    pub sizes: std::collections::BTreeMap<String, [f32; 2]>,
    /// Panel widths in points; 0 = the usual width.
    pub library_width: f32,
    pub now_width: f32,
}

/// The saved order, with unknown names dropped and missing ones added in their usual place.
pub fn order(saved: &[String], all: &[&'static str]) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::with_capacity(all.len());
    for s in saved {
        if let Some(n) = all.iter().find(|n| **n == s) {
            if !out.contains(n) {
                out.push(n);
            }
        }
    }
    for (i, n) in all.iter().enumerate() {
        if !out.contains(n) {
            out.insert(i.min(out.len()), n);
        }
    }
    out
}

impl Layout {
    pub fn is_hidden(&self, list: &str, name: &str) -> bool {
        self.hidden.iter().any(|h| h.split_once('/') == Some((list, name)))
    }

    pub fn set_hidden(&mut self, list: &str, name: &str, hidden: bool) {
        self.hidden.retain(|h| h.split_once('/') != Some((list, name)));
        if hidden {
            self.hidden.push(format!("{list}/{name}"));
        }
    }

    /// The names of a list that are shown, in the person's order.
    pub fn shown(&self, list: &str, saved: &[String], all: &[&'static str]) -> Vec<&'static str> {
        order(saved, all).into_iter().filter(|n| !self.is_hidden(list, n)).collect()
    }

    pub fn button(&self, name: &str) -> bool {
        !self.is_hidden("button", name)
    }

    pub fn moved(&self, panel: &str) -> Option<&Place> {
        self.docks.iter().find(|p| p.panel == panel)
    }

    /// Moves a panel. `outer` puts it at the very edge, otherwise inside the panels already there.
    pub fn dock(&mut self, panel: &str, dock: Dock, x: f32, y: f32, outer: bool, current: &[&'static str]) {
        self.docks.retain(|p| p.panel != panel);
        self.docks.push(Place { panel: panel.to_string(), dock, x, y });
        let mut names: Vec<String> = current.iter().filter(|n| **n != panel).map(|n| n.to_string()).collect();
        names.insert(if outer { 0 } else { names.len() }, panel.to_string());
        self.panel_order = names;
    }

    /// A panel's size: the person's, kept within `min` and `max`, else `usual`.
    pub fn size(&self, panel: &str, usual: [f32; 2], min: [f32; 2], max: [f32; 2]) -> [f32; 2] {
        let s = self.sizes.get(panel).copied().unwrap_or(usual);
        [s[0].clamp(min[0], max[0].max(min[0])), s[1].clamp(min[1], max[1].max(min[1]))]
    }

    pub fn library_width(&self) -> f32 {
        if self.library_width == 0.0 { 320.0 } else { self.library_width.clamp(260.0, 520.0) }
    }

    pub fn now_width(&self) -> f32 {
        if self.now_width == 0.0 { 364.0 } else { self.now_width.clamp(280.0, 760.0) }
    }
}

static CURRENT: RwLock<Option<Layout>> = RwLock::new(None);

pub fn set(layout: &Layout) {
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = Some(layout.clone());
}

pub fn get() -> Layout {
    CURRENT.read().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_order_survives_new_and_removed_sections() {
        let saved = ["recents".to_string(), "gone".into(), "filters".into(), "recents".into()];
        assert_eq!(order(&saved, &HOME), ["recents", "shortcuts", "made_for", "top_mixes", "filters", "stations"].to_vec());
        assert_eq!(order(&[], &HOME), HOME.to_vec());
    }

    #[test]
    fn a_moved_panel_keeps_one_place_and_takes_its_turn() {
        let mut l = Layout::default();
        l.dock("now", Dock::Bottom, 0.0, 0.0, true, &PANELS);
        l.dock("now", Dock::Left, 0.0, 0.0, false, &PANELS);
        assert_eq!(l.docks.len(), 1);
        assert_eq!(l.moved("now").map(|p| p.dock), Some(Dock::Left));
        assert_eq!(l.panel_order.last().map(String::as_str), Some("now"));
        assert_eq!(l.panel_order.len(), PANELS.len());
    }

    #[test]
    fn a_resized_panel_stays_within_its_limits() {
        let mut l = Layout::default();
        assert_eq!(l.size("player", [900.0, 92.0], [560.0, 84.0], [1400.0, 220.0]), [900.0, 92.0]);
        l.sizes.insert("player".into(), [100.0, 500.0]);
        assert_eq!(l.size("player", [900.0, 92.0], [560.0, 84.0], [1400.0, 220.0]), [560.0, 220.0]);
    }

    #[test]
    fn hiding_and_showing() {
        let mut l = Layout::default();
        l.set_hidden("button", "queue", true);
        assert!(!l.button("queue") && l.button("lyrics"));
        l.set_hidden("button", "queue", false);
        assert_eq!(l, Layout::default());
    }
}
