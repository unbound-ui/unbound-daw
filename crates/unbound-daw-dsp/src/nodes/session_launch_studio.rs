use std::f64::consts::TAU;

use unbound_daw_core::session_launcher_model::LaunchQuantizeGrid;

use crate::BLOCK_FRAMES;
use crate::numeric_stability::{sanitize_and_flush_f32, sanitize_and_flush_f64};
use crate::session_launch_engine_dsp::{
    DEFAULT_CROSSFADE_SAMPLES, RtClipDescriptor, RtLaunchCommand, RtSessionEngineTelemetry,
    SessionAudioClipBuffer, SessionLaunchDspConfig, SessionLaunchDspEngine, SessionQuantizeGrid,
    clamp_crossfade_samples,
};
use crate::smoother::flush_denormal;

pub const SESSION_CMD_QUEUE_CAPACITY: usize = 64;
pub const SESSION_BUILTIN_CLIP_COUNT: usize = 8;

const fn param_hash(name: &str) -> u64 {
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

const HASH_GLOBAL_QUANTIZE: u64 = param_hash("global_quantize");
const HASH_TARGET_BPM: u64 = param_hash("target_bpm");
const HASH_CROSSFADE_SAMPLES: u64 = param_hash("crossfade_samples");
const HASH_PHASE_LOCK_GAIN: u64 = param_hash("phase_lock_gain");
const HASH_DRY_WET_MIX: u64 = param_hash("dry_wet_mix");
const HASH_OUTPUT_GAIN_DB: u64 = param_hash("output_gain_db");

#[must_use]
pub const fn map_core_quantize_to_dsp(grid: LaunchQuantizeGrid) -> SessionQuantizeGrid {
    match grid {
        LaunchQuantizeGrid::None => SessionQuantizeGrid::None,
        LaunchQuantizeGrid::Sixteenth => SessionQuantizeGrid::Sixteenth,
        LaunchQuantizeGrid::Eighth => SessionQuantizeGrid::Eighth,
        LaunchQuantizeGrid::Quarter => SessionQuantizeGrid::Quarter,
        LaunchQuantizeGrid::Half => SessionQuantizeGrid::Half,
        LaunchQuantizeGrid::Bar1 => SessionQuantizeGrid::Bar1,
        LaunchQuantizeGrid::Bar2 => SessionQuantizeGrid::Bar2,
        LaunchQuantizeGrid::Bar4 => SessionQuantizeGrid::Bar4,
        LaunchQuantizeGrid::Bar8 => SessionQuantizeGrid::Bar8,
        LaunchQuantizeGrid::Global => SessionQuantizeGrid::Global,
    }
}

#[must_use]
pub const fn map_dsp_quantize_to_core(grid: SessionQuantizeGrid) -> LaunchQuantizeGrid {
    match grid {
        SessionQuantizeGrid::None => LaunchQuantizeGrid::None,
        SessionQuantizeGrid::Sixteenth => LaunchQuantizeGrid::Sixteenth,
        SessionQuantizeGrid::Eighth => LaunchQuantizeGrid::Eighth,
        SessionQuantizeGrid::Quarter => LaunchQuantizeGrid::Quarter,
        SessionQuantizeGrid::Half => LaunchQuantizeGrid::Half,
        SessionQuantizeGrid::Bar1 => LaunchQuantizeGrid::Bar1,
        SessionQuantizeGrid::Bar2 => LaunchQuantizeGrid::Bar2,
        SessionQuantizeGrid::Bar4 => LaunchQuantizeGrid::Bar4,
        SessionQuantizeGrid::Bar8 => LaunchQuantizeGrid::Bar8,
        SessionQuantizeGrid::Global => LaunchQuantizeGrid::Global,
    }
}

fn build_builtin_clip_bank(sample_rate_hz: u32) -> Vec<SessionAudioClipBuffer> {
    let sr = f64::from(sample_rate_hz.max(8_000));
    let frames = (sample_rate_hz as usize).clamp(4_096, 48_000);
    let freqs: [f64; SESSION_BUILTIN_CLIP_COUNT] =
        [110.0, 146.83, 196.0, 220.0, 261.63, 329.63, 392.0, 440.0];
    let mut bank = Vec::with_capacity(SESSION_BUILTIN_CLIP_COUNT);
    for (idx, &freq) in freqs.iter().enumerate() {
        let mut left = Vec::with_capacity(frames);
        let mut right = Vec::with_capacity(frames);
        let detune = 1.0 + (idx as f64) * 0.0015;
        let mut i = 0;
        while i < frames {
            let t = (i as f64) / sr;
            let env = 0.22 * (1.0 - 0.15 * (TAU * 2.0 * t).cos());
            let s_l = (TAU * freq * t).sin() * env;
            let s_r = (TAU * freq * detune * t).sin() * env;
            left.push(s_l as f32);
            right.push(s_r as f32);
            i += 1;
        }
        bank.push(SessionAudioClipBuffer::new(left, right));
    }
    bank
}

#[derive(Debug, Clone)]
pub struct SessionLaunchStudioProcessor {
    sample_rate_hz: u32,
    engine: SessionLaunchDspEngine,
    clip_bank: Vec<SessionAudioClipBuffer>,
    pending_cmds: [RtLaunchCommand; SESSION_CMD_QUEUE_CAPACITY],
    pending_cmd_len: usize,
    dry_wet_mix: f64,
    output_gain_linear: f64,
    crossfade_samples: usize,
    scratch_l: [f64; BLOCK_FRAMES],
    scratch_r: [f64; BLOCK_FRAMES],
    scratch_f32_l: [f32; BLOCK_FRAMES],
    scratch_f32_r: [f32; BLOCK_FRAMES],
}

impl SessionLaunchStudioProcessor {
    #[must_use]
    pub fn new(sample_rate_hz: f64) -> Self {
        let safe_sr = if sample_rate_hz.is_finite() {
            sample_rate_hz.round().clamp(8_000.0, 384_000.0) as u32
        } else {
            48_000
        };
        let config = SessionLaunchDspConfig {
            sample_rate_hz: safe_sr,
            block_frames: BLOCK_FRAMES,
            ..SessionLaunchDspConfig::default()
        };
        let clip_bank = build_builtin_clip_bank(safe_sr);
        let dummy_cmd = RtLaunchCommand::ResetTransport {
            sample_offset_in_block: 0,
        };
        Self {
            sample_rate_hz: safe_sr,
            engine: SessionLaunchDspEngine::new(config),
            clip_bank,
            pending_cmds: [dummy_cmd; SESSION_CMD_QUEUE_CAPACITY],
            pending_cmd_len: 0,
            dry_wet_mix: 1.0,
            output_gain_linear: 1.0,
            crossfade_samples: DEFAULT_CROSSFADE_SAMPLES,
            scratch_l: [0.0; BLOCK_FRAMES],
            scratch_r: [0.0; BLOCK_FRAMES],
            scratch_f32_l: [0.0; BLOCK_FRAMES],
            scratch_f32_r: [0.0; BLOCK_FRAMES],
        }
    }

    #[must_use]
    #[inline(never)]
    pub fn new_boxed(sample_rate_hz: f64) -> Box<Self> {
        Box::new(Self::new(sample_rate_hz))
    }

    pub fn reset(&mut self) {
        self.engine.reset();
        self.pending_cmd_len = 0;
        self.scratch_l = [0.0; BLOCK_FRAMES];
        self.scratch_r = [0.0; BLOCK_FRAMES];
        self.scratch_f32_l = [0.0; BLOCK_FRAMES];
        self.scratch_f32_r = [0.0; BLOCK_FRAMES];
    }

    pub fn set_clip_bank(&mut self, clip_bank: Vec<SessionAudioClipBuffer>) {
        if !clip_bank.is_empty() {
            self.clip_bank = clip_bank;
        }
    }

    #[must_use]
    pub fn builtin_clip_descriptor(&self, buffer_index: u16, clip_id: u64) -> RtClipDescriptor {
        let idx = usize::from(buffer_index).min(self.clip_bank.len().saturating_sub(1));
        let total_frames = self
            .clip_bank
            .get(idx)
            .map(|buf| buf.len_frames())
            .unwrap_or(0);
        RtClipDescriptor::new(clip_id, idx as u16, 0, total_frames, total_frames, true)
    }

    pub fn push_launch_command(&mut self, command: RtLaunchCommand) -> bool {
        if self.pending_cmd_len >= SESSION_CMD_QUEUE_CAPACITY {
            return false;
        }
        self.pending_cmds[self.pending_cmd_len] = command;
        self.pending_cmd_len += 1;
        true
    }

    pub fn set_tempo_bpm(&mut self, bpm: f64) {
        if !bpm.is_finite() {
            return;
        }
        let bpm_milli = (bpm.clamp(20.0, 400.0) * 1000.0).round() as u32;
        let _ = self.push_launch_command(RtLaunchCommand::SetTargetBpm {
            bpm_milli,
            immediate: true,
            sample_offset_in_block: 0,
        });
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match param_hash {
            HASH_TARGET_BPM => {
                self.set_tempo_bpm(value);
                true
            }
            HASH_CROSSFADE_SAMPLES => {
                self.crossfade_samples = clamp_crossfade_samples(value.round().max(64.0) as usize);
                true
            }
            HASH_PHASE_LOCK_GAIN => true,
            HASH_DRY_WET_MIX => {
                self.dry_wet_mix = value.clamp(0.0, 1.0);
                true
            }
            HASH_OUTPUT_GAIN_DB => {
                let db = value.clamp(-24.0, 12.0);
                self.output_gain_linear = 10.0_f64.powf(db / 20.0);
                true
            }
            _ => false,
        }
    }

    pub fn set_enum_index_by_hash(&mut self, param_hash: u64, index: u16) -> bool {
        if param_hash != HASH_GLOBAL_QUANTIZE {
            return false;
        }
        let quantize = match index {
            0 => SessionQuantizeGrid::None,
            1 => SessionQuantizeGrid::Sixteenth,
            2 => SessionQuantizeGrid::Eighth,
            3 => SessionQuantizeGrid::Quarter,
            4 => SessionQuantizeGrid::Half,
            5 => SessionQuantizeGrid::Bar1,
            6 => SessionQuantizeGrid::Bar2,
            7 => SessionQuantizeGrid::Bar4,
            8 => SessionQuantizeGrid::Bar8,
            _ => return false,
        };
        self.push_launch_command(RtLaunchCommand::SetGlobalQuantize {
            quantize,
            sample_offset_in_block: 0,
        })
    }

    #[must_use]
    pub const fn telemetry(&self) -> RtSessionEngineTelemetry {
        *self.engine.telemetry()
    }

    #[must_use]
    pub const fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    #[must_use]
    pub const fn crossfade_samples(&self) -> usize {
        self.crossfade_samples
    }

    #[must_use]
    pub const fn engine(&self) -> &SessionLaunchDspEngine {
        &self.engine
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
        let len = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        let clamped_end = end.min(len);
        if start >= clamped_end {
            return;
        }

        let mut offset = start;
        let mut cmds_consumed = false;
        let wet_mix = self.dry_wet_mix;
        let dry_mix = 1.0 - wet_mix;
        let gain = self.output_gain_linear;

        while offset < clamped_end {
            let chunk = (clamped_end - offset).min(BLOCK_FRAMES);
            let cmd_slice = if !cmds_consumed && self.pending_cmd_len > 0 {
                cmds_consumed = true;
                &self.pending_cmds[..self.pending_cmd_len]
            } else {
                &[]
            };
            self.engine.process_block_f64(
                cmd_slice,
                &self.clip_bank,
                &mut self.scratch_l[..chunk],
                &mut self.scratch_r[..chunk],
            );
            let mut i = 0;
            while i < chunk {
                let d_l = sanitize_and_flush_f64(in_l[offset + i]);
                let d_r = sanitize_and_flush_f64(in_r[offset + i]);
                let w_l = sanitize_and_flush_f64(self.scratch_l[i]) * gain;
                let w_r = sanitize_and_flush_f64(self.scratch_r[i]) * gain;
                out_l[offset + i] = flush_denormal(d_l * dry_mix + w_l * wet_mix);
                out_r[offset + i] = flush_denormal(d_r * dry_mix + w_r * wet_mix);
                i += 1;
            }
            offset += chunk;
        }
        self.pending_cmd_len = 0;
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
        let len = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        let clamped_end = end.min(len);
        if start >= clamped_end {
            return;
        }

        let mut offset = start;
        let mut cmds_consumed = false;
        let wet_mix = self.dry_wet_mix as f32;
        let dry_mix = 1.0 - wet_mix;
        let gain = self.output_gain_linear as f32;

        while offset < clamped_end {
            let chunk = (clamped_end - offset).min(BLOCK_FRAMES);
            let cmd_slice = if !cmds_consumed && self.pending_cmd_len > 0 {
                cmds_consumed = true;
                &self.pending_cmds[..self.pending_cmd_len]
            } else {
                &[]
            };
            self.engine.process_block(
                cmd_slice,
                &self.clip_bank,
                &mut self.scratch_f32_l[..chunk],
                &mut self.scratch_f32_r[..chunk],
            );
            let mut i = 0;
            while i < chunk {
                let d_l = sanitize_and_flush_f32(in_l[offset + i]);
                let d_r = sanitize_and_flush_f32(in_r[offset + i]);
                let w_l = sanitize_and_flush_f32(self.scratch_f32_l[i]) * gain;
                let w_r = sanitize_and_flush_f32(self.scratch_f32_r[i]) * gain;
                out_l[offset + i] = sanitize_and_flush_f32(d_l * dry_mix + w_l * wet_mix);
                out_r[offset + i] = sanitize_and_flush_f32(d_r * dry_mix + w_r * wet_mix);
                i += 1;
            }
            offset += chunk;
        }
        self.pending_cmd_len = 0;
    }

    pub fn process_offline_stereo(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let frames = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        self.process_range_f32(in_l, in_r, out_l, out_r, 0, frames);
    }
}
