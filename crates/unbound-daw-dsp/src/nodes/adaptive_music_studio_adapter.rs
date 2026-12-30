use std::f32::consts::TAU;
use std::ops::Range;

use crate::adaptive_music_rt_dsp::{
    ADAPTIVE_MAX_SEGMENTS, AdaptiveDspError, AdaptiveMusicRtEngine, CrossfadeCurveKind,
    LayerRtpcMapping, RtAdaptiveCommand, RtAdaptiveMusicTelemetry, RtpcCurveInterpolation,
    RtpcCurvePoint, SegmentTimingConfig, StingerDuckConfig,
};
use crate::smoother::flush_denormal;
use crate::{BLOCK_FRAMES, RenderSeed, param_key_hash};

const HASH_RTPC_COMBAT: u64 = param_key_hash("rtpc_combat");
const HASH_RTPC_DANGER: u64 = param_key_hash("rtpc_danger");
const HASH_RTPC_HEALTH: u64 = param_key_hash("rtpc_health");
const HASH_RTPC_WEATHER: u64 = param_key_hash("rtpc_weather");
const HASH_LAYER_SMOOTH_MS: u64 = param_key_hash("layer_smooth_ms");
const HASH_DUCK_SMOOTH_MS: u64 = param_key_hash("duck_smooth_ms");
const HASH_STINGER_DUCK_DB: u64 = param_key_hash("stinger_duck_db");
const HASH_ACTIVE_SEGMENT: u64 = param_key_hash("active_segment");
const HASH_CROSSFADE_CURVE: u64 = param_key_hash("crossfade_curve");
const HASH_BYPASS: u64 = param_key_hash("bypass");

const DEFAULT_SEGMENT_FRAMES: usize = 2048;
const DEFAULT_STINGER_FRAMES: usize = 512;

pub struct AdaptiveMusicStudioNode {
    sample_rate_hz: f64,
    engine: AdaptiveMusicRtEngine,
    bypass: bool,
    rtpc_values: [f32; 4],
    active_segment_slot: u32,
    layer_smooth_ms: f64,
    duck_smooth_ms: f64,
    stinger_duck_db: f32,
    crossfade_curve: CrossfadeCurveKind,
    last_telemetry: RtAdaptiveMusicTelemetry,
    scratch_l: [f32; BLOCK_FRAMES],
    scratch_r: [f32; BLOCK_FRAMES],
}

impl std::fmt::Debug for AdaptiveMusicStudioNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdaptiveMusicStudioNode")
            .field("sample_rate_hz", &self.sample_rate_hz)
            .field("bypass", &self.bypass)
            .field("active_segment_slot", &self.active_segment_slot)
            .field("crossfade_curve", &self.crossfade_curve)
            .finish()
    }
}

impl Clone for AdaptiveMusicStudioNode {
    fn clone(&self) -> Self {
        match Self::new(
            self.sample_rate_hz,
            self.engine.seed(),
            self.crossfade_curve,
            self.layer_smooth_ms,
            self.duck_smooth_ms,
            self.stinger_duck_db,
            self.bypass,
        ) {
            Ok(mut cloned) => {
                cloned.rtpc_values = self.rtpc_values;
                cloned.active_segment_slot = self.active_segment_slot;
                cloned.last_telemetry = self.last_telemetry;
                cloned
            }
            Err(_) => {
                let engine = AdaptiveMusicRtEngine::new(48_000.0, self.engine.seed())
                    .unwrap_or_else(|_| unreachable!());
                Self {
                    sample_rate_hz: 48_000.0,
                    engine,
                    bypass: self.bypass,
                    rtpc_values: self.rtpc_values,
                    active_segment_slot: self.active_segment_slot,
                    layer_smooth_ms: self.layer_smooth_ms,
                    duck_smooth_ms: self.duck_smooth_ms,
                    stinger_duck_db: self.stinger_duck_db,
                    crossfade_curve: self.crossfade_curve,
                    last_telemetry: self.last_telemetry,
                    scratch_l: [0.0_f32; BLOCK_FRAMES],
                    scratch_r: [0.0_f32; BLOCK_FRAMES],
                }
            }
        }
    }
}

