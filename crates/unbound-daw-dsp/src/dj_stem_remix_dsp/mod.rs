pub mod crossfader_beatfx;
pub mod isolator_filter;
pub mod varispeed_keylock;
pub mod whitebox_stem_splitter;

#[cfg(test)]
mod tests;

use crate::smoother::{ParamSmoother, flush_denormal};

pub use crossfader_beatfx::{
    BeatFxKind, BeatFxParams, BeatFxProcessor, CrossfaderAssign, CrossfaderCurve,
    evaluate_crossfader_gains,
};
pub use isolator_filter::{BipolarColorFilter, IsolatorEqParams, ThreeBandIsolatorEq};
pub use varispeed_keylock::{
    DeckLoopRange, DeckPlaybackMode, DeckTransportParams, KEYLOCK_BINS, KEYLOCK_FFT_SIZE,
    KEYLOCK_HOP_SIZE, StereoAudioBufferView, VarispeedKeylockDeck,
};
pub use whitebox_stem_splitter::{
    STEM_STFT_BINS, StemGains, StemSplitFrame, WhiteboxStemSplitter, WhiteboxStemSplitterConfig,
};

pub const MAX_DJ_DSP_DECKS: usize = 4;
pub const DJ_STEM_COUNT: usize = 4;
pub const STEM_STFT_SIZE: usize = 1024;
pub const STEM_HOP_SIZE: usize = 256;
pub const DEFAULT_DJ_SAMPLE_RATE_HZ: f64 = 48_000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DjDeckTelemetry {
    pub playhead_sample: f64,
    pub slip_sample: f64,
    pub effective_bpm: f32,
    pub phase_error_beats: f32,
    pub channel_peak_l: f32,
    pub channel_peak_r: f32,
    pub stem_rms: [f32; DJ_STEM_COUNT],
    pub loop_active: bool,
}

