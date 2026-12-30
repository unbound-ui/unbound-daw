use crate::expression_map_rt_dsp::event_ring::{
    CC_EXPRESSION, CC_MODULATION, CC_VIBRATO, MIDI_CHANNEL_COUNT, clamp_midi_channel,
    clamp_midi_data,
};
use crate::smoother::{ParamSmoother, flush_denormal};

pub const MIN_SMOOTH_TAU_MS: f64 = 2.0;
pub const MAX_SMOOTH_TAU_MS: f64 = 50.0;
pub const DEFAULT_SMOOTH_TAU_MS: f64 = 12.0;
pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
pub const DEFAULT_CC1_NORM: f64 = 0.5;
pub const DEFAULT_CC11_NORM: f64 = 1.0;
pub const DEFAULT_CC21_NORM: f64 = 0.0;
pub const DENORMAL_FLUSH_F32: f32 = 1e-18_f32;

#[inline]
pub fn sanitize_unit_f64(value: f64, fallback: f64) -> f64 {
    if !value.is_finite() {
        return flush_denormal(fallback.clamp(0.0, 1.0));
    }
    flush_denormal(value.clamp(0.0, 1.0))
}

#[inline]
pub fn flush_denormal_f32(value: f32) -> f32 {
    if !value.is_finite() || value.is_subnormal() || value.abs() < DENORMAL_FLUSH_F32 {
        0.0_f32
    } else {
        value
    }
}

#[inline]
pub fn sanitize_unit_f32(value: f64) -> f32 {
    let clamped = sanitize_unit_f64(value, 0.0);
    flush_denormal_f32((clamped as f32).clamp(0.0_f32, 1.0_f32))
}

#[inline]
pub fn midi_cc_to_norm(value: u8) -> f64 {
    let clamped = clamp_midi_data(value);
    flush_denormal((clamped as f64) / 127.0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CcSmootherConfig {
    pub sample_rate_hz: f64,
    pub cc1_tau_ms: f64,
    pub cc11_tau_ms: f64,
    pub cc21_tau_ms: f64,
}

impl Default for CcSmootherConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            cc1_tau_ms: DEFAULT_SMOOTH_TAU_MS,
            cc11_tau_ms: 10.0,
            cc21_tau_ms: 15.0,
        }
    }
}

