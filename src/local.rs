//! Importing music files from this computer (the original's `LocalImport`).

use crate::model::{Source, Track};
use std::path::Path;

pub const EXTENSIONS: [&str; 10] = [
    "mp3", "flac", "wav", "m4a", "aac", "ogg", "opus", "aif", "aiff", "wma",
];

pub fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Read one file's tags into a track (falls back to the file name).
pub fn read_track(path: &Path) -> Track {
    use lofty::file::{AudioFile, TaggedFileExt};
    use lofty::tag::Accessor;
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown")
        .to_string();
    let mut t = Track {
        source: Source::Local(path.to_string_lossy().into_owned()),
        title: stem.clone(),
        artist: String::new(),
        artist_id: None,
        album: String::new(),
        album_id: None,
        genre: Some(String::new()),
        duration_ms: 0,
        thumb: None,
    };
    if let Ok(f) = lofty::read_from_path(path) {
        t.duration_ms = f.properties().duration().as_millis() as u64;
        if let Some(tag) = f.primary_tag().or_else(|| f.first_tag()) {
            if let Some(v) = tag.title() {
                if !v.trim().is_empty() {
                    t.title = v.to_string();
                }
            }
            if let Some(v) = tag.artist() {
                t.artist = v.to_string();
            }
            t.genre = Some(tag.genre().unwrap_or_default().into_owned());
            if let Some(v) = tag.album() {
                t.album = v.to_string();
            }
        }
    }
    if t.artist.is_empty() {
        if let Some((a, title)) = stem.split_once(" - ") {
            t.artist = a.trim().to_string();
            if t.title == stem {
                t.title = title.trim().to_string();
            }
        }
    }
    t
}

/// Backfill libraries imported before genre support. An empty string means
/// "already checked", while None means we have never read this tag.
pub fn genres(paths: Vec<String>) -> HashMap<String,String> {
    use lofty::{config::ParseOptions, file::TaggedFileExt, probe::Probe, tag::Accessor};
    let options = ParseOptions::new().read_properties(false).read_cover_art(false);
    let mut tags = HashMap::new();
    for path in paths {
        if !Path::new(&path).is_file() { continue; }
        if let Ok(file) = Probe::open(&path).and_then(|p| p.options(options).read()) {
            let genre = file.primary_tag().or_else(|| file.first_tag())
                .and_then(|tag| tag.genre()).unwrap_or_default().into_owned();
            tags.insert(path, genre);
        }
    }
    tags
}

/// Embedded cover art of a file, if it has one.
pub fn cover_bytes(path: &str) -> Option<Vec<u8>> {
    use lofty::file::TaggedFileExt;
    let f = lofty::read_from_path(path).ok()?;
    let tag = f.primary_tag().or_else(|| f.first_tag())?;
    tag.pictures().first().map(|p| p.data().to_vec())
}

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Default)]
pub struct Scan {
    pub tracks: Vec<Track>,
    pub errors: usize,
    pub limited: bool,
}

/// One worker for a whole drop. Never follow nested symlinks or read tags twice.
pub fn scan(mut pending: Vec<PathBuf>, mut seen: HashSet<PathBuf>) -> Scan {
    let mut result = Scan::default();
    let mut dirs = HashSet::new();
    while let Some(path) = pending.pop() {
        let Ok(path) = path.canonicalize() else {
            result.errors += 1;
            continue;
        };
        if path.is_dir() {
            if !dirs.insert(path.clone()) {
                continue;
            }
            let Ok(entries) = path.read_dir() else {
                result.errors += 1;
                continue;
            };
            for entry in entries {
                let Ok(entry) = entry else {
                    result.errors += 1;
                    continue;
                };
                if entry.file_name().to_string_lossy().starts_with('.') {
                    continue;
                }
                match entry.file_type() {
                    Ok(k) if k.is_dir() || (k.is_file() && is_audio(&entry.path())) => {
                        pending.push(entry.path())
                    }
                    Err(_) => result.errors += 1,
                    _ => {}
                }
            }
        } else if is_audio(&path)
            && path.is_file()
            && path.to_str().is_some()
            && seen.insert(path.clone())
        {
            if result.tracks.len() == 20_000 {
                result.limited = true;
                break;
            }
            result.tracks.push(read_track(&path));
        }
    }
    result
        .tracks
        .sort_by_cached_key(|t| (t.artist.to_lowercase(), t.album.clone(), t.title.clone()));
    result
}

