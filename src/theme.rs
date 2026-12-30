//! Themes: colours, shapes and layout of the whole window.
//!
//! A theme file is either CSS-like (`:root { --panel: #121212; }` with `@name`/`@about` comments) or
//! an INI colour file with one `[scheme]` per theme. Built-in ones are compiled in; files put in the
//! `themes` folder of the data directory are listed next to them.

use crate::layout::{Dock, Place};
use egui::Color32;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{OnceLock, RwLock};

#[derive(Clone, PartialEq, Debug)]
pub struct Theme {
    pub bg: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub surface: Color32,
    pub popup: Color32,
    pub raised: Color32,
    pub hover: Color32,
    pub dim: Color32,
    pub muted: Color32,
    pub text: Color32,
    pub accent: Color32,
    pub play_bg: Color32,
    pub play_color: Color32,
    pub panel_border: Color32,
    pub panel_radius: f32,
    pub card_radius: f32,
    pub button_radius: f32,
    pub cover_radius: f32,
    pub gap: f32,
    pub row_height: f32,
    pub cover_size: f32,
    /// How strongly a page's colour washes over its top, 0..1.
    pub page_tint: f32,
    /// 0 normal, 1 upper case, 2 lower case titles.
    pub title_case: u8,
    /// 0 plain, 1 lines, 2 stripes.
    pub lists: u8,
    pub player_top: bool,
    pub library_right: bool,
    pub text_scale: f32,
    pub font_file: String,
    pub wallpaper: String,
    pub wallpaper_opacity: f32,
    /// See-through panels with a lit edge over a soft glow coloured by the current cover.
    pub glass: bool,
    pub glow: Color32,
    pub player_float: bool,
    /// Back, forward, Home and the main places live at the top of the library panel.
    pub nav_sidebar: bool,
}

const fn grey_c(v: u8) -> Color32 {
    Color32::from_rgb(v, v, v)
}

