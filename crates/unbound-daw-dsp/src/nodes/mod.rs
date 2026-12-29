pub mod compressor;
pub mod drum_designer;
pub mod drum_kit;
pub mod fm_synth;
pub mod granular;
pub mod parametric_eq;
pub mod phys_model;
pub mod reverb;
pub mod soft_limiter;
pub mod stereo_chorus;
pub mod stereo_delay;
pub mod stereo_imager;
pub mod svf_filter;
pub mod synth_bass;
pub mod synth_lead;
pub mod synth_pad;
pub mod synth_pluck;
pub mod synth_poly;
pub mod synth_wind;
pub mod wavetable;

use crate::BLOCK_FRAMES;
use crate::smoother::{ParamSmoother, param_key_hash};

pub use compressor::{Compressor, CompressorParams};
pub use drum_kit::{DrumKit, DrumKitParams};
pub use parametric_eq::{ParametricEq, ParametricEqParams};
pub use reverb::{Reverb, ReverbParams};
pub use soft_limiter::{SoftLimiter, SoftLimiterParams};
pub use stereo_chorus::{StereoChorus, StereoChorusParams};
pub use stereo_delay::{StereoDelay, StereoDelayParams};
pub use stereo_imager::{StereoImager, StereoImagerParams};
pub use svf_filter::{SvfFilter, SvfMode, SvfParams};
pub use synth_bass::{SynthBass, SynthBassParams};
pub use synth_lead::{LEAD_MAX_VOICES, SynthLead, SynthLeadParams};
pub use synth_pad::{PAD_MAX_VOICES, SynthPad, SynthPadParams};
pub use synth_pluck::{PLUCK_MAX_VOICES, SynthPluck, SynthPluckParams};
pub use synth_poly::{POLY_MAX_VOICES, SynthPoly, SynthPolyParams, Waveform};
pub use synth_wind::{SynthWind, SynthWindParams, WIND_MAX_VOICES};

pub const BYPASS_CROSSFADE_FRAMES: usize = 64;

const HASH_GAIN_DB: u64 = param_key_hash("gain_db");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteSource {
    Sequence,
    Live,
}

#[derive(Debug, Clone)]
pub enum NodeProcessor {
    Output { gain_smoother: ParamSmoother },
    SynthPoly(Box<SynthPoly>),
    SynthBass(Box<SynthBass>),
    DrumKit(Box<DrumKit>),
    SynthLead(Box<SynthLead>),
    SynthPad(Box<SynthPad>),
    SynthPluck(Box<SynthPluck>),
    SynthWind(Box<SynthWind>),
    ParametricEq(Box<ParametricEq>),
    SvfFilter(SvfFilter),
    Compressor(Box<Compressor>),
    SoftLimiter(SoftLimiter),
    StereoDelay(Box<StereoDelay>),
    StereoChorus(Box<StereoChorus>),
    StereoImager(Box<StereoImager>),
    Reverb(Box<Reverb>),
}

impl NodeProcessor {
    pub fn active_voice_count(&self) -> usize {
        match self {
            Self::SynthPoly(node) => node.active_voice_count(),
            Self::SynthBass(node) => node.active_voice_count(),
            Self::DrumKit(node) => node.active_voice_count(),
            Self::SynthLead(node) => node.active_voice_count(),
            Self::SynthPad(node) => node.active_voice_count(),
            Self::SynthPluck(node) => node.active_voice_count(),
            Self::SynthWind(node) => node.active_voice_count(),
            Self::Output { .. }
            | Self::ParametricEq(_)
            | Self::SvfFilter(_)
            | Self::Compressor(_)
            | Self::SoftLimiter(_)
            | Self::StereoDelay(_)
            | Self::StereoChorus(_)
            | Self::StereoImager(_)
            | Self::Reverb(_) => 0,
        }
    }

