pub mod commands;
pub mod console_topology;
pub mod preset_bank;
pub mod state;
pub mod tape_formula;
pub mod validation;

#[cfg(test)]
mod tests;

pub use commands::{
    AnalogTapeConsoleCommand, AnalogTapeConsoleHistory, AnalogTapeConsoleUndoRecord,
    DEFAULT_ANALOG_HISTORY_LIMIT, SuiteTarget, apply_analog_tape_console_command,
    redo_analog_tape_console_record, undo_analog_tape_console_record,
};
pub use console_topology::{
    CONSOLE_PARAMETER_COPY, ConsoleCompMode, ConsoleDynamicsParams, ConsoleEqBandMode,
    ConsoleEqBandParams, ConsoleEqParams, ConsoleEqTopology, ConsoleFilterParams,
    ConsoleSignalOrder, ConsoleStripParams, ConsoleTopologyKind, ConsoleTopologyProfile,
    MAX_CONSOLE_COMP_ATTACK_MS, MAX_CONSOLE_COMP_MAKEUP_DB, MAX_CONSOLE_COMP_MIX,
    MAX_CONSOLE_COMP_RATIO, MAX_CONSOLE_COMP_RELEASE_MS, MAX_CONSOLE_COMP_THRESHOLD_DB,
    MAX_CONSOLE_CROSSTALK_ISOLATION_DB, MAX_CONSOLE_EQ_GAIN_DB, MAX_CONSOLE_EQ_HIGH_HZ,
    MAX_CONSOLE_EQ_HIGH_MID_HZ, MAX_CONSOLE_EQ_LOW_HZ, MAX_CONSOLE_EQ_LOW_MID_HZ, MAX_CONSOLE_EQ_Q,
    MAX_CONSOLE_HPF_HZ, MAX_CONSOLE_INPUT_GAIN_DB, MAX_CONSOLE_LPF_HZ, MAX_CONSOLE_OUTPUT_TRIM_DB,
    MAX_CONSOLE_SIDECHAIN_HPF_HZ, MAX_CONSOLE_TRANSFORMER_DRIVE, MIN_CONSOLE_COMP_ATTACK_MS,
    MIN_CONSOLE_COMP_MAKEUP_DB, MIN_CONSOLE_COMP_MIX, MIN_CONSOLE_COMP_RATIO,
    MIN_CONSOLE_COMP_RELEASE_MS, MIN_CONSOLE_COMP_THRESHOLD_DB, MIN_CONSOLE_CROSSTALK_ISOLATION_DB,
    MIN_CONSOLE_EQ_GAIN_DB, MIN_CONSOLE_EQ_HIGH_HZ, MIN_CONSOLE_EQ_HIGH_MID_HZ,
    MIN_CONSOLE_EQ_LOW_HZ, MIN_CONSOLE_EQ_LOW_MID_HZ, MIN_CONSOLE_EQ_Q, MIN_CONSOLE_HPF_HZ,
    MIN_CONSOLE_INPUT_GAIN_DB, MIN_CONSOLE_LPF_HZ, MIN_CONSOLE_OUTPUT_TRIM_DB,
    MIN_CONSOLE_SIDECHAIN_HPF_HZ, MIN_CONSOLE_TRANSFORMER_DRIVE,
};
pub use preset_bank::{
    AnalogPresetCategory, AnalogSuitePreset, BUILTIN_PRESET_COUNT, builtin_presets,
    find_builtin_preset, presets_by_category,
};
pub use state::{
    ANALOG_TAPE_CONSOLE_EXTENSION_KEY, AnalogTapeConsoleError, CompareSlot,
    ProjectAnalogTapeConsoleState, SuiteRoutingOrder, TrackAnalogSuiteSnapshot,
    TrackAnalogSuiteState, load_project_analog_tape_console, store_project_analog_tape_console,
};
pub use tape_formula::{
    HumFrequencyHz, MAX_TAPE_BIAS_TRIM, MAX_TAPE_DRY_WET, MAX_TAPE_FLUTTER_AMOUNT,
    MAX_TAPE_HEAD_BUMP_DB, MAX_TAPE_HISS_LEVEL_DB, MAX_TAPE_HUM_LEVEL_DB, MAX_TAPE_INPUT_DRIVE_DB,
    MAX_TAPE_OUTPUT_TRIM_DB, MAX_TAPE_SATURATION_AMOUNT, MAX_TAPE_WOW_AMOUNT, MIN_TAPE_BIAS_TRIM,
    MIN_TAPE_DRY_WET, MIN_TAPE_FLUTTER_AMOUNT, MIN_TAPE_HEAD_BUMP_DB, MIN_TAPE_HISS_LEVEL_DB,
    MIN_TAPE_HUM_LEVEL_DB, MIN_TAPE_INPUT_DRIVE_DB, MIN_TAPE_OUTPUT_TRIM_DB,
    MIN_TAPE_SATURATION_AMOUNT, MIN_TAPE_WOW_AMOUNT, ParameterCopySpec, TAPE_PARAMETER_COPY,
    TapeCalibrationLevel, TapeEqStandard, TapeFormulaKind, TapeFormulaProfile, TapeMachineParams,
    TapeSpeedIps,
};
pub use validation::{
    validate_console_dynamics, validate_console_eq, validate_console_filters,
    validate_console_params, validate_finite_in_range, validate_preset,
    validate_project_analog_tape_console, validate_tape_params, validate_track_snapshot,
    validate_track_suite_state,
};