impl Default for Theme {
    /// Senthym's own look.
    fn default() -> Self {
        Theme {
            bg: grey_c(0x00),
            panel: grey_c(0x12),
            card: grey_c(0x1A),
            surface: grey_c(0x1E),
            popup: grey_c(0x28),
            raised: grey_c(0x2A),
            hover: grey_c(0x3A),
            dim: grey_c(0x6A),
            muted: grey_c(0xB3),
            text: Color32::WHITE,
            accent: Color32::from_rgb(0x89, 0xCF, 0xF0),
            play_bg: Color32::from_rgb(0x89, 0xCF, 0xF0),
            play_color: Color32::BLACK,
            panel_border: Color32::TRANSPARENT,
            panel_radius: 8.0,
            card_radius: 8.0,
            button_radius: 16.0,
            cover_radius: 6.0,
            gap: 8.0,
            row_height: 56.0,
            cover_size: 190.0,
            page_tint: 1.0,
            title_case: 0,
            lists: 0,
            player_top: false,
            library_right: false,
            text_scale: 1.0,
            font_file: String::new(),
            wallpaper: String::new(),
            wallpaper_opacity: 0.35,
            glass: false,
            glow: Color32::from_rgb(0x5a, 0x34, 0x4e),
            player_float: false,
            nav_sidebar: false,
        }
    }
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

fn luminance(c: Color32) -> f32 {
    let f = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
}

pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

fn on(c: Color32) -> Color32 {
    if contrast(c, Color32::BLACK) >= contrast(c, Color32::WHITE) { Color32::BLACK } else { Color32::WHITE }
}

pub fn parse_color(v: &str) -> Option<Color32> {
    let h = v.trim().trim_start_matches('#');
    if !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    match h.len() {
        3 => {
            let n = |i: usize| u8::from_str_radix(&h[i..i + 1], 16).ok().map(|v| v * 17);
            Some(Color32::from_rgb(n(0)?, n(1)?, n(2)?))
        }
        6 => Some(Color32::from_rgb(p(0)?, p(2)?, p(4)?)),
        8 => Some(Color32::from_rgba_unmultiplied(p(0)?, p(2)?, p(4)?, p(6)?)),
        _ => None,
    }
}

fn hex(c: Color32) -> String {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    if a == 255 { format!("#{r:02x}{g:02x}{b:02x}") } else { format!("#{r:02x}{g:02x}{b:02x}{a:02x}") }
}

const WORDS_CASE: [&str; 3] = ["normal", "upper", "lower"];
const WORDS_LISTS: [&str; 3] = ["plain", "lines", "stripes"];

impl Theme {
    /// From `--name: value` pairs. Colours a theme leaves out are derived from its panel and text.
    pub fn from_vars(vars: &[(String, String)]) -> Theme {
        let get = |k: &str| vars.iter().rev().find(|(n, _)| n == k).map(|(_, v)| v.trim().trim_matches('"'));
        let color = |k: &str| get(k).and_then(parse_color);
        let mut t = Theme::default();
        if vars.iter().any(|(k, _)| matches!(k.as_str(), "panel" | "text" | "bg-top" | "accent")) {
            let bg = color("bg-top").or_else(|| color("bg"));
            t.panel = color("panel").or(bg).unwrap_or(t.panel);
            t.text = color("text").unwrap_or_else(|| on(t.panel));
            if contrast(t.text, t.panel) < 3.0 {
                t.text = on(t.panel);
            }
            let step = |n: f32| mix(t.panel, t.text, n);
            let light = luminance(t.panel) > 0.4;
            t.bg = bg.unwrap_or_else(|| if light { step(0.07) } else { mix(t.panel, Color32::BLACK, 0.55) });
            let distinct = |c: Option<Color32>, d: Color32| c.filter(|c| *c != t.panel).unwrap_or(d);
            t.raised = distinct(color("raised"), step(0.11));
            t.hover = distinct(color("hover"), step(0.19));
            // A row or button must never hide the text on it.
            if contrast(t.text, t.hover) < 2.5 {
                t.hover = step(0.19);
            }
            if contrast(t.text, t.raised) < 2.5 {
                t.raised = step(0.11);
            }
            t.card = distinct(color("card"), mix(t.panel, t.raised, 0.35));
            if contrast(t.text, t.card) < 3.0 {
                t.card = step(0.05);
            }
            t.surface = mix(t.panel, t.raised, 0.5);
            t.popup = color("popup").filter(|c| contrast(t.text, *c) >= 3.0).unwrap_or(t.raised);
            t.muted = color("muted").filter(|c| contrast(*c, t.panel) >= 2.8).unwrap_or_else(|| step(0.72));
            t.dim = color("faint").unwrap_or_else(|| step(0.42));
            t.accent = color("accent").filter(|c| contrast(*c, t.panel) >= 1.6).unwrap_or(t.text);
            t.play_bg = color("play-bg").filter(|c| contrast(*c, t.panel) >= 1.4).unwrap_or(t.accent);
            t.play_color = color("play-color").filter(|c| contrast(*c, t.play_bg) >= 2.5).unwrap_or_else(|| on(t.play_bg));
        }
        t.panel_border = color("panel-border").unwrap_or(t.panel_border);
        let num = |k: &str, v: &mut f32, lo: f32, hi: f32| {
            if let Some(n) = get(k).and_then(|s| s.trim_end_matches("px").trim_end_matches('%').trim().parse::<f32>().ok()) {
                *v = n.clamp(lo, hi);
            }
        };
        num("panel-radius", &mut t.panel_radius, 0.0, 40.0);
        num("card-radius", &mut t.card_radius, 0.0, 30.0);
        num("button-radius", &mut t.button_radius, 0.0, 30.0);
        num("cover-radius", &mut t.cover_radius, 0.0, 40.0);
        num("gap", &mut t.gap, 4.0, 28.0);
        num("row-height", &mut t.row_height, 46.0, 68.0);
        num("cover-size", &mut t.cover_size, 120.0, 260.0);
        let mut tint = t.page_tint * 100.0;
        num("page-tint", &mut tint, 0.0, 100.0);
        t.page_tint = tint / 100.0;
        num("text-scale", &mut t.text_scale, 0.8, 1.5);
        num("wallpaper-opacity", &mut t.wallpaper_opacity, 0.05, 1.0);
        let word = |k: &str, words: &[&str; 3]| get(k).and_then(|v| words.iter().position(|w| *w == v)).unwrap_or(0) as u8;
        t.title_case = word("title-case", &WORDS_CASE);
        t.lists = word("lists", &WORDS_LISTS);
        t.player_top = get("player") == Some("top");
        t.player_float = get("player") == Some("floating");
        t.nav_sidebar = get("nav") == Some("sidebar");
        t.glass = get("glass") == Some("on");
        t.glow = color("glow").unwrap_or(t.glow);
        t.library_right = get("library") == Some("right");
        t.font_file = get("font-file").unwrap_or_default().to_string();
        t.wallpaper = get("wallpaper").unwrap_or_default().to_string();
        t
    }

