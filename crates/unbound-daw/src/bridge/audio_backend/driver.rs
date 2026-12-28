#[cfg(feature = "cpal-backend")]
use unbound_daw_audio::CpalBackend;
use unbound_daw_audio::{AudioBackend, AudioRenderProcessor, NullClockBackend, NullClockMode};
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::{BLOCK_FRAMES, BlockOutput};

use crate::bridge::types::BridgeError;

pub(crate) const MAX_MANUAL_STEPS_PER_POLL: usize = 64;

pub(crate) enum ActiveAudioBackend {
    NullManual {
        backend: NullClockBackend,
        block_scratch: Box<BlockOutput>,
        fractional_frames: f64,
    },
    #[cfg(feature = "cpal-backend")]
    Cpal(CpalBackend),
}

impl Drop for ActiveAudioBackend {
    fn drop(&mut self) {
        match self {
            Self::NullManual { backend, .. } => {
                let _ = backend.stop();
            }
            #[cfg(feature = "cpal-backend")]
            Self::Cpal(backend) => {
                let _ = backend.stop();
            }
        }
    }
}

pub(crate) fn init_backend(
    use_cpal: bool,
    sample_rate: SampleRate,
    processor: AudioRenderProcessor,
) -> Result<ActiveAudioBackend, BridgeError> {
    #[cfg(feature = "cpal-backend")]
    if use_cpal {
        let mut cpal = CpalBackend::new(processor);
        cpal.start()?;
        return Ok(ActiveAudioBackend::Cpal(cpal));
    }
    let _ = (use_cpal, sample_rate);
    let mut null_backend = NullClockBackend::new(NullClockMode::ManualStep, processor);
    null_backend.start()?;
    Ok(ActiveAudioBackend::NullManual {
        backend: null_backend,
        block_scratch: Box::new(BlockOutput::zeroed()),
        fractional_frames: 0.0,
    })
}

pub(crate) fn step_manual_blocks(backend: &mut ActiveAudioBackend, blocks: usize) {
    match backend {
        ActiveAudioBackend::NullManual {
            backend,
            block_scratch,
            ..
        } => {
            for _ in 0..blocks {
                let _ = backend.step_block(block_scratch);
            }
        }
        #[cfg(feature = "cpal-backend")]
        ActiveAudioBackend::Cpal(_) => {}
    }
}

pub(crate) fn poll_manual_blocks(
    backend: &mut ActiveAudioBackend,
    sample_rate: SampleRate,
    clamped_dt: f64,
) {
    match backend {
        ActiveAudioBackend::NullManual {
            backend,
            block_scratch,
            fractional_frames,
        } => {
            *fractional_frames += clamped_dt * f64::from(sample_rate.get());
            let blocks = ((*fractional_frames / BLOCK_FRAMES as f64).floor() as usize)
                .min(MAX_MANUAL_STEPS_PER_POLL);
            if blocks > 0 {
                *fractional_frames -= (blocks * BLOCK_FRAMES) as f64;
                for _ in 0..blocks {
                    let _ = backend.step_block(block_scratch);
                }
            }
        }
        #[cfg(feature = "cpal-backend")]
        ActiveAudioBackend::Cpal(_) => {}
    }
}
