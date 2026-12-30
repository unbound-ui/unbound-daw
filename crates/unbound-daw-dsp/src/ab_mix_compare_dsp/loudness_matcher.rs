use unbound_daw_core::timebase::SampleRate;

use crate::ab_mix_compare_dsp::config::{
    AB_COMPARE_SLOT_COUNT, AbCompareDspError, MAX_LOUDNESS_TRIM_DB, MixCompareSlot,
};
use crate::smoother::ParamSmoother;
use crate::telemetry::KWeightingFilter;

const SHORT_TERM_SLOTS: usize = 30;
const SILENCE_GATE_LUFS: f64 = -60.0;
const SILENCE_FLOOR_LUFS: f64 = -120.0;
const TRIM_SMOOTH_TAU_MS: f64 = 50.0;

struct SlotLoudnessState {
    filter_l: KWeightingFilter,
    filter_r: KWeightingFilter,
    slot_energy: [f64; SHORT_TERM_SLOTS],
    slot_cursor: usize,
    filled_slots: usize,
    current_accum: f64,
    current_frames: usize,
    short_term_lufs: f64,
    trim_smoother: ParamSmoother,
    frozen_trim_db: f64,
}

impl SlotLoudnessState {
    fn new(sample_rate: SampleRate, sample_rate_hz: f64) -> Self {
        Self {
            filter_l: KWeightingFilter::new(sample_rate),
            filter_r: KWeightingFilter::new(sample_rate),
            slot_energy: [0.0; SHORT_TERM_SLOTS],
            slot_cursor: 0,
            filled_slots: 0,
            current_accum: 0.0,
            current_frames: 0,
            short_term_lufs: SILENCE_FLOOR_LUFS,
            trim_smoother: ParamSmoother::new(0.0, TRIM_SMOOTH_TAU_MS, sample_rate_hz),
            frozen_trim_db: 0.0,
        }
    }

    fn reset(&mut self, sample_rate: SampleRate) {
        self.filter_l = KWeightingFilter::new(sample_rate);
        self.filter_r = KWeightingFilter::new(sample_rate);
        self.slot_energy = [0.0; SHORT_TERM_SLOTS];
        self.slot_cursor = 0;
        self.filled_slots = 0;
        self.current_accum = 0.0;
        self.current_frames = 0;
        self.short_term_lufs = SILENCE_FLOOR_LUFS;
        self.trim_smoother.reset(0.0);
        self.frozen_trim_db = 0.0;
    }

    fn push_sample(&mut self, left: f64, right: f64, frames_per_slot: usize) {
        let kl = self.filter_l.process(left);
        let kr = self.filter_r.process(right);
        self.current_accum += kl * kl + kr * kr;
        self.current_frames += 1;

        if self.current_frames >= frames_per_slot {
            let mean_sq = self.current_accum / (self.current_frames as f64);
            self.slot_energy[self.slot_cursor] = mean_sq;
            self.slot_cursor = (self.slot_cursor + 1) % SHORT_TERM_SLOTS;
            if self.filled_slots < SHORT_TERM_SLOTS {
                self.filled_slots += 1;
            }
            self.current_accum = 0.0;
            self.current_frames = 0;

            let mut sum = 0.0;
            for &energy in self.slot_energy.iter().take(self.filled_slots) {
                sum += energy;
            }
            let avg = sum / (self.filled_slots.max(1) as f64);
            if avg > 1e-12 {
                self.short_term_lufs = -0.691 + 10.0 * avg.log10();
            } else {
                self.short_term_lufs = SILENCE_FLOOR_LUFS;
            }
        }
    }
}

pub struct ShortTermLoudnessMatcher {
    sample_rate: SampleRate,
    frames_per_slot: usize,
    slots: [SlotLoudnessState; AB_COMPARE_SLOT_COUNT],
}

impl ShortTermLoudnessMatcher {
    pub fn new(sample_rate_hz: f64) -> Result<Self, AbCompareDspError> {
        let sr_u32 = sample_rate_hz.round() as u32;
        let sample_rate = SampleRate::new(sr_u32)
            .map_err(|_| AbCompareDspError::InvalidSampleRate(sample_rate_hz))?;
        let frames_per_slot = ((sample_rate_hz * 0.1).round() as usize).max(1);
        Ok(Self {
            sample_rate,
            frames_per_slot,
            slots: [
                SlotLoudnessState::new(sample_rate, sample_rate_hz),
                SlotLoudnessState::new(sample_rate, sample_rate_hz),
                SlotLoudnessState::new(sample_rate, sample_rate_hz),
            ],
        })
    }

    pub fn reset(&mut self) {
        let sr = self.sample_rate;
        for slot in &mut self.slots {
            slot.reset(sr);
        }
    }

    pub fn push_stereo_frame(&mut self, slot: usize, left: f64, right: f64) {
        if let Some(st) = self.slots.get_mut(slot) {
            st.push_sample(left, right, self.frames_per_slot);
        }
    }

    pub fn update_trim_targets(
        &mut self,
        enabled: bool,
        freeze: bool,
        reference_slot: MixCompareSlot,
        manual_trim_db: [f64; AB_COMPARE_SLOT_COUNT],
    ) {
        let ref_idx = reference_slot.index();
        let ref_lufs = self.slots[ref_idx].short_term_lufs;

        for (idx, slot) in self.slots.iter_mut().enumerate() {
            let auto_trim = if !enabled {
                0.0
            } else if freeze {
                slot.frozen_trim_db
            } else if idx == ref_idx
                || ref_lufs <= SILENCE_GATE_LUFS
                || slot.short_term_lufs <= SILENCE_GATE_LUFS
            {
                0.0
            } else {
                let delta = (ref_lufs - slot.short_term_lufs)
                    .clamp(-MAX_LOUDNESS_TRIM_DB, MAX_LOUDNESS_TRIM_DB);
                slot.frozen_trim_db = delta;
                delta
            };
            let total_db = (auto_trim + manual_trim_db[idx])
                .clamp(-MAX_LOUDNESS_TRIM_DB, MAX_LOUDNESS_TRIM_DB);
            slot.trim_smoother.set_target(total_db);
        }
    }

    pub fn next_slot_gain_linear(&mut self, slot: usize) -> f64 {
        let db = self.slots[slot].trim_smoother.next();
        10.0_f64.powf(db * 0.05)
    }

    #[must_use]
    pub fn short_term_lufs(&self) -> [f32; AB_COMPARE_SLOT_COUNT] {
        [
            self.slots[0].short_term_lufs as f32,
            self.slots[1].short_term_lufs as f32,
            self.slots[2].short_term_lufs as f32,
        ]
    }

    #[must_use]
    pub fn applied_trim_db(&self) -> [f32; AB_COMPARE_SLOT_COUNT] {
        [
            self.slots[0].trim_smoother.current() as f32,
            self.slots[1].trim_smoother.current() as f32,
            self.slots[2].trim_smoother.current() as f32,
        ]
    }
}