    pub fn to_css(&self, name: &str) -> String {
        let name = name.replace("*/", "").replace(['\n', '\r'], " ");
        let mut s = format!("/*\n * @name {name}\n */\n\n:root {{\n");
        let mut put = |k: &str, v: String| s.push_str(&format!("  --{k}: {v};\n"));
        for (k, c) in [
            ("bg", self.bg), ("panel", self.panel), ("card", self.card), ("raised", self.raised), ("hover", self.hover),
            ("popup", self.popup), ("text", self.text), ("muted", self.muted), ("faint", self.dim), ("accent", self.accent),
            ("play-bg", self.play_bg), ("play-color", self.play_color), ("panel-border", self.panel_border),
        ] {
            put(k, hex(c));
        }
        for (k, v) in [
            ("panel-radius", self.panel_radius), ("card-radius", self.card_radius), ("button-radius", self.button_radius),
            ("cover-radius", self.cover_radius), ("gap", self.gap), ("row-height", self.row_height), ("cover-size", self.cover_size),
        ] {
            put(k, format!("{}px", v.round()));
        }
        put("page-tint", format!("{}%", (self.page_tint * 100.0).round()));
        put("text-scale", format!("{:.2}", self.text_scale));
        put("title-case", WORDS_CASE[self.title_case as usize % 3].into());
        put("lists", WORDS_LISTS[self.lists as usize % 3].into());
        put("player", if self.player_float { "floating" } else if self.player_top { "top" } else { "bottom" }.into());
        put("nav", if self.nav_sidebar { "sidebar" } else { "top" }.into());
        put("glass", if self.glass { "on" } else { "off" }.into());
        put("glow", hex(self.glow));
        put("library", if self.library_right { "right" } else { "left" }.into());
        if !self.font_file.is_empty() {
            put("font-file", format!("\"{}\"", self.font_file));
        }
        if !self.wallpaper.is_empty() {
            put("wallpaper", format!("\"{}\"", self.wallpaper));
            put("wallpaper-opacity", format!("{:.2}", self.wallpaper_opacity));
        }
        s.push_str("}\n");
        s
    }
}

#[derive(Clone)]
pub struct Entry {
    pub name: String,
    pub theme: Theme,
    /// The file of a theme of your own.
    pub file: Option<PathBuf>,
}

fn parse_css(text: &str) -> Option<(String, Theme)> {
    let name = text.lines().find_map(|l| l.split_once("@name ").map(|(_, n)| n.trim().to_string()))?;
    let body = text.split_once(":root")?.1.split_once('{')?.1.split_once('}')?.0;
    let vars: Vec<(String, String)> = body
        .split(';')
        .filter_map(|d| d.rsplit("*/").next()?.trim().strip_prefix("--")?.split_once(':'))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect();
    Some((name, Theme::from_vars(&vars)))
}

/// The built-in CSS themes, one block each. A Windows checkout ends its lines with CR LF.
fn parse_builtin_css(text: &str) -> Vec<(String, Theme)> {
    text.replace("\r\n", "\n").split("\n/* ---- */\n").filter_map(parse_css).collect()
}

/// INI colour files: `[scheme]` sections of `key = rrggbb`; other keys are theme variables.
fn parse_ini(family: &str, text: &str) -> Vec<(String, Theme)> {
    type Keys = Vec<(String, String)>;
    let mut common: Keys = Vec::new();
    let mut schemes: Vec<(String, Keys)> = Vec::new();
    for line in text.lines() {
        let line = line.split(';').next().unwrap_or("").trim();
        if let Some(n) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            schemes.push((n.trim().to_string(), Vec::new()));
        } else if let Some((k, v)) = line.split_once('=') {
            let kv = (k.trim().to_string(), v.trim().to_string());
            match schemes.last_mut() {
                Some(s) => s.1.push(kv),
                None => common.push(kv),
            }
        }
    }
    schemes
        .into_iter()
        .map(|(scheme, keys)| {
            let all: Keys = common.iter().cloned().chain(keys).collect();
            let get = |names: &[&str]| names.iter().find_map(|n| all.iter().find(|(k, _)| k == n).map(|(_, v)| v.clone()));
            let mut vars: Keys = all.clone();
            for (var, names) in [
                ("panel", &["main"][..]),
                ("bg", &["sidebar", "player"]),
                ("card", &["card"]),
                ("raised", &["main-elevated", "card"]),
                ("hover", &["selected-row", "highlight"]),
                ("text", &["text"]),
                ("muted", &["subtext"]),
                ("accent", &["accent", "button"]),
                ("play-bg", &["play-button", "button", "accent"]),
            ] {
                if let Some(v) = get(names) {
                    vars.push((var.to_string(), v));
                }
            }
            // A sidebar the same colour as the page would lose the panels' edges.
            if get(&["sidebar", "player"]) == get(&["main"]) {
                vars.retain(|(k, _)| k != "bg");
            }
            let name = if family.is_empty() { scheme } else { format!("{family} · {scheme}") };
            (name, Theme::from_vars(&vars))
        })
        .collect()
}

