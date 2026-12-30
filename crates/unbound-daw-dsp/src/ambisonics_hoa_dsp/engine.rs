use serde::{Deserialize, Serialize};

use crate::smoother::ParamSmoother;

use super::error::AmbisonicsHoaError;
use super::harmonics::{
    HOA3_CHANNEL_COUNT, HoaOrder, SphericalDirection, encode_hoa_gains, sanitize_f32, sanitize_f64,
};
use super::rotation::{HoaRotationAngles, HoaRotationMatrix};
use super::vbap::{HoaDecodeMode, MAX_SPEAKERS, VbapSpeakerDecoder};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HoaEngineConfig {
    pub order: HoaOrder,
    pub decode_mode: HoaDecodeMode,
    pub sample_rate_hz: f64,
    pub smoothing_tau_ms: f64,
}

impl Default for HoaEngineConfig {
    fn default() -> Self {
        Self {
            order: HoaOrder::Third,
            decode_mode: HoaDecodeMode::AllRad,
            sample_rate_hz: 48_000.0,
            smoothing_tau_ms: 10.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HoaSourceParams {
    pub direction: SphericalDirection,
    pub spread: f64,
    pub gain: f64,
}

impl Default for HoaSourceParams {
    fn default() -> Self {
        Self {
            direction: SphericalDirection::new(0.0, 0.0),
            spread: 0.0,
            gain: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoaTelemetrySnapshot {
    pub order: HoaOrder,
    pub speaker_count: usize,
    pub hoa_rms: [f32; HOA3_CHANNEL_COUNT],
    pub speaker_rms: [f32; MAX_SPEAKERS],
    pub total_hoa_energy: f64,
    pub total_speaker_energy: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HoaOfflineRenderOutput {
    pub hoa_frames: Vec<[f32; HOA3_CHANNEL_COUNT]>,
    pub speaker_frames: Vec<[f32; MAX_SPEAKERS]>,
    pub telemetry: HoaTelemetrySnapshot,
}

#[derive(Debug, Clone)]
pub struct AmbisonicsHoaEngine {
    order: HoaOrder,
    decoder: VbapSpeakerDecoder,
    gain_smoothers: [ParamSmoother; HOA3_CHANNEL_COUNT],
    yaw_smoother: ParamSmoother,
    pitch_smoother: ParamSmoother,
    roll_smoother: ParamSmoother,
    cached_angles: HoaRotationAngles,
    cached_rotation: HoaRotationMatrix,
    instant_smoothing: bool,
}

impl AmbisonicsHoaEngine {
    pub fn new(
        config: HoaEngineConfig,
        speakers: &[SphericalDirection],
    ) -> Result<Self, AmbisonicsHoaError> {
        if !config.sample_rate_hz.is_finite() || config.sample_rate_hz <= 0.0 {
            return Err(AmbisonicsHoaError::InvalidSampleRate {
                sample_rate_hz: config.sample_rate_hz,
            });
        }
        if !config.smoothing_tau_ms.is_finite() || config.smoothing_tau_ms < 0.0 {
            return Err(AmbisonicsHoaError::InvalidSmoothingTau {
                tau_ms: config.smoothing_tau_ms,
            });
        }

        let decoder = VbapSpeakerDecoder::new(speakers, config.order, config.decode_mode)?;
        let instant_smoothing = config.smoothing_tau_ms == 0.0;
        let tau = if instant_smoothing {
            0.1
        } else {
            config.smoothing_tau_ms
        };
        let default_gains = encode_hoa_gains(SphericalDirection::new(0.0, 0.0), 0.0, config.order);
        let gain_smoothers = std::array::from_fn(|i| {
            ParamSmoother::new(default_gains[i], tau, config.sample_rate_hz)
        });
        let yaw_smoother = ParamSmoother::new(0.0, tau, config.sample_rate_hz);
        let pitch_smoother = ParamSmoother::new(0.0, tau, config.sample_rate_hz);
        let roll_smoother = ParamSmoother::new(0.0, tau, config.sample_rate_hz);

        Ok(Self {
            order: config.order,
            decoder,
            gain_smoothers,
            yaw_smoother,
            pitch_smoother,
            roll_smoother,
            cached_angles: HoaRotationAngles::default(),
            cached_rotation: HoaRotationMatrix::identity(),
            instant_smoothing,
        })
    }

    pub const fn order(&self) -> HoaOrder {
        self.order
    }

    pub const fn decoder(&self) -> &VbapSpeakerDecoder {
        &self.decoder
    }

    pub fn set_source_params(&mut self, params: HoaSourceParams) {
        let gain = if params.gain.is_finite() {
            params.gain
        } else {
            0.0
        };
        let encoded = encode_hoa_gains(params.direction, params.spread, self.order);
        for (i, smoother) in self.gain_smoothers.iter_mut().enumerate() {
            let target = sanitize_f64(encoded[i] * gain);
            if self.instant_smoothing {
                smoother.reset(target);
            } else {
                smoother.set_target(target);
            }
        }
    }

    pub fn set_rotation_angles(&mut self, angles: HoaRotationAngles) {
        let s = angles.sanitized();
        if self.instant_smoothing {
            self.yaw_smoother.reset(s.yaw_deg);
            self.pitch_smoother.reset(s.pitch_deg);
            self.roll_smoother.reset(s.roll_deg);
            self.cached_angles = s;
            self.cached_rotation = HoaRotationMatrix::from_zyx_euler(s);
        } else {
            self.yaw_smoother.set_target(s.yaw_deg);
            self.pitch_smoother.set_target(s.pitch_deg);
            self.roll_smoother.set_target(s.roll_deg);
        }
    }

    pub fn snap_parameters_to_targets(&mut self) {
        for smoother in &mut self.gain_smoothers {
            let target = smoother.target();
            smoother.reset(target);
        }
        let angles = HoaRotationAngles::new(
            self.yaw_smoother.target(),
            self.pitch_smoother.target(),
            self.roll_smoother.target(),
        );
        self.yaw_smoother.reset(angles.yaw_deg);
        self.pitch_smoother.reset(angles.pitch_deg);
        self.roll_smoother.reset(angles.roll_deg);
        self.cached_angles = angles;
        self.cached_rotation = HoaRotationMatrix::from_zyx_euler(angles);
    }

    pub fn process_mono_block(
        &mut self,
        mono_in: &[f32],
        hoa_out: &mut [[f32; HOA3_CHANNEL_COUNT]],
        speakers_out: &mut [[f32; MAX_SPEAKERS]],
    ) -> HoaTelemetrySnapshot {
        let frames = mono_in.len().min(hoa_out.len()).min(speakers_out.len());
        let channels = self.order.channel_count();
        let speaker_count = self.decoder.speaker_count();

        let mut hoa_sq = [0.0_f64; HOA3_CHANNEL_COUNT];
        let mut spk_sq = [0.0_f64; MAX_SPEAKERS];

        for i in 0..frames {
            let sample = f64::from(sanitize_f32(mono_in[i]));
            let mut raw_hoa = [0.0_f32; HOA3_CHANNEL_COUNT];
            for c in 0..channels {
                let g = if self.instant_smoothing {
                    self.gain_smoothers[c].current()
                } else {
                    self.gain_smoothers[c].next()
                };
                raw_hoa[c] = sanitize_f32((sample * g) as f32);
            }

            let cur_angles = if self.instant_smoothing {
                self.cached_angles
            } else {
                HoaRotationAngles::new(
                    self.yaw_smoother.next(),
                    self.pitch_smoother.next(),
                    self.roll_smoother.next(),
                )
            };

            if cur_angles != self.cached_angles {
                self.cached_angles = cur_angles;
                self.cached_rotation = HoaRotationMatrix::from_zyx_euler(cur_angles);
            }

            let rotated = self.cached_rotation.rotate_frame_f32(self.order, &raw_hoa);
            hoa_out[i] = rotated;

            let decoded = self.decoder.decode_hoa_frame_f32(&rotated);
            speakers_out[i] = decoded;

            for c in 0..channels {
                let v = f64::from(rotated[c]);
                hoa_sq[c] += v * v;
            }
            for s in 0..speaker_count {
                let v = f64::from(decoded[s]);
                spk_sq[s] += v * v;
            }
        }

        let inv_frames = if frames > 0 {
            1.0 / (frames as f64)
        } else {
            0.0
        };
        let mut hoa_rms = [0.0_f32; HOA3_CHANNEL_COUNT];
        let mut speaker_rms = [0.0_f32; MAX_SPEAKERS];
        let mut total_hoa_energy = 0.0_f64;
        let mut total_speaker_energy = 0.0_f64;

        for c in 0..channels {
            total_hoa_energy += hoa_sq[c];
            hoa_rms[c] = sanitize_f32((hoa_sq[c] * inv_frames).sqrt() as f32);
        }
        for s in 0..speaker_count {
            total_speaker_energy += spk_sq[s];
            speaker_rms[s] = sanitize_f32((spk_sq[s] * inv_frames).sqrt() as f32);
        }

        HoaTelemetrySnapshot {
            order: self.order,
            speaker_count,
            hoa_rms,
            speaker_rms,
            total_hoa_energy: sanitize_f64(total_hoa_energy),
            total_speaker_energy: sanitize_f64(total_speaker_energy),
        }
    }
}

pub fn render_hoa_offline(
    config: HoaEngineConfig,
    speakers: &[SphericalDirection],
    source: HoaSourceParams,
    rotation: HoaRotationAngles,
    mono_in: &[f32],
) -> Result<HoaOfflineRenderOutput, AmbisonicsHoaError> {
    let mut engine = AmbisonicsHoaEngine::new(config, speakers)?;
    engine.set_source_params(source);
    engine.set_rotation_angles(rotation);

    let frames = mono_in.len();
    let mut hoa_frames = vec![[0.0_f32; HOA3_CHANNEL_COUNT]; frames];
    let mut speaker_frames = vec![[0.0_f32; MAX_SPEAKERS]; frames];
    let telemetry = engine.process_mono_block(mono_in, &mut hoa_frames, &mut speaker_frames);

    Ok(HoaOfflineRenderOutput {
        hoa_frames,
        speaker_frames,
        telemetry,
    })
}
