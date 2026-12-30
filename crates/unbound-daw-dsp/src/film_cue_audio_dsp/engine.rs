use serde::{Deserialize, Serialize};

use crate::film_cue_audio_dsp::cue_synth::{
    ClickEvent, ClickFrequencies, ClickKind, DEFAULT_CLICK_BEAT_FREQ_HZ,
    DEFAULT_CLICK_COUNT_IN_ACCENT_FREQ_HZ, DEFAULT_CLICK_COUNT_IN_BEAT_FREQ_HZ,
    DEFAULT_CLICK_DOWNBEAT_FREQ_HZ, DEFAULT_CLICK_DURATION_MS, DEFAULT_CLICK_GAIN,
    DEFAULT_CLICK_SUBDIVISION_FREQ_HZ, DEFAULT_STREAMER_DURATION_MS, DEFAULT_STREAMER_END_FREQ_HZ,
    DEFAULT_STREAMER_GAIN, DEFAULT_STREAMER_START_FREQ_HZ, DEFAULT_TWO_POP_DURATION_MS,
    DEFAULT_TWO_POP_FREQ_HZ, DEFAULT_TWO_POP_GAIN, MetronomeGridConfig, StreamerCueEvent,
    TwoPopEvent,
};
use crate::film_cue_audio_dsp::error::FilmCueAudioError;
use crate::film_cue_audio_dsp::ltc_codec::{LtcFrameRate, LtcTimecode, evaluate_ltc_sample_at};
use crate::smoother::flush_denormal;

pub const MAX_SCHEDULED_TWO_POPS: usize = 64;
pub const MAX_SCHEDULED_STREAMERS: usize = 32;
pub const MAX_SCHEDULED_CLICKS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SignalRouting {
    LeftOnly,
    RightOnly,
    Both,
}

impl SignalRouting {
    const fn route(self, sample: f32) -> (f32, f32) {
        match self {
            Self::LeftOnly => (sample, 0.0),
            Self::RightOnly => (0.0, sample),
            Self::Both => (sample, sample),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CueAudioConfig {
    pub sample_rate_hz: f64,
    pub ltc_frame_rate: LtcFrameRate,
    pub ltc_enabled: bool,
    pub ltc_start_frame: u64,
    pub ltc_gain: f32,
    pub ltc_routing: SignalRouting,
    pub cue_routing: SignalRouting,
    pub streamer_duration_ms: f64,
    pub streamer_start_freq_hz: f64,
    pub streamer_end_freq_hz: f64,
    pub streamer_gain: f32,
    pub two_pop_duration_ms: f64,
    pub two_pop_freq_hz: f64,
    pub two_pop_gain: f32,
    pub click_duration_ms: f64,
    pub click_gain: f32,
    pub click_downbeat_freq_hz: f64,
    pub click_beat_freq_hz: f64,
    pub click_subdivision_freq_hz: f64,
    pub click_count_in_accent_freq_hz: f64,
    pub click_count_in_beat_freq_hz: f64,
    pub metronome: MetronomeGridConfig,
    pub master_ceiling: f32,
}

impl Default for CueAudioConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            ltc_frame_rate: LtcFrameRate::Fps24,
            ltc_enabled: true,
            ltc_start_frame: 0,
            ltc_gain: 0.5,
            ltc_routing: SignalRouting::LeftOnly,
            cue_routing: SignalRouting::RightOnly,
            streamer_duration_ms: DEFAULT_STREAMER_DURATION_MS,
            streamer_start_freq_hz: DEFAULT_STREAMER_START_FREQ_HZ,
            streamer_end_freq_hz: DEFAULT_STREAMER_END_FREQ_HZ,
            streamer_gain: DEFAULT_STREAMER_GAIN,
            two_pop_duration_ms: DEFAULT_TWO_POP_DURATION_MS,
            two_pop_freq_hz: DEFAULT_TWO_POP_FREQ_HZ,
            two_pop_gain: DEFAULT_TWO_POP_GAIN,
            click_duration_ms: DEFAULT_CLICK_DURATION_MS,
            click_gain: DEFAULT_CLICK_GAIN,
            click_downbeat_freq_hz: DEFAULT_CLICK_DOWNBEAT_FREQ_HZ,
            click_beat_freq_hz: DEFAULT_CLICK_BEAT_FREQ_HZ,
            click_subdivision_freq_hz: DEFAULT_CLICK_SUBDIVISION_FREQ_HZ,
            click_count_in_accent_freq_hz: DEFAULT_CLICK_COUNT_IN_ACCENT_FREQ_HZ,
            click_count_in_beat_freq_hz: DEFAULT_CLICK_COUNT_IN_BEAT_FREQ_HZ,
            metronome: MetronomeGridConfig::default(),
            master_ceiling: 0.98,
        }
    }
}