const BUILTIN_CSS: &str = include_str!("../assets/themes/senthym.css");
const BUILTIN_INI: &[(&str, &str)] = &include!("../assets/themes/list.rs");

fn builtins() -> &'static Vec<Entry> {
    static LIST: OnceLock<Vec<Entry>> = OnceLock::new();
    LIST.get_or_init(|| {
        let mut list = vec![Entry { name: DEFAULT_NAME.into(), theme: Theme::default(), file: None }];
        list.extend(parse_builtin_css(BUILTIN_CSS).into_iter().map(|(name, theme)| Entry { name, theme, file: None }));
        for (family, text) in BUILTIN_INI {
            list.extend(parse_ini(family, text).into_iter().map(|(name, theme)| Entry { name, theme, file: None }));
        }
        list
    })
}

pub const DEFAULT_NAME: &str = "Senthym";

pub fn folder() -> PathBuf {
    let d = crate::store::data_dir().join("themes");
    let _ = std::fs::create_dir_all(&d);
    // The built-in themes' licence notices travel with the program.
    let notices = d.join("LICENSES.txt");
    if !notices.exists() {
        let _ = std::fs::write(notices, include_str!("../assets/themes/LICENSES.txt"));
    }
    d
}

fn read_file(path: &std::path::Path) -> Vec<(String, Theme)> {
    if std::fs::metadata(path).map_or(true, |m| m.len() > 512 * 1024) {
        return Vec::new();
    }
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("theme").to_string();
    match path.extension().and_then(|e| e.to_str()) {
        Some("css") => parse_css(&text).or_else(|| parse_css(&format!("@name {stem}\n{text}"))).into_iter().collect(),
        Some("ini") => parse_ini(&stem, &text),
        _ => Vec::new(),
    }
}

/// Built-in themes followed by your own.
pub fn all() -> Vec<Entry> {
    let mut list = builtins().clone();
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder()).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    files.sort();
    for f in files {
        for (name, theme) in read_file(&f) {
            if !list.iter().any(|e| e.name == name) {
                list.push(Entry { name, theme, file: Some(f.clone()) });
            }
        }
    }
    list
}

/// Copies a background picture into the themes folder, after checking that it can be shown.
pub fn keep_background(path: &std::path::Path) -> Result<PathBuf, String> {
    image::ImageReader::open(path).and_then(|r| r.with_guessed_format()).map_err(|e| e.to_string())?.into_dimensions().map_err(|e| e.to_string())?;
    let dir = folder().join("backgrounds");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let copy = dir.join(path.file_name().ok_or("no file name")?);
    if copy != path {
        std::fs::copy(path, &copy).map_err(|e| e.to_string())?;
    }
    Ok(copy)
}

/// Copies a theme file into the themes folder and returns the name of its first theme.
pub fn import(path: &std::path::Path) -> Option<String> {
    let name = read_file(path).into_iter().next()?.0;
    std::fs::copy(path, folder().join(path.file_name()?)).ok()?;
    Some(name)
}

/// Saves a theme of your own. A built-in name is never reused.
pub fn save(name: &str, theme: &Theme) -> std::io::Result<String> {
    let mut name = name.trim().to_string();
    if builtins().iter().any(|e| e.name == name) {
        name.push_str(" 2");
    }
    let safe: String = name.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '_' }).take(60).collect();
    std::fs::write(folder().join(format!("{safe}.css")), theme.to_css(&name))?;
    Ok(name)
}

