pub mod engine;
pub mod rotary_cabinet;
pub mod scanner_vibrato;
pub mod tonewheel_bank;
pub mod tube_preamp;

#[cfg(test)]
mod tests;

pub use engine::TonewheelRotaryDsp;

pub const ORGAN_DSP_TONEWHEEL_COUNT: usize = 91;
pub const ORGAN_DSP_KEY_COUNT: usize = 61;
pub const ORGAN_DSP_DRAWBAR_COUNT: usize = 9;
pub const ORGAN_DSP_MIDI_BASE: u8 = 36;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspTonewheelModel {
    Vintage1958B3,
    Clean1965A100,
    MellowC3,
    StudioModernEqual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspScannerMode {
    Off,
    Vibrato1,
    Vibrato2,
    Vibrato3,
    Chorus1,
    Chorus2,
    Chorus3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspRotarySpeed {
    BrakeStop,
    ChoraleSlow,
    TremoloFast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspRotaryCabinet {
    Classic122Wood,
    Studio147Bright,
    DirectLineBypass,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DspOrganRotaryParams {
    pub tonewheel_model: DspTonewheelModel,
    pub upper_drawbars: [u8; ORGAN_DSP_DRAWBAR_COUNT],
    pub percussion_enabled: bool,
    pub percussion_third: bool,
    pub percussion_fast: bool,
    pub percussion_soft: bool,
    pub scanner_mode: DspScannerMode,
    pub scanner_enabled: bool,
    pub key_click_level: f32,
    pub tonewheel_leakage: f32,
    pub tube_drive_db: f32,
    pub swell_pedal: f32,
    pub cabinet: DspRotaryCabinet,
    pub rotary_speed: DspRotarySpeed,
    pub horn_slow_rpm: f32,
    pub horn_fast_rpm: f32,
    pub drum_slow_rpm: f32,
    pub drum_fast_rpm: f32,
    pub horn_accel_sec: f32,
    pub horn_decel_sec: f32,
    pub drum_accel_sec: f32,
    pub drum_decel_sec: f32,
    pub crossover_hz: f32,
    pub mic_angle_deg: f32,
    pub mic_distance_m: f32,
    pub room_reflection: f32,
    pub wet_mix: f32,
    pub output_trim_db: f32,
}

impl Default for DspOrganRotaryParams {
    fn default() -> Self {
        Self {
            tonewheel_model: DspTonewheelModel::Vintage1958B3,
            upper_drawbars: [8, 8, 8, 0, 0, 0, 0, 0, 0],
            percussion_enabled: false,
            percussion_third: false,
            percussion_fast: true,
            percussion_soft: false,
            scanner_mode: DspScannerMode::Chorus3,
            scanner_enabled: false,
            key_click_level: 0.28,
            tonewheel_leakage: 0.08,
            tube_drive_db: 6.0,
            swell_pedal: 1.0,
            cabinet: DspRotaryCabinet::Classic122Wood,
            rotary_speed: DspRotarySpeed::ChoraleSlow,
            horn_slow_rpm: 40.0,
            horn_fast_rpm: 408.0,
            drum_slow_rpm: 36.0,
            drum_fast_rpm: 342.0,
            horn_accel_sec: 1.1,
            horn_decel_sec: 1.4,
            drum_accel_sec: 3.8,
            drum_decel_sec: 4.5,
            crossover_hz: 800.0,
            mic_angle_deg: 120.0,
            mic_distance_m: 0.45,
            room_reflection: 0.22,
            wet_mix: 1.0,
            output_trim_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrganRotaryMeterSnapshot {
    pub harmonic_bar_levels: [f32; ORGAN_DSP_DRAWBAR_COUNT],
    pub horn_angle_rad: f32,
    pub drum_angle_rad: f32,
    pub horn_rpm: f32,
    pub drum_rpm: f32,
    pub tube_saturation_ratio: f32,
    pub active_keys: u8,
    pub output_peak_l: f32,
    pub output_peak_r: f32,
}

impl Default for OrganRotaryMeterSnapshot {
    fn default() -> Self {
        Self {
            harmonic_bar_levels: [0.0; ORGAN_DSP_DRAWBAR_COUNT],
            horn_angle_rad: 0.0,
            drum_angle_rad: 0.0,
            horn_rpm: 0.0,
            drum_rpm: 0.0,
            tube_saturation_ratio: 0.0,
            active_keys: 0,
            output_peak_l: 0.0,
            output_peak_r: 0.0,
        }
    }
}

#[inline]
pub(crate) fn sanitize_f32_range(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

#[inline]
pub(crate) fn sanitize_sample_f64(value: f32) -> f64 {
    if value.is_finite() {
        crate::smoother::flush_denormal(f64::from(value).clamp(-16.0, 16.0))
    } else {
        0.0
    }
}

#[inline]
pub(crate) fn sanitize_output_f32(value: f64) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    let clean = crate::smoother::flush_denormal(value).clamp(-4.0, 4.0);
    let out = clean as f32;
    if !out.is_finite() || out.is_subnormal() || out.abs() < 1e-30 {
        0.0
    } else {
        out
    }
}

#[inline]
pub(crate) fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 1.0;
    }
    10.0_f64.powf(db.clamp(-96.0, 48.0) * 0.05)
}
