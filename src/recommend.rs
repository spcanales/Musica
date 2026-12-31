//! Hybrid playlist discovery. All listening events, factors and preferences stay local.
mod als;

use crate::fallback::first_artist;
use crate::model::{Source, Track};
use crate::spotify::normalized;
use crate::store::{Store, UserPlaylist};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug)]
pub struct Pick {
    pub track: Track,
    pub reason: String,
}

pub struct Related {
    pub seed: Track,
    pub tracks: Vec<Track>,
    pub confirmed: bool,
}

impl Related {
    // A valid video ID can still lead to a generic chart. Require a second
    // recording by the seed artist or on the same album before trusting that
    // station on its own. Always exclude the resolved recording, even when
    // the seed was originally saved on another service.
    pub fn from_radio(seed: Track, video: &str, mut tracks: Vec<Track>) -> Self {
        let anchor = tracks.iter().find(|t| t.video_id() == Some(video));
        let confirmed = anchor.is_some_and(|a| {
            let artist = first_artist(&a.artist);
            tracks.iter().any(|t| {
                t.source != a.source
                    && ((a.artist_id.is_some() && a.artist_id == t.artist_id)
                        || (a.album_id.is_some() && a.album_id == t.album_id)
                        || (!artist.is_empty() && first_artist(&t.artist) == artist))
            })
        });
        tracks.retain(|t| t.video_id() != Some(video) && t.source != seed.source);
        Self {
            seed,
            tracks,
            confirmed,
        }
    }
}

// Use the recording, not the provider, as the column in the interaction matrix.
fn identity(t: &Track) -> String {
    let (artist, title) = t
        .title
        .split_once(" - ")
        .filter(|_| matches!(t.source, Source::Url(_)))
        .unwrap_or((&t.artist, &t.title));
    let artist = first_artist(artist);
    let mut title = normalized(title);
    for suffix in [
        " official audio",
        " official video",
        " official music video",
        " lyrics",
    ] {
        if let Some(short) = title.strip_suffix(suffix) {
            title = short.to_owned();
        }
    }
    if artist.is_empty() || title.is_empty() {
        t.key()
    } else {
        format!("{artist}\t{title}")
    }
}

// Use explicit genre metadata, not words guessed from a song title. Keep both
// the subgenre and its family so deep house and tech house have some overlap.
fn styles(t: &Track) -> Vec<String> {
    let mut out = Vec::new();
    for genre in t
        .genre
        .as_deref()
        .unwrap_or("")
        .split([';', ',', '/'])
        .take(5)
    {
        let mut g = normalized(genre);
        if g.is_empty() || matches!(g.as_str(), "unknown" | "other" | "music" | "soundcloud") {
            continue;
        }
        if g == "hiphop" {
            g = "hip hop".into();
        }
        for family in [
            "house", "techno", "trance", "rock", "metal", "jazz", "pop", "folk", "punk", "hip hop",
            "reggae",
        ] {
            if g.strip_suffix(family)
                .is_some_and(|stem| stem.ends_with(' '))
            {
                out.push(family.into());
            }
        }
        out.push(g);
    }
    out
}

#[derive(Default)]
struct Evidence {
    ids: HashMap<String, usize>,
    rows: Vec<als::Row>,
}

impl Evidence {
    fn add(&mut self, events: impl Iterator<Item = (String, f64)>) {
        let mut weights = HashMap::new();
        for (key, w) in events {
            let n = self.ids.len();
            let id = *self.ids.entry(key).or_insert(n);
            *weights.entry(id).or_insert(0.) += w;
        }
        let mut row: Vec<_> = weights.into_iter().collect();
        row.sort_unstable_by_key(|p| p.0);
        self.rows.push(row);
    }

    // Two sparse views of the same feedback. Artist overlap still matters
    // when no recording appears twice (common with new playlists).
    fn group_artists(&self) -> Evidence {
        let mut names = vec![None; self.ids.len()];
        for (key, &id) in &self.ids {
            names[id] = key.split_once('\t').map(|(artist, _)| artist);
        }
        let mut artists = Evidence::default();
        for row in &self.rows {
            artists.add(
                row.iter()
                    .filter_map(|&(i, w)| names[i].map(|name| (name.to_owned(), w))),
            );
        }
        artists
    }

    fn fit(self) -> HashMap<String, f64> {
        // Require a real shared context before trusting a tiny model's scores.
        let seed_ids: HashSet<_> = self.rows[0].iter().map(|p| p.0).collect();
        let mut linked = HashSet::new();
        for row in &self.rows[1..] {
            if row.iter().any(|p| seed_ids.contains(&p.0)) {
                linked.extend(row.iter().map(|p| p.0).filter(|id| !seed_ids.contains(id)));
            }
        }
        if linked.is_empty() {
            return HashMap::new();
        }
        let scores = als::scores(&self.rows, self.ids.len());
        self.ids
            .into_iter()
            .filter(|(_, i)| linked.contains(i))
            .map(|(key, i)| (key, scores[i]))
            .collect()
    }
}