static CURRENT: RwLock<Option<Theme>> = RwLock::new(None);
static DIRTY: AtomicBool = AtomicBool::new(false);

pub fn set(theme: Theme) {
    let mut cur = CURRENT.write().unwrap_or_else(|e| e.into_inner());
    if cur.as_ref() != Some(&theme) {
        *cur = Some(theme);
        DIRTY.store(true, Ordering::Relaxed);
    }
}

/// The theme of this name, or Senthym's own when it no longer exists.
pub fn select(name: &str) {
    set(all().into_iter().find(|e| e.name == name).map(|e| e.theme).unwrap_or_default());
}

/// True once after the theme changed: the style has to be set up again.
pub fn take_dirty() -> bool {
    DIRTY.swap(false, Ordering::Relaxed)
}

fn with<T>(f: impl FnOnce(&Theme) -> T) -> T {
    static DEFAULT: OnceLock<Theme> = OnceLock::new();
    let cur = CURRENT.read().unwrap_or_else(|e| e.into_inner());
    f(cur.as_ref().unwrap_or_else(|| DEFAULT.get_or_init(Theme::default)))
}

pub fn get() -> Theme {
    with(Theme::clone)
}

/// Lets a wallpaper show through the large surfaces.
fn see_through(t: &Theme, c: Color32) -> Color32 {
    if t.wallpaper.is_empty() {
        return c;
    }
    let a = ((1.0 - t.wallpaper_opacity) * 255.0).max(40.0) as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

pub fn bg() -> Color32 {
    with(|t| if t.glass { Color32::TRANSPARENT } else { see_through(t, t.bg) })
}
pub fn panel() -> Color32 {
    with(|t| if t.glass { Color32::from_rgba_unmultiplied(t.panel.r(), t.panel.g(), t.panel.b(), 150) } else { see_through(t, t.panel) })
}
pub fn glass() -> bool {
    with(|t| t.glass)
}
pub fn nav_sidebar() -> bool {
    with(|t| t.nav_sidebar)
}

macro_rules! fields {
    ($($name:ident: $ty:ty),*) => { $(pub fn $name() -> $ty { with(|t| t.$name) })* };
}
fields!(card: Color32, raised: Color32, muted: Color32, dim: Color32, text: Color32, accent: Color32, play_bg: Color32,
    play_color: Color32, panel_radius: f32, card_radius: f32, button_radius: f32, gap: f32, row_height: f32,
    cover_size: f32, page_tint: f32, lists: u8);

/// Where a panel is: where the person dragged it, else where the theme puts it.
pub fn place(panel: &str) -> Place {
    let layout = crate::layout::get();
    if let Some(p) = layout.moved(panel) {
        return p.clone();
    }
    let dock = with(|t| match panel {
        "library" if t.library_right => Dock::Right,
        "library" => Dock::Left,
        "now" if t.library_right => Dock::Left,
        "now" => Dock::Right,
        "bar" => Dock::Top,
        _ if t.player_float => Dock::Float,
        _ if t.player_top => Dock::Top,
        _ => Dock::Bottom,
    });
    Place { panel: panel.to_string(), dock, x: 0.0, y: 0.0 }
}

/// The order the panels take their edges in (the first is outermost).
pub fn panel_order() -> Vec<&'static str> {
    let layout = crate::layout::get();
    if !layout.panel_order.is_empty() {
        let mut order = crate::layout::order(&layout.panel_order, &crate::layout::PANELS);
        // The top bar holds the window buttons, so no side panel may take the corner from it
        // (except the navigating library, which makes room for them itself on its own side).
        order.retain(|p| *p != "bar");
        let tall_left = nav_sidebar() && place("library").dock == Dock::Left;
        order.insert(usize::from(tall_left && order.first() == Some(&"library")), "bar");
        return order;
    }
    let mut order = if with(|t| t.player_top) { vec!["bar", "player"] } else { vec!["player", "bar"] };
    order.extend(["library", "now"]);
    // With the navigation in the library panel, that panel runs the full height.
    if nav_sidebar() {
        order.retain(|p| *p != "library");
        order.insert(0, "library");
    }
    order
}
pub fn player_float() -> bool {
    place("player").dock == Dock::Float
}

/// Text on an accent-coloured button.
pub fn on_accent() -> Color32 {
    with(|t| on(t.accent))
}

