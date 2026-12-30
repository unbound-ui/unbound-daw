use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::TransportHardeningError;

pub const ERR_REQUEST_TIMEOUT: i64 = -32007;
pub const ERR_REQUEST_CANCELLED: i64 = -32008;

#[derive(Debug, Clone)]
pub struct CancelHandle {
    flag: Arc<AtomicBool>,
}

impl CancelHandle {
    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }
}

#[derive(Debug, Clone)]
pub struct RequestDeadlineGuard {
    started_at: Instant,
    timeout: Duration,
    cancelled: Arc<AtomicBool>,
}

impl RequestDeadlineGuard {
    pub fn new(timeout: Duration) -> (Self, CancelHandle) {
        let cancelled = Arc::new(AtomicBool::new(false));
        let handle = CancelHandle {
            flag: Arc::clone(&cancelled),
        };
        let guard = Self {
            started_at: Instant::now(),
            timeout,
            cancelled,
        };
        (guard, handle)
    }

    pub fn with_shared_cancel(timeout: Duration, cancelled: Arc<AtomicBool>) -> Self {
        Self {
            started_at: Instant::now(),
            timeout,
            cancelled,
        }
    }

    pub fn elapsed(&self) -> Duration {
        self.started_at.elapsed()
    }

    pub fn remaining(&self) -> Duration {
        self.timeout.saturating_sub(self.started_at.elapsed())
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    pub fn check(&self) -> Result<(), TransportHardeningError> {
        if self.cancelled.load(Ordering::SeqCst) {
            return Err(TransportHardeningError::RequestCancelled);
        }
        if self.started_at.elapsed() >= self.timeout {
            let timeout_ms = u64::try_from(self.timeout.as_millis()).unwrap_or(u64::MAX);
            return Err(TransportHardeningError::RequestTimeout { timeout_ms });
        }
        Ok(())
    }
}
