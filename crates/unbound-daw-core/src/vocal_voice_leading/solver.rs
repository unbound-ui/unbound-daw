use crate::vocal_voice_leading::error::VoiceLeadingError;
use crate::vocal_voice_leading::rules::{
    evaluate_full_diagnostics, evaluate_static_voicing_cost, evaluate_transition,
    representative_lead_midi, satisfies_satb_spacing, validate_request,
};
use crate::vocal_voice_leading::types::{
    ALTO_LOW_RANGE, ALTO_RANGE, BASS_LOW_RANGE, BASS_RANGE, ChordSpan, KeyContext,
    MAX_UPPER_VOICE_SPACING, SOPRANO_HIGH_RANGE, SOPRANO_RANGE, TENOR_LOW_RANGE, TENOR_RANGE,
    VoiceLeadingRequest, VoiceLeadingSolution, VoiceMode, VoiceRange, VoicedChord,
};

const MAX_CANDIDATES_PER_CHORD: usize = 64;
const MAX_CHOIR_EXTENSION_CANDIDATES: usize = 48;

fn chord_notes_in_range(chord: ChordSpan, range: VoiceRange) -> Vec<u8> {
    let mut notes = Vec::new();
    for midi in range.min_midi..=range.max_midi {
        if chord.contains_pc(midi % 12) {
            notes.push(midi);
        }
    }
    notes
}

fn generate_satb_candidates(
    chord: ChordSpan,
    key: Option<KeyContext>,
    lead_midi: Option<u8>,
) -> Vec<([u8; 4], u64)> {
    let sopranos = chord_notes_in_range(chord, SOPRANO_RANGE);
    let altos = chord_notes_in_range(chord, ALTO_RANGE);
    let tenors = chord_notes_in_range(chord, TENOR_RANGE);
    let basses = chord_notes_in_range(chord, BASS_RANGE);

    let mut scored: Vec<(u64, [u8; 4])> = Vec::new();
    for &s in &sopranos {
        for &a in &altos {
            if a > s || s - a > MAX_UPPER_VOICE_SPACING {
                continue;
            }
            for &t in &tenors {
                if t > a || a - t > MAX_UPPER_VOICE_SPACING {
                    continue;
                }
                for &b in &basses {
                    if b > t {
                        continue;
                    }
                    let voicing = [s, a, t, b];
                    if !satisfies_satb_spacing(&voicing) {
                        continue;
                    }
                    let static_cost = evaluate_static_voicing_cost(&voicing, chord, key, lead_midi);
                    scored.push((static_cost, voicing));
                }
            }
        }
    }

    scored.sort_unstable();
    if scored.len() > MAX_CANDIDATES_PER_CHORD {
        scored.truncate(MAX_CANDIDATES_PER_CHORD);
    }
    scored
        .into_iter()
        .map(|(cost, voicing)| (voicing, cost))
        .collect()
}

