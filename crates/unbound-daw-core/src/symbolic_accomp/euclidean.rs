use crate::timebase::TimeSignature;

use super::types::{
    AccompRole, DrumVoice, SplitMix64, StyleTemplate, SymbolicAccompError, SymbolicMidiEvent,
    TrackEventStream,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrumLayerSpec {
    pub kick_pulses: usize,
    pub kick_rotation: usize,
    pub snare_pulses: usize,
    pub snare_rotation: usize,
    pub hat_pulses: usize,
    pub hat_rotation: usize,
    pub perc_pulses: usize,
    pub perc_rotation: usize,
    pub swing_percent: u8,
    pub ghost_probability_pct: u8,
    pub base_velocity: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedDrumTrack {
    pub stream: TrackEventStream,
    pub kick_onset_ticks: Vec<u64>,
}

pub fn bjorklund(
    pulses: usize,
    steps: usize,
    rotation: usize,
) -> Result<Vec<bool>, SymbolicAccompError> {
    if steps == 0 || pulses > steps {
        return Err(SymbolicAccompError::InvalidEuclideanParams { pulses, steps });
    }
    if pulses == 0 {
        return Ok(vec![false; steps]);
    }
    if pulses == steps {
        return Ok(vec![true; steps]);
    }

    let mut groups: Vec<Vec<bool>> = Vec::with_capacity(steps);
    for _ in 0..pulses {
        groups.push(vec![true]);
    }
    let mut remainder: Vec<Vec<bool>> = Vec::with_capacity(steps - pulses);
    for _ in 0..(steps - pulses) {
        remainder.push(vec![false]);
    }

    while remainder.len() > 1 {
        let pair_count = groups.len().min(remainder.len());
        let mut next_groups: Vec<Vec<bool>> = Vec::with_capacity(pair_count);
        for _ in 0..pair_count {
            let mut g = groups.remove(0);
            let mut r = remainder.remove(0);
            g.append(&mut r);
            next_groups.push(g);
        }
        let leftover = if !groups.is_empty() {
            groups
        } else {
            remainder
        };
        groups = next_groups;
        remainder = leftover;
    }

    let mut pattern: Vec<bool> = Vec::with_capacity(steps);
    for mut g in groups {
        pattern.append(&mut g);
    }
    for mut r in remainder {
        pattern.append(&mut r);
    }

    let rot = rotation % steps;
    if rot > 0 {
        pattern.rotate_right(rot);
    }
    Ok(pattern)
}

pub fn steps_per_bar_for_signature(ts: TimeSignature) -> usize {
    let beats = usize::from(ts.numerator());
    let denom = ts.beat_unit().denominator();
    match denom {
        8 => (beats * 2).max(4),
        _ => (beats * 4).max(4),
    }
}

pub fn preset_for_style(style: StyleTemplate, steps: usize) -> DrumLayerSpec {
    let scale_pulses = |base_on_16: usize| -> usize {
        let scaled = (base_on_16 * steps + 8) / 16;
        scaled.clamp(1, steps)
    };
    let backbeat_rot = (steps / 4).min(steps.saturating_sub(1));
    match style {
        StyleTemplate::Pop => DrumLayerSpec {
            kick_pulses: scale_pulses(4),
            kick_rotation: 0,
            snare_pulses: scale_pulses(2),
            snare_rotation: backbeat_rot,
            hat_pulses: scale_pulses(8),
            hat_rotation: 0,
            perc_pulses: scale_pulses(3),
            perc_rotation: 1,
            swing_percent: 4,
            ghost_probability_pct: 15,
            base_velocity: 96,
        },
        StyleTemplate::Rock => DrumLayerSpec {
            kick_pulses: scale_pulses(5),
            kick_rotation: 0,
            snare_pulses: scale_pulses(2),
            snare_rotation: backbeat_rot,
            hat_pulses: scale_pulses(8),
            hat_rotation: 0,
            perc_pulses: scale_pulses(2),
            perc_rotation: 0,
            swing_percent: 0,
            ghost_probability_pct: 18,
            base_velocity: 106,
        },
        StyleTemplate::Jazz => DrumLayerSpec {
            kick_pulses: scale_pulses(3),
            kick_rotation: 0,
            snare_pulses: scale_pulses(3),
            snare_rotation: backbeat_rot,
            hat_pulses: scale_pulses(6),
            hat_rotation: 0,
            perc_pulses: scale_pulses(5),
            perc_rotation: 2,
            swing_percent: 28,
            ghost_probability_pct: 35,
            base_velocity: 84,
        },
        StyleTemplate::LoFi => DrumLayerSpec {
            kick_pulses: scale_pulses(3),
            kick_rotation: 0,
            snare_pulses: scale_pulses(2),
            snare_rotation: backbeat_rot,
            hat_pulses: scale_pulses(7),
            hat_rotation: 1,
            perc_pulses: scale_pulses(3),
            perc_rotation: 3,
            swing_percent: 22,
            ghost_probability_pct: 25,
            base_velocity: 78,
        },
        StyleTemplate::Cinematic => DrumLayerSpec {
            kick_pulses: scale_pulses(3),
            kick_rotation: 0,
            snare_pulses: scale_pulses(2),
            snare_rotation: backbeat_rot,
            hat_pulses: scale_pulses(4),
            hat_rotation: 0,
            perc_pulses: scale_pulses(5),
            perc_rotation: 1,
            swing_percent: 0,
            ghost_probability_pct: 12,
            base_velocity: 92,
        },
        StyleTemplate::Edm => DrumLayerSpec {
            kick_pulses: scale_pulses(4),
            kick_rotation: 0,
            snare_pulses: scale_pulses(2),
            snare_rotation: backbeat_rot,
            hat_pulses: scale_pulses(12),
            hat_rotation: 2,
            perc_pulses: scale_pulses(4),
            perc_rotation: 1,
            swing_percent: 0,
            ghost_probability_pct: 10,
            base_velocity: 108,
        },
        StyleTemplate::Funk => DrumLayerSpec {
            kick_pulses: scale_pulses(5),
            kick_rotation: 0,
            snare_pulses: scale_pulses(2),
            snare_rotation: backbeat_rot,
            hat_pulses: scale_pulses(13),
            hat_rotation: 0,
            perc_pulses: scale_pulses(5),
            perc_rotation: 3,
            swing_percent: 16,
            ghost_probability_pct: 40,
            base_velocity: 98,
        },
        StyleTemplate::Trap => DrumLayerSpec {
            kick_pulses: scale_pulses(4),
            kick_rotation: 0,
            snare_pulses: scale_pulses(2),
            snare_rotation: (steps / 2).min(steps.saturating_sub(1)),
            hat_pulses: scale_pulses(14),
            hat_rotation: 0,
            perc_pulses: scale_pulses(3),
            perc_rotation: 2,
            swing_percent: 6,
            ghost_probability_pct: 20,
            base_velocity: 104,
        },
        StyleTemplate::OddMeter => DrumLayerSpec {
            kick_pulses: scale_pulses(5),
            kick_rotation: 0,
            snare_pulses: scale_pulses(3),
            snare_rotation: backbeat_rot,
            hat_pulses: scale_pulses(9),
            hat_rotation: 0,
            perc_pulses: scale_pulses(4),
            perc_rotation: 1,
            swing_percent: 8,
            ghost_probability_pct: 22,
            base_velocity: 94,
        },
    }
}

pub fn generate_drum_stream(
    time_signature: TimeSignature,
    style: StyleTemplate,
    bars: u16,
    seed: u64,
    enable_phrase_fills: bool,
    density_delta: i8,
) -> Result<GeneratedDrumTrack, SymbolicAccompError> {
    if bars == 0 {
        return Err(SymbolicAccompError::InvalidBarCount(0));
    }
    let ticks_per_bar = time_signature.ticks_per_bar();
    let steps = steps_per_bar_for_signature(time_signature);
    let step_ticks = (ticks_per_bar / (steps as u64)).max(1);
    let base_spec = preset_for_style(style, steps);

    let adjust = |p: usize| -> usize {
        let signed = (p as isize) + isize::from(density_delta);
        signed.clamp(1, steps as isize) as usize
    };

    let kick_pat = bjorklund(
        adjust(base_spec.kick_pulses),
        steps,
        base_spec.kick_rotation,
    )?;
    let snare_pat = bjorklund(
        base_spec.snare_pulses.clamp(1, steps),
        steps,
        base_spec.snare_rotation,
    )?;
    let hat_pat = bjorklund(adjust(base_spec.hat_pulses), steps, base_spec.hat_rotation)?;
    let perc_pat = bjorklund(
        adjust(base_spec.perc_pulses),
        steps,
        base_spec.perc_rotation,
    )?;

    let mut rng = SplitMix64::new(seed ^ 0xD00D_1234_5678_9ABC);
    let mut events: Vec<SymbolicMidiEvent> = Vec::new();
    let mut kick_onset_ticks: Vec<u64> = Vec::new();

    for bar_idx in 0..u64::from(bars) {
        let bar_start = bar_idx
            .checked_mul(ticks_per_bar)
            .ok_or(SymbolicAccompError::TickOverflow)?;
        let bar_end = bar_start
            .checked_add(ticks_per_bar)
            .ok_or(SymbolicAccompError::TickOverflow)?;
        let is_fill_bar = enable_phrase_fills && bars >= 4 && ((bar_idx + 1) % 4 == 0);
        let fill_start_step = steps.saturating_sub(4);

        for step_idx in 0..steps {
            let raw_offset = (step_idx as u64)
                .checked_mul(step_ticks)
                .ok_or(SymbolicAccompError::TickOverflow)?;
            let swing_shift = if step_idx % 2 == 1 && base_spec.swing_percent > 0 {
                (step_ticks * u64::from(base_spec.swing_percent)) / 100
            } else {
                0
            };
            let start_tick = bar_start
                .checked_add(raw_offset)
                .and_then(|t| t.checked_add(swing_shift))
                .ok_or(SymbolicAccompError::TickOverflow)?;
            if start_tick >= bar_end {
                continue;
            }
            let max_dur = bar_end - start_tick;
            let hit_dur = (step_ticks / 2).max(1).min(max_dur);

            if is_fill_bar && step_idx >= fill_start_step {
                let fill_step_offset = step_idx - fill_start_step;
                let fill_voice = match fill_step_offset % 3 {
                    0 => DrumVoice::Snare,
                    1 => DrumVoice::Percussion,
                    _ => DrumVoice::OpenHat,
                };
                let fill_vel = clamp_velocity(
                    i16::from(base_spec.base_velocity)
                        + (fill_step_offset as i16 * 5)
                        + rng.next_range_i16(-4, 4),
                );
                events.push(SymbolicMidiEvent {
                    start_tick,
                    duration_ticks: hit_dur,
                    pitch: fill_voice.gm_pitch(),
                    velocity: fill_vel,
                    role: AccompRole::Drums,
                });
                if fill_step_offset == 0 {
                    kick_onset_ticks.push(start_tick);
                    events.push(SymbolicMidiEvent {
                        start_tick,
                        duration_ticks: hit_dur,
                        pitch: DrumVoice::Kick.gm_pitch(),
                        velocity: clamp_velocity(i16::from(base_spec.base_velocity) + 6),
                        role: AccompRole::Drums,
                    });
                }
                continue;
            }

            let is_downbeat = step_idx == 0;
            if kick_pat[step_idx] || is_downbeat {
                let vel = clamp_velocity(
                    i16::from(base_spec.base_velocity)
                        + if is_downbeat { 10 } else { 0 }
                        + rng.next_range_i16(-6, 5),
                );
                kick_onset_ticks.push(start_tick);
                events.push(SymbolicMidiEvent {
                    start_tick,
                    duration_ticks: hit_dur,
                    pitch: DrumVoice::Kick.gm_pitch(),
                    velocity: vel,
                    role: AccompRole::Drums,
                });
            }

            if snare_pat[step_idx] {
                let snare_voice = if matches!(style, StyleTemplate::Edm | StyleTemplate::Trap) {
                    DrumVoice::Clap
                } else {
                    DrumVoice::Snare
                };
                let vel =
                    clamp_velocity(i16::from(base_spec.base_velocity) + rng.next_range_i16(-5, 6));
                events.push(SymbolicMidiEvent {
                    start_tick,
                    duration_ticks: hit_dur,
                    pitch: snare_voice.gm_pitch(),
                    velocity: vel,
                    role: AccompRole::Drums,
                });
            } else if base_spec.ghost_probability_pct > 0
                && !is_downbeat
                && (rng.next_u64() % 100) < u64::from(base_spec.ghost_probability_pct)
            {
                let ghost_vel = clamp_velocity(
                    (i16::from(base_spec.base_velocity) / 2) + rng.next_range_i16(-6, 6),
                );
                events.push(SymbolicMidiEvent {
                    start_tick,
                    duration_ticks: hit_dur,
                    pitch: DrumVoice::Snare.gm_pitch(),
                    velocity: ghost_vel,
                    role: AccompRole::Drums,
                });
            }

            if hat_pat[step_idx] {
                let open_hat = step_idx + 1 == steps || (step_idx > 0 && step_idx % 8 == 7);
                let hat_voice = if open_hat {
                    DrumVoice::OpenHat
                } else {
                    DrumVoice::ClosedHat
                };
                let vel = clamp_velocity(
                    i16::from(base_spec.base_velocity) - if step_idx % 2 == 1 { 18 } else { 8 }
                        + rng.next_range_i16(-5, 5),
                );
                let hat_dur = if open_hat {
                    step_ticks.min(max_dur)
                } else {
                    hit_dur
                };
                events.push(SymbolicMidiEvent {
                    start_tick,
                    duration_ticks: hat_dur,
                    pitch: hat_voice.gm_pitch(),
                    velocity: vel,
                    role: AccompRole::Drums,
                });
            }

            if perc_pat[step_idx] && !is_downbeat {
                let vel = clamp_velocity(
                    i16::from(base_spec.base_velocity) - 16 + rng.next_range_i16(-6, 6),
                );
                events.push(SymbolicMidiEvent {
                    start_tick,
                    duration_ticks: hit_dur,
                    pitch: DrumVoice::Percussion.gm_pitch(),
                    velocity: vel,
                    role: AccompRole::Drums,
                });
            }
        }
    }

    events.sort_by_key(|ev| (ev.start_tick, ev.pitch, ev.duration_ticks));
    kick_onset_ticks.sort_unstable();
    kick_onset_ticks.dedup();

    Ok(GeneratedDrumTrack {
        stream: TrackEventStream {
            role: AccompRole::Drums,
            track_label: "Drums".to_owned(),
            events,
        },
        kick_onset_ticks,
    })
}

fn clamp_velocity(raw: i16) -> u8 {
    raw.clamp(16, 127) as u8
}
