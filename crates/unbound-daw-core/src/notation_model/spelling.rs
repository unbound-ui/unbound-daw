use super::ast::{
    AccidentalKind, ChordSymbolEvent, DurationKind, JianpuMode, KeySignature, NotationModelError,
    PitchLetter, ScaleMode, SpelledPitch,
};
use super::jianpu::map_to_jianpu;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CandidateSpelling {
    letter: PitchLetter,
    accidental: AccidentalKind,
    octave: i8,
    diatonic_abs: i16,
}

fn candidates_for_midi(midi: u8) -> Vec<CandidateSpelling> {
    let pc = (midi % 12) as i8;
    let base_octave = (midi / 12) as i8 - 1;
    let mut out = Vec::with_capacity(3);
    for letter in PitchLetter::ALL {
        let nat = letter.natural_semitone();
        for delta_oct in -1_i8..=1 {
            let oct = base_octave + delta_oct;
            let raw_midi = i16::from(oct + 1) * 12 + i16::from(nat);
            let diff = i16::from(midi) - raw_midi;
            if let Some(acc) = AccidentalKind::from_semitone_offset(diff as i8) {
                let diatonic_abs = i16::from(oct) * 7 + i16::from(letter.diatonic_index());
                let _ = pc;
                out.push(CandidateSpelling {
                    letter,
                    accidental: acc,
                    octave: oct,
                    diatonic_abs,
                });
            }
        }
    }
    out
}

fn emission_cost(
    cand: CandidateSpelling,
    key: KeySignature,
    chord: Option<&ChordSymbolEvent>,
) -> i32 {
    let key_acc = key.diatonic_accidentals();
    let expected_acc = key_acc[cand.letter.diatonic_index() as usize];
    let mut cost = 0_i32;

    match cand.accidental {
        AccidentalKind::DoubleFlat | AccidentalKind::DoubleSharp => cost += 60,
        AccidentalKind::Flat | AccidentalKind::Sharp => cost += 6,
        AccidentalKind::Natural => {}
    }

    if cand.accidental.semitone_offset() == expected_acc {
        cost -= 18;
    } else if cand.accidental == AccidentalKind::Natural && expected_acc != 0 {
        cost += 12;
    } else {
        cost += 16;
    }

    if (key.fifths > 0 && cand.accidental == AccidentalKind::Flat)
        || (key.fifths < 0 && cand.accidental == AccidentalKind::Sharp)
    {
        cost += 10;
    }

    if key.mode == ScaleMode::Minor {
        let tonic_pc = key.tonic_pitch_class();
        let cand_pc = (i16::from(cand.letter.natural_semitone())
            + i16::from(cand.accidental.semitone_offset()))
        .rem_euclid(12) as u8;
        let leading_pc = (tonic_pc + 11) % 12;
        if cand_pc == leading_pc {
            let leading_letter = PitchLetter::from_diatonic_index(key.tonic_diatonic_index() - 1);
            if cand.letter == leading_letter {
                cost -= 20;
            }
        }
    }

    if let Some(ch) = chord {
        let cand_pc = (i16::from(cand.letter.natural_semitone())
            + i16::from(cand.accidental.semitone_offset()))
        .rem_euclid(12) as u8;
        if cand_pc == ch.root_pc % 12 && cand.accidental == AccidentalKind::Natural {
            cost -= 4;
        }
    }

    cost
}

fn transition_cost(
    prev_midi: u8,
    curr_midi: u8,
    prev: CandidateSpelling,
    curr: CandidateSpelling,
    key: KeySignature,
) -> i32 {
    let midi_diff = i16::from(curr_midi) - i16::from(prev_midi);
    let diatonic_diff = curr.diatonic_abs - prev.diatonic_abs;
    let mut cost = 0_i32;

    if midi_diff == 1 {
        if diatonic_diff == 0 {
            cost -= 8;
        }
        if curr.accidental == AccidentalKind::Sharp {
            cost -= 14;
        } else if curr.accidental == AccidentalKind::Flat {
            cost += 14;
        }
    } else if midi_diff == -1 {
        if diatonic_diff == 0 {
            cost -= 8;
        }
        if curr.accidental == AccidentalKind::Flat {
            cost -= 14;
        } else if curr.accidental == AccidentalKind::Sharp {
            cost += 14;
        }
    }

    if prev.accidental == AccidentalKind::Sharp && curr.accidental == AccidentalKind::Flat {
        cost += 18;
    }
    if prev.accidental == AccidentalKind::Flat && curr.accidental == AccidentalKind::Sharp {
        cost += 18;
    }

    if key.fifths == 0 && midi_diff == 1 && prev.accidental == AccidentalKind::Natural {
        if curr.accidental == AccidentalKind::Sharp {
            cost -= 16;
        }
    } else if key.fifths == 0
        && midi_diff == -1
        && prev.accidental == AccidentalKind::Natural
        && curr.accidental == AccidentalKind::Flat
    {
        cost -= 16;
    }

    cost
}

