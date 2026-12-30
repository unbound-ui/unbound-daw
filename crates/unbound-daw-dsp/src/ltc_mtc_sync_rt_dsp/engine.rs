pub const DMX_FRAME_SIZE: usize = 512;
pub const DMX_TARGET_HZ: f32 = 44.0;

const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;
const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
const MAX_SAMPLE_RATE_HZ: f32 = 768_000.0;
const DEFAULT_GAMMA: f32 = 1.0;
const MIN_GAMMA: f32 = 0.1;
const MAX_GAMMA: f32 = 8.0;
const DEFAULT_THRESHOLD: f32 = 0.25;
const MIN_THRESHOLD: f32 = 0.001;
const MAX_THRESHOLD: f32 = 1.0;
const HYSTERESIS_REARM_RATIO: f32 = 0.65;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspFadeCurve {
    Linear,
    SCurve,
    Exponential,
    Logarithmic,
    Snap,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DimmerReactiveConfig {
    pub sample_rate_hz: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub transient_threshold: f32,
    pub gamma: f32,
    pub floor_u8: u8,
    pub ceiling_u8: u8,
}

impl Default for DimmerReactiveConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            attack_ms: 4.0,
            release_ms: 60.0,
            transient_threshold: DEFAULT_THRESHOLD,
            gamma: DEFAULT_GAMMA,
            floor_u8: 0,
            ceiling_u8: u8::MAX,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DmxFrameMetrics {
    pub frame_seq: u64,
    pub active_channels: u16,
    pub changed_slots: u16,
    pub transient_triggered: bool,
    pub peak_dimmer_u8: u8,
}

pub struct ShowDmxFrameEngine {
    sample_rate_hz: f32,
    samples_per_frame: f32,
    phase_acc: f32,
    env_state: f32,
    prev_env: f32,
    frame_seq: u64,
    gamma_lut: [u8; 256],
    current_frame: [u8; DMX_FRAME_SIZE],
    prev_frame: [u8; DMX_FRAME_SIZE],
    transient_armed: bool,
    transient_latched: bool,
}

fn sanitize_sample_rate(sample_rate_hz: f32) -> f32 {
    if sample_rate_hz.is_finite() && sample_rate_hz > 0.0 {
        sample_rate_hz.clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ)
    } else {
        DEFAULT_SAMPLE_RATE_HZ
    }
}

fn sanitize_gamma(gamma: f32) -> f32 {
    if gamma.is_finite() && gamma > 0.0 {
        gamma.clamp(MIN_GAMMA, MAX_GAMMA)
    } else {
        DEFAULT_GAMMA
    }
}

fn sanitize_threshold(threshold: f32) -> f32 {
    if threshold.is_finite() && threshold > 0.0 {
        threshold.clamp(MIN_THRESHOLD, MAX_THRESHOLD)
    } else {
        DEFAULT_THRESHOLD
    }
}

fn smoothing_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    if !time_ms.is_finite() || time_ms <= 0.0 {
        return 0.0;
    }
    let samples = time_ms * 0.001 * sample_rate_hz;
    if samples <= 0.0 {
        0.0
    } else {
        (-1.0 / samples).exp().clamp(0.0, 1.0)
    }
}

fn build_gamma_lut(gamma: f32) -> [u8; 256] {
    let safe_gamma = sanitize_gamma(gamma);
    let mut lut = [0_u8; 256];
    let mut idx = 0_usize;
    while idx < 256 {
        let x = idx as f32 / 255.0;
        let y = (x.powf(safe_gamma) * 255.0).round().clamp(0.0, 255.0);
        lut[idx] = y as u8;
        idx += 1;
    }
    lut
}

impl ShowDmxFrameEngine {
    pub fn new(config: DimmerReactiveConfig) -> Self {
        let sample_rate_hz = sanitize_sample_rate(config.sample_rate_hz);
        Self {
            sample_rate_hz,
            samples_per_frame: sample_rate_hz / DMX_TARGET_HZ,
            phase_acc: 0.0,
            env_state: 0.0,
            prev_env: 0.0,
            frame_seq: 0,
            gamma_lut: build_gamma_lut(config.gamma),
            current_frame: [0_u8; DMX_FRAME_SIZE],
            prev_frame: [0_u8; DMX_FRAME_SIZE],
            transient_armed: true,
            transient_latched: false,
        }
    }

    pub fn reset(&mut self) {
        self.phase_acc = 0.0;
        self.env_state = 0.0;
        self.prev_env = 0.0;
        self.frame_seq = 0;
        self.current_frame = [0_u8; DMX_FRAME_SIZE];
        self.prev_frame = [0_u8; DMX_FRAME_SIZE];
        self.transient_armed = true;
        self.transient_latched = false;
    }

