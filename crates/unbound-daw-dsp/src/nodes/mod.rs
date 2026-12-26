pub mod drum_kit;
pub mod soft_limiter;
pub mod svf_filter;
pub mod synth_bass;
pub mod synth_poly;

use crate::BLOCK_FRAMES;

pub use drum_kit::{DrumKit, DrumKitParams};
pub use soft_limiter::{SoftLimiter, SoftLimiterParams};
pub use svf_filter::{SvfFilter, SvfMode, SvfParams};
pub use synth_bass::{SynthBass, SynthBassParams};
pub use synth_poly::{POLY_MAX_VOICES, SynthPoly, SynthPolyParams, Waveform};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteSource {
    Sequence,
    Live,
}

#[derive(Debug, Clone)]
pub enum NodeProcessor {
    Output { gain_linear: f64 },
    SynthPoly(Box<SynthPoly>),
    SynthBass(Box<SynthBass>),
    DrumKit(Box<DrumKit>),
    SvfFilter(SvfFilter),
    SoftLimiter(SoftLimiter),
}

impl NodeProcessor {
    pub fn note_on(&mut self, pitch: u8, velocity: u8, source: NoteSource) {
        match self {
            Self::SynthPoly(node) => node.note_on(pitch, velocity, source),
            Self::SynthBass(node) => node.note_on(pitch, velocity, source),
            Self::DrumKit(node) => node.note_on(pitch, velocity, source),
            Self::Output { .. } | Self::SvfFilter(_) | Self::SoftLimiter(_) => {}
        }
    }

    pub fn note_off(&mut self, pitch: u8, source: NoteSource) {
        match self {
            Self::SynthPoly(node) => node.note_off(pitch, source),
            Self::SynthBass(node) => node.note_off(pitch, source),
            Self::DrumKit(_) | Self::Output { .. } | Self::SvfFilter(_) | Self::SoftLimiter(_) => {}
        }
    }

    pub fn release_sequence_notes(&mut self) {
        match self {
            Self::SynthPoly(node) => node.release_sequence_notes(),
            Self::SynthBass(node) => node.release_sequence_notes(),
            Self::DrumKit(_) | Self::Output { .. } | Self::SvfFilter(_) | Self::SoftLimiter(_) => {}
        }
    }

    pub fn all_notes_off(&mut self) {
        match self {
            Self::SynthPoly(node) => node.all_notes_off(),
            Self::SynthBass(node) => node.all_notes_off(),
            Self::DrumKit(node) => node.all_notes_off(),
            Self::Output { .. } | Self::SvfFilter(_) | Self::SoftLimiter(_) => {}
        }
    }

    pub fn hard_fade(&mut self, fade_frames: usize) {
        match self {
            Self::SynthPoly(node) => node.hard_fade(fade_frames),
            Self::SynthBass(node) => node.hard_fade(fade_frames),
            Self::DrumKit(node) => node.hard_fade(fade_frames),
            Self::Output { .. } | Self::SvfFilter(_) | Self::SoftLimiter(_) => {}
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
            Self::Output { gain_linear } => {
                for i in start..end {
                    out_l[i] = in_l[i] * *gain_linear;
                    out_r[i] = in_r[i] * *gain_linear;
                }
            }
            Self::SynthPoly(node) => node.render_range(out_l, out_r, start, end),
            Self::SynthBass(node) => node.render_range(out_l, out_r, start, end),
            Self::DrumKit(node) => node.render_range(out_l, out_r, start, end),
            Self::SvfFilter(node) => node.process_range(in_l, in_r, out_l, out_r, start, end),
            Self::SoftLimiter(node) => node.process_range(in_l, in_r, out_l, out_r, start, end),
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
