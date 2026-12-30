use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const BAND_CENTERS_HZ: [f64; 6] = [125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0];

pub const MIN_SAMPLE_RATE: u32 = 8_000;
pub const MAX_SAMPLE_RATE: u32 = 384_000;
pub const MAX_IR_DURATION_S: f64 = 20.0;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum AcousticSynthError {
    #[error("invalid sample rate: {0}")]
    InvalidSampleRate(u32),
    #[error("invalid duration: {0}")]
    InvalidDuration(f64),
    #[error("invalid room dimension: {0}")]
    InvalidRoomDimension(&'static str),
    #[error("invalid absorption coefficient at wall {wall}, band {band}: {value}")]
    InvalidAbsorption {
        wall: usize,
        band: usize,
        value: f64,
    },
    #[error("invalid sculpt parameter: {0}")]
    InvalidSculptParam(&'static str),
    #[error("invalid impulse response buffer: {0}")]
    InvalidIrBuffer(&'static str),
    #[error("invalid sweep configuration: {0}")]
    InvalidSweepConfig(&'static str),
    #[error("silent impulse response cannot be analyzed")]
    SilentImpulseResponse,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EnvelopeNode {
    pub time_norm: f64,
    pub value_norm: f64,
    pub curve: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IrSculptParams {
    pub pre_delay_ms: f64,
    pub time_stretch_ratio: f64,
    pub reverse: bool,
    pub early_late_split_ms: f64,
    pub early_gain_db: f64,
    pub late_gain_db: f64,
    pub stereo_width_pct: f64,
    pub high_cut_hz: f64,
    pub low_cut_hz: f64,
    pub amp_envelope: Vec<EnvelopeNode>,
    pub filter_envelope: Vec<EnvelopeNode>,
}

impl Default for IrSculptParams {
    fn default() -> Self {
        Self {
            pre_delay_ms: 0.0,
            time_stretch_ratio: 1.0,
            reverse: false,
            early_late_split_ms: 80.0,
            early_gain_db: 0.0,
            late_gain_db: 0.0,
            stereo_width_pct: 100.0,
            high_cut_hz: 20_000.0,
            low_cut_hz: 20.0,
            amp_envelope: vec![
                EnvelopeNode {
                    time_norm: 0.0,
                    value_norm: 1.0,
                    curve: 0.0,
                },
                EnvelopeNode {
                    time_norm: 1.0,
                    value_norm: 1.0,
                    curve: 0.0,
                },
            ],
            filter_envelope: vec![
                EnvelopeNode {
                    time_norm: 0.0,
                    value_norm: 1.0,
                    curve: 0.0,
                },
                EnvelopeNode {
                    time_norm: 1.0,
                    value_norm: 1.0,
                    curve: 0.0,
                },
            ],
        }
    }
}

impl IrSculptParams {
    pub fn sample_envelope(nodes: &[EnvelopeNode], time_norm: f64) -> f64 {
        if nodes.is_empty() {
            return 1.0;
        }
        let t = if time_norm.is_finite() {
            time_norm.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if nodes.len() == 1 {
            return nodes[0].value_norm.clamp(0.0, 1.0);
        }
        if t <= nodes[0].time_norm {
            return nodes[0].value_norm.clamp(0.0, 1.0);
        }
        let last_idx = nodes.len() - 1;
        if t >= nodes[last_idx].time_norm {
            return nodes[last_idx].value_norm.clamp(0.0, 1.0);
        }
        for pair in nodes.windows(2) {
            let a = pair[0];
            let b = pair[1];
            if t >= a.time_norm && t <= b.time_norm {
                let span = b.time_norm - a.time_norm;
                if span <= 1e-12 {
                    return b.value_norm.clamp(0.0, 1.0);
                }
                let local_t = ((t - a.time_norm) / span).clamp(0.0, 1.0);
                let exp = 2.0_f64.powf(a.curve.clamp(-4.0, 4.0));
                let curved = local_t.powf(exp);
                let val = a.value_norm + (b.value_norm - a.value_norm) * curved;
                return val.clamp(0.0, 1.0);
            }
        }
        nodes[last_idx].value_norm.clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SurfaceAbsorption6Band {
    pub bands_hz: [f64; 6],
    pub alpha: [f64; 6],
}

impl SurfaceAbsorption6Band {
    pub fn uniform(alpha: f64) -> Self {
        let clamped = alpha.clamp(0.001, 0.999);
        Self {
            bands_hz: BAND_CENTERS_HZ,
            alpha: [clamped; 6],
        }
    }

    pub fn from_alpha(alpha: [f64; 6]) -> Self {
        Self {
            bands_hz: BAND_CENTERS_HZ,
            alpha,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AcousticRoomSpec {
    pub length_m: f64,
    pub width_m: f64,
    pub height_m: f64,
    pub source_pos_m: [f64; 3],
    pub listener_pos_m: [f64; 3],
    pub listener_ear_spacing_m: f64,
    pub walls: [SurfaceAbsorption6Band; 6],
    pub air_absorption_scale: f64,
    pub diffusion_pct: f64,
    pub seed: u64,
}

impl Default for AcousticRoomSpec {
    fn default() -> Self {
        let wood_wall = SurfaceAbsorption6Band::from_alpha([0.14, 0.12, 0.10, 0.11, 0.13, 0.16]);
        let ceiling = SurfaceAbsorption6Band::from_alpha([0.12, 0.11, 0.10, 0.12, 0.15, 0.18]);
        let floor = SurfaceAbsorption6Band::from_alpha([0.18, 0.20, 0.24, 0.28, 0.32, 0.35]);
        Self {
            length_m: 26.0,
            width_m: 16.0,
            height_m: 12.0,
            source_pos_m: [6.0, 8.0, 1.8],
            listener_pos_m: [16.0, 8.0, 1.5],
            listener_ear_spacing_m: 0.21,
            walls: [wood_wall, wood_wall, wood_wall, wood_wall, ceiling, floor],
            air_absorption_scale: 1.0,
            diffusion_pct: 75.0,
            seed: 0x51A0_2026_u64,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrueStereoIrBuffer {
    pub sample_rate: u32,
    pub frame_count: usize,
    pub ll: Vec<f32>,
    pub lr: Vec<f32>,
    pub rl: Vec<f32>,
    pub rr: Vec<f32>,
}

impl TrueStereoIrBuffer {
    pub fn validate(&self) -> Result<(), AcousticSynthError> {
        if self.sample_rate < MIN_SAMPLE_RATE || self.sample_rate > MAX_SAMPLE_RATE {
            return Err(AcousticSynthError::InvalidSampleRate(self.sample_rate));
        }
        if self.frame_count == 0 {
            return Err(AcousticSynthError::InvalidIrBuffer("frame_count is zero"));
        }
        if self.ll.len() != self.frame_count
            || self.lr.len() != self.frame_count
            || self.rl.len() != self.frame_count
            || self.rr.len() != self.frame_count
        {
            return Err(AcousticSynthError::InvalidIrBuffer(
                "channel lengths do not match frame_count",
            ));
        }
        Ok(())
    }

    pub fn from_mono(sample_rate: u32, mono: Vec<f32>) -> Result<Self, AcousticSynthError> {
        let frame_count = mono.len();
        let zeros = vec![0.0_f32; frame_count];
        let buf = Self {
            sample_rate,
            frame_count,
            ll: mono.clone(),
            lr: zeros.clone(),
            rl: zeros,
            rr: mono,
        };
        buf.validate()?;
        Ok(buf)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Iso3382Metrics {
    pub rt60_t20_s: f64,
    pub rt60_t30_s: f64,
    pub edt_s: f64,
    pub clarity_c80_db: f64,
    pub definition_d50_pct: f64,
    pub center_time_ts_ms: f64,
    pub band_rt60_s: [f64; 6],
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SweepConfig {
    pub sample_rate: u32,
    pub duration_s: f64,
    pub start_hz: f64,
    pub end_hz: f64,
    pub fade_ms: f64,
}

impl Default for SweepConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000,
            duration_s: 3.0,
            start_hz: 20.0,
            end_hz: 20_000.0,
            fade_ms: 15.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WaterfallSlice {
    pub time_ms: f64,
    pub band_db: [f32; 32],
}
