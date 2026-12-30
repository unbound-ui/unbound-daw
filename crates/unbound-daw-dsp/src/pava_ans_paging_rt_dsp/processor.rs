use super::ans_tracker::AnsTrackerState;
use super::filters::{BiquadFilter, BrickWallLimiter, GainSmoother};
use super::params::{
    MAX_PAVA_RT_BLOCK_FRAMES, MAX_PAVA_RT_ZONES, PavaAnsDspError, PavaAnsPagingRtConfig,
    PavaAnsPagingRtTelemetry, PavaTestSignalMode, PavaZoneRtConfig, db_to_linear, sanitize_sample,
    validate_config,
};
use super::test_signal::{PilotOscillator, TestSignalSynth};

const SPEECH_PRESENCE_FREQ_HZ: f32 = 2_800.0;
const SPEECH_HPF_Q: f32 = 0.707_106_77;
const SPEECH_PRESENCE_Q: f32 = 1.0;

#[derive(Debug, Clone, Copy, Default)]
struct ZoneDspState {
    ans: AnsTrackerState,
    speech_hpf: BiquadFilter,
    speech_presence: BiquadFilter,
    duck_smoother: GainSmoother,
    limiter: BrickWallLimiter,
    pilot: PilotOscillator,
}

impl ZoneDspState {
    fn configure(&mut self, sample_rate_hz: f32, cfg: &PavaZoneRtConfig) {
        self.ans.configure(sample_rate_hz, cfg);
        self.speech_hpf
            .configure_highpass(sample_rate_hz, cfg.speech_hpf_hz, SPEECH_HPF_Q);
        self.speech_presence.configure_peaking(
            sample_rate_hz,
            SPEECH_PRESENCE_FREQ_HZ,
            SPEECH_PRESENCE_Q,
            cfg.speech_presence_boost_db,
        );
        self.duck_smoother.configure(sample_rate_hz, 5.0, 120.0);
        self.limiter.configure(sample_rate_hz);
        self.pilot.configure(sample_rate_hz);
    }

    fn reset(&mut self) {
        self.ans.reset();
        self.speech_hpf.reset();
        self.speech_presence.reset();
        self.duck_smoother.reset(1.0);
        self.limiter.reset();
        self.pilot.reset();
    }
}

pub struct PavaAnsPagingRtProcessor {
    sample_rate_hz: f32,
    zone_count: usize,
    config: PavaAnsPagingRtConfig,
    processed_frames: u64,
    zones: [ZoneDspState; MAX_PAVA_RT_ZONES],
    test_synth: TestSignalSynth,
}

impl PavaAnsPagingRtProcessor {
    pub fn new(config: PavaAnsPagingRtConfig) -> Result<Self, PavaAnsDspError> {
        validate_config(&config)?;
        let mut proc = Self {
            sample_rate_hz: config.sample_rate_hz,
            zone_count: config.zone_count,
            config,
            processed_frames: 0,
            zones: [ZoneDspState::default(); MAX_PAVA_RT_ZONES],
            test_synth: TestSignalSynth::default(),
        };
        proc.reconfigure_all();
        Ok(proc)
    }

    pub fn update_config(&mut self, config: PavaAnsPagingRtConfig) -> Result<(), PavaAnsDspError> {
        validate_config(&config)?;
        self.sample_rate_hz = config.sample_rate_hz;
        self.zone_count = config.zone_count;
        self.config = config;
        self.reconfigure_all();
        Ok(())
    }

    pub fn reset(&mut self) {
        let mut idx = 0usize;
        while idx < MAX_PAVA_RT_ZONES {
            self.zones[idx].reset();
            idx += 1;
        }
        self.test_synth.reset();
        self.processed_frames = 0;
    }

    fn reconfigure_all(&mut self) {
        self.test_synth.configure(self.sample_rate_hz);
        let mut idx = 0usize;
        while idx < self.zone_count {
            self.zones[idx].configure(self.sample_rate_hz, &self.config.zones[idx]);
            idx += 1;
        }
    }

