use crate::timebase::TimeSignature;

use super::types::{
    AccompRole, ChordQuality, ChordSymbol, HarmonyTexture, MAX_HARMONY_MIDI_PITCH,
    MIN_HARMONY_MIDI_PITCH, PitchClass, ScaleMode, SplitMix64, StyleTemplate, SymbolicAccompError,
    SymbolicMidiEvent, TrackEventStream,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledChordSpan {
    pub chord: ChordSymbol,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub voicing: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GeneratedHarmonyBundle {
    pub spans: Vec<ScheduledChordSpan>,
    pub harmony_stream: TrackEventStream,
    pub arpeggio_stream: Option<TrackEventStream>,
    pub average_semitone_movement: f64,
    pub max_semitone_movement: u8,
    pub voice_crossing_count: usize,
}

pub fn synthesize_default_progression(
    tonic: PitchClass,
    scale_mode: ScaleMode,
    style: StyleTemplate,
    time_signature: TimeSignature,
    bars: u16,
) -> Result<Vec<ChordSymbol>, SymbolicAccompError> {
    if bars == 0 {
        return Err(SymbolicAccompError::InvalidBarCount(0));
    }
    let degrees: &[usize] = match style {
        StyleTemplate::Pop => &[0, 4, 5, 3],
        StyleTemplate::Rock => &[0, 5, 3, 4],
        StyleTemplate::Jazz => &[1, 4, 0, 5],
        StyleTemplate::LoFi => &[3, 4, 2, 5],
        StyleTemplate::Cinematic => &[0, 5, 2, 6],
        StyleTemplate::Edm => &[5, 3, 0, 4],
        StyleTemplate::Funk => &[0, 3, 0, 4],
        StyleTemplate::Trap => &[0, 5, 3, 4],
        StyleTemplate::OddMeter => &[0, 1, 4, 3],
    };
    let pcs = scale_mode.pitch_classes(tonic);
    let beats_per_bar = time_signature.numerator();
    let mut chords = Vec::with_capacity(usize::from(bars));
    for idx in 0..usize::from(bars) {
        let deg = degrees[idx % degrees.len()];
        let root = pcs[deg % 7];
        let base_quality = scale_mode.diatonic_triad_quality(deg);
        let quality = match style {
            StyleTemplate::Jazz | StyleTemplate::LoFi => match base_quality {
                ChordQuality::Major => {
                    if deg == 4 {
                        ChordQuality::Dominant7
                    } else {
                        ChordQuality::Major7
                    }
                }
                ChordQuality::Minor => ChordQuality::Minor7,
                ChordQuality::Diminished => ChordQuality::HalfDiminished7,
                other => other,
            },
            _ => base_quality,
        };
        chords.push(ChordSymbol::new(root, quality, beats_per_bar)?);
    }
    Ok(chords)
}

pub fn solve_smooth_voicing(chord: &ChordSymbol, previous_voicing: Option<&[u8]>) -> Vec<u8> {
    let pcs = chord.pitch_classes();
    let voice_count = pcs.len().clamp(3, 4);
    let mut target_pcs: Vec<u8> = pcs.iter().take(voice_count).map(|pc| pc.get()).collect();
    while target_pcs.len() < 3 {
        target_pcs.push(chord.root.get());
    }

    let Some(prev) = previous_voicing else {
        return build_initial_voicing(&target_pcs);
    };

    let mut best_voicing: Vec<u8> = Vec::new();
    let mut best_cost = u32::MAX;

    for inversion in 0..target_pcs.len() {
        for base_octave in 3_u8..=5_u8 {
            let mut candidate = Vec::with_capacity(target_pcs.len());
            let first_pc = target_pcs[inversion];
            let mut current = (base_octave + 1) * 12 + first_pc;
            while current < MIN_HARMONY_MIDI_PITCH {
                current = current.saturating_add(12);
            }
            candidate.push(current);

            for offset in 1..target_pcs.len() {
                let pc = target_pcs[(inversion + offset) % target_pcs.len()];
                let mut note = (current / 12) * 12 + pc;
                while note <= current {
                    note = note.saturating_add(12);
                }
                candidate.push(note);
                current = note;
            }

            if candidate
                .iter()
                .any(|&p| !(MIN_HARMONY_MIDI_PITCH..=MAX_HARMONY_MIDI_PITCH).contains(&p))
            {
                continue;
            }

            let cost = voicing_transition_cost(prev, &candidate);
            if cost < best_cost {
                best_cost = cost;
                best_voicing = candidate;
            }
        }
    }

    if best_voicing.is_empty() {
        build_initial_voicing(&target_pcs)
    } else {
        best_voicing
    }
}

fn build_initial_voicing(target_pcs: &[u8]) -> Vec<u8> {
    let mut voicing = Vec::with_capacity(target_pcs.len());
    let mut prev_pitch = MIN_HARMONY_MIDI_PITCH.saturating_sub(1);
    for (idx, &pc) in target_pcs.iter().enumerate() {
        let base_octave = if idx == 0 { 4_u8 } else { prev_pitch / 12 };
        let mut pitch = base_octave * 12 + pc;
        while pitch <= prev_pitch || pitch < MIN_HARMONY_MIDI_PITCH {
            pitch = pitch.saturating_add(12);
        }
        if pitch > MAX_HARMONY_MIDI_PITCH {
            pitch = MAX_HARMONY_MIDI_PITCH;
        }
        voicing.push(pitch);
        prev_pitch = pitch;
    }
    voicing.sort_unstable();
    voicing
}

fn voicing_transition_cost(prev: &[u8], next: &[u8]) -> u32 {
    let common = prev.len().min(next.len());
    let mut total: u32 = 0;
    for i in 0..common {
        total += u32::from(prev[i].abs_diff(next[i]));
    }
    if next.len() > common
        && let Some(&last_prev) = prev.last()
    {
        for &extra in &next[common..] {
            total += u32::from(last_prev.abs_diff(extra));
        }
    }
    let center_bias: u32 = next.iter().map(|&p| u32::from(p.abs_diff(62)) / 6).sum();
    total + center_bias
}

pub fn generate_harmony_bundle(
    chords: &[ChordSymbol],
    time_signature: TimeSignature,
    style: StyleTemplate,
    texture: HarmonyTexture,
    bars: u16,
    seed: u64,
    include_arpeggio_layer: bool,
) -> Result<GeneratedHarmonyBundle, SymbolicAccompError> {
    if bars == 0 {
        return Err(SymbolicAccompError::InvalidBarCount(0));
    }
    if chords.is_empty() {
        return Err(SymbolicAccompError::EmptyChordProgression);
    }

    let ticks_per_beat = time_signature.ticks_per_beat();
    let ticks_per_bar = time_signature.ticks_per_bar();
    let total_ticks = u64::from(bars)
        .checked_mul(ticks_per_bar)
        .ok_or(SymbolicAccompError::TickOverflow)?;

    let mut spans: Vec<ScheduledChordSpan> = Vec::new();
    let mut cursor_tick: u64 = 0;
    let mut chord_idx: usize = 0;
    let mut prev_voicing: Option<Vec<u8>> = None;
    let mut movement_sum: u64 = 0;
    let mut movement_count: u64 = 0;
    let mut max_movement: u8 = 0;
    let mut voice_crossing_count: usize = 0;

    while cursor_tick < total_ticks {
        let chord = &chords[chord_idx % chords.len()];
        let raw_dur = u64::from(chord.duration_beats)
            .checked_mul(ticks_per_beat)
            .ok_or(SymbolicAccompError::TickOverflow)?;
        let remaining = total_ticks - cursor_tick;
        let span_dur = raw_dur.min(remaining).max(1);

        let voicing = solve_smooth_voicing(chord, prev_voicing.as_deref());
        for pair in voicing.windows(2) {
            if pair[0] >= pair[1] {
                voice_crossing_count += 1;
            }
        }
        if let Some(prev) = prev_voicing.as_ref() {
            let common = prev.len().min(voicing.len());
            for i in 0..common {
                let diff = prev[i].abs_diff(voicing[i]);
                movement_sum += u64::from(diff);
                movement_count += 1;
                if diff > max_movement {
                    max_movement = diff;
                }
            }
        }

        spans.push(ScheduledChordSpan {
            chord: chord.clone(),
            start_tick: cursor_tick,
            duration_ticks: span_dur,
            voicing: voicing.clone(),
        });
        prev_voicing = Some(voicing);
        cursor_tick = cursor_tick
            .checked_add(span_dur)
            .ok_or(SymbolicAccompError::TickOverflow)?;
        chord_idx += 1;
    }

    let mut rng = SplitMix64::new(seed ^ 0x4A2B_9988_7766_5544);
    let base_vel = match style {
        StyleTemplate::Rock | StyleTemplate::Edm => 88_i16,
        StyleTemplate::LoFi | StyleTemplate::Jazz => 72_i16,
        StyleTemplate::Cinematic => 78_i16,
        _ => 80_i16,
    };

    let mut harmony_events: Vec<SymbolicMidiEvent> = Vec::new();
    let mut arp_events: Vec<SymbolicMidiEvent> = Vec::new();

    for span in &spans {
        emit_texture_for_span(
            span,
            texture,
            ticks_per_beat,
            base_vel,
            &mut rng,
            &mut harmony_events,
        )?;
        if include_arpeggio_layer {
            emit_arpeggio_for_span(
                span,
                ticks_per_beat,
                base_vel - 6,
                &mut rng,
                AccompRole::Arpeggio,
                &mut arp_events,
            )?;
        }
    }

    harmony_events.sort_by_key(|ev| (ev.start_tick, ev.pitch, ev.duration_ticks));
    arp_events.sort_by_key(|ev| (ev.start_tick, ev.pitch, ev.duration_ticks));

    let average_semitone_movement = if movement_count == 0 {
        0.0
    } else {
        (movement_sum as f64) / (movement_count as f64)
    };

    let arpeggio_stream = if include_arpeggio_layer {
        Some(TrackEventStream {
            role: AccompRole::Arpeggio,
            track_label: "Arpeggio".to_owned(),
            events: arp_events,
        })
    } else {
        None
    };

    Ok(GeneratedHarmonyBundle {
        spans,
        harmony_stream: TrackEventStream {
            role: AccompRole::Harmony,
            track_label: "Harmony".to_owned(),
            events: harmony_events,
        },
        arpeggio_stream,
        average_semitone_movement,
        max_semitone_movement: max_movement,
        voice_crossing_count,
    })
}

fn emit_texture_for_span(
    span: &ScheduledChordSpan,
    texture: HarmonyTexture,
    ticks_per_beat: u64,
    base_vel: i16,
    rng: &mut SplitMix64,
    out: &mut Vec<SymbolicMidiEvent>,
) -> Result<(), SymbolicAccompError> {
    let span_end = span
        .start_tick
        .checked_add(span.duration_ticks)
        .ok_or(SymbolicAccompError::TickOverflow)?;

    match texture {
        HarmonyTexture::SustainedPad => {
            let dur = span
                .duration_ticks
                .saturating_sub(ticks_per_beat / 16)
                .max(1);
            for &pitch in &span.voicing {
                let vel = (base_vel - 4 + rng.next_range_i16(-4, 4)).clamp(20, 120) as u8;
                out.push(SymbolicMidiEvent {
                    start_tick: span.start_tick,
                    duration_ticks: dur,
                    pitch,
                    velocity: vel,
                    role: AccompRole::Harmony,
                });
            }
        }
        HarmonyTexture::BlockChords => {
            let step = (ticks_per_beat * 2).min(span.duration_ticks).max(1);
            let mut t = span.start_tick;
            while t < span_end {
                let remaining = span_end - t;
                let note_dur = ((step * 7) / 8).min(remaining).max(1);
                for &pitch in &span.voicing {
                    let accent = if t == span.start_tick { 6 } else { -2 };
                    let vel = (base_vel + accent + rng.next_range_i16(-5, 5)).clamp(24, 124) as u8;
                    out.push(SymbolicMidiEvent {
                        start_tick: t,
                        duration_ticks: note_dur,
                        pitch,
                        velocity: vel,
                        role: AccompRole::Harmony,
                    });
                }
                t = t
                    .checked_add(step)
                    .ok_or(SymbolicAccompError::TickOverflow)?;
            }
        }
        HarmonyTexture::CompingSyncopated => {
            let eighth = (ticks_per_beat / 2).max(1);
            let pattern_offsets: [u64; 4] = [0, 3, 6, 7];
            let cycle_ticks = eighth * 8;
            let mut cycle_start = span.start_tick;
            while cycle_start < span_end {
                for (idx, &slot) in pattern_offsets.iter().enumerate() {
                    let onset = cycle_start
                        .checked_add(slot * eighth)
                        .ok_or(SymbolicAccompError::TickOverflow)?;
                    if onset >= span_end {
                        break;
                    }
                    let remaining = span_end - onset;
                    let note_dur = (eighth * if idx == 0 { 2 } else { 1 })
                        .min(remaining)
                        .max(1);
                    for &pitch in &span.voicing {
                        let accent = if idx == 0 { 8 } else { -4 };
                        let vel =
                            (base_vel + accent + rng.next_range_i16(-6, 5)).clamp(24, 122) as u8;
                        out.push(SymbolicMidiEvent {
                            start_tick: onset,
                            duration_ticks: note_dur,
                            pitch,
                            velocity: vel,
                            role: AccompRole::Harmony,
                        });
                    }
                }
                cycle_start = cycle_start
                    .checked_add(cycle_ticks)
                    .ok_or(SymbolicAccompError::TickOverflow)?;
            }
        }
        HarmonyTexture::ArpeggioUpDown => {
            emit_arpeggio_for_span(
                span,
                ticks_per_beat,
                base_vel,
                rng,
                AccompRole::Harmony,
                out,
            )?;
        }
    }
    Ok(())
}

fn emit_arpeggio_for_span(
    span: &ScheduledChordSpan,
    ticks_per_beat: u64,
    base_vel: i16,
    rng: &mut SplitMix64,
    role: AccompRole,
    out: &mut Vec<SymbolicMidiEvent>,
) -> Result<(), SymbolicAccompError> {
    if span.voicing.is_empty() {
        return Ok(());
    }
    let step = (ticks_per_beat / 2).max(1);
    let span_end = span
        .start_tick
        .checked_add(span.duration_ticks)
        .ok_or(SymbolicAccompError::TickOverflow)?;

    let mut sequence: Vec<u8> = span.voicing.clone();
    if span.voicing.len() > 2 {
        for &p in span.voicing[1..span.voicing.len() - 1].iter().rev() {
            sequence.push(p);
        }
    }

    let mut t = span.start_tick;
    let mut seq_idx: usize = 0;
    while t < span_end {
        let remaining = span_end - t;
        let note_dur = ((step * 7) / 8).min(remaining).max(1);
        let pitch = sequence[seq_idx % sequence.len()];
        let accent = if seq_idx.is_multiple_of(sequence.len()) {
            6
        } else {
            -2
        };
        let vel = (base_vel + accent + rng.next_range_i16(-5, 5)).clamp(24, 122) as u8;
        out.push(SymbolicMidiEvent {
            start_tick: t,
            duration_ticks: note_dur,
            pitch,
            velocity: vel,
            role,
        });
        t = t
            .checked_add(step)
            .ok_or(SymbolicAccompError::TickOverflow)?;
        seq_idx += 1;
    }
    Ok(())
}
