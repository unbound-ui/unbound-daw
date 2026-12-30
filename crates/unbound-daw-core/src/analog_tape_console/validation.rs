use crate::model::Project;

use super::console_topology::{
    ConsoleDynamicsParams, ConsoleEqBandMode, ConsoleEqBandParams, ConsoleEqParams,
    ConsoleFilterParams, ConsoleStripParams, MAX_CONSOLE_COMP_ATTACK_MS,
    MAX_CONSOLE_COMP_MAKEUP_DB, MAX_CONSOLE_COMP_MIX, MAX_CONSOLE_COMP_RATIO,
    MAX_CONSOLE_COMP_RELEASE_MS, MAX_CONSOLE_COMP_THRESHOLD_DB, MAX_CONSOLE_CROSSTALK_ISOLATION_DB,
    MAX_CONSOLE_EQ_GAIN_DB, MAX_CONSOLE_EQ_HIGH_HZ, MAX_CONSOLE_EQ_HIGH_MID_HZ,
    MAX_CONSOLE_EQ_LOW_HZ, MAX_CONSOLE_EQ_LOW_MID_HZ, MAX_CONSOLE_EQ_Q, MAX_CONSOLE_HPF_HZ,
    MAX_CONSOLE_INPUT_GAIN_DB, MAX_CONSOLE_LPF_HZ, MAX_CONSOLE_OUTPUT_TRIM_DB,
    MAX_CONSOLE_SIDECHAIN_HPF_HZ, MAX_CONSOLE_TRANSFORMER_DRIVE, MIN_CONSOLE_COMP_ATTACK_MS,
    MIN_CONSOLE_COMP_MAKEUP_DB, MIN_CONSOLE_COMP_MIX, MIN_CONSOLE_COMP_RATIO,
    MIN_CONSOLE_COMP_RELEASE_MS, MIN_CONSOLE_COMP_THRESHOLD_DB, MIN_CONSOLE_CROSSTALK_ISOLATION_DB,
    MIN_CONSOLE_EQ_GAIN_DB, MIN_CONSOLE_EQ_HIGH_HZ, MIN_CONSOLE_EQ_HIGH_MID_HZ,
    MIN_CONSOLE_EQ_LOW_HZ, MIN_CONSOLE_EQ_LOW_MID_HZ, MIN_CONSOLE_EQ_Q, MIN_CONSOLE_HPF_HZ,
    MIN_CONSOLE_INPUT_GAIN_DB, MIN_CONSOLE_LPF_HZ, MIN_CONSOLE_OUTPUT_TRIM_DB,
    MIN_CONSOLE_SIDECHAIN_HPF_HZ, MIN_CONSOLE_TRANSFORMER_DRIVE,
};
use super::preset_bank::AnalogSuitePreset;
use super::state::{
    AnalogTapeConsoleError, ProjectAnalogTapeConsoleState, TrackAnalogSuiteSnapshot,
    TrackAnalogSuiteState,
};
use super::tape_formula::{
    MAX_TAPE_BIAS_TRIM, MAX_TAPE_DRY_WET, MAX_TAPE_FLUTTER_AMOUNT, MAX_TAPE_HEAD_BUMP_DB,
    MAX_TAPE_HISS_LEVEL_DB, MAX_TAPE_HUM_LEVEL_DB, MAX_TAPE_INPUT_DRIVE_DB,
    MAX_TAPE_OUTPUT_TRIM_DB, MAX_TAPE_SATURATION_AMOUNT, MAX_TAPE_WOW_AMOUNT, MIN_TAPE_BIAS_TRIM,
    MIN_TAPE_DRY_WET, MIN_TAPE_FLUTTER_AMOUNT, MIN_TAPE_HEAD_BUMP_DB, MIN_TAPE_HISS_LEVEL_DB,
    MIN_TAPE_HUM_LEVEL_DB, MIN_TAPE_INPUT_DRIVE_DB, MIN_TAPE_OUTPUT_TRIM_DB,
    MIN_TAPE_SATURATION_AMOUNT, MIN_TAPE_WOW_AMOUNT, TapeMachineParams,
};

