use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone)]
pub struct HostWake {
    pending: Arc<AtomicBool>,
    signal: Arc<dyn Fn() + Send + Sync>,
}

impl HostWake {
    pub fn new(pending: Arc<AtomicBool>, signal: Arc<dyn Fn() + Send + Sync>) -> Self {
        Self { pending, signal }
    }

    pub fn wake(&self) {
        if !self.pending.swap(true, Ordering::AcqRel) {
            (self.signal)();
        }
    }

    pub fn callback(&self) -> Arc<dyn Fn() + Send + Sync> {
        let wake = self.clone();
        Arc::new(move || wake.wake())
    }

    pub(crate) fn notification(&self, pending: Arc<AtomicBool>) -> Arc<dyn Fn() + Send + Sync> {
        let signal = self.signal.clone();
        Arc::new(move || {
            if !pending.swap(true, Ordering::AcqRel) {
                signal();
            }
        })
    }

    pub(crate) fn take_pending(&self) -> bool {
        self.pending.swap(false, Ordering::AcqRel)
    }
}

impl fmt::Debug for HostWake {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("HostWake(..)")
    }
}
