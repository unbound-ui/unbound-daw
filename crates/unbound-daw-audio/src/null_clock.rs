use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::{BLOCK_FRAMES, BlockOutput};

use crate::backend::{AudioBackend, AudioError};
use crate::bridge::AudioRenderProcessor;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NullClockMode {
    ManualStep,
    WallClock,
}

pub struct NullClockBackend {
    mode: NullClockMode,
    sample_rate: SampleRate,
    processor: Option<AudioRenderProcessor>,
    running: bool,
    stop_flag: Arc<AtomicBool>,
    worker: Option<JoinHandle<AudioRenderProcessor>>,
}

impl NullClockBackend {
    pub fn new(mode: NullClockMode, processor: AudioRenderProcessor) -> Self {
        let sample_rate = processor.sample_rate();
        Self {
            mode,
            sample_rate,
            processor: Some(processor),
            running: false,
            stop_flag: Arc::new(AtomicBool::new(false)),
            worker: None,
        }
    }

    pub const fn mode(&self) -> NullClockMode {
        self.mode
    }

    pub fn step_block(&mut self, out: &mut BlockOutput) -> Result<(), AudioError> {
        if self.mode != NullClockMode::ManualStep {
            return Err(AudioError::ManualStepUnsupported);
        }
        let processor = self
            .processor
            .as_mut()
            .ok_or(AudioError::BackendNotRunning)?;
        processor.process_block(out);
        Ok(())
    }
}

impl AudioBackend for NullClockBackend {
    fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    fn start(&mut self) -> Result<(), AudioError> {
        if self.running {
            return Err(AudioError::BackendAlreadyRunning);
        }
        match self.mode {
            NullClockMode::ManualStep => {
                self.running = true;
                Ok(())
            }
            NullClockMode::WallClock => {
                let mut processor = self.processor.take().ok_or(AudioError::BackendNotRunning)?;
                self.stop_flag.store(false, Ordering::Release);
                let stop_flag = Arc::clone(&self.stop_flag);
                let block_duration = Duration::from_secs_f64(
                    (BLOCK_FRAMES as f64) / f64::from(self.sample_rate.get()),
                );
                let handle = thread::spawn(move || {
                    let mut block = BlockOutput::zeroed();
                    let mut next_tick = Instant::now();
                    while !stop_flag.load(Ordering::Acquire) {
                        processor.process_block(&mut block);
                        next_tick += block_duration;
                        let now = Instant::now();
                        if next_tick > now {
                            thread::sleep(next_tick - now);
                        } else {
                            next_tick = now;
                        }
                    }
                    processor
                });
                self.worker = Some(handle);
                self.running = true;
                Ok(())
            }
        }
    }

    fn stop(&mut self) -> Result<(), AudioError> {
        if !self.running {
            return Err(AudioError::BackendNotRunning);
        }
        match self.mode {
            NullClockMode::ManualStep => {
                self.running = false;
                Ok(())
            }
            NullClockMode::WallClock => {
                self.stop_flag.store(true, Ordering::Release);
                if let Some(handle) = self.worker.take()
                    && let Ok(processor) = handle.join()
                {
                    self.processor = Some(processor);
                }
                self.running = false;
                Ok(())
            }
        }
    }

    fn is_running(&self) -> bool {
        self.running
    }
}

impl Drop for NullClockBackend {
    fn drop(&mut self) {
        if self.running {
            let _ = self.stop();
        }
    }
}
