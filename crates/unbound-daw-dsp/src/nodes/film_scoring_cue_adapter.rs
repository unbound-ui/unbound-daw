use unbound_daw_core::film_scoring_studio_bridge::FilmScoringStudioState;
use unbound_daw_core::film_timecode::FilmFrameRate;

use crate::BLOCK_FRAMES;
use crate::film_cue_audio_dsp::{
    ClickKind, CueAudioConfig, CueBlockTelemetry, CueOfflineRenderOutput, FilmCueAudioEngine,
    FilmCueAudioError, LtcFrameRate, SignalRouting,
};
use crate::smoother::{flush_denormal, param_key_hash};

const HASH_LTC_FRAME_RATE: u64 = param_key_hash("ltc_frame_rate");
const HASH_LTC_ENABLED: u64 = param_key_hash("ltc_enabled");
const HASH_LTC_GAIN: u64 = param_key_hash("ltc_gain");
const HASH_LTC_ROUTING: u64 = param_key_hash("ltc_routing");
const HASH_CUE_ROUTING: u64 = param_key_hash("cue_routing");
const HASH_STREAMER_DURATION_MS: u64 = param_key_hash("streamer_duration_ms");
const HASH_STREAMER_GAIN: u64 = param_key_hash("streamer_gain");
const HASH_TWO_POP_FREQ_HZ: u64 = param_key_hash("two_pop_freq_hz");
const HASH_TWO_POP_GAIN: u64 = param_key_hash("two_pop_gain");
const HASH_CLICK_ENABLED: u64 = param_key_hash("click_enabled");
const HASH_CLICK_BPM: u64 = param_key_hash("click_bpm");
const HASH_CLICK_GAIN: u64 = param_key_hash("click_gain");
const HASH_BYPASS: u64 = param_key_hash("bypass");

#[inline]
fn sanitize_f64(sample: f64) -> f64 {
    if !sample.is_finite() {
        return 0.0;
    }
    let flushed = flush_denormal(sample);
    flushed.clamp(-2.0, 2.0)
}

#[inline]
fn sanitize_f32(sample: f32) -> f32 {
    if !sample.is_finite() {
        return 0.0;
    }
    if sample.abs() < 1.0e-30 {
        0.0
    } else {
        sample.clamp(-2.0, 2.0)
    }
}

pub const fn film_frame_rate_to_ltc_rate(rate: FilmFrameRate) -> LtcFrameRate {
    match rate {
        FilmFrameRate::Fps23_976 | FilmFrameRate::Fps24 => LtcFrameRate::Fps24,
        FilmFrameRate::Fps25 | FilmFrameRate::Fps50 => LtcFrameRate::Fps25,
        FilmFrameRate::Fps29_97Drop => LtcFrameRate::Fps29_97Drop,
        FilmFrameRate::Fps29_97NonDrop
        | FilmFrameRate::Fps30
        | FilmFrameRate::Fps59_94
        | FilmFrameRate::Fps60 => LtcFrameRate::Fps30,
    }
}

pub fn cue_config_from_studio_state(
    state: &FilmScoringStudioState,
    sample_rate_hz: f64,
) -> CueAudioConfig {
    let mut cfg = CueAudioConfig {
        sample_rate_hz: if sample_rate_hz.is_finite() && sample_rate_hz >= 8_000.0 {
            sample_rate_hz
        } else {
            48_000.0
        },
        ltc_frame_rate: film_frame_rate_to_ltc_rate(state.settings.frame_rate),
        ltc_enabled: state.ltc_enabled,
        ltc_gain: if state.ltc_gain.is_finite() {
            state.ltc_gain.clamp(0.0, 1.0)
        } else {
            0.35
        },
        streamer_duration_ms: if state.streamer_duration_ms.is_finite() {
            state.streamer_duration_ms.clamp(200.0, 10_000.0)
        } else {
            2_000.0
        },
        streamer_gain: if state.streamer_enabled && state.cue_gain.is_finite() {
            (state.cue_gain * 0.5).clamp(0.0, 1.0)
        } else {
            0.0
        },
        two_pop_freq_hz: if state.two_pop_freq_hz.is_finite() {
            state.two_pop_freq_hz.clamp(100.0, 8_000.0)
        } else {
            1_000.0
        },
        two_pop_gain: if state.punch_enabled && state.cue_gain.is_finite() {
            state.cue_gain.clamp(0.0, 1.0)
        } else {
            0.0
        },
        click_gain: if state.click_enabled && state.cue_gain.is_finite() {
            state.cue_gain.clamp(0.0, 1.0)
        } else {
            0.0
        },
        ..CueAudioConfig::default()
    };
    cfg.metronome.enabled = state.click_enabled;
    cfg.metronome.bpm = if state.active_bpm.is_finite() {
        state.active_bpm.clamp(20.0, 300.0)
    } else {
        120.0
    };
    cfg.metronome.beats_per_bar = state.active_meter.numerator.clamp(1, 32);
    cfg
}

