use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use rtrb::{Consumer, Producer, RingBuffer};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum LockfreeHandoffError {
    #[error("lockfree handoff slot is full")]
    SlotFull,
    #[error("lockfree handoff slot capacity must be non-zero")]
    ZeroCapacity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LockfreeSlotSnapshot {
    pub occupied: bool,
    pub stored_count: u64,
    pub taken_count: u64,
    pub rejected_full_count: u64,
}

#[derive(Debug, Default)]
struct LockfreeSlotMetrics {
    occupied: AtomicBool,
    stored_count: AtomicU64,
    taken_count: AtomicU64,
    rejected_full_count: AtomicU64,
}

impl LockfreeSlotMetrics {
    fn snapshot(&self) -> LockfreeSlotSnapshot {
        LockfreeSlotSnapshot {
            occupied: self.occupied.load(Ordering::Acquire),
            stored_count: self.stored_count.load(Ordering::Relaxed),
            taken_count: self.taken_count.load(Ordering::Relaxed),
            rejected_full_count: self.rejected_full_count.load(Ordering::Relaxed),
        }
    }
}

pub struct LockfreeSlotProducer<T> {
    tx: Producer<T>,
    metrics: Arc<LockfreeSlotMetrics>,
}

pub struct LockfreeSlotConsumer<T> {
    rx: Consumer<T>,
    metrics: Arc<LockfreeSlotMetrics>,
}

pub fn create_lockfree_handoff_slot<T>() -> (LockfreeSlotProducer<T>, LockfreeSlotConsumer<T>) {
    let (tx, rx) = RingBuffer::new(1);
    let metrics = Arc::new(LockfreeSlotMetrics::default());
    (
        LockfreeSlotProducer {
            tx,
            metrics: Arc::clone(&metrics),
        },
        LockfreeSlotConsumer { rx, metrics },
    )
}

impl<T> LockfreeSlotProducer<T> {
    pub fn try_store(&mut self, value: T) -> Result<(), (T, LockfreeHandoffError)> {
        match self.tx.push(value) {
            Ok(()) => {
                self.metrics.occupied.store(true, Ordering::Release);
                self.metrics.stored_count.fetch_add(1, Ordering::Relaxed);
                Ok(())
            }
            Err(rtrb::PushError::Full(rejected)) => {
                self.metrics
                    .rejected_full_count
                    .fetch_add(1, Ordering::Relaxed);
                Err((rejected, LockfreeHandoffError::SlotFull))
            }
        }
    }

    pub fn is_full(&self) -> bool {
        self.tx.is_full()
    }

    pub fn is_abandoned(&self) -> bool {
        self.tx.is_abandoned()
    }

    pub fn metrics(&self) -> LockfreeSlotSnapshot {
        self.metrics.snapshot()
    }
}

impl<T> LockfreeSlotConsumer<T> {
    pub fn try_take(&mut self) -> Option<T> {
        match self.rx.pop() {
            Ok(item) => {
                self.metrics.occupied.store(false, Ordering::Release);
                self.metrics.taken_count.fetch_add(1, Ordering::Relaxed);
                Some(item)
            }
            Err(rtrb::PopError::Empty) => None,
        }
    }

    pub fn is_occupied(&self) -> bool {
        !self.rx.is_empty()
    }

    pub fn is_abandoned(&self) -> bool {
        self.rx.is_abandoned()
    }

    pub fn metrics(&self) -> LockfreeSlotSnapshot {
        self.metrics.snapshot()
    }
}

pub struct LockfreeReclaimable<T> {
    item: Option<T>,
    return_tx: LockfreeSlotProducer<T>,
}

impl<T> LockfreeReclaimable<T> {
    pub fn new(item: T, return_tx: LockfreeSlotProducer<T>) -> Self {
        Self {
            item: Some(item),
            return_tx,
        }
    }

    #[inline]
    pub fn item_ref(&self) -> Option<&T> {
        self.item.as_ref()
    }

    #[inline]
    pub fn item_mut(&mut self) -> Option<&mut T> {
        self.item.as_mut()
    }

    pub fn into_inner(mut self) -> Option<T> {
        self.item.take()
    }
}

impl<T> Drop for LockfreeReclaimable<T> {
    fn drop(&mut self) {
        if let Some(item) = self.item.take() {
            let _ = self.return_tx.try_store(item);
        }
    }
}

pub struct LockfreeSwapHost<T> {
    publish_tx: Producer<T>,
    retired_rx: Consumer<T>,
}

pub struct LockfreeSwapRt<T> {
    publish_rx: Consumer<T>,
    retired_tx: Producer<T>,
}

pub fn create_lockfree_swap_channel<T>(
    capacity: usize,
) -> Result<(LockfreeSwapHost<T>, LockfreeSwapRt<T>), LockfreeHandoffError> {
    if capacity == 0 {
        return Err(LockfreeHandoffError::ZeroCapacity);
    }
    let (publish_tx, publish_rx) = RingBuffer::new(capacity);
    let (retired_tx, retired_rx) = RingBuffer::new(capacity);
    Ok((
        LockfreeSwapHost {
            publish_tx,
            retired_rx,
        },
        LockfreeSwapRt {
            publish_rx,
            retired_tx,
        },
    ))
}

impl<T> LockfreeSwapHost<T> {
    pub fn try_publish(&mut self, value: T) -> Result<(), (T, LockfreeHandoffError)> {
        self.publish_tx
            .push(value)
            .map_err(|rtrb::PushError::Full(rejected)| (rejected, LockfreeHandoffError::SlotFull))
    }

    pub fn drain_retired<F>(&mut self, mut on_retired: F) -> usize
    where
        F: FnMut(T),
    {
        let mut count = 0usize;
        while let Ok(item) = self.retired_rx.pop() {
            on_retired(item);
            count += 1;
        }
        count
    }

    pub fn retired_pending(&self) -> usize {
        self.retired_rx.slots()
    }
}

impl<T> LockfreeSwapRt<T> {
    pub fn try_receive_next(&mut self) -> Option<T> {
        self.publish_rx.pop().ok()
    }

    pub fn try_retire(&mut self, old: T) -> Result<(), (T, LockfreeHandoffError)> {
        self.retired_tx
            .push(old)
            .map_err(|rtrb::PushError::Full(rejected)| (rejected, LockfreeHandoffError::SlotFull))
    }

    pub fn can_retire(&self) -> bool {
        !self.retired_tx.is_full()
    }

    pub fn pending_incoming(&self) -> usize {
        self.publish_rx.slots()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        LockfreeHandoffError, LockfreeReclaimable, create_lockfree_handoff_slot,
        create_lockfree_swap_channel,
    };
    use crate::rt_safety::alloc_guard::RtZeroAllocVerifier;

    #[test]
    fn reclaimable_drop_returns_item_without_lock_or_alloc() {
        let (tx, mut rx) = create_lockfree_handoff_slot::<u64>();
        let mut reclaimable = LockfreeReclaimable::new(42_u64, tx);

        let result = RtZeroAllocVerifier::run(|| {
            if let Some(v) = reclaimable.item_mut() {
                *v += 8;
            }
            drop(reclaimable);
            rx.try_take()
        });

        assert!(result.is_ok());
        if let Ok((taken, snap)) = result {
            assert_eq!(taken, Some(50));
            assert_eq!(snap.alloc_calls, 0);
            assert_eq!(snap.alloc_bytes, 0);
        }
        let metrics = rx.metrics();
        assert!(!metrics.occupied);
        assert_eq!(metrics.stored_count, 1);
        assert_eq!(metrics.taken_count, 1);
        assert_eq!(metrics.rejected_full_count, 0);
    }

    #[test]
    fn full_slot_returns_rejected_value_without_dropping_in_rt() {
        let (mut tx, mut rx) = create_lockfree_handoff_slot::<u32>();
        assert!(tx.try_store(10).is_ok());
        assert!(rx.is_occupied());

        let rejected = tx.try_store(20);
        assert_eq!(rejected, Err((20, LockfreeHandoffError::SlotFull)));
        assert_eq!(tx.metrics().rejected_full_count, 1);
        assert_eq!(rx.try_take(), Some(10));
        assert!(!rx.is_occupied());
    }

    #[test]
    fn swap_channel_roundtrips_zero_alloc_on_rt_side() {
        let channel = create_lockfree_swap_channel::<u64>(4);
        assert!(channel.is_ok());
        let Ok((mut host, mut rt)) = channel else {
            return;
        };

        assert!(host.try_publish(101).is_ok());
        assert!(host.try_publish(202).is_ok());

        let mut active = 0_u64;
        let rt_res = RtZeroAllocVerifier::run(|| {
            while rt.can_retire() {
                let Some(next) = rt.try_receive_next() else {
                    break;
                };
                let prev = active;
                active = next;
                let _ = rt.try_retire(prev);
            }
            active
        });

        assert!(rt_res.is_ok());
        if let Ok((current, snap)) = rt_res {
            assert_eq!(current, 202);
            assert_eq!(snap.alloc_calls, 0);
            assert_eq!(snap.alloc_bytes, 0);
        }

        let mut retired = [0_u64; 4];
        let mut idx = 0usize;
        let drained = host.drain_retired(|item| {
            if idx < retired.len() {
                retired[idx] = item;
                idx += 1;
            }
        });
        assert_eq!(drained, 2);
        assert_eq!(retired[0], 0);
        assert_eq!(retired[1], 101);
    }

    #[test]
    fn zero_capacity_swap_channel_is_rejected() {
        let res = create_lockfree_swap_channel::<u64>(0);
        assert!(matches!(res, Err(LockfreeHandoffError::ZeroCapacity)));
    }
}
