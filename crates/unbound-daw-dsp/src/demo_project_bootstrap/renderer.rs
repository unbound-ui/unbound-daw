use super::presets::{DemoBootstrapError, DemoPresetMetadata, demo_preset_metadata, validate_spec};
use super::sequencer::{step_index_for_frame, trigger_for_step};
use super::synth_stems::{
    DEMO_SOFT_LIMITER_CEILING, DemoVoiceState, flush_denormal_f32, soft_limit_stereo_pair,
};
use super::{
    DEMO_BOOTSTRAP_BLOCK_FRAMES, DEMO_BOOTSTRAP_MAX_TRACKS, DemoBootstrapSpec, DemoTrackSummary,
};

pub const DELAY_BUFFER_FRAMES: usize = 2048;

pub struct DemoProjectBootstrapper {
    spec: DemoBootstrapSpec,
    preset: DemoPresetMetadata,
    frame_cursor: u64,
    last_step: Option<u64>,
    voices: [DemoVoiceState; DEMO_BOOTSTRAP_MAX_TRACKS],
    delay_l: [f32; DELAY_BUFFER_FRAMES],
    delay_r: [f32; DELAY_BUFFER_FRAMES],
    delay_cursor: usize,
    delay_offset_frames: usize,
}

impl DemoProjectBootstrapper {
    pub fn new(spec: DemoBootstrapSpec) -> Result<Self, DemoBootstrapError> {
        validate_spec(spec)?;
        let preset = demo_preset_metadata(spec.demo_id);
        let voices =
            std::array::from_fn(|idx| DemoVoiceState::from_preset(preset.tracks[idx], spec.seed));
        let bpm = (spec.bpm_milli as f32) / 1000.0;
        let beat_frames = (spec.sample_rate_hz as f32) * 60.0 / bpm.max(1.0);
        let raw_delay = (beat_frames * preset.delay_time_ratio_beats) as usize;
        let delay_offset_frames = raw_delay.clamp(128, DELAY_BUFFER_FRAMES - 1);
        Ok(Self {
            spec,
            preset,
            frame_cursor: 0,
            last_step: None,
            voices,
            delay_l: [0.0; DELAY_BUFFER_FRAMES],
            delay_r: [0.0; DELAY_BUFFER_FRAMES],
            delay_cursor: 0,
            delay_offset_frames,
        })
    }

    pub const fn spec(&self) -> DemoBootstrapSpec {
        self.spec
    }

    pub const fn frame_cursor(&self) -> u64 {
        self.frame_cursor
    }

    pub const fn preset_metadata(&self) -> DemoPresetMetadata {
        self.preset
    }

    pub fn reset(&mut self) {
        self.frame_cursor = 0;
        self.last_step = None;
        for voice in &mut self.voices {
            voice.reset();
        }
        self.delay_l.fill(0.0);
        self.delay_r.fill(0.0);
        self.delay_cursor = 0;
    }

    fn render_single_frame(&mut self) -> (f32, f32) {
        let cur_step = step_index_for_frame(
            self.frame_cursor,
            self.spec.sample_rate_hz,
            self.spec.bpm_milli,
        );
        if self.last_step != Some(cur_step) {
            self.last_step = Some(cur_step);
            for track_idx in 0..self.preset.track_count {
                let trigger = trigger_for_step(self.spec.demo_id, track_idx, cur_step);
                self.voices[track_idx].trigger(trigger);
            }
        }

        let sr = self.spec.sample_rate_hz as f32;
        let mut mix_l = 0.0_f32;
        let mut mix_r = 0.0_f32;
        let mut send_sum = 0.0_f32;

        for track_idx in 0..self.preset.track_count {
            let (l, r, send) = self.voices[track_idx].next_sample(sr);
            mix_l += l;
            mix_r += r;
            send_sum += send;
        }

        let read_idx = (self.delay_cursor + DELAY_BUFFER_FRAMES - self.delay_offset_frames)
            % DELAY_BUFFER_FRAMES;
        let tap_l = flush_denormal_f32(self.delay_l[read_idx]);
        let tap_r = flush_denormal_f32(self.delay_r[read_idx]);

        let fb = self.preset.delay_feedback;
        self.delay_l[self.delay_cursor] = flush_denormal_f32(send_sum + tap_r * fb);
        self.delay_r[self.delay_cursor] = flush_denormal_f32(send_sum * 0.85 + tap_l * fb);
        self.delay_cursor = (self.delay_cursor + 1) % DELAY_BUFFER_FRAMES;

        let driven_l = (mix_l + tap_l * 0.30) * self.preset.drive_gain;
        let driven_r = (mix_r + tap_r * 0.30) * self.preset.drive_gain;
        let (out_l, out_r) = soft_limit_stereo_pair(driven_l, driven_r, DEMO_SOFT_LIMITER_CEILING);

        if self.preset.track_count == DEMO_BOOTSTRAP_MAX_TRACKS {
            let peak_pair = out_l.abs().max(out_r.abs());
            self.voices[DEMO_BOOTSTRAP_MAX_TRACKS - 1].record_bus_sample(peak_pair);
        }

        self.frame_cursor = self.frame_cursor.saturating_add(1);
        (out_l, out_r)
    }

    pub fn process_block_rt(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let frames = out_l.len().min(out_r.len());
        for idx in 0..frames {
            let (l, r) = self.render_single_frame();
            out_l[idx] = l;
            out_r[idx] = r;
        }
    }

    pub fn render_offline_stereo(
        &mut self,
        total_frames: usize,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        self.reset();
        let frames = total_frames.min(out_l.len()).min(out_r.len());
        for idx in 0..frames {
            let (l, r) = self.render_single_frame();
            out_l[idx] = l;
            out_r[idx] = r;
        }
    }

    pub fn compute_golden_checksum(&mut self, total_frames: usize) -> u64 {
        self.reset();
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mut remaining = total_frames;
        let mut buf_l = [0.0_f32; DEMO_BOOTSTRAP_BLOCK_FRAMES];
        let mut buf_r = [0.0_f32; DEMO_BOOTSTRAP_BLOCK_FRAMES];

        while remaining > 0 {
            let chunk = remaining.min(DEMO_BOOTSTRAP_BLOCK_FRAMES);
            self.process_block_rt(&mut buf_l[..chunk], &mut buf_r[..chunk]);
            for idx in 0..chunk {
                let l_bits = buf_l[idx].to_bits();
                let r_bits = buf_r[idx].to_bits();
                hash ^= u64::from(l_bits);
                hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
                hash ^= u64::from(r_bits);
                hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            }
            remaining -= chunk;
        }
        hash
    }

    pub fn track_summaries(&self) -> [DemoTrackSummary; DEMO_BOOTSTRAP_MAX_TRACKS] {
        std::array::from_fn(|idx| self.voices[idx].summary())
    }
}
