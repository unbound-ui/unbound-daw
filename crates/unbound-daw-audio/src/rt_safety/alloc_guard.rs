use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};

use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AllocTelemetrySnapshot {
    pub alloc_calls: u64,
    pub alloc_bytes: u64,
    pub dealloc_calls: u64,
    pub dealloc_bytes: u64,
    pub violation_count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error(
    "realtime allocation violation: alloc_calls={alloc_calls}, alloc_bytes={alloc_bytes}, dealloc_calls={dealloc_calls}, dealloc_bytes={dealloc_bytes}"
)]
pub struct AllocViolation {
    pub alloc_calls: u64,
    pub alloc_bytes: u64,
    pub dealloc_calls: u64,
    pub dealloc_bytes: u64,
}

struct ThreadAllocCounters {
    rt_scope_depth: Cell<u32>,
    alloc_calls: Cell<u64>,
    alloc_bytes: Cell<u64>,
    dealloc_calls: Cell<u64>,
    dealloc_bytes: Cell<u64>,
    violation_count: Cell<u64>,
}

impl ThreadAllocCounters {
    const fn new() -> Self {
        Self {
            rt_scope_depth: Cell::new(0),
            alloc_calls: Cell::new(0),
            alloc_bytes: Cell::new(0),
            dealloc_calls: Cell::new(0),
            dealloc_bytes: Cell::new(0),
            violation_count: Cell::new(0),
        }
    }

    fn snapshot(&self) -> AllocTelemetrySnapshot {
        AllocTelemetrySnapshot {
            alloc_calls: self.alloc_calls.get(),
            alloc_bytes: self.alloc_bytes.get(),
            dealloc_calls: self.dealloc_calls.get(),
            dealloc_bytes: self.dealloc_bytes.get(),
            violation_count: self.violation_count.get(),
        }
    }
}

thread_local! {
    static THREAD_ALLOC_COUNTERS: ThreadAllocCounters = const { ThreadAllocCounters::new() };
}

static GLOBAL_ALLOC_VIOLATIONS: AtomicU64 = AtomicU64::new(0);
static GLOBAL_ALLOC_BYTES_IN_RT: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
pub struct RtAllocScopeGuard {
    active: bool,
}

impl RtAllocScopeGuard {
    pub fn enter() -> Self {
        THREAD_ALLOC_COUNTERS.with(|counters| {
            counters
                .rt_scope_depth
                .set(counters.rt_scope_depth.get().saturating_add(1));
        });
        Self { active: true }
    }
}

impl Drop for RtAllocScopeGuard {
    fn drop(&mut self) {
        if self.active {
            self.active = false;
            THREAD_ALLOC_COUNTERS.with(|counters| {
                counters
                    .rt_scope_depth
                    .set(counters.rt_scope_depth.get().saturating_sub(1));
            });
        }
    }
}

pub fn is_in_rt_scope() -> bool {
    THREAD_ALLOC_COUNTERS.with(|counters| counters.rt_scope_depth.get() > 0)
}

pub fn current_thread_alloc_snapshot() -> AllocTelemetrySnapshot {
    THREAD_ALLOC_COUNTERS.with(ThreadAllocCounters::snapshot)
}

pub fn record_thread_alloc(bytes: usize) {
    let bytes_u64 = bytes as u64;
    THREAD_ALLOC_COUNTERS.with(|counters| {
        counters
            .alloc_calls
            .set(counters.alloc_calls.get().saturating_add(1));
        counters
            .alloc_bytes
            .set(counters.alloc_bytes.get().saturating_add(bytes_u64));
        if counters.rt_scope_depth.get() > 0 {
            counters
                .violation_count
                .set(counters.violation_count.get().saturating_add(1));
            GLOBAL_ALLOC_VIOLATIONS.fetch_add(1, Ordering::Relaxed);
            GLOBAL_ALLOC_BYTES_IN_RT.fetch_add(bytes_u64, Ordering::Relaxed);
        }
    });
}

