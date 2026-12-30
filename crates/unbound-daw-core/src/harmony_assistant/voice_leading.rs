use std::collections::BTreeSet;

use super::types::{
    HarmonyChord, MAX_MIDI_PITCH, MAX_VOICING_VOICES, MIN_VOICING_VOICES, VoiceLeadingConfig,
    VoiceLeadingResult,
};

const WEIGHT_SEMITONE: i32 = 10;
const WEIGHT_PARALLEL_FIFTH: i32 = 80;
const WEIGHT_PARALLEL_OCTAVE: i32 = 100;
const WEIGHT_LARGE_LEAP: i32 = 25;
const WEIGHT_COMMON_TONE_BONUS: i32 = 15;
const LARGE_LEAP_THRESHOLD: u8 = 7;

pub fn count_parallel_intervals(prev: &[u8], curr: &[u8]) -> (u8, u8) {
    let voice_count = prev.len().min(curr.len());
    let mut parallel_fifths: u8 = 0;
    let mut parallel_octaves: u8 = 0;

    for i in 0..voice_count {
        for j in (i + 1)..voice_count {
            let di = i16::from(curr[i]) - i16::from(prev[i]);
            let dj = i16::from(curr[j]) - i16::from(prev[j]);
            let same_direction = (di > 0 && dj > 0) || (di < 0 && dj < 0);
            if !same_direction {
                continue;
            }
            let prev_interval = prev[j].abs_diff(prev[i]) % 12;
            let curr_interval = curr[j].abs_diff(curr[i]) % 12;
            if prev_interval == 7 && curr_interval == 7 {
                parallel_fifths = parallel_fifths.saturating_add(1);
            } else if prev_interval == 0 && curr_interval == 0 {
                parallel_octaves = parallel_octaves.saturating_add(1);
            }
        }
    }

    (parallel_fifths, parallel_octaves)
}

pub fn solve_voice_leading(
    prev_voicing: &[u8],
    chord: &HarmonyChord,
    config: &VoiceLeadingConfig,
) -> VoiceLeadingResult {
    let min_midi = config.range.min_midi.min(MAX_MIDI_PITCH);
    let max_midi = config.range.max_midi.max(min_midi).min(MAX_MIDI_PITCH);
    let pcs: Vec<u8> = chord
        .pitch_classes()
        .into_iter()
        .map(|pc| pc.semitone())
        .collect();
    let target_voices = if prev_voicing.is_empty() {
        pcs.len().clamp(MIN_VOICING_VOICES, MAX_VOICING_VOICES)
    } else {
        prev_voicing
            .len()
            .clamp(MIN_VOICING_VOICES, MAX_VOICING_VOICES)
    };

    let explicit_bass = chord.slash_bass.is_some() || chord.inversion > 0;
    let enforce_bass = explicit_bass || (config.keep_bass_lowest && target_voices >= 4);
    let required_bass_pc = chord.effective_bass().semitone();

    let allowed_pitches: Vec<u8> = (min_midi..=max_midi)
        .filter(|pitch| pcs.contains(&(pitch % 12)))
        .collect();

    let required_pcs = select_required_pcs(&pcs, target_voices, required_bass_pc, enforce_bass);

    let step_limit = if prev_voicing.is_empty() {
        127
    } else {
        config.max_voice_step_semitones.max(1)
    };

    let best = find_best_candidate(
        prev_voicing,
        &allowed_pitches,
        target_voices,
        &required_pcs,
        enforce_bass.then_some(required_bass_pc),
        step_limit,
        config,
    )
    .or_else(|| {
        find_best_candidate(
            prev_voicing,
            &allowed_pitches,
            target_voices,
            &required_pcs,
            enforce_bass.then_some(required_bass_pc),
            127,
            config,
        )
    })
    .or_else(|| {
        find_best_candidate(
            prev_voicing,
            &allowed_pitches,
            target_voices,
            &required_pcs,
            None,
            127,
            config,
        )
    });

    let voicing = match best {
        Some(chosen) => chosen,
        None => fallback_voicing(chord, min_midi, max_midi, target_voices),
    };

    build_result(prev_voicing, voicing)
}

