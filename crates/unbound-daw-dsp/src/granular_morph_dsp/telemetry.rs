pub const GRANMORPH_MAX_GRAINS: usize = 64;
pub const GRANMORPH_WAVETABLE_FRAMES: usize = 256;
pub const GRANMORPH_FRAME_SAMPLES: usize = 2048;
pub const GRANMORPH_FORMANT_BANDS: usize = 32;
pub const GRANMORPH_MACRO_COUNT: usize = 8;
pub const GRANMORPH_MOD_SLOTS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GrainTelemetryItem {
    pub active: bool,
    pub stealing: bool,
    pub wavetable_pos: f32,
    pub life_progress: f32,
    pub window_amp: f32,
    pub pitch_ratio: f32,
    pub pan: f32,
    pub reverse: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GranMorphTelemetrySnapshot {
    pub grains: [GrainTelemetryItem; GRANMORPH_MAX_GRAINS],
    pub current_frame_idx: f32,
    pub spectrum_bands: [f32; GRANMORPH_FORMANT_BANDS],
    pub active_grain_count: u8,
    pub norm_gain: f32,
    pub mod_slot_readings: [f32; GRANMORPH_MOD_SLOTS],
}

impl Default for GranMorphTelemetrySnapshot {
    fn default() -> Self {
        Self {
            grains: [GrainTelemetryItem::default(); GRANMORPH_MAX_GRAINS],
            current_frame_idx: 0.0,
            spectrum_bands: [0.0; GRANMORPH_FORMANT_BANDS],
            active_grain_count: 0,
            norm_gain: 1.0,
            mod_slot_readings: [0.0; GRANMORPH_MOD_SLOTS],
        }
    }
}
