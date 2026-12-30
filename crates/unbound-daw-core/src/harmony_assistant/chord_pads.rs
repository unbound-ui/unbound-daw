use std::collections::BTreeMap;

use crate::id::NoteId;
use crate::midi_fx::{ArpMode, StrumDirection, SyncRate};
use crate::model::{MidiNote, MidiPitch, MidiVelocity};
use crate::timebase::{PPQ, Tick, TickDuration};

use super::types::{
    ChordPadSlot, HarmonyTimelineEvent, MAX_ARP_OCTAVES, MAX_GATE_RATIO, MAX_MIDI_PITCH,
    MAX_VELOCITY_DECAY, MIN_ARP_OCTAVES, MIN_GATE_RATIO, PadPlayMode, PadRhythmPreset,
    VoiceLeadingConfig,
};
use super::voice_leading::solve_voice_leading;

pub fn render_pad_to_midi_notes(
    slot: &ChordPadSlot,
    prev_voicing: Option<&[u8]>,
    vl_config: &VoiceLeadingConfig,
    start_tick: Tick,
    duration: TickDuration,
    velocity: MidiVelocity,
) -> (Vec<MidiNote>, Vec<u8>) {
    let resolved_voicing = resolve_slot_voicing(slot, prev_voicing, vl_config);
    let shifted = apply_octave_shift(&resolved_voicing, slot.octave_shift);
    if shifted.is_empty() {
        return (Vec::new(), resolved_voicing);
    }

    let mut raw_notes: Vec<(u64, u64, u8, u8)> = match &slot.play_mode {
        PadPlayMode::BlockChord { .. } => {
            render_block_chord(&shifted, start_tick, duration, velocity)
        }
        PadPlayMode::Arpeggio {
            mode,
            rate,
            octaves,
            gate,
        } => render_arpeggio(
            &shifted, *mode, *rate, *octaves, *gate, start_tick, duration, velocity,
        ),
        PadPlayMode::Strum {
            direction,
            spread_ticks,
            velocity_decay,
        } => render_strum(
            &shifted,
            *direction,
            *spread_ticks,
            *velocity_decay,
            start_tick,
            duration,
            velocity,
        ),
        PadPlayMode::RhythmPattern { pattern, rate } => {
            render_rhythm_pattern(&shifted, *pattern, *rate, start_tick, duration, velocity)
        }
    };

    raw_notes.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.2.cmp(&b.2))
            .then_with(|| a.1.cmp(&b.1))
    });

    let mut notes = Vec::with_capacity(raw_notes.len());
    for (idx, (offset, dur, pitch_raw, vel_raw)) in raw_notes.into_iter().enumerate() {
        let clamped_pitch = pitch_raw.min(MAX_MIDI_PITCH);
        let clamped_vel = vel_raw.clamp(1, MAX_MIDI_PITCH);
        let clamped_dur = dur.max(1);
        if let (Ok(pitch), Ok(vel), Ok(tick_dur)) = (
            MidiPitch::new(clamped_pitch),
            MidiVelocity::new(clamped_vel),
            TickDuration::new(clamped_dur),
        ) {
            notes.push(MidiNote {
                id: NoteId::new((idx as u64).saturating_add(1)),
                start_offset: Tick::new(offset),
                duration: tick_dur,
                pitch,
                velocity: vel,
                extra_fields: BTreeMap::new(),
            });
        }
    }

    (notes, resolved_voicing)
}

pub fn render_timeline_to_midi_notes(
    events: &[HarmonyTimelineEvent],
    vl_config: &VoiceLeadingConfig,
    velocity: MidiVelocity,
) -> Vec<MidiNote> {
    let mut prev_voicing: Vec<u8> = Vec::new();
    let mut all_notes: Vec<MidiNote> = Vec::new();
    let mut next_id: u64 = 1;

    for event in events {
        let voicing = match &event.voicing_override {
            Some(override_notes) if !override_notes.is_empty() => {
                let mut v: Vec<u8> = override_notes
                    .iter()
                    .copied()
                    .map(|p| p.min(MAX_MIDI_PITCH))
                    .collect();
                v.sort_unstable();
                v.dedup();
                v
            }
            _ => solve_voice_leading(&prev_voicing, &event.chord, vl_config).voicing,
        };
        for &pitch_raw in &voicing {
            if let Ok(pitch) = MidiPitch::new(pitch_raw.min(MAX_MIDI_PITCH)) {
                all_notes.push(MidiNote {
                    id: NoteId::new(next_id),
                    start_offset: event.start_tick,
                    duration: event.duration,
                    pitch,
                    velocity,
                    extra_fields: BTreeMap::new(),
                });
                next_id = next_id.saturating_add(1);
            }
        }
        prev_voicing = voicing;
    }

    all_notes
}

