use crate::vocal_voice_leading::error::VoiceLeadingError;
use crate::vocal_voice_leading::types::{
    CHORD_MASK_FULL_12, ChordSpan, KeyContext, LeadPitchPoint, MAX_UPPER_VOICE_SPACING,
    PENALTY_HIDDEN_FIFTH_OCTAVE, PENALTY_PARALLEL_FIFTH, PENALTY_PARALLEL_OCTAVE,
    PENALTY_UNRESOLVED_LEADING_TONE, VoiceLeadingDiagnostics, VoiceLeadingRequest, VoiceMode,
};

const PENALTY_MISSING_ROOT: u64 = 240;
const PENALTY_MISSING_THIRD: u64 = 200;
const PENALTY_MISSING_CHORD_TONE: u64 = 120;
const PENALTY_NON_TARGET_BASS: u64 = 35;
const PENALTY_DOUBLED_LEADING_TONE: u64 = 60;
const PENALTY_LEAD_DISTANCE_PER_SEMITONE: u64 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TransitionEvaluation {
    pub cost: u64,
    pub movement_semitones: u32,
    pub parallel_fifths: u32,
    pub parallel_octaves: u32,
    pub hidden_fifths_octaves: u32,
    pub unresolved_leading_tones: u32,
}

pub fn validate_request(request: &VoiceLeadingRequest) -> Result<(), VoiceLeadingError> {
    if request.chords.is_empty() {
        return Err(VoiceLeadingError::EmptyProgression);
    }
    if request.weights.soprano == 0
        || request.weights.alto == 0
        || request.weights.tenor == 0
        || request.weights.bass == 0
    {
        return Err(VoiceLeadingError::ZeroVoiceWeight);
    }
    if let Some(key) = request.key
        && key.tonic_pc >= 12
    {
        return Err(VoiceLeadingError::InvalidPitchClass {
            pitch_class: key.tonic_pc,
        });
    }

    let mut prev_end = None;
    for (index, span) in request.chords.iter().enumerate() {
        if span.start_tick >= span.end_tick {
            return Err(VoiceLeadingError::InvalidTickSpan {
                index,
                start: span.start_tick,
                end: span.end_tick,
            });
        }
        if let Some(prev) = prev_end
            && span.start_tick < prev
        {
            return Err(VoiceLeadingError::OverlappingOrUnsortedSpans {
                index,
                start: span.start_tick,
                prev_end: prev,
            });
        }
        prev_end = Some(span.end_tick);

        if span.root_pc >= 12 {
            return Err(VoiceLeadingError::InvalidPitchClass {
                pitch_class: span.root_pc,
            });
        }
        if let Some(bass_pc) = span.bass_pc
            && bass_pc >= 12
        {
            return Err(VoiceLeadingError::InvalidPitchClass {
                pitch_class: bass_pc,
            });
        }
        if span.chord_mask_12 == 0 || (span.chord_mask_12 & !CHORD_MASK_FULL_12) != 0 {
            return Err(VoiceLeadingError::InvalidChordMask {
                index,
                mask: span.chord_mask_12,
            });
        }
    }

    for (index, point) in request.lead_pitch_track.iter().enumerate() {
        if point.midi_note > 127 {
            return Err(VoiceLeadingError::InvalidLeadMidiNote {
                index,
                midi_note: point.midi_note,
            });
        }
    }

    Ok(())
}

pub const fn is_same_direction_motion(prev_hi: u8, curr_hi: u8, prev_lo: u8, curr_lo: u8) -> bool {
    (curr_hi > prev_hi && curr_lo > prev_lo) || (curr_hi < prev_hi && curr_lo < prev_lo)
}

pub const fn is_parallel_fifth(prev_hi: u8, curr_hi: u8, prev_lo: u8, curr_lo: u8) -> bool {
    if !is_same_direction_motion(prev_hi, curr_hi, prev_lo, curr_lo) {
        return false;
    }
    let prev_iv = prev_hi.abs_diff(prev_lo) % 12;
    let curr_iv = curr_hi.abs_diff(curr_lo) % 12;
    prev_iv == 7 && curr_iv == 7
}

