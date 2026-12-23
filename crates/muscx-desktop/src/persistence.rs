//! Serialize writes and discard queued snapshots superseded by newer work.
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};

#[derive(Clone, Default)]
pub struct QueueWriter {
    serial: Arc<Mutex<()>>,
    generation: Arc<AtomicU64>,
}
impl QueueWriter {
    pub fn reserve(&self) -> u64 {
        self.generation.fetch_add(1, Ordering::AcqRel) + 1
    }
    pub fn invalidate(&self) {
        self.reserve();
    }
    pub fn run<T>(&self, generation: u64, write: impl FnOnce() -> T) -> Option<T> {
        let _guard = self.serial.lock().unwrap_or_else(|e| e.into_inner());
        (self.generation.load(Ordering::Acquire) == generation).then(write)
    }
    /// A handoff is sent only after any already-running source write completes.
    pub fn barrier(&self) {
        let _guard = self.serial.lock().unwrap_or_else(|e| e.into_inner());
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_snapshots_are_discarded_and_invalidation_prevents_late_saves() {
        let writer = QueueWriter::default();
        let old = writer.reserve();
        let new = writer.reserve();
        assert_eq!(writer.run(new, || "new"), Some("new"));
        assert_eq!(writer.run(old, || panic!("stale write")), None::<()>);
        writer.invalidate();
        assert_eq!(
            writer.run(new, || panic!("inactive owner write")),
            None::<()>
        );
    }
    #[test]
    fn barrier_waits_for_the_running_write() {
        let writer = QueueWriter::default();
        let generation = writer.reserve();
        let (start_tx, start_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let worker = writer.clone();
        let join = std::thread::spawn(move || {
            worker.run(generation, || {
                start_tx.send(()).unwrap();
                release_rx.recv().unwrap();
            })
        });
        start_rx.recv().unwrap();
        writer.invalidate();
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        let barrier = std::thread::spawn(move || {
            writer.barrier();
            done_tx.send(()).unwrap();
        });
        assert!(done_rx.try_recv().is_err());
        release_tx.send(()).unwrap();
        done_rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .unwrap();
        join.join().unwrap();
        barrier.join().unwrap();
    }
}
