//! Cross-device playback handoff and remote-control protocol and state machine.
//!
//! Transport-agnostic JSON protocol shared by desktop (GPUI), mobile (Android/iOS),
//! and the optional WebSocket Connect relay. Never carries OpenSubsonic credentials
//! or stream URLs — only track IDs, indices, timestamps, and control intents.

use serde::{Deserialize, Serialize};

/// Maximum forward clock-drift compensation when resuming playback after transfer.
pub const DEFAULT_MAX_DRIFT_MS: u64 = 10_000;
pub const TRANSFER_TIMEOUT_MS: u64 = 30_000;
pub const MAX_QUEUE_TRACKS: usize = 2_000;
pub const MAX_MESSAGE_BYTES: usize = 1_048_576;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    Windows,
    Macos,
    Linux,
    Android,
    Ios,
    Web,
    #[default]
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::All,
            2 => Self::One,
            _ => Self::Off,
        }
    }

    pub fn to_u8(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::All => 1,
            Self::One => 2,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub device_id: String,
    pub name: String,
    #[serde(default)]
    pub platform: Platform,
    #[serde(default)]
    pub last_seen_ms: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaybackState {
    pub revision: u64,
    pub active_device_id: String,
    pub playing: bool,
    pub position_ms: u64,
    pub sent_at_ms: u64,
    #[serde(default)]
    pub current_index: Option<usize>,
    #[serde(default)]
    pub track_ids: Vec<String>,
    #[serde(default)]
    pub shuffle: bool,
    #[serde(default)]
    pub repeat: RepeatMode,
    #[serde(default)]
    pub volume: u32,
}

impl PlaybackState {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.track_ids.len() > MAX_QUEUE_TRACKS
            || self
                .track_ids
                .iter()
                .any(|id| id.is_empty() || id.len() > 256)
        {
            return Err("Queue exceeds the Connect track limit or contains invalid track IDs");
        }
        if self
            .current_index
            .is_some_and(|index| index >= self.track_ids.len())
        {
            return Err("Invalid current queue index");
        }
        if self.volume > 100 {
            return Err("Invalid playback volume");
        }
        Ok(())
    }
    /// Estimate the live playback position at `now_ms`, clamped to prevent
    /// skewed clocks from jumping far ahead.
    pub fn estimated_position_ms(&self, now_ms: u64, max_drift_ms: u64) -> u64 {
        if !self.playing {
            return self.position_ms;
        }
        let elapsed = now_ms.saturating_sub(self.sent_at_ms).min(max_drift_ms);
        self.position_ms.saturating_add(elapsed)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum RemoteAction {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    Seek { position_ms: u64 },
    SetVolume { volume: u32 },
    SetShuffle { enabled: bool },
    SetRepeat { mode: RepeatMode },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    Register {
        device_id: String,
        name: String,
        platform: Platform,
    },
    State {
        state: PlaybackState,
    },
    /// Explicit user request to take ownership. Ordinary State updates cannot
    /// take ownership from another device.
    Claim {
        claim_id: String,
        state: PlaybackState,
    },
    Transfer {
        transfer_id: String,
        target_device_id: String,
        autoplay: bool,
        state: PlaybackState,
    },
    TransferAck {
        transfer_id: String,
        device_id: String,
    },
    TransferFailed {
        transfer_id: String,
        device_id: String,
        reason: String,
    },
    CancelTransfer {
        transfer_id: String,
    },
    Control {
        target_device_id: String,
        #[serde(flatten)]
        action: RemoteAction,
    },
    Ping {
        sent_at_ms: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    Devices {
        devices: Vec<DeviceInfo>,
    },
    State {
        state: PlaybackState,
    },
    ClaimAck {
        claim_id: String,
        state: PlaybackState,
    },
    Transfer {
        transfer_id: String,
        from_device_id: String,
        autoplay: bool,
        state: PlaybackState,
    },
    TransferAck {
        transfer_id: String,
        device_id: String,
    },
    TransferFailed {
        transfer_id: String,
        device_id: String,
        reason: String,
    },
    Control {
        from_device_id: String,
        #[serde(flatten)]
        action: RemoteAction,
    },
    Pong {
        sent_at_ms: u64,
    },
    Error {
        message: String,
    },
}

/// Platform-agnostic events emitted by `ConnectSession::apply_incoming`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConnectEvent {
    None,
    DevicesUpdated(Vec<DeviceInfo>),
    RemoteStateUpdated(PlaybackState),
    LocalPlaybackGranted(PlaybackState),
    TransferReceived {
        transfer_id: String,
        from_device_id: String,
        autoplay: bool,
        state: PlaybackState,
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
        from_device_id: String,
        action: RemoteAction,
    },
    Error(String),
}

/// Client-side state machine enforcing single active playback ownership and
/// monotonic revision ordering.
#[derive(Clone, Debug)]
pub struct ConnectSession {
    pub local_device_id: String,
    pub local_name: String,
    pub local_platform: Platform,
    pub devices: Vec<DeviceInfo>,
    pub active_device_id: Option<String>,
    pub revision: u64,
    pub last_state: Option<PlaybackState>,
    next_transfer_seq: u64,
    outgoing: Option<(String, String, u64)>,
    incoming: Option<(String, u64)>,
    synchronized: bool,
    pending_claim: Option<String>,
}

impl ConnectSession {
    pub fn new(device_id: String, name: String, platform: Platform) -> Self {
        Self {
            local_device_id: device_id,
            local_name: name,
            local_platform: platform,
            devices: Vec::new(),
            active_device_id: None,
            revision: 0,
            last_state: None,
            next_transfer_seq: 1,
            outgoing: None,
            incoming: None,
            synchronized: true,
            pending_claim: None,
        }
    }

    pub fn register_message(&self) -> ClientMessage {
        ClientMessage::Register {
            device_id: self.local_device_id.clone(),
            name: self.local_name.clone(),
            platform: self.local_platform,
        }
    }

    /// Other connected clients available as handoff targets.
    pub fn other_devices(&self) -> Vec<&DeviceInfo> {
        self.devices
            .iter()
            .filter(|device| device.device_id != self.local_device_id)
            .collect()
    }

    pub fn is_local_active(&self) -> bool {
        self.active_device_id.as_deref() == Some(self.local_device_id.as_str())
    }

    /// Propose a state update against the latest relay revision. Only the relay
    /// commits revisions; preparing a message never grants ownership locally.
    pub fn publish_local_state(&mut self, mut state: PlaybackState, now_ms: u64) -> ClientMessage {
        state.revision = self.revision;
        state.active_device_id = self.local_device_id.clone();
        state.sent_at_ms = now_ms;
        ClientMessage::State { state }
    }

    pub fn claim_local_state(&mut self, state: PlaybackState, now_ms: u64) -> ClientMessage {
        let ClientMessage::State { state } = self.publish_local_state(state, now_ms) else {
            unreachable!()
        };
        self.incoming = None;
        self.outgoing = None;
        let claim_id = format!("{}-claim-{}", self.local_device_id, self.next_transfer_seq);
        self.next_transfer_seq = self.next_transfer_seq.saturating_add(1);
        self.pending_claim = Some(claim_id.clone());
        ClientMessage::Claim { claim_id, state }
    }

    pub fn incoming_is_current(&self, transfer_id: &str) -> bool {
        self.incoming
            .as_ref()
            .is_some_and(|(id, revision)| id == transfer_id && *revision == self.revision)
    }

    pub fn can_persist_queue(&self) -> bool {
        self.synchronized
            && self.pending_claim.is_none()
            && self.outgoing.is_none()
            && self.incoming.is_none()
            && self
                .active_device_id
                .as_deref()
                .is_none_or(|id| id == self.local_device_id)
    }

    pub fn pending_outgoing(&self) -> Option<&str> {
        self.outgoing.as_ref().map(|(id, _, _)| id.as_str())
    }

    pub fn expired_transfer(&self, now_ms: u64) -> Option<String> {
        self.outgoing.as_ref().and_then(|(id, _, started)| {
            (now_ms.saturating_sub(*started) >= TRANSFER_TIMEOUT_MS).then(|| id.clone())
        })
    }

    /// Keep the last confirmed owner on disconnect: an inactive source must not
    /// overwrite the remote owner's durable queue merely because Wi-Fi drops.
    pub fn disconnected(&mut self) {
        self.synchronized = false;
        self.pending_claim = None;
        self.devices.clear();
        self.incoming = None;
        // The shell resolves a pending outgoing transfer on reconnect or timeout.
    }

    pub fn connected(&mut self) {
        self.synchronized = false;
        self.revision = 0;
        self.last_state = None;
        self.incoming = None;
        self.outgoing = None;
        self.pending_claim = None;
    }

    pub fn cancel_incoming(&mut self) -> Option<ClientMessage> {
        self.incoming
            .take()
            .map(|(transfer_id, _)| ClientMessage::CancelTransfer { transfer_id })
    }

    pub fn transfer_ready(&self, transfer_id: &str) -> Option<ClientMessage> {
        self.incoming_is_current(transfer_id)
            .then(|| ClientMessage::TransferAck {
                transfer_id: transfer_id.into(),
                device_id: self.local_device_id.clone(),
            })
    }

    /// Prepare a handoff message to `target_device_id`. The caller should pause
    /// local playback immediately to avoid double play.
    pub fn prepare_transfer(
        &mut self,
        target_device_id: String,
        mut state: PlaybackState,
        autoplay: bool,
        now_ms: u64,
    ) -> ClientMessage {
        state.revision = self.revision;
        state.active_device_id = target_device_id.clone();
        state.sent_at_ms = now_ms;
        // The source pauses before preparing this snapshot. Loading time must
        // not advance its position while the target is preparing.
        state.playing = false;
        let transfer_id = format!("{}-{}", self.local_device_id, self.next_transfer_seq);
        self.next_transfer_seq = self.next_transfer_seq.saturating_add(1);
        self.outgoing = Some((transfer_id.clone(), target_device_id.clone(), now_ms));
        ClientMessage::Transfer {
            transfer_id,
            target_device_id,
            autoplay,
            state,
        }
    }

    pub fn apply_incoming(&mut self, msg: ServerMessage, now_ms: u64) -> ConnectEvent {
        match msg {
            ServerMessage::Devices { devices } => {
                self.devices = devices.clone();
                ConnectEvent::DevicesUpdated(devices)
            }
            ServerMessage::State { state } => {
                if state.revision <= self.revision && self.last_state.is_some() {
                    return ConnectEvent::None;
                }
                if state.validate().is_err() {
                    return ConnectEvent::Error("Invalid relay playback state".into());
                }
                self.revision = state.revision;
                self.synchronized = true;
                if self
                    .incoming
                    .as_ref()
                    .is_some_and(|(_, revision)| *revision < state.revision)
                {
                    self.incoming = None;
                }
                self.active_device_id =
                    (!state.active_device_id.is_empty()).then(|| state.active_device_id.clone());
                self.last_state = Some(state.clone());
                ConnectEvent::RemoteStateUpdated(state)
            }
            ServerMessage::ClaimAck { claim_id, state } => {
                if self.pending_claim.as_deref() != Some(&claim_id) {
                    return ConnectEvent::None;
                }
                self.pending_claim = None;
                if state.revision != self.revision
                    || !self.is_local_active()
                    || self.last_state.as_ref() != Some(&state)
                {
                    return ConnectEvent::Error(
                        "Playback request was superseded. Press Play to retry.".into(),
                    );
                }
                ConnectEvent::LocalPlaybackGranted(state)
            }
            ServerMessage::Transfer {
                transfer_id,
                from_device_id,
                autoplay,
                state,
            } => {
                if state.revision < self.revision
                    || state.active_device_id != self.local_device_id
                    || state.validate().is_err()
                    || state.track_ids.is_empty()
                {
                    return ConnectEvent::TransferRejected {
                        transfer_id,
                        reason: "Stale or invalid transfer".into(),
                    };
                }
                if self
                    .incoming
                    .as_ref()
                    .is_some_and(|(id, _)| id == &transfer_id)
                {
                    return ConnectEvent::None;
                }
                self.revision = state.revision;
                let estimated_position_ms =
                    state.estimated_position_ms(now_ms, DEFAULT_MAX_DRIFT_MS);
                self.incoming = Some((transfer_id.clone(), state.revision));
                ConnectEvent::TransferReceived {
                    transfer_id,
                    from_device_id,
                    autoplay,
                    state,
                    estimated_position_ms,
                }
            }
            ServerMessage::TransferAck {
                transfer_id,
                device_id,
            } => {
                if !self
                    .outgoing
                    .as_ref()
                    .is_some_and(|(id, target, _)| id == &transfer_id && target == &device_id)
                {
                    return ConnectEvent::None;
                }
                self.outgoing = None;
                ConnectEvent::TransferAcknowledged {
                    transfer_id,
                    device_id,
                }
            }
            ServerMessage::TransferFailed {
                transfer_id,
                device_id,
                reason,
            } => {
                let outgoing = self
                    .outgoing
                    .as_ref()
                    .is_some_and(|(id, _, _)| id == &transfer_id);
                let incoming = self
                    .incoming
                    .as_ref()
                    .is_some_and(|(id, _)| id == &transfer_id);
                if !outgoing && !incoming {
                    return ConnectEvent::None;
                }
                if outgoing {
                    self.outgoing = None;
                }
                if incoming {
                    self.incoming = None;
                }
                ConnectEvent::TransferFailed {
                    transfer_id,
                    device_id,
                    reason,
                }
            }
            ServerMessage::Control {
                from_device_id,
                action,
            } => ConnectEvent::ControlReceived {
                from_device_id,
                action,
            },
            ServerMessage::Pong { .. } => ConnectEvent::None,
            ServerMessage::Error { message } => ConnectEvent::Error(message),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_round_trips_transfer_and_control_messages() {
        let mut desktop = ConnectSession::new("win-1".into(), "Desktop".into(), Platform::Windows);
        let msg = desktop.prepare_transfer(
            "ios-1".into(),
            PlaybackState {
                playing: true,
                position_ms: 42_000,
                current_index: Some(1),
                track_ids: vec!["a".into(), "b".into(), "b".into()],
                shuffle: false,
                repeat: RepeatMode::All,
                volume: 80,
                ..PlaybackState::default()
            },
            true,
            1_000_000,
        );
        let json = serde_json::to_string(&msg).unwrap();
        assert!(json.contains("\"type\":\"transfer\""));
        assert!(json.contains("\"target_device_id\":\"ios-1\""));
        let decoded: ClientMessage = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, msg);

        let control = ClientMessage::Control {
            target_device_id: "ios-1".into(),
            action: RemoteAction::Seek {
                position_ms: 90_000,
            },
        };
        let control_json = serde_json::to_string(&control).unwrap();
        assert!(control_json.contains("\"action\":\"seek\""));
        assert_eq!(
            serde_json::from_str::<ClientMessage>(&control_json).unwrap(),
            control
        );
    }

    #[test]
    fn drift_compensation_advances_when_playing_and_clamps_clock_skew() {
        let playing = PlaybackState {
            playing: true,
            position_ms: 50_000,
            sent_at_ms: 100_000,
            ..PlaybackState::default()
        };
        assert_eq!(playing.estimated_position_ms(102_500, 10_000), 52_500);
        assert_eq!(playing.estimated_position_ms(999_999, 10_000), 60_000);
        assert_eq!(playing.estimated_position_ms(90_000, 10_000), 50_000);

        let paused = PlaybackState {
            playing: false,
            ..playing
        };
        assert_eq!(paused.estimated_position_ms(105_000, 10_000), 50_000);
    }

    #[test]
    fn handoff_waits_for_relay_commit_and_rejects_old_work() {
        let mut pc = ConnectSession::new("pc".into(), "PC".into(), Platform::Windows);
        let mut phone = ConnectSession::new("phone".into(), "Phone".into(), Platform::Android);
        let base = PlaybackState {
            revision: 1,
            active_device_id: "pc".into(),
            position_ms: 10_000,
            current_index: Some(1),
            track_ids: vec!["a".into(), "a".into()],
            ..Default::default()
        };
        pc.apply_incoming(
            ServerMessage::State {
                state: base.clone(),
            },
            100,
        );
        phone.apply_incoming(
            ServerMessage::State {
                state: base.clone(),
            },
            100,
        );
        let ClientMessage::Transfer {
            transfer_id,
            mut state,
            ..
        } = pc.prepare_transfer("phone".into(), base, true, 200)
        else {
            unreachable!()
        };
        assert!(pc.is_local_active());
        assert!(!pc.can_persist_queue());
        state.revision = 2;
        let received = phone.apply_incoming(
            ServerMessage::Transfer {
                transfer_id: transfer_id.clone(),
                from_device_id: "pc".into(),
                autoplay: true,
                state: state.clone(),
            },
            900,
        );
        assert!(matches!(
            received,
            ConnectEvent::TransferReceived {
                estimated_position_ms: 10_000,
                ..
            }
        ));
        assert!(!phone.is_local_active());
        assert!(phone.transfer_ready(&transfer_id).is_some());
        state.revision = 3;
        state.playing = true;
        phone.apply_incoming(
            ServerMessage::State {
                state: state.clone(),
            },
            1000,
        );
        pc.apply_incoming(ServerMessage::State { state }, 1000);
        assert!(phone.is_local_active());
        assert!(!pc.is_local_active());
        assert!(!phone.incoming_is_current(&transfer_id));
        assert!(!pc.can_persist_queue());
        assert_eq!(
            pc.apply_incoming(
                ServerMessage::TransferAck {
                    transfer_id: "old".into(),
                    device_id: "phone".into()
                },
                1000
            ),
            ConnectEvent::None
        );
        assert!(matches!(
            pc.apply_incoming(
                ServerMessage::TransferAck {
                    transfer_id,
                    device_id: "phone".into()
                },
                1000
            ),
            ConnectEvent::TransferAcknowledged { .. }
        ));
    }
    #[test]
    fn proposals_do_not_grant_ownership_and_equal_revisions_do_not_replace_state() {
        let mut pc = ConnectSession::new("pc".into(), "PC".into(), Platform::Windows);
        pc.claim_local_state(Default::default(), 100);
        assert!(!pc.is_local_active());
        let state = PlaybackState {
            revision: 1,
            active_device_id: "phone".into(),
            ..Default::default()
        };
        pc.apply_incoming(
            ServerMessage::State {
                state: state.clone(),
            },
            100,
        );
        let conflict = PlaybackState {
            active_device_id: "pc".into(),
            ..state
        };
        assert_eq!(
            pc.apply_incoming(ServerMessage::State { state: conflict }, 100),
            ConnectEvent::None
        );
        assert_eq!(pc.active_device_id.as_deref(), Some("phone"));
        pc.disconnected();
        assert!(!pc.can_persist_queue());
        pc.connected();
        assert!(!pc.can_persist_queue());
        pc.apply_incoming(
            ServerMessage::State {
                state: Default::default(),
            },
            200,
        );
        assert_eq!(pc.revision, 0);
        assert!(pc.can_persist_queue());
    }
    #[test]
    fn failure_retains_source_and_invalidates_pending_target_work() {
        let mut pc = ConnectSession::new("pc".into(), "PC".into(), Platform::Windows);
        pc.apply_incoming(
            ServerMessage::State {
                state: PlaybackState {
                    revision: 1,
                    active_device_id: "pc".into(),
                    ..Default::default()
                },
            },
            0,
        );
        let ClientMessage::Transfer { transfer_id, .. } =
            pc.prepare_transfer("phone".into(), Default::default(), true, 100)
        else {
            unreachable!()
        };
        assert_eq!(
            pc.expired_transfer(100 + TRANSFER_TIMEOUT_MS),
            Some(transfer_id.clone())
        );
        pc.apply_incoming(
            ServerMessage::TransferFailed {
                transfer_id,
                device_id: "phone".into(),
                reason: "offline".into(),
            },
            200,
        );
        assert!(pc.is_local_active());
        assert!(pc.can_persist_queue());
        assert!(
            PlaybackState {
                current_index: Some(1),
                track_ids: vec!["a".into()],
                ..Default::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            PlaybackState {
                track_ids: vec!["a".into(); MAX_QUEUE_TRACKS + 1],
                ..Default::default()
            }
            .validate()
            .is_err()
        );
    }
    #[test]
    fn only_the_matching_claim_ack_can_start_a_requested_local_playback() {
        let mut pc = ConnectSession::new("pc".into(), "PC".into(), Platform::Windows);
        let ClientMessage::Claim { claim_id, .. } = pc.claim_local_state(Default::default(), 0)
        else {
            unreachable!()
        };
        let state = PlaybackState {
            revision: 1,
            active_device_id: "pc".into(),
            ..Default::default()
        };
        pc.apply_incoming(
            ServerMessage::State {
                state: state.clone(),
            },
            0,
        );
        assert!(!pc.can_persist_queue());
        assert_eq!(
            pc.apply_incoming(
                ServerMessage::ClaimAck {
                    claim_id: "old".into(),
                    state: state.clone()
                },
                0
            ),
            ConnectEvent::None
        );
        assert!(matches!(
            pc.apply_incoming(
                ServerMessage::ClaimAck {
                    claim_id,
                    state: state.clone()
                },
                0
            ),
            ConnectEvent::LocalPlaybackGranted(_)
        ));
        assert!(pc.can_persist_queue());
        let ClientMessage::Claim { claim_id, .. } = pc.claim_local_state(Default::default(), 0)
        else {
            unreachable!()
        };
        pc.apply_incoming(
            ServerMessage::State {
                state: PlaybackState {
                    revision: 2,
                    active_device_id: "phone".into(),
                    ..state.clone()
                },
            },
            0,
        );
        assert!(matches!(
            pc.apply_incoming(ServerMessage::ClaimAck { claim_id, state }, 0),
            ConnectEvent::Error(_)
        ));
        assert!(!pc.can_persist_queue());
    }
}
