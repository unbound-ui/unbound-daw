use crate::bridge::AudioRenderProcessor;
use crate::rt_safety::{
    LockfreeReclaimable, LockfreeSlotConsumer, LockfreeSlotProducer, create_lockfree_handoff_slot,
};

pub struct ProcessorReturnHandle {
    producer: LockfreeSlotProducer<AudioRenderProcessor>,
}

pub struct ProcessorReturnSlot {
    consumer: LockfreeSlotConsumer<AudioRenderProcessor>,
}

impl ProcessorReturnSlot {
    pub fn pair() -> (Self, ProcessorReturnHandle) {
        let (producer, consumer) = create_lockfree_handoff_slot::<AudioRenderProcessor>();
        (Self { consumer }, ProcessorReturnHandle { producer })
    }

    pub fn take(&mut self) -> Option<AudioRenderProcessor> {
        self.consumer.try_take()
    }

    pub fn is_occupied(&self) -> bool {
        self.consumer.is_occupied()
    }
}

pub struct ReclaimableProcessor {
    inner: LockfreeReclaimable<AudioRenderProcessor>,
}

impl ReclaimableProcessor {
    pub fn new(processor: AudioRenderProcessor, return_handle: ProcessorReturnHandle) -> Self {
        Self {
            inner: LockfreeReclaimable::new(processor, return_handle.producer),
        }
    }

    #[inline]
    pub fn processor_mut(&mut self) -> Option<&mut AudioRenderProcessor> {
        self.inner.item_mut()
    }

    pub fn into_inner(self) -> Option<AudioRenderProcessor> {
        self.inner.into_inner()
    }
}
