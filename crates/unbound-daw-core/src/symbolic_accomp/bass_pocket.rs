use crate::timebase::TimeSignature;

use super::harmony_voicing::ScheduledChordSpan;
use super::types::{
    AccompRole, BassPattern, MAX_BASS_MIDI_PITCH, MIN_BASS_MIDI_PITCH, PitchClass, ScaleMode,
    SplitMix64, SymbolicAccompError, SymbolicMidiEvent, TrackEventStream,
};

#[derive(Debug, Clone, PartialEq)]
pub struct GeneratedBassTrack {
    pub stream: TrackEventStream,
    pub kick_bass_alignment_ratio: f64,
    pub parallel_fifth_or_octave_violations: usize,
    pub harmony_bass_collision_count: usize,
}

pub fn generate_bass_stream(
    spans: &[ScheduledChordSpan],
    kick_onset_ticks: &[u64],
    tonic: PitchClass,
    scale_mode: ScaleMode,
    time_signature: TimeSignature,
    pattern: BassPattern,
    seed: u64,
) -> Result<GeneratedBassTrack, SymbolicAccompError> {
    if spans.is_empty() {
        return Err(SymbolicAccompError::EmptyChordProgression);
    }

    let ticks_per_beat = time_signature.ticks_per_beat();
    let ticks_per_bar = time_signature.ticks_per_bar();
    let total_ticks = spans
        .last()
        .map(|s| s.start_tick.saturating_add(s.duration_ticks))
        .unwrap_or(0);

    let mut rng = SplitMix64::new(seed ^ 0xBA55_CAFE_1122_3344);
    let mut events: Vec<SymbolicMidiEvent> = Vec::new();
    let mut prev_bass_pitch: Option<u8> = None;
    let mut prev_harmony_top: Option<u8> = None;

    for (span_idx, span) in spans.iter().enumerate() {
        let span_end = span
            .start_tick
            .checked_add(span.duration_ticks)
            .ok_or(SymbolicAccompError::TickOverflow)?;
        let lowest_harmony = span.voicing.first().copied().unwrap_or(60);
        let top_harmony = span.voicing.last().copied().unwrap_or(72);
        let max_safe_bass = MAX_BASS_MIDI_PITCH.min(lowest_harmony.saturating_sub(1));
        let min_safe_bass = MIN_BASS_MIDI_PITCH.min(max_safe_bass);

        let bass_pc = span.chord.effective_bass();
        let next_bass_pc = spans
            .get(span_idx + 1)
            .map(|next_span| next_span.chord.effective_bass())
            .unwrap_or(bass_pc);

        let mut onsets: Vec<u64> = kick_onset_ticks
            .iter()
            .copied()
            .filter(|&t| t >= span.start_tick && t < span_end)
            .collect();
        if !onsets.contains(&span.start_tick) {
            onsets.insert(0, span.start_tick);
        }

        match pattern {
            BassPattern::SubPedal => {
                if onsets.len() > 2 {
                    let first = onsets[0];
                    let mid = onsets[onsets.len() / 2];
                    onsets = vec![first, mid];
                }
            }
            BassPattern::WalkingPassing => {
                let mut beat_tick = span.start_tick;
                while beat_tick < span_end {
                    if !onsets.contains(&beat_tick) {
                        onsets.push(beat_tick);
                    }
                    beat_tick = beat_tick
                        .checked_add(ticks_per_beat)
                        .ok_or(SymbolicAccompError::TickOverflow)?;
                }
            }
            BassPattern::SyncopatedFunk => {
                let sixteenth = (ticks_per_beat / 4).max(1);
                let sync_tick = span.start_tick.saturating_add(sixteenth * 6);
                if sync_tick < span_end && !onsets.contains(&sync_tick) {
                    onsets.push(sync_tick);
                }
            }
            BassPattern::RootOctave => {}
        }

        onsets.sort_unstable();
        onsets.dedup();

        for (onset_idx, &onset) in onsets.iter().enumerate() {
            let next_onset = onsets
                .get(onset_idx + 1)
                .copied()
                .unwrap_or(span_end)
                .min(span_end);
            let raw_gap = next_onset.saturating_sub(onset).max(1);
            let gate_num = match pattern {
                BassPattern::SubPedal => 15,
                BassPattern::SyncopatedFunk => 10,
                _ => 13,
            };
            let duration_ticks = ((raw_gap * gate_num) / 16).max(1).min(span_end - onset);

            let desired_pitch = choose_bass_pitch(
                bass_pc,
                next_bass_pc,
                tonic,
                scale_mode,
                pattern,
                onset_idx,
                onsets.len(),
                min_safe_bass,
                max_safe_bass,
            );

            let safe_pitch = repair_parallel_fifth_or_octave(
                desired_pitch,
                prev_bass_pitch,
                prev_harmony_top,
                top_harmony,
                bass_pc,
                &span.chord.pitch_classes(),
                min_safe_bass,
                max_safe_bass,
            );

            let is_bar_downbeat = ticks_per_bar > 0 && (onset % ticks_per_bar == 0);
            let accent = if is_bar_downbeat || onset_idx == 0 {
                10
            } else {
                0
            };
            let vel = (92_i16 + accent + rng.next_range_i16(-6, 5)).clamp(40, 124) as u8;

            events.push(SymbolicMidiEvent {
                start_tick: onset,
                duration_ticks,
                pitch: safe_pitch,
                velocity: vel,
                role: AccompRole::Bass,
            });
            prev_bass_pitch = Some(safe_pitch);
            prev_harmony_top = Some(top_harmony);
        }
    }

    events.sort_by_key(|ev| (ev.start_tick, ev.pitch, ev.duration_ticks));

    let alignment_ratio = compute_kick_bass_alignment(kick_onset_ticks, &events, ticks_per_beat);
    let parallel_violations = count_parallel_fifth_or_octave_violations(&events, spans);
    let collision_count = count_harmony_bass_collisions(&events, spans, total_ticks);

    Ok(GeneratedBassTrack {
        stream: TrackEventStream {
            role: AccompRole::Bass,
            track_label: "Bass".to_owned(),
            events,
        },
        kick_bass_alignment_ratio: alignment_ratio,
        parallel_fifth_or_octave_violations: parallel_violations,
        harmony_bass_collision_count: collision_count,
    })
}