pub fn spell_sequence_viterbi(
    written_midis: &[u8],
    sounding_midis: &[u8],
    key: KeySignature,
    chords: &[Option<&ChordSymbolEvent>],
    jianpu_mode: JianpuMode,
    durations: &[(DurationKind, u8)],
) -> Result<Vec<SpelledPitch>, NotationModelError> {
    if written_midis.is_empty() {
        return Ok(Vec::new());
    }
    for &m in written_midis {
        if m > 127 {
            return Err(NotationModelError::InvalidMidiPitch(m));
        }
    }

    let n = written_midis.len();
    let all_candidates: Vec<Vec<CandidateSpelling>> = written_midis
        .iter()
        .map(|&m| candidates_for_midi(m))
        .collect();

    let mut dp: Vec<Vec<i32>> = Vec::with_capacity(n);
    let mut back: Vec<Vec<usize>> = Vec::with_capacity(n);

    let first_chord = chords.first().copied().flatten();
    let first_costs: Vec<i32> = all_candidates[0]
        .iter()
        .map(|&c| emission_cost(c, key, first_chord))
        .collect();
    dp.push(first_costs);
    back.push(vec![0; all_candidates[0].len()]);

    for i in 1..n {
        let chord = chords.get(i).copied().flatten();
        let prev_cands = &all_candidates[i - 1];
        let curr_cands = &all_candidates[i];
        let mut curr_dp = Vec::with_capacity(curr_cands.len());
        let mut curr_back = Vec::with_capacity(curr_cands.len());

        for &curr in curr_cands {
            let emit = emission_cost(curr, key, chord);
            let mut best_cost = i32::MAX / 4;
            let mut best_prev = 0_usize;
            for (p_idx, &prev) in prev_cands.iter().enumerate() {
                let total = dp[i - 1][p_idx]
                    + transition_cost(written_midis[i - 1], written_midis[i], prev, curr, key)
                    + emit;
                if total < best_cost {
                    best_cost = total;
                    best_prev = p_idx;
                }
            }
            curr_dp.push(best_cost);
            curr_back.push(best_prev);
        }

        dp.push(curr_dp);
        back.push(curr_back);
    }

    let last_costs = &dp[n - 1];
    let mut best_idx = 0_usize;
    let mut best_total = i32::MAX / 4;
    for (idx, &cost) in last_costs.iter().enumerate() {
        if cost < best_total {
            best_total = cost;
            best_idx = idx;
        }
    }

    let mut chosen = vec![all_candidates[n - 1][best_idx]; n];
    for i in (1..n).rev() {
        best_idx = back[i][best_idx];
        chosen[i - 1] = all_candidates[i - 1][best_idx];
    }

    let mut result = Vec::with_capacity(n);
    for (i, c) in chosen.into_iter().enumerate() {
        let written = written_midis[i];
        let sounding = sounding_midis.get(i).copied().unwrap_or(written);
        let (dur_kind, dots) = durations
            .get(i)
            .copied()
            .unwrap_or((DurationKind::Quarter, 0));
        let jianpu = map_to_jianpu(
            written,
            c.letter,
            c.accidental,
            key,
            jianpu_mode,
            dur_kind,
            dots,
        );
        result.push(SpelledPitch {
            letter: c.letter,
            accidental: c.accidental,
            octave: c.octave,
            written_midi: written,
            sounding_midi: sounding,
            jianpu,
        });
    }

    Ok(result)
}

pub fn spell_single_pitch(
    written_midi: u8,
    sounding_midi: u8,
    key: KeySignature,
    jianpu_mode: JianpuMode,
    duration_kind: DurationKind,
    dots: u8,
) -> Result<SpelledPitch, NotationModelError> {
    let mut seq = spell_sequence_viterbi(
        &[written_midi],
        &[sounding_midi],
        key,
        &[None],
        jianpu_mode,
        &[(duration_kind, dots)],
    )?;
    seq.pop().ok_or(NotationModelError::EmptySpellingInput)
}
