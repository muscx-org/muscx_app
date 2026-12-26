//! Bounded WebSocket worker with cancellable sockets and connection deadlines.
use muscx_core::connect::{ClientMessage, MAX_MESSAGE_BYTES, ServerMessage};
use std::{
    net::{Shutdown, TcpStream, ToSocketAddrs},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use tungstenite::{
    Message, WebSocket, client::IntoClientRequest, client_tls_with_config,
    protocol::WebSocketConfig, stream::MaybeTlsStream,
};
pub enum ConnectTransportEvent {
    Connected,
    Message(ServerMessage),
    Disconnected(String),
}
pub struct ConnectClient {
    outgoing: mpsc::SyncSender<ClientMessage>,
    stopped: Arc<AtomicBool>,
    socket: Arc<Mutex<Option<TcpStream>>>,
}
type SocketSlot = Arc<Mutex<Option<TcpStream>>>;
fn connect_socket(
    url: &str,
    stopped: &AtomicBool,
    slot: &SocketSlot,
) -> anyhow::Result<WebSocket<MaybeTlsStream<TcpStream>>> {
    let request = url
        .into_client_request()
        .map_err(|_| anyhow::anyhow!("Invalid relay WebSocket URL"))?;
    let scheme = request.uri().scheme_str().unwrap_or_default();
    anyhow::ensure!(
        matches!(scheme, "ws" | "wss"),
        "Relay URL must use ws:// or wss://"
    );
    let host = request
        .uri()
        .host()
        .ok_or_else(|| anyhow::anyhow!("Relay host is missing"))?
        .trim_matches(['[', ']'])
        .to_owned();
    let port = request
        .uri()
        .port_u16()
        .unwrap_or(if scheme == "wss" { 443 } else { 80 });
    let (tx, rx) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let _ = tx.send(
            (host.as_str(), port)
                .to_socket_addrs()
                .map(|a| a.collect::<Vec<_>>()),
        );
    });
    let addresses = rx
        .recv_timeout(Duration::from_secs(3))
        .map_err(|_| anyhow::anyhow!("Relay DNS lookup timed out"))?
        .map_err(|_| anyhow::anyhow!("Could not resolve relay host"))?;
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut stream = None;
    for address in addresses {
        anyhow::ensure!(!stopped.load(Ordering::Acquire), "Connection cancelled");
        let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
            break;
        };
        if let Ok(candidate) = TcpStream::connect_timeout(&address, remaining) {
            stream = Some(candidate);
            break;
        }
    }
    let stream = stream.ok_or_else(|| anyhow::anyhow!("Could not connect to relay"))?;
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.set_write_timeout(Some(Duration::from_secs(3)))?;
    stream.set_nodelay(true)?;
    {
        let mut socket = slot
            .lock()
            .map_err(|_| anyhow::anyhow!("Connection lock unavailable"))?;
        anyhow::ensure!(!stopped.load(Ordering::Acquire), "Connection cancelled");
        *socket = Some(stream.try_clone()?);
    }
    let config = WebSocketConfig::default()
        .max_message_size(Some(MAX_MESSAGE_BYTES))
        .max_frame_size(Some(MAX_MESSAGE_BYTES))
        .max_write_buffer_size(MAX_MESSAGE_BYTES * 2);
    let (mut socket, _) = client_tls_with_config(request, stream, Some(config), None)
        .map_err(|_| anyhow::anyhow!("Relay TLS or WebSocket handshake failed"))?;
    match socket.get_mut() {
        MaybeTlsStream::Plain(s) => s.set_read_timeout(Some(Duration::from_millis(200)))?,
        MaybeTlsStream::Rustls(s) => s.sock.set_read_timeout(Some(Duration::from_millis(200)))?,
        _ => {}
    }
    Ok(socket)
}
impl ConnectClient {
    pub fn spawn(
        url: String,
        register: ClientMessage,
        events: mpsc::SyncSender<ConnectTransportEvent>,
    ) -> Self {
        let (outgoing, rx) = mpsc::sync_channel::<ClientMessage>(32);
        let stopped = Arc::new(AtomicBool::new(false));
        let socket = Arc::new(Mutex::new(None));
        let stop = stopped.clone();
        let slot = socket.clone();
        thread::spawn(move || {
            let result = (|| -> anyhow::Result<()> {
                let mut ws = connect_socket(&url, &stop, &slot)?;
                ws.send(Message::Text(serde_json::to_string(&register)?.into()))?;
                if events.try_send(ConnectTransportEvent::Connected).is_err() {
                    return Ok(());
                }
                let mut ping = Instant::now();
                let mut received = Instant::now();
                while !stop.load(Ordering::Acquire) {
                    anyhow::ensure!(
                        received.elapsed() < Duration::from_secs(40),
                        "Relay heartbeat timed out"
                    );
                    for _ in 0..16 {
                        match rx.try_recv() {
                            Ok(message) => {
                                ws.send(Message::Text(serde_json::to_string(&message)?.into()))?
                            }
                            Err(mpsc::TryRecvError::Empty) => break,
                            Err(mpsc::TryRecvError::Disconnected) => return Ok(()),
                        }
                    }
                    if ping.elapsed() > Duration::from_secs(15) {
                        ws.send(Message::Ping(Vec::new().into()))?;
                        ping = Instant::now();
                    }
                    match ws.read() {
                        Ok(Message::Text(text)) => {
                            received = Instant::now();
                            let msg: ServerMessage = serde_json::from_str(&text)?;
                            if events
                                .try_send(ConnectTransportEvent::Message(msg))
                                .is_err()
                            {
                                break;
                            }
                        }
                        Ok(Message::Ping(_)) => {
                            received = Instant::now();
                            ws.flush()?;
                        }
                        Ok(Message::Pong(_)) => {
                            received = Instant::now();
                        }
                        Ok(Message::Close(_)) => break,
                        Ok(_) => {}
                        Err(tungstenite::Error::Io(e))
                            if matches!(
                                e.kind(),
                                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                            ) => {}
                        Err(_) => anyhow::bail!("Relay connection closed"),
                    }
                }
                let _ = ws.close(None);
                Ok(())
            })();
            if let Ok(mut stream) = slot.lock()
                && let Some(stream) = stream.take()
            {
                let _ = stream.shutdown(Shutdown::Both);
            }
            if !stop.load(Ordering::Acquire) {
                let _ = events.try_send(ConnectTransportEvent::Disconnected(
                    result
                        .err()
                        .map(|e| e.to_string())
                        .unwrap_or_else(|| "Relay connection closed".into()),
                ));
            }
        });
        Self {
            outgoing,
            stopped,
            socket,
        }
    }
    pub fn send(&self, message: ClientMessage) -> bool {
        let sent = !self.stopped.load(Ordering::Acquire) && self.outgoing.try_send(message).is_ok();
        if !sent {
            // Control loss must become an observable disconnect, not a silent
            // dropped claim/ack/state that leaves the shell awaiting a reply.
            if let Ok(socket) = self.socket.lock()
                && let Some(stream) = socket.as_ref()
            {
                let _ = stream.shutdown(Shutdown::Both);
            }
        }
        sent
    }
}
impl Drop for ConnectClient {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release);
        if let Ok(socket) = self.socket.lock()
            && let Some(stream) = socket.as_ref()
        {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dropping_an_idle_client_closes_the_registered_socket() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let (done_tx, done_rx) = mpsc::channel();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut ws = tungstenite::accept(stream).unwrap();
            assert!(matches!(ws.read().unwrap(), Message::Text(_)));
            let _ = ws.read();
            done_tx.send(()).unwrap();
        });
        let (tx, rx) = mpsc::sync_channel(8);
        let client = ConnectClient::spawn(
            format!("ws://{addr}/ws"),
            ClientMessage::Register {
                device_id: "pc".into(),
                name: "PC".into(),
                platform: muscx_core::connect::Platform::Windows,
            },
            tx,
        );
        assert!(matches!(
            rx.recv_timeout(Duration::from_secs(3)).unwrap(),
            ConnectTransportEvent::Connected
        ));
        drop(client);
        done_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("idle socket was not closed");
        server.join().unwrap();
    }
}
