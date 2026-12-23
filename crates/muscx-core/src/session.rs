use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

pub const CREDENTIAL_ID: &str = "muscx://saved-server/v1";
pub const LIFETIME: u64 = 30 * 24 * 60 * 60;

/// Stored in the operating system credential vault, never a plain text file.
/// Password sessions retain only the OpenSubsonic token and salt.
#[derive(Serialize, Deserialize)]
pub struct SavedSession {
    pub name: String,
    pub address: String,
    pub auth: Vec<(String, String)>,
    pub expires_at: u64,
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

impl SavedSession {
    pub fn decode(bytes: &[u8], now: u64) -> Result<Self> {
        let session: Self = serde_json::from_slice(bytes)?;
        if now >= session.expires_at || session.expires_at > now.saturating_add(LIFETIME) {
            bail!("Saved sign-in expired. Please connect again.");
        }
        Ok(session)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::Server;

    #[test]
    fn saved_sign_in_survives_restart_without_extending_expiry() {
        for api_key in [false, true] {
            let server = Server::new("https://example.test/music", "listener", "secret", api_key)
                .unwrap()
                .with_name("My music");
            let saved = server.saved_session();
            let bytes = serde_json::to_vec(&saved).unwrap();
            if !api_key {
                assert!(!String::from_utf8_lossy(&bytes).contains("secret"));
            }
            let restored =
                Server::from_session(SavedSession::decode(&bytes, saved.expires_at - 1).unwrap())
                    .unwrap();
            assert_eq!(restored.name(), "My music");
            assert_eq!(
                restored.url("ping", &[]).unwrap(),
                server.url("ping", &[]).unwrap()
            );
            assert_eq!(restored.saved_session().expires_at, saved.expires_at);
            assert!(SavedSession::decode(&bytes, saved.expires_at).is_err());
            assert!(SavedSession::decode(&bytes, saved.expires_at + 1).is_err());
        }
        assert!(SavedSession::decode(b"not json", now()).is_err());
    }
}
