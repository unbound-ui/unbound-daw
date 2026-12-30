use super::DemoProjectId;

pub const STEPS_PER_BAR: usize = 16;
pub const STEPS_PER_PATTERN: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepTrigger {
    pub active: bool,
    pub freq_hz: f32,
    pub velocity: f32,
}

const INACTIVE: StepTrigger = StepTrigger {
    active: false,
    freq_hz: 0.0,
    velocity: 0.0,
};

fn midi_to_hz(midi: u8) -> f32 {
    let semitones = f32::from(midi) - 69.0;
    440.0 * (semitones / 12.0).exp2()
}

pub fn step_index_for_frame(frame: u64, sample_rate_hz: u32, bpm_milli: u32) -> u64 {
    let numerator = (frame as u128)
        .saturating_mul(bpm_milli as u128)
        .saturating_mul(4);
    let denominator = (sample_rate_hz as u128).saturating_mul(60_000).max(1);
    (numerator / denominator) as u64
}

pub fn trigger_for_step(
    demo_id: DemoProjectId,
    track_index: usize,
    global_step: u64,
) -> StepTrigger {
    let step = (global_step as usize) % STEPS_PER_PATTERN;
    match demo_id {
        DemoProjectId::SynthwaveCityNight => synthwave_trigger(track_index, step),
        DemoProjectId::LoFiStudyGroove => lofi_trigger(track_index, step),
        DemoProjectId::AcousticPopSketch => pop_trigger(track_index, step),
    }
}

fn synthwave_trigger(track_index: usize, step: usize) -> StepTrigger {
    match track_index {
        0 => {
            if step.is_multiple_of(4) {
                StepTrigger {
                    active: true,
                    freq_hz: 132.0,
                    velocity: 1.0,
                }
            } else {
                INACTIVE
            }
        }
        1 => {
            if step % 8 == 4 {
                StepTrigger {
                    active: true,
                    freq_hz: 192.0,
                    velocity: 0.92,
                }
            } else {
                INACTIVE
            }
        }
        2 => {
            if step.is_multiple_of(2) {
                let vel = if step % 4 == 2 { 0.85 } else { 0.45 };
                StepTrigger {
                    active: true,
                    freq_hz: 8_200.0,
                    velocity: vel,
                }
            } else {
                INACTIVE
            }
        }
        3 => {
            const BASS_NOTES: [u8; 4] = [33, 29, 36, 31];
            let bar_root = BASS_NOTES[(step / 8) % BASS_NOTES.len()];
            let octave_shift = if step % 2 == 1 { 12 } else { 0 };
            StepTrigger {
                active: true,
                freq_hz: midi_to_hz(bar_root + octave_shift),
                velocity: if step.is_multiple_of(2) { 0.95 } else { 0.72 },
            }
        }
        4 => {
            if step.is_multiple_of(8) {
                const PAD_ROOTS: [u8; 4] = [57, 53, 60, 55];
                StepTrigger {
                    active: true,
                    freq_hz: midi_to_hz(PAD_ROOTS[(step / 8) % PAD_ROOTS.len()]),
                    velocity: 0.85,
                }
            } else {
                INACTIVE
            }
        }
        5 => {
            const ARP_NOTES: [u8; 16] = [
                69, 72, 76, 81, 76, 72, 69, 76, 65, 69, 72, 77, 72, 69, 67, 74,
            ];
            let note = ARP_NOTES[step % ARP_NOTES.len()];
            StepTrigger {
                active: true,
                freq_hz: midi_to_hz(note),
                velocity: 0.65,
            }
        }
        6 => {
            if step.is_multiple_of(8) || step % 8 == 5 {
                const SHIMMER_NOTES: [u8; 4] = [81, 77, 84, 79];
                StepTrigger {
                    active: true,
                    freq_hz: midi_to_hz(SHIMMER_NOTES[(step / 8) % SHIMMER_NOTES.len()]),
                    velocity: 0.55,
                }
            } else {
                INACTIVE
            }
        }
        _ => INACTIVE,
    }
}

