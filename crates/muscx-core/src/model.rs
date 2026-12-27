use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub artist_id: String,
    #[serde(default)]
    pub artists: Vec<ArtistCredit>,
    #[serde(default)]
    pub album_artist: String,
    #[serde(default)]
    pub album_artists: Vec<ArtistCredit>,
    #[serde(default)]
    pub contributors: Vec<Contributor>,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub album_id: String,
    #[serde(default)]
    pub duration: u32,
    #[serde(default)]
    pub track: u32,
    #[serde(default)]
    pub cover_art: String,
    #[serde(default)]
    pub suffix: String,
    #[serde(default)]
    pub bit_rate: u32,
    #[serde(default)]
    pub disc_number: u32,
    #[serde(default)]
    pub content_type: String,
    #[serde(default)]
    pub bit_depth: u32,
    #[serde(default)]
    pub sampling_rate: u32,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub starred: String,
    #[serde(default)]
    pub user_rating: u8,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Album {
    pub id: String,
    #[serde(default, alias = "title")]
    pub name: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub artist_id: String,
    #[serde(default)]
    pub artists: Vec<ArtistCredit>,
    #[serde(default)]
    pub year: u32,
    #[serde(default)]
    pub song_count: u32,
    #[serde(default)]
    pub duration: u32,
    #[serde(default)]
    pub cover_art: String,
    #[serde(default)]
    pub genre: String,
    #[serde(default)]
    pub starred: String,
    #[serde(default)]
    pub created: String,
    #[serde(default, rename = "song")]
    pub tracks: Vec<Track>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Artist {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub album_count: u32,
    #[serde(default)]
    pub cover_art: String,
    #[serde(default)]
    pub starred: String,
    #[serde(default, rename = "album")]
    pub albums: Vec<Album>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistInfo {
    #[serde(default)]
    pub biography: String,
    #[serde(default)]
    pub music_brainz_id: String,
    #[serde(default)]
    pub last_fm_url: String,
    #[serde(default)]
    pub small_image_url: String,
    #[serde(default)]
    pub medium_image_url: String,
    #[serde(default)]
    pub large_image_url: String,
    #[serde(default)]
    pub similar_artist: Vec<Artist>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct ArtistCredit {
    #[serde(default)]
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Contributor {
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub sub_role: String,
    #[serde(default)]
    pub artist: ArtistCredit,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub comment: String,
    #[serde(default)]
    pub cover_art: String,
    #[serde(default)]
    pub owner: String,
    #[serde(default)]
    pub song_count: u32,
    #[serde(default)]
    pub duration: u32,
    #[serde(default)]
    pub changed: String,
    #[serde(default)]
    pub created: String,
    #[serde(default)]
    pub public: bool,
    #[serde(default, rename = "entry")]
    pub tracks: Vec<Track>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LyricsLine {
    #[serde(default)]
    pub start: Option<u64>,
    #[serde(default)]
    pub value: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Lyrics {
    #[serde(default)]
    pub synced: bool,
    #[serde(default)]
    pub lang: String,
    #[serde(default)]
    pub line: Vec<LyricsLine>,
}

#[derive(Default)]
pub struct Library {
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
    pub playlists: Vec<Playlist>,
    pub tracks: Vec<Track>,
}

#[derive(Clone, Default)]
pub struct SearchResults {
    pub tracks: Vec<Track>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
    pub playlists: Vec<Playlist>,
}

impl SearchResults {
    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
            && self.albums.is_empty()
            && self.artists.is_empty()
            && self.playlists.is_empty()
    }
}

fn search_matches(query: &str, value: &str) -> bool {
    let value = value.to_lowercase();
    query
        .split_whitespace()
        .all(|word| value.contains(&word.to_lowercase()))
}

impl Library {
    /// Use structured credits as separate links; never split band names on punctuation.
    pub fn artist_credits(
        &self,
        name: &str,
        id: &str,
        credits: &[ArtistCredit],
    ) -> Vec<ArtistCredit> {
        let source = if credits.iter().any(|credit| !credit.name.trim().is_empty()) {
            credits.to_vec()
        } else {
            vec![ArtistCredit {
                id: id.into(),
                name: name.into(),
            }]
        };
        let mut seen = std::collections::HashSet::new();
        source
            .into_iter()
            .filter_map(|mut credit| {
                credit.name = credit.name.trim().to_owned();
                if credit.name.is_empty() {
                    return None;
                }
                let known = if credit.id.is_empty() {
                    self.artists
                        .iter()
                        .find(|artist| artist.name.eq_ignore_ascii_case(&credit.name))
                } else {
                    self.artists.iter().find(|artist| artist.id == credit.id)
                };
                if let Some(artist) = known {
                    credit.id = artist.id.clone();
                    credit.name = artist.name.clone();
                }
                let key = if credit.id.is_empty() {
                    format!("name:{}", credit.name.to_lowercase())
                } else {
                    format!("id:{}", credit.id)
                };
                seen.insert(key).then_some(credit)
            })
            .collect()
    }
    pub fn track_artist_credits(&self, track: &Track) -> Vec<ArtistCredit> {
        self.artist_credits(&track.artist, &track.artist_id, &track.artists)
    }
    pub fn album_artist_credits(&self, album: &Album) -> Vec<ArtistCredit> {
        self.artist_credits(&album.artist, &album.artist_id, &album.artists)
    }
    pub fn album_id_for_track(&self, track: &Track) -> Option<String> {
        if !track.album_id.is_empty() {
            return Some(track.album_id.clone());
        }
        let credits = self.track_artist_credits(track);
        self.albums
            .iter()
            .find(|album| {
                !track.album.trim().is_empty()
                    && album.name.eq_ignore_ascii_case(&track.album)
                    && self.album_artist_credits(album).iter().any(|album_artist| {
                        credits.iter().any(|artist| {
                            if !artist.id.is_empty() && !album_artist.id.is_empty() {
                                artist.id == album_artist.id
                            } else {
                                artist.name.eq_ignore_ascii_case(&album_artist.name)
                            }
                        })
                    })
            })
            .map(|album| album.id.clone())
            .filter(|id| !id.is_empty())
    }
    pub fn search_categories(&self, query: &str) -> SearchResults {
        if query.trim().is_empty() {
            return SearchResults::default();
        }
        SearchResults {
            tracks: self.search(query),
            albums: self
                .albums
                .iter()
                .filter(|album| search_matches(query, &format!("{} {}", album.name, album.artist)))
                .cloned()
                .collect(),
            artists: self
                .artists
                .iter()
                .filter(|artist| search_matches(query, &artist.name))
                .cloned()
                .collect(),
            playlists: self
                .playlists
                .iter()
                .filter(|playlist| {
                    search_matches(query, &format!("{} {}", playlist.name, playlist.comment))
                })
                .cloned()
                .collect(),
        }
    }
    pub fn track_cover<'a>(&'a self, track: &'a Track) -> &'a str {
        if !track.cover_art.is_empty() {
            return &track.cover_art;
        }
        self.albums
            .iter()
            .find(|album| album.id == track.album_id)
            .map(|album| album.cover_art.as_str())
            .unwrap_or("")
    }

    pub fn playlist_covers(&self, playlist: &Playlist) -> Vec<(String, String)> {
        let mut seen = std::collections::HashSet::new();
        playlist
            .tracks
            .iter()
            .filter_map(|track| {
                let cover = self.track_cover(track);
                (!cover.is_empty() && seen.insert(cover.to_owned()))
                    .then(|| (cover.to_owned(), track.album.clone()))
            })
            .take(4)
            .collect()
    }

    fn merge_album_value(old: &mut Album, mut album: Album) {
        if album.tracks.is_empty() {
            album.tracks = old.tracks.clone();
        }
        if album.cover_art.is_empty() {
            album.cover_art = old.cover_art.clone();
        }
        if album.artist_id.is_empty() {
            album.artist_id = old.artist_id.clone();
        }
        if album.artists.is_empty() {
            album.artists = old.artists.clone();
        }
        if album.genre.is_empty() {
            album.genre = old.genre.clone();
        }
        if album.year == 0 {
            album.year = old.year;
        }
        if album.song_count == 0 {
            album.song_count = old.song_count;
        }
        if album.duration == 0 {
            album.duration = old.duration;
        }
        *old = album;
    }
    pub fn merge_album(&mut self, album: Album) {
        if let Some(old) = self.albums.iter_mut().find(|old| old.id == album.id) {
            Self::merge_album_value(old, album);
        } else {
            self.albums.push(album);
        }
    }
    pub fn merge_albums(&mut self, albums: Vec<Album>) {
        let mut positions: std::collections::HashMap<String, usize> = self
            .albums
            .iter()
            .enumerate()
            .map(|(i, a)| (a.id.clone(), i))
            .collect();
        for album in albums {
            if let Some(&i) = positions.get(&album.id) {
                Self::merge_album_value(&mut self.albums[i], album);
            } else {
                positions.insert(album.id.clone(), self.albums.len());
                self.albums.push(album);
            }
        }
    }

    pub fn ingest_album(&mut self, mut album: Album) {
        for track in &mut album.tracks {
            if track.album_id.is_empty() {
                track.album_id = album.id.clone();
            }
            if track.album.is_empty() {
                track.album = album.name.clone();
            }
            if track.artist.is_empty() {
                track.artist = album.artist.clone();
                if track.artists.is_empty() {
                    track.artists = album.artists.clone();
                }
            }
            if track.artist_id.is_empty() && track.artist.eq_ignore_ascii_case(&album.artist) {
                track.artist_id = album.artist_id.clone();
            }
            if track.cover_art.is_empty() {
                track.cover_art = album.cover_art.clone();
            }
        }
        self.ingest_tracks(&album.tracks);
        self.merge_album(album);
    }

    pub fn ingest_tracks(&mut self, tracks: &[Track]) {
        let mut positions: std::collections::HashMap<String, usize> = self
            .tracks
            .iter()
            .enumerate()
            .map(|(i, t)| (t.id.clone(), i))
            .collect();
        let mut album_positions: std::collections::HashMap<String, usize> = self
            .albums
            .iter()
            .enumerate()
            .map(|(i, a)| (a.id.clone(), i))
            .collect();
        for track in tracks {
            if let Some(&i) = positions.get(&track.id) {
                self.tracks[i] = track.clone();
            } else {
                positions.insert(track.id.clone(), self.tracks.len());
                self.tracks.push(track.clone());
            }
            if !track.album_id.is_empty() {
                if let Some(&i) = album_positions.get(&track.album_id) {
                    let album = &mut self.albums[i];
                    if album.cover_art.is_empty() {
                        album.cover_art = track.cover_art.clone();
                    }
                } else {
                    album_positions.insert(track.album_id.clone(), self.albums.len());
                    self.albums.push(Album {
                        id: track.album_id.clone(),
                        name: track.album.clone(),
                        artist: track.artist.clone(),
                        artist_id: track.artist_id.clone(),
                        artists: track.artists.clone(),
                        cover_art: track.cover_art.clone(),
                        ..Album::default()
                    });
                }
            }
        }
        for artist in self.featured_artists(tracks) {
            if !self.artists.iter().any(|old| {
                (!artist.id.is_empty() && old.id == artist.id)
                    || old.name.eq_ignore_ascii_case(&artist.name)
            }) {
                self.artists.push(artist);
            }
        }
    }

    pub fn featured_artists(&self, tracks: &[Track]) -> Vec<Artist> {
        let mut result: Vec<(Artist, usize)> = vec![];
        for track in tracks {
            let credits = if track.artists.is_empty() {
                vec![ArtistCredit {
                    id: track.artist_id.clone(),
                    name: track.artist.clone(),
                }]
            } else {
                track.artists.clone()
            };
            let mut seen = std::collections::HashSet::new();
            for credit in credits.into_iter().filter(|credit| !credit.name.is_empty()) {
                let artist = self
                    .artists
                    .iter()
                    .find(|artist| {
                        (!credit.id.is_empty() && artist.id == credit.id)
                            || artist.name.eq_ignore_ascii_case(&credit.name)
                    })
                    .cloned()
                    .unwrap_or_else(|| Artist {
                        id: credit.id,
                        name: credit.name,
                        ..Artist::default()
                    });
                let key = if artist.id.is_empty() {
                    artist.name.to_lowercase()
                } else {
                    artist.id.clone()
                };
                if !seen.insert(key) {
                    continue;
                }
                if let Some((_, count)) = result.iter_mut().find(|(old, _)| {
                    (!artist.id.is_empty() && old.id == artist.id)
                        || old.name.eq_ignore_ascii_case(&artist.name)
                }) {
                    *count += 1;
                } else {
                    result.push((artist, 1));
                }
            }
        }
        result.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        result.into_iter().map(|(artist, _)| artist).collect()
    }

    pub fn artist_albums(&self, name: &str, id: &str) -> Vec<&Album> {
        self.albums
            .iter()
            .filter(|album| {
                self.album_artist_credits(album).iter().any(|credit| {
                    if !id.is_empty() && !credit.id.is_empty() {
                        credit.id == id
                    } else {
                        credit.name.eq_ignore_ascii_case(name)
                    }
                })
            })
            .collect()
    }

    pub fn demo() -> Self {
        let releases = [
            (
                "Midnight Reverie",
                "Clara Vance",
                2024,
                "album_midnight_reverie.jpg",
                "Indie Folk",
                vec![
                    ("Glass Harbor", 222),
                    ("Velvet Static", 255),
                    ("Rain on Brass (feat. Kaito Mori)", 244),
                    ("Paper Observatory", 231),
                    ("Northern Drift (Bonus)", 308),
                    ("Cedar & Salt", 266),
                ],
            ),
            (
                "Solaris Echoes",
                "Kaito Mori",
                2023,
                "album_solaris_echoes.jpg",
                "Ambient",
                vec![
                    ("Midnight Signal", 249),
                    ("Solaris", 264),
                    ("Orbiting", 293),
                    ("Distant Light", 198),
                ],
            ),
            (
                "Paper Lanterns",
                "Hannah & The Pines",
                2022,
                "album_paper_lanterns.jpg",
                "Indie Folk",
                vec![
                    ("Lantern Walk", 234),
                    ("Quiet Houses", 221),
                    ("Evening River", 258),
                    ("The Long Way Home", 307),
                ],
            ),
            (
                "Subterranean Bloom",
                "Mateo Silva",
                2024,
                "album_subterranean_bloom.jpg",
                "Instrumental",
                vec![
                    ("Fern & Ash", 258),
                    ("Understory", 274),
                    ("Green Silence", 209),
                    ("Slow Bloom", 286),
                ],
            ),
            (
                "Analog Letters",
                "Nora Lindqvist",
                2021,
                "album_analog_letters.jpg",
                "Piano",
                vec![
                    ("Tape Reel No. 4", 233),
                    ("Felt & Wire", 241),
                    ("Letters Home", 219),
                    ("Last Light", 263),
                ],
            ),
        ];
        let albums: Vec<_> = releases
            .into_iter()
            .enumerate()
            .map(|(i, (name, artist, year, art, genre, songs))| {
                let id = format!("album-{i}");
                let tracks: Vec<_> = songs
                    .into_iter()
                    .enumerate()
                    .map(|(n, (title, duration))| Track {
                        id: format!("demo-{i}-{n}"),
                        title: title.into(),
                        artist: artist.into(),
                        artist_id: artist.into(),
                        artists: vec![],
                        album: name.into(),
                        album_id: id.clone(),
                        duration,
                        track: n as u32 + 1,
                        cover_art: art.into(),
                        suffix: "flac".into(),
                        bit_rate: 0,
                        ..Track::default()
                    })
                    .collect();
                Album {
                    id,
                    name: name.into(),
                    artist: artist.into(),
                    artist_id: artist.into(),
                    artists: vec![],
                    year,
                    song_count: tracks.len() as u32,
                    duration: tracks.iter().map(|t| t.duration).sum(),
                    cover_art: art.into(),
                    genre: genre.into(),
                    tracks,
                    ..Album::default()
                }
            })
            .collect();
        let tracks: Vec<_> = albums.iter().flat_map(|a| a.tracks.clone()).collect();
        let playlist_tracks: Vec<_> = [
            "Glass Harbor",
            "Midnight Signal",
            "Lantern Walk",
            "Tape Reel No. 4",
            "Fern & Ash",
        ]
        .iter()
        .filter_map(|name| tracks.iter().find(|t| t.title == *name).cloned())
        .collect();
        let playlists = vec![Playlist {
            id: "late-night".into(),
            name: "Late Night Studio".into(),
            comment: "Warm late-night instrumentals, felt piano, and analog tape sessions.".into(),
            cover_art: String::new(),
            owner: "Muscx".into(),
            song_count: playlist_tracks.len() as u32,
            duration: playlist_tracks.iter().map(|t| t.duration).sum(),
            tracks: playlist_tracks,
            ..Playlist::default()
        }];
        let mut artists: Vec<_> = albums
            .iter()
            .map(|a| Artist {
                id: a.artist.clone(),
                name: a.artist.clone(),
                album_count: 1,
                cover_art: String::new(),
                albums: vec![],
                ..Artist::default()
            })
            .collect();
        artists.sort_by(|a, b| a.name.cmp(&b.name));
        Self {
            albums,
            artists,
            playlists,
            tracks,
        }
    }

    pub fn search(&self, query: &str) -> Vec<Track> {
        let words: Vec<_> = query.split_whitespace().map(str::to_lowercase).collect();
        self.tracks
            .iter()
            .filter(|t| {
                let haystack = format!("{} {} {}", t.title, t.artist, t.album).to_lowercase();
                words.iter().all(|w| haystack.contains(w))
            })
            .cloned()
            .collect()
    }
}

pub fn duration(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Queue {
    pub tracks: Vec<Track>,
    pub current: Option<usize>,
}

impl Queue {
    pub fn enqueue(&mut self, tracks: impl IntoIterator<Item = Track>, next: bool) {
        let index = if next {
            self.current.map_or(0, |i| i + 1).min(self.tracks.len())
        } else {
            self.tracks.len()
        };
        self.tracks.splice(index..index, tracks);
        if self.current.is_none() && !self.tracks.is_empty() {
            self.current = Some(0);
        }
    }
    pub fn now(&self) -> Option<&Track> {
        self.current.and_then(|i| self.tracks.get(i))
    }
    pub fn replace(&mut self, tracks: Vec<Track>, start: usize) {
        self.current = (!tracks.is_empty()).then_some(start.min(tracks.len().saturating_sub(1)));
        self.tracks = tracks;
    }
    pub fn remove(&mut self, index: usize) {
        if index >= self.tracks.len() {
            return;
        }
        self.tracks.remove(index);
        self.current = match self.current {
            _ if self.tracks.is_empty() => None,
            Some(i) if index < i => Some(i - 1),
            Some(i) if i >= self.tracks.len() => Some(self.tracks.len() - 1),
            v => v,
        };
    }
    pub fn advance(&mut self, repeat: bool) -> bool {
        match self.current {
            Some(i) if i + 1 < self.tracks.len() => {
                self.current = Some(i + 1);
                true
            }
            Some(_) if repeat && !self.tracks.is_empty() => {
                self.current = Some(0);
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn song_metadata_preserves_album_artists_and_contributor_roles() {
        let track: super::Track = serde_json::from_str(
            r#"{
            "id":"song", "title":"Example", "albumArtist":"Album Artist",
            "albumArtists":[{"id":"album-artist", "name":"Album Artist"}],
            "contributors":[{"role":"composer", "subRole":"piano",
                "artist":{"id":"composer", "name":"Composer"}}]
        }"#,
        )
        .unwrap();
        assert_eq!(track.album_artists[0].id, "album-artist");
        assert_eq!(track.contributors[0].role, "composer");
        assert_eq!(track.contributors[0].sub_role, "piano");
        assert_eq!(track.contributors[0].artist.name, "Composer");
        let minimal: super::Track =
            serde_json::from_str(r#"{"id":"old", "title":"Older server"}"#).unwrap();
        assert!(minimal.album_artists.is_empty());
        assert!(minimal.contributors.is_empty());
    }
    #[test]
    fn enqueue_selects_the_first_occurrence_without_disturbing_an_existing_one() {
        use super::*;
        let mut queue = Queue::default();
        queue.enqueue(
            vec![
                Track {
                    id: "a".into(),
                    ..Default::default()
                },
                Track {
                    id: "a".into(),
                    ..Default::default()
                },
            ],
            false,
        );
        assert_eq!(queue.current, Some(0));
        queue.current = Some(1);
        queue.enqueue(
            vec![Track {
                id: "b".into(),
                ..Default::default()
            }],
            true,
        );
        assert_eq!(queue.current, Some(1));
        assert_eq!(queue.tracks[2].id, "b");
        queue.remove(0);
        assert_eq!(queue.current, Some(0));
        assert_eq!(queue.now().unwrap().id, "a");
    }
    #[test]
    fn ten_thousand_tracks_merge_without_losing_updates_or_catalog_order() {
        use super::*;
        let mut library = Library::default();
        let tracks = (0..10_000)
            .map(|i| Track {
                id: format!("song-{i}"),
                title: format!("Song {i}"),
                album_id: format!("album-{}", i / 10),
                ..Default::default()
            })
            .collect::<Vec<_>>();
        let start = std::time::Instant::now();
        library.ingest_tracks(&tracks);
        let mut changed = tracks.clone();
        changed[9999].title = "Updated".into();
        library.ingest_tracks(&changed);
        assert_eq!(library.tracks.len(), 10_000);
        assert_eq!(library.albums.len(), 1000);
        assert_eq!(library.tracks[9999].title, "Updated");
        println!("Two 10,000-track ingestion passes: {:?}", start.elapsed());
    }
    #[test]
    fn artist_link_targets_preserve_ids_structured_credits_and_band_names() {
        let mut library = Library::demo();
        library.artists.extend([
            Artist {
                id: "first".into(),
                name: "Same Name".into(),
                ..Artist::default()
            },
            Artist {
                id: "second".into(),
                name: "Same Name".into(),
                ..Artist::default()
            },
        ]);
        let track: Track = serde_json::from_str(r#"{"id":"t","title":"Song","artist":"Same Name, Guest","artists":[{"id":"second","name":"Same Name"},{"id":"guest","name":"Guest"},{"id":"guest","name":"Guest"}]}"#).unwrap();
        let links = library.track_artist_credits(&track);
        assert_eq!(
            links
                .iter()
                .map(|credit| credit.id.as_str())
                .collect::<Vec<_>>(),
            ["second", "guest"]
        );
        let band = library.artist_credits("Hannah & The Pines", "band", &[]);
        assert_eq!(band.len(), 1);
        assert_eq!(band[0].name, "Hannah & The Pines");
        assert!(library.artist_credits(" ", "", &[]).is_empty());
        let album: Album = serde_json::from_str(
            r#"{"id":"a","name":"Album","artists":[{"id":"second","name":"Same Name"}]}"#,
        )
        .unwrap();
        assert_eq!(library.album_artist_credits(&album)[0].id, "second");
    }

    #[test]
    fn track_album_navigation_uses_explicit_id_or_matching_album_artist() {
        let library = Library {
            albums: ["first", "second"]
                .map(|id| Album {
                    id: format!("album-{id}"),
                    name: "Same Album".into(),
                    artist: "Same Name".into(),
                    artist_id: id.into(),
                    ..Album::default()
                })
                .to_vec(),
            ..Library::default()
        };
        let mut track = Track {
            album: "Same Album".into(),
            artist: "Same Name".into(),
            artist_id: "second".into(),
            ..Track::default()
        };
        assert_eq!(
            library.album_id_for_track(&track).as_deref(),
            Some("album-second")
        );
        assert_eq!(library.artist_albums("Same Name", "second").len(), 1);
        track.album_id = "not-loaded-yet".into();
        assert_eq!(
            library.album_id_for_track(&track).as_deref(),
            Some("not-loaded-yet")
        );
        track.album_id.clear();
        track.album = "Missing".into();
        assert!(library.album_id_for_track(&track).is_none());
    }

    #[test]
    fn album_ingestion_does_not_assign_album_artist_id_to_different_performer() {
        let mut library = Library::default();
        let album: Album = serde_json::from_str(r#"{"id":"a","name":"Album","artist":"Composer","artistId":"composer","song":[{"id":"t","title":"Song","artist":"Guest"}]}"#).unwrap();
        library.ingest_album(album);
        assert!(library.tracks[0].artist_id.is_empty());
        assert_eq!(
            library.track_artist_credits(&library.tracks[0])[0].name,
            "Guest"
        );
    }
    #[test]
    fn categories_find_unloaded_albums_artists_and_playlists_independently() {
        let mut library = super::Library::demo();
        library.tracks.clear();
        let album = library.search_categories("SOLARIS");
        assert!(album.tracks.is_empty());
        assert_eq!(album.albums[0].name, "Solaris Echoes");
        let artist = library.search_categories("Kaito Mori");
        assert_eq!(artist.artists[0].name, "Kaito Mori");
        let playlist = library.search_categories("late studio");
        assert_eq!(playlist.playlists[0].name, "Late Night Studio");
        assert!(library.search_categories("   ").is_empty());
        assert!(library.search_categories("no such result").is_empty());
    }
    use super::*;
    #[test]
    fn playlist_artwork_uses_its_metadata_and_own_tracks() {
        let mut library = Library::demo();
        let playlist: Playlist = serde_json::from_str(r#"{
            "id":"custom", "name":"My collection", "owner":"Marta", "coverArt":"playlist-cover-v2",
            "entry":[
                {"id":"one","title":"One","albumId":"outside-newest-500","album":"Other album","coverArt":"other-cover"},
                {"id":"two","title":"Two","albumId":"outside-newest-500","album":"Other album","coverArt":"other-cover"}
            ]}"#).unwrap();
        assert_eq!(playlist.cover_art, "playlist-cover-v2");
        assert_eq!(playlist.owner, "Marta");
        assert_eq!(
            library.playlist_covers(&playlist),
            [("other-cover".into(), "Other album".into())]
        );
        library.ingest_tracks(&playlist.tracks);
        library.ingest_tracks(&playlist.tracks);
        assert_eq!(
            library
                .tracks
                .iter()
                .filter(|track| track.id == "one")
                .count(),
            1
        );
        let album = library
            .albums
            .iter()
            .find(|album| album.id == "outside-newest-500")
            .unwrap();
        assert!(
            album.tracks.is_empty(),
            "A playlist's subset must not be mistaken for the complete album"
        );
        let missing_cover = Track {
            cover_art: String::new(),
            ..playlist.tracks[0].clone()
        };
        assert_eq!(library.track_cover(&missing_cover), "other-cover");
    }

    #[test]
    fn album_tracks_inherit_artwork_and_discography_merges_preserve_loaded_songs() {
        let mut library = Library::default();
        library.ingest_album(serde_json::from_str(r#"{
            "id":"album", "name":"Release", "artist":"The Artist", "artistId":"artist-id", "coverArt":"cover-v3",
            "song":[{"id":"track", "title":"Song"}]
        }"#).unwrap());
        assert_eq!(library.tracks[0].cover_art, "cover-v3");
        assert_eq!(library.tracks[0].album_id, "album");
        library.merge_album(Album {
            id: "album".into(),
            name: "Release".into(),
            artist: "The Artist".into(),
            ..Album::default()
        });
        assert_eq!(library.albums[0].tracks.len(), 1);
        assert_eq!(library.albums[0].cover_art, "cover-v3");
        assert_eq!(library.artist_albums("The Artist", "artist-id").len(), 1);
    }

    #[test]
    fn featured_artists_respect_structured_credits_and_band_names() {
        let mut library = Library::demo();
        let tracks: Vec<Track> = serde_json::from_str(r#"[
            {"id":"one", "title":"Song", "artist":"Hannah & The Pines", "artistId":"band"},
            {"id":"two", "title":"Collaboration", "artist":"Band, Guest", "artists":[
                {"id":"band", "name":"Hannah & The Pines"}, {"id":"guest", "name":"Guest"}, {"id":"guest", "name":"Guest"}
            ]}
        ]"#).unwrap();
        library.ingest_tracks(&tracks);
        let featured = library.featured_artists(&tracks);
        assert_eq!(
            featured
                .iter()
                .map(|artist| artist.name.as_str())
                .collect::<Vec<_>>(),
            ["Hannah & The Pines", "Guest"]
        );
    }
    #[test]
    fn search_matches_all_words_case_insensitively() {
        let l = Library::demo();
        assert_eq!(l.search("CLARA glass")[0].title, "Glass Harbor");
        assert!(l.search("xylophone-ambient-99").is_empty());
        assert_eq!(l.search("night").len(), 7);
    }
    #[test]
    fn queue_removal_preserves_current_track() {
        let l = Library::demo();
        let mut q = Queue::default();
        q.replace(l.albums[0].tracks.clone(), 2);
        let id = q.now().unwrap().id.clone();
        q.remove(0);
        assert_eq!(q.now().unwrap().id, id);
        q.remove(usize::MAX);
        while !q.tracks.is_empty() {
            q.remove(0);
        }
        assert!(q.now().is_none());
        assert!(!q.advance(true));
    }
    #[test]
    fn queue_stops_or_wraps_at_end() {
        let mut q = Queue::default();
        q.replace(Library::demo().albums[0].tracks[..2].to_vec(), 1);
        assert!(!q.advance(false));
        assert!(q.advance(true));
        assert_eq!(q.current, Some(0));
    }
}