pub const fn is_parallel_octave(prev_hi: u8, curr_hi: u8, prev_lo: u8, curr_lo: u8) -> bool {
    if !is_same_direction_motion(prev_hi, curr_hi, prev_lo, curr_lo) {
        return false;
    }
    let prev_iv = prev_hi.abs_diff(prev_lo) % 12;
    let curr_iv = curr_hi.abs_diff(curr_lo) % 12;
    prev_iv == 0 && curr_iv == 0
}

pub const fn is_hidden_fifth_or_octave(prev_hi: u8, curr_hi: u8, prev_lo: u8, curr_lo: u8) -> bool {
    if !is_same_direction_motion(prev_hi, curr_hi, prev_lo, curr_lo) {
        return false;
    }
    let prev_iv = prev_hi.abs_diff(prev_lo) % 12;
    let curr_iv = curr_hi.abs_diff(curr_lo) % 12;
    let enters_perfect = (curr_iv == 7 && prev_iv != 7) || (curr_iv == 0 && prev_iv != 0);
    enters_perfect && curr_hi.abs_diff(prev_hi) > 2
}

pub fn count_voice_crossings(voicing: &[u8]) -> u32 {
    let mut crossings = 0u32;
    for pair in voicing.windows(2) {
        if pair[0] < pair[1] {
            crossings = crossings.saturating_add(1);
        }
    }
    crossings
}

pub fn satisfies_satb_spacing(voicing: &[u8; 4]) -> bool {
    voicing[0] >= voicing[1]
        && voicing[1] >= voicing[2]
        && voicing[2] >= voicing[3]
        && (voicing[0] - voicing[1]) <= MAX_UPPER_VOICE_SPACING
        && (voicing[1] - voicing[2]) <= MAX_UPPER_VOICE_SPACING
}

pub fn effective_leading_tone_and_tonic(
    key: Option<KeyContext>,
    prev_chord: ChordSpan,
    curr_chord: ChordSpan,
) -> Option<(u8, u8)> {
    if let Some(k) = key {
        let lt = k.leading_tone_pc();
        if prev_chord.contains_pc(lt) && curr_chord.contains_pc(k.tonic_pc) {
            return Some((lt, k.tonic_pc));
        }
        return None;
    }
    let expected_tonic = (prev_chord.root_pc + 5) % 12;
    let major_third = (prev_chord.root_pc + 4) % 12;
    if curr_chord.root_pc == expected_tonic
        && prev_chord.contains_pc(major_third)
        && curr_chord.contains_pc(expected_tonic)
    {
        return Some((major_third, expected_tonic));
    }
    None
}

pub fn representative_lead_midi(span: ChordSpan, track: &[LeadPitchPoint]) -> Option<u8> {
    let mut matching: Vec<u8> = track
        .iter()
        .filter(|pt| pt.tick >= span.start_tick && pt.tick < span.end_tick)
        .map(|pt| pt.midi_note)
        .collect();
    if matching.is_empty() {
        return None;
    }
    matching.sort_unstable();
    matching.get(matching.len() / 2).copied()
}

pub fn evaluate_static_voicing_cost(
    voicing: &[u8],
    chord: ChordSpan,
    key: Option<KeyContext>,
    lead_midi: Option<u8>,
) -> u64 {
    let mut cost = 0u64;
    let mut present_mask = 0u16;
    for &note in voicing {
        present_mask |= 1u16 << (note % 12);
    }

    let missing_mask = chord.chord_mask_12 & !present_mask;
    if missing_mask != 0 {
        let major_third = (chord.root_pc + 4) % 12;
        let minor_third = (chord.root_pc + 3) % 12;
        for pc in 0u8..12 {
            if (missing_mask & (1u16 << pc)) != 0 {
                if pc == chord.root_pc {
                    cost = cost.saturating_add(PENALTY_MISSING_ROOT);
                } else if pc == major_third || pc == minor_third {
                    cost = cost.saturating_add(PENALTY_MISSING_THIRD);
                } else {
                    cost = cost.saturating_add(PENALTY_MISSING_CHORD_TONE);
                }
            }
        }
    }

    if let Some(&bass) = voicing.last()
        && bass % 12 != chord.target_bass_pc()
    {
        cost = cost.saturating_add(PENALTY_NON_TARGET_BASS);
    }

    if let Some(k) = key {
        let lt = k.leading_tone_pc();
        let lt_count = voicing.iter().filter(|&&n| n % 12 == lt).count();
        if lt_count > 1 {
            cost = cost
                .saturating_add(PENALTY_DOUBLED_LEADING_TONE.saturating_mul((lt_count - 1) as u64));
        }
    }

    if let (Some(target_lead), Some(&soprano)) = (lead_midi, voicing.first()) {
        let dist = u64::from(soprano.abs_diff(target_lead));
        cost = cost.saturating_add(dist.saturating_mul(PENALTY_LEAD_DISTANCE_PER_SEMITONE));
    }

    cost
}

