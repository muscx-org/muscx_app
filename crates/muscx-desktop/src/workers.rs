//! Bounded I/O executor. Queued requests check their account before doing I/O.
use std::sync::{Arc, Mutex, mpsc};
type Job = Box<dyn FnOnce() + Send>;
pub struct Workers(mpsc::SyncSender<Job>);
impl Default for Workers {
    fn default() -> Self {
        let (tx, rx) = mpsc::sync_channel::<Job>(64);
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..8 {
            let rx = rx.clone();
            std::thread::spawn(move || {
                loop {
                    let job = rx.lock().unwrap_or_else(|e| e.into_inner()).recv();
                    match job {
                        Ok(job) => job(),
                        Err(_) => break,
                    }
                }
            });
        }
        Self(tx)
    }
}
impl Workers {
    #[cfg(test)]
    pub fn disconnected() -> Self {
        let (tx, _rx) = mpsc::sync_channel(1);
        Self(tx)
    }

    pub fn submit(&self, job: impl FnOnce() + Send + 'static) -> bool {
        self.0.try_send(Box::new(job)).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::atomic::{AtomicBool, Ordering},
        time::Duration,
    };
    #[test]
    fn work_and_backlog_are_bounded_instead_of_spawning_more_threads() {
        let workers = Workers::default();
        let release = Arc::new(AtomicBool::new(false));
        let (entered, rx) = mpsc::channel();
        for _ in 0..8 {
            let release = release.clone();
            let entered = entered.clone();
            assert!(workers.submit(move || {
                entered.send(()).unwrap();
                while !release.load(Ordering::Acquire) {
                    std::thread::sleep(Duration::from_millis(2));
                }
            }));
        }
        for _ in 0..8 {
            rx.recv_timeout(Duration::from_secs(2)).unwrap();
        }
        for _ in 0..64 {
            assert!(workers.submit(|| {}));
        }
        let accepted = workers.submit(|| panic!("overflow work must be rejected"));
        release.store(true, Ordering::Release);
        assert!(!accepted);
    }
}
