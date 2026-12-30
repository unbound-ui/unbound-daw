mod engine;
mod pickup_stage;
mod preamp_tremolo;
mod tine_voice;

#[cfg(test)]
mod tests;

pub use engine::ElectricPianoDspEngine;

pub const EPNO_DSP_MAX_VOICES: usize = 32;
pub const EPNO_DSP_HARMONIC_BINS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspEpnoModel {
    Stage1973Tine,
    MarkI1978Bark,
    Reed200AClassic,
    ClavinetD6Funk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspPickupSwitch {
    FullPass,
    LowCut,
    MidScoop,
    BrightBoost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspTremoloMode {
    Off,
    MonoBiasTremolo,
    StereoAutoPan,
    HarmonicTremolo,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElectricPianoRtParams {
    pub model: DspEpnoModel,
    pub horizontal_offset: f32,
    pub vertical_distance: f32,
    pub pickup_bias: f32,
    pub switch_mode: DspPickupSwitch,
    pub hammer_hardness: f32,
    pub bell_mix: f32,
    pub damper_noise_level: f32,
    pub mechanical_click: f32,
    pub velocity_curve: f32,
    pub key_release_decay_ms: f32,
    pub drive_db: f32,
    pub bass_db: f32,
    pub treble_db: f32,
    pub tremolo_mode: DspTremoloMode,
    pub tremolo_rate_hz: f32,
    pub tremolo_depth: f32,
    pub stereo_spread: f32,
    pub decay_scale: f32,
    pub stereo_width: f32,
    pub tuning_cents: f32,
    pub output_trim_db: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ElectricPianoMeterSnapshot {
    pub tine_displacement: f32,
    pub harmonic_levels: [f32; EPNO_DSP_HARMONIC_BINS],
    pub tremolo_phase_rad: f32,
    pub active_voices: u8,
    pub bark_intensity: f32,
    pub output_peak_l: f32,
    pub output_peak_r: f32,
}

impl Default for ElectricPianoRtParams {
    fn default() -> Self {
        Self {
            model: DspEpnoModel::Stage1973Tine,
            horizontal_offset: 0.0,
            vertical_distance: 0.35,
            pickup_bias: 0.0,
            switch_mode: DspPickupSwitch::FullPass,
            hammer_hardness: 0.45,
            bell_mix: 0.35,
            damper_noise_level: 0.25,
            mechanical_click: 0.2,
            velocity_curve: 0.0,
            key_release_decay_ms: 85.0,
            drive_db: 3.0,
            bass_db: 0.0,
            treble_db: 0.0,
            tremolo_mode: DspTremoloMode::Off,
            tremolo_rate_hz: 4.2,
            tremolo_depth: 0.35,
            stereo_spread: 0.45,
            decay_scale: 1.0,
            stereo_width: 1.0,
            tuning_cents: 0.0,
            output_trim_db: 0.0,
        }
    }
}

fn sanitize_f32(value: f32, default: f32, min: f32, max: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        default
    }
}

pub(crate) fn sanitize_params(params: ElectricPianoRtParams) -> ElectricPianoRtParams {
    let d = ElectricPianoRtParams::default();
    ElectricPianoRtParams {
        model: params.model,
        horizontal_offset: sanitize_f32(params.horizontal_offset, d.horizontal_offset, -1.0, 1.0),
        vertical_distance: sanitize_f32(params.vertical_distance, d.vertical_distance, 0.1, 1.0),
        pickup_bias: sanitize_f32(params.pickup_bias, d.pickup_bias, -0.5, 0.5),
        switch_mode: params.switch_mode,
        hammer_hardness: sanitize_f32(params.hammer_hardness, d.hammer_hardness, 0.0, 1.0),
        bell_mix: sanitize_f32(params.bell_mix, d.bell_mix, 0.0, 1.0),
        damper_noise_level: sanitize_f32(params.damper_noise_level, d.damper_noise_level, 0.0, 1.0),
        mechanical_click: sanitize_f32(params.mechanical_click, d.mechanical_click, 0.0, 1.0),
        velocity_curve: sanitize_f32(params.velocity_curve, d.velocity_curve, -1.0, 1.0),
        key_release_decay_ms: sanitize_f32(
            params.key_release_decay_ms,
            d.key_release_decay_ms,
            20.0,
            450.0,
        ),
        drive_db: sanitize_f32(params.drive_db, d.drive_db, 0.0, 24.0),
        bass_db: sanitize_f32(params.bass_db, d.bass_db, -12.0, 12.0),
        treble_db: sanitize_f32(params.treble_db, d.treble_db, -12.0, 12.0),
        tremolo_mode: params.tremolo_mode,
        tremolo_rate_hz: sanitize_f32(params.tremolo_rate_hz, d.tremolo_rate_hz, 0.5, 14.0),
        tremolo_depth: sanitize_f32(params.tremolo_depth, d.tremolo_depth, 0.0, 1.0),
        stereo_spread: sanitize_f32(params.stereo_spread, d.stereo_spread, 0.0, 1.0),
        decay_scale: sanitize_f32(params.decay_scale, d.decay_scale, 0.3, 2.5),
        stereo_width: sanitize_f32(params.stereo_width, d.stereo_width, 0.0, 1.0),
        tuning_cents: sanitize_f32(params.tuning_cents, d.tuning_cents, -50.0, 50.0),
        output_trim_db: sanitize_f32(params.output_trim_db, d.output_trim_db, -24.0, 12.0),
    }
}