fn resolve_slot_voicing(
    slot: &ChordPadSlot,
    prev_voicing: Option<&[u8]>,
    vl_config: &VoiceLeadingConfig,
) -> Vec<u8> {
    if let Some(override_notes) = &slot.voicing_override
        && !override_notes.is_empty()
    {
        let mut notes: Vec<u8> = override_notes
            .iter()
            .copied()
            .map(|p| p.min(MAX_MIDI_PITCH))
            .collect();
        notes.sort_unstable();
        notes.dedup();
        return notes;
    }

    let use_prev = match &slot.play_mode {
        PadPlayMode::BlockChord {
            follow_voice_leading,
        } => *follow_voice_leading,
        PadPlayMode::Arpeggio { .. }
        | PadPlayMode::Strum { .. }
        | PadPlayMode::RhythmPattern { .. } => true,
    };

    let prev = if use_prev {
        prev_voicing.unwrap_or(&[])
    } else {
        &[]
    };
    solve_voice_leading(prev, &slot.chord, vl_config).voicing
}

fn apply_octave_shift(voicing: &[u8], octave_shift: i8) -> Vec<u8> {
    let shift = i16::from(octave_shift) * 12;
    let mut out: Vec<u8> = voicing
        .iter()
        .map(|&p| (i16::from(p) + shift).clamp(0, i16::from(MAX_MIDI_PITCH)) as u8)
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

fn rate_to_ticks(rate: SyncRate) -> u64 {
    ((PPQ as f64) * rate.beat_fraction()).round().max(1.0) as u64
}

fn scale_velocity(base: MidiVelocity, factor: f64) -> u8 {
    let safe_factor = if factor.is_finite() {
        factor.clamp(0.1, 1.3)
    } else {
        1.0
    };
    (f64::from(base.get()) * safe_factor)
        .round()
        .clamp(1.0, f64::from(MAX_MIDI_PITCH)) as u8
}

fn render_block_chord(
    voicing: &[u8],
    start_tick: Tick,
    duration: TickDuration,
    velocity: MidiVelocity,
) -> Vec<(u64, u64, u8, u8)> {
    voicing
        .iter()
        .map(|&pitch| (start_tick.get(), duration.get(), pitch, velocity.get()))
        .collect()
}

#[expect(clippy::too_many_arguments)]
fn render_arpeggio(
    voicing: &[u8],
    mode: ArpMode,
    rate: SyncRate,
    octaves: u8,
    gate: f64,
    start_tick: Tick,
    duration: TickDuration,
    velocity: MidiVelocity,
) -> Vec<(u64, u64, u8, u8)> {
    let step_ticks = rate_to_ticks(rate);
    let safe_gate = if gate.is_finite() {
        gate.clamp(MIN_GATE_RATIO, MAX_GATE_RATIO)
    } else {
        0.75
    };
    let oct_count = octaves.clamp(MIN_ARP_OCTAVES, MAX_ARP_OCTAVES);

    let mut pool = Vec::with_capacity(voicing.len() * usize::from(oct_count));
    for oct in 0..oct_count {
        let offset = oct.saturating_mul(12);
        for &pitch in voicing {
            let shifted = pitch.saturating_add(offset);
            if shifted <= MAX_MIDI_PITCH && !pool.contains(&shifted) {
                pool.push(shifted);
            }
        }
    }
    pool.sort_unstable();
    if pool.is_empty() {
        return Vec::new();
    }

    let sequence = build_arp_sequence(&pool, mode, start_tick.get());
    let total_ticks = duration.get();
    let mut out = Vec::new();
    let mut cursor: u64 = 0;
    let mut step_idx: usize = 0;

    while cursor < total_ticks {
        let remaining = total_ticks - cursor;
        let note_dur = (((step_ticks as f64) * safe_gate).round().max(1.0) as u64).min(remaining);
        let pitch = sequence[step_idx % sequence.len()];
        let accent = if step_idx.is_multiple_of(4) {
            1.0
        } else {
            0.88
        };
        out.push((
            start_tick.get().saturating_add(cursor),
            note_dur,
            pitch,
            scale_velocity(velocity, accent),
        ));
        cursor = cursor.saturating_add(step_ticks);
        step_idx = step_idx.saturating_add(1);
    }

    out
}

fn build_arp_sequence(pool: &[u8], mode: ArpMode, seed_base: u64) -> Vec<u8> {
    match mode {
        ArpMode::Up | ArpMode::AsPlayed => pool.to_vec(),
        ArpMode::Down => pool.iter().copied().rev().collect(),
        ArpMode::UpDown => {
            let mut seq = pool.to_vec();
            if pool.len() > 2 {
                for &pitch in pool[1..pool.len() - 1].iter().rev() {
                    seq.push(pitch);
                }
            }
            seq
        }
        ArpMode::DownUp => {
            let mut seq: Vec<u8> = pool.iter().copied().rev().collect();
            if pool.len() > 2 {
                for &pitch in &pool[1..pool.len() - 1] {
                    seq.push(pitch);
                }
            }
            seq
        }
        ArpMode::Random => {
            let mut seq = pool.to_vec();
            let mut state = seed_base
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            for &p in pool {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(u64::from(p));
            }
            for i in (1..seq.len()).rev() {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1);
                let j = ((state >> 32) as usize) % (i + 1);
                seq.swap(i, j);
            }
            seq
        }
    }
}

