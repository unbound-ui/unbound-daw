use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use unbound_daw_core::id::IdAllocator;
use unbound_daw_core::model::{MidiNote, MidiPitch, MidiVelocity};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::timebase::{BeatUnit, Tick, TickDuration, TimeSignature};
use unbound_daw_dsp::NODE_KIND_OUTPUT;

use crate::error::McpError;

#[derive(Debug, Clone, Copy)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_usize(&mut self, bound: usize) -> usize {
        if bound <= 1 {
            return 0;
        }
        (self.next_u64() as usize) % bound
    }

    pub fn next_f64(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        (bits as f64) / ((1_u64 << 53) as f64)
    }

    pub fn next_range_u8(&mut self, min: u8, max: u8) -> u8 {
        if max <= min {
            return min;
        }
        let span = usize::from(max - min) + 1;
        min + (self.next_usize(span) as u8)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Genre {
    Pop,
    Edm,
    Jazz,
    Cinematic,
    #[serde(alias = "lo-fi", alias = "lofi")]
    LoFi,
}

impl Genre {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pop => "pop",
            Self::Edm => "edm",
            Self::Jazz => "jazz",
            Self::Cinematic => "cinematic",
            Self::LoFi => "lo_fi",
        }
    }

    pub const fn default_bpm(self) -> f64 {
        match self {
            Self::Pop => 120.0,
            Self::Edm => 128.0,
            Self::Jazz => 132.0,
            Self::Cinematic => 92.0,
            Self::LoFi => 82.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScaleMode {
    #[default]
    Major,
    Minor,
    Ionian,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Aeolian,
    Locrian,
}

impl ScaleMode {
    pub const fn intervals(self) -> [u8; 7] {
        match self {
            Self::Major | Self::Ionian => [0, 2, 4, 5, 7, 9, 11],
            Self::Minor | Self::Aeolian => [0, 2, 3, 5, 7, 8, 10],
            Self::Dorian => [0, 2, 3, 5, 7, 9, 10],
            Self::Phrygian => [0, 1, 3, 5, 7, 8, 10],
            Self::Lydian => [0, 2, 4, 6, 7, 9, 11],
            Self::Mixolydian => [0, 2, 4, 5, 7, 9, 10],
            Self::Locrian => [0, 1, 3, 5, 6, 8, 10],
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Major => "major",
            Self::Minor => "minor",
            Self::Ionian => "ionian",
            Self::Dorian => "dorian",
            Self::Phrygian => "phrygian",
            Self::Lydian => "lydian",
            Self::Mixolydian => "mixolydian",
            Self::Aeolian => "aeolian",
            Self::Locrian => "locrian",
        }
    }

    pub const fn is_minor_family(self) -> bool {
        matches!(
            self,
            Self::Minor | Self::Aeolian | Self::Dorian | Self::Phrygian | Self::Locrian
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    Dominant7,
    Major7,
    Minor7,
    HalfDiminished7,
    Diminished7,
}

impl ChordQuality {
    pub const fn intervals(self) -> &'static [u8] {
        match self {
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
            Self::Diminished => &[0, 3, 6],
            Self::Augmented => &[0, 4, 8],
            Self::Dominant7 => &[0, 4, 7, 10],
            Self::Major7 => &[0, 4, 7, 11],
            Self::Minor7 => &[0, 3, 7, 10],
            Self::HalfDiminished7 => &[0, 3, 6, 10],
            Self::Diminished7 => &[0, 3, 6, 9],
        }
    }

    pub const fn suffix(self) -> &'static str {
        match self {
            Self::Major => "",
            Self::Minor => "m",
            Self::Diminished => "dim",
            Self::Augmented => "aug",
            Self::Dominant7 => "7",
            Self::Major7 => "maj7",
            Self::Minor7 => "m7",
            Self::HalfDiminished7 => "m7b5",
            Self::Diminished7 => "dim7",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChordEvent {
    pub bar_index: u32,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub root_pc: u8,
    pub quality: ChordQuality,
    pub symbol: String,
    pub roman: String,
    pub function: String,
    pub voicing: Vec<u8>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InlineChordInput {
    pub root: String,
    pub quality: ChordQuality,
    #[serde(default)]
    pub bars: Option<u32>,
}

pub fn parse_key_pitch_class(key: &str) -> Result<u8, McpError> {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return Err(McpError::invalid_field("key", "key must not be empty"));
    }
    let normalized = trimmed.to_ascii_lowercase();
    match normalized.as_str() {
        "c" | "b#" => Ok(0),
        "c#" | "db" => Ok(1),
        "d" => Ok(2),
        "d#" | "eb" => Ok(3),
        "e" | "fb" => Ok(4),
        "f" | "e#" => Ok(5),
        "f#" | "gb" => Ok(6),
        "g" => Ok(7),
        "g#" | "ab" => Ok(8),
        "a" => Ok(9),
        "a#" | "bb" => Ok(10),
        "b" | "cb" => Ok(11),
        _ => Err(McpError::invalid_field(
            "key",
            format!("unsupported key '{trimmed}'"),
        )),
    }
}

pub const fn pitch_class_name(pc: u8) -> &'static str {
    match pc % 12 {
        0 => "C",
        1 => "C#",
        2 => "D",
        3 => "Eb",
        4 => "E",
        5 => "F",
        6 => "F#",
        7 => "G",
        8 => "Ab",
        9 => "A",
        10 => "Bb",
        _ => "B",
    }
}

pub fn parse_time_signature(numerator: u8, denominator: u8) -> Result<TimeSignature, McpError> {
    let beat_unit = match denominator {
        1 => BeatUnit::Whole,
        2 => BeatUnit::Half,
        4 => BeatUnit::Quarter,
        8 => BeatUnit::Eighth,
        16 => BeatUnit::Sixteenth,
        32 => BeatUnit::ThirtySecond,
        _ => {
            return Err(McpError::invalid_field(
                "time_signature_denominator",
                format!("unsupported denominator {denominator}"),
            ));
        }
    };
    TimeSignature::new(numerator, beat_unit)
        .map_err(|err| McpError::invalid_field("time_signature", err.to_string()))
}

pub fn scale_pitches_in_range(
    key_pc: u8,
    mode: ScaleMode,
    min_pitch: u8,
    max_pitch: u8,
) -> Vec<u8> {
    let intervals = mode.intervals();
    let mut result = Vec::new();
    for pitch in min_pitch..=max_pitch {
        let rel = (pitch + 12 - (key_pc % 12)) % 12;
        if intervals.contains(&rel) {
            result.push(pitch);
        }
    }
    result
}

pub fn chord_pitch_classes(root_pc: u8, quality: ChordQuality) -> Vec<u8> {
    quality
        .intervals()
        .iter()
        .map(|iv| (root_pc + iv) % 12)
        .collect()
}

pub fn voice_leading_distance(prev: &[u8], curr: &[u8]) -> u32 {
    if prev.is_empty() || curr.is_empty() {
        return 0;
    }
    let len = prev.len().min(curr.len());
    let mut total = 0_u32;
    for idx in 0..len {
        let p = prev[idx * prev.len() / len];
        let c = curr[idx * curr.len() / len];
        total += u32::from(p.abs_diff(c));
    }
    total
}

pub fn voice_lead_chord(
    root_pc: u8,
    quality: ChordQuality,
    prev_voicing: Option<&[u8]>,
    min_pitch: u8,
    max_pitch: u8,
) -> Vec<u8> {
    let pcs = chord_pitch_classes(root_pc, quality);
    let voice_count = pcs.len();
    let mut candidates: Vec<Vec<u8>> = Vec::new();

    for inv in 0..voice_count {
        for base_oct in 0_u8..=9_u8 {
            let mut voicing = Vec::with_capacity(voice_count);
            let mut valid = true;
            let mut prev_note: Option<u8> = None;

            for step in 0..voice_count {
                let pc = pcs[(inv + step) % voice_count];
                let mut candidate = base_oct.saturating_mul(12).saturating_add(pc);
                if let Some(last) = prev_note {
                    while candidate <= last {
                        candidate = candidate.saturating_add(12);
                    }
                }
                if candidate < min_pitch || candidate > max_pitch {
                    valid = false;
                    break;
                }
                prev_note = Some(candidate);
                voicing.push(candidate);
            }

            if valid && voicing.len() == voice_count {
                candidates.push(voicing);
            }
        }
    }

    if candidates.is_empty() {
        let mut fallback = Vec::with_capacity(voice_count);
        for pc in pcs {
            let mut note = min_pitch;
            while note % 12 != pc && note < max_pitch {
                note += 1;
            }
            if note <= max_pitch {
                fallback.push(note);
            }
        }
        fallback.sort_unstable();
        fallback.dedup();
        return fallback;
    }

    let center = f64::from(min_pitch) + f64::from(max_pitch - min_pitch) * 0.5;
    let mut best_idx = 0_usize;
    let mut best_score = u64::MAX;

    for (idx, cand) in candidates.iter().enumerate() {
        let move_cost = match prev_voicing {
            Some(prev) => u64::from(voice_leading_distance(prev, cand)) * 10,
            None => 0,
        };
        let top_leap = match (prev_voicing.and_then(|p| p.last()), cand.last()) {
            (Some(&pt), Some(&ct)) => u64::from(pt.abs_diff(ct)) * 3,
            _ => 0,
        };
        let mean_pitch = cand.iter().map(|&p| f64::from(p)).sum::<f64>() / (cand.len() as f64);
        let center_cost = (mean_pitch - center).abs().round() as u64;
        let score = move_cost + top_leap + center_cost;
        if score < best_score {
            best_score = score;
            best_idx = idx;
        }
    }

    candidates.swap_remove(best_idx)
}

pub fn has_parallel_fifth_or_octave(
    voice_prev: u8,
    voice_curr: u8,
    ref_prev: u8,
    ref_curr: u8,
) -> bool {
    let same_direction = (voice_curr > voice_prev && ref_curr > ref_prev)
        || (voice_curr < voice_prev && ref_curr < ref_prev);
    if !same_direction {
        return false;
    }
    let prev_iv = voice_prev.abs_diff(ref_prev) % 12;
    let curr_iv = voice_curr.abs_diff(ref_curr) % 12;
    prev_iv == curr_iv && (curr_iv == 0 || curr_iv == 7)
}

pub fn build_default_patch(alloc: &mut IdAllocator) -> Result<PatchGraph, McpError> {
    let output_id = alloc
        .allocate_patch_node()
        .map_err(|err| McpError::Bus(err.into()))?;
    let output_kind = NodeKindId::new(NODE_KIND_OUTPUT)?;
    Ok(PatchGraph::new(PatchNode {
        id: output_id,
        kind: output_kind,
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    }))
}

pub fn build_midi_note(
    alloc: &mut IdAllocator,
    start_offset: u64,
    duration: u64,
    pitch: u8,
    velocity: u8,
    extra_fields: BTreeMap<String, Value>,
) -> Result<MidiNote, McpError> {
    let id = alloc
        .allocate_note()
        .map_err(|err| McpError::Bus(err.into()))?;
    Ok(MidiNote {
        id,
        start_offset: Tick::new(start_offset),
        duration: TickDuration::new(duration)
            .map_err(|err| McpError::invalid_field("duration", err.to_string()))?,
        pitch: MidiPitch::new(pitch)
            .map_err(|err| McpError::invalid_field("pitch", err.to_string()))?,
        velocity: MidiVelocity::new(velocity)
            .map_err(|err| McpError::invalid_field("velocity", err.to_string()))?,
        extra_fields,
    })
}

pub fn parse_non_empty_label(
    label: Option<String>,
    fallback: &str,
) -> Result<NonEmptyString, McpError> {
    NonEmptyString::new(label.unwrap_or_else(|| fallback.to_string()))
        .map_err(|err| McpError::invalid_field("label", err.to_string()))
}