pub fn evaluate_transition(
    prev: &[u8],
    curr: &[u8],
    weights: &[u32],
    prev_chord: ChordSpan,
    curr_chord: ChordSpan,
    key: Option<KeyContext>,
) -> TransitionEvaluation {
    let mut eval = TransitionEvaluation::default();
    let n = prev.len().min(curr.len()).min(weights.len());

    for i in 0..n {
        let diff = prev[i].abs_diff(curr[i]);
        eval.movement_semitones = eval.movement_semitones.saturating_add(u32::from(diff));
        let weighted = u64::from(weights[i]).saturating_mul(u64::from(diff));
        eval.cost = eval.cost.saturating_add(weighted);
    }

    for i in 0..n {
        for j in (i + 1)..n {
            if is_parallel_fifth(prev[i], curr[i], prev[j], curr[j]) {
                eval.parallel_fifths = eval.parallel_fifths.saturating_add(1);
                eval.cost = eval.cost.saturating_add(PENALTY_PARALLEL_FIFTH);
            } else if is_parallel_octave(prev[i], curr[i], prev[j], curr[j]) {
                eval.parallel_octaves = eval.parallel_octaves.saturating_add(1);
                eval.cost = eval.cost.saturating_add(PENALTY_PARALLEL_OCTAVE);
            }
        }
    }

    if n >= 2 && is_hidden_fifth_or_octave(prev[0], curr[0], prev[n - 1], curr[n - 1]) {
        eval.hidden_fifths_octaves = eval.hidden_fifths_octaves.saturating_add(1);
        eval.cost = eval.cost.saturating_add(PENALTY_HIDDEN_FIFTH_OCTAVE);
    }

    if let Some((lt_pc, _tonic_pc)) = effective_leading_tone_and_tonic(key, prev_chord, curr_chord)
    {
        for i in 0..n {
            if prev[i] % 12 == lt_pc && curr[i] != prev[i].saturating_add(1) {
                eval.unresolved_leading_tones = eval.unresolved_leading_tones.saturating_add(1);
                eval.cost = eval.cost.saturating_add(PENALTY_UNRESOLVED_LEADING_TONE);
            }
        }
    }

    eval
}

pub fn evaluate_full_diagnostics(
    mode: VoiceMode,
    voicings: &[Vec<u8>],
    chords: &[ChordSpan],
    weights: &[u32],
    key: Option<KeyContext>,
) -> (VoiceLeadingDiagnostics, u32, u32) {
    let mut diag = VoiceLeadingDiagnostics::default();
    let mut hidden = 0u32;
    let mut unresolved_lt = 0u32;

    for voicing in voicings {
        diag.voice_crossings = diag
            .voice_crossings
            .saturating_add(count_voice_crossings(voicing));
    }

    let expected_len = mode.voice_count();
    for t in 1..voicings.len().min(chords.len()) {
        let prev = &voicings[t - 1];
        let curr = &voicings[t];
        if prev.len() != expected_len || curr.len() != expected_len {
            continue;
        }
        let eval = evaluate_transition(prev, curr, weights, chords[t - 1], chords[t], key);
        diag.parallel_fifths = diag.parallel_fifths.saturating_add(eval.parallel_fifths);
        diag.parallel_octaves = diag.parallel_octaves.saturating_add(eval.parallel_octaves);
        diag.total_movement_semitones = diag
            .total_movement_semitones
            .saturating_add(eval.movement_semitones);
        hidden = hidden.saturating_add(eval.hidden_fifths_octaves);
        unresolved_lt = unresolved_lt.saturating_add(eval.unresolved_leading_tones);
    }

    (diag, hidden, unresolved_lt)
}