fn render_strum(
    voicing: &[u8],
    direction: StrumDirection,
    spread_ticks: u32,
    velocity_decay: f64,
    start_tick: Tick,
    duration: TickDuration,
    velocity: MidiVelocity,
) -> Vec<(u64, u64, u8, u8)> {
    let ordered: Vec<u8> = match direction {
        StrumDirection::Up => voicing.to_vec(),
        StrumDirection::Down => voicing.iter().copied().rev().collect(),
        StrumDirection::Alternate => {
            let mut alt = Vec::with_capacity(voicing.len());
            let mut left = 0usize;
            let mut right = voicing.len();
            let mut take_left = true;
            while left < right {
                if take_left {
                    alt.push(voicing[left]);
                    left += 1;
                } else {
                    right -= 1;
                    alt.push(voicing[right]);
                }
                take_left = !take_left;
            }
            alt
        }
    };

    let safe_decay = if velocity_decay.is_finite() {
        velocity_decay.clamp(0.0, MAX_VELOCITY_DECAY)
    } else {
        0.0
    };
    let total_ticks = duration.get();
    let count = ordered.len().max(1);
    let max_offset = total_ticks.saturating_sub(1);

    ordered
        .into_iter()
        .enumerate()
        .map(|(idx, pitch)| {
            let raw_offset = u64::from(spread_ticks).saturating_mul(idx as u64);
            let offset = raw_offset.min(max_offset);
            let note_dur = total_ticks.saturating_sub(offset).max(1);
            let decay_ratio = if count > 1 {
                (idx as f64) / ((count - 1) as f64)
            } else {
                0.0
            };
            let vel = scale_velocity(velocity, 1.0 - safe_decay * decay_ratio);
            (
                start_tick.get().saturating_add(offset),
                note_dur,
                pitch,
                vel,
            )
        })
        .collect()
}

#[derive(Clone, Copy)]
enum RhythmHitKind {
    FullChord,
    BassOnly,
    UpperVoices,
    SingleVoice(usize),
}

#[derive(Clone, Copy)]
struct RhythmHit {
    step_offset: u64,
    step_len: u64,
    velocity_scale: f64,
    kind: RhythmHitKind,
}