fn solve_satb_dp(
    request: &VoiceLeadingRequest,
    lead_targets: &[Option<u8>],
) -> Result<(Vec<[u8; 4]>, u64), VoiceLeadingError> {
    let steps = request.chords.len();
    let weights = request.weights.satb_array();

    let mut all_candidates: Vec<Vec<([u8; 4], u64)>> = Vec::with_capacity(steps);
    for (index, &chord) in request.chords.iter().enumerate() {
        let lead = lead_targets.get(index).copied().flatten();
        let cands = generate_satb_candidates(chord, request.key, lead);
        if cands.is_empty() {
            return Err(VoiceLeadingError::NoFeasibleVoicing { index });
        }
        all_candidates.push(cands);
    }

    let first_len = all_candidates[0].len();
    let mut prev_dp: Vec<(u64, u32)> = Vec::with_capacity(first_len);
    for &(_, static_cost) in &all_candidates[0] {
        prev_dp.push((static_cost, 0));
    }

    let mut backpointers: Vec<Vec<usize>> = Vec::with_capacity(steps);
    backpointers.push(vec![0; first_len]);

    for t in 1..steps {
        let prev_cands = &all_candidates[t - 1];
        let curr_cands = &all_candidates[t];
        let prev_chord = request.chords[t - 1];
        let curr_chord = request.chords[t];

        let mut curr_dp: Vec<(u64, u32)> = Vec::with_capacity(curr_cands.len());
        let mut step_back: Vec<usize> = Vec::with_capacity(curr_cands.len());

        for &(curr_voicing, static_cost) in curr_cands {
            let mut best_key: Option<(u64, u32, [u8; 4], usize)> = None;

            for (pi, &(prev_voicing, _)) in prev_cands.iter().enumerate() {
                let (prev_cost, prev_move) = prev_dp[pi];
                let lower_bound = prev_cost.saturating_add(static_cost);
                if let Some((best_cost, _, _, _)) = best_key
                    && lower_bound > best_cost
                {
                    continue;
                }
                let eval = evaluate_transition(
                    &prev_voicing,
                    &curr_voicing,
                    &weights,
                    prev_chord,
                    curr_chord,
                    request.key,
                );
                let total_cost = lower_bound.saturating_add(eval.cost);
                let total_move = prev_move.saturating_add(eval.movement_semitones);
                let key = (total_cost, total_move, prev_voicing, pi);

                match best_key {
                    None => best_key = Some(key),
                    Some(current_best) if key < current_best => best_key = Some(key),
                    Some(_) => {}
                }
            }

            let Some((best_cost, best_move, _, best_pi)) = best_key else {
                return Err(VoiceLeadingError::NoFeasibleVoicing { index: t });
            };
            curr_dp.push((best_cost, best_move));
            step_back.push(best_pi);
        }

        prev_dp = curr_dp;
        backpointers.push(step_back);
    }

    let last_cands = &all_candidates[steps - 1];
    let mut best_final: Option<(u64, u32, [u8; 4], usize)> = None;
    for (ci, &(voicing, _)) in last_cands.iter().enumerate() {
        let (cost, movement) = prev_dp[ci];
        let key = (cost, movement, voicing, ci);
        match best_final {
            None => best_final = Some(key),
            Some(current_best) if key < current_best => best_final = Some(key),
            Some(_) => {}
        }
    }

    let Some((final_cost, _, _, mut idx)) = best_final else {
        return Err(VoiceLeadingError::NoFeasibleVoicing { index: steps - 1 });
    };

    let mut path = vec![[0u8; 4]; steps];
    for t in (0..steps).rev() {
        path[t] = all_candidates[t][idx].0;
        if t > 0 {
            idx = backpointers[t][idx];
        }
    }

    Ok((path, final_cost))
}

