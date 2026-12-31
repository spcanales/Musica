use super::*;
use crate::store::HistoryEntry;

fn song(title: &str, artist: &str, genre: &str) -> Track {
    Track {
        source: Source::YouTube(title.into()),
        title: title.into(),
        artist: artist.into(),
        artist_id: None,
        album: String::new(),
        album_id: None,
        genre: (!genre.is_empty()).then(|| genre.into()),
        duration_ms: 180000,
        thumb: None,
    }
}
fn list(id: &str, tracks: Vec<Track>) -> UserPlaylist {
    UserPlaylist {
        id: id.into(),
        name: id.into(),
        tracks,
        created: 0,
        cover: None,
        description: String::new(),
    }
}

#[test]
fn no_exposure_of_private_metadata_without_opt_in() {
    let mut a = song("Seed", "Band", "Rock");
    a.source = Source::Local("/private/path".into());
    let mut b = song("Seed 2", "Duo", "Pop");
    b.source = Source::Subsonic("server".into());
    let p = list("own", vec![a, b]);
    let model = Profile::learn(&Store::default(), &p);
    assert!(model.seeds(false).is_empty());
    assert_eq!(model.seeds(true).len(), 2);
}

#[test]
fn suppress_duplicates_hidden_and_blocked_across_sources() {
    let mut s = Store::default();
    let a = song("First", "Band", "Rock");
    let p = list("own", vec![a.clone()]);
    let mut duplicate = song("First (Official Audio)", "Band", "Rock");
    duplicate.source = Source::Spotify("other".into());
    let hidden = song("Hidden", "Band", "Rock");
    s.set_hidden("own", &hidden.key(), true);
    s.blocked_artists.push("name:other".into());
    let ok = song("Next", "New", "Rock");
    s.liked = vec![
        a.clone(),
        duplicate,
        hidden,
        song("Blocked", "Other", "Rock"),
        ok.clone(),
    ];
    let rows = vec![std::sync::Arc::new(Related {
        seed: a,
        tracks: vec![ok],
        confirmed: true,
    })];
    let picks = Profile::learn(&s, &p).rank(&s, "own", &rows);
    assert_eq!(picks.len(), 1);
    assert_eq!(picks[0].track.title, "Next");
}

#[test]
fn cold_start_uses_artist_genre_and_related_metadata() {
    let mut s = Store::default();
    let seed = song("A", "Artist", "Deep House");
    let p = list("p", vec![seed.clone()]);
    s.liked = vec![
        song("B", "DJ", "Tech House"),
        song("C", "Artist", ""),
        song("D", "Other", "Metal"),
    ];
    let profile = Profile::learn(&s, &p);
    let mut out = profile
        .rank(&s, "p", &[])
        .into_iter()
        .map(|p| p.track.title)
        .collect::<Vec<_>>();
    out.sort();
    assert_eq!(out, ["B", "C"]);
    let rows = [std::sync::Arc::new(Related {
        seed,
        tracks: vec![song("E", "New", "")],
        confirmed: true,
    })];
    assert!(profile
        .rank(&s, "p", &rows)
        .iter()
        .any(|p| p.track.title == "E"));
    assert!(Profile::learn(&s, &list("empty", vec![]))
        .rank(&s, "empty", &rows)
        .is_empty());
}

#[test]
fn unrelated_chart_needs_independent_support_and_resolved_seed_is_removed() {
    let s = Store::default();
    let mut a = song("A", "Sun", "Jazz");
    a.source = Source::Spotify("original".into());
    let p = list("p", vec![a.clone()]);
    let model = Profile::learn(&s, &p);
    let mut tracks = vec![
        song("matched", "Sun", ""),
        song("Popular", "X", ""),
        song("B", "Y", "Jazz"),
    ];
    let weak = Related::from_radio(a.clone(), "matched", tracks.clone());
    assert!(!weak.confirmed);
    assert_eq!(weak.tracks.len(), 2);
    let picks = model.rank(&s, "p", &[std::sync::Arc::new(weak)]);
    assert_eq!(picks.len(), 1);
    assert_eq!(picks[0].track.title, "B");
    tracks.push(song("C", "Sun", ""));
    assert!(Related::from_radio(a.clone(), "matched", tracks.clone()).confirmed);
    assert!(!Related::from_radio(a, "missing", tracks).confirmed);
}

#[test]
fn repeated_sessions_and_playlists_connect_different_artists() {
    let mut s = Store::default();
    let a = song("A", "Blue", "");
    let b = song("B", "Red", "");
    let c = song("C", "Green", "");
    let d = song("D", "Yellow", "");
    let p = list("own", vec![a.clone(), b.clone()]);
    s.playlists = vec![
        p.clone(),
        list("shared", vec![a.clone(), c.clone()]),
        list("extra", vec![b.clone(), c.clone()]),
    ];
    s.history = [
        (8_500_000, a.clone()),
        (8_300_000, c.clone()),
        (8_299_000, d.clone()),
        (2_000_000, b),
        (1_800_000, c),
    ]
    .into_iter()
    .map(|(ts, track)| HistoryEntry { ts, track })
    .collect();
    let model = Profile::learn(&s, &p);
    assert!(!model.listens.contains_key(&identity(&d)));
    let picks = model.rank(&s, "own", &[]);
    assert_eq!(picks.len(), 1);
    assert_eq!(picks[0].track.title, "C");
    assert!(model.predictions[&identity(&picks[0].track)] > 0.);
}

#[test]
fn nearby_artists_rotate_and_adding_a_pick_excludes_it() {
    let mut s = Store::default();
    let a = song("A", "Band", "Pop");
    let p = list("own", vec![a.clone()]);
    s.playlists.push(p.clone());
    s.liked = vec![
        song("B", "Band", "Pop"),
        song("C", "Band", "Pop"),
        song("D", "Other", "Pop"),
    ];
    let picks = Profile::learn(&s, &p).rank(&s, "own", &[]);
    assert_ne!(picks[0].track.artist, picks[1].track.artist);
    assert!(s.add_to_playlist("own", &picks[0].track));
    assert!(!Profile::learn(&s, &s.playlists[0])
        .rank(&s, "own", &[])
        .iter()
        .any(|x| x.track.source == picks[0].track.source));
}

#[test]
fn artist_overlap_works_without_a_shared_recording() {
    let mut s = Store::default();
    let p = list("own", vec![song("A", "Artist", "")]);
    s.playlists = vec![list(
        "other",
        vec![song("B", "Artist", ""), song("C", "Friend", "")],
    )];
    let profile = Profile::learn(&s, &p);
    assert!(profile.predictions.is_empty());
    assert!(profile.artist_scores["friend"] > 0.);
    assert!(profile
        .rank(&s, "own", &[])
        .iter()
        .any(|pick| pick.track.title == "C"));
}

#[test]
fn genre_and_eq_are_backward_compatible() {
    let original = r#"{"settings":{"volume":0.7},"local_tracks":[{"source":{"Local":"test.wav"},"title":"A","artist":"Band"}]}"#;
    let mut store: Store = serde_json::from_str(original).unwrap();
    assert!(!store.settings.equalizer.active());
    assert!(store.local_tracks[0].genre.is_none());
    store.settings.equalizer.enabled = true;
    store.settings.equalizer.db[0] = 3.5;
    let saved = serde_json::to_string(&store).unwrap();
    let reloaded: Store = serde_json::from_str(&saved).unwrap();
    assert_eq!(reloaded.settings.equalizer, store.settings.equalizer);
    assert_eq!(reloaded.settings.volume, 0.7);
}
