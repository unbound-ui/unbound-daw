use crate::adaptive_music_rt_dsp::config::{
    ADAPTIVE_MAX_ACTIVE_STINGERS, ADAPTIVE_MAX_STINGER_SLOTS, MAX_STINGER_DUCK_DB,
    MIN_STINGER_DUCK_DB, StingerDuckConfig, db_to_linear_f64, sanitize_sample_f64,
};
use crate::adaptive_music_rt_dsp::error::AdaptiveDspError;
use crate::smoother::ParamSmoother;

#[derive(Debug, Clone)]
pub struct StingerBuffer {
    left: Vec<f32>,
    right: Vec<f32>,
    duck_config: StingerDuckConfig,
}

impl StingerBuffer {
    fn empty() -> Self {
        Self {
            left: Vec::new(),
            right: Vec::new(),
            duck_config: StingerDuckConfig::default(),
        }
    }

    #[inline]
    fn len(&self) -> usize {
        self.left.len()
    }

    #[inline]
    fn is_empty(&self) -> bool {
        self.left.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ActiveStingerVoice {
    active: bool,
    stinger_slot: usize,
    playhead: usize,
    gain: f64,
    duck_db: f32,
    start_order: u64,
}

impl ActiveStingerVoice {
    const INACTIVE: Self = Self {
        active: false,
        stinger_slot: 0,
        playhead: 0,
        gain: 1.0,
        duck_db: 0.0,
        start_order: 0,
    };
}

#[derive(Debug, Clone)]
pub struct StingerPool {
    buffers: [StingerBuffer; ADAPTIVE_MAX_STINGER_SLOTS],
    voices: [ActiveStingerVoice; ADAPTIVE_MAX_ACTIVE_STINGERS],
    next_start_order: u64,
}

impl StingerPool {
    pub fn new() -> Self {
        Self {
            buffers: std::array::from_fn(|_| StingerBuffer::empty()),
            voices: [ActiveStingerVoice::INACTIVE; ADAPTIVE_MAX_ACTIVE_STINGERS],
            next_start_order: 1,
        }
    }

    pub fn reset(&mut self, duck_smoother: &mut ParamSmoother) {
        self.voices = [ActiveStingerVoice::INACTIVE; ADAPTIVE_MAX_ACTIVE_STINGERS];
        self.next_start_order = 1;
        duck_smoother.reset(1.0);
    }

    pub fn stop_all(&mut self, duck_smoother: &mut ParamSmoother) {
        self.voices = [ActiveStingerVoice::INACTIVE; ADAPTIVE_MAX_ACTIVE_STINGERS];
        duck_smoother.set_target(1.0);
    }

    pub fn load_buffer(
        &mut self,
        stinger_slot: usize,
        left: &[f32],
        right: &[f32],
    ) -> Result<(), AdaptiveDspError> {
        if stinger_slot >= ADAPTIVE_MAX_STINGER_SLOTS {
            return Err(AdaptiveDspError::StingerSlotOutOfRange {
                slot: stinger_slot,
                max: ADAPTIVE_MAX_STINGER_SLOTS,
            });
        }
        if left.len() != right.len() {
            return Err(AdaptiveDspError::ChannelLengthMismatch {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        if left.is_empty() {
            return Err(AdaptiveDspError::EmptyAudioBuffer);
        }
        self.buffers[stinger_slot].left = left.to_vec();
        self.buffers[stinger_slot].right = right.to_vec();
        Ok(())
    }

    pub fn set_duck_config(
        &mut self,
        stinger_slot: usize,
        duck_config: StingerDuckConfig,
    ) -> Result<(), AdaptiveDspError> {
        if stinger_slot >= ADAPTIVE_MAX_STINGER_SLOTS {
            return Err(AdaptiveDspError::StingerSlotOutOfRange {
                slot: stinger_slot,
                max: ADAPTIVE_MAX_STINGER_SLOTS,
            });
        }
        if !duck_config.duck_db.is_finite()
            || !(MIN_STINGER_DUCK_DB..=MAX_STINGER_DUCK_DB).contains(&duck_config.duck_db)
        {
            return Err(AdaptiveDspError::InvalidParameterValue {
                name: "duck_db",
                value: duck_config.duck_db,
            });
        }
        self.buffers[stinger_slot].duck_config = duck_config;
        Ok(())
    }

    #[inline]
    pub fn trigger(&mut self, stinger_slot: usize, requested_gain: f32) -> bool {
        if stinger_slot >= ADAPTIVE_MAX_STINGER_SLOTS || self.buffers[stinger_slot].is_empty() {
            return false;
        }
        let cfg = self.buffers[stinger_slot].duck_config;
        if !cfg.allow_retrigger
            && self
                .voices
                .iter()
                .any(|v| v.active && v.stinger_slot == stinger_slot)
        {
            return false;
        }

        let gain = if requested_gain.is_finite() && requested_gain > 0.0 {
            f64::from(requested_gain.clamp(0.0, 2.0))
        } else {
            1.0
        };

        let mut target_idx: Option<usize> = None;
        for (idx, voice) in self.voices.iter().enumerate() {
            if !voice.active {
                target_idx = Some(idx);
                break;
            }
        }
        let slot_idx = match target_idx {
            Some(idx) => idx,
            None => {
                let mut oldest_idx = 0_usize;
                let mut oldest_order = u64::MAX;
                for (idx, voice) in self.voices.iter().enumerate() {
                    if voice.start_order < oldest_order {
                        oldest_order = voice.start_order;
                        oldest_idx = idx;
                    }
                }
                oldest_idx
            }
        };

        let order = self.next_start_order;
        self.next_start_order = self.next_start_order.saturating_add(1);
        self.voices[slot_idx] = ActiveStingerVoice {
            active: true,
            stinger_slot,
            playhead: 0,
            gain,
            duck_db: cfg.duck_db,
            start_order: order,
        };
        true
    }

    #[inline]
    pub fn process_sample(&mut self, duck_smoother: &mut ParamSmoother) -> (f64, f64, f64, u8) {
        let mut sum_l = 0.0_f64;
        let mut sum_r = 0.0_f64;
        let mut active_count = 0_u8;
        let mut deepest_duck_db = 0.0_f32;

        for voice in &mut self.voices {
            if !voice.active {
                continue;
            }
            let buf = &self.buffers[voice.stinger_slot];
            if voice.playhead >= buf.len() {
                voice.active = false;
                continue;
            }
            let sl = sanitize_sample_f64(f64::from(buf.left[voice.playhead]));
            let sr = sanitize_sample_f64(f64::from(buf.right[voice.playhead]));
            sum_l += sl * voice.gain;
            sum_r += sr * voice.gain;
            active_count = active_count.saturating_add(1);
            if voice.duck_db < deepest_duck_db {
                deepest_duck_db = voice.duck_db;
            }
            voice.playhead += 1;
            if voice.playhead >= buf.len() {
                voice.active = false;
            }
        }

        let target_duck_linear = if active_count > 0 {
            db_to_linear_f64(deepest_duck_db.clamp(MIN_STINGER_DUCK_DB, MAX_STINGER_DUCK_DB))
        } else {
            1.0
        };
        duck_smoother.set_target(target_duck_linear);
        let duck_linear = sanitize_sample_f64(duck_smoother.next()).clamp(0.0, 1.0);
        (
            sanitize_sample_f64(sum_l),
            sanitize_sample_f64(sum_r),
            duck_linear,
            active_count,
        )
    }

    #[inline]
    pub fn active_count(&self) -> u8 {
        self.voices.iter().filter(|v| v.active).count() as u8
    }
}

impl Default for StingerPool {
    fn default() -> Self {
        Self::new()
    }
}
