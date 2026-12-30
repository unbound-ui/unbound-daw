use super::error::TuningError;
use super::model::{ReferencePitchPreset, TuningKeyboardMap, TuningScaleDefinition};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TuningKeyEntry {
    pub midi_key: u8,
    pub active: bool,
    pub freq_hz: f64,
    pub cents_from_c0: f64,
    pub deviation_from_12tet_cents: f64,
    pub scale_degree: u16,
    pub octave_index: i16,
}

impl TuningKeyEntry {
    const fn inactive(midi_key: u8) -> Self {
        Self {
            midi_key,
            active: false,
            freq_hz: 0.0,
            cents_from_c0: 0.0,
            deviation_from_12tet_cents: 0.0,
            scale_degree: 0,
            octave_index: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TuningTable128 {
    pub entries: [TuningKeyEntry; 128],
    pub reference_freq_hz: f64,
    pub period_cents: f64,
    pub max_abs_deviation_cents: f64,
}

impl TuningTable128 {
    pub fn compute(
        scale: &TuningScaleDefinition,
        keyboard_map: &TuningKeyboardMap,
        reference_pitch: ReferencePitchPreset,
    ) -> Result<Self, TuningError> {
        scale.validate()?;
        let scale_degrees = scale.degrees.len();
        keyboard_map.validate(scale_degrees)?;
        let reference_freq_hz = reference_pitch.freq_hz()?;

        let formal_degree = if keyboard_map.formal_octave_degree == 0 {
            scale_degrees
        } else {
            keyboard_map.formal_octave_degree
        };
        let period_cents = scale.degree_cents(formal_degree)?;

        let mut degree_cents_lut = Vec::with_capacity(scale_degrees + 1);
        for idx in 0..=scale_degrees {
            degree_cents_lut.push(scale.degree_cents(idx)?);
        }

        let Some(ref_step) =
            mapped_step(keyboard_map, keyboard_map.reference_midi_key, formal_degree)
        else {
            return Err(TuningError::ReferenceKeyUnmapped {
                reference_midi_key: keyboard_map.reference_midi_key,
            });
        };
        let (ref_q, ref_r) = split_step(ref_step, formal_degree);
        let ref_abs_cents = (ref_q as f64) * period_cents + degree_cents_lut[ref_r];

        let c0_freq_hz = reference_freq_hz * 2.0_f64.powf(-57.0 / 12.0);
        let mut entries = [TuningKeyEntry::inactive(0); 128];
        let mut max_abs_deviation_cents = 0.0_f64;

        for (idx, slot) in entries.iter_mut().enumerate() {
            let midi_key = idx as u8;
            let Some(step) = mapped_step(keyboard_map, midi_key, formal_degree) else {
                *slot = TuningKeyEntry::inactive(midi_key);
                continue;
            };

            let (octave_q, degree_r) = split_step(step, formal_degree);
            let abs_cents = (octave_q as f64) * period_cents + degree_cents_lut[degree_r];
            let cents_from_ref = abs_cents - ref_abs_cents;
            let freq_hz = reference_freq_hz * 2.0_f64.powf(cents_from_ref / 1200.0);
            let cents_from_c0 = 1200.0 * (freq_hz / c0_freq_hz).log2();
            let tet12_freq_hz =
                reference_freq_hz * 2.0_f64.powf((f64::from(midi_key) - 69.0) / 12.0);
            let deviation_from_12tet_cents = 1200.0 * (freq_hz / tet12_freq_hz).log2();

            let abs_dev = deviation_from_12tet_cents.abs();
            if abs_dev > max_abs_deviation_cents {
                max_abs_deviation_cents = abs_dev;
            }

            *slot = TuningKeyEntry {
                midi_key,
                active: true,
                freq_hz,
                cents_from_c0,
                deviation_from_12tet_cents,
                scale_degree: degree_r as u16,
                octave_index: octave_q.clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16,
            };
        }

        Ok(Self {
            entries,
            reference_freq_hz,
            period_cents,
            max_abs_deviation_cents,
        })
    }

    pub fn freq_hz(&self, midi_key: u8) -> f64 {
        self.entries
            .get(usize::from(midi_key))
            .map_or(0.0, |entry| entry.freq_hz)
    }

    pub fn deviation_cents(&self, midi_key: u8) -> f64 {
        self.entries
            .get(usize::from(midi_key))
            .map_or(0.0, |entry| entry.deviation_from_12tet_cents)
    }

    pub fn interval_cents(&self, key_a: u8, key_b: u8) -> f64 {
        let freq_a = self.freq_hz(key_a);
        let freq_b = self.freq_hz(key_b);
        if freq_a <= 0.0 || freq_b <= 0.0 {
            return 0.0;
        }
        1200.0 * (freq_b / freq_a).log2()
    }

    pub fn nearest_midi_key_for_freq(&self, freq_hz: f64) -> (u8, f64) {
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return (0, 0.0);
        }
        let mut best_key = 0_u8;
        let mut best_diff_cents = 0.0_f64;
        let mut best_abs_cents = f64::INFINITY;

        for entry in &self.entries {
            if !entry.active || entry.freq_hz <= 0.0 {
                continue;
            }
            let diff_cents = 1200.0 * (freq_hz / entry.freq_hz).log2();
            let abs_cents = diff_cents.abs();
            if abs_cents < best_abs_cents {
                best_abs_cents = abs_cents;
                best_key = entry.midi_key;
                best_diff_cents = diff_cents;
            }
        }

        if best_abs_cents.is_finite() {
            (best_key, best_diff_cents)
        } else {
            (0, 0.0)
        }
    }
}

fn mapped_step(
    keyboard_map: &TuningKeyboardMap,
    midi_key: u8,
    formal_degree: usize,
) -> Option<i64> {
    if midi_key < keyboard_map.first_midi_key || midi_key > keyboard_map.last_midi_key {
        return None;
    }
    let rel = i64::from(midi_key) - i64::from(keyboard_map.middle_midi_key);
    if keyboard_map.map_size == 0 {
        return Some(rel);
    }
    let map_size = keyboard_map.map_size as i64;
    let period_idx = rel.div_euclid(map_size);
    let pos = rel.rem_euclid(map_size) as usize;
    let degree = (*keyboard_map.key_to_degree.get(pos)?)?;
    Some(period_idx * (formal_degree as i64) + (degree as i64))
}

fn split_step(step: i64, formal_degree: usize) -> (i64, usize) {
    let n = formal_degree as i64;
    let q = step.div_euclid(n);
    let r = step.rem_euclid(n) as usize;
    (q, r)
}