fn fold(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .filter_map(|c| {
            Some(match c {
                '\u{300}'..='\u{36f}' => return None,
                'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
                'é' | 'è' | 'ë' | 'ê' => 'e',
                'í' | 'ì' | 'ï' | 'î' => 'i',
                'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
                'ú' | 'ù' | 'ü' | 'û' => 'u',
                'ñ' => 'n',
                'ç' => 'c',
                other => other,
            })
        })
        .collect()
}

pub struct View {
    pub tracks: Vec<Track>,
    pub groups: Vec<(String, String, Vec<usize>)>,
    pub duration: u64,
}

#[derive(Default)]
pub struct Index {
    search: Vec<String>,
    last: Option<(String, usize, Arc<View>)>,
}

impl Index {
    pub fn view(&mut self, all: &[Track], query: &str, tab: usize) -> Arc<View> {
        if self.search.len() != all.len() {
            self.search = all
                .iter()
                .map(|t| fold(&format!("{} {} {}", t.title, t.artist, t.album)))
                .collect();
            self.last = None;
        }
        if let Some((q, t, v)) = &self.last {
            if q == query && *t == tab {
                return Arc::clone(v);
            }
        }
        let normalized = fold(query);
        let words: Vec<_> = normalized.split_whitespace().collect();
        let mut view = View {
            tracks: vec![],
            groups: vec![],
            duration: 0,
        };
        let mut map = HashMap::new();
        for (track, text) in all.iter().zip(&self.search) {
            if !words.iter().all(|word| text.contains(word)) {
                continue;
            }
            if tab != 0 {
                let name = if tab == 1 {
                    &track.album
                } else {
                    &track.artist
                };
                let artist = if tab == 1 { track.artist.as_str() } else { "" };
                let index = *map.entry((name, artist)).or_insert_with(|| {
                    view.groups.push((name.clone(), artist.to_owned(), vec![]));
                    view.groups.len() - 1
                });
                view.groups[index].2.push(view.tracks.len());
            }
            view.duration += track.duration_ms;
            view.tracks.push(track.clone());
        }
        view.groups.sort_by_cached_key(|g| fold(&g.0));
        let view = Arc::new(view);
        self.last = Some((query.into(), tab, view.clone()));
        view
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_and_group() {
        let mut t = read_track(Path::new("Volver.mp3"));
        t.album = "Días".into();
        t.artist = "Nun\u{303}ez".into();
        let mut other = t.clone();
        other.artist = "Otro".into();
        let all = [t, other];
        let mut index = Index::default();
        let a = index.view(&all, "DÍAS nez vol", 1);
        assert_eq!(a.tracks.len(), 1);
        assert!(Arc::ptr_eq(&a, &index.view(&all, "DÍAS nez vol", 1)));
        assert_eq!(index.view(&all, "", 1).groups.len(), 2);
        assert_eq!(index.view(&all[..1], "", 1).tracks.len(), 1);
    }
    #[cfg(unix)]
    #[test]
    fn no_cycles_or_duplicates() {
        let dir = std::env::temp_dir().join(format!("air-scan-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        std::os::unix::fs::symlink(&dir, dir.join("loop")).unwrap();
        let file = dir.join("Audio.WAV");
        std::fs::write(&file, []).unwrap();
        std::fs::write(dir.join(".hidden.mp3"), []).unwrap();
        let result = scan(vec![dir.clone(), file.clone(), dir.clone()], HashSet::new());
        assert_eq!(result.tracks.len(), 1);
        assert!(scan(
            vec![dir.clone()],
            HashSet::from([file.canonicalize().unwrap()])
        )
        .tracks
        .is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