pub fn solve_progression(
    chords: &[HarmonyChord],
    initial_voicing: Option<&[u8]>,
    config: &VoiceLeadingConfig,
) -> Vec<VoiceLeadingResult> {
    let mut results = Vec::with_capacity(chords.len());
    let mut prev: Vec<u8> = initial_voicing.map(ToOwned::to_owned).unwrap_or_default();

    for chord in chords {
        let solved = solve_voice_leading(&prev, chord, config);
        prev = solved.voicing.clone();
        results.push(solved);
    }

    results
}

pub fn total_progression_distance(voicings: &[Vec<u8>]) -> u32 {
    let mut total: u32 = 0;
    for pair in voicings.windows(2) {
        let prev = &pair[0];
        let curr = &pair[1];
        let n = prev.len().min(curr.len());
        for i in 0..n {
            total = total.saturating_add(u32::from(curr[i].abs_diff(prev[i])));
        }
    }
    total
}

fn select_required_pcs(
    pcs: &[u8],
    target_voices: usize,
    bass_pc: u8,
    enforce_bass: bool,
) -> Vec<u8> {
    let mut req = Vec::new();
    if enforce_bass && !req.contains(&bass_pc) {
        req.push(bass_pc);
    }
    for &pc in pcs {
        if req.len() >= target_voices {
            break;
        }
        if !req.contains(&pc) {
            req.push(pc);
        }
    }
    req
}

struct SearchContext<'a> {
    prev: &'a [u8],
    allowed: &'a [u8],
    target_voices: usize,
    required_mask: u16,
    required_bass_pc: Option<u8>,
    step_limit: u8,
    config: &'a VoiceLeadingConfig,
    center_midi: u8,
}

#[derive(Clone)]
struct ScoredCandidate {
    cost: i32,
    distance: u32,
    voicing: Vec<u8>,
}

fn find_best_candidate(
    prev: &[u8],
    allowed: &[u8],
    target_voices: usize,
    required_pcs: &[u8],
    required_bass_pc: Option<u8>,
    step_limit: u8,
    config: &VoiceLeadingConfig,
) -> Option<Vec<u8>> {
    if allowed.len() < target_voices || target_voices == 0 {
        return None;
    }

    let mut required_mask: u16 = 0;
    for &pc in required_pcs {
        required_mask |= 1_u16 << (pc % 12);
    }

    let center_midi =
        ((u16::from(config.range.min_midi) + u16::from(config.range.max_midi)) / 2) as u8;

    let ctx = SearchContext {
        prev,
        allowed,
        target_voices,
        required_mask,
        required_bass_pc,
        step_limit,
        config,
        center_midi,
    };

    let mut current = Vec::with_capacity(target_voices);
    let mut best: Option<ScoredCandidate> = None;
    search_combinations(&ctx, 0, 0, &mut current, &mut best);
    best.map(|item| item.voicing)
}

fn search_combinations(
    ctx: &SearchContext<'_>,
    start_idx: usize,
    covered_mask: u16,
    current: &mut Vec<u8>,
    best: &mut Option<ScoredCandidate>,
) {
    let depth = current.len();
    if depth == ctx.target_voices {
        if (covered_mask & ctx.required_mask) != ctx.required_mask {
            return;
        }
        let candidate = score_candidate(ctx, current);
        let is_better = match best {
            None => true,
            Some(existing) => {
                (candidate.cost, candidate.distance, &candidate.voicing)
                    < (existing.cost, existing.distance, &existing.voicing)
            }
        };
        if is_better {
            *best = Some(candidate);
        }
        return;
    }

    let remaining_slots = ctx.target_voices - depth;
    let missing_required = (ctx.required_mask & !covered_mask).count_ones() as usize;
    if missing_required > remaining_slots {
        return;
    }

    if ctx.allowed.len() < start_idx + remaining_slots {
        return;
    }

    let max_start = ctx.allowed.len() - remaining_slots;
    for idx in start_idx..=max_start {
        let pitch = ctx.allowed[idx];
        if depth == 0
            && let Some(bass_pc) = ctx.required_bass_pc
            && pitch % 12 != bass_pc
        {
            continue;
        }
        if depth < ctx.prev.len() && pitch.abs_diff(ctx.prev[depth]) > ctx.step_limit {
            continue;
        }
        current.push(pitch);
        let next_mask = covered_mask | (1_u16 << (pitch % 12));
        search_combinations(ctx, idx + 1, next_mask, current, best);
        current.pop();
    }
}