impl CueAudioConfig {
    pub fn validate(&self) -> Result<(), FilmCueAudioError> {
        if !self.sample_rate_hz.is_finite() || !(8_000.0..=384_000.0).contains(&self.sample_rate_hz)
        {
            return Err(FilmCueAudioError::InvalidSampleRate);
        }
        if !self.ltc_gain.is_finite() || !(0.0..=1.0).contains(&self.ltc_gain) {
            return Err(FilmCueAudioError::InvalidConfig("ltc_gain"));
        }
        if !self.streamer_duration_ms.is_finite()
            || !(50.0..=15_000.0).contains(&self.streamer_duration_ms)
        {
            return Err(FilmCueAudioError::InvalidConfig("streamer_duration_ms"));
        }
        if !self.streamer_start_freq_hz.is_finite()
            || !self.streamer_end_freq_hz.is_finite()
            || !(20.0..=20_000.0).contains(&self.streamer_start_freq_hz)
            || !(20.0..=20_000.0).contains(&self.streamer_end_freq_hz)
        {
            return Err(FilmCueAudioError::InvalidConfig("streamer_freq_hz"));
        }
        if !self.streamer_gain.is_finite() || !(0.0..=1.0).contains(&self.streamer_gain) {
            return Err(FilmCueAudioError::InvalidConfig("streamer_gain"));
        }
        if !self.two_pop_duration_ms.is_finite()
            || !(5.0..=500.0).contains(&self.two_pop_duration_ms)
        {
            return Err(FilmCueAudioError::InvalidConfig("two_pop_duration_ms"));
        }
        if !self.two_pop_freq_hz.is_finite() || !(20.0..=20_000.0).contains(&self.two_pop_freq_hz) {
            return Err(FilmCueAudioError::InvalidConfig("two_pop_freq_hz"));
        }
        if !self.two_pop_gain.is_finite() || !(0.0..=1.0).contains(&self.two_pop_gain) {
            return Err(FilmCueAudioError::InvalidConfig("two_pop_gain"));
        }
        if !self.click_duration_ms.is_finite() || !(1.0..=250.0).contains(&self.click_duration_ms) {
            return Err(FilmCueAudioError::InvalidConfig("click_duration_ms"));
        }
        if !self.click_gain.is_finite() || !(0.0..=1.0).contains(&self.click_gain) {
            return Err(FilmCueAudioError::InvalidConfig("click_gain"));
        }
        for freq in [
            self.click_downbeat_freq_hz,
            self.click_beat_freq_hz,
            self.click_subdivision_freq_hz,
            self.click_count_in_accent_freq_hz,
            self.click_count_in_beat_freq_hz,
        ] {
            if !freq.is_finite() || !(20.0..=20_000.0).contains(&freq) {
                return Err(FilmCueAudioError::InvalidConfig("click_freq_hz"));
            }
        }
        if !self.metronome.bpm.is_finite() || !(20.0..=400.0).contains(&self.metronome.bpm) {
            return Err(FilmCueAudioError::InvalidConfig("metronome.bpm"));
        }
        if self.metronome.beats_per_bar == 0 || self.metronome.subdivisions_per_beat == 0 {
            return Err(FilmCueAudioError::InvalidConfig("metronome.meter"));
        }
        if !self.master_ceiling.is_finite() || !(0.05..=1.0).contains(&self.master_ceiling) {
            return Err(FilmCueAudioError::InvalidConfig("master_ceiling"));
        }
        Ok(())
    }

    const fn click_frequencies(&self) -> ClickFrequencies {
        ClickFrequencies {
            downbeat_hz: self.click_downbeat_freq_hz,
            beat_hz: self.click_beat_freq_hz,
            subdivision_hz: self.click_subdivision_freq_hz,
            count_in_accent_hz: self.click_count_in_accent_freq_hz,
            count_in_beat_hz: self.click_count_in_beat_freq_hz,
        }
    }