#[expect(clippy::too_many_arguments)]
fn choose_bass_pitch(
    bass_pc: PitchClass,
    next_bass_pc: PitchClass,
    tonic: PitchClass,
    scale_mode: ScaleMode,
    pattern: BassPattern,
    onset_idx: usize,
    total_onsets: usize,
    min_pitch: u8,
    max_pitch: u8,
) -> u8 {
    let root_pitch = place_pc_in_range(bass_pc, min_pitch, max_pitch, 36);
    if onset_idx == 0 {
        return root_pitch;
    }

    match pattern {
        BassPattern::SubPedal => root_pitch,
        BassPattern::RootOctave => {
            if onset_idx % 2 == 1 {
                let oct_up = root_pitch.saturating_add(12);
                if oct_up <= max_pitch {
                    oct_up
                } else {
                    root_pitch
                }
            } else {
                root_pitch
            }
        }
        BassPattern::SyncopatedFunk => match onset_idx % 3 {
            1 => {
                let fifth =
                    place_pc_in_range(bass_pc.transpose(7), min_pitch, max_pitch, root_pitch + 5);
                if scale_mode.contains(tonic, PitchClass::from_midi(fifth)) {
                    fifth
                } else {
                    root_pitch
                }
            }
            2 => {
                let oct = root_pitch.saturating_add(12);
                if oct <= max_pitch { oct } else { root_pitch }
            }
            _ => root_pitch,
        },
        BassPattern::WalkingPassing => {
            if onset_idx + 1 == total_onsets && total_onsets >= 2 {
                let target = place_pc_in_range(next_bass_pc, min_pitch, max_pitch, root_pitch);
                find_diatonic_approach(target, tonic, scale_mode, min_pitch, max_pitch)
            } else if onset_idx % 2 == 1 {
                let fifth_pc = bass_pc.transpose(7);
                if scale_mode.contains(tonic, fifth_pc) {
                    place_pc_in_range(fifth_pc, min_pitch, max_pitch, root_pitch + 5)
                } else {
                    root_pitch
                }
            } else {
                root_pitch
            }
        }
    }
}

fn find_diatonic_approach(
    target_pitch: u8,
    tonic: PitchClass,
    scale_mode: ScaleMode,
    min_pitch: u8,
    max_pitch: u8,
) -> u8 {
    for delta in [-1_i16, -2, 1, 2] {
        let candidate = i16::from(target_pitch) + delta;
        if candidate >= i16::from(min_pitch) && candidate <= i16::from(max_pitch) {
            let p = candidate as u8;
            if scale_mode.contains(tonic, PitchClass::from_midi(p)) {
                return p;
            }
        }
    }
    target_pitch
}

