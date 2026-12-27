use muscx_core::{
    artwork,
    connect::{
        ConnectEvent, ConnectSession, DeviceInfo, Platform, PlaybackState, RemoteAction,
        RepeatMode, ServerMessage,
    },
    model::{
        Album, Artist, ArtistCredit, ArtistInfo, Contributor, Library, Lyrics, LyricsLine,
        Playlist, SearchResults, Track,
    },
    server::{FavoriteKind, PlaylistUpdate, RemotePlayQueue, Server},
    session::SavedSession,
    sharing,
};
use std::sync::Mutex;

uniffi::setup_scaffolding!();

#[derive(Debug, uniffi::Error)]
#[uniffi(flat_error)]
pub enum MuscxCoreError {
    Failed { message: String },
}

impl std::fmt::Display for MuscxCoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Failed { message } => write!(f, "{message}"),
        }
    }
}

impl From<anyhow::Error> for MuscxCoreError {
    fn from(error: anyhow::Error) -> Self {
        Self::Failed {
            message: error.to_string(),
        }
    }
}

fn core_err(message: impl Into<String>) -> MuscxCoreError {
    MuscxCoreError::Failed {
        message: message.into(),
    }
}

#[derive(Clone, Debug, uniffi::Enum)]
pub enum FfiFavoriteKind {
    Track,
    Album,
    Artist,
}

impl From<FfiFavoriteKind> for FavoriteKind {
    fn from(value: FfiFavoriteKind) -> Self {
        match value {
            FfiFavoriteKind::Track => Self::Track,
            FfiFavoriteKind::Album => Self::Album,
            FfiFavoriteKind::Artist => Self::Artist,
        }
    }
}

#[derive(Clone, Debug, uniffi::Enum)]
pub enum FfiPlatform {
    Windows,
    Macos,
    Linux,
    Android,
    Ios,
    Web,
    Other,
}

impl From<FfiPlatform> for Platform {
    fn from(value: FfiPlatform) -> Self {
        match value {
            FfiPlatform::Windows => Self::Windows,
            FfiPlatform::Macos => Self::Macos,
            FfiPlatform::Linux => Self::Linux,
            FfiPlatform::Android => Self::Android,
            FfiPlatform::Ios => Self::Ios,
            FfiPlatform::Web => Self::Web,
            FfiPlatform::Other => Self::Other,
        }
    }
}