#[derive(Debug, Clone)]
pub struct FilmScoringCueNode {
    engine: FilmCueAudioEngine,
    config: CueAudioConfig,
    scratch_l: [f32; BLOCK_FRAMES],
    scratch_r: [f32; BLOCK_FRAMES],
    sample_cursor: u64,
    last_telemetry: CueBlockTelemetry,
    bypass: bool,
}

impl FilmScoringCueNode {
    #[must_use]
    pub fn new(sample_rate_hz: f64, mut config: CueAudioConfig, bypass: bool) -> Self {
        config.sample_rate_hz = if sample_rate_hz.is_finite() && sample_rate_hz >= 8_000.0 {
            sample_rate_hz
        } else {
            48_000.0
        };
        let engine = FilmCueAudioEngine::new(config).unwrap_or_else(|_| {
            let fallback = CueAudioConfig {
                sample_rate_hz: 48_000.0,
                ..CueAudioConfig::default()
            };
            match FilmCueAudioEngine::new(fallback) {
                Ok(eng) => eng,
                Err(_) => unreachable!(),
            }
        });
        let applied_cfg = *engine.config();
        Self {
            engine,
            config: applied_cfg,
            scratch_l: [0.0; BLOCK_FRAMES],
            scratch_r: [0.0; BLOCK_FRAMES],
            sample_cursor: 0,
            last_telemetry: CueBlockTelemetry::default(),
            bypass,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) {
        if !sample_rate_hz.is_finite() || sample_rate_hz < 8_000.0 {
            return;
        }
        let mut next = self.config;
        next.sample_rate_hz = sample_rate_hz;
        if self.engine.set_config(next).is_ok() {
            self.config = next;
        }
    }

    pub fn set_tempo_bpm(&mut self, bpm: f64) {
        if !bpm.is_finite() {
            return;
        }
        let mut next = self.config;
        next.metronome.bpm = bpm.clamp(20.0, 300.0);
        if self.engine.set_config(next).is_ok() {
            self.config = next;
        }
    }

    pub fn set_transport_sample(&mut self, sample: u64) {
        self.sample_cursor = sample;
    }

    #[must_use]
    pub const fn sample_cursor(&self) -> u64 {
        self.sample_cursor
    }

    #[must_use]
    pub const fn config(&self) -> &CueAudioConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: CueAudioConfig) -> Result<(), FilmCueAudioError> {
        self.engine.set_config(config)?;
        self.config = config;
        Ok(())
    }

    pub fn clear_events(&mut self) {
        self.engine.clear_events();
    }

    pub fn schedule_two_pop(&mut self, trigger_sample: u64) -> Result<(), FilmCueAudioError> {
        self.engine.schedule_two_pop(trigger_sample)
    }

    pub fn schedule_streamer(&mut self, hit_sample: u64) -> Result<(), FilmCueAudioError> {
        self.engine.schedule_streamer(hit_sample)
    }

    pub fn schedule_click(
        &mut self,
        trigger_sample: u64,
        kind: ClickKind,
    ) -> Result<(), FilmCueAudioError> {
        self.engine.schedule_click(trigger_sample, kind)
    }

    pub fn reset(&mut self) {
        self.sample_cursor = 0;
        self.last_telemetry = CueBlockTelemetry::default();
        self.scratch_l.fill(0.0);
        self.scratch_r.fill(0.0);
    }

    #[must_use]
    pub const fn last_telemetry(&self) -> CueBlockTelemetry {
        self.last_telemetry
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let mut next = self.config;
        match param_hash {
            HASH_LTC_ENABLED => {
                next.ltc_enabled = value >= 0.5;
            }
            HASH_LTC_GAIN => {
                next.ltc_gain = (value as f32).clamp(0.0, 1.0);
            }
            HASH_STREAMER_DURATION_MS => {
                next.streamer_duration_ms = value.clamp(200.0, 10_000.0);
            }
            HASH_STREAMER_GAIN => {
                next.streamer_gain = (value as f32).clamp(0.0, 1.0);
            }
            HASH_TWO_POP_FREQ_HZ => {
                next.two_pop_freq_hz = value.clamp(100.0, 8_000.0);
            }
            HASH_TWO_POP_GAIN => {
                next.two_pop_gain = (value as f32).clamp(0.0, 1.0);
            }
            HASH_CLICK_ENABLED => {
                next.metronome.enabled = value >= 0.5;
            }
            HASH_CLICK_BPM => {
                next.metronome.bpm = value.clamp(20.0, 300.0);
            }
            HASH_CLICK_GAIN => {
                next.click_gain = (value as f32).clamp(0.0, 1.0);
            }
            HASH_BYPASS => {
                self.bypass = value >= 0.5;
                return true;
            }
            _ => return false,
        }
        if self.engine.set_config(next).is_ok() {
            self.config = next;
            true
        } else {
            false
        }
    }

