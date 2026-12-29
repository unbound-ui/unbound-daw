#[cfg(feature = "cpal-backend")]
use unbound_daw_audio::CpalBackend;
use unbound_daw_audio::{
    AudioBackend, AudioEngineController, AudioError, BridgeConfig, NullClockBackend, NullClockMode,
    create_audio_bridge,
};
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::{BLOCK_FRAMES, BlockOutput};

use crate::bridge::types::BridgeError;
use crate::config::AudioOutputMode;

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

impl ActiveAudioBackend {
    pub(crate) fn is_hardware(&self) -> bool {
        match self {
            Self::NullManual { .. } => false,
            #[cfg(feature = "cpal-backend")]
            Self::Cpal(_) => true,
        }
    }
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

pub(crate) struct InitializedAudioEngine {
    pub(crate) sample_rate: SampleRate,
    pub(crate) controller: AudioEngineController,
    pub(crate) backend: ActiveAudioBackend,
    pub(crate) notice: Option<String>,
}

fn init_null_manual_engine(
    sample_rate: SampleRate,
    notice: Option<String>,
) -> Result<InitializedAudioEngine, BridgeError> {
    let (controller, processor) = create_audio_bridge(sample_rate, BridgeConfig::standard());
    let mut null_backend = NullClockBackend::new(NullClockMode::ManualStep, processor);
    null_backend.start()?;
    Ok(InitializedAudioEngine {
        sample_rate,
        controller,
        backend: ActiveAudioBackend::NullManual {
            backend: null_backend,
            block_scratch: Box::new(BlockOutput::zeroed()),
            fractional_frames: 0.0,
        },
        notice,
    })
}

#[cfg(feature = "cpal-backend")]
fn try_init_cpal_engine(
    preferred_sample_rate: SampleRate,
) -> Result<InitializedAudioEngine, AudioError> {
    let device_cfg = CpalBackend::probe_default_output_config(preferred_sample_rate)?;
    let (controller, processor) =
        create_audio_bridge(device_cfg.sample_rate, BridgeConfig::standard());
    let mut cpal = CpalBackend::new(processor);
    cpal.start()?;
    Ok(InitializedAudioEngine {
        sample_rate: device_cfg.sample_rate,
        controller,
        backend: ActiveAudioBackend::Cpal(cpal),
        notice: None,
    })
}

pub(crate) fn init_audio_engine(
    mode: AudioOutputMode,
    preferred_sample_rate: SampleRate,
) -> Result<InitializedAudioEngine, BridgeError> {
    match mode {
        AudioOutputMode::NullManual => init_null_manual_engine(preferred_sample_rate, None),
        AudioOutputMode::Hardware => {
            #[cfg(feature = "cpal-backend")]
            {
                try_init_cpal_engine(preferred_sample_rate).map_err(BridgeError::Audio)
            }
            #[cfg(not(feature = "cpal-backend"))]
            {
                let _ = preferred_sample_rate;
                Err(BridgeError::Audio(AudioError::NoOutputDevice))
            }
        }
        AudioOutputMode::Auto => {
            #[cfg(feature = "cpal-backend")]
            {
                match try_init_cpal_engine(preferred_sample_rate) {
                    Ok(engine) => Ok(engine),
                    Err(err) => {
                        eprintln!("音频硬件输出初始化失败，已切换为静音虚拟时钟模式：{err}");
                        let notice = "未检测到可用音频输出设备，当前为静音模式".to_string();
                        init_null_manual_engine(preferred_sample_rate, Some(notice))
                    }
                }
            }
            #[cfg(not(feature = "cpal-backend"))]
            {
                let notice = "当前构建未启用系统音频输出，当前为静音模式".to_string();
                init_null_manual_engine(preferred_sample_rate, Some(notice))
            }
        }
    }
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