fn render_rhythm_pattern(
    voicing: &[u8],
    pattern: PadRhythmPreset,
    rate: SyncRate,
    start_tick: Tick,
    duration: TickDuration,
    velocity: MidiVelocity,
) -> Vec<(u64, u64, u8, u8)> {
    let base_step = rate_to_ticks(rate);
    let (cycle_steps, hits): (u64, &[RhythmHit]) = match pattern {
        PadRhythmPreset::PopEighthDrive => (
            8,
            &[
                RhythmHit {
                    step_offset: 0,
                    step_len: 1,
                    velocity_scale: 1.0,
                    kind: RhythmHitKind::FullChord,
                },
                RhythmHit {
                    step_offset: 1,
                    step_len: 1,
                    velocity_scale: 0.78,
                    kind: RhythmHitKind::UpperVoices,
                },
                RhythmHit {
                    step_offset: 2,
                    step_len: 1,
                    velocity_scale: 0.85,
                    kind: RhythmHitKind::FullChord,
                },
                RhythmHit {
                    step_offset: 3,
                    step_len: 1,
                    velocity_scale: 0.75,
                    kind: RhythmHitKind::UpperVoices,
                },
                RhythmHit {
                    step_offset: 4,
                    step_len: 1,
                    velocity_scale: 0.95,
                    kind: RhythmHitKind::FullChord,
                },
                RhythmHit {
                    step_offset: 5,
                    step_len: 1,
                    velocity_scale: 0.76,
                    kind: RhythmHitKind::UpperVoices,
                },
                RhythmHit {
                    step_offset: 6,
                    step_len: 1,
                    velocity_scale: 0.88,
                    kind: RhythmHitKind::FullChord,
                },
                RhythmHit {
                    step_offset: 7,
                    step_len: 1,
                    velocity_scale: 0.72,
                    kind: RhythmHitKind::UpperVoices,
                },
            ],
        ),
        PadRhythmPreset::PianoSyncopatedBlock => (
            8,
            &[
                RhythmHit {
                    step_offset: 0,
                    step_len: 3,
                    velocity_scale: 1.0,
                    kind: RhythmHitKind::FullChord,
                },
                RhythmHit {
                    step_offset: 3,
                    step_len: 3,
                    velocity_scale: 0.9,
                    kind: RhythmHitKind::FullChord,
                },
                RhythmHit {
                    step_offset: 6,
                    step_len: 2,
                    velocity_scale: 0.84,
                    kind: RhythmHitKind::UpperVoices,
                },
            ],
        ),
        PadRhythmPreset::BossaNovaSyncopation => (
            16,
            &[
                RhythmHit {
                    step_offset: 0,
                    step_len: 3,
                    velocity_scale: 0.98,
                    kind: RhythmHitKind::BassOnly,
                },
                RhythmHit {
                    step_offset: 0,
                    step_len: 2,
                    velocity_scale: 0.92,
                    kind: RhythmHitKind::UpperVoices,
                },
                RhythmHit {
                    step_offset: 3,
                    step_len: 2,
                    velocity_scale: 0.82,
                    kind: RhythmHitKind::UpperVoices,
                },
                RhythmHit {
                    step_offset: 6,
                    step_len: 3,
                    velocity_scale: 0.88,
                    kind: RhythmHitKind::FullChord,
                },
                RhythmHit {
                    step_offset: 10,
                    step_len: 2,
                    velocity_scale: 0.84,
                    kind: RhythmHitKind::UpperVoices,
                },
                RhythmHit {
                    step_offset: 12,
                    step_len: 3,
                    velocity_scale: 0.92,
                    kind: RhythmHitKind::BassOnly,
                },
                RhythmHit {
                    step_offset: 13,
                    step_len: 2,
                    velocity_scale: 0.8,
                    kind: RhythmHitKind::UpperVoices,
                },
            ],
        ),
        PadRhythmPreset::ElectronicFourOnFloor => (
            4,
            &[
                RhythmHit {
                    step_offset: 0,
                    step_len: 1,
                    velocity_scale: 1.0,
                    kind: RhythmHitKind::FullChord,
                },
                RhythmHit {
                    step_offset: 1,
                    step_len: 1,
                    velocity_scale: 0.9,
                    kind: RhythmHitKind::FullChord,
                },
                RhythmHit {
                    step_offset: 2,
                    step_len: 1,
                    velocity_scale: 0.95,
                    kind: RhythmHitKind::FullChord,
                },
                RhythmHit {
                    step_offset: 3,
                    step_len: 1,
                    velocity_scale: 0.88,
                    kind: RhythmHitKind::FullChord,
                },
            ],
        ),
        PadRhythmPreset::FolkBrokenChord => (
            8,
            &[
                RhythmHit {
                    step_offset: 0,
                    step_len: 2,
                    velocity_scale: 0.98,
                    kind: RhythmHitKind::BassOnly,
                },
                RhythmHit {
                    step_offset: 1,
                    step_len: 1,
                    velocity_scale: 0.82,
                    kind: RhythmHitKind::SingleVoice(1),
                },
                RhythmHit {
                    step_offset: 2,
                    step_len: 1,
                    velocity_scale: 0.86,
                    kind: RhythmHitKind::SingleVoice(2),
                },
                RhythmHit {
                    step_offset: 3,
                    step_len: 1,
                    velocity_scale: 0.78,
                    kind: RhythmHitKind::SingleVoice(1),
                },
                RhythmHit {
                    step_offset: 4,
                    step_len: 2,
                    velocity_scale: 0.92,
                    kind: RhythmHitKind::SingleVoice(3),
                },
                RhythmHit {
                    step_offset: 5,
                    step_len: 1,
                    velocity_scale: 0.8,
                    kind: RhythmHitKind::SingleVoice(2),
                },
                RhythmHit {
                    step_offset: 6,
                    step_len: 1,
                    velocity_scale: 0.84,
                    kind: RhythmHitKind::SingleVoice(1),
                },
                RhythmHit {
                    step_offset: 7,
                    step_len: 1,
                    velocity_scale: 0.75,
                    kind: RhythmHitKind::SingleVoice(2),
                },
            ],
        ),
        PadRhythmPreset::LyricalSustained => (
            8,
            &[
                RhythmHit {
                    step_offset: 0,
                    step_len: 8,
                    velocity_scale: 0.92,
                    kind: RhythmHitKind::BassOnly,
                },
                RhythmHit {
                    step_offset: 1,
                    step_len: 7,
                    velocity_scale: 0.82,
                    kind: RhythmHitKind::UpperVoices,
                },
            ],
        ),
    };

    let total_ticks = duration.get();
    let cycle_ticks = base_step.saturating_mul(cycle_steps).max(1);
    let mut out = Vec::new();
    let mut cycle_start: u64 = 0;

    while cycle_start < total_ticks {
        for hit in hits {
            let rel_offset = cycle_start.saturating_add(hit.step_offset.saturating_mul(base_step));
            if rel_offset >= total_ticks {
                continue;
            }
            let remaining = total_ticks - rel_offset;
            let raw_len = hit.step_len.saturating_mul(base_step);
            let gate_len = if matches!(pattern, PadRhythmPreset::ElectronicFourOnFloor) {
                ((raw_len as f64) * 0.65).round().max(1.0) as u64
            } else if matches!(pattern, PadRhythmPreset::LyricalSustained) {
                raw_len
            } else {
                ((raw_len as f64) * 0.9).round().max(1.0) as u64
            };
            let note_dur = gate_len.min(remaining).max(1);
            let vel = scale_velocity(velocity, hit.velocity_scale);
            let abs_start = start_tick.get().saturating_add(rel_offset);

            match hit.kind {
                RhythmHitKind::FullChord => {
                    for &pitch in voicing {
                        out.push((abs_start, note_dur, pitch, vel));
                    }
                }
                RhythmHitKind::BassOnly => {
                    if let Some(&bass) = voicing.first() {
                        out.push((abs_start, note_dur, bass, vel));
                    }
                }
                RhythmHitKind::UpperVoices => {
                    if voicing.len() > 1 {
                        for &pitch in &voicing[1..] {
                            out.push((abs_start, note_dur, pitch, vel));
                        }
                    } else if let Some(&only) = voicing.first() {
                        out.push((abs_start, note_dur, only, vel));
                    }
                }
                RhythmHitKind::SingleVoice(idx) => {
                    let pitch = voicing[idx % voicing.len()];
                    out.push((abs_start, note_dur, pitch, vel));
                }
            }
        }
        cycle_start = cycle_start.saturating_add(cycle_ticks);
    }

    if out.is_empty() {
        return render_block_chord(voicing, start_tick, duration, velocity);
    }

    out
}