#[derive(Default)]
pub struct Profile {
    seeds: Vec<Track>,
    excluded: HashSet<String>,
    artists: HashMap<String, usize>,
    styles: HashSet<String>,
    by_artist: HashMap<String, HashSet<String>>,
    liked: HashSet<String>,
    predictions: HashMap<String, f64>,
    listens: HashMap<String, f64>,
    artist_scores: HashMap<String, f64>,
}

impl Profile {
    pub fn learn(s: &Store, p: &UserPlaylist) -> Self {
        let mut profile = Self::default();
        let mut events = Evidence::default();
        for t in &p.tracks {
            profile.excluded.insert(t.key());
            profile.excluded.insert(identity(t));
            if s.is_blocked(t) || s.is_hidden(&p.id, &t.key()) {
                continue;
            }
            profile.seeds.push(t.clone());
            let artist = first_artist(&t.artist);
            if !artist.is_empty() {
                *profile.artists.entry(artist).or_default() += 1;
            }
            profile.styles.extend(styles(t));
        }
        if profile.seeds.is_empty() {
            return profile;
        }
        for t in s
            .local_tracks
            .iter()
            .chain(s.playlists.iter().flat_map(|list| &list.tracks))
            .filter(|t| t.genre.as_ref().is_some_and(|g| !g.is_empty()))
        {
            let a = first_artist(&t.artist);
            if a.is_empty() {
                continue;
            }
            let tags = styles(t);
            if profile.artists.contains_key(&a) {
                // A playlist saved before genre support can still match the local copy.
                if profile.excluded.contains(&t.key()) {
                    profile.styles.extend(tags.iter().cloned());
                }
            }
            profile.by_artist.entry(a).or_default().extend(tags);
        }
        if profile.styles.is_empty() {
            for a in profile.artists.keys() {
                if let Some(tags) = profile.by_artist.get(a) {
                    profile.styles.extend(tags.iter().cloned());
                }
            }
        }
        profile.liked = s
            .liked
            .iter()
            .chain(&s.gl_liked)
            .chain(&s.sp_liked)
            .map(identity)
            .collect();
        // History records starts. A jump after a few seconds carries little
        // evidence. A break of 30 min starts another listening context.
        let mut sessions = Vec::new();
        let mut session = Vec::new();
        let mut newer: Option<i64> = None;
        for h in &s.history {
            let gap = newer.map(|ts| ts.saturating_sub(h.ts));
            newer = Some(h.ts);
            if session.len() >= 24 || gap.is_some_and(|d| !(0..1_800_000).contains(&d)) {
                sessions.push(std::mem::take(&mut session));
            }
            if s.is_blocked(&h.track)
                || gap.is_some_and(|d| (0..8000).contains(&d) && h.track.duration_ms > 12000)
            {
                continue;
            }
            let key = identity(&h.track);
            let value = if gap.is_some_and(|d| (30_000..1_800_000).contains(&d)) {
                1.
            } else {
                0.45
            };
            *profile.listens.entry(key.clone()).or_default() += value;
            session.push((key, value));
        }
        sessions.push(session);
        let membership = |t: &Track| {
            let k = identity(t);
            let w = 2.
                + if profile.liked.contains(&k) { 1.5 } else { 0. }
                + profile.listens.get(&k).copied().unwrap_or_default().min(5.);
            (k, w)
        };
        events.add(profile.seeds.iter().map(membership));
        for other in s
            .playlists
            .iter()
            .filter(|o| o.id != p.id && o.tracks.len() > 1)
        {
            events.add(
                other
                    .tracks
                    .iter()
                    .filter(|t| !s.is_blocked(t) && !s.is_hidden(&other.id, &t.key()))
                    .map(membership),
            );
        }
        for row in sessions.into_iter().filter(|r| r.len() > 1) {
            events.add(row.into_iter());
        }
        profile.artist_scores = events.group_artists().fit();
        profile.predictions = events.fit();
        profile
    }

    /// Choose representative artists, not just the last song in the list.
    /// Private files and servers are only matched against a public catalogue on request.
    pub fn seeds(&self, include_local: bool) -> Vec<Track> {
        let mut seen = HashSet::new();
        let mut candidates: Vec<_> = self
            .seeds
            .iter()
            .filter(|t| match &t.source {
                Source::YouTube(_) | Source::Spotify(_) | Source::Deezer(_) => true,
                Source::Url(url) => crate::providers::is_soundcloud(url),
                Source::Subsonic(_) | Source::Local(_) => {
                    include_local && !t.artist.trim().is_empty()
                }
            })
            .collect();
        candidates.sort_by_cached_key(|t| {
            std::cmp::Reverse(
                self.artists
                    .get(&first_artist(&t.artist))
                    .copied()
                    .unwrap_or(0),
            )
        });
        candidates
            .into_iter()
            .filter(|t| seen.insert(first_artist(&t.artist)))
            .take(3)
            .cloned()
            .collect()
    }

