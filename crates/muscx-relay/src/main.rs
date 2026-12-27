//! Room-scoped coordinator: targets prepare paused; only the relay commits ownership.
use axum::{
    Router,
    extract::{
        Query, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};
use muscx_core::connect::{
    ClientMessage, DeviceInfo, MAX_MESSAGE_BYTES, PlaybackState, ServerMessage, TRANSFER_TIMEOUT_MS,
};
use serde::Deserialize;
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::sync::{RwLock, Semaphore, mpsc, watch};
const MAX_ROOMS: usize = 64;
const MAX_PEERS: usize = 16;
const OUTBOUND_CAPACITY: usize = 16;
type Outbound = mpsc::Sender<Arc<str>>;
#[derive(Clone)]
struct AppState {
    rooms: Arc<RwLock<HashMap<String, Room>>>,
    required_token: Option<String>,
    connections: Arc<Semaphore>,
    next_connection: Arc<AtomicU64>,
}
impl Default for AppState {
    fn default() -> Self {
        Self {
            rooms: Arc::default(),
            required_token: None,
            connections: Arc::new(Semaphore::new(128)),
            next_connection: Arc::new(AtomicU64::new(1)),
        }
    }
}
#[derive(Default)]
struct Room {
    peers: HashMap<String, Peer>,
    last_state: Option<PlaybackState>,
    revision: u64,
    pending: Option<PendingTransfer>,
}
struct PendingTransfer {
    id: String,
    source: String,
    target: String,
    target_connection: u64,
    state: PlaybackState,
    autoplay: bool,
    started_ms: u64,
}
struct Peer {
    info: DeviceInfo,
    connection: u64,
    tx: Outbound,
    stop: watch::Sender<bool>,
}
impl Peer {
    fn send_text(&self, text: Arc<str>) {
        send_text(&self.tx, &self.stop, text);
    }
    fn send(&self, message: ServerMessage) {
        send(&self.tx, &self.stop, message);
    }
}
impl Room {
    fn broadcast(&self, message: ServerMessage) {
        if let Ok(json) = serde_json::to_string(&message) {
            let text: Arc<str> = json.into();
            for peer in self.peers.values() {
                peer.send_text(text.clone());
            }
        }
    }
    fn devices(&self) {
        let mut devices: Vec<_> = self.peers.values().map(|p| p.info.clone()).collect();
        devices.sort_by(|a, b| a.device_id.cmp(&b.device_id));
        self.broadcast(ServerMessage::Devices { devices });
    }
    fn commit(&mut self, mut state: PlaybackState) {
        self.revision = self.revision.saturating_add(1);
        state.revision = self.revision;
        state.sent_at_ms = now_ms();
        self.last_state = Some(state.clone());
        self.broadcast(ServerMessage::State { state });
    }
    fn snapshot(&self, tx: &Outbound, stop: &watch::Sender<bool>) {
        send(
            tx,
            stop,
            ServerMessage::State {
                state: self.last_state.clone().unwrap_or_default(),
            },
        );
    }
    fn fail_transfer(&mut self, reason: &str) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        let mut state = self.last_state.clone().unwrap_or_default();
        state.playing = false;
        self.commit(state);
        let failed = ServerMessage::TransferFailed {
            transfer_id: pending.id,
            device_id: pending.target.clone(),
            reason: reason.into(),
        };
        for id in [&pending.source, &pending.target] {
            if let Some(peer) = self.peers.get(id) {
                peer.send(failed.clone());
            }
        }
    }
    fn expire(&mut self, now: u64) {
        if self
            .pending
            .as_ref()
            .is_some_and(|p| now.saturating_sub(p.started_ms) >= TRANSFER_TIMEOUT_MS)
        {
            self.fail_transfer("Target did not become ready in time. Resume playback to retry.");
        }
    }
}
#[derive(Deserialize)]
struct WsParams {
    room: String,
    #[serde(default)]
    token: String,
}
fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn valid_id(id: &str) -> bool {
    !id.trim().is_empty() && id.len() <= 128
}
fn send(tx: &Outbound, stop: &watch::Sender<bool>, message: ServerMessage) {
    match serde_json::to_string(&message) {
        Ok(json) => send_text(tx, stop, json.into()),
        Err(_) => {
            let _ = stop.send(true);
        }
    }
}
fn send_text(tx: &Outbound, stop: &watch::Sender<bool>, text: Arc<str>) {
    if tx.try_send(text).is_err() {
        let _ = stop.send(true);
    }
}
fn error(tx: &Outbound, stop: &watch::Sender<bool>, message: &str) {
    send(
        tx,
        stop,
        ServerMessage::Error {
            message: message.into(),
        },
    );
}
#[tokio::main]
async fn main() {
    let bind: SocketAddr = std::env::var("MUSCX_RELAY_BIND")
        .unwrap_or_else(|_| "127.0.0.1:8787".into())
        .parse()
        .expect("Invalid MUSCX_RELAY_BIND");
    let state = AppState {
        required_token: std::env::var("MUSCX_RELAY_TOKEN")
            .ok()
            .filter(|v| !v.is_empty()),
        ..Default::default()
    };
    let listener = tokio::net::TcpListener::bind(bind)
        .await
        .expect("Could not bind relay");
    println!("muscx-relay listening on ws://{bind}/ws");
    axum::serve(listener, router(state))
        .await
        .expect("relay error");
}
fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/ws", get(ws_handler))
        .with_state(state)
}
async fn ws_handler(
    Query(params): Query<WsParams>,
    State(state): State<AppState>,
    ws: Result<WebSocketUpgrade, axum::extract::ws::rejection::WebSocketUpgradeRejection>,
) -> Response {
    if !valid_id(&params.room) {
        return (StatusCode::BAD_REQUEST, "Invalid room").into_response();
    }
    if state
        .required_token
        .as_ref()
        .is_some_and(|expected| expected != &params.token)
    {
        return (StatusCode::UNAUTHORIZED, "Invalid relay token").into_response();
    }
    let Ok(permit) = state.connections.clone().try_acquire_owned() else {
        return (StatusCode::SERVICE_UNAVAILABLE, "Connection limit reached").into_response();
    };
    let ws = match ws {
        Ok(ws) => ws,
        Err(e) => return e.into_response(),
    };
    ws.max_message_size(MAX_MESSAGE_BYTES)
        .max_frame_size(MAX_MESSAGE_BYTES)
        .on_upgrade(move |socket| async move {
            let _permit = permit;
            handle_socket(socket, params.room, state).await;
        })
}
async fn handle_socket(mut socket: WebSocket, room_id: String, state: AppState) {
    let (tx, mut rx) = mpsc::channel::<Arc<str>>(OUTBOUND_CAPACITY);
    let (stop, mut stopped) = watch::channel(false);
    let connection = state.next_connection.fetch_add(1, Ordering::Relaxed);
    let mut device_id = None;
    let mut interval = tokio::time::interval(Duration::from_secs(1));
    let started = tokio::time::Instant::now();
    let mut last_seen = started;
    loop {
        tokio::select! {
            _ = stopped.changed() => break,
            _ = interval.tick() => {
                if (device_id.is_none() && started.elapsed() > Duration::from_secs(5)) || last_seen.elapsed() > Duration::from_secs(60) { break; }
                if let Some(room) = state.rooms.write().await.get_mut(&room_id) { room.expire(now_ms()); }
            }
            outbound = rx.recv() => {
                let Some(text) = outbound else { break };
                if !matches!(tokio::time::timeout(Duration::from_secs(3), socket.send(Message::Text(text.to_string().into()))).await, Ok(Ok(()))) { break; }
            }
            inbound = socket.recv() => {
                let Some(Ok(message)) = inbound else { break }; last_seen = tokio::time::Instant::now();
                match message {
                    Message::Text(text) => match serde_json::from_str::<ClientMessage>(&text) { Ok(msg) => handle_message(msg, &room_id, &state, &tx, &stop, connection, &mut device_id).await, Err(_) => error(&tx, &stop, "Invalid Connect message") },
                    Message::Close(_) => break, _ => {}
                }
            }
        }
    }
    let _ = tokio::time::timeout(Duration::from_secs(1), socket.send(Message::Close(None))).await;
    remove_connection(&room_id, &state, device_id.as_deref(), connection).await;
}
async fn remove_connection(room_id: &str, state: &AppState, id: Option<&str>, connection: u64) {
    let Some(id) = id else { return };
    let mut rooms = state.rooms.write().await;
    if let Some(room) = rooms.get_mut(room_id) {
        if !room
            .peers
            .get(id)
            .is_some_and(|peer| peer.connection == connection)
        {
            return;
        }
        if room
            .pending
            .as_ref()
            .is_some_and(|p| p.source == id || p.target == id)
        {
            room.fail_transfer("A handoff device disconnected. Resume playback to retry.");
        }
        room.peers.remove(id);
        if room.peers.is_empty() {
            rooms.remove(room_id);
        } else {
            if let Some(mut last) = room.last_state.clone()
                && last.active_device_id == id
            {
                last.playing = false;
                room.commit(last);
            }
            room.devices();
        }
    }
}
async fn handle_message(
    msg: ClientMessage,
    room_id: &str,
    state: &AppState,
    tx: &Outbound,
    stop: &watch::Sender<bool>,
    connection: u64,
    device_id: &mut Option<String>,
) {
    let mut rooms = state.rooms.write().await;
    if let ClientMessage::Register {
        device_id: id,
        name,
        platform,
    } = msg
    {
        if device_id.is_some() {
            error(tx, stop, "Connection is already registered");
            return;
        }
        if !valid_id(&id) || name.len() > 256 {
            error(tx, stop, "Invalid device identity");
            return;
        }
        if !rooms.contains_key(room_id) && rooms.len() >= MAX_ROOMS {
            error(tx, stop, "Room limit reached");
            return;
        }
        let room = rooms.entry(room_id.into()).or_default();
        if room.peers.len() >= MAX_PEERS && !room.peers.contains_key(&id) {
            error(tx, stop, "Room device limit reached");
            return;
        }
        if let Some(previous) = room.peers.remove(&id) {
            let _ = previous.stop.send(true);
            if room
                .pending
                .as_ref()
                .is_some_and(|p| p.source == id || p.target == id)
            {
                room.fail_transfer("A handoff connection was replaced");
            }
        }
        room.peers.insert(
            id.clone(),
            Peer {
                info: DeviceInfo {
                    device_id: id.clone(),
                    name,
                    platform,
                    last_seen_ms: now_ms(),
                },
                connection,
                tx: tx.clone(),
                stop: stop.clone(),
            },
        );
        *device_id = Some(id);
        room.devices();
        room.snapshot(tx, stop);
        return;
    }
    let Some(from) = device_id.as_deref() else {
        error(tx, stop, "Register before sending commands");
        return;
    };
    let Some(room) = rooms.get_mut(room_id) else {
        return;
    };
    let Some(peer) = room.peers.get_mut(from) else {
        return;
    };
    if peer.connection != connection {
        return;
    }
    peer.info.last_seen_ms = now_ms();
    room.expire(now_ms());
    match msg {
        ClientMessage::Register { .. } => unreachable!(),
        ClientMessage::Claim {
            claim_id,
            mut state,
        } => {
            if claim_id.is_empty() || claim_id.len() > 256 {
                error(tx, stop, "Invalid playback claim");
                return;
            }
            if let Err(reason) = state.validate() {
                error(tx, stop, reason);
                return;
            }
            room.fail_transfer("Handoff superseded by local playback");
            state.active_device_id = from.into();
            room.commit(state);
            send(
                tx,
                stop,
                ServerMessage::ClaimAck {
                    claim_id,
                    state: room.last_state.clone().expect("committed state"),
                },
            );
        }
        ClientMessage::State { state } => {
            if state.validate().is_err()
                || room.pending.is_some()
                || state.revision != room.revision
                || !room
                    .last_state
                    .as_ref()
                    .is_some_and(|s| s.active_device_id == from)
                || state.active_device_id != from
            {
                room.snapshot(tx, stop);
                return;
            }
            room.commit(state);
        }
        ClientMessage::Transfer {
            transfer_id,
            target_device_id,
            autoplay,
            mut state,
        } => {
            let failure = if !valid_id(&transfer_id) {
                Some("Invalid transfer ID")
            } else if state.validate().is_err() || state.track_ids.is_empty() {
                Some("Invalid or empty transfer queue")
            } else if room.pending.is_some() {
                Some("Another handoff is already pending")
            } else if !room
                .last_state
                .as_ref()
                .is_some_and(|s| s.active_device_id == from)
                || state.revision != room.revision
            {
                Some("Playback ownership changed. Resume here before handing off.")
            } else if target_device_id == from || !room.peers.contains_key(&target_device_id) {
                Some("Target device is offline or invalid")
            } else {
                None
            };
            if let Some(reason) = failure {
                room.snapshot(tx, stop);
                send(
                    tx,
                    stop,
                    ServerMessage::TransferFailed {
                        transfer_id,
                        device_id: target_device_id,
                        reason: reason.into(),
                    },
                );
                return;
            }
            let target_connection = room.peers[&target_device_id].connection;
            state.playing = false;
            let mut source_state = state.clone();
            source_state.active_device_id = from.into();
            room.commit(source_state);
            state.revision = room.revision;
            state.active_device_id = target_device_id.clone();
            state.sent_at_ms = now_ms();
            room.pending = Some(PendingTransfer {
                id: transfer_id.clone(),
                source: from.into(),
                target: target_device_id.clone(),
                target_connection,
                state: state.clone(),
                autoplay,
                started_ms: now_ms(),
            });
            room.peers[&target_device_id].send(ServerMessage::Transfer {
                transfer_id,
                from_device_id: from.into(),
                autoplay,
                state,
            });
        }
        ClientMessage::TransferAck {
            transfer_id,
            device_id,
        } => {
            if !room.pending.as_ref().is_some_and(|p| {
                p.id == transfer_id
                    && p.target == from
                    && device_id == from
                    && p.target_connection == connection
            }) {
                return;
            }
            let pending = room.pending.take().expect("matched pending transfer");
            let mut committed = pending.state;
            committed.playing = pending.autoplay;
            room.commit(committed);
            if let Some(source) = room.peers.get(&pending.source) {
                source.send(ServerMessage::TransferAck {
                    transfer_id,
                    device_id: from.into(),
                });
            }
        }
        ClientMessage::TransferFailed {
            transfer_id,
            device_id,
            reason,
        } => {
            if reason.len() <= 512
                && device_id == from
                && room
                    .pending
                    .as_ref()
                    .is_some_and(|p| p.id == transfer_id && p.target == from)
            {
                room.fail_transfer(&reason);
            }
        }
        ClientMessage::CancelTransfer { transfer_id } => {
            if room
                .pending
                .as_ref()
                .is_some_and(|p| p.id == transfer_id && (p.source == from || p.target == from))
            {
                room.fail_transfer("Handoff cancelled. Resume playback to retry.");
            }
        }
        ClientMessage::Control {
            target_device_id,
            action,
        } => {
            if room.pending.is_none()
                && room
                    .last_state
                    .as_ref()
                    .is_some_and(|s| s.active_device_id == target_device_id)
                && let Some(peer) = room.peers.get(&target_device_id)
            {
                peer.send(ServerMessage::Control {
                    from_device_id: from.into(),
                    action,
                });
            }
        }
        ClientMessage::Ping { sent_at_ms } => send(tx, stop, ServerMessage::Pong { sent_at_ms }),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use muscx_core::connect::Platform;
    struct Client {
        id: Option<String>,
        connection: u64,
        tx: Outbound,
        rx: mpsc::Receiver<Arc<str>>,
        stop: watch::Sender<bool>,
    }
    impl Client {
        fn new(connection: u64) -> Self {
            let (tx, rx) = mpsc::channel(OUTBOUND_CAPACITY);
            let (stop, _) = watch::channel(false);
            Self {
                id: None,
                connection,
                tx,
                rx,
                stop,
            }
        }
        async fn send(&mut self, state: &AppState, msg: ClientMessage) {
            handle_message(
                msg,
                "test",
                state,
                &self.tx,
                &self.stop,
                self.connection,
                &mut self.id,
            )
            .await;
        }
        async fn register(&mut self, state: &AppState, id: &str) {
            self.send(
                state,
                ClientMessage::Register {
                    device_id: id.into(),
                    name: id.into(),
                    platform: Platform::Other,
                },
            )
            .await;
        }
        fn drain(&mut self) -> Vec<ServerMessage> {
            let mut out = vec![];
            while let Ok(text) = self.rx.try_recv() {
                out.push(serde_json::from_str(&text).unwrap());
            }
            out
        }
    }
    fn playback(owner: &str, revision: u64) -> PlaybackState {
        PlaybackState {
            active_device_id: owner.into(),
            revision,
            current_index: Some(1),
            track_ids: vec!["a".into(), "a".into()],
            position_ms: 15_000,
            volume: 75,
            ..Default::default()
        }
    }
    #[tokio::test]
    async fn critical_replies_are_delivered_or_disconnect_at_production_capacity() {
        for free in [0, 1, 2] {
            for command in ["claim", "snapshot", "transfer", "pong", "error"] {
                let state = AppState::default();
                let mut client = Client::new(1);
                client.register(&state, "pc").await;
                client.drain();
                // Retain the watch receiver as the socket loop does in production.
                let stopped = client.stop.subscribe();
                for _ in 0..OUTBOUND_CAPACITY - free {
                    client
                        .tx
                        .try_send(r#"{"type":"devices","devices":[]}"#.into())
                        .unwrap();
                }
                let msg = match command {
                    "claim" => ClientMessage::Claim {
                        claim_id: "claim".into(),
                        state: playback("pc", 0),
                    },
                    "snapshot" => ClientMessage::State {
                        state: playback("other", 99),
                    },
                    "transfer" => ClientMessage::Transfer {
                        transfer_id: "transfer".into(),
                        target_device_id: "offline".into(),
                        autoplay: true,
                        state: playback("pc", 0),
                    },
                    "pong" => ClientMessage::Ping { sent_at_ms: 123 },
                    _ => ClientMessage::Claim {
                        claim_id: String::new(),
                        state: playback("pc", 0),
                    },
                };
                client.send(&state, msg).await;
                let replies = client.drain();
                let delivered = replies.iter().any(|reply| {
                    matches!(
                        (command, reply),
                        ("claim", ServerMessage::ClaimAck { .. })
                            | ("snapshot", ServerMessage::State { .. })
                            | ("transfer", ServerMessage::TransferFailed { .. })
                            | ("pong", ServerMessage::Pong { .. })
                            | ("error", ServerMessage::Error { .. })
                    )
                });
                assert!(
                    delivered || *stopped.borrow(),
                    "{command} silently lost with {free} free slots"
                );
                if free == 2 {
                    assert!(delivered && !*stopped.borrow());
                }
                if free == 0 {
                    assert!(*stopped.borrow());
                }
            }
        }
    }
    #[tokio::test]
    async fn registration_and_cleanup_are_bound_to_the_exact_connection() {
        let state = AppState::default();
        let mut a = Client::new(1);
        a.register(&state, "pc").await;
        a.register(&state, "ghost").await;
        assert_eq!(state.rooms.read().await["test"].peers.len(), 1);
        let mut b = Client::new(2);
        b.register(&state, "pc").await;
        remove_connection("test", &state, Some("pc"), 1).await;
        assert_eq!(state.rooms.read().await["test"].peers["pc"].connection, 2);
    }
    #[tokio::test]
    async fn ownership_commits_only_after_the_matching_target_is_ready() {
        let state = AppState::default();
        let (mut pc, mut phone) = (Client::new(1), Client::new(2));
        pc.register(&state, "pc").await;
        phone.register(&state, "phone").await;
        pc.send(
            &state,
            ClientMessage::Claim {
                claim_id: "test-claim".into(),
                state: playback("pc", 0),
            },
        )
        .await;
        pc.drain();
        phone.drain();
        pc.send(
            &state,
            ClientMessage::Transfer {
                transfer_id: "tx".into(),
                target_device_id: "phone".into(),
                autoplay: true,
                state: playback("phone", 1),
            },
        )
        .await;
        assert_eq!(
            state.rooms.read().await["test"]
                .last_state
                .as_ref()
                .unwrap()
                .active_device_id,
            "pc"
        );
        assert!(
            !state.rooms.read().await["test"]
                .last_state
                .as_ref()
                .unwrap()
                .playing
        );
        assert!(phone.drain().iter().any(|m| matches!(m,ServerMessage::Transfer{state,..} if state.position_ms==15_000 && !state.playing)));
        pc.send(
            &state,
            ClientMessage::TransferAck {
                transfer_id: "tx".into(),
                device_id: "phone".into(),
            },
        )
        .await;
        assert!(state.rooms.read().await["test"].pending.is_some());
        phone
            .send(
                &state,
                ClientMessage::TransferAck {
                    transfer_id: "old".into(),
                    device_id: "phone".into(),
                },
            )
            .await;
        assert!(state.rooms.read().await["test"].pending.is_some());
        phone
            .send(
                &state,
                ClientMessage::TransferAck {
                    transfer_id: "tx".into(),
                    device_id: "phone".into(),
                },
            )
            .await;
        let rooms = state.rooms.read().await;
        let last = rooms["test"].last_state.as_ref().unwrap();
        assert_eq!(last.active_device_id, "phone");
        assert!(last.playing);
        assert_eq!(last.current_index, Some(1));
        assert_eq!(last.revision, 3);
    }
    #[tokio::test]
    async fn stale_states_and_inactive_publishers_cannot_regress_or_steal_ownership() {
        let state = AppState::default();
        let (mut a, mut b) = (Client::new(1), Client::new(2));
        a.register(&state, "pc").await;
        b.register(&state, "phone").await;
        a.send(
            &state,
            ClientMessage::Claim {
                claim_id: "test-claim".into(),
                state: playback("pc", 100),
            },
        )
        .await;
        a.send(
            &state,
            ClientMessage::State {
                state: playback("pc", 1),
            },
        )
        .await;
        a.send(
            &state,
            ClientMessage::State {
                state: playback("pc", 1),
            },
        )
        .await;
        b.send(
            &state,
            ClientMessage::State {
                state: playback("phone", 2),
            },
        )
        .await;
        let rooms = state.rooms.read().await;
        assert_eq!(rooms["test"].revision, 2);
        assert_eq!(
            rooms["test"].last_state.as_ref().unwrap().active_device_id,
            "pc"
        );
    }
    #[tokio::test]
    async fn timed_out_and_disconnected_transfers_never_start_the_target() {
        let state = AppState::default();
        let (mut a, mut b) = (Client::new(1), Client::new(2));
        a.register(&state, "pc").await;
        b.register(&state, "phone").await;
        a.send(
            &state,
            ClientMessage::Claim {
                claim_id: "test-claim".into(),
                state: playback("pc", 0),
            },
        )
        .await;
        a.drain();
        b.drain();
        a.send(
            &state,
            ClientMessage::Transfer {
                transfer_id: "tx".into(),
                target_device_id: "phone".into(),
                autoplay: true,
                state: playback("phone", 1),
            },
        )
        .await;
        {
            let mut rooms = state.rooms.write().await;
            let room = rooms.get_mut("test").unwrap();
            room.expire(room.pending.as_ref().unwrap().started_ms + TRANSFER_TIMEOUT_MS);
            assert!(room.pending.is_none());
            assert_eq!(room.last_state.as_ref().unwrap().active_device_id, "pc");
            assert!(!room.last_state.as_ref().unwrap().playing);
        }
        b.send(
            &state,
            ClientMessage::TransferAck {
                transfer_id: "tx".into(),
                device_id: "phone".into(),
            },
        )
        .await;
        assert_eq!(
            state.rooms.read().await["test"]
                .last_state
                .as_ref()
                .unwrap()
                .active_device_id,
            "pc"
        );
        a.drain();
        b.drain();
        let revision = state.rooms.read().await["test"].revision;
        a.send(
            &state,
            ClientMessage::Transfer {
                transfer_id: "tx2".into(),
                target_device_id: "phone".into(),
                autoplay: true,
                state: playback("phone", revision),
            },
        )
        .await;
        remove_connection("test", &state, Some("phone"), 2).await;
        assert!(state.rooms.read().await["test"].pending.is_none());
        assert!(
            a.drain()
                .iter()
                .any(|m| matches!(m, ServerMessage::TransferFailed { .. }))
        );
    }
    #[tokio::test]
    async fn bounded_queue_disconnects_slow_peers() {
        let (tx, _rx) = mpsc::channel(1);
        let (stop, stopped) = watch::channel(false);
        let peer = Peer {
            info: DeviceInfo {
                device_id: "slow".into(),
                name: "Slow".into(),
                platform: Platform::Other,
                last_seen_ms: 0,
            },
            connection: 1,
            tx,
            stop,
        };
        peer.send(ServerMessage::Pong { sent_at_ms: 1 });
        peer.send(ServerMessage::Pong { sent_at_ms: 2 });
        assert!(*stopped.borrow());
    }
    #[tokio::test]
    async fn websocket_handoff_round_trip_preserves_queue_and_commits_one_owner() {
        use futures_util::{SinkExt, StreamExt};
        use tokio_tungstenite::{connect_async, tungstenite::Message as WsMessage};
        // CI uses this same wire-level acceptance against the built container.
        let (url, server) = if let Ok(url) = std::env::var("MUSCX_RELAY_TEST_URL") {
            (url, None)
        } else {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let server = tokio::spawn(async move {
                axum::serve(listener, router(AppState::default()))
                    .await
                    .unwrap()
            });
            (format!("ws://{address}/ws?room=wire"), Some(server))
        };
        let (mut pc, _) = connect_async(&url).await.unwrap();
        let (mut phone, _) = connect_async(&url).await.unwrap();
        for (socket, id) in [(&mut pc, "pc"), (&mut phone, "phone")] {
            let msg = ClientMessage::Register {
                device_id: id.into(),
                name: id.into(),
                platform: Platform::Other,
            };
            socket
                .send(WsMessage::Text(serde_json::to_string(&msg).unwrap().into()))
                .await
                .unwrap();
        }
        pc.send(WsMessage::Text(
            serde_json::to_string(&ClientMessage::Claim {
                claim_id: "test-claim".into(),
                state: playback("pc", 0),
            })
            .unwrap()
            .into(),
        ))
        .await
        .unwrap();
        async fn next_state<S>(
            socket: &mut tokio_tungstenite::WebSocketStream<S>,
            revision: u64,
        ) -> PlaybackState
        where
            S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
        {
            tokio::time::timeout(Duration::from_secs(3), async {
                while let Some(Ok(WsMessage::Text(text))) = socket.next().await {
                    if let ServerMessage::State { state } = serde_json::from_str(&text).unwrap()
                        && state.revision == revision
                    {
                        return state;
                    }
                }
                panic!("socket closed before state")
            })
            .await
            .unwrap()
        }
        assert_eq!(next_state(&mut pc, 1).await.active_device_id, "pc");
        next_state(&mut phone, 1).await;
        let transfer = ClientMessage::Transfer {
            transfer_id: "wire-tx".into(),
            target_device_id: "phone".into(),
            autoplay: true,
            state: playback("phone", 1),
        };
        pc.send(WsMessage::Text(
            serde_json::to_string(&transfer).unwrap().into(),
        ))
        .await
        .unwrap();
        let paused = next_state(&mut phone, 2).await;
        assert!(!paused.playing);
        assert_eq!(paused.active_device_id, "pc");
        let text = phone.next().await.unwrap().unwrap().into_text().unwrap();
        let ServerMessage::Transfer { state, .. } = serde_json::from_str(&text).unwrap() else {
            panic!("expected transfer")
        };
        assert_eq!(state.current_index, Some(1));
        assert_eq!(state.track_ids, ["a", "a"]);
        let ack = ClientMessage::TransferAck {
            transfer_id: "wire-tx".into(),
            device_id: "phone".into(),
        };
        phone
            .send(WsMessage::Text(serde_json::to_string(&ack).unwrap().into()))
            .await
            .unwrap();
        let committed = next_state(&mut phone, 3).await;
        assert_eq!(committed.active_device_id, "phone");
        assert!(committed.playing);
        assert_eq!(next_state(&mut pc, 3).await, committed);
        let _ = pc.close(None).await;
        let _ = phone.close(None).await;
        if let Some(server) = server {
            server.abort();
        }
    }
    #[tokio::test]
    #[ignore = "requires the native Android debug app connected to the local mock server and relay"]
    async fn android_emulator_prepares_duplicate_queue_seeks_and_confirms_real_playback() {
        use futures_util::{SinkExt, StreamExt};
        use muscx_core::connect::RemoteAction;
        use tokio_tungstenite::{connect_async, tungstenite::Message as WsMessage};
        let url = std::env::var("MUSCX_EMULATOR_RELAY_URL").expect("set MUSCX_EMULATOR_RELAY_URL");
        let (mut socket, _) = connect_async(url).await.unwrap();
        let register = ClientMessage::Register {
            device_id: "integration-controller".into(),
            name: "Integration controller".into(),
            platform: Platform::Windows,
        };
        socket
            .send(WsMessage::Text(
                serde_json::to_string(&register).unwrap().into(),
            ))
            .await
            .unwrap();
        let target = tokio::time::timeout(Duration::from_secs(5), async {
            while let Some(Ok(WsMessage::Text(text))) = socket.next().await {
                if let ServerMessage::Devices { devices } = serde_json::from_str(&text).unwrap()
                    && let Some(device) = devices
                        .into_iter()
                        .find(|d| d.platform == Platform::Android)
                {
                    return device.device_id;
                }
            }
            panic!("Android is not registered")
        })
        .await
        .unwrap();
        let queue = vec![
            "song-0-0".to_string(),
            "song-0-0".to_string(),
            "song-0-1".to_string(),
        ];
        let snapshot = PlaybackState {
            active_device_id: "integration-controller".into(),
            position_ms: 12_500,
            current_index: Some(1),
            track_ids: queue.clone(),
            volume: 75,
            ..Default::default()
        };
        let claim = ClientMessage::Claim {
            claim_id: "emulator-claim".into(),
            state: snapshot.clone(),
        };
        socket
            .send(WsMessage::Text(
                serde_json::to_string(&claim).unwrap().into(),
            ))
            .await
            .unwrap();
        let revision = tokio::time::timeout(Duration::from_secs(5), async {
            while let Some(Ok(WsMessage::Text(text))) = socket.next().await {
                if let ServerMessage::ClaimAck { claim_id, state } =
                    serde_json::from_str(&text).unwrap()
                    && claim_id == "emulator-claim"
                {
                    return state.revision;
                }
            }
            panic!("claim not acknowledged")
        })
        .await
        .unwrap();
        let transfer = ClientMessage::Transfer {
            transfer_id: "emulator-transfer".into(),
            target_device_id: target.clone(),
            autoplay: true,
            state: PlaybackState {
                revision,
                active_device_id: target.clone(),
                ..snapshot
            },
        };
        socket
            .send(WsMessage::Text(
                serde_json::to_string(&transfer).unwrap().into(),
            ))
            .await
            .unwrap();
        let expect_background_rejection =
            std::env::var_os("MUSCX_EMULATOR_EXPECT_REJECTION").is_some();
        let mut rejected = false;
        let mut committed = None;
        tokio::time::timeout(Duration::from_secs(35), async {
            while let Some(Ok(WsMessage::Text(text))) = socket.next().await {
                match serde_json::from_str::<ServerMessage>(&text).unwrap() {
                    ServerMessage::State { state } if state.active_device_id == target => {
                        committed = Some(state)
                    }
                    ServerMessage::TransferAck { transfer_id, .. }
                        if transfer_id == "emulator-transfer" =>
                    {
                        return;
                    }
                    ServerMessage::TransferFailed { reason, .. } => {
                        if expect_background_rejection {
                            assert!(reason.contains("Open muscx"));
                            rejected = true;
                            return;
                        }
                        panic!("Android preparation failed: {reason}")
                    }
                    _ => {}
                }
            }
            panic!("relay closed before ready acknowledgement")
        })
        .await
        .unwrap();
        if expect_background_rejection {
            assert!(rejected);
            assert!(committed.is_none());
            socket.close(None).await.unwrap();
            return;
        }
        let state = committed.expect("target ownership was not committed");
        assert!(state.playing);
        assert_eq!(state.current_index, Some(1));
        assert_eq!(state.track_ids, queue);
        let pause = ClientMessage::Control {
            target_device_id: target.clone(),
            action: RemoteAction::Pause,
        };
        socket
            .send(WsMessage::Text(
                serde_json::to_string(&pause).unwrap().into(),
            ))
            .await
            .unwrap();
        let paused = tokio::time::timeout(Duration::from_secs(8), async {
            while let Some(Ok(WsMessage::Text(text))) = socket.next().await {
                if let ServerMessage::State { state } = serde_json::from_str(&text).unwrap()
                    && state.active_device_id == target
                    && !state.playing
                {
                    return state;
                }
            }
            panic!("Android did not publish pause")
        })
        .await
        .unwrap();
        assert!(
            paused.position_ms >= 12_000 && paused.position_ms < 20_000,
            "seek position: {}",
            paused.position_ms
        );
        assert_eq!(paused.current_index, Some(1));
        socket.close(None).await.unwrap();
    }
}