    pub fn set_enum_index_by_hash(&mut self, param_hash: u64, index: u16) -> bool {
        let mut next = self.config;
        match param_hash {
            HASH_LTC_FRAME_RATE => {
                next.ltc_frame_rate = match index {
                    0 => LtcFrameRate::Fps24,
                    1 => LtcFrameRate::Fps25,
                    2 => LtcFrameRate::Fps29_97Drop,
                    3 => LtcFrameRate::Fps30,
                    _ => return false,
                };
            }
            HASH_LTC_ROUTING => {
                next.ltc_routing = match index {
                    0 => SignalRouting::LeftOnly,
                    1 => SignalRouting::RightOnly,
                    2 => SignalRouting::Both,
                    _ => return false,
                };
            }
            HASH_CUE_ROUTING => {
                next.cue_routing = match index {
                    0 => SignalRouting::LeftOnly,
                    1 => SignalRouting::RightOnly,
                    2 => SignalRouting::Both,
                    _ => return false,
                };
            }
            _ => return false,
        }
        if self.engine.set_config(next).is_ok() {
            self.config = next;
            true
        } else {
            false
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
        let max_len = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        let clamped_end = end.min(max_len);
        if start >= clamped_end {
            return;
        }
        if self.bypass {
            for i in start..clamped_end {
                out_l[i] = sanitize_f64(in_l[i]);
                out_r[i] = sanitize_f64(in_r[i]);
            }
            self.sample_cursor = self
                .sample_cursor
                .saturating_add((clamped_end - start) as u64);
            return;
        }

        let mut offset = start;
        while offset < clamped_end {
            let chunk = (clamped_end - offset).min(BLOCK_FRAMES);
            let sl = &mut self.scratch_l[..chunk];
            let sr = &mut self.scratch_r[..chunk];
            let telemetry = self.engine.process_block(self.sample_cursor, sl, sr);
            self.last_telemetry = telemetry;
            for i in 0..chunk {
                let idx = offset + i;
                let base_l = sanitize_f64(in_l[idx]);
                let base_r = sanitize_f64(in_r[idx]);
                let cue_l = f64::from(sanitize_f32(sl[i]));
                let cue_r = f64::from(sanitize_f32(sr[i]));
                out_l[idx] = sanitize_f64(base_l + cue_l);
                out_r[idx] = sanitize_f64(base_r + cue_r);
            }
            self.sample_cursor = self.sample_cursor.saturating_add(chunk as u64);
            offset += chunk;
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
        let max_len = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        let clamped_end = end.min(max_len);
        if start >= clamped_end {
            return;
        }
        if self.bypass {
            for i in start..clamped_end {
                out_l[i] = sanitize_f32(in_l[i]);
                out_r[i] = sanitize_f32(in_r[i]);
            }
            self.sample_cursor = self
                .sample_cursor
                .saturating_add((clamped_end - start) as u64);
            return;
        }

        let mut offset = start;
        while offset < clamped_end {
            let chunk = (clamped_end - offset).min(BLOCK_FRAMES);
            let sl = &mut self.scratch_l[..chunk];
            let sr = &mut self.scratch_r[..chunk];
            let telemetry = self.engine.process_block(self.sample_cursor, sl, sr);
            self.last_telemetry = telemetry;
            for i in 0..chunk {
                let idx = offset + i;
                let base_l = sanitize_f32(in_l[idx]);
                let base_r = sanitize_f32(in_r[idx]);
                out_l[idx] = sanitize_f32(base_l + sanitize_f32(sl[i]));
                out_r[idx] = sanitize_f32(base_r + sanitize_f32(sr[i]));
            }
            self.sample_cursor = self.sample_cursor.saturating_add(chunk as u64);
            offset += chunk;
        }
    }

    pub fn render_offline(
        &mut self,
        start_sample: u64,
        total_frames: usize,
    ) -> Result<CueOfflineRenderOutput, FilmCueAudioError> {
        self.engine.render_offline(start_sample, total_frames)
    }
}