    pub fn set_gamma(&mut self, gamma: f32) {
        self.gamma_lut = build_gamma_lut(gamma);
    }

    pub fn interpolate_fade(from: u8, to: u8, progress_01: f32, curve: DspFadeCurve) -> u8 {
        if !progress_01.is_finite() {
            return from;
        }
        let t = progress_01.clamp(0.0, 1.0);
        if t <= 0.0 {
            return from;
        }
        if t >= 1.0 {
            return to;
        }
        let shaped = match curve {
            DspFadeCurve::Linear => t,
            DspFadeCurve::SCurve => t * t * (3.0 - 2.0 * t),
            DspFadeCurve::Exponential => t * t,
            DspFadeCurve::Logarithmic => t.sqrt(),
            DspFadeCurve::Snap => {
                if t < 0.5 {
                    0.0
                } else {
                    1.0
                }
            }
        };
        let value = from as f32 + (to as f32 - from as f32) * shaped;
        value.round().clamp(0.0, 255.0) as u8
    }

    pub fn process_audio_block(
        &mut self,
        mono_samples: &[f32],
        config: DimmerReactiveConfig,
    ) -> Option<DmxFrameMetrics> {
        let sample_rate_hz = sanitize_sample_rate(config.sample_rate_hz);
        if (sample_rate_hz - self.sample_rate_hz).abs() > f32::EPSILON {
            self.sample_rate_hz = sample_rate_hz;
            self.samples_per_frame = sample_rate_hz / DMX_TARGET_HZ;
        }
        let attack_coeff = smoothing_coeff(config.attack_ms, self.sample_rate_hz);
        let release_coeff = smoothing_coeff(config.release_ms, self.sample_rate_hz);
        let threshold = sanitize_threshold(config.transient_threshold);
        let rearm_threshold = threshold * HYSTERESIS_REARM_RATIO;
        let floor = config.floor_u8.min(config.ceiling_u8);
        let ceiling = config.floor_u8.max(config.ceiling_u8);
        let span = (ceiling - floor) as f32;

        let mut emitted = None;
        for &sample in mono_samples {
            let rect = if sample.is_finite() {
                sample.abs().min(1.0)
            } else {
                0.0
            };
            self.prev_env = self.env_state;
            let coeff = if rect > self.env_state {
                attack_coeff
            } else {
                release_coeff
            };
            self.env_state = rect + coeff * (self.env_state - rect);

            if self.transient_armed {
                if self.env_state >= threshold {
                    self.transient_armed = false;
                    self.transient_latched = true;
                }
            } else if self.env_state <= rearm_threshold {
                self.transient_armed = true;
            }

            self.phase_acc += 1.0;
            if self.phase_acc >= self.samples_per_frame {
                self.phase_acc -= self.samples_per_frame;
                self.frame_seq = self.frame_seq.wrapping_add(1);
                let env_idx = (self.env_state.clamp(0.0, 1.0) * 255.0).round() as usize;
                let lut_value = self.gamma_lut[env_idx.min(255)];
                let dimmer = (floor as f32 + (lut_value as f32 / 255.0) * span)
                    .round()
                    .clamp(0.0, 255.0) as u8;

                let mut active_channels = 0_u16;
                let mut changed_slots = 0_u16;
                let mut peak_dimmer = dimmer;
                let mut idx = 0_usize;
                while idx < DMX_FRAME_SIZE {
                    let cur = self.current_frame[idx];
                    if cur > 0 {
                        active_channels += 1;
                    }
                    if cur != self.prev_frame[idx] {
                        changed_slots += 1;
                    }
                    if cur > peak_dimmer {
                        peak_dimmer = cur;
                    }
                    idx += 1;
                }
                self.prev_frame = self.current_frame;
                emitted = Some(DmxFrameMetrics {
                    frame_seq: self.frame_seq,
                    active_channels,
                    changed_slots,
                    transient_triggered: self.transient_latched,
                    peak_dimmer_u8: peak_dimmer,
                });
                self.transient_latched = false;
            }
        }
        emitted
    }

    pub fn current_frame(&self) -> &[u8; DMX_FRAME_SIZE] {
        &self.current_frame
    }

    pub fn apply_channel_target(&mut self, channel_idx: usize, target_u8: u8) {
        if let Some(slot) = self.current_frame.get_mut(channel_idx) {
            *slot = target_u8;
        }
    }
}