    pub fn process_block_rt(
        &mut self,
        paging_inputs: &[&[f32]],
        bgm_inputs: &[&[f32]],
        ambient_mic_inputs: &[&[f32]],
        zone_outputs: &mut [&mut [f32]],
    ) -> Result<PavaAnsPagingRtTelemetry, PavaAnsDspError> {
        let count = self.zone_count;
        if paging_inputs.len() != count
            || bgm_inputs.len() != count
            || ambient_mic_inputs.len() != count
            || zone_outputs.len() != count
        {
            return Err(PavaAnsDspError::BufferShapeMismatch);
        }

        let frames = zone_outputs[0].len();
        if frames > MAX_PAVA_RT_BLOCK_FRAMES {
            return Err(PavaAnsDspError::BufferShapeMismatch);
        }

        let mut z = 0usize;
        while z < count {
            if paging_inputs[z].len() != frames
                || bgm_inputs[z].len() != frames
                || ambient_mic_inputs[z].len() != frames
                || zone_outputs[z].len() != frames
            {
                return Err(PavaAnsDspError::BufferShapeMismatch);
            }
            z += 1;
        }

        let mut telemetry = PavaAnsPagingRtTelemetry::default();
        let mut sanitized_count = 0u32;
        let mut peak_linear = [0.0_f32; MAX_PAVA_RT_ZONES];
        let test_mode = self.config.test_signal_mode;
        let test_target = self.config.test_signal_target_zone;
        let test_gain = db_to_linear(self.config.test_signal_level_dbfs);

        let mut zone_idx = 0usize;
        while zone_idx < count {
            self.zones[zone_idx].limiter.begin_block();
            zone_idx += 1;
        }

        let mut frame = 0usize;
        while frame < frames {
            let raw_test = self.test_synth.next_sample(test_mode) * test_gain;
            let mut idx = 0usize;
            while idx < count {
                let zcfg = &self.config.zones[idx];
                let page_s = sanitize_sample(paging_inputs[idx][frame], &mut sanitized_count);
                let bgm_s = sanitize_sample(bgm_inputs[idx][frame], &mut sanitized_count);
                let amb_s = sanitize_sample(ambient_mic_inputs[idx][frame], &mut sanitized_count);

                if !zcfg.enabled {
                    zone_outputs[idx][frame] = 0.0;
                    idx += 1;
                    continue;
                }

                let state = &mut self.zones[idx];
                let ans_boost_db = state.ans.process_sample(amb_s, zcfg);
                let ans_gain = db_to_linear(ans_boost_db);

                let priority_active = zcfg.emergency_active || zcfg.paging_active;
                let duck_target = if priority_active {
                    db_to_linear(zcfg.bgm_duck_db.min(0.0))
                } else {
                    1.0
                };
                let duck_gain = state.duck_smoother.next(duck_target);

                let mut speech = if priority_active { page_s } else { 0.0 };
                if idx == test_target
                    && matches!(
                        test_mode,
                        PavaTestSignalMode::StipaSevenBandModulated
                            | PavaTestSignalMode::EmergencyAlertChime
                    )
                {
                    speech += raw_test;
                }
                let speech_hp = state.speech_hpf.process(speech);
                let speech_eq = state.speech_presence.process(speech_hp);

                let mut mixed = (speech_eq + bgm_s * duck_gain) * ans_gain;
                if zcfg.pilot_tone_enabled {
                    mixed += state.pilot.next_sample() * db_to_linear(zcfg.pilot_tone_level_dbfs);
                }
                if idx == test_target && test_mode == PavaTestSignalMode::PilotTone20kHz {
                    mixed += raw_test;
                }

                let limited = state.limiter.process(mixed);
                let out = sanitize_sample(limited, &mut sanitized_count);
                let abs_out = out.abs();
                if abs_out > peak_linear[idx] {
                    peak_linear[idx] = abs_out;
                }
                zone_outputs[idx][frame] = out;
                idx += 1;
            }
            frame += 1;
        }

        self.processed_frames = self.processed_frames.saturating_add(frames as u64);

        let mut active_zones = 0usize;
        let mut t = 0usize;
        while t < count {
            if self.config.zones[t].enabled {
                active_zones += 1;
            }
            telemetry.ambient_noise_dbfs[t] = self.zones[t].ans.ambient_noise_dbfs();
            telemetry.applied_ans_boost_db[t] = self.zones[t].ans.applied_boost_db();
            telemetry.ans_frozen_mask[t] = self.zones[t].ans.is_frozen();
            telemetry.limiter_gain_reduction_db[t] = self.zones[t].limiter.max_gain_reduction_db();
            telemetry.zone_output_peak_linear[t] = peak_linear[t];
            t += 1;
        }
        telemetry.active_zones = active_zones;
        telemetry.sanitized_sample_count = sanitized_count;
        telemetry.processed_frames = self.processed_frames;

        Ok(telemetry)
    }

