use std::ops::Range;

use crate::BLOCK_FRAMES;
use crate::expression_map_rt_dsp::{
    BlockProcessOutput, BlockProcessTelemetry, CC_EXPRESSION, CC_MODULATION, CC_VIBRATO,
    ChannelBlockControlEnvelope, CrossfadeLaw, DynamicLayerConfig, ExpressionMapRtConfig,
    ExpressionMapRtEngine, MAX_DYNAMIC_LAYERS, MAX_SAMPLE_RATE_HZ, MAX_SMOOTH_TAU_MS,
    MIN_SAMPLE_RATE_HZ, MIN_SMOOTH_TAU_MS, RemoteKeyswitchPad, RingPushOutcome,
    ScheduledRtMidiEvent, flush_denormal_f32, sanitize_unit_f64,
};
use crate::smoother::param_key_hash;

const HASH_CC1_TAU_MS: u64 = param_key_hash("cc1_tau_ms");
const HASH_CC11_TAU_MS: u64 = param_key_hash("cc11_tau_ms");
const HASH_CC21_TAU_MS: u64 = param_key_hash("cc21_tau_ms");
const HASH_CC1_TARGET: u64 = param_key_hash("cc1_target");
const HASH_CC11_TARGET: u64 = param_key_hash("cc11_target");
const HASH_CC21_TARGET: u64 = param_key_hash("cc21_target");
const HASH_ACTIVE_CHANNEL: u64 = param_key_hash("active_channel");
const HASH_DYNAMIC_LAYERS: u64 = param_key_hash("dynamic_layers");
const HASH_CROSSFADE_LAW: u64 = param_key_hash("crossfade_law");
const HASH_DYNAMIC_GAIN_DEPTH: u64 = param_key_hash("dynamic_gain_depth");
const HASH_LOOKAHEAD_ENABLED: u64 = param_key_hash("lookahead_enabled");
const HASH_BYPASS: u64 = param_key_hash("bypass");

#[inline]
fn sanitize_audio_sample(sample: f64) -> f64 {
    if !sample.is_finite() || sample.abs() < 1.0e-20_f64 {
        0.0
    } else {
        sample.clamp(-4.0, 4.0)
    }
}

#[inline]
fn sanitize_config(mut config: ExpressionMapRtConfig) -> ExpressionMapRtConfig {
    config.sample_rate_hz = if config.sample_rate_hz.is_finite() {
        config
            .sample_rate_hz
            .clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ)
    } else {
        48_000.0
    };
    config.cc1_tau_ms = if config.cc1_tau_ms.is_finite() {
        config
            .cc1_tau_ms
            .clamp(MIN_SMOOTH_TAU_MS, MAX_SMOOTH_TAU_MS)
    } else {
        14.0
    };
    config.cc11_tau_ms = if config.cc11_tau_ms.is_finite() {
        config
            .cc11_tau_ms
            .clamp(MIN_SMOOTH_TAU_MS, MAX_SMOOTH_TAU_MS)
    } else {
        14.0
    };
    config.cc21_tau_ms = if config.cc21_tau_ms.is_finite() {
        config
            .cc21_tau_ms
            .clamp(MIN_SMOOTH_TAU_MS, MAX_SMOOTH_TAU_MS)
    } else {
        18.0
    };
    config.layer_config = config.layer_config.sanitized();
    config
}

#[derive(Debug, Clone)]
pub struct ExpressionMapStudioNode {
    engine: ExpressionMapRtEngine,
    block_output: Box<BlockProcessOutput>,
    config: ExpressionMapRtConfig,
    active_channel: u8,
    cc1_target: f64,
    cc11_target: f64,
    cc21_target: f64,
    dynamic_gain_depth: f64,
    lookahead_enabled: bool,
    bypass: bool,
    sample_cursor: u64,
    last_keyswitch_pitch: u8,
    denormal_guard_hits: u64,
}

