use super::{
    DrawbarWheelMapping, PLANNER_DRAWBAR_COUNT, PLANNER_TONEWHEEL_COUNT,
    PlannerTonewheelTemperament, TonewheelSpec,
};

const FIRST_TONEWHEEL_MIDI_NOTE: i32 = 24;
const CONCERT_A_HZ: f64 = 440.0;
const MOTOR_BASE_HZ_OCTAVE0: f64 = 40.0;
const MAX_DRAWBAR_LEVEL: u8 = 8;

const HAMMOND_GEAR_RATIOS: [(u16, u16); 12] = [
    (85, 104),
    (71, 82),
    (67, 73),
    (105, 108),
    (103, 100),
    (84, 77),
    (74, 64),
    (98, 80),
    (96, 74),
    (88, 64),
    (67, 46),
    (108, 70),
];

const DRAWBAR_SEMITONE_OFFSETS: [i8; PLANNER_DRAWBAR_COUNT] = [-12, 7, 0, 12, 19, 24, 28, 31, 36];

const DRAWBAR_LEVEL_GAINS: [f32; 9] = [
    0.0,
    0.089_125_1,
    0.125_892_54,
    0.177_827_94,
    0.251_188_64,
    0.354_813_4,
    0.501_187_2,
    0.707_945_76,
    1.0,
];

pub fn compute_tonewheel_table(
    temperament: PlannerTonewheelTemperament,
) -> [TonewheelSpec; PLANNER_TONEWHEEL_COUNT] {
    std::array::from_fn(|index| {
        let wheel_index = u8::try_from(index).unwrap_or(0);
        let nominal_midi_note = u8::try_from(FIRST_TONEWHEEL_MIDI_NOTE)
            .unwrap_or(24)
            .saturating_add(wheel_index);
        let equal_hz = CONCERT_A_HZ * 2.0_f64.powf((f64::from(nominal_midi_note) - 69.0) / 12.0);

        let (frequency_hz, cents_offset_from_equal) = match temperament {
            PlannerTonewheelTemperament::ModernEqual => (equal_hz, 0.0),
            PlannerTonewheelTemperament::VintageGearRatio => {
                let octave = index / 12;
                let pitch_class = index % 12;
                let (driven_teeth, driver_teeth) = HAMMOND_GEAR_RATIOS[pitch_class];
                let octave_multiplier = f64::from(1_u32 << octave);
                let vintage_hz = MOTOR_BASE_HZ_OCTAVE0
                    * octave_multiplier
                    * (f64::from(driven_teeth) / f64::from(driver_teeth));
                let cents = 1200.0 * (vintage_hz / equal_hz).log2();
                (vintage_hz, cents)
            }
        };

        TonewheelSpec {
            wheel_index,
            nominal_midi_note,
            frequency_hz,
            cents_offset_from_equal,
        }
    })
}

pub fn map_key_drawbar_wheels(
    midi_note: u8,
    drawbars: [u8; PLANNER_DRAWBAR_COUNT],
) -> [DrawbarWheelMapping; PLANNER_DRAWBAR_COUNT] {
    let wheel_count = i32::try_from(PLANNER_TONEWHEEL_COUNT).unwrap_or(91);

    std::array::from_fn(|index| {
        let drawbar_index = u8::try_from(index).unwrap_or(0);
        let semitone_offset = DRAWBAR_SEMITONE_OFFSETS[index];
        let mut idx = i32::from(midi_note) - FIRST_TONEWHEEL_MIDI_NOTE + i32::from(semitone_offset);
        let mut folded_back = false;

        while idx < 0 {
            idx += 12;
            folded_back = true;
        }
        while idx >= wheel_count {
            idx -= 12;
            folded_back = true;
        }

        let wheel_index = u8::try_from(idx).unwrap_or(0);
        let clamped_level = drawbars[index].min(MAX_DRAWBAR_LEVEL);
        let harmonic_gain = DRAWBAR_LEVEL_GAINS[usize::from(clamped_level)];

        DrawbarWheelMapping {
            drawbar_index,
            semitone_offset,
            wheel_index,
            folded_back,
            harmonic_gain,
        }
    })
}