fn place_pc_in_range(pc: PitchClass, min_pitch: u8, max_pitch: u8, preferred: u8) -> u8 {
    let mut best = min_pitch;
    let mut best_dist = u8::MAX;
    for octave in 0_u8..=10_u8 {
        let cand = octave.saturating_mul(12).saturating_add(pc.get());
        if cand >= min_pitch && cand <= max_pitch {
            let dist = cand.abs_diff(preferred);
            if dist < best_dist {
                best_dist = dist;
                best = cand;
            }
        }
    }
    best
}

fn is_perfect_fifth_or_octave(bass: u8, upper: u8) -> bool {
    if upper <= bass {
        return false;
    }
    let iv = (upper - bass) % 12;
    iv == 0 || iv == 7
}

#[expect(clippy::too_many_arguments)]
fn repair_parallel_fifth_or_octave(
    desired_bass: u8,
    prev_bass: Option<u8>,
    prev_upper: Option<u8>,
    curr_upper: u8,
    bass_pc: PitchClass,
    chord_pcs: &[PitchClass],
    min_pitch: u8,
    max_pitch: u8,
) -> u8 {
    let (Some(pb), Some(pu)) = (prev_bass, prev_upper) else {
        return desired_bass;
    };
    if !violates_parallel(pb, pu, desired_bass, curr_upper) {
        return desired_bass;
    }

    for &pc in chord_pcs {
        let cand = place_pc_in_range(pc, min_pitch, max_pitch, desired_bass);
        if !violates_parallel(pb, pu, cand, curr_upper) {
            return cand;
        }
    }
    for shift in [-12_i16, 12, -5, 5, -2, 2] {
        let c = i16::from(desired_bass) + shift;
        if c >= i16::from(min_pitch) && c <= i16::from(max_pitch) {
            let cand = c as u8;
            if !violates_parallel(pb, pu, cand, curr_upper) {
                return cand;
            }
        }
    }
    place_pc_in_range(bass_pc, min_pitch, max_pitch, desired_bass)
}

fn violates_parallel(prev_bass: u8, prev_upper: u8, curr_bass: u8, curr_upper: u8) -> bool {
    if prev_bass == curr_bass && prev_upper == curr_upper {
        return false;
    }
    let bass_dir = curr_bass.cmp(&prev_bass);
    let upper_dir = curr_upper.cmp(&prev_upper);
    if bass_dir != upper_dir || bass_dir == std::cmp::Ordering::Equal {
        return false;
    }
    if !is_perfect_fifth_or_octave(prev_bass, prev_upper)
        || !is_perfect_fifth_or_octave(curr_bass, curr_upper)
    {
        return false;
    }
    let prev_iv = (prev_upper - prev_bass) % 12;
    let curr_iv = (curr_upper - curr_bass) % 12;
    prev_iv == curr_iv
}

fn compute_kick_bass_alignment(
    kick_ticks: &[u64],
    bass_events: &[SymbolicMidiEvent],
    ticks_per_beat: u64,
) -> f64 {
    if kick_ticks.is_empty() {
        return 1.0;
    }
    let tolerance = (ticks_per_beat / 16).max(1);
    let matched = kick_ticks
        .iter()
        .filter(|&&kt| {
            bass_events
                .iter()
                .any(|ev| ev.start_tick.abs_diff(kt) <= tolerance)
        })
        .count();
    (matched as f64) / (kick_ticks.len() as f64)
}

pub fn count_parallel_fifth_or_octave_violations(
    bass_events: &[SymbolicMidiEvent],
    spans: &[ScheduledChordSpan],
) -> usize {
    let mut violations = 0;
    let mut prev: Option<(u8, u8)> = None;
    for ev in bass_events {
        let upper = spans
            .iter()
            .find(|s| {
                ev.start_tick >= s.start_tick && ev.start_tick < s.start_tick + s.duration_ticks
            })
            .and_then(|s| s.voicing.last().copied());
        if let Some(curr_upper) = upper {
            if let Some((pb, pu)) = prev
                && violates_parallel(pb, pu, ev.pitch, curr_upper)
            {
                violations += 1;
            }
            prev = Some((ev.pitch, curr_upper));
        }
    }
    violations
}

fn count_harmony_bass_collisions(
    bass_events: &[SymbolicMidiEvent],
    spans: &[ScheduledChordSpan],
    total_ticks: u64,
) -> usize {
    let mut collisions = 0;
    for ev in bass_events {
        if ev.start_tick >= total_ticks {
            continue;
        }
        if let Some(span) = spans.iter().find(|s| {
            ev.start_tick >= s.start_tick && ev.start_tick < s.start_tick + s.duration_ticks
        }) && let Some(&lowest_harmony) = span.voicing.first()
            && ev.pitch >= lowest_harmony
        {
            collisions += 1;
        }
    }
    collisions
}
