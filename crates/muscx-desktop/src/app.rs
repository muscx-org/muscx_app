use crate::{
    artwork::{ArtworkRequests, cover_color, gpui_image_format},
    audio::Audio,
    connect_client::{ConnectClient, ConnectTransportEvent},
    input::TextInput,
    layout::{PanelDrag, PanelLayout},
    model::*,
    persistence::QueueWriter,
    playback::PlaybackGuard,
    server::{RemotePlayQueue, Server},
};
use gpui::{prelude::*, *};
use muscx_core::connect::{
    ClientMessage, ConnectEvent, ConnectSession, Platform, PlaybackState, RemoteAction, RepeatMode,
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

pub struct QueueSnapshot {
    pub server: Server,
    pub track_ids: Vec<String>,
    pub current: Option<usize>,
    pub position_ms: u64,
    pub index_based: Option<bool>,
}

#[cfg(test)]
mod controller_tests {
    use super::{
        AudioLoad, ConnectTransportEvent, Library, Muscx, Page, PlaybackState, RemotePlayQueue,
        Reply, Server,
    };
    use gpui::{AppContext, Application};
    use std::{
        sync::mpsc,
        time::{Duration, Instant},
    };
    #[test]
    #[ignore = "requires the native Windows GPUI event loop; isolated state and synthetic workers"]
    fn release_review_rejections_and_queue_edits_preserve_newer_state() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        Application::new().run(move |cx| {
            let view = cx.new(|cx| {
                Muscx::new_with_store(cx, crate::state_store::StateStore::at(path), false)
            });
            view.update(cx, |s, cx| {
                let tracks = s.library.tracks[..3].to_vec();
                s.queue.replace(
                    vec![
                        tracks[0].clone(),
                        tracks[1].clone(),
                        tracks[0].clone(),
                        tracks[2].clone(),
                    ],
                    2,
                );
                let remote = RemotePlayQueue {
                    tracks: s.queue.tracks.clone(),
                    ..Default::default()
                };
                let generation = s.queue_generation;
                s.progress = 17.;
                s.move_queue_entry(3, 1);
                s.tx.try_send((
                    s.epoch,
                    Reply::QueueLoaded {
                        generation,
                        index_based: false,
                        result: Ok(Some(remote)),
                    },
                ))
                .unwrap();
                s.tx.try_send((
                    s.epoch,
                    Reply::QueueSaved {
                        generation,
                        index_based: false,
                        silent: true,
                        result: Ok(Some(4)),
                    },
                ))
                .unwrap();
                s.tick(cx);
                assert_eq!(s.queue.tracks[1].id, tracks[2].id);
                assert_eq!(s.queue.current, Some(3));
                assert_eq!(s.progress, 17.);
                assert!(s.queue_dirty);

                let playlist = s.library.playlists[0].clone();
                s.playlist_dialog = Some(crate::library_editor::PlaylistDialog::Edit(Box::new(
                    playlist.clone(),
                )));
                s.playlist_name
                    .update(cx, |input, cx| input.set("Retained draft", cx));
                s.server = Some(
                    Server::new("http://127.0.0.1:9/", "synthetic", "synthetic", false).unwrap(),
                );
                // Hold every worker, including an accepted playlist write, then fill its backlog.
                let (entered, entries) = mpsc::channel();
                let mut release = Vec::new();
                s.playlist_write_pending = true;
                for index in 0..8 {
                    let (tx, rx) = mpsc::channel::<()>();
                    release.push(tx);
                    let entered = entered.clone();
                    let id = playlist.id.clone();
                    assert!(s.work(move || {
                        entered.send(()).unwrap();
                        let _ = rx.recv();
                        if index == 0 {
                            Reply::PlaylistWritten {
                                id: Some(id),
                                result: Err("synthetic write failure".into()),
                            }
                        } else {
                            Reply::SessionSaved(Ok(()))
                        }
                    }));
                }
                for _ in 0..8 {
                    entries.recv_timeout(Duration::from_secs(5)).unwrap();
                }
                for _ in 0..64 {
                    assert!(s.work(|| Reply::SessionSaved(Ok(()))));
                }
                s.catalog_loading = true;
                s.request_album_page(0); // rejected read must not release the accepted write
                assert!(!s.catalog_loading);
                assert!(s.playlist_write_pending);
                s.save_playlist_dialog(cx);
                assert!(s.playlist_write_pending);
                assert!(s.playlist_error.is_none());
                s.tick(cx);
                assert!(s.playlist_write_pending);
                drop(release);
                let deadline = Instant::now() + Duration::from_secs(10);
                while s.playlist_write_pending && Instant::now() < deadline {
                    s.tick(cx);
                    std::thread::yield_now();
                }
                assert!(!s.playlist_write_pending);
                assert!(s.playlist_dialog.is_some());
                assert_eq!(s.playlist_name.read(cx).content.as_str(), "Retained draft");
                assert!(
                    s.playlist_error
                        .as_ref()
                        .unwrap()
                        .contains("synthetic write failure")
                );

                // A rejected mutation itself releases its guard immediately and retains its draft.
                // A disconnected pool deterministically rejects without contacting any server.
                s.workers = crate::workers::Workers::disconnected();
                s.save_playlist_dialog(cx);
                assert!(!s.playlist_write_pending);
                assert!(s.playlist_dialog.is_some());
                assert!(
                    s.playlist_error
                        .as_ref()
                        .unwrap()
                        .contains("request queue is full")
                );
                assert_eq!(s.playlist_name.read(cx).content.as_str(), "Retained draft");
                s.server = None;
            });
            cx.quit();
        });
    }
    #[test]
    #[ignore = "requires the native Windows GPUI event loop; temporary demo state only"]
    fn player_panels_preserve_main_page_and_collection_play_respects_shuffle() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        Application::new().run(move |cx| {
            let view = cx.new(|cx| {
                Muscx::new_with_store(cx, crate::state_store::StateStore::at(path), false)
            });
            view.update(cx, |s, cx| {
                let tracks = s.library.tracks.clone();
                s.navigate(Page::Albums, cx);
                let history = s.history.clone();
                s.detail_scroll
                    .set_offset(gpui::point(gpui::px(0.), gpui::px(-137.)));
                let offset = s.detail_scroll.offset();
                let sizes = s.panel_layout.sizes(1408., true);
                s.navigate(Page::Playing, cx);
                assert!(s.queue_open);
                assert_eq!(s.page, Page::Albums);
                assert_eq!(s.history, history);
                assert_eq!(s.detail_scroll.offset(), offset);
                s.toggle_page(Page::Playing, cx);
                assert!(!s.queue_open);
                s.toggle_page(Page::Lyrics, cx);
                assert!(s.lyrics_expanded);
                assert_eq!(s.page, Page::Albums);
                assert_eq!(s.history, history);
                assert_eq!(s.detail_scroll.offset(), offset);
                assert_eq!(s.panel_layout.sizes(1408., true).middle, sizes.middle);
                s.shuffle = false;
                s.play_collection(tracks.clone());
                assert!(!s.queue_open);
                assert!(
                    s.queue
                        .tracks
                        .iter()
                        .map(|t| &t.id)
                        .eq(tracks.iter().map(|t| &t.id))
                );
                s.shuffle = true;
                s.play_collection(tracks.clone());
                assert!(crate::playback::same_collection(&s.queue.tracks, &tracks));
                let shuffled: Vec<_> = s.queue.tracks.iter().map(|t| t.id.clone()).collect();
                s.toggle_collection_play(tracks.clone());
                assert!(!s.playing);
                assert_eq!(
                    s.queue
                        .tracks
                        .iter()
                        .map(|t| t.id.clone())
                        .collect::<Vec<_>>(),
                    shuffled
                );
                // A subsequent ordered Play restores source order after shuffle is disabled.
                s.shuffle = false;
                if s.collection_matches(&tracks) {
                    s.queue.tracks.reverse();
                }
                s.toggle_collection_play(tracks.clone());
                assert!(s.playing);
                assert!(
                    s.queue
                        .tracks
                        .iter()
                        .map(|t| &t.id)
                        .eq(tracks.iter().map(|t| &t.id))
                );
                s.queue.current = Some(3);
                let played: Vec<_> = s.queue.tracks[..4].iter().map(|t| t.id.clone()).collect();
                s.toggle_shuffle();
                assert_eq!(s.queue.current, Some(3));
                assert_eq!(
                    s.queue.tracks[..4]
                        .iter()
                        .map(|t| t.id.clone())
                        .collect::<Vec<_>>(),
                    played
                );
                // Metadata replies for a previous song must not replace current lyrics.
                s.tick(cx);
                let old_id = s.queue.now().unwrap().id.clone();
                s.queue.current = Some(4);
                s.tx.try_send((
                    s.epoch,
                    Reply::NowPlayingLyrics {
                        track_id: old_id,
                        result: Ok(vec![super::Lyrics {
                            line: vec![super::LyricsLine {
                                value: "stale".into(),
                                ..Default::default()
                            }],
                            ..Default::default()
                        }]),
                    },
                ))
                .unwrap();
                s.tick(cx);
                assert!(s.now_playing_lyrics.is_empty());
                let current = s.queue.now().unwrap().id.clone();
                let generation = s.queue_generation;
                s.clear_upcoming();
                assert_eq!(s.queue.now().unwrap().id, current);
                assert_eq!(s.queue.tracks.len(), s.queue.current.unwrap() + 1);
                assert!(s.playing);
                assert!(s.queue_generation > generation);
            });
            cx.quit();
        });
    }
    #[test]
    #[ignore = "requires the native Windows GPUI event loop; uses only temporary state and synthetic accounts"]
    fn desktop_controller_rejects_late_work_and_preserves_pause_and_account_boundaries() {
        let dir = tempfile::tempdir().unwrap_or_else(|_| panic!("synthetic setup or reply failed"));
        let path = dir.path().join("state.json");
        Application::new().run(move |cx| {
            let view = cx.new(|cx| {
                Muscx::new_with_store(cx, crate::state_store::StateStore::at(path), false)
            });
            view.update(cx, |s, cx| {
                assert!(!s.busy);
                let tracks = s.library.albums[0].tracks.clone();
                // Queue reordering must follow the active occurrence, even for duplicates.
                s.queue.replace(
                    vec![tracks[0].clone(), tracks[1].clone(), tracks[0].clone()],
                    2,
                );
                s.progress = 17.;
                s.move_queue_entry(2, 0);
                assert_eq!(s.queue.current, Some(0));
                assert_eq!(s.progress, 17.);
                assert!(!s.playing);
                s.set_queue_open(false);
                assert_eq!(s.queue_preference, Some(false));
                s.reset_layout();
                assert!(!s.queue_open);
                assert_eq!(s.queue_preference, None);
                // Failed writes retain the draft and do not change the visible server playlist.
                let original = s.library.playlists[0].clone();
                s.playlist_dialog = Some(crate::library_editor::PlaylistDialog::Edit(Box::new(
                    original.clone(),
                )));
                s.playlist_write_pending = true;
                s.tx.try_send((
                    s.epoch,
                    Reply::PlaylistWritten {
                        id: Some(original.id.clone()),
                        result: Err("permission denied".into()),
                    },
                ))
                .unwrap();
                s.tick(cx);
                assert!(!s.playlist_write_pending);
                assert!(s.playlist_dialog.is_some());
                assert!(
                    s.playlist_error
                        .as_ref()
                        .is_some_and(|e| e.contains("permission denied"))
                );
                assert_eq!(s.library.playlists[0].name, original.name);
                s.playlist_dialog = None;
                s.playlist_error = None;
                // Track removal is contextual and cannot change playback/favorite state.
                s.page = Page::Playlist(original.id.clone());
                s.context_track = Some(original.tracks[0].clone());
                s.context_track_row = Some(0);
                assert!(
                    s.menu_entries()
                        .iter()
                        .any(|(label, _)| label == "Remove from this playlist")
                );
                s.context_track = None;
                s.context_track_row = None;
                assert_eq!(s.menu_entries()[0].0, "Edit details");
                let queue_before: Vec<_> = s.queue.tracks.iter().map(|t| t.id.clone()).collect();
                let favorites_before = s.favorites.clone();
                s.playlist_write_pending = true;
                s.tx.try_send((
                    s.epoch,
                    Reply::PlaylistTrackRemoved {
                        id: original.id.clone(),
                        result: Err("permission denied".into()),
                    },
                ))
                .unwrap();
                s.tick(cx);
                assert!(!s.playlist_write_pending);
                assert_eq!(s.library.playlists[0].tracks.len(), original.tracks.len());
                assert!(s.status.contains("not confirmed"));
                s.remove_playlist_track(
                    crate::library_editor::PlaylistRemoval::new(&original, 0).unwrap(),
                    cx,
                );
                assert_eq!(
                    s.library.playlists[0].tracks.len(),
                    original.tracks.len() - 1
                );
                assert_eq!(
                    s.queue
                        .tracks
                        .iter()
                        .map(|t| t.id.clone())
                        .collect::<Vec<_>>(),
                    queue_before
                );
                assert_eq!(s.favorites, favorites_before);
                assert_eq!(s.progress, 17.);
                // Details edits preserve song occurrences and other playlist metadata.
                let before_details = s.library.playlists[0].clone();
                s.playlist_dialog = Some(crate::library_editor::PlaylistDialog::Edit(Box::new(
                    before_details.clone(),
                )));
                s.playlist_name
                    .update(cx, |input, cx| input.set("  Renamed playlist  ", cx));
                s.playlist_comment.update(cx, |input, cx| {
                    input.set("First line 😀\nSecond line 漢字", cx)
                });
                s.save_playlist_dialog(cx);
                let saved = s
                    .library
                    .playlists
                    .iter()
                    .find(|p| p.id == original.id)
                    .unwrap();
                assert_eq!(saved.name, "Renamed playlist");
                assert_eq!(saved.comment, "First line 😀\nSecond line 漢字");
                assert_eq!(saved.owner, before_details.owner);
                assert_eq!(saved.public, before_details.public);
                assert_eq!(saved.cover_art, before_details.cover_art);
                assert_eq!(
                    saved.tracks.iter().map(|t| &t.id).collect::<Vec<_>>(),
                    before_details
                        .tracks
                        .iter()
                        .map(|t| &t.id)
                        .collect::<Vec<_>>()
                );
                assert_eq!(saved.song_count, before_details.song_count);
                assert_eq!(saved.duration, before_details.duration);
                assert!(s.playlist_dialog.is_none());
                // Paused removal and empty enqueue operate through actual shell methods.
                s.clear_queue();
                s.enqueue(tracks[..2].to_vec(), false);
                assert_eq!(s.queue.current, Some(0));
                assert!(!s.playing);
                s.remove_queue(0);
                assert!(!s.playing);
                assert_eq!(s.queue.tracks.len(), 1);
                // A pending load honors Pause, rather than reloading or unpausing later.
                let generation = s.playback.invalidate();
                s.audio_load = Some(AudioLoad {
                    generation,
                    path: "synthetic".into(),
                    position: 0.,
                    autoplay: true,
                    started: Instant::now(),
                    loaded: false,
                    seek_sent: false,
                });
                s.toggle_play();
                assert!(!s.audio_load.as_ref().unwrap().autoplay);
                // Delayed restore cannot resurrect a queue cleared after the request.
                let old = s.queue_generation;
                s.clear_queue();
                s.tx.try_send((
                    s.epoch,
                    Reply::QueueLoaded {
                        generation: old,
                        index_based: false,
                        result: Ok(Some(RemotePlayQueue {
                            tracks: tracks.clone(),
                            ..Default::default()
                        })),
                    },
                ))
                .unwrap_or_else(|_| panic!("synthetic setup or reply failed"));
                s.tick(cx);
                assert!(s.queue.tracks.is_empty());
                // A remote takeover revokes an ordinary pending local audio load.
                let generation = s.playback.invalidate();
                s.playback.bind_entry(Some(42));
                s.audio_load = Some(AudioLoad {
                    generation,
                    path: "synthetic".into(),
                    position: 0.,
                    autoplay: true,
                    started: Instant::now(),
                    loaded: false,
                    seek_sent: false,
                });
                let (tx, rx) = mpsc::sync_channel(4);
                s.connect_rx = Some(rx);
                s.connect_connected = true;
                tx.send(ConnectTransportEvent::Message(
                    muscx_core::connect::ServerMessage::State {
                        state: PlaybackState {
                            revision: 1,
                            active_device_id: "phone".into(),
                            track_ids: vec!["track".into()],
                            current_index: Some(0),
                            ..Default::default()
                        },
                    },
                ))
                .unwrap_or_else(|_| panic!("synthetic setup or reply failed"));
                s.tick(cx);
                assert!(s.audio_load.is_none());
                assert!(!s.playback.complete(42));
                assert!(!s.playing);
                // Receiver closure alone must transition the UI out of Connected.
                drop(tx);
                s.relay_wants_connected = false;
                s.tick(cx);
                assert!(!s.connect_connected);
                assert!(s.connect_rx.is_none());
                // A committed account change resets room ownership and navigation.
                s.connect_connected = true;
                s.history.push(Page::Album("old-account-id".into()));
                s.search.update(cx, |i, cx| i.set("old query", cx));
                let server = Server::new("http://127.0.0.1:9/", "synthetic", "synthetic", false)
                    .unwrap_or_else(|_| panic!("synthetic setup or reply failed"));
                s.tx.try_send((s.epoch, Reply::Library(Ok((server, Library::default())))))
                    .unwrap_or_else(|_| panic!("synthetic setup or reply failed"));
                s.tick(cx);
                assert!(!s.connect_connected);
                assert!(s.connect_session.active_device_id.is_none());
                assert!(s.search.read(cx).content.is_empty());
                assert!(
                    !s.history
                        .iter()
                        .any(|p| matches!(p, Page::Album(id) if id == "old-account-id"))
                );
                // A paused restore may load local state without claiming remote playback.
                s.connect_session.active_device_id = Some("phone".into());
                let generation = s.queue_generation;
                s.tx.try_send((
                    s.epoch,
                    Reply::QueueLoaded {
                        generation,
                        index_based: false,
                        result: Ok(Some(RemotePlayQueue {
                            tracks,
                            position_ms: 1000,
                            ..Default::default()
                        })),
                    },
                ))
                .unwrap_or_else(|_| panic!("synthetic setup or reply failed"));
                s.tick(cx);
                assert_eq!(s.connect_session.active_device_id.as_deref(), Some("phone"));
                assert!(s.pending_claim.is_none());
                assert!(!s.playing);
                s.flush_state();
            });
            cx.quit();
        });
    }
}
struct IncomingHandoff {
    id: String,
    revision: u64,
    ready: bool,
    started: Instant,
}
struct AudioLoad {
    generation: u64,
    path: String,
    position: f64,
    autoplay: bool,
    started: Instant,
    loaded: bool,
    seek_sent: bool,
}

