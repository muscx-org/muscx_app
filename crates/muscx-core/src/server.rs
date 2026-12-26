use crate::model::{
    Album, Artist, ArtistInfo, Library, Lyrics, LyricsLine, Playlist, SearchResults, Track,
};
use anyhow::{Context, Result, bail};
use reqwest::{Url, blocking::Client};
use serde::Deserialize;
use serde_json::Value;
use std::io::Read;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FavoriteKind {
    Track,
    Album,
    Artist,
}

impl FavoriteKind {
    fn param(self) -> &'static str {
        match self {
            Self::Track => "id",
            Self::Album => "albumId",
            Self::Artist => "artistId",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct PlaylistUpdate {
    pub name: Option<String>,
    pub comment: Option<String>,
    pub public: Option<bool>,
    pub song_ids_to_add: Vec<String>,
    pub song_indices_to_remove: Vec<usize>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct OpenSubsonicExtension {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub versions: Vec<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct RemotePlayQueue {
    pub tracks: Vec<Track>,
    pub current_id: Option<String>,
    pub current_index: Option<usize>,
    pub position_ms: u64,
    pub username: String,
    pub changed: String,
    pub changed_by: String,
}

impl RemotePlayQueue {
    /// Resolve the active track index using `current_index` (indexBasedQueue) when
    /// present, falling back to matching `current_id` in `tracks`.
    pub fn resolved_current_index(&self) -> Option<usize> {
        self.current_index
            .filter(|i| *i < self.tracks.len())
            .or_else(|| {
                self.current_id
                    .as_deref()
                    .and_then(|id| self.tracks.iter().position(|t| t.id == id))
            })
    }
}

#[derive(Clone)]
pub struct Server {
    base: Url,
    client: Client,
    auth: Vec<(String, String)>,
    name: String,
    expires_at: u64,
    request_timeout: Duration,
}

impl Server {
    pub fn new(address: &str, username: &str, secret: &str, api_key: bool) -> Result<Self> {
        let mut base =
            Url::parse(address.trim()).context("Enter a full server URL, including https://")?;
        if !matches!(base.scheme(), "https" | "http") {
            bail!("Use an HTTP or HTTPS server URL");
        }
        if !base.username().is_empty() || base.password().is_some() {
            bail!("Enter credentials in the fields below, not in the URL");
        }
        if secret.is_empty() {
            bail!("Enter your password or API key");
        }
        base.set_query(None);
        base.set_fragment(None);
        let path = format!("{}/", base.path().trim_end_matches('/'));
        base.set_path(&path);
        let mut auth = vec![
            ("v".into(), "1.16.1".into()),
            ("c".into(), "muscx".into()),
            ("f".into(), "json".into()),
        ];
        if api_key {
            auth.push(("apiKey".into(), secret.into()));
        } else {
            if username.trim().is_empty() {
                bail!("Enter your username");
            }
            let salt = format!(
                "{:x}{:x}",
                SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos(),
                std::process::id()
            );
            let token = format!("{:x}", md5::compute(format!("{secret}{salt}")));
            auth.extend([
                ("u".into(), username.into()),
                ("t".into(), token),
                ("s".into(), salt),
            ]);
        }
        let client = Client::builder()
            .timeout(Duration::from_secs(20))
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        Ok(Self {
            base,
            client,
            auth,
            name: String::new(),
            expires_at: crate::session::now() + crate::session::LIFETIME,
            request_timeout: Duration::from_secs(20),
        })
    }

    pub fn with_name(mut self, name: &str) -> Self {
        self.name = name.trim().to_owned();
        self
    }
    pub fn with_timeout(mut self, timeout: Duration) -> Result<Self> {
        self.request_timeout = timeout;
        Ok(self)
    }
    pub fn name(&self) -> String {
        if self.name.is_empty() {
            self.host()
        } else {
            self.name.clone()
        }
    }
    pub fn expired(&self) -> bool {
        crate::session::now() >= self.expires_at
    }
    pub fn saved_session(&self) -> crate::session::SavedSession {
        crate::session::SavedSession {
            name: self.name(),
            address: self.address().into(),
            auth: self.auth.clone(),
            expires_at: self.expires_at,
        }
    }
    pub fn from_session(session: crate::session::SavedSession) -> Result<Self> {
        let mut server =
            Self::new(&session.address, "unused", "unused", true)?.with_name(&session.name);
        server.auth = session.auth;
        server.expires_at = session.expires_at;
        Ok(server)
    }

    pub fn host(&self) -> String {
        self.base.host_str().unwrap_or("server").to_owned()
            + &self
                .base
                .port()
                .map(|p| format!(":{p}"))
                .unwrap_or_default()
    }
    pub fn address(&self) -> &str {
        self.base.as_str()
    }
    pub fn username(&self) -> Option<&str> {
        self.auth
            .iter()
            .find(|(key, _)| key == "u")
            .map(|(_, value)| value.as_str())
    }
    pub fn url(&self, method: &str, params: &[(&str, &str)]) -> Result<Url> {
        let mut url = self.base.join(&format!("rest/{method}.view"))?;
        url.query_pairs_mut()
            .extend_pairs(self.auth.iter().map(|(k, v)| (k.as_str(), v.as_str())))
            .extend_pairs(params.iter().copied());
        Ok(url)
    }
    fn get(&self, method: &str, params: &[(&str, &str)]) -> Result<Value> {
        let url = self.url(method, params)?;
        let request = if url.as_str().len() > 7000 {
            anyhow::ensure!(
                self.supports_extension("formPost"),
                "This server does not support large queue/playlist saves (formPost required). Use a smaller collection or enable formPost on the server."
            );
            let form: Vec<_> = self
                .auth
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .chain(params.iter().copied())
                .collect();
            self.client
                .post(self.base.join(&format!("rest/{method}.view"))?)
                .form(&form)
        } else {
            self.client.get(url)
        };
        // Never expose a reqwest error containing the authenticated URL.
        let response = request.timeout(self.request_timeout).send().map_err(|e| {
            anyhow::anyhow!(
                "{}",
                if e.is_timeout() {
                    "Server timed out"
                } else if e.is_connect() {
                    "Could not connect. Check the URL, network, and TLS certificate."
                } else {
                    "Server request failed"
                }
            )
        })?;
        if !response.status().is_success() {
            bail!("Server returned HTTP {}", response.status().as_u16());
        }
        let mut bytes = Vec::new();
        response
            .take(16 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| anyhow::anyhow!("Server response could not be read"))?;
        anyhow::ensure!(
            bytes.len() <= 16 * 1024 * 1024,
            "Server JSON exceeds the 16 MiB response limit"
        );
        let body: Value = serde_json::from_slice(&bytes)
            .map_err(|_| anyhow::anyhow!("The server did not return OpenSubsonic JSON"))?;
        let root = body
            .get("subsonic-response")
            .context("This endpoint is not an OpenSubsonic server")?;
        if root["status"] != "ok" {
            bail!(
                "{}",
                root["error"]["message"]
                    .as_str()
                    .unwrap_or("Server rejected the request")
            );
        }
        Ok(root.clone())
    }
    pub fn ping(&self) -> Result<String> {
        let root = self.get("ping", &[])?;
        Ok(format!(
            "{} · OpenSubsonic {}",
            root["type"].as_str().unwrap_or("Server"),
            root["version"].as_str().unwrap_or("1.16")
        ))
    }
    pub fn library(&self) -> Result<Library> {
        const PAGE_SIZE: usize = 500;
        let mut albums: Vec<Album> = Vec::new();
        let mut offset = 0usize;
        let mut seen = std::collections::HashSet::new();
        loop {
            let size_str = PAGE_SIZE.to_string();
            let offset_str = offset.to_string();
            let root = self.get(
                "getAlbumList2",
                &[
                    ("type", "newest"),
                    ("size", &size_str),
                    ("offset", &offset_str),
                ],
            )?;
            let page: Vec<Album> = decode_list(&root["albumList2"]["album"])?;
            let count = page.len();
            let before = seen.len();
            albums.extend(page.into_iter().filter(|a| seen.insert(a.id.clone())));
            anyhow::ensure!(
                count == 0 || seen.len() > before,
                "Server did not advance album pagination"
            );
            if count < PAGE_SIZE {
                break;
            }
            offset += count;
        }
        let root = self.get("getArtists", &[])?;
        let mut artists: Vec<Artist> = Vec::new();
        if let Some(indices) = root["artists"]["index"].as_array() {
            for index in indices {
                artists.extend(decode_list::<Artist>(&index["artist"])?);
            }
        }
        let root = self.get("getPlaylists", &[])?;
        let playlists = decode_list(&root["playlists"]["playlist"])?;
        Ok(Library {
            albums,
            artists,
            playlists,
            tracks: Vec::new(),
        })
    }
    /// One independent page: desktop commits pages as they arrive.
    pub fn album_page(&self, offset: usize) -> Result<Vec<Album>> {
        let root = self.get(
            "getAlbumList2",
            &[
                ("type", "newest"),
                ("size", "500"),
                ("offset", &offset.to_string()),
            ],
        )?;
        decode_list(&root["albumList2"]["album"])
    }
    pub fn artists(&self) -> Result<Vec<Artist>> {
        let root = self.get("getArtists", &[])?;
        let mut artists = Vec::new();
        if let Some(indices) = root["artists"]["index"].as_array() {
            for index in indices {
                artists.extend(decode_list::<Artist>(&index["artist"])?);
            }
        }
        Ok(artists)
    }
    pub fn playlists(&self) -> Result<Vec<Playlist>> {
        decode_list(&self.get("getPlaylists", &[])?["playlists"]["playlist"])
    }
    pub fn albums(&self, kind: &str, size: u32) -> Result<Vec<Album>> {
        if ![
            "newest",
            "recent",
            "frequent",
            "random",
            "alphabeticalByName",
        ]
        .contains(&kind)
        {
            bail!("Unsupported album list");
        }
        let size = size.clamp(1, 500).to_string();
        let root = self.get("getAlbumList2", &[("type", kind), ("size", &size)])?;
        decode_list(&root["albumList2"]["album"])
    }
    pub fn album(&self, id: &str) -> Result<Album> {
        Ok(serde_json::from_value(
            self.get("getAlbum", &[("id", id)])?["album"].clone(),
        )?)
    }
    pub fn playlist(&self, id: &str) -> Result<Playlist> {
        Ok(serde_json::from_value(
            self.get("getPlaylist", &[("id", id)])?["playlist"].clone(),
        )?)
    }
    pub fn artist(&self, id: &str) -> Result<Artist> {
        Ok(serde_json::from_value(
            self.get("getArtist", &[("id", id)])?["artist"].clone(),
        )?)
    }
    pub fn artist_info(
        &self,
        id: &str,
        count: u32,
        include_not_present: bool,
    ) -> Result<ArtistInfo> {
        let count = count.clamp(1, 50).to_string();
        let include = if include_not_present { "true" } else { "false" };
        let root = self.get(
            "getArtistInfo2",
            &[
                ("id", id),
                ("count", &count),
                ("includeNotPresent", include),
            ],
        )?;
        let node = &root["artistInfo2"];
        if node.is_null() {
            return Ok(ArtistInfo::default());
        }
        Ok(serde_json::from_value(node.clone())?)
    }
    pub fn search(&self, query: &str) -> Result<SearchResults> {
        self.search_paged(query, 100, 0, 100, 0, 100, 0)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn search_paged(
        &self,
        query: &str,
        song_count: u32,
        song_offset: u32,
        album_count: u32,
        album_offset: u32,
        artist_count: u32,
        artist_offset: u32,
    ) -> Result<SearchResults> {
        let sc = song_count.clamp(0, 500).to_string();
        let so = song_offset.to_string();
        let ac = album_count.clamp(0, 500).to_string();
        let ao = album_offset.to_string();
        let rc = artist_count.clamp(0, 500).to_string();
        let ro = artist_offset.to_string();
        let root = self.get(
            "search3",
            &[
                ("query", query),
                ("songCount", &sc),
                ("songOffset", &so),
                ("albumCount", &ac),
                ("albumOffset", &ao),
                ("artistCount", &rc),
                ("artistOffset", &ro),
            ],
        )?;
        let result = &root["searchResult3"];
        Ok(SearchResults {
            tracks: decode_list(&result["song"])?,
            albums: decode_list(&result["album"])?,
            artists: decode_list(&result["artist"])?,
            playlists: vec![],
        })
    }
    pub fn song(&self, id: &str) -> Result<Track> {
        Ok(serde_json::from_value(
            self.get("getSong", &[("id", id)])?["song"].clone(),
        )?)
    }
    pub fn extensions(&self) -> Result<Vec<OpenSubsonicExtension>> {
        let root = self.get("getOpenSubsonicExtensions", &[])?;
        decode_list(&root["openSubsonicExtensions"])
    }
    pub fn supports_extension(&self, name: &str) -> bool {
        self.extensions()
            .map(|extensions| extensions.iter().any(|ext| ext.name == name))
            .unwrap_or(false)
    }
    pub fn supports_index_based_queue(&self) -> bool {
        self.supports_extension("indexBasedQueue")
    }
    /// Direct download URL for raw file downloads (no transcoding parameters).
    pub fn download_url(&self, id: &str) -> Result<Url> {
        self.url("download", &[("id", id)])
    }
    pub fn starred(&self) -> Result<SearchResults> {
        let root = self.get("getStarred2", &[])?;
        let node = &root["starred2"];
        Ok(SearchResults {
            tracks: decode_list(&node["song"])?,
            albums: decode_list(&node["album"])?,
            artists: decode_list(&node["artist"])?,
            playlists: Vec::new(),
        })
    }
    pub fn set_favorite(&self, id: &str, starred: bool, kind: FavoriteKind) -> Result<()> {
        let method = if starred { "star" } else { "unstar" };
        let _ = self.get(method, &[(kind.param(), id)])?;
        Ok(())
    }
    pub fn set_rating(&self, id: &str, rating: u8) -> Result<()> {
        if rating > 5 {
            bail!("Rating must be between 0 and 5");
        }
        let rating = rating.to_string();
        let _ = self.get("setRating", &[("id", id), ("rating", &rating)])?;
        Ok(())
    }
    pub fn scrobble(&self, id: &str, time_ms: u64, submission: bool) -> Result<()> {
        let time = time_ms.to_string();
        let submission = if submission { "true" } else { "false" };
        let _ = self.get(
            "scrobble",
            &[("id", id), ("time", &time), ("submission", submission)],
        )?;
        Ok(())
    }
    pub fn create_playlist(&self, name: &str, song_ids: &[String]) -> Result<Playlist> {
        let mut params: Vec<(&str, &str)> = vec![("name", name)];
        params.extend(song_ids.iter().map(|id| ("songId", id.as_str())));
        let root = self.get("createPlaylist", &params)?;
        Ok(serde_json::from_value(root["playlist"].clone())?)
    }
    pub fn replace_playlist(&self, playlist_id: &str, song_ids: &[String]) -> Result<()> {
        let mut params: Vec<(&str, &str)> = vec![("playlistId", playlist_id)];
        params.extend(song_ids.iter().map(|id| ("songId", id.as_str())));
        let _ = self.get("createPlaylist", &params)?;
        Ok(())
    }
    pub fn update_playlist(&self, playlist_id: &str, update: &PlaylistUpdate) -> Result<()> {
        let mut params: Vec<(&str, String)> = vec![("playlistId", playlist_id.to_owned())];
        if let Some(name) = &update.name {
            params.push(("name", name.clone()));
        }
        if let Some(comment) = &update.comment {
            params.push(("comment", comment.clone()));
        }
        if let Some(public) = update.public {
            params.push(("public", if public { "true" } else { "false" }.to_owned()));
        }
        for id in &update.song_ids_to_add {
            params.push(("songIdToAdd", id.clone()));
        }
        for index in &update.song_indices_to_remove {
            params.push(("songIndexToRemove", index.to_string()));
        }
        let borrowed: Vec<(&str, &str)> = params
            .iter()
            .map(|(key, value)| (*key, value.as_str()))
            .collect();
        let _ = self.get("updatePlaylist", &borrowed)?;
        Ok(())
    }
    pub fn delete_playlist(&self, id: &str) -> Result<()> {
        let _ = self.get("deletePlaylist", &[("id", id)])?;
        Ok(())
    }
    /// Fetch structured lyrics (`getLyricsBySongId`) when supported, falling back
    /// to plain `getLyrics` by artist/title.
    pub fn lyrics(&self, track: &Track, use_song_lyrics: bool) -> Result<Vec<Lyrics>> {
        if use_song_lyrics && let Ok(root) = self.get("getLyricsBySongId", &[("id", &track.id)]) {
            let structured: Vec<Lyrics> = decode_list(&root["lyricsList"]["structuredLyrics"])?;
            if !structured.is_empty() {
                return Ok(structured);
            }
        }
        let root = self.get(
            "getLyrics",
            &[("artist", &track.artist), ("title", &track.title)],
        )?;
        let value = root["lyrics"]["value"].as_str().unwrap_or_default();
        if value.is_empty() {
            return Ok(Vec::new());
        }
        Ok(vec![Lyrics {
            synced: false,
            lang: String::new(),
            line: value
                .lines()
                .map(|line| LyricsLine {
                    start: None,
                    value: line.to_owned(),
                })
                .collect(),
        }])
    }
    /// Persist the play queue to the OpenSubsonic server for cross-device handoff.
    /// When `use_index_based` is true, uses `savePlayQueueByIndex` (preserving
    /// duplicate tracks); otherwise falls back to `savePlayQueue`. Passing an
    /// empty `track_ids` slice explicitly clears the server queue.
    pub fn save_play_queue(
        &self,
        track_ids: &[String],
        current_index: Option<usize>,
        position_ms: u64,
        use_index_based: bool,
    ) -> Result<()> {
        let mut params: Vec<(&str, String)> =
            track_ids.iter().map(|id| ("id", id.clone())).collect();
        if !track_ids.is_empty() {
            if use_index_based {
                if let Some(index) = current_index.filter(|i| *i < track_ids.len()) {
                    params.push(("currentIndex", index.to_string()));
                }
            } else if let Some(id) = current_index.and_then(|i| track_ids.get(i)) {
                params.push(("current", id.clone()));
            }
            params.push(("position", position_ms.to_string()));
        }
        let borrowed: Vec<(&str, &str)> = params
            .iter()
            .map(|(key, value)| (*key, value.as_str()))
            .collect();
        let method = if use_index_based {
            "savePlayQueueByIndex"
        } else {
            "savePlayQueue"
        };
        let _ = self.get(method, &borrowed)?;
        Ok(())
    }
    /// Fetch the saved play queue from the OpenSubsonic server. Returns `Ok(None)`
    /// when no queue has been saved.
    pub fn play_queue(&self, use_index_based: bool) -> Result<Option<RemotePlayQueue>> {
        let (method, key) = if use_index_based {
            ("getPlayQueueByIndex", "playQueueByIndex")
        } else {
            ("getPlayQueue", "playQueue")
        };
        let root = self.get(method, &[])?;
        let node = &root[key];
        if node.is_null() || node.as_object().is_some_and(|obj| obj.is_empty()) {
            return Ok(None);
        }
        let tracks: Vec<Track> = decode_list(&node["entry"])?;
        if tracks.is_empty() {
            return Ok(None);
        }
        let current_id = node["current"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let current_index = node["currentIndex"]
            .as_u64()
            .map(|i| i as usize)
            .or_else(|| {
                current_id
                    .as_deref()
                    .and_then(|id| tracks.iter().position(|t| t.id == id))
            });
        Ok(Some(RemotePlayQueue {
            tracks,
            current_id,
            current_index,
            position_ms: node["position"].as_u64().unwrap_or(0),
            username: node["username"].as_str().unwrap_or_default().to_owned(),
            changed: node["changed"].as_str().unwrap_or_default().to_owned(),
            changed_by: node["changedBy"].as_str().unwrap_or_default().to_owned(),
        }))
    }
    pub fn cover(&self, id: &str) -> Result<Vec<u8>> {
        let response = self
            .client
            .get(self.url("getCoverArt", &[("id", id), ("size", "512")])?)
            .send()
            .map_err(|_| anyhow::anyhow!("Artwork unavailable"))?;
        if !response.status().is_success() {
            bail!("Artwork unavailable");
        }
        let mut bytes = Vec::new();
        response
            .take(4 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| anyhow::anyhow!("Artwork unavailable"))?;
        anyhow::ensure!(
            bytes.len() <= 4 * 1024 * 1024,
            "Artwork exceeds the 4 MiB limit"
        );
        if crate::artwork::image_format(&bytes).is_none() {
            bail!("The server did not return a supported artwork image");
        }
        crate::artwork::bounded_cover(&bytes)
    }
}

fn decode_list<T: serde::de::DeserializeOwned>(value: &Value) -> Result<Vec<T>> {
    if value.is_null() {
        Ok(Vec::new())
    } else {
        Ok(serde_json::from_value(value.clone())?)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn large_queue_uses_negotiated_form_post_without_an_oversized_request_target() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let worker = std::thread::spawn(move || {
            for step in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                    .unwrap();
                let mut request = Vec::new();
                let mut buffer = [0; 4096];
                let headers_end = loop {
                    let n = stream.read(&mut buffer).unwrap();
                    assert!(n > 0);
                    request.extend_from_slice(&buffer[..n]);
                    if let Some(i) = request.windows(4).position(|s| s == b"\r\n\r\n") {
                        break i + 4;
                    }
                };
                let headers = String::from_utf8_lossy(&request[..headers_end]).into_owned();
                if step == 0 {
                    assert!(headers.starts_with("GET /rest/getOpenSubsonicExtensions.view?"));
                } else {
                    assert!(headers.starts_with("POST /rest/savePlayQueue.view HTTP/1.1"));
                    assert!(headers.lines().next().unwrap().len() < 100);
                    let length: usize = headers
                        .lines()
                        .find_map(|s| {
                            s.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse().unwrap())
                        })
                        .unwrap();
                    while request.len() < headers_end + length {
                        let n = stream.read(&mut buffer).unwrap();
                        assert!(n > 0);
                        request.extend_from_slice(&buffer[..n]);
                    }
                    let form: Vec<_> = reqwest::Url::parse(&format!(
                        "http://localhost/?{}",
                        String::from_utf8_lossy(&request[headers_end..])
                    ))
                    .unwrap()
                    .query_pairs()
                    .into_owned()
                    .collect();
                    assert_eq!(form.iter().filter(|(k, _)| k == "id").count(), 2000);
                    assert!(form.iter().any(|(k, _)| k == "u"));
                    assert!(form.iter().any(|(k, _)| k == "t"));
                }
                let body = if step == 0 {
                    r#"{"subsonic-response":{"status":"ok","openSubsonicExtensions":[{"name":"formPost","versions":[1]}]}}"#
                } else {
                    r#"{"subsonic-response":{"status":"ok"}}"#
                };
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        });
        let server =
            super::Server::new(&format!("http://{address}"), "test", "synthetic", false).unwrap();
        let ids = (0..2000).map(|i| format!("{i:032x}")).collect::<Vec<_>>();
        server.save_play_queue(&ids, Some(1999), 42, false).unwrap();
        worker.join().unwrap();
    }
    use super::*;
    #[test]
    fn search_fetches_albums_and_artists_even_without_song_matches() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let worker = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut request = [0; 4096];
            let length = socket.read(&mut request).unwrap();
            let request = String::from_utf8_lossy(&request[..length]);
            assert!(request.starts_with("GET /rest/search3.view?"));
            assert!(request.contains("albumCount=100"));
            assert!(request.contains("artistCount=100"));
            let body = r#"{"subsonic-response":{"status":"ok","searchResult3":{"album":[{"id":"a","name":"Scene","artist":"Sushin Shyam"}],"artist":[{"id":"artist","name":"Sushin Shyam"}]}}}"#;
            write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
        });
        let result = Server::new(&format!("http://{address}/"), "test", "test", false)
            .unwrap()
            .search("Scene")
            .unwrap();
        assert!(result.tracks.is_empty());
        assert_eq!(result.albums[0].name, "Scene");
        assert_eq!(result.artists[0].name, "Sushin Shyam");
        worker.join().unwrap();
    }
    #[test]
    fn playlist_artist_and_artwork_metadata_round_trip_over_http() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let worker = std::thread::spawn(move || {
            for _ in 0..3 {
                let (mut socket, _) = listener.accept().unwrap();
                let mut request = [0; 4096];
                let length = socket.read(&mut request).unwrap();
                let request = String::from_utf8_lossy(&request[..length]);
                let (content_type, body) = if request.starts_with("GET /rest/getPlaylist.view?") {
                    ("application/json", br#"{"subsonic-response":{"status":"ok","playlist":{"id":"p","name":"Test playlist","coverArt":"opaque-playlist-cover","owner":"Test","entry":[{"id":"t","title":"Song","artist":"Artist","artistId":"artist","album":"Album","albumId":"album","coverArt":"track-cover"}]}}}"#.to_vec())
                } else if request.starts_with("GET /rest/getArtist.view?") {
                    ("application/json", br#"{"subsonic-response":{"status":"ok","artist":{"id":"artist","name":"Artist","coverArt":"artist-portrait","album":[{"id":"older-release","name":"Older release","coverArt":"old-cover"}]}}}"#.to_vec())
                } else {
                    assert!(request.starts_with("GET /rest/getCoverArt.view?"));
                    assert!(request.contains("id=opaque-playlist-cover"));
                    let mut image = std::io::Cursor::new(Vec::new());
                    image::RgbaImage::from_pixel(2, 2, image::Rgba([50, 50, 50, 255]))
                        .write_to(&mut image, image::ImageFormat::Png)
                        .unwrap();
                    ("image/png", image.into_inner())
                };
                write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
                socket.write_all(&body).unwrap();
            }
        });
        let server = Server::new(&format!("http://{address}/"), "test", "test", false).unwrap();
        let playlist = server.playlist("p").unwrap();
        assert_eq!(playlist.cover_art, "opaque-playlist-cover");
        assert_eq!(playlist.tracks[0].cover_art, "track-cover");
        let artist = server.artist("artist").unwrap();
        assert_eq!(artist.cover_art, "artist-portrait");
        assert_eq!(artist.albums[0].id, "older-release");
        assert_eq!(
            crate::artwork::image_format(&server.cover(&playlist.cover_art).unwrap()),
            Some(crate::artwork::ImageFormat::Png)
        );
        worker.join().unwrap();
    }

    #[test]
    fn rejects_cover_error_documents_even_with_http_success() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let worker = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let _ = socket.read(&mut [0; 4096]).unwrap();
            let body = b"<?xml version='1.0'?><subsonic-response status='failed'/>";
            write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: text/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
            socket.write_all(body).unwrap();
        });
        let error = Server::new(&format!("http://{address}/"), "test", "test", false)
            .unwrap()
            .cover("missing")
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "The server did not return a supported artwork image"
        );
        worker.join().unwrap();
    }
    #[test]
    fn connection_details_show_only_the_active_account() {
        let server = Server::new(
            "https://example.com/music/?token=private",
            "marta",
            "secret",
            false,
        )
        .unwrap();
        assert_eq!(server.address(), "https://example.com/music/");
        assert_eq!(server.username(), Some("marta"));
        let server = Server::new(
            "https://example.com/music/",
            "unused draft user",
            "private-api-key",
            true,
        )
        .unwrap();
        assert_eq!(server.address(), "https://example.com/music/");
        assert_eq!(server.username(), None);
    }
    #[test]
    fn credentials_are_salted_and_subpaths_preserved() {
        let s = Server::new("https://example.com/music/", "marta", "secret", false).unwrap();
        let url = s.url("ping", &[]).unwrap();
        assert_eq!(url.path(), "/music/rest/ping.view");
        let p: std::collections::HashMap<_, _> = url.query_pairs().collect();
        assert!(!url.as_str().contains("secret"));
        assert_eq!(
            p["t"],
            format!("{:x}", md5::compute(format!("secret{}", p["s"])))
        );
    }
    #[test]
    fn rejects_invalid_addresses_and_missing_credentials() {
        assert!(Server::new("file:///tmp/", "user", "pass", false).is_err());
        assert!(Server::new("https://host/", "", "", true).is_err());
        assert!(Server::new("https://user:pass@host/", "user", "pass", false).is_err());
    }
    #[test]
    fn reads_real_http_open_subsonic_response() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let worker = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut buf = [0; 4096];
            let read = socket.read(&mut buf).unwrap();
            assert!(read > 0);
            let body =
                r#"{"subsonic-response":{"status":"ok","type":"Navidrome","version":"1.16.1"}}"#;
            write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",body.len(),body).unwrap();
        });
        assert_eq!(
            Server::new(&format!("http://{address}/"), "marta", "pass", false)
                .unwrap()
                .ping()
                .unwrap(),
            "Navidrome · OpenSubsonic 1.16.1"
        );
        worker.join().unwrap();
    }

    #[test]
    fn play_queue_sync_supports_index_based_and_legacy_endpoints() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let worker = std::thread::spawn(move || {
            for step in 0..5 {
                let (mut socket, _) = listener.accept().unwrap();
                let mut buf = [0; 4096];
                let read = socket.read(&mut buf).unwrap();
                let request = String::from_utf8_lossy(&buf[..read]);
                let body = match step {
                    0 => {
                        assert!(request.starts_with("GET /rest/getOpenSubsonicExtensions.view?"));
                        r#"{"subsonic-response":{"status":"ok","openSubsonicExtensions":[{"name":"indexBasedQueue","versions":[1]}]}}"#
                    }
                    1 => {
                        assert!(request.starts_with("GET /rest/savePlayQueueByIndex.view?"));
                        assert!(request.contains("id=t1&id=t2&id=t1"));
                        assert!(request.contains("currentIndex=2"));
                        assert!(request.contains("position=45000"));
                        r#"{"subsonic-response":{"status":"ok"}}"#
                    }
                    2 => {
                        assert!(request.starts_with("GET /rest/getPlayQueueByIndex.view?"));
                        r#"{"subsonic-response":{"status":"ok","playQueueByIndex":{"currentIndex":2,"position":45000,"changedBy":"muscx","entry":[{"id":"t1","title":"One"},{"id":"t2","title":"Two"},{"id":"t1","title":"One"}]}}}"#
                    }
                    3 => {
                        assert!(request.starts_with("GET /rest/savePlayQueue.view?"));
                        assert!(request.contains("id=t1&id=t2"));
                        assert!(request.contains("current=t2"));
                        assert!(request.contains("position=12000"));
                        r#"{"subsonic-response":{"status":"ok"}}"#
                    }
                    _ => {
                        assert!(request.starts_with("GET /rest/getSong.view?"));
                        assert!(request.contains("id=t2"));
                        r#"{"subsonic-response":{"status":"ok","song":{"id":"t2","title":"Two","artist":"Artist"}}}"#
                    }
                };
                write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            }
        });
        let server = Server::new(&format!("http://{address}/"), "marta", "pass", false).unwrap();
        assert!(server.supports_index_based_queue());
        let dup_ids = vec!["t1".into(), "t2".into(), "t1".into()];
        server
            .save_play_queue(&dup_ids, Some(2), 45_000, true)
            .unwrap();
        let queue = server.play_queue(true).unwrap().unwrap();
        assert_eq!(queue.tracks.len(), 3);
        assert_eq!(queue.resolved_current_index(), Some(2));
        assert_eq!(queue.position_ms, 45_000);
        assert_eq!(queue.changed_by, "muscx");
        server
            .save_play_queue(&["t1".into(), "t2".into()], Some(1), 12_000, false)
            .unwrap();
        assert_eq!(server.song("t2").unwrap().title, "Two");
        worker.join().unwrap();
    }

    #[test]
    fn mobile_endpoints_round_trip_favorites_ratings_playlists_lyrics_and_scrobble() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let worker = std::thread::spawn(move || {
            for step in 0..9 {
                let (mut socket, _) = listener.accept().unwrap();
                let mut buf = [0; 4096];
                let read = socket.read(&mut buf).unwrap();
                let request = String::from_utf8_lossy(&buf[..read]);
                let body = match step {
                    0 => {
                        assert!(request.starts_with("GET /rest/getStarred2.view?"));
                        r#"{"subsonic-response":{"status":"ok","starred2":{"song":[{"id":"s1","title":"Fav","bitDepth":24,"samplingRate":96000}]}}}"#
                    }
                    1 => {
                        assert!(request.starts_with("GET /rest/star.view?"));
                        assert!(request.contains("albumId=a1"));
                        r#"{"subsonic-response":{"status":"ok"}}"#
                    }
                    2 => {
                        assert!(request.starts_with("GET /rest/setRating.view?"));
                        assert!(request.contains("id=s1"));
                        assert!(request.contains("rating=4"));
                        r#"{"subsonic-response":{"status":"ok"}}"#
                    }
                    3 => {
                        assert!(request.starts_with("GET /rest/scrobble.view?"));
                        assert!(request.contains("submission=true"));
                        r#"{"subsonic-response":{"status":"ok"}}"#
                    }
                    4 => {
                        assert!(request.starts_with("GET /rest/createPlaylist.view?"));
                        assert!(request.contains("name=Mix"));
                        assert!(request.contains("songId=s1&songId=s2"));
                        r#"{"subsonic-response":{"status":"ok","playlist":{"id":"p1","name":"Mix","songCount":2}}}"#
                    }
                    5 => {
                        assert!(request.starts_with("GET /rest/updatePlaylist.view?"));
                        assert!(request.contains("playlistId=p1"));
                        assert!(request.contains("songIndexToRemove=0"));
                        r#"{"subsonic-response":{"status":"ok"}}"#
                    }
                    6 => {
                        assert!(request.starts_with("GET /rest/deletePlaylist.view?"));
                        assert!(request.contains("id=p1"));
                        r#"{"subsonic-response":{"status":"ok"}}"#
                    }
                    7 => {
                        assert!(request.starts_with("GET /rest/getLyricsBySongId.view?"));
                        r#"{"subsonic-response":{"status":"ok","lyricsList":{"structuredLyrics":[]}}}"#
                    }
                    _ => {
                        assert!(request.starts_with("GET /rest/getLyrics.view?"));
                        r#"{"subsonic-response":{"status":"ok","lyrics":{"value":"Line 1\nLine 2"}}}"#
                    }
                };
                write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            }
        });
        let server = Server::new(&format!("http://{address}/"), "marta", "pass", false).unwrap();
        let starred = server.starred().unwrap();
        assert_eq!(starred.tracks[0].bit_depth, 24);
        assert_eq!(starred.tracks[0].sampling_rate, 96_000);
        server
            .set_favorite("a1", true, FavoriteKind::Album)
            .unwrap();
        server.set_rating("s1", 4).unwrap();
        assert!(server.set_rating("s1", 6).is_err());
        server.scrobble("s1", 123_456, true).unwrap();
        let playlist = server
            .create_playlist("Mix", &["s1".into(), "s2".into()])
            .unwrap();
        assert_eq!(playlist.id, "p1");
        server
            .update_playlist(
                "p1",
                &PlaylistUpdate {
                    song_indices_to_remove: vec![0],
                    ..PlaylistUpdate::default()
                },
            )
            .unwrap();
        server.delete_playlist("p1").unwrap();
        let track = Track {
            id: "s1".into(),
            title: "Fav".into(),
            artist: "Artist".into(),
            ..Track::default()
        };
        let lyrics = server.lyrics(&track, true).unwrap();
        assert_eq!(lyrics.len(), 1);
        assert!(!lyrics[0].synced);
        assert_eq!(lyrics[0].line.len(), 2);
        assert!(
            server
                .download_url("s1")
                .unwrap()
                .path()
                .ends_with("/rest/download.view")
        );
        worker.join().unwrap();
    }

    #[test]
    fn artist_info2_parses_biography_and_similar_artists() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let worker = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut request = [0; 4096];
            let length = socket.read(&mut request).unwrap();
            let request = String::from_utf8_lossy(&request[..length]);
            assert!(request.starts_with("GET /rest/getArtistInfo2.view?"));
            assert!(request.contains("id=ar1"));
            assert!(request.contains("count=12"));
            assert!(request.contains("includeNotPresent=false"));
            let body = r#"{"subsonic-response":{"status":"ok","artistInfo2":{"biography":"Composer & producer.","lastFmUrl":"https://www.last.fm/music/Artist","similarArtist":[{"id":"ar2","name":"Pritam","albumCount":4,"coverArt":"ar2-cover"},{"id":"ar3","name":"Atif Aslam","albumCount":2}]}}}"#;
            write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        });
        let server = Server::new(&format!("http://{address}/"), "test", "test", false).unwrap();
        let info = server.artist_info("ar1", 12, false).unwrap();
        assert_eq!(info.biography, "Composer & producer.");
        assert_eq!(info.last_fm_url, "https://www.last.fm/music/Artist");
        assert_eq!(info.similar_artist.len(), 2);
        assert_eq!(info.similar_artist[0].name, "Pritam");
        assert_eq!(info.similar_artist[0].cover_art, "ar2-cover");
        assert_eq!(info.similar_artist[1].name, "Atif Aslam");
        worker.join().unwrap();
    }

    #[test]
    fn library_paginates_get_album_list2_until_short_page() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let worker = std::thread::spawn(move || {
            for step in 0..4 {
                let (mut socket, _) = listener.accept().unwrap();
                let mut buf = [0; 4096];
                let len = socket.read(&mut buf).unwrap();
                let req = String::from_utf8_lossy(&buf[..len]);
                let body = match step {
                    0 => {
                        assert!(req.starts_with("GET /rest/getAlbumList2.view?"));
                        assert!(req.contains("offset=0"));
                        let items: Vec<String> = (0..500)
                            .map(|i| format!(r#"{{"id":"a{i}","name":"Album {i}"}}"#))
                            .collect();
                        format!(
                            r#"{{"subsonic-response":{{"status":"ok","albumList2":{{"album":[{}]}}}}}}"#,
                            items.join(",")
                        )
                    }
                    1 => {
                        assert!(req.starts_with("GET /rest/getAlbumList2.view?"));
                        assert!(req.contains("offset=500"));
                        r#"{"subsonic-response":{"status":"ok","albumList2":{"album":[{"id":"a500","name":"Album 500"}]}}}"#.to_owned()
                    }
                    2 => {
                        assert!(req.starts_with("GET /rest/getArtists.view?"));
                        r#"{"subsonic-response":{"status":"ok","artists":{"index":[]}}}"#.to_owned()
                    }
                    _ => {
                        assert!(req.starts_with("GET /rest/getPlaylists.view?"));
                        r#"{"subsonic-response":{"status":"ok","playlists":{"playlist":[]}}}"#
                            .to_owned()
                    }
                };
                write!(
                    socket,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        });
        let server = Server::new(&format!("http://{address}/"), "test", "test", false).unwrap();
        let lib = server.library().unwrap();
        assert_eq!(lib.albums.len(), 501);
        assert_eq!(lib.albums[500].id, "a500");
        worker.join().unwrap();
    }
}