impl AdaptiveMusicStudioNode {
    pub fn new(
        sample_rate_hz: f64,
        seed: RenderSeed,
        crossfade_curve: CrossfadeCurveKind,
        layer_smooth_ms: f64,
        duck_smooth_ms: f64,
        stinger_duck_db: f32,
        bypass: bool,
    ) -> Result<Self, AdaptiveDspError> {
        let sr = sample_rate_hz.clamp(8_000.0, 384_000.0);
        let mut engine = AdaptiveMusicRtEngine::new(sr as f32, seed)?;
        let clamped_layer_smooth = layer_smooth_ms.clamp(5.0, 250.0);
        let clamped_duck_smooth = duck_smooth_ms.clamp(5.0, 250.0);
        let clamped_duck_db = stinger_duck_db.clamp(-24.0, 0.0);

        engine.set_crossfade_curve(crossfade_curve);
        engine.set_layer_smooth_ms(clamped_layer_smooth)?;
        engine.set_duck_smooth_ms(clamped_duck_smooth)?;

        for slot in 0..4usize {
            let timing = SegmentTimingConfig {
                entry_cue_sample: 128,
                exit_cue_sample: (DEFAULT_SEGMENT_FRAMES - 128) as u64,
                loop_enabled: true,
            };
            let _ = engine.set_segment_timing(slot, timing);
            let base_freq = match slot {
                0 => 220.0_f32,
                1 => 261.63_f32,
                2 => 329.63_f32,
                _ => 392.0_f32,
            };
            for layer in 0..8usize {
                let mut left = [0.0_f32; DEFAULT_SEGMENT_FRAMES];
                let mut right = [0.0_f32; DEFAULT_SEGMENT_FRAMES];
                let freq = base_freq * (1.0 + 0.125 * layer as f32);
                let amp = 0.08_f32 / (1.0 + 0.15 * layer as f32);
                for frame in 0..DEFAULT_SEGMENT_FRAMES {
                    let phase = TAU * freq * (frame as f32) / (sr as f32);
                    left[frame] = phase.sin() * amp;
                    right[frame] = (phase + 0.25).sin() * amp;
                }
                let _ = engine.load_segment_layer_buffer(slot, layer, &left, &right);
            }
        }

        let curve_points = [
            RtpcCurvePoint {
                x_norm: 0.0,
                y_gain: 0.2,
                interp: RtpcCurveInterpolation::SCurve,
            },
            RtpcCurvePoint {
                x_norm: 0.5,
                y_gain: 0.7,
                interp: RtpcCurveInterpolation::Linear,
            },
            RtpcCurvePoint {
                x_norm: 1.0,
                y_gain: 1.0,
                interp: RtpcCurveInterpolation::Linear,
            },
        ];
        for layer in 0..8usize {
            if let Ok(mapping) = LayerRtpcMapping::from_points(layer % 4, &curve_points, None) {
                let _ = engine.set_layer_rtpc_mapping(layer, mapping);
            }
        }

        for stinger_slot in 0..2usize {
            let mut left = [0.0_f32; DEFAULT_STINGER_FRAMES];
            let mut right = [0.0_f32; DEFAULT_STINGER_FRAMES];
            let freq = if stinger_slot == 0 {
                660.0_f32
            } else {
                880.0_f32
            };
            for frame in 0..DEFAULT_STINGER_FRAMES {
                let env = 1.0 - (frame as f32 / DEFAULT_STINGER_FRAMES as f32);
                let phase = TAU * freq * (frame as f32) / (sr as f32);
                left[frame] = phase.sin() * env * 0.25;
                right[frame] = (phase + 0.1).sin() * env * 0.25;
            }
            let _ = engine.load_stinger_buffer(stinger_slot, &left, &right);
            let _ = engine.set_stinger_duck_config(
                stinger_slot,
                StingerDuckConfig {
                    duck_db: clamped_duck_db,
                    allow_retrigger: true,
                },
            );
        }

        engine.reset();
        let last_telemetry = engine.telemetry();
        Ok(Self {
            sample_rate_hz: sr,
            engine,
            bypass,
            rtpc_values: [0.35, 0.20, 0.85, 0.40],
            active_segment_slot: 0,
            layer_smooth_ms: clamped_layer_smooth,
            duck_smooth_ms: clamped_duck_smooth,
            stinger_duck_db: clamped_duck_db,
            crossfade_curve,
            last_telemetry,
            scratch_l: [0.0_f32; BLOCK_FRAMES],
            scratch_r: [0.0_f32; BLOCK_FRAMES],
        })
    }

    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub const fn last_telemetry(&self) -> RtAdaptiveMusicTelemetry {
        self.last_telemetry
    }

    pub fn reset(&mut self) {
        self.engine.reset();
        self.last_telemetry = self.engine.telemetry();
    }

    pub fn push_rt_command(&mut self, cmd: RtAdaptiveCommand) -> bool {
        self.engine.push_rt_command(cmd)
    }

    pub fn load_segment_layer_buffer(
        &mut self,
        segment_slot: usize,
        layer_index: usize,
        left: &[f32],
        right: &[f32],
    ) -> Result<(), AdaptiveDspError> {
        self.engine
            .load_segment_layer_buffer(segment_slot, layer_index, left, right)
    }