/// Text on a text-coloured fill (selected pill, light play button).
pub fn on_text() -> Color32 {
    with(|t| on(t.text))
}

/// Senthym's grey of level `v` in the current theme's colours (the same grey in the default theme).
pub fn grey(v: u8) -> Color32 {
    with(|t| {
        let stops = [
            (0x00, t.bg), (0x12, t.panel), (0x1A, t.card), (0x1E, t.surface), (0x28, t.popup), (0x2A, t.raised),
            (0x3A, t.hover), (0x6A, t.dim), (0xB3, t.muted), (0xFF, t.text),
        ];
        let i = stops.iter().position(|(s, _)| *s >= v).unwrap_or(stops.len() - 1);
        if i == 0 || stops[i].0 == v {
            return stops[i].1;
        }
        let ((a, ca), (b, cb)) = (stops[i - 1], stops[i]);
        mix(ca, cb, (v - a) as f32 / (b - a) as f32)
    })
}

/// A faint wash of the text colour, for hover and selection highlights.
pub fn overlay(alpha: u8) -> Color32 {
    with(|t| Color32::from_rgba_unmultiplied(t.text.r(), t.text.g(), t.text.b(), alpha))
}

/// A quiet wash for surfaces under glass, where `overlay` would glare.
pub fn veil(alpha: u8) -> Color32 {
    let f = |v: u8| (v as u16 * alpha as u16 / 255) as u8;
    with(|t| Color32::from_rgba_premultiplied(f(t.text.r()), f(t.text.g()), f(t.text.b()), alpha))
}

/// A cover's corner radius, scaled by the theme; circles stay circles.
pub fn cover_rounding(base: f32) -> f32 {
    if base >= 20.0 { base } else { with(|t| base * t.cover_radius / 6.0) }
}

pub fn title(s: &str) -> String {
    match with(|t| t.title_case) {
        1 => s.to_uppercase(),
        2 => s.to_lowercase(),
        _ => s.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_theme_is_readable() {
        let list = builtins();
        assert!(list.len() > 100, "{}", list.len());
        for e in list {
            let t = &e.theme;
            assert!(contrast(t.text, t.panel) >= 3.0, "{}: text", e.name);
            assert!(contrast(t.play_color, t.play_bg) >= 2.5, "{}: play", e.name);
            assert!(contrast(t.text, t.hover) >= 2.0, "{}: hover", e.name);
        }
        let mut names: Vec<&str> = list.iter().map(|e| e.name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), list.len());
    }

    #[test]
    fn a_saved_theme_reads_back() {
        let t = Theme { player_top: true, title_case: 1, gap: 14.0, ..Theme::default() };
        let (name, back) = parse_css(&t.to_css("Mine")).unwrap();
        assert_eq!(name, "Mine");
        assert_eq!((back.panel, back.accent, back.player_top, back.title_case, back.gap), (t.panel, t.accent, true, 1, 14.0));
    }

    #[test]
    fn the_default_greys_are_unchanged() {
        for v in [0x00, 0x12, 0x1A, 0x1E, 0x1F, 0x24, 0x28, 0x2A, 0x34, 0x3A, 0x55, 0xC8, 0xF0] {
            let c = grey(v);
            assert!((c.r() as i32 - v as i32).abs() <= 1 && c.r() == c.g() && c.g() == c.b(), "{v:x} {c:?}");
        }
    }

    #[test]
    fn the_default_highlights_are_unchanged() {
        for a in [8, 12, 14, 16, 20, 22, 26, 40, 80] {
            assert_eq!(overlay(a), Color32::from_white_alpha(a));
        }
    }

    #[test]
    fn themes_survive_windows_line_endings() {
        let unix = BUILTIN_CSS.replace("\r\n", "\n");
        let windows = unix.replace('\n', "\r\n");
        assert!(parse_builtin_css(&unix).len() > 20);
        assert_eq!(parse_builtin_css(&windows).len(), parse_builtin_css(&unix).len());
        assert_eq!(parse_ini("", "[A]\r\nmain = 101010\r\ntext = ffffff\r\n").len(), 1);
    }

    #[test]
    fn colours_parse() {
        assert_eq!(parse_color("#fff"), Some(Color32::WHITE));
        assert_eq!(parse_color("121212"), Some(Color32::from_rgb(0x12, 0x12, 0x12)));
        assert_eq!(parse_color("nope"), None);
        assert_eq!(parse_color("é12"), None);
    }
}
