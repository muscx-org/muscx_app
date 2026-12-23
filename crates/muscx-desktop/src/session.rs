pub use muscx_core::session::{CREDENTIAL_ID, SavedSession, now};

pub fn credential_missing(error: &anyhow::Error) -> bool {
    #[cfg(target_os = "windows")]
    {
        error
            .downcast_ref::<windows::core::Error>()
            .is_some_and(|error| {
                error.code() == windows::core::HRESULT::from_win32(1168) // ERROR_NOT_FOUND
            })
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = error;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::Server;

    #[cfg(target_os = "windows")]
    #[test]
    #[ignore = "writes synthetic data to a unique test credential and removes it afterward"]
    fn credential_vault_survives_process_restart() {
        use std::sync::{Arc, Mutex};
        const TEST: &str = "session::tests::credential_vault_survives_process_restart";
        let Ok(phase) = std::env::var("MUSCX_VAULT_TEST_PHASE") else {
            let id = format!("muscx://vault-test/{}-{}", std::process::id(), now());
            for phase in ["write", "read"] {
                let status = std::process::Command::new(std::env::current_exe().unwrap())
                    .args(["--ignored", "--exact", TEST, "--test-threads=1"])
                    .env("MUSCX_VAULT_TEST_PHASE", phase)
                    .env("MUSCX_VAULT_TEST_ID", &id)
                    .status()
                    .unwrap();
                assert!(status.success(), "credential vault {phase} process failed");
            }
            return;
        };
        let id = std::env::var("MUSCX_VAULT_TEST_ID").unwrap();
        assert!(id.starts_with("muscx://vault-test/"));
        let outcome = Arc::new(Mutex::new(None));
        let result = outcome.clone();
        gpui::Application::new().run(move |cx| {
            cx.spawn(async move |cx| {
                let check: anyhow::Result<()> = async {
                    if phase == "write" {
                        let missing = cx.update(|cx| cx.read_credentials(&id))?.await;
                        match missing {
                            Ok(None) => {}
                            Err(error) if credential_missing(&error) => {}
                            Err(error) => {
                                anyhow::bail!("Native vault initial read failed: {error:?}")
                            }
                            Ok(Some(_)) => {
                                anyhow::bail!("Unique test credential unexpectedly exists")
                            }
                        }
                        let saved = Server::new(
                            "https://example.test/music",
                            "listener",
                            "synthetic",
                            false,
                        )?
                        .with_name("Vault test")
                        .saved_session();
                        let bytes = serde_json::to_vec(&saved)?;
                        cx.update(|cx| cx.write_credentials(&id, "Vault test", &bytes))?
                            .await?;
                    } else {
                        let read = cx.update(|cx| cx.read_credentials(&id))?.await?;
                        // Clean up before validating the payload, even if an assertion fails.
                        cx.update(|cx| cx.delete_credentials(&id))?.await?;
                        let (name, bytes) = read.ok_or_else(|| {
                            anyhow::anyhow!("test credential missing after process restart")
                        })?;
                        anyhow::ensure!(name == "Vault test", "vault account name changed");
                        let saved = SavedSession::decode(&bytes, now())?;
                        let restored = Server::from_session(saved)?;
                        anyhow::ensure!(
                            restored.name() == "Vault test",
                            "saved server name changed"
                        );
                        anyhow::ensure!(
                            restored.username() == Some("listener"),
                            "saved username changed"
                        );
                        anyhow::ensure!(
                            restored.address() == "https://example.test/music/",
                            "saved address changed"
                        );
                    }
                    Ok(())
                }
                .await;
                *result.lock().unwrap() = Some(check.map_err(|error| error.to_string()));
                let _ = cx.update(|cx| cx.quit());
            })
            .detach();
        });
        outcome
            .lock()
            .unwrap()
            .take()
            .expect("vault test did not finish")
            .unwrap();
    }
}