pub fn validate_finite_in_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), AnalogTapeConsoleError> {
    if !value.is_finite() {
        return Err(AnalogTapeConsoleError::NonFiniteValue { field });
    }
    if value < min || value > max {
        return Err(AnalogTapeConsoleError::OutOfRange {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

pub fn validate_tape_params(params: &TapeMachineParams) -> Result<(), AnalogTapeConsoleError> {
    validate_finite_in_range(
        "tape.input_drive_db",
        params.input_drive_db,
        MIN_TAPE_INPUT_DRIVE_DB,
        MAX_TAPE_INPUT_DRIVE_DB,
    )?;
    validate_finite_in_range(
        "tape.output_trim_db",
        params.output_trim_db,
        MIN_TAPE_OUTPUT_TRIM_DB,
        MAX_TAPE_OUTPUT_TRIM_DB,
    )?;
    validate_finite_in_range(
        "tape.bias_trim",
        params.bias_trim,
        MIN_TAPE_BIAS_TRIM,
        MAX_TAPE_BIAS_TRIM,
    )?;
    validate_finite_in_range(
        "tape.saturation_amount",
        params.saturation_amount,
        MIN_TAPE_SATURATION_AMOUNT,
        MAX_TAPE_SATURATION_AMOUNT,
    )?;
    validate_finite_in_range(
        "tape.head_bump_db",
        params.head_bump_db,
        MIN_TAPE_HEAD_BUMP_DB,
        MAX_TAPE_HEAD_BUMP_DB,
    )?;
    validate_finite_in_range(
        "tape.wow_amount",
        params.wow_amount,
        MIN_TAPE_WOW_AMOUNT,
        MAX_TAPE_WOW_AMOUNT,
    )?;
    validate_finite_in_range(
        "tape.flutter_amount",
        params.flutter_amount,
        MIN_TAPE_FLUTTER_AMOUNT,
        MAX_TAPE_FLUTTER_AMOUNT,
    )?;
    validate_finite_in_range(
        "tape.hiss_level_db",
        params.hiss_level_db,
        MIN_TAPE_HISS_LEVEL_DB,
        MAX_TAPE_HISS_LEVEL_DB,
    )?;
    validate_finite_in_range(
        "tape.hum_level_db",
        params.hum_level_db,
        MIN_TAPE_HUM_LEVEL_DB,
        MAX_TAPE_HUM_LEVEL_DB,
    )?;
    validate_finite_in_range(
        "tape.dry_wet",
        params.dry_wet,
        MIN_TAPE_DRY_WET,
        MAX_TAPE_DRY_WET,
    )?;
    Ok(())
}

pub fn validate_console_filters(
    filters: &ConsoleFilterParams,
) -> Result<(), AnalogTapeConsoleError> {
    validate_finite_in_range(
        "console.filters.hpf_freq_hz",
        filters.hpf_freq_hz,
        MIN_CONSOLE_HPF_HZ,
        MAX_CONSOLE_HPF_HZ,
    )?;
    validate_finite_in_range(
        "console.filters.lpf_freq_hz",
        filters.lpf_freq_hz,
        MIN_CONSOLE_LPF_HZ,
        MAX_CONSOLE_LPF_HZ,
    )?;
    if filters.hpf_freq_hz >= filters.lpf_freq_hz {
        return Err(AnalogTapeConsoleError::InvertedFilterCutoff {
            hpf_hz: filters.hpf_freq_hz,
            lpf_hz: filters.lpf_freq_hz,
        });
    }
    Ok(())
}

fn validate_eq_band(
    freq_field: &'static str,
    gain_field: &'static str,
    q_field: &'static str,
    band: &ConsoleEqBandParams,
    min_hz: f64,
    max_hz: f64,
    bell_only_label: Option<&'static str>,
) -> Result<(), AnalogTapeConsoleError> {
    if let Some(band_name) = bell_only_label
        && band.mode != ConsoleEqBandMode::Bell
    {
        return Err(AnalogTapeConsoleError::InvalidMidBandMode { band: band_name });
    }
    validate_finite_in_range(freq_field, band.freq_hz, min_hz, max_hz)?;
    validate_finite_in_range(
        gain_field,
        band.gain_db,
        MIN_CONSOLE_EQ_GAIN_DB,
        MAX_CONSOLE_EQ_GAIN_DB,
    )?;
    validate_finite_in_range(q_field, band.q, MIN_CONSOLE_EQ_Q, MAX_CONSOLE_EQ_Q)?;
    Ok(())
}

pub fn validate_console_eq(eq: &ConsoleEqParams) -> Result<(), AnalogTapeConsoleError> {
    validate_eq_band(
        "console.eq.low.freq_hz",
        "console.eq.low.gain_db",
        "console.eq.low.q",
        &eq.low,
        MIN_CONSOLE_EQ_LOW_HZ,
        MAX_CONSOLE_EQ_LOW_HZ,
        None,
    )?;
    validate_eq_band(
        "console.eq.low_mid.freq_hz",
        "console.eq.low_mid.gain_db",
        "console.eq.low_mid.q",
        &eq.low_mid,
        MIN_CONSOLE_EQ_LOW_MID_HZ,
        MAX_CONSOLE_EQ_LOW_MID_HZ,
        Some("低中频"),
    )?;
    validate_eq_band(
        "console.eq.high_mid.freq_hz",
        "console.eq.high_mid.gain_db",
        "console.eq.high_mid.q",
        &eq.high_mid,
        MIN_CONSOLE_EQ_HIGH_MID_HZ,
        MAX_CONSOLE_EQ_HIGH_MID_HZ,
        Some("高中频"),
    )?;
    validate_eq_band(
        "console.eq.high.freq_hz",
        "console.eq.high.gain_db",
        "console.eq.high.q",
        &eq.high,
        MIN_CONSOLE_EQ_HIGH_HZ,
        MAX_CONSOLE_EQ_HIGH_HZ,
        None,
    )?;
    Ok(())
}

pub fn validate_console_dynamics(
    dynamics: &ConsoleDynamicsParams,
) -> Result<(), AnalogTapeConsoleError> {
    validate_finite_in_range(
        "console.dynamics.threshold_db",
        dynamics.threshold_db,
        MIN_CONSOLE_COMP_THRESHOLD_DB,
        MAX_CONSOLE_COMP_THRESHOLD_DB,
    )?;
    validate_finite_in_range(
        "console.dynamics.ratio",
        dynamics.ratio,
        MIN_CONSOLE_COMP_RATIO,
        MAX_CONSOLE_COMP_RATIO,
    )?;
    validate_finite_in_range(
        "console.dynamics.attack_ms",
        dynamics.attack_ms,
        MIN_CONSOLE_COMP_ATTACK_MS,
        MAX_CONSOLE_COMP_ATTACK_MS,
    )?;
    validate_finite_in_range(
        "console.dynamics.release_ms",
        dynamics.release_ms,
        MIN_CONSOLE_COMP_RELEASE_MS,
        MAX_CONSOLE_COMP_RELEASE_MS,
    )?;
    validate_finite_in_range(
        "console.dynamics.makeup_gain_db",
        dynamics.makeup_gain_db,
        MIN_CONSOLE_COMP_MAKEUP_DB,
        MAX_CONSOLE_COMP_MAKEUP_DB,
    )?;
    validate_finite_in_range(
        "console.dynamics.sidechain_hpf_hz",
        dynamics.sidechain_hpf_hz,
        MIN_CONSOLE_SIDECHAIN_HPF_HZ,
        MAX_CONSOLE_SIDECHAIN_HPF_HZ,
    )?;
    validate_finite_in_range(
        "console.dynamics.mix",
        dynamics.mix,
        MIN_CONSOLE_COMP_MIX,
        MAX_CONSOLE_COMP_MIX,
    )?;
    Ok(())
}

pub fn validate_console_params(params: &ConsoleStripParams) -> Result<(), AnalogTapeConsoleError> {
    validate_finite_in_range(
        "console.input_gain_db",
        params.input_gain_db,
        MIN_CONSOLE_INPUT_GAIN_DB,
        MAX_CONSOLE_INPUT_GAIN_DB,
    )?;
    validate_finite_in_range(
        "console.transformer_drive",
        params.transformer_drive,
        MIN_CONSOLE_TRANSFORMER_DRIVE,
        MAX_CONSOLE_TRANSFORMER_DRIVE,
    )?;
    validate_console_filters(&params.filters)?;
    validate_console_eq(&params.eq)?;
    validate_console_dynamics(&params.dynamics)?;
    validate_finite_in_range(
        "console.crosstalk_isolation_db",
        params.crosstalk_isolation_db,
        MIN_CONSOLE_CROSSTALK_ISOLATION_DB,
        MAX_CONSOLE_CROSSTALK_ISOLATION_DB,
    )?;
    validate_finite_in_range(
        "console.output_trim_db",
        params.output_trim_db,
        MIN_CONSOLE_OUTPUT_TRIM_DB,
        MAX_CONSOLE_OUTPUT_TRIM_DB,
    )?;
    Ok(())
}

pub fn validate_track_snapshot(
    snapshot: &TrackAnalogSuiteSnapshot,
) -> Result<(), AnalogTapeConsoleError> {
    validate_tape_params(&snapshot.tape)?;
    validate_console_params(&snapshot.console)?;
    Ok(())
}

pub fn validate_track_suite_state(
    state: &TrackAnalogSuiteState,
) -> Result<(), AnalogTapeConsoleError> {
    validate_track_snapshot(&state.slot_a)?;
    validate_track_snapshot(&state.slot_b)?;
    Ok(())
}

pub fn validate_project_analog_tape_console(
    project: &Project,
    state: &ProjectAnalogTapeConsoleState,
) -> Result<(), AnalogTapeConsoleError> {
    validate_track_suite_state(&state.master_suite)?;
    for (&track_id, track_state) in &state.tracks {
        if !project.tracks.contains_key(&track_id) {
            return Err(AnalogTapeConsoleError::UnknownTrack { track_id });
        }
        validate_track_suite_state(track_state)?;
    }
    Ok(())
}

pub fn validate_preset(preset: &AnalogSuitePreset) -> Result<(), AnalogTapeConsoleError> {
    if preset.id.trim().is_empty() {
        return Err(AnalogTapeConsoleError::EmptyPresetField { field: "id" });
    }
    if preset.name_zh.trim().is_empty() {
        return Err(AnalogTapeConsoleError::EmptyPresetField { field: "name_zh" });
    }
    if preset.description_zh.trim().is_empty() {
        return Err(AnalogTapeConsoleError::EmptyPresetField {
            field: "description_zh",
        });
    }
    validate_track_snapshot(&preset.snapshot)
}
