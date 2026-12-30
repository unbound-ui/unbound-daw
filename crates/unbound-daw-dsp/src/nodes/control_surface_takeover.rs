use crate::BLOCK_FRAMES;
use crate::numeric_stability::sanitize_and_clamp_f64;
use crate::smoother::flush_denormal;
use crate::surface_takeover_dsp::{
    HardwareInputEvent, HardwareInputKind, MAX_SURFACE_CHANNELS, MotorFeedbackFrame, SmootherMode,
    SurfaceChannelConfig, SurfaceTakeoverBank, TakeoverMode, TakeoverTelemetry, sanitize_unit,
};

const fn fnv1a_param(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

const PARAM_TAKEOVER_MODE: u64 = fnv1a_param("takeover_mode");
const PARAM_SMOOTHER_MODE: u64 = fnv1a_param("smoother_mode");
const PARAM_SMOOTH_TAU_MS: u64 = fnv1a_param("smooth_tau_ms");
const PARAM_FEEDBACK_INTERVAL_MS: u64 = fnv1a_param("feedback_interval_ms");
const PARAM_HYSTERESIS_DEADBAND: u64 = fnv1a_param("hysteresis_deadband");
const PARAM_MASTER_TRIM_DB: u64 = fnv1a_param("master_trim_db");
const PARAM_ACTIVE_CHANNEL: u64 = fnv1a_param("active_channel");
const PARAM_HARDWARE_TARGET: u64 = fnv1a_param("hardware_target");
const PARAM_HOST_TARGET: u64 = fnv1a_param("host_target");
const PARAM_FADER_TOUCHED: u64 = fnv1a_param("fader_touched");

pub const CONTROL_SURFACE_ACTIVE_CHANNELS: usize = 9;

#[derive(Debug, Clone)]
pub struct ControlSurfaceTakeoverProcessor {
    sample_rate_hz: f64,
    config: SurfaceChannelConfig,
    bank: SurfaceTakeoverBank,
    active_channel: usize,
    master_trim_db: f64,
    scratch_values: [f64; BLOCK_FRAMES],
    scratch_feedback: [Option<MotorFeedbackFrame>; BLOCK_FRAMES],
    last_feedback: [Option<MotorFeedbackFrame>; MAX_SURFACE_CHANNELS],
    total_feedback_emitted: u64,
}

impl ControlSurfaceTakeoverProcessor {
    #[must_use]
    pub fn new(sample_rate_hz: f64) -> Self {
        let sr = if sample_rate_hz.is_finite() && sample_rate_hz >= 1_000.0 {
            sample_rate_hz
        } else {
            48_000.0
        };
        let config = SurfaceChannelConfig {
            initial_value: 0.75,
            ..SurfaceChannelConfig::default()
        };
        let bank = SurfaceTakeoverBank::new(CONTROL_SURFACE_ACTIVE_CHANNELS, config, sr);
        Self {
            sample_rate_hz: sr,
            config,
            bank,
            active_channel: 0,
            master_trim_db: 0.0,
            scratch_values: [0.75; BLOCK_FRAMES],
            scratch_feedback: [None; BLOCK_FRAMES],
            last_feedback: [None; MAX_SURFACE_CHANNELS],
            total_feedback_emitted: 0,
        }
    }

    #[inline(never)]
    #[must_use]
    pub fn new_boxed(sample_rate_hz: f64) -> Box<Self> {
        Box::new(Self::new(sample_rate_hz))
    }

    pub fn reset(&mut self) {
        self.bank = SurfaceTakeoverBank::new(
            CONTROL_SURFACE_ACTIVE_CHANNELS,
            self.config,
            self.sample_rate_hz,
        );
        self.scratch_values = [self.config.initial_value; BLOCK_FRAMES];
        self.scratch_feedback = [None; BLOCK_FRAMES];
        self.last_feedback = [None; MAX_SURFACE_CHANNELS];
        self.total_feedback_emitted = 0;
    }

    pub fn enqueue_hardware_event(&mut self, channel: usize, event: HardwareInputEvent) -> bool {
        if let Some(ch) = self.bank.channel_mut(channel) {
            ch.enqueue_event(event)
        } else {
            false
        }
    }

    pub fn set_channel_takeover_mode(&mut self, channel: usize, mode: TakeoverMode) -> bool {
        if let Some(ch) = self.bank.channel_mut(channel) {
            ch.set_takeover_mode(mode);
            true
        } else {
            false
        }
    }

    pub fn set_all_takeover_mode(&mut self, mode: TakeoverMode) {
        self.config.takeover.mode = mode;
        for idx in 0..CONTROL_SURFACE_ACTIVE_CHANNELS {
            if let Some(ch) = self.bank.channel_mut(idx) {
                ch.set_takeover_mode(mode);
            }
        }
    }

    pub fn set_enum_index_by_hash(&mut self, param_hash: u64, index: usize) -> bool {
        match param_hash {
            PARAM_TAKEOVER_MODE => {
                let mode = match index {
                    0 => TakeoverMode::Jump,
                    1 => TakeoverMode::PickUp,
                    2 => TakeoverMode::ValueScaling,
                    3 => TakeoverMode::RelativeTwosComp,
                    4 => TakeoverMode::RelativeBinaryOffset,
                    _ => TakeoverMode::RelativeSignMag,
                };
                self.set_all_takeover_mode(mode);
                true
            }
            PARAM_SMOOTHER_MODE => {
                self.config.smoother.mode = match index {
                    0 => SmootherMode::OnePole,
                    _ => SmootherMode::CriticallyDamped,
                };
                self.reset();
                true
            }
            _ => false,
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match param_hash {
            PARAM_SMOOTH_TAU_MS => {
                self.config.smoother.tau_ms = value.clamp(1.0, 200.0);
                true
            }
            PARAM_FEEDBACK_INTERVAL_MS => {
                self.config.feedback.min_interval_ms = value.clamp(2.0, 50.0);
                true
            }
            PARAM_HYSTERESIS_DEADBAND => {
                self.config.feedback.hysteresis_deadband = value.clamp(0.0, 0.05);
                true
            }
            PARAM_MASTER_TRIM_DB => {
                self.master_trim_db = value.clamp(-24.0, 12.0);
                true
            }
            PARAM_ACTIVE_CHANNEL => {
                let idx = (value.round() as isize)
                    .clamp(0, (CONTROL_SURFACE_ACTIVE_CHANNELS - 1) as isize)
                    as usize;
                self.active_channel = idx;
                true
            }
            PARAM_HARDWARE_TARGET => {
                let unit = sanitize_unit(value, self.config.initial_value);
                if let Some(ch) = self.bank.channel_mut(self.active_channel) {
                    ch.apply_event_now(HardwareInputKind::AbsoluteNormalized(unit));
                }
                true
            }
            PARAM_HOST_TARGET => {
                let unit = sanitize_unit(value, self.config.initial_value);
                if let Some(ch) = self.bank.channel_mut(self.active_channel) {
                    ch.apply_event_now(HardwareInputKind::HostTargetChanged(unit));
                }
                true
            }
            PARAM_FADER_TOUCHED => {
                let touched = value >= 0.5;
                if let Some(ch) = self.bank.channel_mut(self.active_channel) {
                    ch.apply_event_now(HardwareInputKind::TouchChanged(touched));
                }
                true
            }
            _ => false,
        }
    }

    pub fn process_range(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
        start: usize,
        end: usize,
    ) {
        let safe_end = end
            .min(in_l.len())
            .min(in_r.len())
            .min(out_l.len())
            .min(out_r.len());
        if start >= safe_end {
            return;
        }
        let trim_gain = 10.0_f64.powf(self.master_trim_db / 20.0);
        let mut cursor = start;
        while cursor < safe_end {
            let chunk = (safe_end - cursor).min(BLOCK_FRAMES);
            for ch_idx in 0..CONTROL_SURFACE_ACTIVE_CHANNELS {
                if let Some(ch) = self.bank.channel_mut(ch_idx) {
                    let emitted = ch.process_frames(
                        &[],
                        &mut self.scratch_values[..chunk],
                        &mut self.scratch_feedback[..chunk],
                    );
                    self.total_feedback_emitted =
                        self.total_feedback_emitted.saturating_add(emitted as u64);
                    for fb in self.scratch_feedback[..chunk].iter().flatten() {
                        self.last_feedback[ch_idx] = Some(*fb);
                    }
                    if ch_idx == self.active_channel {
                        for i in 0..chunk {
                            let gain = sanitize_unit(self.scratch_values[i], 0.0) * trim_gain;
                            let sl = flush_denormal(sanitize_and_clamp_f64(in_l[cursor + i], 4.0));
                            let sr = flush_denormal(sanitize_and_clamp_f64(in_r[cursor + i], 4.0));
                            out_l[cursor + i] =
                                flush_denormal(sanitize_and_clamp_f64(sl * gain, 4.0));
                            out_r[cursor + i] =
                                flush_denormal(sanitize_and_clamp_f64(sr * gain, 4.0));
                        }
                    }
                }
            }
            cursor += chunk;
        }
    }

    pub fn process_range_f32(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        start: usize,
        end: usize,
    ) {
        let safe_end = end
            .min(in_l.len())
            .min(in_r.len())
            .min(out_l.len())
            .min(out_r.len());
        if start >= safe_end {
            return;
        }
        let trim_gain = 10.0_f64.powf(self.master_trim_db / 20.0);
        let mut cursor = start;
        while cursor < safe_end {
            let chunk = (safe_end - cursor).min(BLOCK_FRAMES);
            for ch_idx in 0..CONTROL_SURFACE_ACTIVE_CHANNELS {
                if let Some(ch) = self.bank.channel_mut(ch_idx) {
                    let emitted = ch.process_frames(
                        &[],
                        &mut self.scratch_values[..chunk],
                        &mut self.scratch_feedback[..chunk],
                    );
                    self.total_feedback_emitted =
                        self.total_feedback_emitted.saturating_add(emitted as u64);
                    for fb in self.scratch_feedback[..chunk].iter().flatten() {
                        self.last_feedback[ch_idx] = Some(*fb);
                    }
                    if ch_idx == self.active_channel {
                        for i in 0..chunk {
                            let gain = sanitize_unit(self.scratch_values[i], 0.0) * trim_gain;
                            let sl = flush_denormal(sanitize_and_clamp_f64(
                                f64::from(in_l[cursor + i]),
                                4.0,
                            ));
                            let sr = flush_denormal(sanitize_and_clamp_f64(
                                f64::from(in_r[cursor + i]),
                                4.0,
                            ));
                            out_l[cursor + i] =
                                flush_denormal(sanitize_and_clamp_f64(sl * gain, 4.0)) as f32;
                            out_r[cursor + i] =
                                flush_denormal(sanitize_and_clamp_f64(sr * gain, 4.0)) as f32;
                        }
                    }
                }
            }
            cursor += chunk;
        }
    }

    pub fn process_offline_stereo(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) {
        let len = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        self.process_range(in_l, in_r, out_l, out_r, 0, len);
    }

    #[must_use]
    pub fn telemetry_snapshot(&self) -> [TakeoverTelemetry; MAX_SURFACE_CHANNELS] {
        self.bank.telemetry_snapshot()
    }

    #[must_use]
    pub const fn last_feedback_frames(
        &self,
    ) -> &[Option<MotorFeedbackFrame>; MAX_SURFACE_CHANNELS] {
        &self.last_feedback
    }

    #[must_use]
    pub const fn total_feedback_emitted(&self) -> u64 {
        self.total_feedback_emitted
    }

    #[must_use]
    pub const fn active_channel(&self) -> usize {
        self.active_channel
    }
}
