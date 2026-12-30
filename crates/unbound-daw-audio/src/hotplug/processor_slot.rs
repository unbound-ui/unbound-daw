use std::sync::{Arc, Mutex};

use crate::bridge::AudioRenderProcessor;

#[derive(Default)]
pub struct ProcessorReturnSlot {
    inner: Mutex<Option<AudioRenderProcessor>>,
}

impl ProcessorReturnSlot {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(None),
        })
    }

    pub fn take(&self) -> Option<AudioRenderProcessor> {
        match self.inner.lock() {
            Ok(mut guard) => guard.take(),
            Err(poisoned) => poisoned.into_inner().take(),
        }
    }

    pub fn is_occupied(&self) -> bool {
        match self.inner.lock() {
            Ok(guard) => guard.is_some(),
            Err(poisoned) => poisoned.into_inner().is_some(),
        }
    }

    fn store(&self, processor: AudioRenderProcessor) {
        match self.inner.lock() {
            Ok(mut guard) => {
                *guard = Some(processor);
            }
            Err(poisoned) => {
                let mut guard = poisoned.into_inner();
                *guard = Some(processor);
            }
        }
    }
}

pub struct ReclaimableProcessor {
    processor: Option<AudioRenderProcessor>,
    return_slot: Arc<ProcessorReturnSlot>,
}

impl ReclaimableProcessor {
    pub fn new(processor: AudioRenderProcessor, return_slot: Arc<ProcessorReturnSlot>) -> Self {
        Self {
            processor: Some(processor),
            return_slot,
        }
    }

    #[inline]
    pub fn processor_mut(&mut self) -> Option<&mut AudioRenderProcessor> {
        self.processor.as_mut()
    }

    pub fn into_inner(mut self) -> Option<AudioRenderProcessor> {
        self.processor.take()
    }
}

impl Drop for ReclaimableProcessor {
    fn drop(&mut self) {
        if let Some(processor) = self.processor.take() {
            self.return_slot.store(processor);
        }
    }
}