    pub fn render_offline_reference(
        config: PavaAnsPagingRtConfig,
        paging_inputs: &[&[f32]],
        bgm_inputs: &[&[f32]],
        ambient_mic_inputs: &[&[f32]],
    ) -> Result<(Vec<Vec<f32>>, PavaAnsPagingRtTelemetry), PavaAnsDspError> {
        let mut proc = Self::new(config)?;
        let count = config.zone_count;
        if paging_inputs.len() != count
            || bgm_inputs.len() != count
            || ambient_mic_inputs.len() != count
        {
            return Err(PavaAnsDspError::BufferShapeMismatch);
        }
        let total_frames = paging_inputs[0].len();
        let mut z = 0usize;
        while z < count {
            if paging_inputs[z].len() != total_frames
                || bgm_inputs[z].len() != total_frames
                || ambient_mic_inputs[z].len() != total_frames
            {
                return Err(PavaAnsDspError::BufferShapeMismatch);
            }
            z += 1;
        }

        let mut outputs: Vec<Vec<f32>> = Vec::with_capacity(count);
        let mut init_idx = 0usize;
        while init_idx < count {
            outputs.push(vec![0.0_f32; total_frames]);
            init_idx += 1;
        }

        let mut last_telemetry = PavaAnsPagingRtTelemetry::default();
        let mut offset = 0usize;
        while offset < total_frames {
            let chunk = (total_frames - offset).min(MAX_PAVA_RT_BLOCK_FRAMES);
            let end = offset + chunk;

            let mut page_slices: [&[f32]; MAX_PAVA_RT_ZONES] = [&[]; MAX_PAVA_RT_ZONES];
            let mut bgm_slices: [&[f32]; MAX_PAVA_RT_ZONES] = [&[]; MAX_PAVA_RT_ZONES];
            let mut amb_slices: [&[f32]; MAX_PAVA_RT_ZONES] = [&[]; MAX_PAVA_RT_ZONES];
            let mut out_chunk: Vec<Vec<f32>> = vec![vec![0.0_f32; chunk]; count];
            let mut ch = 0usize;
            while ch < count {
                page_slices[ch] = &paging_inputs[ch][offset..end];
                bgm_slices[ch] = &bgm_inputs[ch][offset..end];
                amb_slices[ch] = &ambient_mic_inputs[ch][offset..end];
                ch += 1;
            }
            let mut out_refs: Vec<&mut [f32]> =
                out_chunk.iter_mut().map(|v| v.as_mut_slice()).collect();
            last_telemetry = proc.process_block_rt(
                &page_slices[..count],
                &bgm_slices[..count],
                &amb_slices[..count],
                &mut out_refs,
            )?;

            let mut c = 0usize;
            while c < count {
                outputs[c][offset..end].copy_from_slice(&out_chunk[c]);
                c += 1;
            }
            offset = end;
        }

        Ok((outputs, last_telemetry))
    }
}