    pub fn rank(&self, s: &Store, pid: &str, related: &[std::sync::Arc<Related>]) -> Vec<Pick> {
        if self.seeds.is_empty() {
            return vec![];
        }
        let mut neighbors = HashMap::new();
        for list in related {
            if !list.confirmed {
                // These songs are still in the candidate pool, but need an
                // independent artist, style, listening or other station match.
                continue;
            }
            let mut seen = HashSet::new();
            for (n, t) in list.tracks.iter().enumerate() {
                let id = identity(t);
                if !seen.insert(id.clone()) {
                    continue;
                }
                let hit = neighbors
                    .entry(id)
                    .or_insert((0., list.seed.artist.as_str()));
                hit.0 += 1. / (1. + 0.045 * n as f64);
            }
        }
        let catalog = s
            .local_tracks
            .iter()
            .chain(s.downloads.iter().map(|d| &d.track))
            .chain(s.playlists.iter().flat_map(|o| &o.tracks))
            .chain(&s.liked)
            .chain(&s.sp_liked)
            .chain(&s.gl_liked)
            .chain(s.history.iter().map(|h| &h.track))
            .chain(related.iter().flat_map(|r| &r.tracks));
        let mut sources = HashSet::new();
        let mut seen = HashSet::new();
        let mut pool = Vec::new();
        for t in catalog {
            if t.title.trim().is_empty() || s.is_blocked(t) {
                continue;
            }
            let key = t.key();
            if self.excluded.contains(&key) || s.is_hidden(pid, &key) {
                continue;
            }
            let id = identity(t);
            if self.excluded.contains(&id) || seen.contains(&id) || sources.contains(&key) {
                continue;
            }
            let artist = first_artist(&t.artist);
            let count = self.artists.get(&artist).copied().unwrap_or(0);
            let same_artist = count > 0;
            let tags = styles(t);
            let style = tags.iter().find(|g| self.styles.contains(*g));
            let inferred = tags.is_empty()
                && self
                    .by_artist
                    .get(&artist)
                    .is_some_and(|gs| !gs.is_disjoint(&self.styles));
            let prediction = self.predictions.get(&id).copied().unwrap_or_default();
            let artist_score = self.artist_scores.get(&artist);
            let linked = self.predictions.contains_key(&id) || artist_score.is_some();
            let (radio, anchor) = neighbors.get(&id).copied().unwrap_or_default();
            if !same_artist && style.is_none() && !inferred && radio == 0. && !linked {
                continue;
            }
            if let Source::Local(path) = &t.source {
                if !std::path::Path::new(path).is_file() {
                    continue;
                }
            }
            let mut score = if linked { 0.22 } else { 0. };
            score +=
                1.8 * prediction + artist_score.copied().unwrap_or_default() + 0.68 * radio.min(2.);
            if same_artist {
                score += 0.52 + 0.1 * (count.min(4) as f64);
            }
            if style.is_some() {
                score += 0.7;
            } else if inferred {
                score += 0.32;
            }
            if self.liked.contains(&id) {
                score += 0.18;
            }
            score += 0.055
                * self
                    .listens
                    .get(&id)
                    .copied()
                    .unwrap_or_default()
                    .ln_1p()
                    .min(3.);
            let reason = if let Some(tag) = style {
                format!("Estilo · {tag}")
            } else if same_artist {
                "Artista de la lista".into()
            } else if linked {
                "Suelen sonar juntas".into()
            } else if !anchor.is_empty() {
                format!("Por {anchor}")
            } else {
                "Estilo afín".into()
            };
            seen.insert(id);
            sources.insert(key);
            pool.push((
                score,
                artist,
                Pick {
                    track: t.clone(),
                    reason,
                },
            ));
        }
        // A second track by the same artist is allowed, but loses to a
        // comparably relevant new artist. Keep a few pages for instant rotation.

        let mut picks = vec![];
        let mut counts = HashMap::<String, usize>::new();
        while picks.len() < 30 && !pool.is_empty() {
            let priority = |item: &(f64, String, Pick)| {
                item.0 / (1. + counts.get(&item.1).copied().unwrap_or(0) as f64)
            };
            let i = pool
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| priority(a).total_cmp(&priority(b)))
                .unwrap()
                .0;
            let (_, artist, pick) = pool.swap_remove(i);
            *counts.entry(artist).or_default() += 1;
            picks.push(pick);
        }
        picks
    }
}

#[cfg(test)]
mod tests;