    pub fn is_fx(&self) -> bool {
        matches!(
            self,
            Self::ParametricEq(_)
                | Self::SvfFilter(_)
                | Self::Compressor(_)
                | Self::SoftLimiter(_)
                | Self::StereoDelay(_)
                | Self::StereoChorus(_)
                | Self::StereoImager(_)
                | Self::Reverb(_)
        )
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        match self {
            Self::Output { gain_smoother } => {
                if param_hash == HASH_GAIN_DB && value.is_finite() {
                    gain_smoother.set_target(db_to_linear(value.clamp(-96.0, 12.0)));
                    true
                } else {
                    false
                }
            }
            Self::SynthPoly(_) => false,
            Self::SynthBass(node) => node.set_float_param_by_hash(param_hash, value),
            Self::DrumKit(node) => node.set_float_param_by_hash(param_hash, value),
            Self::SynthLead(node) => node.set_float_param_by_hash(param_hash, value),
            Self::SynthPad(node) => node.set_float_param_by_hash(param_hash, value),
            Self::SynthPluck(node) => node.set_float_param_by_hash(param_hash, value),
            Self::SynthWind(node) => node.set_float_param_by_hash(param_hash, value),
            Self::ParametricEq(node) => node.set_float_param_by_hash(param_hash, value),
            Self::SvfFilter(node) => node.set_float_param_by_hash(param_hash, value),
            Self::Compressor(node) => node.set_float_param_by_hash(param_hash, value),
            Self::SoftLimiter(node) => node.set_float_param_by_hash(param_hash, value),
            Self::StereoDelay(node) => node.set_float_param_by_hash(param_hash, value),
            Self::StereoChorus(node) => node.set_float_param_by_hash(param_hash, value),
            Self::StereoImager(node) => node.set_float_param_by_hash(param_hash, value),
            Self::Reverb(node) => node.set_float_param_by_hash(param_hash, value),
        }
    }

    pub fn note_on(&mut self, pitch: u8, velocity: u8, source: NoteSource) {
        match self {
            Self::SynthPoly(node) => node.note_on(pitch, velocity, source),
            Self::SynthBass(node) => node.note_on(pitch, velocity, source),
            Self::DrumKit(node) => node.note_on(pitch, velocity, source),
            Self::SynthLead(node) => node.note_on(pitch, velocity, source),
            Self::SynthPad(node) => node.note_on(pitch, velocity, source),
            Self::SynthPluck(node) => node.note_on(pitch, velocity, source),
            Self::SynthWind(node) => node.note_on(pitch, velocity, source),
            Self::Output { .. }
            | Self::ParametricEq(_)
            | Self::SvfFilter(_)
            | Self::Compressor(_)
            | Self::SoftLimiter(_)
            | Self::StereoDelay(_)
            | Self::StereoChorus(_)
            | Self::StereoImager(_)
            | Self::Reverb(_) => {}
        }
    }

    pub fn note_off(&mut self, pitch: u8, source: NoteSource) {
        match self {
            Self::SynthPoly(node) => node.note_off(pitch, source),
            Self::SynthBass(node) => node.note_off(pitch, source),
            Self::SynthLead(node) => node.note_off(pitch, source),
            Self::SynthPad(node) => node.note_off(pitch, source),
            Self::SynthPluck(node) => node.note_off(pitch, source),
            Self::SynthWind(node) => node.note_off(pitch, source),
            Self::DrumKit(_)
            | Self::Output { .. }
            | Self::ParametricEq(_)
            | Self::SvfFilter(_)
            | Self::Compressor(_)
            | Self::SoftLimiter(_)
            | Self::StereoDelay(_)
            | Self::StereoChorus(_)
            | Self::StereoImager(_)
            | Self::Reverb(_) => {}
        }
    }

    pub fn release_sequence_notes(&mut self) {
        match self {
            Self::SynthPoly(node) => node.release_sequence_notes(),
            Self::SynthBass(node) => node.release_sequence_notes(),
            Self::SynthLead(node) => node.release_sequence_notes(),
            Self::SynthPad(node) => node.release_sequence_notes(),
            Self::SynthPluck(node) => node.release_sequence_notes(),
            Self::SynthWind(node) => node.release_sequence_notes(),
            Self::DrumKit(_)
            | Self::Output { .. }
            | Self::ParametricEq(_)
            | Self::SvfFilter(_)
            | Self::Compressor(_)
            | Self::SoftLimiter(_)
            | Self::StereoDelay(_)
            | Self::StereoChorus(_)
            | Self::StereoImager(_)
            | Self::Reverb(_) => {}
        }
    }