fn generate_choir_candidates(
    core: [u8; 4],
    chord: ChordSpan,
    key: Option<KeyContext>,
    lead_midi: Option<u8>,
) -> Vec<([u8; 8], u64)> {
    let [s_core, a_core, t_core, b_core] = core;

    let s1_range = VoiceRange::new(
        s_core.max(SOPRANO_HIGH_RANGE.min_midi),
        s_core
            .saturating_add(MAX_UPPER_VOICE_SPACING)
            .min(SOPRANO_HIGH_RANGE.max_midi),
    );
    let a2_range = VoiceRange::new(
        t_core.max(ALTO_LOW_RANGE.min_midi),
        a_core.min(ALTO_LOW_RANGE.max_midi),
    );
    let t2_range = VoiceRange::new(
        b_core.max(TENOR_LOW_RANGE.min_midi),
        t_core.min(TENOR_LOW_RANGE.max_midi),
    );
    let b2_range = VoiceRange::new(BASS_LOW_RANGE.min_midi, b_core.min(BASS_LOW_RANGE.max_midi));

    let mut s1_notes = chord_notes_in_range(chord, s1_range);
    if s1_notes.is_empty() {
        s1_notes.push(s_core);
    }
    let mut a2_notes = chord_notes_in_range(chord, a2_range);
    if a2_notes.is_empty() {
        a2_notes.push(a_core);
    }
    let mut t2_notes = chord_notes_in_range(chord, t2_range);
    if t2_notes.is_empty() {
        t2_notes.push(t_core);
    }
    let mut b2_notes = chord_notes_in_range(chord, b2_range);
    if b2_notes.is_empty() {
        b2_notes.push(b_core);
    }

    let mut scored: Vec<(u64, [u8; 8])> = Vec::new();
    for &s1 in &s1_notes {
        if s1 < s_core || s1 - s_core > MAX_UPPER_VOICE_SPACING {
            continue;
        }
        for &a2 in &a2_notes {
            if a2 > a_core || a2 < t_core {
                continue;
            }
            if a_core - a2 > MAX_UPPER_VOICE_SPACING || a2 - t_core > MAX_UPPER_VOICE_SPACING {
                continue;
            }
            for &t2 in &t2_notes {
                if t2 > t_core || t2 < b_core {
                    continue;
                }
                for &b2 in &b2_notes {
                    if b2 > b_core {
                        continue;
                    }
                    let voicing = [s1, s_core, a_core, a2, t_core, t2, b_core, b2];
                    let mut static_cost =
                        evaluate_static_voicing_cost(&voicing, chord, key, lead_midi);
                    if s1 == s_core {
                        static_cost = static_cost.saturating_add(12);
                    }
                    if a2 == a_core || a2 == t_core {
                        static_cost = static_cost.saturating_add(12);
                    }
                    if t2 == t_core || t2 == b_core {
                        static_cost = static_cost.saturating_add(12);
                    }
                    if b2 == b_core {
                        static_cost = static_cost.saturating_add(12);
                    }
                    scored.push((static_cost, voicing));
                }
            }
        }
    }

    scored.sort_unstable();
    if scored.len() > MAX_CHOIR_EXTENSION_CANDIDATES {
        scored.truncate(MAX_CHOIR_EXTENSION_CANDIDATES);
    }
    scored
        .into_iter()
        .map(|(cost, voicing)| (voicing, cost))
        .collect()
}