impl ExpressionMapStudioNode {
    #[must_use]
    pub fn new(sample_rate_hz: f64, config: ExpressionMapRtConfig, bypass: bool) -> Self {
        let mut sanitized = sanitize_config(config);
        if sample_rate_hz.is_finite() {
            sanitized.sample_rate_hz = sample_rate_hz.clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        }
        let engine = ExpressionMapRtEngine::new(sanitized)
            .or_else(|_| ExpressionMapRtEngine::new(ExpressionMapRtConfig::default()))
            .unwrap_or_else(|_| {
                let fallback = ExpressionMapRtConfig {
                    sample_rate_hz: 48_000.0,
                    cc1_tau_ms: 14.0,
                    cc11_tau_ms: 14.0,
                    cc21_tau_ms: 18.0,
                    layer_config: DynamicLayerConfig::default(),
                };
                match ExpressionMapRtEngine::new(fallback) {
                    Ok(ok) => ok,
                    Err(_) => unreachable!(),
                }
            });
        let mut node = Self {
            engine,
            block_output: Box::new(BlockProcessOutput::new()),
            config: sanitized,
            active_channel: 0,
            cc1_target: 0.72,
            cc11_target: 0.85,
            cc21_target: 0.50,
            dynamic_gain_depth: 1.0,
            lookahead_enabled: true,
            bypass,
            sample_cursor: 0,
            last_keyswitch_pitch: 24,
            denormal_guard_hits: 0,
        };
        node.apply_cc_targets_to_engine();
        node
    }

    pub fn reset(&mut self) {
        self.engine.reset();
        self.sample_cursor = 0;
        self.denormal_guard_hits = 0;
        self.apply_cc_targets_to_engine();
    }

    fn apply_cc_targets_to_engine(&mut self) {
        let ch = self.active_channel.min(15);
        let _ = self
            .engine
            .set_channel_cc_target_norm(ch, CC_MODULATION, self.cc1_target);
        let _ = self
            .engine
            .set_channel_cc_target_norm(ch, CC_EXPRESSION, self.cc11_target);
        let _ = self
            .engine
            .set_channel_cc_target_norm(ch, CC_VIBRATO, self.cc21_target);
    }

    pub fn schedule_event(&mut self, event: ScheduledRtMidiEvent) -> RingPushOutcome {
        self.engine.schedule_event(event)
    }

    pub fn trigger_remote_pad(&mut self, pad: RemoteKeyswitchPad) -> RingPushOutcome {
        self.last_keyswitch_pitch = pad.keyswitch_pitch.min(127);
        self.engine.trigger_remote_pad(pad)
    }

    pub fn set_channel_cc_target_norm(&mut self, channel: u8, controller: u8, normalized: f64) {
        let clean = sanitize_unit_f64(normalized, 0.0);
        let ch = channel.min(15);
        if ch == self.active_channel {
            match controller {
                CC_MODULATION => self.cc1_target = clean,
                CC_EXPRESSION => self.cc11_target = clean,
                CC_VIBRATO => self.cc21_target = clean,
                _ => {}
            }
        }
        let _ = self
            .engine
            .set_channel_cc_target_norm(ch, controller, clean);
    }

    #[must_use]
    pub const fn last_telemetry(&self) -> BlockProcessTelemetry {
        self.block_output.telemetry
    }

    #[must_use]
    pub fn active_channel_envelope(&self) -> ChannelBlockControlEnvelope {
        let idx = usize::from(self.active_channel.min(15));
        self.block_output.channels[idx]
    }

    #[must_use]
    pub const fn active_channel(&self) -> u8 {
        self.active_channel
    }

    #[must_use]
    pub const fn last_keyswitch_pitch(&self) -> u8 {
        self.last_keyswitch_pitch
    }

    #[must_use]
    pub const fn denormal_guard_hits(&self) -> u64 {
        self.denormal_guard_hits
    }