    pub fn load_stinger_buffer(
        &mut self,
        stinger_slot: usize,
        left: &[f32],
        right: &[f32],
    ) -> Result<(), AdaptiveDspError> {
        self.engine.load_stinger_buffer(stinger_slot, left, right)
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        if param_hash == HASH_RTPC_COMBAT {
            let v = value.clamp(0.0, 1.0) as f32;
            self.rtpc_values[0] = v;
            let _ = self.engine.push_rt_command(RtAdaptiveCommand::set_rtpc(
                0,
                v,
                self.engine.current_sample(),
            ));
            return true;
        }
        if param_hash == HASH_RTPC_DANGER {
            let v = value.clamp(0.0, 1.0) as f32;
            self.rtpc_values[1] = v;
            let _ = self.engine.push_rt_command(RtAdaptiveCommand::set_rtpc(
                1,
                v,
                self.engine.current_sample(),
            ));
            return true;
        }
        if param_hash == HASH_RTPC_HEALTH {
            let v = value.clamp(0.0, 1.0) as f32;
            self.rtpc_values[2] = v;
            let _ = self.engine.push_rt_command(RtAdaptiveCommand::set_rtpc(
                2,
                v,
                self.engine.current_sample(),
            ));
            return true;
        }
        if param_hash == HASH_RTPC_WEATHER {
            let v = value.clamp(0.0, 1.0) as f32;
            self.rtpc_values[3] = v;
            let _ = self.engine.push_rt_command(RtAdaptiveCommand::set_rtpc(
                3,
                v,
                self.engine.current_sample(),
            ));
            return true;
        }
        if param_hash == HASH_LAYER_SMOOTH_MS {
            let clamped = value.clamp(5.0, 250.0);
            self.layer_smooth_ms = clamped;
            let _ = self.engine.set_layer_smooth_ms(clamped);
            return true;
        }
        if param_hash == HASH_DUCK_SMOOTH_MS {
            let clamped = value.clamp(5.0, 250.0);
            self.duck_smooth_ms = clamped;
            let _ = self.engine.set_duck_smooth_ms(clamped);
            return true;
        }
        if param_hash == HASH_STINGER_DUCK_DB {
            let clamped = value.clamp(-24.0, 0.0) as f32;
            self.stinger_duck_db = clamped;
            for slot in 0..2usize {
                let _ = self.engine.set_stinger_duck_config(
                    slot,
                    StingerDuckConfig {
                        duck_db: clamped,
                        allow_retrigger: true,
                    },
                );
            }
            return true;
        }
        if param_hash == HASH_ACTIVE_SEGMENT {
            let seg = value.round().clamp(0.0, (ADAPTIVE_MAX_SEGMENTS - 1) as f64) as u32;
            if seg != self.active_segment_slot {
                self.active_segment_slot = seg;
                let _ = self
                    .engine
                    .push_rt_command(RtAdaptiveCommand::schedule_transition(
                        seg,
                        self.engine.current_sample(),
                        128,
                    ));
            }
            return true;
        }
        if param_hash == HASH_BYPASS {
            self.bypass = value >= 0.5;
            return true;
        }
        false
    }

    pub fn set_enum_index_by_hash(&mut self, param_hash: u64, index: u16) -> bool {
        if param_hash == HASH_CROSSFADE_CURVE {
            let curve = match index {
                0 => CrossfadeCurveKind::EqualPowerCosSin,
                1 => CrossfadeCurveKind::Linear,
                2 => CrossfadeCurveKind::Logarithmic,
                _ => CrossfadeCurveKind::SCurve,
            };
            self.crossfade_curve = curve;
            self.engine.set_crossfade_curve(curve);
            return true;
        }
        false
    }

    pub fn process_range(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
        range: Range<usize>,
    ) {
        let len = range.len().min(BLOCK_FRAMES);
        if len == 0 {
            return;
        }
        let start = range.start;
        if self.bypass {
            for i in 0..len {
                let idx = start + i;
                let l = if idx < in_l.len() && in_l[idx].is_finite() {
                    flush_denormal(in_l[idx])
                } else {
                    0.0
                };
                let r = if idx < in_r.len() && in_r[idx].is_finite() {
                    flush_denormal(in_r[idx])
                } else {
                    0.0
                };
                if idx < out_l.len() {
                    out_l[idx] = l;
                }
                if idx < out_r.len() {
                    out_r[idx] = r;
                }
            }
            return;
        }

        self.scratch_l[..len].fill(0.0);
        self.scratch_r[..len].fill(0.0);
        self.last_telemetry = self
            .engine
            .process_block(&mut self.scratch_l[..len], &mut self.scratch_r[..len]);

        for i in 0..len {
            let idx = start + i;
            let dry_l = if idx < in_l.len() && in_l[idx].is_finite() {
                flush_denormal(in_l[idx])
            } else {
                0.0
            };
            let dry_r = if idx < in_r.len() && in_r[idx].is_finite() {
                flush_denormal(in_r[idx])
            } else {
                0.0
            };
            let wet_l = if self.scratch_l[i].is_finite() {
                f64::from(self.scratch_l[i])
            } else {
                0.0
            };
            let wet_r = if self.scratch_r[i].is_finite() {
                f64::from(self.scratch_r[i])
            } else {
                0.0
            };
            if idx < out_l.len() {
                out_l[idx] = flush_denormal(dry_l + wet_l);
            }
            if idx < out_r.len() {
                out_r[idx] = flush_denormal(dry_r + wet_r);
            }
        }
    }

    pub fn render_offline_reference(
        &mut self,
        commands: &[RtAdaptiveCommand],
        total_frames: usize,
    ) -> Result<(Vec<f32>, Vec<f32>, RtAdaptiveMusicTelemetry), AdaptiveDspError> {
        self.engine.render_offline_reference(commands, total_frames)
    }
}