fn lofi_trigger(track_index: usize, step: usize) -> StepTrigger {
    match track_index {
        0 => {
            if matches!(step, 0 | 7 | 10 | 16 | 23 | 26) {
                StepTrigger {
                    active: true,
                    freq_hz: 108.0,
                    velocity: if step.is_multiple_of(16) { 0.95 } else { 0.72 },
                }
            } else {
                INACTIVE
            }
        }
        1 => {
            if matches!(step, 4 | 12 | 20 | 28) {
                StepTrigger {
                    active: true,
                    freq_hz: 310.0,
                    velocity: 0.82,
                }
            } else {
                INACTIVE
            }
        }
        2 => {
            if step.is_multiple_of(8) {
                const EP_ROOTS: [u8; 4] = [62, 67, 60, 57];
                StepTrigger {
                    active: true,
                    freq_hz: midi_to_hz(EP_ROOTS[(step / 8) % EP_ROOTS.len()]),
                    velocity: 0.88,
                }
            } else {
                INACTIVE
            }
        }
        3 => {
            if step.is_multiple_of(4) {
                const SUB_NOTES: [u8; 8] = [38, 38, 43, 41, 36, 36, 33, 40];
                StepTrigger {
                    active: true,
                    freq_hz: midi_to_hz(SUB_NOTES[(step / 4) % SUB_NOTES.len()]),
                    velocity: 0.90,
                }
            } else {
                INACTIVE
            }
        }
        4 => {
            if step == 0 || step == 16 {
                StepTrigger {
                    active: true,
                    freq_hz: 1_200.0,
                    velocity: 0.55,
                }
            } else {
                INACTIVE
            }
        }
        5 => {
            const MELODY: [Option<u8>; 16] = [
                Some(74),
                None,
                Some(76),
                None,
                Some(79),
                None,
                Some(76),
                Some(74),
                Some(72),
                None,
                None,
                Some(74),
                Some(71),
                None,
                Some(69),
                None,
            ];
            match MELODY[step % MELODY.len()] {
                Some(midi) => StepTrigger {
                    active: true,
                    freq_hz: midi_to_hz(midi),
                    velocity: 0.72,
                },
                None => INACTIVE,
            }
        }
        _ => INACTIVE,
    }
}

fn pop_trigger(track_index: usize, step: usize) -> StepTrigger {
    match track_index {
        0 => {
            if step.is_multiple_of(4) {
                StepTrigger {
                    active: true,
                    freq_hz: 126.0,
                    velocity: 0.96,
                }
            } else {
                INACTIVE
            }
        }
        1 => {
            if step % 8 == 4 {
                StepTrigger {
                    active: true,
                    freq_hz: 215.0,
                    velocity: 0.88,
                }
            } else {
                INACTIVE
            }
        }
        2 => {
            const PLUCK_NOTES: [u8; 16] = [
                60, 64, 67, 72, 67, 64, 67, 71, 69, 64, 60, 69, 65, 69, 72, 67,
            ];
            StepTrigger {
                active: true,
                freq_hz: midi_to_hz(PLUCK_NOTES[step % PLUCK_NOTES.len()]),
                velocity: 0.72,
            }
        }
        3 => {
            if step.is_multiple_of(2) {
                const POP_BASS: [u8; 4] = [36, 43, 45, 41];
                StepTrigger {
                    active: true,
                    freq_hz: midi_to_hz(POP_BASS[(step / 8) % POP_BASS.len()]),
                    velocity: if step.is_multiple_of(4) { 0.95 } else { 0.68 },
                }
            } else {
                INACTIVE
            }
        }
        4 => {
            const LEAD: [Option<u8>; 16] = [
                Some(72),
                None,
                Some(74),
                Some(76),
                None,
                Some(79),
                None,
                Some(76),
                Some(74),
                None,
                Some(72),
                None,
                Some(69),
                Some(71),
                Some(72),
                None,
            ];
            match LEAD[step % LEAD.len()] {
                Some(midi) => StepTrigger {
                    active: true,
                    freq_hz: midi_to_hz(midi),
                    velocity: 0.78,
                },
                None => INACTIVE,
            }
        }
        5 => {
            if step == 12 || step == 28 {
                StepTrigger {
                    active: true,
                    freq_hz: 600.0,
                    velocity: 0.62,
                }
            } else {
                INACTIVE
            }
        }
        _ => INACTIVE,
    }
}