    fn click_duration_samples(&self) -> u64 {
        ((self.click_duration_ms * 0.001) * self.sample_rate_hz)
            .round()
            .max(1.0) as u64
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CueBlockTelemetry {
    pub frames_processed: usize,
    pub peak_l: f32,
    pub peak_r: f32,
    pub last_ltc_frame: u64,
    pub last_timecode: LtcTimecode,
    pub active_two_pops: usize,
    pub active_streamers: usize,
    pub active_clicks: usize,
}

impl Default for CueBlockTelemetry {
    fn default() -> Self {
        Self {
            frames_processed: 0,
            peak_l: 0.0,
            peak_r: 0.0,
            last_ltc_frame: 0,
            last_timecode: LtcTimecode::ZERO_NDF,
            active_two_pops: 0,
            active_streamers: 0,
            active_clicks: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueOfflineRenderOutput {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub telemetry: CueBlockTelemetry,
}

#[derive(Debug, Clone)]
pub struct FilmCueAudioEngine {
    config: CueAudioConfig,
    two_pops: [TwoPopEvent; MAX_SCHEDULED_TWO_POPS],
    two_pop_len: usize,
    streamers: [StreamerCueEvent; MAX_SCHEDULED_STREAMERS],
    streamer_len: usize,
    clicks: [ClickEvent; MAX_SCHEDULED_CLICKS],
    click_len: usize,
}

impl FilmCueAudioEngine {
    pub fn new(config: CueAudioConfig) -> Result<Self, FilmCueAudioError> {
        config.validate()?;
        let empty_pop = TwoPopEvent {
            trigger_sample: 0,
            duration_samples: 1,
            freq_hz: DEFAULT_TWO_POP_FREQ_HZ,
            gain: 0.0,
        };
        let empty_streamer = StreamerCueEvent {
            start_sample: 0,
            duration_samples: 1,
            start_freq_hz: DEFAULT_STREAMER_START_FREQ_HZ,
            end_freq_hz: DEFAULT_STREAMER_END_FREQ_HZ,
            gain: 0.0,
        };
        let empty_click = ClickEvent {
            trigger_sample: 0,
            duration_samples: 1,
            freq_hz: DEFAULT_CLICK_BEAT_FREQ_HZ,
            gain: 0.0,
            kind: ClickKind::Beat,
        };
        Ok(Self {
            config,
            two_pops: [empty_pop; MAX_SCHEDULED_TWO_POPS],
            two_pop_len: 0,
            streamers: [empty_streamer; MAX_SCHEDULED_STREAMERS],
            streamer_len: 0,
            clicks: [empty_click; MAX_SCHEDULED_CLICKS],
            click_len: 0,
        })
    }

    pub const fn config(&self) -> &CueAudioConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: CueAudioConfig) -> Result<(), FilmCueAudioError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn clear_events(&mut self) {
        self.two_pop_len = 0;
        self.streamer_len = 0;
        self.click_len = 0;
    }

    pub fn schedule_two_pop(&mut self, trigger_sample: u64) -> Result<(), FilmCueAudioError> {
        if self.two_pop_len >= MAX_SCHEDULED_TWO_POPS {
            return Err(FilmCueAudioError::EventCapacityExceeded {
                max_capacity: MAX_SCHEDULED_TWO_POPS,
            });
        }
        self.two_pops[self.two_pop_len] = TwoPopEvent::from_ms(
            trigger_sample,
            self.config.two_pop_duration_ms,
            self.config.two_pop_freq_hz,
            self.config.two_pop_gain,
            self.config.sample_rate_hz,
        );
        self.two_pop_len += 1;
        Ok(())
    }

    pub fn schedule_streamer(&mut self, hit_sample: u64) -> Result<(), FilmCueAudioError> {
        if self.streamer_len >= MAX_SCHEDULED_STREAMERS {
            return Err(FilmCueAudioError::EventCapacityExceeded {
                max_capacity: MAX_SCHEDULED_STREAMERS,
            });
        }
        self.streamers[self.streamer_len] = StreamerCueEvent::ending_at_hit(
            hit_sample,
            self.config.streamer_duration_ms,
            self.config.streamer_start_freq_hz,
            self.config.streamer_end_freq_hz,
            self.config.streamer_gain,
            self.config.sample_rate_hz,
        );
        self.streamer_len += 1;
        Ok(())
    }

    pub fn schedule_click(
        &mut self,
        trigger_sample: u64,
        kind: ClickKind,
    ) -> Result<(), FilmCueAudioError> {
        if self.click_len >= MAX_SCHEDULED_CLICKS {
            return Err(FilmCueAudioError::EventCapacityExceeded {
                max_capacity: MAX_SCHEDULED_CLICKS,
            });
        }
        let (freq_hz, scale) = match kind {
            ClickKind::CountInAccent => (self.config.click_count_in_accent_freq_hz, 1.0_f32),
            ClickKind::CountInBeat => (self.config.click_count_in_beat_freq_hz, 0.85_f32),
            ClickKind::Downbeat => (self.config.click_downbeat_freq_hz, 1.0_f32),
            ClickKind::Beat => (self.config.click_beat_freq_hz, 0.8_f32),
            ClickKind::Subdivision => (self.config.click_subdivision_freq_hz, 0.55_f32),
        };
        self.clicks[self.click_len] = ClickEvent {
            trigger_sample,
            duration_samples: self.config.click_duration_samples(),
            freq_hz,
            gain: self.config.click_gain * scale,
            kind,
        };
        self.click_len += 1;
        Ok(())
    }

    pub fn process_block(
        &mut self,
        start_sample: u64,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> CueBlockTelemetry {
        let frames = out_l.len().min(out_r.len());
        for s in out_l.iter_mut().skip(frames) {
            *s = 0.0;
        }
        for s in out_r.iter_mut().skip(frames) {
            *s = 0.0;
        }

        let mut telemetry = CueBlockTelemetry {
            frames_processed: frames,
            ..CueBlockTelemetry::default()
        };
        if frames == 0 {
            return telemetry;
        }

        let sr = self.config.sample_rate_hz;
        let click_dur = self.config.click_duration_samples();
        let click_freqs = self.config.click_frequencies();
        let ceiling = self.config.master_ceiling;

        for idx in 0..frames {
            let pos = start_sample.saturating_add(idx as u64);
            let mut l_acc = 0.0_f32;
            let mut r_acc = 0.0_f32;

            if self.config.ltc_enabled {
                let (ltc_s, abs_frame, tc) = evaluate_ltc_sample_at(
                    pos,
                    sr,
                    self.config.ltc_frame_rate,
                    self.config.ltc_start_frame,
                    self.config.ltc_gain,
                );
                let (ll, lr) = self.config.ltc_routing.route(ltc_s);
                l_acc += ll;
                r_acc += lr;
                telemetry.last_ltc_frame = abs_frame;
                telemetry.last_timecode = tc;
            }

            let mut cue_acc = 0.0_f32;
            let mut active_pops = 0_usize;
            for pop in &self.two_pops[..self.two_pop_len] {
                if let Some(s) = pop.evaluate_at(pos, sr) {
                    cue_acc += s;
                    active_pops += 1;
                }
            }
            if active_pops > telemetry.active_two_pops {
                telemetry.active_two_pops = active_pops;
            }

            let mut active_streamers = 0_usize;
            for streamer in &self.streamers[..self.streamer_len] {
                if let Some(s) = streamer.evaluate_at(pos, sr) {
                    cue_acc += s;
                    active_streamers += 1;
                }
            }
            if active_streamers > telemetry.active_streamers {
                telemetry.active_streamers = active_streamers;
            }

            let mut active_clicks = 0_usize;
            for click in &self.clicks[..self.click_len] {
                if let Some(s) = click.evaluate_at(pos, sr) {
                    cue_acc += s;
                    active_clicks += 1;
                }
            }
            if let Some((grid_s, _kind)) = self.config.metronome.evaluate_grid_click(
                pos,
                sr,
                click_dur,
                self.config.click_gain,
                click_freqs,
            ) {
                cue_acc += grid_s;
                active_clicks += 1;
            }
            if active_clicks > telemetry.active_clicks {
                telemetry.active_clicks = active_clicks;
            }

            let (cl, cr) = self.config.cue_routing.route(cue_acc);
            l_acc += cl;
            r_acc += cr;

            let clean_l = sanitize_sample(l_acc, ceiling);
            let clean_r = sanitize_sample(r_acc, ceiling);
            out_l[idx] = clean_l;
            out_r[idx] = clean_r;

            let abs_l = clean_l.abs();
            let abs_r = clean_r.abs();
            if abs_l > telemetry.peak_l {
                telemetry.peak_l = abs_l;
            }
            if abs_r > telemetry.peak_r {
                telemetry.peak_r = abs_r;
            }
        }

        telemetry
    }

    pub fn render_offline(
        &mut self,
        start_sample: u64,
        total_frames: usize,
    ) -> Result<CueOfflineRenderOutput, FilmCueAudioError> {
        if total_frames == 0 {
            return Err(FilmCueAudioError::InvalidRenderLength {
                frames: total_frames,
            });
        }
        let mut left = vec![0.0_f32; total_frames];
        let mut right = vec![0.0_f32; total_frames];
        let telemetry = self.process_block(start_sample, &mut left, &mut right);
        Ok(CueOfflineRenderOutput {
            left,
            right,
            telemetry,
        })
    }
}

fn sanitize_sample(value: f32, ceiling: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    let clamped = value.clamp(-ceiling, ceiling);
    let flushed = flush_denormal(f64::from(clamped)) as f32;
    if flushed.is_subnormal() { 0.0 } else { flushed }
}
