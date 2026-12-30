use std::f64::consts::FRAC_PI_2;

use crate::ab_mix_compare_dsp::config::{MixAuditionMode, MixCompareSlot};

pub struct EqualPowerAbcSwitcher {
    active_mode: MixAuditionMode,
    from_mode: MixAuditionMode,
    fade_total_frames: usize,
    fade_elapsed: usize,
    fading: bool,
}

impl EqualPowerAbcSwitcher {
    #[must_use]
    pub fn new(sample_rate_hz: f64, crossfade_ms: f64) -> Self {
        let fade_total_frames = ((sample_rate_hz * crossfade_ms * 0.001).round() as usize).max(1);
        Self {
            active_mode: MixAuditionMode::Slot(MixCompareSlot::SlotA),
            from_mode: MixAuditionMode::Slot(MixCompareSlot::SlotA),
            fade_total_frames,
            fade_elapsed: fade_total_frames,
            fading: false,
        }
    }

    pub fn update_crossfade_duration(&mut self, sample_rate_hz: f64, crossfade_ms: f64) {
        self.fade_total_frames = ((sample_rate_hz * crossfade_ms * 0.001).round() as usize).max(1);
    }

    pub fn reset(&mut self) {
        self.from_mode = self.active_mode;
        self.fade_elapsed = self.fade_total_frames;
        self.fading = false;
    }

    pub fn select_mode(&mut self, next: MixAuditionMode) {
        if next == self.active_mode {
            return;
        }
        self.from_mode = self.active_mode;
        self.active_mode = next;
        self.fade_elapsed = 0;
        self.fading = true;
    }

    #[must_use]
    pub const fn active_mode(&self) -> MixAuditionMode {
        self.active_mode
    }

    #[must_use]
    pub const fn is_fading(&self) -> bool {
        self.fading
    }

    pub fn mix_sample(&mut self, slot_samples: [(f64, f64); 3]) -> (f64, f64) {
        let dst = eval_mode(self.active_mode, slot_samples);
        if !self.fading {
            return dst;
        }
        let src = eval_mode(self.from_mode, slot_samples);
        let u = (self.fade_elapsed as f64) / (self.fade_total_frames as f64);
        let angle = u.clamp(0.0, 1.0) * FRAC_PI_2;
        let g_out = angle.cos();
        let g_in = angle.sin();

        self.fade_elapsed += 1;
        if self.fade_elapsed >= self.fade_total_frames {
            self.fading = false;
            self.from_mode = self.active_mode;
        }

        (g_out * src.0 + g_in * dst.0, g_out * src.1 + g_in * dst.1)
    }
}

fn eval_mode(mode: MixAuditionMode, slots: [(f64, f64); 3]) -> (f64, f64) {
    match mode {
        MixAuditionMode::Slot(slot) => slots[slot.index()],
        MixAuditionMode::DeltaAB => (slots[0].0 - slots[1].0, slots[0].1 - slots[1].1),
        MixAuditionMode::DeltaAC => (slots[0].0 - slots[2].0, slots[0].1 - slots[2].1),
    }
}