pub fn record_thread_dealloc(bytes: usize) {
    let bytes_u64 = bytes as u64;
    THREAD_ALLOC_COUNTERS.with(|counters| {
        counters
            .dealloc_calls
            .set(counters.dealloc_calls.get().saturating_add(1));
        counters
            .dealloc_bytes
            .set(counters.dealloc_bytes.get().saturating_add(bytes_u64));
        if counters.rt_scope_depth.get() > 0 {
            counters
                .violation_count
                .set(counters.violation_count.get().saturating_add(1));
            GLOBAL_ALLOC_VIOLATIONS.fetch_add(1, Ordering::Relaxed);
        }
    });
}

pub fn global_rt_violation_count() -> u64 {
    GLOBAL_ALLOC_VIOLATIONS.load(Ordering::Relaxed)
}

pub fn global_rt_violation_bytes() -> u64 {
    GLOBAL_ALLOC_BYTES_IN_RT.load(Ordering::Relaxed)
}

#[derive(Debug, Clone, Copy, Default)]
pub struct RtZeroAllocVerifier;

impl RtZeroAllocVerifier {
    pub fn run<T, F>(f: F) -> Result<(T, AllocTelemetrySnapshot), AllocViolation>
    where
        F: FnOnce() -> T,
    {
        let before = current_thread_alloc_snapshot();
        let _guard = RtAllocScopeGuard::enter();
        #[cfg(test)]
        let value = assert_no_alloc::assert_no_alloc(f);
        #[cfg(not(test))]
        let value = f();
        let after = current_thread_alloc_snapshot();

        let delta = AllocTelemetrySnapshot {
            alloc_calls: after.alloc_calls.saturating_sub(before.alloc_calls),
            alloc_bytes: after.alloc_bytes.saturating_sub(before.alloc_bytes),
            dealloc_calls: after.dealloc_calls.saturating_sub(before.dealloc_calls),
            dealloc_bytes: after.dealloc_bytes.saturating_sub(before.dealloc_bytes),
            violation_count: after.violation_count.saturating_sub(before.violation_count),
        };

        if delta.alloc_calls > 0
            || delta.alloc_bytes > 0
            || delta.dealloc_calls > 0
            || delta.dealloc_bytes > 0
            || delta.violation_count > 0
        {
            return Err(AllocViolation {
                alloc_calls: delta.alloc_calls,
                alloc_bytes: delta.alloc_bytes,
                dealloc_calls: delta.dealloc_calls,
                dealloc_bytes: delta.dealloc_bytes,
            });
        }

        Ok((value, delta))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AllocViolation, RtAllocScopeGuard, RtZeroAllocVerifier, is_in_rt_scope,
        record_thread_alloc, record_thread_dealloc,
    };

    #[test]
    fn nested_rt_scope_guard_tracks_depth() {
        assert!(!is_in_rt_scope());
        {
            let _outer = RtAllocScopeGuard::enter();
            assert!(is_in_rt_scope());
            {
                let _inner = RtAllocScopeGuard::enter();
                assert!(is_in_rt_scope());
            }
            assert!(is_in_rt_scope());
        }
        assert!(!is_in_rt_scope());
    }

    #[test]
    fn verifier_passes_on_strict_zero_alloc_closure() {
        let mut acc = 0_u64;
        let result = RtZeroAllocVerifier::run(|| {
            for i in 0_u64..1024 {
                acc = acc.wrapping_add(i.wrapping_mul(3));
            }
            acc
        });
        assert!(result.is_ok());
        if let Ok((value, snap)) = result {
            assert_eq!(value, acc);
            assert_eq!(snap.alloc_calls, 0);
            assert_eq!(snap.alloc_bytes, 0);
            assert_eq!(snap.dealloc_calls, 0);
            assert_eq!(snap.dealloc_bytes, 0);
            assert_eq!(snap.violation_count, 0);
        }
    }

    #[test]
    fn verifier_detects_recorded_alloc_and_dealloc_violation() {
        let result = RtZeroAllocVerifier::run(|| {
            record_thread_alloc(128);
            record_thread_dealloc(64);
        });
        assert_eq!(
            result,
            Err(AllocViolation {
                alloc_calls: 1,
                alloc_bytes: 128,
                dealloc_calls: 1,
                dealloc_bytes: 64,
            })
        );
    }
}