impl From<Platform> for FfiPlatform {
    fn from(value: Platform) -> Self {
        match value {
            Platform::Windows => Self::Windows,
            Platform::Macos => Self::Macos,
            Platform::Linux => Self::Linux,
            Platform::Android => Self::Android,
            Platform::Ios => Self::Ios,
            Platform::Web => Self::Web,
            Platform::Other => Self::Other,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiArtistCredit {
    pub id: String,
    pub name: String,
}

impl From<ArtistCredit> for FfiArtistCredit {
    fn from(value: ArtistCredit) -> Self {
        Self {
            id: value.id,
            name: value.name,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiContributor {
    pub role: String,
    pub sub_role: String,
    pub artist: FfiArtistCredit,
}

impl From<Contributor> for FfiContributor {
    fn from(value: Contributor) -> Self {
        Self {
            role: value.role,
            sub_role: value.sub_role,
            artist: value.artist.into(),
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub artist_id: String,
    pub artists: Vec<FfiArtistCredit>,
    pub album: String,
    pub album_id: String,
    pub duration: u32,
    pub track: u32,
    pub disc_number: u32,
    pub cover_art: String,
    pub suffix: String,
    pub content_type: String,
    pub bit_rate: u32,
    pub bit_depth: u32,
    pub sampling_rate: u32,
    pub size: u64,
    pub starred: String,
    pub user_rating: u8,
    #[uniffi(default = "")]
    pub album_artist: String,
    #[uniffi(default)]
    pub album_artists: Vec<FfiArtistCredit>,
    #[uniffi(default)]
    pub contributors: Vec<FfiContributor>,
}

impl From<Track> for FfiTrack {
    fn from(value: Track) -> Self {
        Self {
            id: value.id,
            title: value.title,
            artist: value.artist,
            artist_id: value.artist_id,
            artists: value.artists.into_iter().map(Into::into).collect(),
            album_artist: value.album_artist,
            album_artists: value.album_artists.into_iter().map(Into::into).collect(),
            contributors: value.contributors.into_iter().map(Into::into).collect(),
            album: value.album,
            album_id: value.album_id,
            duration: value.duration,
            track: value.track,
            disc_number: value.disc_number,
            cover_art: value.cover_art,
            suffix: value.suffix,
            content_type: value.content_type,
            bit_rate: value.bit_rate,
            bit_depth: value.bit_depth,
            sampling_rate: value.sampling_rate,
            size: value.size,
            starred: value.starred,
            user_rating: value.user_rating,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiAlbum {
    pub id: String,
    pub name: String,
    pub artist: String,
    pub artist_id: String,
    pub artists: Vec<FfiArtistCredit>,
    pub year: u32,
    pub song_count: u32,
    pub duration: u32,
    pub cover_art: String,
    pub genre: String,
    pub starred: String,
    pub created: String,
    pub tracks: Vec<FfiTrack>,
}

impl From<Album> for FfiAlbum {
    fn from(value: Album) -> Self {
        Self {
            id: value.id,
            name: value.name,
            artist: value.artist,
            artist_id: value.artist_id,
            artists: value.artists.into_iter().map(Into::into).collect(),
            year: value.year,
            song_count: value.song_count,
            duration: value.duration,
            cover_art: value.cover_art,
            genre: value.genre,
            starred: value.starred,
            created: value.created,
            tracks: value.tracks.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiArtist {
    pub id: String,
    pub name: String,
    pub album_count: u32,
    pub cover_art: String,
    pub starred: String,
    pub albums: Vec<FfiAlbum>,
}

impl From<Artist> for FfiArtist {
    fn from(value: Artist) -> Self {
        Self {
            id: value.id,
            name: value.name,
            album_count: value.album_count,
            cover_art: value.cover_art,
            starred: value.starred,
            albums: value.albums.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiArtistInfo {
    pub biography: String,
    pub music_brainz_id: String,
    pub last_fm_url: String,
    pub small_image_url: String,
    pub medium_image_url: String,
    pub large_image_url: String,
    pub similar_artists: Vec<FfiArtist>,
}

impl From<ArtistInfo> for FfiArtistInfo {
    fn from(value: ArtistInfo) -> Self {
        Self {
            biography: value.biography,
            music_brainz_id: value.music_brainz_id,
            last_fm_url: value.last_fm_url,
            small_image_url: value.small_image_url,
            medium_image_url: value.medium_image_url,
            large_image_url: value.large_image_url,
            similar_artists: value.similar_artist.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiPlaylist {
    pub id: String,
    pub name: String,
    pub comment: String,
    pub cover_art: String,
    pub owner: String,
    pub song_count: u32,
    pub duration: u32,
    pub changed: String,
    pub created: String,
    pub public: bool,
    pub tracks: Vec<FfiTrack>,
}

impl From<Playlist> for FfiPlaylist {
    fn from(value: Playlist) -> Self {
        Self {
            id: value.id,
            name: value.name,
            comment: value.comment,
            cover_art: value.cover_art,
            owner: value.owner,
            song_count: value.song_count,
            duration: value.duration,
            changed: value.changed,
            created: value.created,
            public: value.public,
            tracks: value.tracks.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiLibrary {
    pub albums: Vec<FfiAlbum>,
    pub artists: Vec<FfiArtist>,
    pub playlists: Vec<FfiPlaylist>,
}

impl From<Library> for FfiLibrary {
    fn from(value: Library) -> Self {
        Self {
            albums: value.albums.into_iter().map(Into::into).collect(),
            artists: value.artists.into_iter().map(Into::into).collect(),
            playlists: value.playlists.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiSearchResults {
    pub tracks: Vec<FfiTrack>,
    pub albums: Vec<FfiAlbum>,
    pub artists: Vec<FfiArtist>,
    pub playlists: Vec<FfiPlaylist>,
}

impl From<SearchResults> for FfiSearchResults {
    fn from(value: SearchResults) -> Self {
        Self {
            tracks: value.tracks.into_iter().map(Into::into).collect(),
            albums: value.albums.into_iter().map(Into::into).collect(),
            artists: value.artists.into_iter().map(Into::into).collect(),
            playlists: value.playlists.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiLyricsLine {
    pub start: Option<u64>,
    pub value: String,
}

impl From<LyricsLine> for FfiLyricsLine {
    fn from(value: LyricsLine) -> Self {
        Self {
            start: value.start,
            value: value.value,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiLyrics {
    pub synced: bool,
    pub lang: String,
    pub line: Vec<FfiLyricsLine>,
}

impl From<Lyrics> for FfiLyrics {
    fn from(value: Lyrics) -> Self {
        Self {
            synced: value.synced,
            lang: value.lang,
            line: value.line.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiRemotePlayQueue {
    pub tracks: Vec<FfiTrack>,
    pub current_index: Option<u32>,
    pub position_ms: u64,
    pub username: String,
    pub changed: String,
    pub changed_by: String,
}

impl From<RemotePlayQueue> for FfiRemotePlayQueue {
    fn from(value: RemotePlayQueue) -> Self {
        let current_index = value.resolved_current_index().map(|i| i as u32);
        Self {
            tracks: value.tracks.into_iter().map(Into::into).collect(),
            current_index,
            position_ms: value.position_ms,
            username: value.username,
            changed: value.changed,
            changed_by: value.changed_by,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiDeviceInfo {
    pub device_id: String,
    pub name: String,
    pub platform: FfiPlatform,
    pub last_seen_ms: u64,
}

impl From<DeviceInfo> for FfiDeviceInfo {
    fn from(value: DeviceInfo) -> Self {
        Self {
            device_id: value.device_id,
            name: value.name,
            platform: value.platform.into(),
            last_seen_ms: value.last_seen_ms,
        }
    }
}

#[derive(uniffi::Object)]
pub struct MuscxClient {
    server: Server,
}

#[uniffi::export]
impl MuscxClient {
    #[uniffi::constructor]
    pub fn new(
        address: String,
        username: String,
        secret: String,
        api_key: bool,
        name: String,
    ) -> Result<Self, MuscxCoreError> {
        let server = Server::new(&address, &username, &secret, api_key)?.with_name(&name);
        Ok(Self { server })
    }

    #[uniffi::constructor]
    pub fn from_session_json(session_json: String, now_secs: u64) -> Result<Self, MuscxCoreError> {
        let saved = SavedSession::decode(session_json.as_bytes(), now_secs)?;
        Ok(Self {
            server: Server::from_session(saved)?,
        })
    }

    pub fn saved_session_json(&self) -> Result<String, MuscxCoreError> {
        serde_json::to_string(&self.server.saved_session()).map_err(|e| core_err(e.to_string()))
    }

    pub fn name(&self) -> String {
        self.server.name()
    }

    pub fn address(&self) -> String {
        self.server.address().to_owned()
    }

    pub fn username(&self) -> Option<String> {
        self.server.username().map(str::to_owned)
    }

    pub fn ping(&self) -> Result<String, MuscxCoreError> {
        Ok(self.server.ping()?)
    }

    pub fn library(&self) -> Result<FfiLibrary, MuscxCoreError> {
        Ok(self.server.library()?.into())
    }
    pub fn albums(&self, kind: String, size: u32) -> Result<Vec<FfiAlbum>, MuscxCoreError> {
        Ok(self
            .server
            .albums(&kind, size)?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    pub fn album(&self, id: String) -> Result<FfiAlbum, MuscxCoreError> {
        Ok(self.server.album(&id)?.into())
    }

    pub fn playlist(&self, id: String) -> Result<FfiPlaylist, MuscxCoreError> {
        Ok(self.server.playlist(&id)?.into())
    }

    pub fn artist(&self, id: String) -> Result<FfiArtist, MuscxCoreError> {
        Ok(self.server.artist(&id)?.into())
    }

    pub fn artist_info(
        &self,
        id: String,
        count: u32,
        include_not_present: bool,
    ) -> Result<FfiArtistInfo, MuscxCoreError> {
        Ok(self
            .server
            .artist_info(&id, count, include_not_present)?
            .into())
    }

    pub fn song(&self, id: String) -> Result<FfiTrack, MuscxCoreError> {
        Ok(self.server.song(&id)?.into())
    }

    pub fn search(&self, query: String) -> Result<FfiSearchResults, MuscxCoreError> {
        Ok(self.server.search(&query)?.into())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn search_paged(
        &self,
        query: String,
        song_count: u32,
        song_offset: u32,
        album_count: u32,
        album_offset: u32,
        artist_count: u32,
        artist_offset: u32,
    ) -> Result<FfiSearchResults, MuscxCoreError> {
        Ok(self
            .server
            .search_paged(
                &query,
                song_count,
                song_offset,
                album_count,
                album_offset,
                artist_count,
                artist_offset,
            )?
            .into())
    }

    pub fn starred(&self) -> Result<FfiSearchResults, MuscxCoreError> {
        Ok(self.server.starred()?.into())
    }

    pub fn set_favorite(
        &self,
        id: String,
        starred: bool,
        kind: FfiFavoriteKind,
    ) -> Result<(), MuscxCoreError> {
        Ok(self.server.set_favorite(&id, starred, kind.into())?)
    }

    pub fn set_rating(&self, id: String, rating: u8) -> Result<(), MuscxCoreError> {
        Ok(self.server.set_rating(&id, rating)?)
    }

    pub fn scrobble(
        &self,
        id: String,
        time_ms: u64,
        submission: bool,
    ) -> Result<(), MuscxCoreError> {
        Ok(self.server.scrobble(&id, time_ms, submission)?)
    }

    pub fn create_playlist(
        &self,
        name: String,
        song_ids: Vec<String>,
    ) -> Result<FfiPlaylist, MuscxCoreError> {
        Ok(self.server.create_playlist(&name, &song_ids)?.into())
    }

    pub fn update_playlist(
        &self,
        playlist_id: String,
        name: Option<String>,
        comment: Option<String>,
        public: Option<bool>,
        song_ids_to_add: Vec<String>,
        song_indices_to_remove: Vec<u32>,
    ) -> Result<(), MuscxCoreError> {
        let update = PlaylistUpdate {
            name,
            comment,
            public,
            song_ids_to_add,
            song_indices_to_remove: song_indices_to_remove
                .into_iter()
                .map(|i| i as usize)
                .collect(),
        };
        Ok(self.server.update_playlist(&playlist_id, &update)?)
    }

    pub fn delete_playlist(&self, id: String) -> Result<(), MuscxCoreError> {
        Ok(self.server.delete_playlist(&id)?)
    }

    pub fn lyrics(
        &self,
        track_id: String,
        artist: String,
        title: String,
        use_song_lyrics: bool,
    ) -> Result<Vec<FfiLyrics>, MuscxCoreError> {
        let track = Track {
            id: track_id,
            artist,
            title,
            ..Track::default()
        };
        Ok(self
            .server
            .lyrics(&track, use_song_lyrics)?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    pub fn supports_index_based_queue(&self) -> bool {
        self.server.supports_index_based_queue()
    }

    pub fn save_play_queue(
        &self,
        track_ids: Vec<String>,
        current_index: Option<u32>,
        position_ms: u64,
        use_index_based: bool,
    ) -> Result<(), MuscxCoreError> {
        Ok(self.server.save_play_queue(
            &track_ids,
            current_index.map(|i| i as usize),
            position_ms,
            use_index_based,
        )?)
    }

    pub fn play_queue(
        &self,
        use_index_based: bool,
    ) -> Result<Option<FfiRemotePlayQueue>, MuscxCoreError> {
        Ok(self.server.play_queue(use_index_based)?.map(Into::into))
    }

    pub fn stream_url(
        &self,
        id: String,
        format: String,
        max_bit_rate: u32,
    ) -> Result<String, MuscxCoreError> {
        let bitrate = max_bit_rate.to_string();
        let params: Vec<(&str, &str)> = if max_bit_rate == 0 {
            vec![("id", &id), ("format", &format)]
        } else {
            vec![("id", &id), ("format", &format), ("maxBitRate", &bitrate)]
        };
        Ok(self.server.url("stream", &params)?.to_string())
    }

    pub fn download_url(&self, id: String) -> Result<String, MuscxCoreError> {
        Ok(self.server.download_url(&id)?.to_string())
    }

    pub fn cover_art_url(&self, id: String, size: u32) -> Result<String, MuscxCoreError> {
        let size = size.to_string();
        Ok(self
            .server
            .url("getCoverArt", &[("id", &id), ("size", &size)])?
            .to_string())
    }

    pub fn cover_art(&self, id: String) -> Result<Vec<u8>, MuscxCoreError> {
        Ok(self.server.cover(&id)?)
    }
}

/// Wrapper over `muscx_core::connect::ConnectSession` for Kotlin/Swift clients.
/// Exchanges the same JSON wire format as `muscx-desktop` and `muscx-relay`.
#[derive(uniffi::Object)]
pub struct MuscxConnect {
    session: Mutex<ConnectSession>,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiPlaybackState {
    pub revision: u64,
    pub active_device_id: String,
    pub playing: bool,
    pub position_ms: u64,
    pub current_index: Option<u32>,
    pub track_ids: Vec<String>,
    pub shuffle: bool,
    pub repeat: String,
    pub volume: u32,
}
impl From<PlaybackState> for FfiPlaybackState {
    fn from(s: PlaybackState) -> Self {
        Self {
            revision: s.revision,
            active_device_id: s.active_device_id,
            playing: s.playing,
            position_ms: s.position_ms,
            current_index: s.current_index.map(|i| i as u32),
            track_ids: s.track_ids,
            shuffle: s.shuffle,
            repeat: match s.repeat {
                RepeatMode::Off => "off",
                RepeatMode::All => "all",
                RepeatMode::One => "one",
            }
            .into(),
            volume: s.volume,
        }
    }
}
#[derive(Clone, Debug, uniffi::Enum)]
pub enum FfiRemoteAction {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    Seek { position_ms: u64 },
    SetVolume { volume: u32 },
    SetShuffle { enabled: bool },
    SetRepeat { mode: String },
}
impl From<RemoteAction> for FfiRemoteAction {
    fn from(a: RemoteAction) -> Self {
        match a {
            RemoteAction::Play => Self::Play,
            RemoteAction::Pause => Self::Pause,
            RemoteAction::Toggle => Self::Toggle,
            RemoteAction::Next => Self::Next,
            RemoteAction::Previous => Self::Previous,
            RemoteAction::Seek { position_ms } => Self::Seek { position_ms },
            RemoteAction::SetVolume { volume } => Self::SetVolume { volume },
            RemoteAction::SetShuffle { enabled } => Self::SetShuffle { enabled },
            RemoteAction::SetRepeat { mode } => Self::SetRepeat {
                mode: match mode {
                    RepeatMode::Off => "off",
                    RepeatMode::All => "all",
                    RepeatMode::One => "one",
                }
                .into(),
            },
        }
    }
}
#[derive(Clone, Debug, uniffi::Enum)]
pub enum FfiConnectEvent {
    None,
    DevicesUpdated {
        devices: Vec<FfiDeviceInfo>,
    },
    RemoteStateUpdated {
        state: FfiPlaybackState,
    },
    LocalPlaybackGranted {
        state: FfiPlaybackState,
    },
    TransferReceived {
        transfer_id: String,
        from_device_id: String,
        autoplay: bool,
        state: FfiPlaybackState,
        estimated_position_ms: u64,
    },
    TransferAcknowledged {
        transfer_id: String,
        device_id: String,
    },
    TransferFailed {
        transfer_id: String,
        device_id: String,
        reason: String,
    },
    TransferRejected {
        transfer_id: String,
        reason: String,
    },
    ControlReceived {
        action: FfiRemoteAction,
    },
    Error {
        message: String,
    },
}
impl From<ConnectEvent> for FfiConnectEvent {
    fn from(e: ConnectEvent) -> Self {
        match e {
            ConnectEvent::None => Self::None,
            ConnectEvent::DevicesUpdated(devices) => Self::DevicesUpdated {
                devices: devices.into_iter().map(Into::into).collect(),
            },
            ConnectEvent::RemoteStateUpdated(state) => Self::RemoteStateUpdated {
                state: state.into(),
            },
            ConnectEvent::LocalPlaybackGranted(state) => Self::LocalPlaybackGranted {
                state: state.into(),
            },
            ConnectEvent::TransferReceived {
                transfer_id,
                from_device_id,
                autoplay,
                state,
                estimated_position_ms,
            } => Self::TransferReceived {
                transfer_id,
                from_device_id,
                autoplay,
                state: state.into(),
                estimated_position_ms,
            },
            ConnectEvent::TransferAcknowledged {
                transfer_id,
                device_id,
            } => Self::TransferAcknowledged {
                transfer_id,
                device_id,
            },
            ConnectEvent::TransferFailed {
                transfer_id,
                device_id,
                reason,
            } => Self::TransferFailed {
                transfer_id,
                device_id,
                reason,
            },
            ConnectEvent::TransferRejected {
                transfer_id,
                reason,
            } => Self::TransferRejected {
                transfer_id,
                reason,
            },
            ConnectEvent::ControlReceived { action, .. } => Self::ControlReceived {
                action: action.into(),
            },
            ConnectEvent::Error(message) => Self::Error { message },
        }
    }
}

#[uniffi::export]
impl MuscxConnect {
    #[uniffi::constructor]
    pub fn new(device_id: String, name: String, platform: FfiPlatform) -> Self {
        Self {
            session: Mutex::new(ConnectSession::new(device_id, name, platform.into())),
        }
    }

    pub fn register_json(&self) -> Result<String, MuscxCoreError> {
        let session = self.session.lock().map_err(|_| core_err("Lock poisoned"))?;
        serde_json::to_string(&session.register_message()).map_err(|e| core_err(e.to_string()))
    }

    pub fn other_devices(&self) -> Vec<FfiDeviceInfo> {
        let Ok(session) = self.session.lock() else {
            return Vec::new();
        };
        session
            .other_devices()
            .into_iter()
            .cloned()
            .map(Into::into)
            .collect()
    }

    pub fn is_local_active(&self) -> bool {
        self.session
            .lock()
            .map(|s| s.is_local_active())
            .unwrap_or(false)
    }

    pub fn connected(&self) -> Result<(), MuscxCoreError> {
        self.session
            .lock()
            .map_err(|_| core_err("Lock poisoned"))?
            .connected();
        Ok(())
    }
    pub fn disconnected(&self) -> Result<(), MuscxCoreError> {
        self.session
            .lock()
            .map_err(|_| core_err("Lock poisoned"))?
            .disconnected();
        Ok(())
    }
    pub fn incoming_is_current(&self, transfer_id: String) -> bool {
        self.session
            .lock()
            .map(|s| s.incoming_is_current(&transfer_id))
            .unwrap_or(false)
    }
    pub fn can_persist_queue(&self) -> bool {
        self.session
            .lock()
            .map(|s| s.can_persist_queue())
            .unwrap_or(false)
    }
    pub fn cancel_incoming_json(&self) -> Result<Option<String>, MuscxCoreError> {
        let msg = self
            .session
            .lock()
            .map_err(|_| core_err("Lock poisoned"))?
            .cancel_incoming();
        msg.map(|m| serde_json::to_string(&m).map_err(|e| core_err(e.to_string())))
            .transpose()
    }
    pub fn transfer_ready_json(
        &self,
        transfer_id: String,
    ) -> Result<Option<String>, MuscxCoreError> {
        self.session
            .lock()
            .map_err(|_| core_err("Lock poisoned"))?
            .transfer_ready(&transfer_id)
            .map(|m| serde_json::to_string(&m).map_err(|e| core_err(e.to_string())))
            .transpose()
    }
    pub fn claim_local_state_json(
        &self,
        state_json: String,
        now_ms: u64,
    ) -> Result<String, MuscxCoreError> {
        let state: PlaybackState =
            serde_json::from_str(&state_json).map_err(|e| core_err(e.to_string()))?;
        state.validate().map_err(core_err)?;
        let msg = self
            .session
            .lock()
            .map_err(|_| core_err("Lock poisoned"))?
            .claim_local_state(state, now_ms);
        serde_json::to_string(&msg).map_err(|e| core_err(e.to_string()))
    }
    pub fn apply_incoming(
        &self,
        message_json: String,
        now_ms: u64,
    ) -> Result<FfiConnectEvent, MuscxCoreError> {
        Ok(self.apply_message(&message_json, now_ms)?.into())
    }

    pub fn publish_local_state_json(
        &self,
        state_json: String,
        now_ms: u64,
    ) -> Result<String, MuscxCoreError> {
        let state: PlaybackState =
            serde_json::from_str(&state_json).map_err(|e| core_err(e.to_string()))?;
        state.validate().map_err(core_err)?;
        let mut session = self.session.lock().map_err(|_| core_err("Lock poisoned"))?;
        let msg = session.publish_local_state(state, now_ms);
        serde_json::to_string(&msg).map_err(|e| core_err(e.to_string()))
    }

    pub fn prepare_transfer_json(
        &self,
        target_device_id: String,
        state_json: String,
        autoplay: bool,
        now_ms: u64,
    ) -> Result<String, MuscxCoreError> {
        let state: PlaybackState =
            serde_json::from_str(&state_json).map_err(|e| core_err(e.to_string()))?;
        state.validate().map_err(core_err)?;
        let mut session = self.session.lock().map_err(|_| core_err("Lock poisoned"))?;
        let msg = session.prepare_transfer(target_device_id, state, autoplay, now_ms);
        serde_json::to_string(&msg).map_err(|e| core_err(e.to_string()))
    }

    /// Apply a raw JSON `ServerMessage` from the relay and return a JSON summary
    /// describing the resulting `ConnectEvent`.
    pub fn apply_incoming_json(
        &self,
        message_json: String,
        now_ms: u64,
    ) -> Result<String, MuscxCoreError> {
        let event = self.apply_message(&message_json, now_ms)?;
        let value = match event {
            ConnectEvent::None => serde_json::json!({ "event": "none" }),
            ConnectEvent::DevicesUpdated(devices) => {
                serde_json::json!({ "event": "devices_updated", "devices": devices })
            }
            ConnectEvent::RemoteStateUpdated(state) => {
                serde_json::json!({ "event": "remote_state_updated", "state": state })
            }
            ConnectEvent::LocalPlaybackGranted(state) => {
                serde_json::json!({"event":"local_playback_granted","state":state})
            }
            ConnectEvent::TransferReceived {
                transfer_id,
                from_device_id,
                autoplay,
                state,
                estimated_position_ms,
            } => serde_json::json!({
                "event": "transfer_received",
                "transfer_id": transfer_id,
                "from_device_id": from_device_id,
                "autoplay": autoplay,
                "state": state,
                "estimated_position_ms": estimated_position_ms,
            }),
            ConnectEvent::TransferAcknowledged {
                transfer_id,
                device_id,
            } => serde_json::json!({
                "event": "transfer_ack",
                "transfer_id": transfer_id,
                "device_id": device_id,
            }),
            ConnectEvent::TransferFailed {
                transfer_id,
                device_id,
                reason,
            } => serde_json::json!({
                "event": "transfer_failed",
                "transfer_id": transfer_id,
                "device_id": device_id,
                "reason": reason,
            }),
            ConnectEvent::ControlReceived {
                from_device_id,
                action,
            } => serde_json::json!({
                "event": "control_received",
                "from_device_id": from_device_id,
                "action": action,
            }),
            ConnectEvent::TransferRejected {
                transfer_id,
                reason,
            } => {
                serde_json::json!({"event":"transfer_rejected","transfer_id":transfer_id,"reason":reason})
            }
            ConnectEvent::Error(message) => {
                serde_json::json!({ "event": "error", "message": message })
            }
        };
        serde_json::to_string(&value).map_err(|e| core_err(e.to_string()))
    }
}

impl MuscxConnect {
    fn apply_message(&self, json: &str, now_ms: u64) -> Result<ConnectEvent, MuscxCoreError> {
        if json.len() > muscx_core::connect::MAX_MESSAGE_BYTES {
            return Err(core_err("Connect message is too large"));
        }
        let msg: ServerMessage = serde_json::from_str(json).map_err(|e| core_err(e.to_string()))?;
        Ok(self
            .session
            .lock()
            .map_err(|_| core_err("Lock poisoned"))?
            .apply_incoming(msg, now_ms))
    }
}

#[uniffi::export]
pub fn cover_color_rgb(bytes: Vec<u8>) -> Option<u32> {
    artwork::cover_color(&bytes)
}

#[uniffi::export]
pub fn last_fm_url(artist: String, album: Option<String>) -> Option<String> {
    sharing::last_fm(&artist, album.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_incoming_apis_bound_messages_before_parsing() {
        let session = MuscxConnect::new("pc".into(), "PC".into(), FfiPlatform::Windows);
        let json = format!(
            r#"{{"type":"pong","sent_at_ms":0}}{}"#,
            " ".repeat(muscx_core::connect::MAX_MESSAGE_BYTES)
        );
        for result in [
            session.apply_incoming(json.clone(), 0).map(|_| ()),
            session.apply_incoming_json(json, 0).map(|_| ()),
        ] {
            assert_eq!(
                result.unwrap_err().to_string(),
                "Connect message is too large"
            );
        }
    }
    #[test]
    fn track_conversion_retains_album_artists_and_contributors() {
        let track: Track = serde_json::from_str(r#"{"id":"song","title":"Song","albumArtist":"Album Artist","albumArtists":[{"id":"a","name":"Album Artist"}],"contributors":[{"role":"composer","subRole":"piano","artist":{"id":"c","name":"Composer"}}]}"#).unwrap();
        let ffi: FfiTrack = track.into();
        assert_eq!(ffi.album_artist, "Album Artist");
        assert_eq!(ffi.album_artists[0].id, "a");
        assert_eq!(ffi.contributors[0].role, "composer");
        assert_eq!(ffi.contributors[0].sub_role, "piano");
        assert_eq!(ffi.contributors[0].artist.name, "Composer");
    }
    #[test]
    fn exported_client_preserves_authentication_and_rejects_invalid_sessions() {
        let client = MuscxClient::new(
            "https://example.test/music".into(),
            "listener".into(),
            "synthetic".into(),
            false,
            "Music".into(),
        )
        .unwrap();
        let json = client.saved_session_json().unwrap();
        assert!(!json.contains("synthetic"));
        let restored = MuscxClient::from_session_json(json, muscx_core::session::now()).unwrap();
        assert_eq!(
            restored.stream_url("a b".into(), "raw".into(), 0).unwrap(),
            client.stream_url("a b".into(), "raw".into(), 0).unwrap()
        );
        assert!(MuscxClient::from_session_json("invalid".into(), 0).is_err());
    }
    #[test]
    fn typed_events_preserve_duplicate_indices_and_wait_for_committed_ownership() {
        let phone = MuscxConnect::new("phone".into(), "Phone".into(), FfiPlatform::Android);
        phone.connected().unwrap();
        assert!(!phone.can_persist_queue());
        let source = PlaybackState {
            revision: 1,
            active_device_id: "pc".into(),
            ..Default::default()
        };
        let event = phone
            .apply_incoming(
                serde_json::to_string(&ServerMessage::State { state: source }).unwrap(),
                100,
            )
            .unwrap();
        assert!(matches!(event, FfiConnectEvent::RemoteStateUpdated { .. }));
        let state = PlaybackState {
            revision: 2,
            active_device_id: "phone".into(),
            track_ids: vec!["a".into(), "a".into()],
            current_index: Some(1),
            position_ms: 12_000,
            ..Default::default()
        };
        let event = phone
            .apply_incoming(
                serde_json::to_string(&ServerMessage::Transfer {
                    transfer_id: "tx".into(),
                    from_device_id: "pc".into(),
                    autoplay: true,
                    state: state.clone(),
                })
                .unwrap(),
                900,
            )
            .unwrap();
        assert!(
            matches!(event,FfiConnectEvent::TransferReceived{state,estimated_position_ms:12_000,..}if state.current_index==Some(1))
        );
        assert!(!phone.is_local_active());
        assert!(phone.transfer_ready_json("tx".into()).unwrap().is_some());
        let committed = PlaybackState {
            revision: 3,
            playing: true,
            ..state
        };
        phone
            .apply_incoming(
                serde_json::to_string(&ServerMessage::State { state: committed }).unwrap(),
                1000,
            )
            .unwrap();
        assert!(phone.is_local_active());
        assert!(!phone.incoming_is_current("tx".into()));
        assert!(phone.transfer_ready_json("tx".into()).unwrap().is_none());
    }
}