pub enum Reply {
    PlaylistTrackRemoved {
        id: String,
        result: Result<Playlist, String>,
    },
    PlaylistWritten {
        id: Option<String>,
        result: Result<Option<Playlist>, String>,
    },
    Ping(Result<(Server, String), String>),
    Library(Result<(Server, Library), String>),
    Album(String, Result<Album, String>),
    Playlist(String, Result<Playlist, String>),
    Search(String, u64, u32, Result<SearchResults, String>),
    Cover(String, Result<(Vec<u8>, u32), String>),
    SessionSaved(Result<(), String>),
    Artist(String, Result<Artist, String>),
    NowPlayingLyrics {
        track_id: String,
        result: Result<Vec<Lyrics>, String>,
    },
    QueueSaved {
        generation: u64,
        index_based: bool,
        silent: bool,
        result: Result<Option<usize>, String>,
    },
    QueueLoaded {
        generation: u64,
        index_based: bool,
        result: Result<Option<RemotePlayQueue>, String>,
    },
    TransferTracks {
        transfer_id: String,
        current_index: Option<usize>,
        position_ms: u64,
        result: Result<Vec<Track>, String>,
    },
    BeginTransfer {
        generation: u64,
        target: String,
        autoplay: bool,
        state: PlaybackState,
    },
    FavoriteSaved {
        id: String,
        starred: bool,
        result: Result<(), String>,
    },
    Starred(u64, Result<SearchResults, String>),
    AlbumPage {
        offset: usize,
        result: Result<Vec<Album>, String>,
    },
    Artists(Result<Vec<Artist>, String>),
    Playlists(Result<Vec<Playlist>, String>),
    ArtistPlayback {
        generation: u64,
        shuffle: bool,
        result: Result<Vec<Track>, String>,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LibraryFilter {
    Playlists,
    Artists,
    Albums,
}

pub struct Muscx {
    pub keyboard_focus_visible: bool,
    pub space_playback_pressed: bool,
    pub choice_menu: Option<crate::library_editor::Choice>,
    pub menu_anchor: Point<Pixels>,
    pub menu_focus: FocusHandle,
    pub dialog_first_focus: FocusHandle,
    pub dialog_last_focus: FocusHandle,
    pub menu_return_focus: Option<FocusHandle>,
    pub menu_index: usize,
    pub menu_prepared: bool,
    pub playlist_dialog: Option<crate::library_editor::PlaylistDialog>,
    pub playlist_name: Entity<TextInput>,
    pub playlist_comment: Entity<TextInput>,
    pub playlist_search: Entity<TextInput>,
    pub playlist_write_pending: bool,
    pub playlist_error: Option<String>,
    pub compact_sidebar: bool,
    pub queue_preference: Option<bool>,
    pub reduced_motion: bool,
    pub show_rediscovery: bool,
    pub recent_searches: Vec<String>,
    pub recently_played: Vec<Track>,
    pub devices_open: bool,
    pub advanced_connections: bool,
    pub settings_section: usize,
    pub artist_detail: bool,
    pub selected_tracks: Vec<Track>,
    pub track_selection_anchor: Option<usize>,
    pub page: Page,
    pub history: Vec<Page>,
    pub future: Vec<Page>,
    pub library: Library,
    pub library_filter: Option<LibraryFilter>,
    pub queue: Queue,
    pub playing: bool,
    pub progress: f64,
    pub volume: u32,
    pub muted: bool,
    pub shuffle: bool,
    pub repeat: u8,
    pub queue_open: bool,
    pub lyrics_expanded: bool,
    pub now_playing_lyrics: Vec<Lyrics>,
    now_playing_request: Option<(u64, String)>,
    pub library_menu_open: bool,
    pub favorites: HashSet<String>,
    pub selected_artist: String,
    pub selected_artist_id: String,
    pub list_view: bool,
    pub sort: u8,
    pub reroll: usize,
    pub compact: bool,
    pub fallback: bool,
    pub gain: u8,
    pub transcode: u8,
    pub search: Entity<TextInput>,
    pub filter: Entity<TextInput>,
    pub address: Entity<TextInput>,
    pub server_name: Entity<TextInput>,
    pub username: Entity<TextInput>,
    pub password: Entity<TextInput>,
    pub relay_url_input: Entity<TextInput>,
    pub api_key: bool,
    pub focus: FocusHandle,
    pub server: Option<Server>,
    pub saved_server: Option<Server>,
    pub status: String,
    pub toast_id: usize,
    pub status_since: Instant,
    pub volume_bounds: Rc<RefCell<Bounds<Pixels>>>,
    pub volume_dragging: bool,
    pub panel_layout: PanelLayout,
    pub panel_drag: Option<PanelDrag>,
    pub cover_colors: HashMap<String, u32>,
    pub error: bool,
    pub busy: bool,
    pub context_track: Option<Track>,
    /// Original playlist position, never a sorted/filtered table position.
    pub context_track_row: Option<usize>,
    pub search_results: SearchResults,
    pub search_results_query: String,
    pub search_category: SearchCategory,
    pub covers: Rc<RefCell<crate::artwork::CoverCache<Arc<Image>>>>,
    pub artwork_requests: Rc<RefCell<ArtworkRequests>>,
    pub detail_scroll: ScrollHandle,
    pub virtual_scrolls: RefCell<HashMap<ElementId, (UniformListScrollHandle, FocusHandle)>>,
    pub detail_filter: Entity<TextInput>,
    pub detail_sort: u8,
    pub detail_menu_open: bool,
    pub detail_search_open: bool,
    pub saved_collections: HashSet<String>,
    pub index_based_queue: Option<bool>,
    pub pending_seek: Option<f64>,
    pub queue_writer: QueueWriter,
    incoming_handoff: Option<IncomingHandoff>,
    outgoing_preparing: Option<Instant>,
    artist_preparing: Option<u64>,
    audio_load: Option<AudioLoad>,
    pending_claim: Option<(f64, bool)>,
    last_state_sent: Instant,
    pub connect_session: ConnectSession,
    pub connect_connected: bool,
    pub connect_status: String,
    pub relay_wants_connected: bool,
    relay_target_url: Option<String>,
    relay_retry_delay_secs: u64,
    relay_retry_at: Option<Instant>,
    connect_client: Option<ConnectClient>,
    connect_rx: Option<mpsc::Receiver<ConnectTransportEvent>>,
    artist_requests: HashSet<String>,
    tx: mpsc::SyncSender<(u64, Reply)>,
    rx: mpsc::Receiver<(u64, Reply)>,
    epoch: u64,
    audio: Option<Audio>,
    playback: PlaybackGuard,
    queue_generation: u64,
    claim_started: Option<Instant>,
    workers: crate::workers::Workers,
    work_epoch: Arc<AtomicU64>,
    transfer_epoch: Arc<AtomicU64>,
    store: crate::state_store::StateStore,
    saved_state: crate::state_store::SavedState,
    checkpoint_at: Instant,
    queue_save_at: Option<Instant>,
    queue_dirty: bool,
    pub queue_ownership_blocked: bool,
    favorite_pending: HashSet<String>,
    favorite_revision: u64,
    pub loading_resources: HashSet<String>,
    pub load_errors: HashMap<String, String>,
    pub catalog_loading: bool,
    catalog_ids: HashSet<String>,
    catalog_next: usize,
    persist_sign_in: bool,
    #[cfg(target_os = "windows")]
    media_controls: Option<crate::media_controls::MediaControls>,
    #[cfg(target_os = "windows")]
    accessibility: Option<crate::accessibility::AccessibilityBridge>,
    last_tick: Instant,
    last_query: String,
    query_changed: Instant,
    search_pending: bool,
    search_generation: Arc<AtomicU64>,
    search_offset: u32,
    pub search_loading: bool,
    pub search_has_more: bool,
}

impl Muscx {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self::new_with_store(
            cx,
            crate::state_store::StateStore::open(),
            !std::env::args().any(|arg| arg == "--demo"),
        )
    }
    fn new_with_store(
        cx: &mut Context<Self>,
        stored: (
            crate::state_store::StateStore,
            crate::state_store::SavedState,
            Option<String>,
        ),
        restore_credentials: bool,
    ) -> Self {
        let (store, saved_state, state_warning) = stored;
        let library = Library::demo();
        let mut queue = Queue::default();
        let tracks = [
            "Glass Harbor",
            "Velvet Static",
            "Midnight Signal",
            "Lantern Walk",
            "Tape Reel No. 4",
        ]
        .iter()
        .filter_map(|name| library.tracks.iter().find(|t| t.title == *name).cloned())
        .collect();
        queue.replace(tracks, 0);
        let (tx, rx) = mpsc::sync_channel(128);
        let search = cx.new(|cx| TextInput::new("What do you want to play?", false, cx));
        let filter = cx.new(|cx| TextInput::new("Filter albums…", false, cx));
        cx.observe(&filter, |_, _, cx| cx.notify()).detach();
        let detail_filter = cx.new(|cx| TextInput::new("Find a song…", false, cx));
        cx.observe(&detail_filter, |_, _, cx| cx.notify()).detach();
        let address = cx.new(|cx| TextInput::new("https://music.example.com", false, cx));
        let server_name = cx.new(|cx| TextInput::new("My music library", false, cx));
        let username = cx.new(|cx| TextInput::new("Username", false, cx));
        let password = cx.new(|cx| TextInput::new("Password or API key", true, cx));
        let relay_url_input =
            cx.new(|cx| TextInput::new("ws://127.0.0.1:8787/ws?room=test", false, cx));
        cx.spawn(async move |view, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                if view.update(cx, |view, cx| view.tick(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        if restore_credentials {
            let restore = cx.read_credentials(crate::session::CREDENTIAL_ID);
            cx.spawn(async move |view, cx| {
                let result = restore.await;
                let _ = view.update(cx, |view, cx| {
                    if view.epoch != 0 {
                        return;
                    }
                    view.busy = false;
                    match result {
                        Ok(Some((_, bytes))) => {
                            match crate::session::SavedSession::decode(
                                &bytes,
                                crate::session::now(),
                            )
                            .and_then(Server::from_session)
                            {
                                Ok(server) => view.restore_server(server, cx),
                                Err(_) => {
                                    view.forget_session(cx);
                                    view.message(
                                    "Saved sign-in expired or unavailable. Please connect again.",
                                    true,
                                );
                                    view.navigate(Page::Connect, cx);
                                }
                            }
                        }
                        Ok(None) => {}
                        Err(error) if crate::session::credential_missing(&error) => {}
                        Err(_) => view.message(
                            "Could not read saved sign-in from your credential vault.",
                            true,
                        ),
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        let cover_colors = crate::Embedded::iter()
            .filter(|path| path.starts_with("art/"))
            .filter_map(|path| {
                let data = crate::Embedded::get(&path)?;
                Some((
                    path.trim_start_matches("art/").to_owned(),
                    cover_color(&data.data)?,
                ))
            })
            .collect();
        let mut state = Self {
            keyboard_focus_visible: false,
            space_playback_pressed: false,
            choice_menu: None,
            menu_anchor: point(px(0.), px(0.)),
            menu_focus: cx.focus_handle(),
            dialog_first_focus: cx.focus_handle().tab_stop(true).tab_index(0),
            dialog_last_focus: cx.focus_handle().tab_stop(true).tab_index(0),
            menu_return_focus: None,
            menu_index: 0,
            menu_prepared: false,
            playlist_dialog: None,
            playlist_name: cx.new(|cx| TextInput::new("Playlist name", false, cx)),
            playlist_comment: cx.new(|cx| TextInput::multiline("Add an optional description", cx)),
            playlist_search: cx.new(|cx| TextInput::new("Find a playlist", false, cx)),
            playlist_write_pending: false,
            playlist_error: None,
            compact_sidebar: false,
            queue_preference: None,
            reduced_motion: false,
            show_rediscovery: true,
            recent_searches: vec![],
            recently_played: vec![],
            devices_open: false,
            advanced_connections: false,
            settings_section: 0,
            artist_detail: false,
            selected_tracks: vec![],
            track_selection_anchor: None,
            page: Page::Home,
            history: vec![],
            future: vec![],
            library,
            library_filter: None,
            queue,
            playing: false,
            progress: 102.,
            volume: 75,
            muted: false,
            shuffle: false,
            repeat: 0,
            queue_open: false,
            lyrics_expanded: false,
            now_playing_lyrics: Vec::new(),
            now_playing_request: None,
            library_menu_open: false,
            favorites: HashSet::from(["demo-0-0".into()]),
            selected_artist: "Clara Vance".into(),
            selected_artist_id: "Clara Vance".into(),
            list_view: false,
            sort: 0,
            reroll: 0,
            compact: true,
            fallback: true,
            gain: 0,
            transcode: 0,
            search,
            filter,
            address,
            server_name,
            username,
            password,
            relay_url_input,
            api_key: false,
            focus: cx.focus_handle(),
            server: None,
            saved_server: None,
            status: String::new(),
            toast_id: 0,
            status_since: Instant::now(),
            volume_bounds: Rc::default(),
            volume_dragging: false,
            panel_layout: PanelLayout::default(),
            panel_drag: None,
            cover_colors,
            error: false,
            busy: restore_credentials,
            context_track: None,
            context_track_row: None,
            search_results: SearchResults::default(),
            search_results_query: String::new(),
            search_category: SearchCategory::All,
            covers: Rc::default(),
            artwork_requests: Rc::default(),
            detail_scroll: ScrollHandle::new(),
            virtual_scrolls: RefCell::new(HashMap::new()),
            detail_filter,
            detail_sort: 0,
            detail_menu_open: false,
            detail_search_open: false,
            saved_collections: HashSet::new(),
            index_based_queue: None,
            pending_seek: None,
            queue_writer: QueueWriter::default(),
            incoming_handoff: None,
            outgoing_preparing: None,
            artist_preparing: None,
            audio_load: None,
            pending_claim: None,
            last_state_sent: Instant::now(),
            connect_session: ConnectSession::new(
                format!("desktop-{}", std::process::id()),
                "muscx Desktop".into(),
                if cfg!(target_os = "windows") {
                    Platform::Windows
                } else if cfg!(target_os = "macos") {
                    Platform::Macos
                } else {
                    Platform::Linux
                },
            ),
            connect_connected: false,
            connect_status: "Disconnected".into(),
            relay_wants_connected: false,
            relay_target_url: None,
            relay_retry_delay_secs: 2,
            relay_retry_at: None,
            connect_client: None,
            connect_rx: None,
            artist_requests: HashSet::new(),
            tx,
            rx,
            epoch: 0,
            audio: None,
            playback: PlaybackGuard::default(),
            queue_generation: 0,
            claim_started: None,
            workers: crate::workers::Workers::default(),
            work_epoch: Arc::new(AtomicU64::new(0)),
            transfer_epoch: Arc::new(AtomicU64::new(0)),
            store,
            saved_state,
            checkpoint_at: Instant::now(),
            queue_save_at: None,
            queue_dirty: false,
            queue_ownership_blocked: false,
            favorite_pending: HashSet::new(),
            favorite_revision: 0,
            loading_resources: HashSet::new(),
            load_errors: HashMap::new(),
            catalog_loading: false,
            catalog_ids: HashSet::new(),
            catalog_next: 0,
            persist_sign_in: restore_credentials,
            #[cfg(target_os = "windows")]
            media_controls: None,
            #[cfg(target_os = "windows")]
            accessibility: None,
            last_tick: Instant::now(),
            last_query: String::new(),
            query_changed: Instant::now(),
            search_pending: false,
            search_generation: Arc::new(AtomicU64::new(0)),
            search_offset: 0,
            search_loading: false,
            search_has_more: false,
        };
        let prefs = state.saved_state.preferences.clone();
        state.volume = prefs.volume.min(100);
        state.muted = prefs.muted;
        state.gain = prefs.gain.min(2);
        state.transcode = prefs.transcode.min(2);
        state.compact = prefs.compact;
        state.fallback = prefs.fallback;
        state.list_view = prefs.list_view;
        state.sort = prefs.sort.min(3);
        state.queue_preference = prefs.queue_preference;
        state.queue_open = false;
        state.compact_sidebar = prefs.compact_sidebar;
        state.reduced_motion = prefs.reduced_motion;
        state.show_rediscovery = prefs.show_rediscovery;
        state.panel_layout = prefs.panels;
        if let Some(warning) = state_warning {
            state.message(warning, true);
        }
        state
    }
    pub fn toggle_page(&mut self, page: Page, cx: &mut Context<Self>) {
        if page == Page::Playing {
            self.set_queue_open(!self.queue_open);
            cx.notify();
            return;
        }
        if page == Page::Lyrics {
            self.lyrics_expanded = !self.lyrics_expanded;
            self.set_queue_open(false);
            cx.notify();
            return;
        }
        if self.page == page {
            if self.history.is_empty() {
                self.navigate(Page::Home, cx);
            } else {
                self.back(cx);
            }
        } else {
            self.navigate(page, cx);
        }
    }
    pub fn lyrics_match_current(&self) -> bool {
        self.queue.now().is_some_and(|track| {
            self.now_playing_request.as_ref() == Some(&(self.epoch, track.id.clone()))
        })
    }
    pub fn navigate(&mut self, page: Page, cx: &mut Context<Self>) {
        // Player controls never replace or reset the main library page.
        if matches!(page, Page::Playing | Page::Lyrics) {
            if page == Page::Playing {
                self.set_queue_open(true);
            } else {
                self.lyrics_expanded = true;
                self.set_queue_open(false);
            }
            cx.notify();
            return;
        }
        self.selected_tracks.clear();
        self.track_selection_anchor = None;
        self.context_track = None;
        self.choice_menu = None;
        self.detail_menu_open = false;
        self.menu_prepared = false;
        self.library_menu_open = false;
        if self.page != page {
            self.virtual_scrolls.borrow_mut().clear();
            self.detail_scroll.set_offset(point(px(0.), px(0.)));
            self.detail_filter.update(cx, |input, cx| input.set("", cx));
            self.detail_sort = 0;
            self.detail_menu_open = false;
            self.detail_search_open = false;
            self.history.push(self.page.clone());
            self.future.clear();
            self.page = page.clone();
            self.detail_scroll.set_offset(point(px(0.), px(0.)));
            self.context_track = None;
            self.context_track_row = None;
        }
        self.load_page(page);
        cx.notify();
    }
    pub fn back(&mut self, cx: &mut Context<Self>) {
        self.library_menu_open = false;
        if let Some(page) = self.history.pop() {
            self.future.push(self.page.clone());
            self.page = page.clone();
            self.detail_scroll.set_offset(point(px(0.), px(0.)));
            self.load_page(page);
            cx.notify();
        }
    }
    pub fn forward(&mut self, cx: &mut Context<Self>) {
        self.library_menu_open = false;
        if let Some(page) = self.future.pop() {
            self.history.push(self.page.clone());
            self.page = page.clone();
            self.load_page(page);
            cx.notify();
        }
    }
    fn load_page(&mut self, page: Page) {
        let Some(server) = self.server.clone() else {
            return;
        };
        match page {
            Page::Album(id)
                if self
                    .library
                    .albums
                    .iter()
                    .find(|a| a.id == id)
                    .is_none_or(|a| a.tracks.is_empty()) =>
            {
                let key = format!("album:{id}");
                if !self.loading_resources.insert(key.clone()) {
                    return;
                }
                self.load_errors.remove(&key);
                if !self.work(move || {
                    let result = server.album(&id).map_err(|e| e.to_string());
                    Reply::Album(id, result)
                }) {
                    self.loading_resources.remove(&key);
                    self.load_errors
                        .insert(key, "Request queue is full. Retry this album.".into());
                }
            }
            Page::Playlist(id)
                if self
                    .library
                    .playlists
                    .iter()
                    .any(|a| a.id == id && a.tracks.is_empty()) =>
            {
                let key = format!("playlist:{id}");
                if !self.loading_resources.insert(key.clone()) {
                    return;
                }
                self.load_errors.remove(&key);
                if !self.work(move || {
                    let result = server.playlist(&id).map_err(|e| e.to_string());
                    Reply::Playlist(id, result)
                }) {
                    self.loading_resources.remove(&key);
                    self.load_errors
                        .insert(key, "Request queue is full. Retry this playlist.".into());
                }
            }
            Page::Artists => {
                let id = self.selected_artist_id.clone();
                self.request_artist(&id);
            }
            Page::Album(id) => {
                if let Some(album) = self
                    .library
                    .albums
                    .iter()
                    .find(|album| album.id == id)
                    .cloned()
                {
                    self.request_album_artist(&album);
                }
            }
            _ => {}
        }
    }
    fn request_artist(&mut self, id: &str) {
        if id.is_empty() || !self.artist_requests.insert(id.to_owned()) {
            return;
        }
        if let Some(server) = self.server.clone() {
            let id = id.to_owned();
            let request_id = id.clone();
            if !self.work(move || {
                Reply::Artist(
                    id.clone(),
                    server.artist(&id).map_err(|error| error.to_string()),
                )
            }) {
                self.artist_requests.remove(&request_id);
                self.message("Artist request was not queued. Refresh to retry.", true);
            }
        } else {
            self.artist_requests.remove(id);
        }
    }
    fn request_album_page(&mut self, offset: usize) {
        if let Some(server) = self.server.clone()
            && !self.work(move || Reply::AlbumPage {
                offset,
                result: server.album_page(offset).map_err(|e| e.to_string()),
            })
        {
            self.catalog_loading = false;
            self.message("Catalog request was not queued. Refresh to retry.", true);
        }
    }
    fn request_catalog_extras(&mut self) {
        if let Some(server) = self.server.clone() {
            let s = server.clone();
            let artists = self.work(move || Reply::Artists(s.artists().map_err(|e| e.to_string())));
            let playlists =
                self.work(move || Reply::Playlists(server.playlists().map_err(|e| e.to_string())));
            if !artists || !playlists {
                self.message(
                    "Some catalog requests were not queued. Refresh to retry.",
                    true,
                );
            }
        }
    }
    fn request_starred(&mut self, server: Server) {
        let revision = self.favorite_revision;
        if !self.work(move || Reply::Starred(revision, server.starred().map_err(|e| e.to_string())))
        {
            self.message("Favorites refresh was not queued. Refresh to retry.", true);
        }
    }
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.reroll = self.reroll.wrapping_add(1);
        if let Some(server) = self.server.clone() {
            if !self.catalog_loading {
                self.catalog_ids.clear();
                self.catalog_loading = true;
                self.request_album_page(0);
            }
            self.request_catalog_extras();
            self.artist_requests.clear();
            self.request_starred(server);
            self.retry_page(cx);
        }
    }
    pub fn retry_page(&mut self, cx: &mut Context<Self>) {
        match &self.page {
            Page::Album(id) => {
                if let Some(album) = self.library.albums.iter_mut().find(|a| &a.id == id) {
                    album.tracks.clear();
                }
            }
            Page::Playlist(id) => {
                if let Some(p) = self.library.playlists.iter_mut().find(|p| &p.id == id) {
                    p.tracks.clear();
                }
            }
            _ => {}
        }
        self.load_page(self.page.clone());
        cx.notify();
    }
    pub fn play_artist(&mut self, shuffle: bool) {
        let shuffle = shuffle || self.shuffle;
        let Some(server) = self.server.clone() else {
            let tracks = self
                .library
                .artist_albums(&self.selected_artist, &self.selected_artist_id)
                .into_iter()
                .flat_map(|a| a.tracks.clone())
                .collect();
            if shuffle {
                self.play_shuffled(tracks);
            } else {
                self.play_collection(tracks);
            }
            return;
        };
        if self.selected_artist_id.is_empty() {
            self.message("This artist has no server ID", true);
            return;
        }
        self.cancel_incoming_work();
        self.loading_resources.insert("artist-playback".into());
        self.queue_generation = self.queue_generation.wrapping_add(1);
        let generation = self.queue_generation;
        self.artist_preparing = Some(generation);
        let id = self.selected_artist_id.clone();
        let current = self.transfer_epoch.clone();
        let epoch = current.load(Ordering::Acquire);
        self.message("Loading the artist's albums…", false);
        if !self.work(move || Reply::ArtistPlayback {
            generation,
            shuffle,
            result: crate::catalog::artist_tracks(&server, &id, &current, epoch)
                .map_err(|e| e.to_string()),
        }) {
            self.artist_preparing = None;
            self.loading_resources.remove("artist-playback");
            self.message("Artist playback was not queued. Try Play again.", true);
        }
    }
    fn request_album_artist(&mut self, album: &Album) {
        let id = if !album.artist_id.is_empty() {
            album.artist_id.clone()
        } else {
            self.library
                .artists
                .iter()
                .find(|artist| artist.name.eq_ignore_ascii_case(&album.artist))
                .map(|artist| artist.id.clone())
                .unwrap_or_default()
        };
        self.request_artist(&id);
    }
    pub fn open_artist(&mut self, name: String, cx: &mut Context<Self>) {
        let credit = self
            .library
            .artist_credits(&name, "", &[])
            .into_iter()
            .next();
        if let Some(credit) = credit {
            self.open_artist_credit(credit, cx);
        }
    }
    pub fn open_artist_credit(&mut self, credit: ArtistCredit, cx: &mut Context<Self>) {
        if credit.name.trim().is_empty() {
            return;
        }
        if !self.library.artists.iter().any(|artist| {
            if !credit.id.is_empty() {
                artist.id == credit.id
            } else {
                artist.name.eq_ignore_ascii_case(&credit.name)
            }
        }) {
            self.library.artists.push(Artist {
                id: credit.id.clone(),
                name: credit.name.clone(),
                ..Artist::default()
            });
        }
        self.selected_artist = credit.name;
        self.selected_artist_id = credit.id;
        self.navigate(Page::Artists, cx);
        self.artist_detail = true;
    }
    pub fn toggle_collection_play(&mut self, tracks: Vec<Track>) {
        if tracks.is_empty() {
            return;
        }
        if self.collection_matches(&tracks) {
            self.toggle_play();
        } else {
            self.play_collection(tracks);
        }
    }
    pub fn collection_matches(&self, tracks: &[Track]) -> bool {
        crate::playback::same_collection(&self.queue.tracks, tracks)
            && (self.shuffle
                || self
                    .queue
                    .tracks
                    .iter()
                    .map(|track| &track.id)
                    .eq(tracks.iter().map(|track| &track.id)))
    }
    #[must_use = "handle rejection at the call site so only this request releases its pending state"]
    pub(crate) fn work(&self, work: impl FnOnce() -> Reply + Send + 'static) -> bool {
        let tx = self.tx.clone();
        let epoch = self.epoch;
        let current = self.work_epoch.clone();
        self.workers.submit(move || {
            if current.load(Ordering::Acquire) == epoch {
                let reply = work();
                if current.load(Ordering::Acquire) == epoch {
                    let _ = tx.send((epoch, reply));
                }
            }
        })
    }
    fn restore_server(&mut self, server: Server, cx: &mut Context<Self>) {
        if server.expired() {
            self.sign_out(cx);
            self.message("Saved sign-in expired. Please connect again.", true);
            return;
        }
        self.saved_server = Some(server.clone());
        self.navigate(Page::Connect, cx);
        self.server_name
            .update(cx, |input, cx| input.set(&server.name(), cx));
        self.address
            .update(cx, |input, cx| input.set(server.address(), cx));
        self.username.update(cx, |input, cx| {
            input.set(server.username().unwrap_or(""), cx)
        });
        self.api_key = server.username().is_none();
        self.busy = true;
        self.message(format!("Reconnecting to {}…", server.name()), false);
        if !self.work(move || {
            Reply::Library(
                server
                    .ping()
                    .and_then(|_| {
                        server.album_page(0).map(|albums| Library {
                            albums,
                            ..Library::default()
                        })
                    })
                    .map(|library| (server, library))
                    .map_err(|error| error.to_string()),
            )
        }) {
            self.busy = false;
            self.message("Reconnect was not queued. Wait briefly and retry.", true);
        }
    }
    pub fn retry_saved_server(&mut self, cx: &mut Context<Self>) {
        if !self.busy
            && let Some(server) = self.saved_server.clone()
        {
            self.restore_server(server, cx);
        }
    }
    fn save_session(&self, server: &Server, cx: &mut Context<Self>) {
        if !self.persist_sign_in {
            return;
        }
        let bytes = match serde_json::to_vec(&server.saved_session()) {
            Ok(bytes) => bytes,
            Err(_) => return,
        };
        let save = cx.write_credentials(crate::session::CREDENTIAL_ID, &server.name(), &bytes);
        let tx = self.tx.clone();
        let epoch = self.epoch;
        cx.spawn(async move |_, _| {
            let _ = tx.send((
                epoch,
                Reply::SessionSaved(save.await.map_err(|_| {
                    "Connected, but sign-in could not be saved in your credential vault.".to_owned()
                })),
            ));
        })
        .detach();
    }
    pub fn forget_session(&self, cx: &mut Context<Self>) {
        if !self.persist_sign_in {
            return;
        }
        let delete = cx.delete_credentials(crate::session::CREDENTIAL_ID);
        let tx = self.tx.clone();
        let epoch = self.epoch;
        cx.spawn(async move |_, _| {
            if let Err(error) = delete.await && !crate::session::credential_missing(&error) {
                let _ = tx.send((epoch, Reply::SessionSaved(Err("Could not remove saved sign-in from your credential vault. Try Sign out again.".into()))));
            }
        }).detach();
    }
    pub fn sign_out(&mut self, cx: &mut Context<Self>) {
        self.checkpoint();
        let _ = self.store.flush();
        self.demo(cx);
        self.forget_session(cx);
        self.navigate(Page::Connect, cx);
        self.message("Signed out", false);
    }
    pub fn share(&mut self, artist: &str, album: Option<&str>, cx: &mut Context<Self>) {
        let album = album.filter(|album| !album.trim().is_empty());
        if let Some(url) = crate::sharing::last_fm(artist, album) {
            cx.write_to_clipboard(ClipboardItem::new_string(url));
            self.message(
                if album.is_some() {
                    "Last.fm album link copied"
                } else {
                    "Last.fm artist link copied"
                },
                false,
            );
        } else {
            self.message("Artist information is unavailable for sharing.", true);
        }
        self.detail_menu_open = false;
        self.context_track = None;
    }
    pub fn volume_at(&mut self, position: Point<Pixels>) {
        let bounds = *self.volume_bounds.borrow();
        if bounds.size.width > px(0.) {
            let ratio = (position.x - bounds.left()) / bounds.size.width;
            self.set_volume((ratio.clamp(0., 1.) * 100.).round() as u32);
        }
    }
    pub fn connect(&mut self, test_only: bool, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if self.server_name.read(cx).content.trim().is_empty() {
            self.message("Enter a name for your server", true);
            cx.notify();
            return;
        }
        let server = Server::new(
            &self.address.read(cx).content,
            &self.username.read(cx).content,
            &self.password.read(cx).content,
            self.api_key,
        );
        match server {
            Ok(server) => {
                self.saved_server = None;
                let server = server.with_name(&self.server_name.read(cx).content);
                if !test_only {
                    self.queue_writer.invalidate();
                    self.cancel_incoming_work();
                    self.epoch += 1;
                    self.index_based_queue = None;
                    self.pending_seek = None;
                    self.artwork_requests = Rc::default();
                    self.artist_requests.clear();
                    self.work_epoch.store(self.epoch, Ordering::Release);
                }
                self.busy = true;
                self.message(
                    if test_only {
                        "Testing connection…"
                    } else {
                        "Loading your library…"
                    },
                    false,
                );
                if !self.work(move || {
                    let result = server.ping().map_err(|e| e.to_string());
                    if test_only {
                        Reply::Ping(result.map(|info| (server, info)))
                    } else {
                        Reply::Library(result.and_then(|_| {
                            server
                                .album_page(0)
                                .map(|albums| Library {
                                    albums,
                                    ..Library::default()
                                })
                                .map(|library| (server, library))
                                .map_err(|e| e.to_string())
                        }))
                    }
                }) {
                    self.busy = false;
                    self.message(
                        "Connection request was not queued. Wait briefly and retry.",
                        true,
                    );
                }
            }
            Err(e) => self.message(e.to_string(), true),
        }
        cx.notify();
    }
    pub fn demo(&mut self, cx: &mut Context<Self>) {
        self.playlist_dialog = None;
        self.playlist_write_pending = false;
        self.playlist_error = None;
        self.recent_searches.clear();
        self.recently_played.clear();
        self.devices_open = false;
        self.artist_detail = false;
        self.checkpoint();
        self.queue_writer.invalidate();
        self.connect_client = None;
        self.connect_rx = None;
        self.connect_connected = false;
        self.connect_status = "Disconnected".into();
        self.relay_wants_connected = false;
        self.relay_target_url = None;
        self.relay_retry_at = None;
        self.relay_retry_delay_secs = 2;
        self.connect_session = ConnectSession::new(
            self.connect_session.local_device_id.clone(),
            self.connect_session.local_name.clone(),
            self.connect_session.local_platform,
        );
        self.stop_audio();
        self.audio = None;
        self.epoch += 1;
        self.work_epoch.store(self.epoch, Ordering::Release);
        self.busy = false;
        self.server = None;
        self.queue_dirty = false;
        self.queue_ownership_blocked = false;
        self.queue_save_at = None;
        self.favorites.clear();
        self.favorites.insert("demo-0-0".into());
        self.search_results = SearchResults::default();
        self.search_results_query.clear();
        self.search.update(cx, |i, cx| i.set("", cx));
        self.last_query.clear();
        self.filter.update(cx, |i, cx| i.set("", cx));
        self.search_loading = false;
        self.search_has_more = false;
        self.saved_server = None;
        self.index_based_queue = None;
        self.pending_seek = None;
        self.library = Library::demo();
        self.selected_artist = "Clara Vance".into();
        self.selected_artist_id = "Clara Vance".into();
        self.covers.borrow_mut().clear();
        self.cover_colors = crate::Embedded::iter()
            .filter(|path| path.starts_with("art/"))
            .filter_map(|path| {
                let data = crate::Embedded::get(&path)?;
                Some((
                    path.trim_start_matches("art/").to_owned(),
                    cover_color(&data.data)?,
                ))
            })
            .collect();
        self.artwork_requests = Rc::default();
        self.artist_requests.clear();
        self.saved_collections.clear();
        self.queue
            .replace(self.library.albums[0].tracks[1..4].to_vec(), 0);
        self.progress = 0.;
        self.password.update(cx, |input, cx| input.set("", cx));
        self.status.clear();
        self.navigate(Page::Home, cx);
        self.history.clear();
        self.future.clear();
    }
    pub fn message(&mut self, text: impl Into<String>, error: bool) {
        self.status = text.into();
        crate::diagnostics::record(crate::diagnostics::code(&self.status, error));
        self.error = error;
        self.toast_id = self.toast_id.wrapping_add(1);
        self.status_since = Instant::now();
    }
    fn tick(&mut self, cx: &mut Context<Self>) {
        #[cfg(target_os = "windows")]
        self.poll_media_controls();
        #[cfg(target_os = "windows")]
        self.poll_accessibility(cx);
        let elapsed = self.last_tick.elapsed().as_secs_f64();
        self.last_tick = Instant::now();
        let mut changed = false;
        if !self.status.is_empty()
            && !self.error
            && self.status_since.elapsed() > Duration::from_secs(4)
        {
            self.status.clear();
            changed = true;
        }
        if self.server.as_ref().is_some_and(Server::expired) {
            self.sign_out(cx);
            self.message("Your saved sign-in expired. Please connect again.", true);
            changed = true;
        }
        while let Ok((epoch, reply)) = self.rx.try_recv() {
            if epoch != self.epoch {
                continue;
            }
            changed = true;
            match reply {
                Reply::PlaylistTrackRemoved { id, result } => {
                    self.playlist_write_pending = false;
                    match result {
                        Ok(playlist) => {
                            if let Some(slot) = self.library.playlists.iter_mut().find(|p| p.id == id) {
                                *slot = playlist;
                            }
                            self.context_track = None;
                            self.context_track_row = None;
                            self.message("Removed from this playlist", false);
                        }
                        Err(error) => self.message(format!("Song removal was not confirmed: {error}. Refresh the playlist before retrying."), true),
                    }
                }
                Reply::PlaylistWritten { id, result } => {
                    self.playlist_write_pending = false;
                    match result {
                        Ok(playlist) => {
                            if let Some(playlist) = playlist {
                                let page = Page::Playlist(playlist.id.clone());
                                self.library.ingest_tracks(&playlist.tracks);
                                self.library.playlists.retain(|p| p.id != playlist.id);
                                self.library.playlists.push(playlist);
                                self.navigate(page, cx);
                            } else if let Some(id) = id {
                                self.library.playlists.retain(|p| p.id != id);
                                self.navigate(Page::Playlists, cx);
                            }
                            self.playlist_dialog = None;
                            self.playlist_error = None;
                            self.message("Playlist saved on your server", false);
                        }
                        Err(error) => {
                            self.playlist_error = Some(format!(
                                "The server did not confirm the change: {error}. Your draft is retained. Reopen the playlist to check its current state before retrying."
                            ));
                            self.message(
                                "Playlist write failed. Review the error in the editor.",
                                true,
                            );
                        }
                    }
                }
                Reply::Ping(result) => {
                    self.busy = false;
                    match result {
                        Ok((_, info)) => self.message(format!("Connection OK · {info}"), false),
                        Err(e) => self.message(e, true),
                    }
                }
                Reply::Library(result) => {
                    self.busy = false;
                    match result {
                        Ok((server, library)) => {
                            self.checkpoint();
                            self.disconnect_relay(cx);
                            self.connect_session = ConnectSession::new(
                                self.connect_session.local_device_id.clone(),
                                self.connect_session.local_name.clone(),
                                self.connect_session.local_platform,
                            );
                            self.history.clear();
                            self.future.clear();
                            self.search.update(cx, |i, cx| i.set("", cx));
                            self.filter.update(cx, |i, cx| i.set("", cx));
                            self.last_query.clear();
                            self.search_loading = false;
                            self.search_has_more = false;
                            self.search_offset = 0;
                            self.search_generation.fetch_add(1, Ordering::AcqRel);
                            self.library_filter = None;
                            self.saved_server = None;
                            self.stop_audio();
                            self.queue = Queue::default();
                            self.queue_dirty = false;
                            self.queue_ownership_blocked = false;
                            self.queue_save_at = None;
                            self.progress = 0.;
                            self.favorites.clear();
                            self.search_results = SearchResults::default();
                            self.search_results_query.clear();
                            self.covers.borrow_mut().clear();
                            self.cover_colors.clear();
                            self.artwork_requests = Rc::default();
                            self.artist_requests.clear();
                            self.saved_collections.clear();
                            self.playlist_dialog = None;
                            self.playlist_write_pending = false;
                            self.playlist_error = None;
                            self.recent_searches.clear();
                            self.recently_played.clear();
                            self.index_based_queue = None;
                            self.pending_seek = None;
                            self.library = library;
                            self.catalog_ids =
                                self.library.albums.iter().map(|a| a.id.clone()).collect();
                            self.catalog_next = self.library.albums.len();
                            self.catalog_loading = self.catalog_next == 500;
                            self.loading_resources.clear();
                            self.load_errors.clear();
                            self.server = Some(server.clone());
                            self.restore_pairing_input(&server, cx);
                            self.favorite_pending.clear();
                            if let Some(saved) = self
                                .saved_state
                                .accounts
                                .get(&crate::state_store::account_key(&server))
                            {
                                self.favorites = saved.favorites.clone();
                                self.saved_collections = saved.collections.clone();
                                self.recent_searches = saved.recent_searches.clone();
                                self.recently_played = saved.recently_played.clone();
                                self.queue = saved.queue.clone();
                                self.progress = saved.progress.max(0.);
                                self.shuffle = saved.shuffle;
                                self.repeat = saved.repeat.min(2);
                                self.queue_dirty = saved.server_queue_dirty;
                                self.queue_ownership_blocked = saved.queue_writes_blocked;
                                if self.queue_dirty {
                                    self.queue_save_at =
                                        Some(Instant::now() + Duration::from_secs(2));
                                }
                                self.library.ingest_tracks(&self.queue.tracks);
                            }
                            self.request_starred(server.clone());
                            self.request_catalog_extras();
                            if self.catalog_loading {
                                self.request_album_page(self.catalog_next);
                            }
                            self.save_session(&server, cx);
                            self.password.update(cx, |i, cx| i.set("", cx));
                            self.selected_artist = self
                                .library
                                .artists
                                .first()
                                .map(|a| a.name.clone())
                                .unwrap_or_default();
                            self.selected_artist_id = self
                                .library
                                .artists
                                .first()
                                .map(|artist| artist.id.clone())
                                .unwrap_or_default();
                            self.message(
                                format!(
                                    "Connected to {} · {} albums loaded",
                                    server.name(),
                                    self.library.albums.len()
                                ),
                                false,
                            );
                            self.navigate(Page::Home, cx);
                            self.history.clear();
                            self.future.clear();
                        }
                        Err(e) => self.message(e, true),
                    }
                }
                Reply::Album(id, result) => {
                    let key = format!("album:{id}");
                    self.loading_resources.remove(&key);
                    if let Err(error) = &result {
                        self.load_errors.insert(key.clone(), error.clone());
                    }
                    match result {
                        Ok(album) => {
                            self.request_album_artist(&album);
                            self.library.ingest_album(album);
                        }
                        Err(e) => self.message(e, true),
                    }
                }
                Reply::Playlist(id, result) => {
                    let key = format!("playlist:{id}");
                    self.loading_resources.remove(&key);
                    if let Err(error) = &result {
                        self.load_errors.insert(key, error.clone());
                    }
                    match result {
                        Ok(mut playlist) => {
                            self.library.ingest_tracks(&playlist.tracks);
                            for artist in self
                                .library
                                .featured_artists(&playlist.tracks)
                                .into_iter()
                                .take(8)
                            {
                                self.request_artist(&artist.id);
                            }
                            if let Some(slot) =
                                self.library.playlists.iter_mut().find(|a| a.id == id)
                            {
                                if playlist.cover_art.is_empty() {
                                    playlist.cover_art = slot.cover_art.clone();
                                }
                                if playlist.owner.is_empty() {
                                    playlist.owner = slot.owner.clone();
                                }
                                *slot = playlist;
                            }
                        }
                        Err(e) => self.message(e, true),
                    }
                }
                Reply::Search(query, generation, offset, result) => {
                    if query == self.search.read(cx).content.as_ref()
                        && self.search_generation.load(Ordering::Acquire) == generation
                    {
                        self.search_loading = false;
                        match result {
                            Ok(results) => {
                                self.search_has_more = results.tracks.len() == 100
                                    || results.albums.len() == 100
                                    || results.artists.len() == 100;
                                self.search_offset = offset + 100;
                                self.library.ingest_tracks(&results.tracks);
                                for album in &results.albums {
                                    self.library.merge_album(album.clone());
                                }
                                for artist in &results.artists {
                                    if !self.library.artists.iter().any(|old| old.id == artist.id) {
                                        self.library.artists.push(artist.clone());
                                    }
                                }
                                if offset == 0 {
                                    self.search_results = results;
                                } else {
                                    self.search_results.tracks.extend(results.tracks);
                                    self.search_results.albums.extend(results.albums);
                                    self.search_results.artists.extend(results.artists);
                                }
                                self.search_results_query = query;
                            }
                            Err(e) => {
                                self.search_results = self.library.search_categories(&query);
                                self.search_results_query = query;
                                self.message(e, true);
                            }
                        }
                    }
                }
                Reply::Artist(id, result) => {
                    if let Err(error) = &result {
                        self.artist_requests.remove(&id);
                        self.message(
                            format!("Artist could not be loaded: {error}. Open it again to retry."),
                            true,
                        );
                    }
                    if let Ok(mut artist) = result {
                        if self.selected_artist_id == artist.id {
                            self.selected_artist = artist.name.clone();
                        }
                        for mut album in std::mem::take(&mut artist.albums) {
                            if album.artist_id.is_empty() {
                                album.artist_id = artist.id.clone();
                            }
                            if album.artist.is_empty() {
                                album.artist = artist.name.clone();
                            }
                            self.library.merge_album(album);
                        }
                        if let Some(old) = self
                            .library
                            .artists
                            .iter_mut()
                            .find(|old| old.id == artist.id)
                        {
                            if artist.cover_art.is_empty() {
                                artist.cover_art = old.cover_art.clone();
                            }
                            *old = artist;
                        } else {
                            self.library.artists.push(artist);
                        }
                    }
                }
                Reply::SessionSaved(result) => {
                    if let Err(error) = result {
                        self.message(error, true);
                    }
                }
                Reply::Starred(revision, result) => {
                    if revision != self.favorite_revision {
                        continue;
                    }
                    match result {
                    Ok(starred) => {
                        let pending: Vec<_> = self.favorite_pending.iter().filter(|id| self.favorites.contains(*id)).cloned().collect();
                        self.favorites = starred.tracks.iter().map(|t| t.id.clone()).collect();
                        for id in &self.favorite_pending { self.favorites.remove(id); }
                        self.favorites.extend(pending);
                        self.library.ingest_tracks(&starred.tracks);
                        self.checkpoint();
                    }
                    Err(error) => self.message(format!("Could not refresh favorites: {error}. Local favorites are retained; use Refresh to retry."), true),
                    }
                }
                Reply::AlbumPage { offset, result } => {
                    self.catalog_loading = false;
                    match result {
                        Ok(albums) => {
                            let count = albums.len();
                            let before = self.catalog_ids.len();
                            for album in &albums {
                                self.catalog_ids.insert(album.id.clone());
                            }
                            self.library.merge_albums(albums);
                            self.catalog_next = offset + count;
                            if count == 500 && self.catalog_ids.len() > before {
                                self.catalog_loading = true;
                                self.request_album_page(self.catalog_next);
                            } else if count == 500 {
                                self.message("Server did not advance album pagination. Loaded albums are retained.", true);
                            } else {
                                self.library
                                    .albums
                                    .retain(|a| self.catalog_ids.contains(&a.id));
                            }
                        }
                        Err(error) => {
                            self.catalog_next = offset;
                            self.message(
                                format!(
                                    "Some albums could not be loaded: {error}. Refresh to retry."
                                ),
                                true,
                            );
                        }
                    }
                }
                Reply::Artists(result) => match result {
                    Ok(artists) => self.library.artists = artists,
                    Err(error) => self.message(
                        format!("Artists could not be refreshed: {error}. Refresh to retry."),
                        true,
                    ),
                },
                Reply::Playlists(result) => match result {
                    Ok(mut playlists) => {
                        for p in &mut playlists {
                            if let Some(old) =
                                self.library.playlists.iter().find(|old| old.id == p.id)
                            {
                                p.tracks = old.tracks.clone();
                            }
                        }
                        self.library.playlists = playlists;
                    }
                    Err(error) => self.message(
                        format!("Playlists could not be refreshed: {error}. Refresh to retry."),
                        true,
                    ),
                },
                Reply::ArtistPlayback {
                    generation,
                    shuffle,
                    result,
                } => {
                    if self.artist_preparing != Some(generation) {
                        continue;
                    }
                    self.artist_preparing = None;
                    self.loading_resources.remove("artist-playback");
                    if self.queue_generation == generation {
                        match result {
                            Ok(tracks) if !tracks.is_empty() => {
                                self.library.ingest_tracks(&tracks);
                                if shuffle {
                                    self.play_shuffled(tracks);
                                } else {
                                    self.play_collection(tracks);
                                }
                            }
                            Ok(_) => self.message("This artist has no playable tracks", true),
                            Err(error) => self.message(format!("Artist playback could not be prepared: {error}. Try Play again."), true),
                        }
                    }
                }
                Reply::FavoriteSaved {
                    id,
                    starred,
                    result,
                } => {
                    self.favorite_pending.remove(&id);
                    if let Err(error) = result {
                        if starred {
                            self.favorites.remove(&id);
                        } else {
                            self.favorites.insert(id);
                        }
                        self.message(format!("Favorite was not saved: {error}. Try again."), true);
                    }
                    if let Some(server) = self.server.clone() {
                        self.request_starred(server);
                    }
                    self.checkpoint();
                }
                Reply::QueueSaved {
                    generation,
                    index_based,
                    silent,
                    result,
                } => {
                    if !matches!(&result, Ok(None)) {
                        self.index_based_queue = Some(index_based);
                    }
                    if generation == self.queue_generation && matches!(&result, Ok(Some(_))) {
                        self.queue_dirty = false;
                        self.checkpoint();
                    }
                    match result {
                        Ok(_) if silent => {}
                        Ok(None) => {}
                        Ok(Some(0)) => self.message("Cleared queue on server", false),
                        Ok(Some(count)) => {
                            self.message(format!("Saved {count} tracks to server"), false)
                        }
                        Err(error) => self.message(error, true),
                    }
                }
                Reply::QueueLoaded {
                    generation,
                    index_based,
                    result,
                } => {
                    if self.queue_generation != generation {
                        continue;
                    }
                    self.index_based_queue = Some(index_based);
                    match result {
                        Ok(Some(remote)) => {
                            let start = remote.resolved_current_index().unwrap_or(0);
                            let count = remote.tracks.len();
                            let from = if remote.changed_by.is_empty() {
                                "server".to_owned()
                            } else {
                                remote.changed_by
                            };
                            self.library.ingest_tracks(&remote.tracks);
                            self.queue.replace(remote.tracks, start);
                            self.stop_audio();
                            self.progress = remote.position_ms as f64 / 1000.;
                            self.queue_dirty = false;
                            self.queue_save_at = None;
                            self.checkpoint();
                            self.message(format!("Loaded {count} tracks from {from}"), false);
                        }
                        Ok(None) => self.message("No saved queue on server", false),
                        Err(error) => self.message(error, true),
                    }
                }
                Reply::BeginTransfer {
                    generation,
                    target,
                    autoplay,
                    state,
                } => {
                    if generation != self.queue_generation
                        || self.outgoing_preparing.take().is_none()
                        || !self.connect_connected
                        || !self.connect_session.is_local_active()
                    {
                        continue;
                    }
                    let msg = self.connect_session.prepare_transfer(
                        target,
                        state,
                        autoplay,
                        crate::session::now() * 1000,
                    );
                    if let ClientMessage::Transfer {
                        ref transfer_id,
                        ref target_device_id,
                        ..
                    } = msg
                    {
                        if self.connect_session.pending_outgoing() != Some(transfer_id.as_str()) {
                            continue;
                        }
                        if !self
                            .connect_client
                            .as_ref()
                            .is_some_and(|client| client.send(msg.clone()))
                        {
                            self.connect_session.apply_incoming(
                                muscx_core::connect::ServerMessage::TransferFailed {
                                    transfer_id: transfer_id.clone(),
                                    device_id: target_device_id.clone(),
                                    reason: "Relay connection closed".into(),
                                },
                                crate::session::now() * 1000,
                            );
                            self.message(
                                "Handoff could not be sent. Resume playback to retry.",
                                true,
                            );
                        }
                    }
                }
                Reply::TransferTracks {
                    transfer_id,
                    current_index,
                    position_ms,
                    result,
                } => {
                    if !self.connect_session.incoming_is_current(&transfer_id)
                        || !self
                            .incoming_handoff
                            .as_ref()
                            .is_some_and(|p| p.id == transfer_id)
                    {
                        continue;
                    }
                    match result {
                        Ok(tracks) if !tracks.is_empty() => {
                            let start = current_index.unwrap_or(0).min(tracks.len() - 1);
                            self.library.ingest_tracks(&tracks);
                            self.queue.replace(tracks, start);
                            if let Err(error) =
                                self.prepare_current_at(position_ms as f64 / 1000., false)
                            {
                                self.fail_incoming(&error.to_string());
                            }
                        }
                        Ok(_) => self.fail_incoming("Empty queue"),
                        Err(reason) => self.fail_incoming(&reason),
                    }
                }
                Reply::NowPlayingLyrics { track_id, result } => {
                    if self.now_playing_request.as_ref() == Some(&(self.epoch, track_id.clone()))
                        && self.queue.now().is_some_and(|track| track.id == track_id)
                    {
                        self.now_playing_lyrics = result.unwrap_or_default();
                    }
                }
                Reply::Cover(id, result) => {
                    let image = result.ok().and_then(|(bytes, color)| {
                        let format = gpui_image_format(&bytes)?;
                        // The server bounds images to 512px. Include a conservative
                        // decoded BGRA allocation, not just compressed PNG bytes.
                        let cost = bytes.len() + 512 * 512 * 4;
                        self.cover_colors.insert(id.clone(), color);
                        Some((Arc::new(Image::from_bytes(format, bytes)), cost))
                    });
                    self.artwork_requests
                        .borrow_mut()
                        .finish(&id, image.is_some());
                    if let Some((image, cost)) = image {
                        self.covers.borrow_mut().insert(id, image, cost);
                    }
                }
            }
        }
        self.covers.borrow_mut().prune();
        let current_key = self.queue.now().map(|track| (self.epoch, track.id.clone()));
        if current_key != self.now_playing_request {
            self.now_playing_request = current_key;
            self.now_playing_lyrics.clear();
            self.lyrics_expanded = false;
            changed = true;
            if let (Some(server), Some(track)) = (self.server.clone(), self.queue.now().cloned()) {
                for credit in self.playing_album_artists(&track) {
                    self.request_artist(&credit.id);
                }
                if !self.work(move || Reply::NowPlayingLyrics {
                    track_id: track.id.clone(),
                    result: server.lyrics(&track, true).map_err(|e| e.to_string()),
                }) {
                    self.now_playing_request = None;
                }
            }
        }
        if let Some(server) = self.server.clone() {
            let requests = self.artwork_requests.borrow_mut().begin();
            for id in requests {
                let server = server.clone();
                let request_id = id.clone();
                if !self.work(move || {
                    Reply::Cover(
                        id.clone(),
                        server
                            .cover(&id)
                            .map(|bytes| {
                                let color = cover_color(&bytes).unwrap_or(0x282828);
                                (bytes, color)
                            })
                            .map_err(|error| error.to_string()),
                    )
                }) {
                    self.artwork_requests
                        .borrow_mut()
                        .finish(&request_id, false);
                }
            }
        }
        let query = self.search.read(cx).content.to_string();
        if query != self.last_query {
            self.selected_tracks.clear();
            self.track_selection_anchor = None;
            self.search_generation.fetch_add(1, Ordering::AcqRel);
            self.search_offset = 0;
            self.search_loading = false;
            self.search_has_more = false;
            self.search_results = SearchResults::default();
            self.search_results_query.clear();
            self.last_query = query.clone();
            self.query_changed = Instant::now();
            self.search_pending = true;
            if !query.is_empty() {
                if self.page != Page::Search {
                    self.navigate(Page::Search, cx);
                }
                if self.server.is_none() {
                    self.search_results = self.library.search_categories(&query);
                }
            }
            changed = true;
        }
        if self.search_pending && self.query_changed.elapsed() > Duration::from_millis(400) {
            self.search_pending = false;
            if !query.trim().is_empty() {
                self.recent_searches.retain(|q| q != &query);
                self.recent_searches.insert(0, query.clone());
                self.recent_searches.truncate(8);
                self.more_search(cx);
            }
        }
        let mut connect_events = Vec::new();
        if let Some(rx) = &self.connect_rx {
            loop {
                match rx.try_recv() {
                    Ok(event) => connect_events.push(event),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        if !connect_events
                            .iter()
                            .any(|e| matches!(e, ConnectTransportEvent::Disconnected(_)))
                        {
                            connect_events.push(ConnectTransportEvent::Disconnected(
                                "Relay worker stopped".into(),
                            ));
                        }
                        break;
                    }
                }
            }
        }
        for event in connect_events {
            changed = true;
            match event {
                ConnectTransportEvent::Connected => {
                    self.connect_connected = true;
                    self.relay_retry_delay_secs = 2;
                    self.relay_retry_at = None;
                    self.connect_status = "Connected".into();
                    self.connect_session.connected();
                    self.last_state_sent = Instant::now();
                    self.message("Connected to handoff relay", false);
                }
                ConnectTransportEvent::Disconnected(reason) => {
                    if self.relay_wants_connected {
                        self.queue_ownership_blocked = true;
                        self.audio_load = None;
                        self.playback.invalidate();
                        self.pause_local();
                    }
                    self.connect_connected = false;
                    self.connect_session.disconnected();
                    self.pending_claim = None;
                    if self.incoming_handoff.take().is_some() {
                        self.audio_load = None;
                        self.pause_local();
                    }
                    self.connect_client = None;
                    self.connect_rx = None;
                    if self.relay_wants_connected && self.relay_target_url.is_some() {
                        let delay = self.relay_retry_delay_secs;
                        self.relay_retry_delay_secs = (delay * 2).min(30);
                        self.relay_retry_at = Some(Instant::now() + Duration::from_secs(delay));
                        self.connect_status = format!("Disconnected · retrying in {delay}s");
                    } else {
                        self.connect_status = "Disconnected".into();
                    }
                    self.message(format!("Relay disconnected: {reason}"), true);
                }
                ConnectTransportEvent::Message(msg) => {
                    let now_ms = crate::session::now() * 1000;
                    match self.connect_session.apply_incoming(msg, now_ms) {
                        ConnectEvent::None | ConnectEvent::DevicesUpdated(_) => {}
                        ConnectEvent::RemoteStateUpdated(state) => {
                            self.queue_ownership_blocked =
                                state.active_device_id != self.connect_session.local_device_id;
                            if state.active_device_id != self.connect_session.local_device_id {
                                self.queue_generation = self.queue_generation.wrapping_add(1);
                                self.playback.invalidate();
                                self.audio_load = None;
                                self.queue_writer.invalidate();
                                self.pause_local();
                                if self
                                    .incoming_handoff
                                    .as_ref()
                                    .is_some_and(|p| state.revision > p.revision)
                                {
                                    self.incoming_handoff = None;
                                    self.audio_load = None;
                                }
                            } else if self
                                .incoming_handoff
                                .as_ref()
                                .is_some_and(|p| p.ready && state.revision > p.revision)
                            {
                                self.incoming_handoff = None;
                                self.set_playing_local(state.playing);
                                self.message("Playback handed off to this device", false);
                            }
                        }
                        ConnectEvent::LocalPlaybackGranted(_) => {
                            self.queue_ownership_blocked = false;
                            if let Some((position, autoplay)) = self.pending_claim.take()
                                && let Err(error) = self.prepare_current_at(position, autoplay)
                            {
                                self.message(error.to_string(), true);
                            }
                        }
                        ConnectEvent::TransferReceived {
                            transfer_id,
                            autoplay: _,
                            state,
                            estimated_position_ms,
                            ..
                        } => {
                            self.apply_connect_transfer(transfer_id, state, estimated_position_ms);
                        }
                        ConnectEvent::TransferAcknowledged { device_id, .. } => {
                            self.message(format!("Playback moved to {device_id}"), false);
                        }
                        ConnectEvent::TransferFailed {
                            transfer_id,
                            reason,
                            ..
                        } => {
                            if self
                                .incoming_handoff
                                .as_ref()
                                .is_some_and(|p| p.id == transfer_id)
                            {
                                self.incoming_handoff = None;
                                self.audio_load = None;
                                self.pause_local();
                            }
                            self.message(
                                format!("Handoff failed: {reason}. Press Play to resume here."),
                                true,
                            );
                        }
                        ConnectEvent::TransferRejected {
                            transfer_id,
                            reason,
                        } => {
                            self.send_connect(ClientMessage::TransferFailed {
                                transfer_id,
                                device_id: self.connect_session.local_device_id.clone(),
                                reason,
                            });
                        }
                        ConnectEvent::ControlReceived { action, .. } => {
                            self.apply_remote_action(action);
                        }
                        ConnectEvent::Error(error) => {
                            self.pending_claim = None;
                            self.message(error, true);
                        }
                    }
                }
            }
        }
        if self.relay_wants_connected
            && !self.connect_connected
            && self.connect_client.is_none()
            && self.relay_retry_at.is_some_and(|at| Instant::now() >= at)
            && let Some(url) = self.relay_target_url.clone()
        {
            self.relay_retry_at = None;
            self.connect_relay(url);
            changed = true;
        }
        changed |= self.poll_audio_load();
        if self
            .outgoing_preparing
            .is_some_and(|at| at.elapsed() > Duration::from_secs(25))
        {
            self.outgoing_preparing = None;
            self.queue_generation = self.queue_generation.wrapping_add(1);
            self.message("Source queue writes did not finish in time. Press Play to resume or retry handoff.", true);
            changed = true;
        }
        if self.pending_claim.is_some()
            && self
                .claim_started
                .is_some_and(|t| t.elapsed() > Duration::from_secs(10))
        {
            self.pending_claim = None;
            self.audio_load = None;
            self.pause_local();
            // A timed-out claim must not become a local grant later.
            self.connect_client = None;
            self.message(
                "Playback request timed out. Reconnect the relay and press Play to retry.",
                true,
            );
            changed = true;
        }
        if self.connect_connected && self.last_state_sent.elapsed() > Duration::from_secs(1) {
            self.last_state_sent = Instant::now();
            if self.connect_session.is_local_active()
                && self.outgoing_preparing.is_none()
                && self.connect_session.pending_outgoing().is_none()
                && self.incoming_handoff.is_none()
                && self.pending_claim.is_none()
                && self.audio_load.is_none()
            {
                let state = self.playback_snapshot();
                let message = self
                    .connect_session
                    .publish_local_state(state, crate::session::now() * 1000);
                self.send_connect(message);
            }
            if let Some(transfer_id) = self
                .connect_session
                .expired_transfer(crate::session::now() * 1000)
            {
                self.send_connect(ClientMessage::CancelTransfer { transfer_id });
            }
        }
        if self.playing {
            let events = self
                .audio
                .as_ref()
                .map(|a| a.poll_events())
                .unwrap_or_default();
            if let Some((_, error)) = events
                .failures
                .into_iter()
                .find(|(entry, _)| self.playback.matches_entry(*entry))
            {
                self.playback.invalidate();
                self.playing = false;
                self.message(error, true);
                cx.notify();
                return;
            }
            let previous = self.progress as u32;
            if self.server.is_none() {
                self.progress += elapsed;
            } else if let Some(audio) = &self.audio
                && let Some(position) = audio.position()
            {
                self.progress = position;
            }
            let engine_finished = events
                .completed
                .into_iter()
                .any(|entry| self.playback.complete(entry));
            if (self.server.is_none()
                && self
                    .queue
                    .now()
                    .is_some_and(|t| self.progress >= t.duration as f64 && t.duration > 0))
                || engine_finished
            {
                if self.repeat == 2 {
                    self.progress = 0.;
                    self.start_current();
                } else {
                    self.next();
                }
            }
            changed |= self.progress as u32 != previous;
        }
        if self.checkpoint_at.elapsed() >= Duration::from_secs(5) {
            self.checkpoint();
        }
        if self.queue_save_at.is_some_and(|at| Instant::now() >= at) {
            self.queue_save_at = None;
            self.save_remote_queue_inner(true);
        }
        while let Ok(error) = self.store.errors.try_recv() {
            self.store.retry();
            self.message(error, true);
            changed = true;
        }
        if changed {
            cx.notify();
        }
    }
    pub fn stop_audio(&mut self) {
        self.queue_generation = self.queue_generation.wrapping_add(1);
        self.playback.invalidate();
        self.cancel_incoming_work();
        self.pending_seek = None;
        if let Some(a) = &self.audio {
            let _ = a.command(&["stop"]);
        }
        self.playing = false;
    }
    pub fn start_current(&mut self) {
        self.start_current_at(0., true);
    }
    pub fn start_current_at(&mut self, position_secs: f64, autoplay: bool) {
        self.queue_generation = self.queue_generation.wrapping_add(1);
        self.playback.invalidate();
        self.cancel_incoming_work();
        if (self.relay_wants_connected || self.queue_ownership_blocked) && !self.connect_connected {
            self.pause_local();
            self.message("Wait for relay reconnection, or disconnect the relay explicitly to play independently.", true);
            return;
        }
        if self.connect_connected
            && (!self.connect_session.is_local_active()
                || self.connect_session.pending_outgoing().is_some())
        {
            self.pause_local();
            self.progress = position_secs;
            self.pending_claim = Some((position_secs, autoplay));
            self.claim_started = Some(Instant::now());
            let mut state = self.playback_snapshot();
            state.playing = autoplay;
            let message = self
                .connect_session
                .claim_local_state(state, crate::session::now() * 1000);
            if !self.send_connect(message) {
                self.pending_claim = None;
                self.message("Relay unavailable. Reconnect before resuming here.", true);
            }
            return;
        }
        if let Err(error) = self.prepare_current_at(position_secs, autoplay) {
            self.message(error.to_string(), true);
        }
    }
    fn prepare_current_at(&mut self, position_secs: f64, autoplay: bool) -> anyhow::Result<()> {
        let generation = self.playback.invalidate();
        self.audio_load = None;
        self.pending_seek = None;
        self.pause_local();
        let track = self
            .queue
            .now()
            .ok_or_else(|| anyhow::anyhow!("Queue is empty"))?;
        let position = position_secs.max(0.);
        self.progress = position;
        let Some(server) = &self.server else {
            self.playing = autoplay;
            return Ok(());
        };
        if self.audio.is_none() {
            self.audio = Some(Audio::load()?);
        }
        let id = track.id.clone();
        let format = match self.transcode {
            1 => "opus",
            2 => "mp3",
            _ => "raw",
        };
        let bitrate = match self.transcode {
            1 => "192",
            2 => "320",
            _ => "0",
        };
        let url = server.url(
            "stream",
            &[("id", &id), ("format", format), ("maxBitRate", bitrate)],
        )?;
        let audio = self.audio.as_ref().expect("loaded audio");
        audio.command(&["set", "pause", "yes"])?;
        audio.command(&["set", "volume", &self.volume.to_string()])?;
        audio.command(&["set", "mute", if self.muted { "yes" } else { "no" }])?;
        let _ = audio.poll_events();
        audio.command(&["loadfile", url.as_str(), "replace"])?;
        self.playback
            .bind_entry(Some(audio.entry_id().ok_or_else(|| {
                anyhow::anyhow!("Audio runtime did not identify the loaded queue occurrence")
            })?));
        audio.command(&["set", "pause", "yes"])?;
        self.audio_load = Some(AudioLoad {
            generation,
            path: url.to_string(),
            position,
            autoplay,
            started: Instant::now(),
            loaded: false,
            seek_sent: false,
        });
        self.apply_audio_settings();
        Ok(())
    }
    fn set_playing_local(&mut self, playing: bool) {
        if let Some(audio) = &self.audio
            && let Err(error) = audio.command(&["set", "pause", if playing { "no" } else { "yes" }])
        {
            self.playing = false;
            self.message(error.to_string(), true);
            return;
        }
        self.playing = playing;
        if playing && let Some(track) = self.queue.now().cloned() {
            self.recently_played.retain(|t| t.id != track.id);
            self.recently_played.insert(0, track);
            self.recently_played.truncate(12);
        }
    }
    fn pause_local(&mut self) {
        self.set_playing_local(false);
    }
    fn send_connect(&self, msg: ClientMessage) -> bool {
        self.connect_client
            .as_ref()
            .is_some_and(|client| client.send(msg))
    }
    fn playback_snapshot(&self) -> PlaybackState {
        PlaybackState {
            playing: self.playing,
            position_ms: (self.progress.max(0.) * 1000.).round() as u64,
            current_index: self.queue.current,
            track_ids: self.queue.tracks.iter().map(|t| t.id.clone()).collect(),
            shuffle: self.shuffle,
            repeat: RepeatMode::from_u8(self.repeat),
            volume: self.volume,
            ..Default::default()
        }
    }
    fn cancel_incoming_work(&mut self) {
        self.artist_preparing = None;
        self.loading_resources.remove("artist-playback");
        self.outgoing_preparing = None;
        self.transfer_epoch.fetch_add(1, Ordering::AcqRel);
        if let Some(msg) = self.connect_session.cancel_incoming() {
            self.send_connect(msg);
        }
        self.incoming_handoff = None;
        self.audio_load = None;
        self.pending_claim = None;
    }
    fn fail_incoming(&mut self, reason: &str) {
        if let Some(pending) = self.incoming_handoff.take() {
            self.send_connect(ClientMessage::TransferFailed {
                transfer_id: pending.id,
                device_id: self.connect_session.local_device_id.clone(),
                reason: reason.chars().take(400).collect(),
            });
        }
        self.audio_load = None;
        self.pause_local();
        self.message(format!("Handoff failed: {reason}"), true);
    }
    fn poll_audio_load(&mut self) -> bool {
        let Some(load) = self.audio_load.as_mut() else {
            return false;
        };
        let Some(audio) = &self.audio else {
            return false;
        };
        if !self.playback.is_current(load.generation) {
            self.audio_load = None;
            return true;
        }
        let events = audio.poll_events();
        let error = events
            .failures
            .into_iter()
            .find(|(entry, _)| self.playback.matches_entry(*entry))
            .map(|(_, error)| error)
            .or_else(|| {
                (load.started.elapsed() > Duration::from_secs(25)
                    || self
                        .incoming_handoff
                        .as_ref()
                        .is_some_and(|p| p.started.elapsed() > Duration::from_secs(25)))
                .then(|| "Stream did not become ready in time".into())
            });
        if let Some(error) = error {
            self.audio_load = None;
            if self.incoming_handoff.is_some() {
                self.fail_incoming(&error);
            } else {
                self.pause_local();
                self.message(error, true);
            }
            return true;
        }
        load.loaded |= events.file_loaded && audio.path_matches(&load.path);
        if !load.loaded || !audio.path_matches(&load.path) {
            return false;
        }
        if !load.seek_sent {
            if let Some(duration) = audio.duration() {
                load.position = load.position.min((duration - 0.05).max(0.));
            }
            if load.position > 0.
                && let Err(error) =
                    audio.command(&["seek", &load.position.to_string(), "absolute+exact"])
            {
                let error = error.to_string();
                self.audio_load = None;
                if self.incoming_handoff.is_some() {
                    self.fail_incoming(&error);
                } else {
                    self.message(error, true);
                }
                return true;
            }
            load.seek_sent = true;
        }
        if !audio
            .position()
            .is_some_and(|position| (position - load.position).abs() <= 0.75)
        {
            return false;
        }
        let autoplay = load.autoplay;
        self.audio_load = None;
        if let Some(pending) = self.incoming_handoff.as_mut() {
            let id = pending.id.clone();
            pending.ready = true;
            if let Some(msg) = self.connect_session.transfer_ready(&id) {
                self.send_connect(msg);
            } else {
                self.fail_incoming("Handoff was superseded while loading");
            }
        } else {
            self.set_playing_local(
                autoplay && (!self.connect_connected || self.connect_session.is_local_active()),
            );
        }
        true
    }
    pub fn connect_relay(&mut self, url: String) {
        let trimmed = url.trim().to_owned();
        if trimmed.is_empty() {
            self.message("Enter a relay WebSocket URL", true);
            return;
        }
        let (tx, rx) = mpsc::sync_channel(64);
        let register = self.connect_session.register_message();
        self.relay_target_url = Some(trimmed.clone());
        self.relay_wants_connected = true;
        self.relay_retry_at = None;
        self.connect_status = "Connecting…".into();
        self.connect_client = Some(ConnectClient::spawn(trimmed, register, tx));
        self.connect_rx = Some(rx);
        self.connect_connected = false;
    }
    pub fn connect_relay_from_input(&mut self, cx: &mut Context<Self>) {
        let Some(server) = self.server.as_ref() else {
            self.message(
                "Connect to the music account before pairing a relay room.",
                true,
            );
            return;
        };
        let url = self.relay_url_input.read(cx).content.trim().to_owned();
        if !url.starts_with("ws://") && !url.starts_with("wss://") {
            self.message("Relay URL must start with ws:// or wss://", true);
            return;
        }
        self.relay_retry_delay_secs = 2;
        let bytes = url.as_bytes().to_vec();
        let relay_key = format!(
            "muscx://relay-url/{}",
            crate::state_store::account_key(server)
        );
        let save = cx.write_credentials(&relay_key, "muscx relay", &bytes);
        cx.spawn(async move |_, _| {
            let _ = save.await;
        })
        .detach();
        self.connect_relay(url);
        cx.notify();
    }
    pub fn disconnect_relay(&mut self, cx: &mut Context<Self>) {
        self.cancel_incoming_work();
        self.queue_ownership_blocked = false;
        self.relay_wants_connected = false;
        self.relay_target_url = None;
        self.relay_retry_at = None;
        self.relay_retry_delay_secs = 2;
        self.connect_client = None;
        self.connect_rx = None;
        self.connect_connected = false;
        self.connect_status = "Disconnected".into();
        self.connect_session = ConnectSession::new(
            self.connect_session.local_device_id.clone(),
            self.connect_session.local_name.clone(),
            self.connect_session.local_platform,
        );
        self.pending_claim = None;
        if self.persist_sign_in {
            let relay_key = self
                .server
                .as_ref()
                .map(|s| format!("muscx://relay-url/{}", crate::state_store::account_key(s)))
                .unwrap_or_else(|| "muscx://relay-url".into());
            let delete = cx.delete_credentials(&relay_key);
            cx.spawn(async move |_, _| {
                let _ = delete.await;
            })
            .detach();
        }
        self.message("Disconnected from handoff relay", false);
        cx.notify();
    }
    pub fn transfer_to_device(&mut self, target_device_id: String, autoplay: bool) {
        if !self.connect_connected
            || !self.connect_session.is_local_active()
            || self.queue.now().is_none()
        {
            self.message(
                "Start playback here before handing off to another device",
                true,
            );
            return;
        }
        if self.connect_session.pending_outgoing().is_some() || self.outgoing_preparing.is_some() {
            self.message("A handoff is already pending", true);
            return;
        }
        self.cancel_incoming_work();
        self.pause_local();
        let state = self.playback_snapshot();
        if let Err(reason) = state.validate() {
            self.message(reason, true);
            return;
        }
        self.queue_writer.invalidate();
        self.outgoing_preparing = Some(Instant::now());
        let generation = self.queue_generation;
        let writer = self.queue_writer.clone();
        if !self.work(move || {
            writer.barrier();
            Reply::BeginTransfer {
                generation,
                target: target_device_id,
                autoplay,
                state,
            }
        }) {
            self.outgoing_preparing = None;
            self.message("Handoff could not be queued. Try again shortly.", true);
            return;
        }
        self.message("Preparing handoff…", false);
    }
    pub fn device_playback_status(&self) -> String {
        if self.relay_wants_connected && !self.connect_connected {
            return "Connecting devices… If this persists, open connection setup and retry.".into();
        }
        if self.outgoing_preparing.is_some() || self.connect_session.pending_outgoing().is_some() {
            return "Transferring playback… Waiting for the target device to confirm.".into();
        }
        if self.incoming_handoff.is_some() {
            return "Receiving playback… Preparing this computer.".into();
        }
        if let Some(device) = self.connect_session.other_devices().into_iter().find(|d| {
            Some(d.device_id.as_str()) == self.connect_session.active_device_id.as_deref()
        }) {
            return format!("Active on {}", device.name);
        }
        "Playback on this computer".into()
    }
    fn apply_connect_transfer(
        &mut self,
        transfer_id: String,
        state: PlaybackState,
        estimated_position_ms: u64,
    ) {
        self.queue_generation = self.queue_generation.wrapping_add(1);
        self.pending_claim = None;
        self.audio_load = None;
        self.pause_local();
        self.queue_writer.invalidate();
        self.incoming_handoff = Some(IncomingHandoff {
            id: transfer_id.clone(),
            revision: state.revision,
            ready: false,
            started: Instant::now(),
        });
        self.shuffle = state.shuffle;
        self.repeat = state.repeat.to_u8();
        self.set_volume(state.volume);
        let Some(server) = self.server.clone() else {
            self.fail_incoming("Connect to your music server first");
            return;
        };
        let track_ids = state.track_ids;
        let current_index = state.current_index;
        let known: HashMap<String, Track> = self
            .library
            .tracks
            .iter()
            .map(|t| (t.id.clone(), t.clone()))
            .collect();
        let current_epoch = self.transfer_epoch.clone();
        let epoch = current_epoch.fetch_add(1, Ordering::AcqRel) + 1;
        if !self.work(move || {
            let result =
                crate::catalog::transfer_tracks(&server, &track_ids, known, &current_epoch, epoch)
                    .map_err(|e| e.to_string());
            Reply::TransferTracks {
                transfer_id,
                current_index,
                position_ms: estimated_position_ms,
                result,
            }
        }) {
            self.fail_incoming("Handoff preparation was not queued. Resume playback to retry.");
        }
    }
    fn apply_remote_action(&mut self, action: RemoteAction) {
        if !self.connect_session.is_local_active() || self.incoming_handoff.is_some() {
            return;
        }
        match action {
            RemoteAction::Play => {
                if let Some(load) = &mut self.audio_load {
                    load.autoplay = true;
                } else if !self.playing {
                    self.toggle_play();
                }
            }
            RemoteAction::Pause => {
                if let Some(load) = &mut self.audio_load {
                    load.autoplay = false;
                } else if self.playing {
                    self.toggle_play();
                }
            }
            RemoteAction::Toggle => self.toggle_play(),
            RemoteAction::Next => self.next(),
            RemoteAction::Previous => self.previous(),
            RemoteAction::Seek { position_ms } => self.seek(position_ms as f64 / 1000.),
            RemoteAction::SetVolume { volume } => self.set_volume(volume),
            RemoteAction::SetShuffle { enabled } => self.shuffle = enabled,
            RemoteAction::SetRepeat { mode } => self.repeat = mode.to_u8(),
        }
    }
    pub fn remote_queue_snapshot(&self) -> Option<QueueSnapshot> {
        if self.queue_ownership_blocked
            || !self.connect_session.can_persist_queue()
            || self.pending_claim.is_some()
            || self.outgoing_preparing.is_some()
        {
            return None;
        }
        let server = self.server.clone()?;
        let track_ids: Vec<String> = self.queue.tracks.iter().map(|t| t.id.clone()).collect();
        let position_ms = (self.progress.max(0.) * 1000.).round() as u64;
        Some(QueueSnapshot {
            server,
            track_ids,
            current: self.queue.current,
            position_ms,
            index_based: self.index_based_queue,
        })
    }
    pub fn save_remote_queue(&mut self) {
        self.save_remote_queue_inner(false);
    }
    pub fn save_remote_queue_quiet(&mut self) {
        if self.server.is_some() {
            self.save_remote_queue_inner(true);
        }
    }
    fn save_remote_queue_inner(&mut self, silent: bool) {
        if self.queue_ownership_blocked
            || !self.connect_session.can_persist_queue()
            || self.pending_claim.is_some()
            || self.outgoing_preparing.is_some()
        {
            if !silent {
                self.message(
                    "Resume playback here before saving this device's queue",
                    true,
                );
            }
            return;
        }
        if self.server.is_none() {
            if !silent {
                self.message("Connect to a server to save your queue", true);
            }
            return;
        }
        let Some(snapshot) = self.remote_queue_snapshot() else {
            return;
        };
        let track_ids = snapshot.track_ids;
        let count = track_ids.len();
        let current = snapshot.current;
        let position_ms = snapshot.position_ms;
        let cached = snapshot.index_based;
        let server = snapshot.server;
        let writer = self.queue_writer.clone();
        let generation = writer.reserve();
        let queue_generation = self.queue_generation;
        if !silent {
            self.message("Saving queue to server…", false);
        }
        if !self.work(move || {
            let result = writer.run(generation, || {
                let index = cached.unwrap_or_else(|| server.supports_index_based_queue());
                (
                    index,
                    server
                        .save_play_queue(&track_ids, current, position_ms, index)
                        .map(|()| Some(count))
                        .map_err(|e| e.to_string()),
                )
            });
            let (index_based, result) = result.unwrap_or((cached.unwrap_or(false), Ok(None)));
            Reply::QueueSaved {
                generation: queue_generation,
                index_based,
                silent,
                result,
            }
        }) {
            self.queue_save_at = Some(Instant::now() + Duration::from_secs(2));
            if !silent {
                self.message("Queue save was not queued. Wait briefly and retry.", true);
            }
        }
    }
    pub fn load_remote_queue(&mut self) {
        if self.queue_dirty && self.queue.tracks.is_empty() {
            self.message("The local clear has not reached the server yet. Save the empty queue, then retry Resume.", true);
            return;
        }
        let Some(server) = self.server.clone() else {
            self.message("Connect to a server to resume your queue", true);
            return;
        };
        let cached = self.index_based_queue;
        self.queue_generation = self.queue_generation.wrapping_add(1);
        let generation = self.queue_generation;
        self.message("Loading queue from server…", false);
        self.queue_writer.invalidate();
        let writer = self.queue_writer.clone();
        if !self.work(move || {
            writer.barrier();
            let index_based = cached.unwrap_or_else(|| server.supports_index_based_queue());
            let result = server.play_queue(index_based).map_err(|e| e.to_string());
            Reply::QueueLoaded {
                generation,
                index_based,
                result,
            }
        }) {
            self.message(
                "Queue restore was not queued. Wait briefly and retry.",
                true,
            );
        }
    }
    pub fn play_tracks(&mut self, tracks: Vec<Track>, start: usize) {
        let (tracks, start) = crate::playback::playback_order(
            tracks,
            Some(start),
            self.shuffle,
            muscx_core::shuffle::random_seed(),
        );
        self.queue.replace(tracks, start);
        self.start_current();
        self.queue_changed();
    }
    pub fn play_collection(&mut self, tracks: Vec<Track>) {
        let (tracks, start) = crate::playback::playback_order(
            tracks,
            None,
            self.shuffle,
            muscx_core::shuffle::random_seed(),
        );
        self.queue.replace(tracks, start);
        self.start_current();
        self.queue_changed();
    }
    pub fn toggle_play(&mut self) {
        self.queue_generation = self.queue_generation.wrapping_add(1);
        if self.incoming_handoff.is_some() {
            self.cancel_incoming_work();
            self.pause_local();
            self.message("Incoming handoff cancelled", false);
            return;
        }
        if self.queue.now().is_none() {
            return;
        }
        if let Some(load) = &mut self.audio_load {
            load.autoplay = !load.autoplay;
        } else if self.playing {
            self.pause_local();
            self.save_remote_queue_quiet();
        } else {
            if self.audio.as_ref().is_some_and(|a| a.position().is_some())
                && self.pending_claim.is_none()
                && (!self.relay_wants_connected || self.connect_connected)
                && (!self.connect_connected || self.connect_session.is_local_active())
            {
                self.set_playing_local(true);
                return;
            }
            let position = self.progress;
            self.start_current_at(position, true);
        }
    }
    pub fn play_shuffled(&mut self, tracks: Vec<Track>) {
        if tracks.is_empty() {
            return;
        }
        let count = tracks.len();
        self.shuffle = true;
        self.play_collection(tracks);
        self.message(
            format!(
                "Shuffled {} into queue",
                crate::library_editor::counted(count, "song")
            ),
            false,
        );
    }
    pub fn toggle_shuffle(&mut self) {
        self.shuffle = !self.shuffle;
        if self.shuffle {
            let first = self
                .queue
                .current
                .map_or(0, |index| index + 1)
                .min(self.queue.tracks.len());
            let upcoming = muscx_core::shuffle::dispersed_shuffle_tracks(
                &self.queue.tracks[first..],
                muscx_core::shuffle::random_seed(),
            );
            self.queue.tracks.truncate(first);
            self.queue.tracks.extend(upcoming);
            self.queue_generation = self.queue_generation.wrapping_add(1);
            self.queue_changed();
        }
        self.checkpoint();
    }
    pub fn next(&mut self) {
        // When shuffle is enabled, the queue itself is already ordered by dispersed shuffle,
        // so advancing sequentially preserves balanced spacing across tracks and handoffs.
        if self.queue.advance(self.repeat == 1) {
            self.start_current();
        } else {
            self.stop_audio();
            self.progress = 0.;
        }
    }
    pub fn previous(&mut self) {
        if self.progress > 3. {
            self.seek(0.);
        } else if let Some(i) = self.queue.current {
            self.queue.current = Some(i.saturating_sub(1));
            self.start_current();
        }
    }
    pub fn seek(&mut self, seconds: f64) {
        self.queue_generation = self.queue_generation.wrapping_add(1);
        if self.incoming_handoff.is_some() {
            self.cancel_incoming_work();
        }
        if let Some(load) = &self.audio_load {
            let autoplay = load.autoplay;
            self.start_current_at(seconds, autoplay);
            return;
        }
        self.pending_seek = None;
        let total = self.audio.as_ref().and_then(Audio::duration);
        self.progress = total.map_or(seconds.max(0.), |t| seconds.clamp(0., t));
        if let Some(a) = &self.audio
            && let Err(error) = a.command(&["seek", &self.progress.to_string(), "absolute+exact"])
        {
            self.message(error.to_string(), true);
        }
    }
    pub fn set_volume(&mut self, volume: u32) {
        self.volume = volume.min(100);
        self.muted = false;
        if let Some(a) = &self.audio {
            let _ = a.command(&["set", "volume", &self.volume.to_string()]);
            let _ = a.command(&["set", "mute", "no"]);
        }
    }
    pub fn audio_ref(&self) -> Option<&Audio> {
        self.audio.as_ref()
    }
    pub fn apply_audio_settings(&self) {
        if let Some(a) = &self.audio {
            let _ = a.command(&[
                "set",
                "replaygain",
                ["album", "track", "no"][self.gain as usize],
            ]);
        }
    }
    pub fn favorite_tracks(&self) -> Vec<Track> {
        let mut seen = HashSet::new();
        self.library
            .tracks
            .iter()
            .chain(self.queue.tracks.iter())
            .chain(self.search_results.tracks.iter())
            .filter(|track| self.favorites.contains(&track.id) && seen.insert(&track.id))
            .cloned()
            .collect()
    }
    pub fn favorite(&mut self, id: String) {
        if self.favorite_pending.contains(&id) {
            return;
        }
        self.favorite_revision = self.favorite_revision.wrapping_add(1);
        if !self.favorites.remove(&id) {
            self.favorites.insert(id.clone());
        }
        let starred = self.favorites.contains(&id);
        if let Some(server) = self.server.clone() {
            self.favorite_pending.insert(id.clone());
            let request_id = id.clone();
            if !self.work(move || Reply::FavoriteSaved {
                result: server
                    .set_favorite(&request_id, starred, crate::server::FavoriteKind::Track)
                    .map_err(|e| e.to_string()),
                id: request_id,
                starred,
            }) {
                self.favorite_pending.remove(&id);
                if starred {
                    self.favorites.remove(&id);
                } else {
                    self.favorites.insert(id);
                }
                self.message("Favorite was not queued. Wait briefly and try again.", true);
            }
        }
        self.checkpoint();
    }
    pub fn clear_queue(&mut self) {
        self.stop_audio();
        self.queue = Queue::default();
        self.progress = 0.;
        self.queue_changed();
    }
    pub fn clear_upcoming(&mut self) {
        let keep = self.queue.current.map_or(0, |index| index + 1);
        self.queue.tracks.truncate(keep);
        self.queue_generation = self.queue_generation.wrapping_add(1);
        self.queue_changed();
    }
    pub fn remove_queue(&mut self, index: usize) {
        self.queue_generation = self.queue_generation.wrapping_add(1);
        let autoplay = self.playing || self.audio_load.as_ref().is_some_and(|l| l.autoplay);
        let was_current = self.queue.current == Some(index);
        self.queue.remove(index);
        if was_current {
            if self.queue.now().is_some() {
                self.start_current_at(0., autoplay);
            } else {
                self.stop_audio();
                self.progress = 0.;
            }
        }
        self.queue_changed();
    }
    pub fn enqueue(&mut self, tracks: Vec<Track>, next: bool) {
        self.queue.enqueue(tracks, next);
        self.queue_generation = self.queue_generation.wrapping_add(1);
        self.queue_changed();
    }
    pub fn more_search(&mut self, cx: &mut Context<Self>) {
        if self.search_loading {
            return;
        }
        let Some(server) = self.server.clone() else {
            return;
        };
        let query = self.search.read(cx).content.to_string();
        let offset = self.search_offset;
        let generation = self.search_generation.load(Ordering::Acquire);
        let current = self.search_generation.clone();
        self.search_loading = true;
        if !self.work(move || {
            let result = if current.load(Ordering::Acquire) != generation {
                Err("Search cancelled".into())
            } else {
                server
                    .search_paged(&query, 100, offset, 100, offset, 100, offset)
                    .map_err(|e| e.to_string())
            };
            Reply::Search(query, generation, offset, result)
        }) {
            self.search_loading = false;
            self.message("Search was not queued. Wait briefly and retry.", true);
        }
    }
    pub(crate) fn queue_changed(&mut self) {
        // Every local edit supersedes an in-flight restore or save snapshot.
        self.queue_generation = self.queue_generation.wrapping_add(1);
        self.queue_dirty = true;
        self.checkpoint();
        self.queue_save_at = Some(Instant::now() + Duration::from_secs(2));
    }
    pub fn checkpoint(&mut self) {
        use crate::state_store::{AccountState, Preferences};
        self.checkpoint_at = Instant::now();
        if self.store.blocked() {
            self.message("Local state is corrupt or newer than this app. The file is retained and saving is disabled; see the recovery instructions.", true);
        }
        self.saved_state.preferences = Preferences {
            volume: self.volume,
            muted: self.muted,
            gain: self.gain,
            transcode: self.transcode,
            compact: self.compact,
            fallback: self.fallback,
            list_view: self.list_view,
            sort: self.sort,
            queue_open: self.queue_open,
            queue_preference: self.queue_preference,
            compact_sidebar: self.compact_sidebar,
            reduced_motion: self.reduced_motion,
            show_rediscovery: self.show_rediscovery,
            panels: self.panel_layout.clone(),
        };
        if let Some(server) = &self.server {
            self.saved_state.accounts.insert(
                crate::state_store::account_key(server),
                AccountState {
                    favorites: self.favorites.clone(),
                    collections: self.saved_collections.clone(),
                    recent_searches: self.recent_searches.clone(),
                    recently_played: self.recently_played.clone(),
                    queue: self.queue.clone(),
                    progress: self.progress,
                    shuffle: self.shuffle,
                    repeat: self.repeat,
                    server_queue_dirty: self.queue_dirty,
                    queue_writes_blocked: self.queue_ownership_blocked
                        || !self.connect_session.can_persist_queue(),
                },
            );
        }
        self.store.save(&self.saved_state);
    }
    #[cfg(target_os = "windows")]
    pub fn init_accessibility(&mut self, window: &Window) {
        match crate::accessibility::AccessibilityBridge::new(window) {
            Ok(bridge) => self.accessibility = Some(bridge),
            Err(error) => eprintln!("Windows UI Automation bridge unavailable: {error}"),
        }
    }
    #[cfg(target_os = "windows")]
    fn poll_accessibility(&mut self, cx: &mut Context<Self>) {
        use crate::accessibility::{A11yAction, A11ySnapshot};
        let actions = self
            .accessibility
            .as_ref()
            .map(|a| a.drain())
            .unwrap_or_default();
        for action in actions {
            match action {
                A11yAction::PlayPause => self.toggle_play(),
                A11yAction::Previous => self.previous(),
                A11yAction::Next => self.next(),
                A11yAction::ToggleShuffle => {
                    self.toggle_shuffle();
                }
                A11yAction::CycleRepeat => {
                    self.repeat = (self.repeat + 1) % 3;
                    self.checkpoint();
                }
                A11yAction::ToggleMute => {
                    self.muted = !self.muted;
                    if let Some(a) = &self.audio {
                        let _ = a.command(&["set", "mute", if self.muted { "yes" } else { "no" }]);
                    }
                    self.checkpoint();
                }
                A11yAction::ToggleFavoriteCurrent => {
                    if let Some(id) = self.queue.now().map(|t| t.id.clone()) {
                        self.favorite(id);
                    }
                }
                A11yAction::OpenHome => self.navigate(Page::Home, cx),
                A11yAction::OpenSearch => self.navigate(Page::Search, cx),
                A11yAction::OpenLibrary => self.navigate(Page::Albums, cx),
                A11yAction::OpenSettings => self.toggle_page(Page::Settings, cx),
                A11yAction::ToggleQueue => self.toggle_page(Page::Playing, cx),
                A11yAction::ToggleDevices => {
                    self.devices_open = !self.devices_open;
                }
                A11yAction::ToggleLyrics => self.toggle_page(Page::Lyrics, cx),
                A11yAction::Back => self.back(cx),
            }
            cx.notify();
        }
        if let Some(bridge) = &mut self.accessibility {
            let page_label = match &self.page {
                Page::Home => "Home",
                Page::Albums => "Albums",
                Page::Playlists => "Playlists",
                Page::Songs => "Songs",
                Page::Album(_) => "Album",
                Page::Artists => "Artists",
                Page::Playlist(_) => "Playlist",
                Page::Search => "Search",
                Page::Favorites => "Favorites",
                Page::Discover => "Discover",
                Page::Playing => "Now Playing",
                Page::Lyrics => "Lyrics",
                Page::Connect => "Connect",
                Page::Settings => "Settings",
            };
            let current = self.queue.now();
            let now_playing = current.map(|t| (t.title.as_str(), t.artist.as_str()));
            let is_fav = current.is_some_and(|t| self.favorites.contains(&t.id));
            let snapshot = A11ySnapshot::build(
                page_label,
                now_playing,
                self.playing,
                self.volume,
                self.muted,
                self.shuffle,
                self.repeat,
                is_fav,
                !self.history.is_empty(),
                &self.status,
                self.error,
            );
            bridge.update(snapshot);
        }
    }
    #[cfg(target_os = "windows")]
    pub fn init_media_controls(&mut self, window: &Window) {
        match crate::media_controls::MediaControls::new(window) {
            Ok(controls) => self.media_controls = Some(controls),
            Err(_) => self.message(
                "Windows media controls are unavailable. In-app controls still work.",
                true,
            ),
        }
    }
    #[cfg(target_os = "windows")]
    fn poll_media_controls(&mut self) {
        let events = self
            .media_controls
            .as_ref()
            .map(|m| m.drain())
            .unwrap_or_default();
        for action in events {
            match action {
                MediaAction::Play => {
                    if let Some(load) = &mut self.audio_load {
                        load.autoplay = true;
                    } else if !self.playing {
                        self.toggle_play();
                    }
                }
                MediaAction::Pause => {
                    if let Some(load) = &mut self.audio_load {
                        load.autoplay = false;
                    }
                    self.pause_local();
                }
                MediaAction::Stop => self.stop_audio(),
                MediaAction::Next => self.next(),
                MediaAction::Previous => self.previous(),
            }
        }
        if let Some(controls) = &mut self.media_controls {
            let track = self.queue.now();
            let _ = controls.update(
                track.map(|t| t.title.as_str()).unwrap_or(""),
                track.map(|t| t.artist.as_str()).unwrap_or(""),
                self.playing,
                self.server.is_some() && track.is_some() && self.audio.is_some(),
            );
        }
    }
    pub fn flush_state(&mut self) {
        self.checkpoint();
        if self.store.flush().is_err() {
            eprintln!("Local state flush failed");
        }
    }
    fn restore_pairing_input(&self, server: &Server, cx: &mut Context<Self>) {
        if !self.persist_sign_in {
            return;
        }
        let key = format!(
            "muscx://relay-url/{}",
            crate::state_store::account_key(server)
        );
        let restore = cx.read_credentials(&key);
        let epoch = self.epoch;
        cx.spawn(async move |view, cx| {
            if let Ok(Some((_, bytes))) = restore.await
                && let Ok(url) = String::from_utf8(bytes)
            {
                let _ = view.update(cx, |view, cx| {
                    if view.epoch == epoch && !view.relay_wants_connected {
                        view.relay_url_input
                            .update(cx, |input, cx| input.set(&url, cx));
                    }
                });
            }
        })
        .detach();
    }
    pub fn copy_diagnostics(&mut self, cx: &mut Context<Self>) {
        let text = serde_json::json!({
            "app_version": env!("CARGO_PKG_VERSION"), "platform": std::env::consts::OS,
            "music_server_connected": self.server.is_some(), "relay_connected": self.connect_connected,
            "audio_engine_loaded": self.audio.is_some(), "playing": self.playing,
            "audio_runtime": self.audio.as_ref().and_then(Audio::version),
            "loading_audio": self.audio_load.is_some(), "queue_entries": self.queue.tracks.len(),
            "queue_index": self.queue.current, "position_seconds": self.progress,
            "catalog_albums": self.library.albums.len(), "catalog_loading": self.catalog_loading,
            "last_event": crate::diagnostics::code(&self.status, self.error),
        });
        cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
        self.message(
            "Diagnostics copied. No credentials, URLs or track metadata are included.",
            false,
        );
    }
    pub fn text_input_focused(&self, window: &Window, cx: &Context<Self>) -> bool {
        [
            &self.search,
            &self.filter,
            &self.detail_filter,
            &self.address,
            &self.server_name,
            &self.username,
            &self.password,
            &self.relay_url_input,
            &self.playlist_name,
            &self.playlist_comment,
            &self.playlist_search,
        ]
        .iter()
        .any(|input| input.focus_handle(cx).is_focused(window))
    }
    pub fn playback_space_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.keystroke.key == "tab" {
            self.keyboard_focus_visible = true;
            cx.notify();
        }
        if event.keystroke.key != "space" || self.text_input_focused(window, cx) {
            return;
        }
        self.space_playback_pressed = true;
        if !event.is_held {
            self.toggle_play();
        }
        window.prevent_default();
        cx.stop_propagation();
        cx.notify();
    }
    pub fn playback_space_up(
        &mut self,
        event: &KeyUpEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.keystroke.key == "space" && self.space_playback_pressed {
            self.space_playback_pressed = false;
            // GPUI turns Space key releases into clicks on focused controls.
            // Consume this release so playback is the only action for the key.
            window.prevent_default();
            cx.stop_propagation();
        }
    }
    pub fn keyboard(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.playlist_dialog.is_some() {
            match event.keystroke.key.as_str() {
                "escape" => {
                    self.close_playlist_dialog(window, cx);
                    cx.stop_propagation();
                }
                "tab" => {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev();
                    } else {
                        window.focus_next();
                    }
                    if !self.menu_focus.contains_focused(window, cx) {
                        window.focus(if event.keystroke.modifiers.shift {
                            &self.dialog_last_focus
                        } else {
                            &self.dialog_first_focus
                        });
                    }
                    cx.stop_propagation();
                }
                _ => {}
            }
            return;
        }
        if event.keystroke.key == "tab" {
            if event.keystroke.modifiers.shift {
                window.focus_prev();
            } else {
                window.focus_next();
            }
            cx.stop_propagation();
            return;
        }
        let in_input = self.text_input_focused(window, cx);
        let key = event.keystroke.key.as_str();
        if key == "escape" {
            self.close_popup(window, cx);
            self.devices_open = false;
            self.library_menu_open = false;
            self.set_queue_open(false);
            cx.notify();
            return;
        }
        if in_input {
            if key == "enter" && self.page == Page::Connect {
                self.connect(false, cx);
            }
            return;
        }
        match key {
            "space" => self.toggle_play(),
            "q" => self.set_queue_open(!self.queue_open),
            "left" => self.seek((self.progress - 5.).max(0.)),
            "right" => self.seek(self.progress + 5.),
            "up" => self.set_volume(self.volume.saturating_add(5)),
            "down" => self.set_volume(self.volume.saturating_sub(5)),
            "f" => {
                if let Some(t) = self.queue.now() {
                    self.favorite(t.id.clone());
                }
            }
            "]" => self.next(),
            "[" => self.previous(),
            "/" => {
                window.focus(&self.search.focus_handle(cx));
            }
            "1" => self.navigate(Page::Home, cx),
            "2" => self.navigate(Page::Albums, cx),
            "3" => {
                self.artist_detail = false;
                self.navigate(Page::Artists, cx);
            }
            "4" => self.navigate(Page::Playlists, cx),
            "5" => self.navigate(Page::Favorites, cx),
            "6" => self.navigate(Page::Discover, cx),
            "," => self.toggle_page(Page::Settings, cx),
            "l" => self.toggle_page(Page::Lyrics, cx),
            "p" => self.set_queue_open(!self.queue_open),
            "r" => self.repeat = (self.repeat + 1) % 3,
            "s" => self.toggle_shuffle(),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}