impl CcSmootherConfig {
    pub fn sanitized(self) -> Self {
        let sr = if self.sample_rate_hz.is_finite() {
            self.sample_rate_hz
                .clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ)
        } else {
            48_000.0
        };
        let clamp_tau = |tau: f64, fallback: f64| -> f64 {
            if tau.is_finite() {
                tau.clamp(MIN_SMOOTH_TAU_MS, MAX_SMOOTH_TAU_MS)
            } else {
                fallback
            }
        };
        Self {
            sample_rate_hz: sr,
            cc1_tau_ms: clamp_tau(self.cc1_tau_ms, DEFAULT_SMOOTH_TAU_MS),
            cc11_tau_ms: clamp_tau(self.cc11_tau_ms, 10.0),
            cc21_tau_ms: clamp_tau(self.cc21_tau_ms, 15.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CcSampleTriple {
    pub cc1: f32,
    pub cc11: f32,
    pub cc21: f32,
}

impl Default for CcSampleTriple {
    fn default() -> Self {
        Self {
            cc1: DEFAULT_CC1_NORM as f32,
            cc11: DEFAULT_CC11_NORM as f32,
            cc21: DEFAULT_CC21_NORM as f32,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelCcState {
    cc1: ParamSmoother,
    cc11: ParamSmoother,
    cc21: ParamSmoother,
    raw_cc1: u8,
    raw_cc11: u8,
    raw_cc21: u8,
    active_slot_id: u32,
}

impl ChannelCcState {
    pub fn new(config: CcSmootherConfig) -> Self {
        let cfg = config.sanitized();
        Self {
            cc1: ParamSmoother::new(DEFAULT_CC1_NORM, cfg.cc1_tau_ms, cfg.sample_rate_hz),
            cc11: ParamSmoother::new(DEFAULT_CC11_NORM, cfg.cc11_tau_ms, cfg.sample_rate_hz),
            cc21: ParamSmoother::new(DEFAULT_CC21_NORM, cfg.cc21_tau_ms, cfg.sample_rate_hz),
            raw_cc1: 64,
            raw_cc11: 127,
            raw_cc21: 0,
            active_slot_id: 0,
        }
    }

    pub fn reset(&mut self) {
        self.cc1.reset(DEFAULT_CC1_NORM);
        self.cc11.reset(DEFAULT_CC11_NORM);
        self.cc21.reset(DEFAULT_CC21_NORM);
        self.raw_cc1 = 64;
        self.raw_cc11 = 127;
        self.raw_cc21 = 0;
        self.active_slot_id = 0;
    }

    pub fn set_cc_midi(&mut self, controller: u8, value: u8) -> bool {
        let clamped_val = clamp_midi_data(value);
        let norm = midi_cc_to_norm(clamped_val);
        match clamp_midi_data(controller) {
            CC_MODULATION => {
                self.raw_cc1 = clamped_val;
                self.cc1.set_target(norm);
                true
            }
            CC_EXPRESSION => {
                self.raw_cc11 = clamped_val;
                self.cc11.set_target(norm);
                true
            }
            CC_VIBRATO => {
                self.raw_cc21 = clamped_val;
                self.cc21.set_target(norm);
                true
            }
            _ => false,
        }
    }

    pub fn set_target_norm(&mut self, controller: u8, normalized: f64) -> bool {
        if !normalized.is_finite() {
            return false;
        }
        let clean = sanitize_unit_f64(normalized, 0.0);
        let midi_val = (clean * 127.0).round().clamp(0.0, 127.0) as u8;
        match clamp_midi_data(controller) {
            CC_MODULATION => {
                self.raw_cc1 = midi_val;
                self.cc1.set_target(clean);
                true
            }
            CC_EXPRESSION => {
                self.raw_cc11 = midi_val;
                self.cc11.set_target(clean);
                true
            }
            CC_VIBRATO => {
                self.raw_cc21 = midi_val;
                self.cc21.set_target(clean);
                true
            }
            _ => false,
        }
    }

    pub const fn active_slot_id(&self) -> u32 {
        self.active_slot_id
    }

    pub fn set_active_slot_id(&mut self, slot_id: u32) {
        self.active_slot_id = slot_id;
    }

    pub const fn raw_cc_values(&self) -> (u8, u8, u8) {
        (self.raw_cc1, self.raw_cc11, self.raw_cc21)
    }

    #[inline]
    pub fn next_sample(&mut self) -> CcSampleTriple {
        let v1 = flush_denormal(self.cc1.next());
        let v11 = flush_denormal(self.cc11.next());
        let v21 = flush_denormal(self.cc21.next());
        CcSampleTriple {
            cc1: sanitize_unit_f32(v1),
            cc11: sanitize_unit_f32(v11),
            cc21: sanitize_unit_f32(v21),
        }
    }

    pub fn current_triple(&self) -> CcSampleTriple {
        CcSampleTriple {
            cc1: sanitize_unit_f32(self.cc1.current()),
            cc11: sanitize_unit_f32(self.cc11.current()),
            cc21: sanitize_unit_f32(self.cc21.current()),
        }
    }
}

#[derive(Debug, Clone)]
pub struct MultiChannelCcBank {
    channels: [ChannelCcState; MIDI_CHANNEL_COUNT],
}

impl MultiChannelCcBank {
    pub fn new(config: CcSmootherConfig) -> Self {
        let initial = ChannelCcState::new(config);
        Self {
            channels: [initial; MIDI_CHANNEL_COUNT],
        }
    }

    pub fn reset(&mut self) {
        for ch in &mut self.channels {
            ch.reset();
        }
    }

    pub fn channel(&self, channel: u8) -> &ChannelCcState {
        &self.channels[clamp_midi_channel(channel) as usize]
    }

    pub fn channel_mut(&mut self, channel: u8) -> &mut ChannelCcState {
        &mut self.channels[clamp_midi_channel(channel) as usize]
    }

    pub fn set_cc_midi(&mut self, channel: u8, controller: u8, value: u8) -> bool {
        self.channel_mut(channel).set_cc_midi(controller, value)
    }

    pub fn set_target_norm(&mut self, channel: u8, controller: u8, normalized: f64) -> bool {
        self.channel_mut(channel)
            .set_target_norm(controller, normalized)
    }

    pub fn set_active_slot(&mut self, channel: u8, slot_id: u32) {
        self.channel_mut(channel).set_active_slot_id(slot_id);
    }

    pub fn active_slots(&self) -> [u32; MIDI_CHANNEL_COUNT] {
        let mut out = [0_u32; MIDI_CHANNEL_COUNT];
        for (idx, ch) in self.channels.iter().enumerate() {
            out[idx] = ch.active_slot_id();
        }
        out
    }
}