fn solve_choir_dp(
    request: &VoiceLeadingRequest,
    core_path: &[[u8; 4]],
    lead_targets: &[Option<u8>],
) -> Result<(Vec<[u8; 8]>, u64), VoiceLeadingError> {
    let steps = request.chords.len();
    let weights = request.weights.choir_array();

    let mut all_candidates: Vec<Vec<([u8; 8], u64)>> = Vec::with_capacity(steps);
    for (index, &chord) in request.chords.iter().enumerate() {
        let lead = lead_targets.get(index).copied().flatten();
        let cands = generate_choir_candidates(core_path[index], chord, request.key, lead);
        if cands.is_empty() {
            return Err(VoiceLeadingError::NoFeasibleVoicing { index });
        }
        all_candidates.push(cands);
    }

    let first_len = all_candidates[0].len();
    let mut prev_dp: Vec<(u64, u32)> = Vec::with_capacity(first_len);
    for &(_, static_cost) in &all_candidates[0] {
        prev_dp.push((static_cost, 0));
    }

    let mut backpointers: Vec<Vec<usize>> = Vec::with_capacity(steps);
    backpointers.push(vec![0; first_len]);

    for t in 1..steps {
        let prev_cands = &all_candidates[t - 1];
        let curr_cands = &all_candidates[t];
        let prev_chord = request.chords[t - 1];
        let curr_chord = request.chords[t];

        let mut curr_dp: Vec<(u64, u32)> = Vec::with_capacity(curr_cands.len());
        let mut step_back: Vec<usize> = Vec::with_capacity(curr_cands.len());

        for &(curr_voicing, static_cost) in curr_cands {
            let mut best_key: Option<(u64, u32, [u8; 8], usize)> = None;

            for (pi, &(prev_voicing, _)) in prev_cands.iter().enumerate() {
                let (prev_cost, prev_move) = prev_dp[pi];
                let lower_bound = prev_cost.saturating_add(static_cost);
                if let Some((best_cost, _, _, _)) = best_key
                    && lower_bound > best_cost
                {
                    continue;
                }
                let eval = evaluate_transition(
                    &prev_voicing,
                    &curr_voicing,
                    &weights,
                    prev_chord,
                    curr_chord,
                    request.key,
                );
                let total_cost = lower_bound.saturating_add(eval.cost);
                let total_move = prev_move.saturating_add(eval.movement_semitones);
                let key = (total_cost, total_move, prev_voicing, pi);

                match best_key {
                    None => best_key = Some(key),
                    Some(current_best) if key < current_best => best_key = Some(key),
                    Some(_) => {}
                }
            }

            let Some((best_cost, best_move, _, best_pi)) = best_key else {
                return Err(VoiceLeadingError::NoFeasibleVoicing { index: t });
            };
            curr_dp.push((best_cost, best_move));
            step_back.push(best_pi);
        }

        prev_dp = curr_dp;
        backpointers.push(step_back);
    }

    let last_cands = &all_candidates[steps - 1];
    let mut best_final: Option<(u64, u32, [u8; 8], usize)> = None;
    for (ci, &(voicing, _)) in last_cands.iter().enumerate() {
        let (cost, movement) = prev_dp[ci];
        let key = (cost, movement, voicing, ci);
        match best_final {
            None => best_final = Some(key),
            Some(current_best) if key < current_best => best_final = Some(key),
            Some(_) => {}
        }
    }

    let Some((final_cost, _, _, mut idx)) = best_final else {
        return Err(VoiceLeadingError::NoFeasibleVoicing { index: steps - 1 });
    };

    let mut path = vec![[0u8; 8]; steps];
    for t in (0..steps).rev() {
        path[t] = all_candidates[t][idx].0;
        if t > 0 {
            idx = backpointers[t][idx];
        }
    }

    Ok((path, final_cost))
}

pub fn solve_voice_leading(
    input: &VoiceLeadingRequest,
) -> Result<VoiceLeadingSolution, VoiceLeadingError> {
    validate_request(input)?;

    let lead_targets: Vec<Option<u8>> = input
        .chords
        .iter()
        .map(|&span| representative_lead_midi(span, &input.lead_pitch_track))
        .collect();

    let (satb_path, satb_cost) = solve_satb_dp(input, &lead_targets)?;

    let (raw_voicings, total_cost, weights_slice): (Vec<Vec<u8>>, u64, Vec<u32>) = match input.mode
    {
        VoiceMode::FourPartSatb => (
            satb_path.into_iter().map(|v| v.to_vec()).collect(),
            satb_cost,
            input.weights.satb_array().to_vec(),
        ),
        VoiceMode::EightPartChoir => {
            let (choir_path, choir_cost) = solve_choir_dp(input, &satb_path, &lead_targets)?;
            (
                choir_path.into_iter().map(|v| v.to_vec()).collect(),
                choir_cost,
                input.weights.choir_array().to_vec(),
            )
        }
    };

    let (diagnostics, hidden_fifths_octaves, unresolved_leading_tones) = evaluate_full_diagnostics(
        input.mode,
        &raw_voicings,
        &input.chords,
        &weights_slice,
        input.key,
    );

    let voicings = input
        .chords
        .iter()
        .zip(raw_voicings)
        .map(|(&span, midi_notes)| VoicedChord {
            start_tick: span.start_tick,
            end_tick: span.end_tick,
            root_pc: span.root_pc,
            midi_notes,
        })
        .collect();

    Ok(VoiceLeadingSolution {
        mode: input.mode,
        voice_parts: input.mode.parts().to_vec(),
        voicings,
        diagnostics,
        hidden_fifths_octaves,
        unresolved_leading_tones,
        total_cost,
    })
}