    #[must_use]
    pub const fn lookahead_enabled(&self) -> bool {
        self.lookahead_enabled
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match param_hash {
            HASH_CC1_TAU_MS => {
                self.config.cc1_tau_ms = value.clamp(MIN_SMOOTH_TAU_MS, MAX_SMOOTH_TAU_MS);
                true
            }
            HASH_CC11_TAU_MS => {
                self.config.cc11_tau_ms = value.clamp(MIN_SMOOTH_TAU_MS, MAX_SMOOTH_TAU_MS);
                true
            }
            HASH_CC21_TAU_MS => {
                self.config.cc21_tau_ms = value.clamp(MIN_SMOOTH_TAU_MS, MAX_SMOOTH_TAU_MS);
                true
            }
            HASH_CC1_TARGET => {
                self.cc1_target = sanitize_unit_f64(value, self.cc1_target);
                let _ = self.engine.set_channel_cc_target_norm(
                    self.active_channel,
                    CC_MODULATION,
                    self.cc1_target,
                );
                true
            }
            HASH_CC11_TARGET => {
                self.cc11_target = sanitize_unit_f64(value, self.cc11_target);
                let _ = self.engine.set_channel_cc_target_norm(
                    self.active_channel,
                    CC_EXPRESSION,
                    self.cc11_target,
                );
                true
            }
            HASH_CC21_TARGET => {
                self.cc21_target = sanitize_unit_f64(value, self.cc21_target);
                let _ = self.engine.set_channel_cc_target_norm(
                    self.active_channel,
                    CC_VIBRATO,
                    self.cc21_target,
                );
                true
            }
            HASH_ACTIVE_CHANNEL => {
                self.active_channel = (value.round().clamp(0.0, 15.0)) as u8;
                self.apply_cc_targets_to_engine();
                true
            }
            HASH_DYNAMIC_LAYERS => {
                self.config.layer_config.layer_count =
                    (value.round().clamp(1.0, MAX_DYNAMIC_LAYERS as f64)) as usize;
                true
            }
            HASH_DYNAMIC_GAIN_DEPTH => {
                self.dynamic_gain_depth = sanitize_unit_f64(value, self.dynamic_gain_depth);
                true
            }
            HASH_LOOKAHEAD_ENABLED => {
                self.lookahead_enabled = value >= 0.5;
                true
            }
            HASH_BYPASS => {
                self.bypass = value >= 0.5;
                true
            }
            _ => false,
        }
    }

    pub fn set_enum_index_by_hash(&mut self, param_hash: u64, index: u16) -> bool {
        if param_hash == HASH_CROSSFADE_LAW {
            self.config.layer_config.law = if index == 1 {
                CrossfadeLaw::Linear
            } else {
                CrossfadeLaw::EqualPower
            };
            return true;
        }
        false
    }

    pub fn note_on(&mut self, pitch: u8, velocity: u8) {
        let clamped_pitch = pitch.min(127);
        let slot_id = u32::from(clamped_pitch).saturating_add(1);
        self.last_keyswitch_pitch = clamped_pitch;
        let _ = self.engine.trigger_remote_pad(RemoteKeyswitchPad {
            slot_id,
            channel: self.active_channel,
            keyswitch_pitch: clamped_pitch,
            keyswitch_velocity: velocity.clamp(1, 127),
            program_change: None,
            cc1_override: None,
            cc11_override: None,
            cc21_override: None,
        });
    }

    pub fn note_off(&mut self, _pitch: u8) {}

    pub fn all_notes_off(&mut self) {
        self.engine.reset();
        self.apply_cc_targets_to_engine();
    }

    pub fn process_range(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
        range: Range<usize>,
    ) {
        let len = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        let start = range.start.min(len);
        let end = range.end.min(len);
        if start >= end {
            return;
        }

        let mut offset = start;
        while offset < end {
            let chunk = (end - offset).min(BLOCK_FRAMES);
            let _ =
                self.engine
                    .process_block_frames(self.sample_cursor, chunk, &mut self.block_output);
            self.sample_cursor = self.sample_cursor.saturating_add(chunk as u64);

            let ch_idx = usize::from(self.active_channel.min(15));
            let env = &self.block_output.channels[ch_idx];
            let depth = self.dynamic_gain_depth;

            for (local_i, &raw_dyn_gain) in env.dynamic_gain.iter().enumerate().take(chunk) {
                let idx = offset + local_i;
                let raw_l = in_l[idx];
                let raw_r = in_r[idx];
                if !raw_l.is_finite()
                    || !raw_r.is_finite()
                    || (raw_l != 0.0 && raw_l.abs() < 1.0e-20)
                    || (raw_r != 0.0 && raw_r.abs() < 1.0e-20)
                {
                    self.denormal_guard_hits = self.denormal_guard_hits.saturating_add(1);
                }
                let clean_l = sanitize_audio_sample(raw_l);
                let clean_r = sanitize_audio_sample(raw_r);
                if self.bypass {
                    out_l[idx] = clean_l;
                    out_r[idx] = clean_r;
                } else {
                    let dyn_gain = f64::from(flush_denormal_f32(raw_dyn_gain));
                    let gain = (1.0 - depth) + depth * dyn_gain;
                    out_l[idx] = sanitize_audio_sample(clean_l * gain);
                    out_r[idx] = sanitize_audio_sample(clean_r * gain);
                }
            }
            offset += chunk;
        }
    }

    pub fn render_offline_equivalent(
        &self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) {
        let mut clone_node = self.clone();
        clone_node.reset();
        let len = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        clone_node.process_range(in_l, in_r, out_l, out_r, 0..len);
    }
}