fn score_candidate(ctx: &SearchContext<'_>, voicing: &[u8]) -> ScoredCandidate {
    if ctx.prev.is_empty() {
        let span = voicing
            .last()
            .copied()
            .unwrap_or(0)
            .saturating_sub(voicing.first().copied().unwrap_or(0));
        let avg = voicing.iter().map(|&p| i32::from(p)).sum::<i32>() / (voicing.len() as i32);
        let center_diff = (avg - i32::from(ctx.center_midi)).abs();
        let cost = i32::from(span) * 4 + center_diff * 3;
        return ScoredCandidate {
            cost,
            distance: 0,
            voicing: voicing.to_vec(),
        };
    }

    let n = ctx.prev.len().min(voicing.len());
    let mut distance: u32 = 0;
    let mut large_leaps: i32 = 0;
    for i in 0..n {
        let step = voicing[i].abs_diff(ctx.prev[i]);
        distance = distance.saturating_add(u32::from(step));
        if step > LARGE_LEAP_THRESHOLD {
            large_leaps += 1;
        }
    }

    let (p5, p8) = count_parallel_intervals(ctx.prev, voicing);
    let common_tones = count_common_tones(ctx.prev, voicing);

    let mut cost = (distance as i32) * WEIGHT_SEMITONE + large_leaps * WEIGHT_LARGE_LEAP;
    if ctx.config.avoid_parallel_fifths {
        cost += i32::from(p5) * WEIGHT_PARALLEL_FIFTH;
    }
    if ctx.config.avoid_parallel_octaves {
        cost += i32::from(p8) * WEIGHT_PARALLEL_OCTAVE;
    }
    if ctx.config.prefer_common_tones {
        cost -= i32::from(common_tones) * WEIGHT_COMMON_TONE_BONUS;
    }

    ScoredCandidate {
        cost,
        distance,
        voicing: voicing.to_vec(),
    }
}

fn count_common_tones(prev: &[u8], curr: &[u8]) -> u8 {
    let prev_set: BTreeSet<u8> = prev.iter().copied().collect();
    let count = curr.iter().filter(|pitch| prev_set.contains(pitch)).count();
    count.min(usize::from(u8::MAX)) as u8
}

fn build_result(prev: &[u8], voicing: Vec<u8>) -> VoiceLeadingResult {
    let n = prev.len().min(voicing.len());
    let mut total_semitone_distance: u32 = 0;
    let mut per_voice_deltas = Vec::with_capacity(voicing.len());

    for (idx, &pitch) in voicing.iter().enumerate() {
        if idx < n {
            let delta = i16::from(pitch) - i16::from(prev[idx]);
            total_semitone_distance =
                total_semitone_distance.saturating_add(u32::from(pitch.abs_diff(prev[idx])));
            per_voice_deltas.push(delta.clamp(i16::from(i8::MIN), i16::from(i8::MAX)) as i8);
        } else {
            per_voice_deltas.push(0);
        }
    }

    let (parallel_fifth_count, parallel_octave_count) = count_parallel_intervals(prev, &voicing);
    let common_tones = count_common_tones(prev, &voicing);
    let avoided_parallels = parallel_fifth_count == 0 && parallel_octave_count == 0;

    VoiceLeadingResult {
        voicing,
        total_semitone_distance,
        per_voice_deltas,
        common_tones,
        avoided_parallels,
        parallel_fifth_count,
        parallel_octave_count,
    }
}

fn fallback_voicing(
    chord: &HarmonyChord,
    min_midi: u8,
    max_midi: u8,
    target_voices: usize,
) -> Vec<u8> {
    let base_octave = (min_midi / 12) * 12;
    let mut notes = chord.root_position_voicing(base_octave);
    for pitch in &mut notes {
        while *pitch < min_midi && *pitch + 12 <= max_midi {
            *pitch += 12;
        }
        while *pitch > max_midi && *pitch >= 12 + min_midi {
            *pitch -= 12;
        }
    }
    notes.sort_unstable();
    notes.dedup();
    while notes.len() < target_voices {
        if let Some(&first) = notes.first() {
            let doubled = first.saturating_add(12).min(max_midi);
            if !notes.contains(&doubled) {
                notes.push(doubled);
                notes.sort_unstable();
                continue;
            }
        }
        break;
    }
    notes
}
