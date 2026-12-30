pub const STEM_SEP_PLAN_EXTRA_FIELD_KEY: &str = "stem_sep_plan_v1";
pub const STEM_SEP_PLAN_SCHEMA_VERSION: u16 = 1;
pub const MAX_BAND_RULES: usize = 16;
pub const MIN_BAND_HZ: f32 = 20.0;
pub const MAX_BAND_HZ: f32 = 24_000.0;
pub const MIN_MASK_EXPONENT: f32 = 0.5;
pub const MAX_MASK_EXPONENT: f32 = 6.0;
pub const MIN_RESIDUAL_FLOOR_DB: f32 = -96.0;
pub const MAX_RESIDUAL_FLOOR_DB: f32 = -6.0;
pub const MIN_MEDIAN_WINDOW: u8 = 3;
pub const MAX_MEDIAN_WINDOW: u8 = 31;
pub const ALLOWED_FFT_SIZES: [u16; 5] = [256, 512, 1024, 2048, 4096];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SeparationMode {
    HpssOnly,
    MidSideOnly,
    HpssAndMidSide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemLaneKind {
    HarmonicMid,
    HarmonicSide,
    PercussiveMid,
    PercussiveSide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MaskCurveKind {
    WienerPower,
    SoftRatio,
    BinaryClamp,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StemBandRule {
    pub rule_id: u32,
    pub low_hz: f32,
    pub high_hz: f32,
    pub harmonic_bias: f32,
    pub mid_side_balance: f32,
    pub mask_exponent: f32,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StemSepPlan {
    pub schema_version: u16,
    pub plan_id: u64,
    pub mode: SeparationMode,
    pub fft_size: u16,
    pub hop_size: u16,
    pub harmonic_median_frames: u8,
    pub percussive_median_bins: u8,
    pub mask_curve: MaskCurveKind,
    pub mask_exponent: f32,
    pub residual_floor_db: f32,
    pub band_rules: Vec<StemBandRule>,
}

pub fn default_stem_sep_plan(plan_id: u64) -> StemSepPlan {
    StemSepPlan {
        schema_version: STEM_SEP_PLAN_SCHEMA_VERSION,
        plan_id,
        mode: SeparationMode::HpssAndMidSide,
        fft_size: 2048,
        hop_size: 512,
        harmonic_median_frames: 17,
        percussive_median_bins: 17,
        mask_curve: MaskCurveKind::WienerPower,
        mask_exponent: 2.0,
        residual_floor_db: -60.0,
        band_rules: Vec::new(),
    }
}
