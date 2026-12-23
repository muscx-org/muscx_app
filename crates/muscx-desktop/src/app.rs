use crate::{
    artwork::{ArtworkRequests, cover_color, gpui_image_format},
    audio::Audio,
    connect_client::{ConnectClient, ConnectTransportEvent},
    input::TextInput,
    layout::{PanelDrag, PanelLayout},
    model::*,
    persistence::QueueWriter,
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
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

pub struct QueueSnapshot {
    pub server: Server,
    pub track_ids: Vec<String>,
    pub current: Option<usize>,
    pub position_ms: u64,
    pub index_based: Option<bool>,
}
struct IncomingHandoff {
    id: String,
    revision: u64,
    ready: bool,
}
struct AudioLoad {
    path: String,
    position: f64,
    autoplay: bool,
    started: Instant,
    loaded: bool,
    seek_sent: bool,
}

pub enum Reply {
    Ping(Result<(Server, String), String>),
    Library(Result<(Server, Library), String>),
    Album(String, Result<Album, String>),
    Playlist(String, Result<Playlist, String>),
    Search(String, Result<SearchResults, String>),
    Cover(String, Result<(Vec<u8>, u32), String>),
    SessionSaved(Result<(), String>),
    Artist(String, Result<Artist, String>),
    QueueSaved {
        index_based: bool,
        silent: bool,
        result: Result<Option<usize>, String>,
    },
    QueueLoaded {
        index_based: bool,
        result: Result<Option<RemotePlayQueue>, String>,
    },
    TransferTracks {
        transfer_id: String,
        current_index: Option<usize>,
        position_ms: u64,
        result: Result<Vec<Track>, String>,
    },
    SendTransfer(ClientMessage),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LibraryFilter {
    Playlists,
    Artists,
    Albums,
}

pub struct Muscx {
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
    pub context_track_row: Option<usize>,
    pub search_results: SearchResults,
    pub search_results_query: String,
    pub search_category: SearchCategory,
    pub covers: HashMap<String, Arc<Image>>,
    pub artwork_requests: Rc<RefCell<ArtworkRequests>>,
    pub detail_scroll: ScrollHandle,
    pub detail_filter: Entity<TextInput>,
    pub detail_sort: u8,
    pub detail_menu_open: bool,
    pub detail_search_open: bool,
    pub saved_collections: HashSet<String>,
    pub index_based_queue: Option<bool>,
    pub pending_seek: Option<f64>,
    pub queue_writer: QueueWriter,
    incoming_handoff: Option<IncomingHandoff>,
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
    tx: mpsc::Sender<(u64, Reply)>,
    rx: mpsc::Receiver<(u64, Reply)>,
    epoch: u64,
    audio: Option<Audio>,
    last_tick: Instant,
    last_query: String,
    query_changed: Instant,
    search_pending: bool,
}

impl Muscx {
    pub fn new(cx: &mut Context<Self>) -> Self {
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
        let (tx, rx) = mpsc::channel();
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
                        match crate::session::SavedSession::decode(&bytes, crate::session::now())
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
            queue_open: true,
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
            busy: true,
            context_track: None,
            context_track_row: None,
            search_results: SearchResults::default(),
            search_results_query: String::new(),
            search_category: SearchCategory::All,
            covers: HashMap::new(),
            artwork_requests: Rc::default(),
            detail_scroll: ScrollHandle::new(),
            detail_filter,
            detail_sort: 0,
            detail_menu_open: false,
            detail_search_open: false,
            saved_collections: HashSet::new(),
            index_based_queue: None,
            pending_seek: None,
            queue_writer: QueueWriter::default(),
            incoming_handoff: None,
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
            last_tick: Instant::now(),
            last_query: String::new(),
            query_changed: Instant::now(),
            search_pending: false,
        };
        if let Ok(url) = std::env::var("MUSCX_RELAY_URL")
            && !url.trim().is_empty()
        {
            let trimmed = url.trim().to_owned();
            state
                .relay_url_input
                .update(cx, |input, cx| input.set(&trimmed, cx));
            state.connect_relay(trimmed);
        } else {
            let restore_relay = cx.read_credentials("muscx://relay-url");
            cx.spawn(async move |view, cx| {
                if let Ok(Some((_, bytes))) = restore_relay.await
                    && let Ok(url) = String::from_utf8(bytes)
                {
                    let trimmed = url.trim().to_owned();
                    if !trimmed.is_empty() {
                        let _ = view.update(cx, |view, cx| {
                            if !view.relay_wants_connected && !view.connect_connected {
                                view.relay_url_input
                                    .update(cx, |input, cx| input.set(&trimmed, cx));
                                view.connect_relay(trimmed);
                                cx.notify();
                            }
                        });
                    }
                }
            })
            .detach();
        }
        state
    }
    pub fn toggle_page(&mut self, page: Page, cx: &mut Context<Self>) {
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
    pub fn navigate(&mut self, page: Page, cx: &mut Context<Self>) {
        self.library_menu_open = false;
        if self.page != page {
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
                self.busy = true;
                self.work(move || {
                    let result = server.album(&id).map_err(|e| e.to_string());
                    Reply::Album(id, result)
                });
            }
            Page::Playlist(id)
                if self
                    .library
                    .playlists
                    .iter()
                    .any(|a| a.id == id && a.tracks.is_empty()) =>
            {
                self.busy = true;
                self.work(move || {
                    let result = server.playlist(&id).map_err(|e| e.to_string());
                    Reply::Playlist(id, result)
                });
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
            self.work(move || {
                Reply::Artist(
                    id.clone(),
                    server.artist(&id).map_err(|error| error.to_string()),
                )
            });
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
    }
    pub fn toggle_collection_play(&mut self, tracks: Vec<Track>) {
        if tracks.is_empty() {
            return;
        }
        if self
            .queue
            .tracks
            .iter()
            .map(|track| &track.id)
            .eq(tracks.iter().map(|track| &track.id))
        {
            self.toggle_play();
        } else {
            self.play_tracks(tracks, 0);
        }
    }
    fn work(&self, work: impl FnOnce() -> Reply + Send + 'static) {
        let tx = self.tx.clone();
        let epoch = self.epoch;
        std::thread::spawn(move || {
            let _ = tx.send((epoch, work()));
        });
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
        self.work(move || {
            Reply::Library(
                server
                    .ping()
                    .and_then(|_| server.library())
                    .map(|library| (server, library))
                    .map_err(|error| error.to_string()),
            )
        });
    }
    pub fn retry_saved_server(&mut self, cx: &mut Context<Self>) {
        if !self.busy
            && let Some(server) = self.saved_server.clone()
        {
            self.restore_server(server, cx);
        }
    }
    fn save_session(&self, server: &Server, cx: &mut Context<Self>) {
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
                self.queue_writer.invalidate();
                self.cancel_incoming_work();
                self.epoch += 1;
                self.index_based_queue = None;
                self.pending_seek = None;
                self.artwork_requests = Rc::default();
                self.artist_requests.clear();
                self.busy = true;
                self.message(
                    if test_only {
                        "Testing connection…"
                    } else {
                        "Loading your library…"
                    },
                    false,
                );
                self.work(move || {
                    let result = server.ping().map_err(|e| e.to_string());
                    if test_only {
                        Reply::Ping(result.map(|info| (server, info)))
                    } else {
                        Reply::Library(result.and_then(|_| {
                            server
                                .library()
                                .map(|library| (server, library))
                                .map_err(|e| e.to_string())
                        }))
                    }
                });
            }
            Err(e) => self.message(e.to_string(), true),
        }
        cx.notify();
    }
    pub fn demo(&mut self, cx: &mut Context<Self>) {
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
        self.busy = false;
        self.server = None;
        self.saved_server = None;
        self.index_based_queue = None;
        self.pending_seek = None;
        self.library = Library::demo();
        self.selected_artist = "Clara Vance".into();
        self.selected_artist_id = "Clara Vance".into();
        self.covers.clear();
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
    }
    pub fn message(&mut self, text: impl Into<String>, error: bool) {
        self.status = text.into();
        self.error = error;
        self.toast_id = self.toast_id.wrapping_add(1);
        self.status_since = Instant::now();
    }
    fn tick(&mut self, cx: &mut Context<Self>) {
        let elapsed = self.last_tick.elapsed().as_secs_f64();
        self.last_tick = Instant::now();
        let mut changed = false;
        if !self.status.is_empty()
            && self.status_since.elapsed() > Duration::from_secs(if self.error { 7 } else { 4 })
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
                            self.saved_server = None;
                            self.stop_audio();
                            self.queue = Queue::default();
                            self.progress = 0.;
                            self.favorites.clear();
                            self.search_results = SearchResults::default();
                            self.search_results_query.clear();
                            self.covers.clear();
                            self.cover_colors.clear();
                            self.artwork_requests = Rc::default();
                            self.artist_requests.clear();
                            self.saved_collections.clear();
                            self.index_based_queue = None;
                            self.pending_seek = None;
                            self.library = library;
                            self.server = Some(server.clone());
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
                        }
                        Err(e) => self.message(e, true),
                    }
                }
                Reply::Album(_id, result) => {
                    self.busy = false;
                    match result {
                        Ok(album) => {
                            self.request_album_artist(&album);
                            self.library.ingest_album(album);
                        }
                        Err(e) => self.message(e, true),
                    }
                }
                Reply::Playlist(id, result) => {
                    self.busy = false;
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
                Reply::Search(query, result) => {
                    if query == self.search.read(cx).content.as_ref() {
                        match result {
                            Ok(results) => {
                                self.library.ingest_tracks(&results.tracks);
                                for album in &results.albums {
                                    self.library.merge_album(album.clone());
                                }
                                for artist in &results.artists {
                                    if !self.library.artists.iter().any(|old| old.id == artist.id) {
                                        self.library.artists.push(artist.clone());
                                    }
                                }
                                self.search_results = results;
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
                Reply::Artist(_id, result) => {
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
                Reply::QueueSaved {
                    index_based,
                    silent,
                    result,
                } => {
                    self.index_based_queue = Some(index_based);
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
                    index_based,
                    result,
                } => {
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
                            self.start_current_at(remote.position_ms as f64 / 1000., false);
                            self.message(format!("Loaded {count} tracks from {from}"), false);
                        }
                        Ok(None) => self.message("No saved queue on server", false),
                        Err(error) => self.message(error, true),
                    }
                }
                Reply::SendTransfer(msg) => {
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
                Reply::Cover(id, result) => {
                    let image = result.ok().and_then(|(bytes, color)| {
                        self.cover_colors.insert(id.clone(), color);
                        gpui_image_format(&bytes)
                            .map(|format| Arc::new(Image::from_bytes(format, bytes)))
                    });
                    self.artwork_requests
                        .borrow_mut()
                        .finish(&id, image.is_some());
                    if let Some(image) = image {
                        self.covers.insert(id, image);
                    }
                }
            }
        }
        if let Some(server) = self.server.clone() {
            let requests = self.artwork_requests.borrow_mut().begin();
            for id in requests {
                let server = server.clone();
                self.work(move || {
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
                });
            }
        }
        let query = self.search.read(cx).content.to_string();
        if query != self.last_query {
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
            if let Some(server) = self.server.clone()
                && !query.trim().is_empty()
            {
                self.work(move || {
                    let result = server.search(&query).map_err(|e| e.to_string());
                    Reply::Search(query, result)
                });
            }
        }
        let mut connect_events = Vec::new();
        if let Some(rx) = &self.connect_rx {
            while let Ok(event) = rx.try_recv() {
                connect_events.push(event);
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
                            if state.active_device_id != self.connect_session.local_device_id {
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
        if self.connect_connected && self.last_state_sent.elapsed() > Duration::from_secs(1) {
            self.last_state_sent = Instant::now();
            if self.connect_session.is_local_active()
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
            if let Some(error) = self.audio.as_ref().and_then(|a| a.poll_events().error) {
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
            if self
                .queue
                .now()
                .is_some_and(|t| self.progress >= t.duration as f64 && t.duration > 0)
                || self.audio.as_ref().is_some_and(|a| a.eof())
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
        if changed {
            cx.notify();
        }
    }
    pub fn stop_audio(&mut self) {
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
        self.cancel_incoming_work();
        if self.connect_connected
            && (!self.connect_session.is_local_active()
                || self.connect_session.pending_outgoing().is_some())
        {
            self.pause_local();
            self.progress = position_secs;
            self.pending_claim = Some((position_secs, autoplay));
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
        self.audio_load = None;
        self.pending_seek = None;
        self.pause_local();
        let track = self
            .queue
            .now()
            .ok_or_else(|| anyhow::anyhow!("Queue is empty"))?;
        let total = track.duration as f64;
        let position = if total > 0. {
            position_secs.clamp(0., total)
        } else {
            position_secs.max(0.)
        };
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
        audio.command(&["set", "pause", "yes"])?;
        self.audio_load = Some(AudioLoad {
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
        let events = audio.poll_events();
        let error = events.error.or_else(|| {
            (load.started.elapsed() > Duration::from_secs(25))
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
            self.set_playing_local(autoplay);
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
        let url = self.relay_url_input.read(cx).content.trim().to_owned();
        if !url.starts_with("ws://") && !url.starts_with("wss://") {
            self.message("Relay URL must start with ws:// or wss://", true);
            return;
        }
        self.relay_retry_delay_secs = 2;
        let bytes = url.as_bytes().to_vec();
        let save = cx.write_credentials("muscx://relay-url", "muscx relay", &bytes);
        cx.spawn(async move |_, _| {
            let _ = save.await;
        })
        .detach();
        self.connect_relay(url);
        cx.notify();
    }
    pub fn disconnect_relay(&mut self, cx: &mut Context<Self>) {
        self.relay_wants_connected = false;
        self.relay_target_url = None;
        self.relay_retry_at = None;
        self.relay_retry_delay_secs = 2;
        self.connect_client = None;
        self.connect_rx = None;
        self.connect_connected = false;
        self.connect_status = "Disconnected".into();
        self.connect_session.disconnected();
        self.pending_claim = None;
        let delete = cx.delete_credentials("muscx://relay-url");
        cx.spawn(async move |_, _| {
            let _ = delete.await;
        })
        .detach();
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
        if self.connect_session.pending_outgoing().is_some() {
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
        let msg = self.connect_session.prepare_transfer(
            target_device_id,
            state,
            autoplay,
            crate::session::now() * 1000,
        );
        self.queue_writer.invalidate();
        let writer = self.queue_writer.clone();
        self.work(move || {
            writer.barrier();
            Reply::SendTransfer(msg)
        });
        self.message("Preparing handoff…", false);
    }
    fn apply_connect_transfer(
        &mut self,
        transfer_id: String,
        state: PlaybackState,
        estimated_position_ms: u64,
    ) {
        self.pending_claim = None;
        self.audio_load = None;
        self.pause_local();
        self.queue_writer.invalidate();
        self.incoming_handoff = Some(IncomingHandoff {
            id: transfer_id.clone(),
            revision: state.revision,
            ready: false,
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
        self.work(move || {
            let mut tracks = Vec::with_capacity(track_ids.len());
            let mut error = None;
            for id in track_ids {
                if let Some(track) = known.get(&id) {
                    tracks.push(track.clone());
                } else {
                    match server.song(&id) {
                        Ok(track) => tracks.push(track),
                        Err(e) => {
                            error = Some(e.to_string());
                            break;
                        }
                    }
                }
            }
            Reply::TransferTracks {
                transfer_id,
                current_index,
                position_ms: estimated_position_ms,
                result: match error {
                    Some(err) => Err(err),
                    None => Ok(tracks),
                },
            }
        });
    }
    fn apply_remote_action(&mut self, action: RemoteAction) {
        if !self.connect_session.is_local_active() || self.incoming_handoff.is_some() {
            return;
        }
        match action {
            RemoteAction::Play => {
                if !self.playing {
                    self.toggle_play();
                }
            }
            RemoteAction::Pause => {
                if self.playing {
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
        if !self.connect_session.can_persist_queue() || self.pending_claim.is_some() {
            return None;
        }
        let server = self.server.clone()?;
        if self.queue.tracks.is_empty() {
            return None;
        }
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
        if self.server.is_some() && !self.queue.tracks.is_empty() {
            self.save_remote_queue_inner(true);
        }
    }
    fn save_remote_queue_inner(&mut self, silent: bool) {
        if !self.connect_session.can_persist_queue() || self.pending_claim.is_some() {
            if !silent {
                self.message(
                    "Resume playback here before saving this device's queue",
                    true,
                );
            }
            return;
        }
        let Some(server) = self.server.clone() else {
            if !silent {
                self.message("Connect to a server to save your queue", true);
            }
            return;
        };
        let track_ids: Vec<_> = self.queue.tracks.iter().map(|t| t.id.clone()).collect();
        let count = track_ids.len();
        let current = self.queue.current;
        let position_ms = (self.progress.max(0.) * 1000.).round() as u64;
        let cached = self.index_based_queue;
        let writer = self.queue_writer.clone();
        let generation = writer.reserve();
        if !silent {
            self.message("Saving queue to server…", false);
        }
        self.work(move || {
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
                index_based,
                silent,
                result,
            }
        });
    }
    pub fn load_remote_queue(&mut self) {
        let Some(server) = self.server.clone() else {
            self.message("Connect to a server to resume your queue", true);
            return;
        };
        let cached = self.index_based_queue;
        self.message("Loading queue from server…", false);
        self.work(move || {
            let index_based = cached.unwrap_or_else(|| server.supports_index_based_queue());
            let result = server.play_queue(index_based).map_err(|e| e.to_string());
            Reply::QueueLoaded {
                index_based,
                result,
            }
        });
    }
    pub fn play_tracks(&mut self, tracks: Vec<Track>, start: usize) {
        self.queue.replace(tracks, start);
        self.start_current();
    }
    pub fn toggle_play(&mut self) {
        if self.queue.now().is_none() {
            return;
        }
        if self.playing {
            self.pause_local();
            self.save_remote_queue_quiet();
        } else {
            let position = self.progress;
            self.start_current_at(position, true);
        }
    }
    pub fn next(&mut self) {
        if self.shuffle && self.queue.tracks.len() > 1 {
            let i = self.queue.current.unwrap_or(0);
            self.queue.current = Some(
                (i + 1
                    + (std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_nanos() as usize
                        % self.queue.tracks.len().saturating_sub(1).max(1)))
                    % self.queue.tracks.len(),
            );
            self.start_current();
        } else if self.queue.advance(self.repeat == 1) {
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
        if self.incoming_handoff.is_some() {
            self.cancel_incoming_work();
        }
        if let Some(load) = &self.audio_load {
            let autoplay = load.autoplay;
            self.start_current_at(seconds, autoplay);
            return;
        }
        self.pending_seek = None;
        let total = self.queue.now().map(|t| t.duration).unwrap_or(0) as f64;
        self.progress = seconds.clamp(0., total);
        if let Some(a) = &self.audio {
            let _ = a.command(&["seek", &self.progress.to_string(), "absolute+exact"]);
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
    pub fn favorite(&mut self, id: String) {
        if !self.favorites.remove(&id) {
            self.favorites.insert(id);
        }
    }
    pub fn clear_queue(&mut self) {
        self.stop_audio();
        self.queue = Queue::default();
        self.progress = 0.;
    }
    pub fn remove_queue(&mut self, index: usize) {
        let was_current = self.queue.current == Some(index);
        self.queue.remove(index);
        if was_current {
            if self.queue.now().is_some() {
                self.start_current();
            } else {
                self.stop_audio();
                self.progress = 0.;
            }
        }
    }
    pub fn keyboard(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let inputs = [
            &self.search,
            &self.filter,
            &self.detail_filter,
            &self.address,
            &self.server_name,
            &self.username,
            &self.password,
        ];
        let in_input = inputs
            .iter()
            .any(|input| input.focus_handle(cx).is_focused(window));
        let key = event.keystroke.key.as_str();
        if key == "escape" {
            self.library_menu_open = false;
            self.detail_menu_open = false;
            self.context_track = None;
            window.focus(&self.focus);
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
            "q" => self.queue_open = !self.queue_open,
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
            "3" => self.navigate(Page::Artists, cx),
            "4" => {
                if let Some(p) = self.library.playlists.first() {
                    self.navigate(Page::Playlist(p.id.clone()), cx);
                }
            }
            "5" => self.navigate(Page::Favorites, cx),
            "6" => self.navigate(Page::Discover, cx),
            "," => self.toggle_page(Page::Settings, cx),
            "l" => self.toggle_page(Page::Lyrics, cx),
            "p" => self.navigate(Page::Playing, cx),
            "r" => self.repeat = (self.repeat + 1) % 3,
            "s" => self.shuffle = !self.shuffle,
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}