    pub fn all_notes_off(&mut self) {
        match self {
            Self::SynthPoly(node) => node.all_notes_off(),
            Self::SynthBass(node) => node.all_notes_off(),
            Self::DrumKit(node) => node.all_notes_off(),
            Self::SynthLead(node) => node.all_notes_off(),
            Self::SynthPad(node) => node.all_notes_off(),
            Self::SynthPluck(node) => node.all_notes_off(),
            Self::SynthWind(node) => node.all_notes_off(),
            Self::Output { .. }
            | Self::ParametricEq(_)
            | Self::SvfFilter(_)
            | Self::Compressor(_)
            | Self::SoftLimiter(_)
            | Self::StereoDelay(_)
            | Self::StereoChorus(_)
            | Self::StereoImager(_)
            | Self::Reverb(_) => {}
        }
    }

    pub fn hard_fade(&mut self, fade_frames: usize) {
        match self {
            Self::SynthPoly(node) => node.hard_fade(fade_frames),
            Self::SynthBass(node) => node.hard_fade(fade_frames),
            Self::DrumKit(node) => node.hard_fade(fade_frames),
            Self::SynthLead(node) => node.hard_fade(fade_frames),
            Self::SynthPad(node) => node.hard_fade(fade_frames),
            Self::SynthPluck(node) => node.hard_fade(fade_frames),
            Self::SynthWind(node) => node.hard_fade(fade_frames),
            Self::Output { .. }
            | Self::ParametricEq(_)
            | Self::SvfFilter(_)
            | Self::Compressor(_)
            | Self::SoftLimiter(_)
            | Self::StereoDelay(_)
            | Self::StereoChorus(_)
            | Self::StereoImager(_)
            | Self::Reverb(_) => {}
        }
    }

    pub fn process_range(
        &mut self,
        in_l: &[f64; BLOCK_FRAMES],
        in_r: &[f64; BLOCK_FRAMES],
        out_l: &mut [f64; BLOCK_FRAMES],
        out_r: &mut [f64; BLOCK_FRAMES],
        range: std::ops::Range<usize>,
        bypass: bool,
    ) {
        let start = range.start;
        let end = range.end;
        if bypass {
            out_l[start..end].copy_from_slice(&in_l[start..end]);
            out_r[start..end].copy_from_slice(&in_r[start..end]);
            return;
        }
        match self {
            Self::Output { gain_smoother } => {
                for i in start..end {
                    let g = gain_smoother.next();
                    out_l[i] = in_l[i] * g;
                    out_r[i] = in_r[i] * g;
                }
            }
            Self::SynthPoly(node) => node.render_range(out_l, out_r, start, end),
            Self::SynthBass(node) => node.render_range(out_l, out_r, start, end),
            Self::DrumKit(node) => node.render_range(out_l, out_r, start, end),
            Self::SynthLead(node) => node.render_range(out_l, out_r, start, end),
            Self::SynthPad(node) => node.render_range(out_l, out_r, start, end),
            Self::SynthPluck(node) => node.render_range(out_l, out_r, start, end),
            Self::SynthWind(node) => node.render_range(out_l, out_r, start, end),
            Self::ParametricEq(node) => node.process_range(in_l, in_r, out_l, out_r, start, end),
            Self::SvfFilter(node) => node.process_range(in_l, in_r, out_l, out_r, start, end),
            Self::Compressor(node) => node.process_range(in_l, in_r, out_l, out_r, start, end),
            Self::SoftLimiter(node) => node.process_range(in_l, in_r, out_l, out_r, start, end),
            Self::StereoDelay(node) => node.process_range(in_l, in_r, out_l, out_r, start, end),
            Self::StereoChorus(node) => node.process_range(in_l, in_r, out_l, out_r, start, end),
            Self::StereoImager(node) => node.process_range(in_l, in_r, out_l, out_r, start, end),
            Self::Reverb(node) => node.process_range(in_l, in_r, out_l, out_r, start, end),
        }
    }
}

pub fn midi_note_to_hz(pitch: u8) -> f64 {
    440.0 * 2.0_f64.powf((f64::from(pitch) - 69.0) / 12.0)
}

pub fn db_to_linear(db: f64) -> f64 {
    if db <= -96.0 {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}