impl Default for DjDeckTelemetry {
    fn default() -> Self {
        Self {
            playhead_sample: 0.0,
            slip_sample: 0.0,
            effective_bpm: 0.0,
            phase_error_beats: 0.0,
            channel_peak_l: 0.0,
            channel_peak_r: 0.0,
            stem_rms: [0.0; DJ_STEM_COUNT],
            loop_active: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DjEngineTelemetry {
    pub decks: [DjDeckTelemetry; MAX_DJ_DSP_DECKS],
    pub master_peak_l: f32,
    pub master_peak_r: f32,
    pub cue_peak_l: f32,
    pub cue_peak_r: f32,
    pub active_crossfader_gain_a: f32,
    pub active_crossfader_gain_b: f32,
}

impl Default for DjEngineTelemetry {
    fn default() -> Self {
        Self {
            decks: [DjDeckTelemetry::default(); MAX_DJ_DSP_DECKS],
            master_peak_l: 0.0,
            master_peak_r: 0.0,
            cue_peak_l: 0.0,
            cue_peak_r: 0.0,
            active_crossfader_gain_a: 0.5,
            active_crossfader_gain_b: 0.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DjDeckConfig {
    pub transport: DeckTransportParams,
    pub stem_gains: StemGains,
    pub stem_bass_crossover_hz: f64,
    pub isolator_eq: IsolatorEqParams,
    pub color_filter_position: f32,
    pub color_filter_resonance: f32,
    pub beat_fx: BeatFxParams,
    pub trim_gain: f32,
    pub channel_fader: f32,
    pub crossfader_assign: CrossfaderAssign,
    pub pfl_cue_enabled: bool,
}

impl Default for DjDeckConfig {
    fn default() -> Self {
        Self {
            transport: DeckTransportParams::default(),
            stem_gains: StemGains::default(),
            stem_bass_crossover_hz: 180.0,
            isolator_eq: IsolatorEqParams::default(),
            color_filter_position: 0.0,
            color_filter_resonance: 0.25,
            beat_fx: BeatFxParams::default(),
            trim_gain: 1.0,
            channel_fader: 1.0,
            crossfader_assign: CrossfaderAssign::Thru,
            pfl_cue_enabled: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DjOfflineRenderOutput {
    pub master_l: Vec<f32>,
    pub master_r: Vec<f32>,
    pub cue_l: Vec<f32>,
    pub cue_r: Vec<f32>,
    pub telemetry: DjEngineTelemetry,
}

#[derive(Debug, Clone)]
struct DjDeckProcessor {
    deck: VarispeedKeylockDeck,
    stem_splitter: WhiteboxStemSplitter,
    isolator_eq: ThreeBandIsolatorEq,
    color_filter: BipolarColorFilter,
    beat_fx: BeatFxProcessor,
    trim_smoother: ParamSmoother,
    fader_smoother: ParamSmoother,
    stem_smoothers: [ParamSmoother; DJ_STEM_COUNT],
    crossfader_assign: CrossfaderAssign,
    pfl_cue_enabled: bool,
}

impl DjDeckProcessor {
    fn new(sample_rate_hz: f64) -> Self {
        Self {
            deck: VarispeedKeylockDeck::new(sample_rate_hz),
            stem_splitter: WhiteboxStemSplitter::new(WhiteboxStemSplitterConfig {
                sample_rate_hz,
                ..WhiteboxStemSplitterConfig::default()
            }),
            isolator_eq: ThreeBandIsolatorEq::new(sample_rate_hz),
            color_filter: BipolarColorFilter::new(sample_rate_hz),
            beat_fx: BeatFxProcessor::new(sample_rate_hz),
            trim_smoother: ParamSmoother::new(1.0, 5.0, sample_rate_hz),
            fader_smoother: ParamSmoother::new(1.0, 5.0, sample_rate_hz),
            stem_smoothers: [
                ParamSmoother::new(1.0, 5.0, sample_rate_hz),
                ParamSmoother::new(1.0, 5.0, sample_rate_hz),
                ParamSmoother::new(1.0, 5.0, sample_rate_hz),
                ParamSmoother::new(1.0, 5.0, sample_rate_hz),
            ],
            crossfader_assign: CrossfaderAssign::Thru,
            pfl_cue_enabled: false,
        }
    }

    fn reset(&mut self) {
        self.deck.reset();
        self.stem_splitter.reset();
        self.isolator_eq.reset();
        self.color_filter.reset();
        self.beat_fx.reset();
        self.trim_smoother.reset(self.trim_smoother.target());
        self.fader_smoother.reset(self.fader_smoother.target());
        for s in &mut self.stem_smoothers {
            s.reset(s.target());
        }
    }

    fn apply_config(&mut self, config: DjDeckConfig) {
        self.deck.set_params(config.transport);
        self.stem_splitter
            .set_bass_crossover_hz(config.stem_bass_crossover_hz);
        self.isolator_eq.set_params(config.isolator_eq);
        self.color_filter.set_position(config.color_filter_position);
        self.color_filter
            .set_resonance(config.color_filter_resonance);
        self.beat_fx.set_params(config.beat_fx);
        let trim = if config.trim_gain.is_finite() {
            f64::from(config.trim_gain.clamp(0.0, 4.0))
        } else {
            1.0
        };
        let fader = if config.channel_fader.is_finite() {
            f64::from(config.channel_fader.clamp(0.0, 1.5))
        } else {
            1.0
        };
        self.trim_smoother.set_target(trim);
        self.fader_smoother.set_target(fader);
        let stems = config.stem_gains.effective_linear();
        for (idx, gain) in stems.iter().enumerate() {
            self.stem_smoothers[idx].set_target(*gain);
        }
        self.crossfader_assign = config.crossfader_assign;
        self.pfl_cue_enabled = config.pfl_cue_enabled;
    }

    fn process_sample(
        &mut self,
        source: Option<StereoAudioBufferView<'_>>,
        anomaly_count: &mut u64,
        stem_sq_acc: &mut [f64; DJ_STEM_COUNT],
    ) -> (f64, f64, f64, f64) {
        let (raw_l, raw_r) = self.deck.process_sample(source, anomaly_count);
        let trim = self.trim_smoother.next();
        let trimmed_l = flush_denormal(raw_l * trim);
        let trimmed_r = flush_denormal(raw_r * trim);

        let split = self.stem_splitter.process_sample(trimmed_l, trimmed_r);
        let g_drums = self.stem_smoothers[0].next();
        let g_bass = self.stem_smoothers[1].next();
        let g_vocals = self.stem_smoothers[2].next();
        let g_other = self.stem_smoothers[3].next();

        let d_l = split.drums_l * g_drums;
        let d_r = split.drums_r * g_drums;
        let b_l = split.bass_l * g_bass;
        let b_r = split.bass_r * g_bass;
        let v_l = split.vocals_l * g_vocals;
        let v_r = split.vocals_r * g_vocals;
        let o_l = split.other_l * g_other;
        let o_r = split.other_r * g_other;

        stem_sq_acc[0] += 0.5 * (d_l * d_l + d_r * d_r);
        stem_sq_acc[1] += 0.5 * (b_l * b_l + b_r * b_r);
        stem_sq_acc[2] += 0.5 * (v_l * v_l + v_r * v_r);
        stem_sq_acc[3] += 0.5 * (o_l * o_l + o_r * o_r);

        let sum_l = flush_denormal(d_l + b_l + v_l + o_l);
        let sum_r = flush_denormal(d_r + b_r + v_r + o_r);

        let (eq_l, eq_r) = self.isolator_eq.process_sample(sum_l, sum_r);
        let (flt_l, flt_r) = self.color_filter.process_sample(eq_l, eq_r);
        let (fx_l, fx_r) = self.beat_fx.process_sample(flt_l, flt_r);

        let fader = self.fader_smoother.next();
        let post_l = flush_denormal(fx_l * fader);
        let post_r = flush_denormal(fx_r * fader);

        (post_l, post_r, fx_l, fx_r)
    }
}

#[inline]
fn sanitize_output_f32(value: f64, anomaly_count: &mut u64) -> f32 {
    if value.is_finite() {
        let flushed = flush_denormal(value) as f32;
        if flushed.is_subnormal() || flushed.abs() < 1e-18_f32 {
            0.0
        } else {
            flushed
        }
    } else {
        *anomaly_count = anomaly_count.saturating_add(1);
        0.0
    }
}

#[derive(Debug, Clone)]
pub struct DjStemRemixEngine {
    decks: [DjDeckProcessor; MAX_DJ_DSP_DECKS],
    crossfader_curve: CrossfaderCurve,
    crossfader_smoother: ParamSmoother,
    cue_master_mix_smoother: ParamSmoother,
    master_beat_fx: BeatFxProcessor,
    telemetry: DjEngineTelemetry,
    sanitized_anomaly_count: u64,
}

impl DjStemRemixEngine {
    pub fn new(sample_rate_hz: f64) -> Self {
        let sr = if sample_rate_hz.is_finite() {
            sample_rate_hz.clamp(8_000.0, 384_000.0)
        } else {
            DEFAULT_DJ_SAMPLE_RATE_HZ
        };
        Self {
            decks: [
                DjDeckProcessor::new(sr),
                DjDeckProcessor::new(sr),
                DjDeckProcessor::new(sr),
                DjDeckProcessor::new(sr),
            ],
            crossfader_curve: CrossfaderCurve::ConstantPower,
            crossfader_smoother: ParamSmoother::new(0.5, 5.0, sr),
            cue_master_mix_smoother: ParamSmoother::new(0.0, 5.0, sr),
            master_beat_fx: BeatFxProcessor::new(sr),
            telemetry: DjEngineTelemetry::default(),
            sanitized_anomaly_count: 0,
        }
    }

    pub fn reset(&mut self) {
        for d in &mut self.decks {
            d.reset();
        }
        self.crossfader_smoother
            .reset(self.crossfader_smoother.target());
        self.cue_master_mix_smoother
            .reset(self.cue_master_mix_smoother.target());
        self.master_beat_fx.reset();
        self.telemetry = DjEngineTelemetry::default();
        self.sanitized_anomaly_count = 0;
    }

    pub fn set_deck_config(&mut self, deck_index: usize, config: DjDeckConfig) {
        if let Some(deck) = self.decks.get_mut(deck_index) {
            deck.apply_config(config);
        }
    }

    pub fn seek_deck(&mut self, deck_index: usize, sample_position: f64) {
        if let Some(deck) = self.decks.get_mut(deck_index) {
            deck.deck.seek(sample_position);
        }
    }

    pub fn set_crossfader(&mut self, position: f32, curve: CrossfaderCurve) {
        self.crossfader_curve = curve;
        if position.is_finite() {
            self.crossfader_smoother
                .set_target(f64::from(position).clamp(0.0, 1.0));
        }
    }

    pub fn set_cue_master_mix(&mut self, mix: f32) {
        if mix.is_finite() {
            self.cue_master_mix_smoother
                .set_target(f64::from(mix).clamp(0.0, 1.0));
        }
    }

    pub fn set_master_beat_fx(&mut self, params: BeatFxParams) {
        self.master_beat_fx.set_params(params);
    }

    pub const fn telemetry(&self) -> &DjEngineTelemetry {
        &self.telemetry
    }

    pub const fn sanitized_anomaly_count(&self) -> u64 {
        self.sanitized_anomaly_count
    }

    pub fn process_block(
        &mut self,
        sources: &[Option<StereoAudioBufferView<'_>>; MAX_DJ_DSP_DECKS],
        master_l: &mut [f32],
        master_r: &mut [f32],
        cue_l: &mut [f32],
        cue_r: &mut [f32],
    ) {
        let frames = master_l
            .len()
            .min(master_r.len())
            .min(cue_l.len())
            .min(cue_r.len());
        if frames == 0 {
            return;
        }

        let mut deck_peaks_l = [0.0_f32; MAX_DJ_DSP_DECKS];
        let mut deck_peaks_r = [0.0_f32; MAX_DJ_DSP_DECKS];
        let mut stem_sq_acc = [[0.0_f64; DJ_STEM_COUNT]; MAX_DJ_DSP_DECKS];
        let mut master_peak_l = 0.0_f32;
        let mut master_peak_r = 0.0_f32;
        let mut cue_peak_l = 0.0_f32;
        let mut cue_peak_r = 0.0_f32;
        let mut last_xfade_a = 0.5_f32;
        let mut last_xfade_b = 0.5_f32;

        for frame_idx in 0..frames {
            let xf_pos = self.crossfader_smoother.next() as f32;
            let (xf_a, xf_b) = evaluate_crossfader_gains(xf_pos, self.crossfader_curve);
            last_xfade_a = xf_a;
            last_xfade_b = xf_b;
            let cue_mix = self.cue_master_mix_smoother.next();

            let mut sum_master_l = 0.0_f64;
            let mut sum_master_r = 0.0_f64;
            let mut sum_pfl_l = 0.0_f64;
            let mut sum_pfl_r = 0.0_f64;

            for d_idx in 0..MAX_DJ_DSP_DECKS {
                let (post_l, post_r, pfl_l, pfl_r) = self.decks[d_idx].process_sample(
                    sources[d_idx],
                    &mut self.sanitized_anomaly_count,
                    &mut stem_sq_acc[d_idx],
                );
                let xfade_gain = match self.decks[d_idx].crossfader_assign {
                    CrossfaderAssign::SideA => f64::from(xf_a),
                    CrossfaderAssign::Thru => 1.0,
                    CrossfaderAssign::SideB => f64::from(xf_b),
                };
                let routed_l = flush_denormal(post_l * xfade_gain);
                let routed_r = flush_denormal(post_r * xfade_gain);
                sum_master_l += routed_l;
                sum_master_r += routed_r;

                if self.decks[d_idx].pfl_cue_enabled {
                    sum_pfl_l += pfl_l;
                    sum_pfl_r += pfl_r;
                }

                let pl = post_l.abs() as f32;
                let pr = post_r.abs() as f32;
                if pl > deck_peaks_l[d_idx] {
                    deck_peaks_l[d_idx] = pl;
                }
                if pr > deck_peaks_r[d_idx] {
                    deck_peaks_r[d_idx] = pr;
                }
            }

            let (fx_master_l, fx_master_r) = self
                .master_beat_fx
                .process_sample(sum_master_l, sum_master_r);
            let out_cue_l = flush_denormal(sum_pfl_l * (1.0 - cue_mix) + fx_master_l * cue_mix);
            let out_cue_r = flush_denormal(sum_pfl_r * (1.0 - cue_mix) + fx_master_r * cue_mix);

            let ml = sanitize_output_f32(fx_master_l, &mut self.sanitized_anomaly_count);
            let mr = sanitize_output_f32(fx_master_r, &mut self.sanitized_anomaly_count);
            let cl = sanitize_output_f32(out_cue_l, &mut self.sanitized_anomaly_count);
            let cr = sanitize_output_f32(out_cue_r, &mut self.sanitized_anomaly_count);

            master_l[frame_idx] = ml;
            master_r[frame_idx] = mr;
            cue_l[frame_idx] = cl;
            cue_r[frame_idx] = cr;

            master_peak_l = master_peak_l.max(ml.abs());
            master_peak_r = master_peak_r.max(mr.abs());
            cue_peak_l = cue_peak_l.max(cl.abs());
            cue_peak_r = cue_peak_r.max(cr.abs());
        }

        let inv_frames = 1.0 / (frames as f64);
        for d_idx in 0..MAX_DJ_DSP_DECKS {
            let mut stem_rms = [0.0_f32; DJ_STEM_COUNT];
            for (s_idx, rms) in stem_rms.iter_mut().enumerate() {
                *rms = (stem_sq_acc[d_idx][s_idx] * inv_frames).sqrt() as f32;
            }
            let transport = self.decks[d_idx].deck.params();
            self.telemetry.decks[d_idx] = DjDeckTelemetry {
                playhead_sample: self.decks[d_idx].deck.playhead_sample(),
                slip_sample: self.decks[d_idx].deck.slip_sample(),
                effective_bpm: self.decks[d_idx].deck.effective_bpm(),
                phase_error_beats: transport.phase_error_beats,
                channel_peak_l: deck_peaks_l[d_idx],
                channel_peak_r: deck_peaks_r[d_idx],
                stem_rms,
                loop_active: transport.loop_range.active,
            };
        }
        self.telemetry.master_peak_l = master_peak_l;
        self.telemetry.master_peak_r = master_peak_r;
        self.telemetry.cue_peak_l = cue_peak_l;
        self.telemetry.cue_peak_r = cue_peak_r;
        self.telemetry.active_crossfader_gain_a = last_xfade_a;
        self.telemetry.active_crossfader_gain_b = last_xfade_b;
    }

    pub fn render_offline(
        &mut self,
        sources: &[Option<StereoAudioBufferView<'_>>; MAX_DJ_DSP_DECKS],
        total_frames: usize,
    ) -> DjOfflineRenderOutput {
        let mut master_l = vec![0.0_f32; total_frames];
        let mut master_r = vec![0.0_f32; total_frames];
        let mut cue_l = vec![0.0_f32; total_frames];
        let mut cue_r = vec![0.0_f32; total_frames];
        self.process_block(
            sources,
            &mut master_l,
            &mut master_r,
            &mut cue_l,
            &mut cue_r,
        );
        DjOfflineRenderOutput {
            master_l,
            master_r,
            cue_l,
            cue_r,
            telemetry: self.telemetry,
        }
    }
}
