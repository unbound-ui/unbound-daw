pub mod canvas;
pub mod copy;
pub mod state;
pub mod types;
pub mod view;

#[cfg(test)]
mod tests;

pub use canvas::{
    MATRIX_PADDING_PX, build_key_velocity_matrix_commands, choke_group_color, compute_zone_rect,
    hit_test_matrix_zone, matrix_background_color, matrix_grid_color, overlap_warning_stroke_color,
    round_robin_group_color, zone_fill_color, zone_selected_stroke_color,
};
pub use copy::{
    COPY_MODE_DRUM_PAD_16, COPY_MODE_MULTI_SAMPLER, COPY_PANEL_TITLE, COPY_STATUS_READY,
    UI_COPY_CATALOG, format_choke_badge, format_filter_envelope, format_frame_range,
    format_key_range, format_loop_range, format_note_name, format_overlap_warning,
    format_pad_caption, format_pitch_tune, format_round_robin_badge, format_trigger_status,
    format_velocity_range, mode_label, validation_error_copy,
};
pub use state::{MockSamplerMatrixAdapter, SamplerMatrixAdapter, SamplerMatrixViewState};
pub use types::{
    ChokeGroupId, DRUM_PAD_COUNT, FILTER_CUTOFF_MAX_HZ, FILTER_CUTOFF_MIN_HZ, FILTER_MS_MAX,
    FILTER_MS_MIN, FilterAdsrParams, KEY_SAMPLER_ADSR_ATTACK_INC_BTN,
    KEY_SAMPLER_ADSR_DECAY_INC_BTN, KEY_SAMPLER_ADSR_RELEASE_INC_BTN,
    KEY_SAMPLER_ADSR_SUSTAIN_INC_BTN, KEY_SAMPLER_CHOKE_CYCLE_BTN, KEY_SAMPLER_FRAME_END_DEC_BTN,
    KEY_SAMPLER_FRAME_START_INC_BTN, KEY_SAMPLER_INSPECTOR, KEY_SAMPLER_KEY_MAX_DEC_BTN,
    KEY_SAMPLER_KEY_MAX_INC_BTN, KEY_SAMPLER_KEY_MIN_DEC_BTN, KEY_SAMPLER_KEY_MIN_INC_BTN,
    KEY_SAMPLER_LOOP_TOGGLE_BTN, KEY_SAMPLER_MATRIX_CANVAS, KEY_SAMPLER_MODE_DRUM_BTN,
    KEY_SAMPLER_MODE_MULTI_BTN, KEY_SAMPLER_NOTICE_ROW, KEY_SAMPLER_PAD_GRID,
    KEY_SAMPLER_PITCH_CENT_DEC_BTN, KEY_SAMPLER_PITCH_CENT_INC_BTN, KEY_SAMPLER_PITCH_SEMI_DEC_BTN,
    KEY_SAMPLER_PITCH_SEMI_INC_BTN, KEY_SAMPLER_REDO_BTN, KEY_SAMPLER_RESET_ZONE_BTN,
    KEY_SAMPLER_ROOT, KEY_SAMPLER_RR_CYCLE_BTN, KEY_SAMPLER_TOOLBAR, KEY_SAMPLER_UNDO_BTN,
    KEY_SAMPLER_VEL_MAX_DEC_BTN, KEY_SAMPLER_VEL_MAX_INC_BTN, KEY_SAMPLER_VEL_MIN_DEC_BTN,
    KEY_SAMPLER_VEL_MIN_INC_BTN, KEY_SAMPLER_ZONE_LIST, LoopRange, MAX_CHOKE_GROUP,
    MAX_ROUND_ROBIN_GROUP, MIDI_KEY_MAX, MIDI_KEY_MIN, PITCH_CENT_MAX, PITCH_CENT_MIN,
    PITCH_SEMITONE_MAX, PITCH_SEMITONE_MIN, PitchTuneParams, RoundRobinConfig,
    SAMPLER_COMPACT_WIDTH_PX, SamplerMatrixAction, SamplerMatrixMode, SamplerZoneEntry,
    SamplerZoneValidationError, VELOCITY_MAX, VELOCITY_MIN, ZoneOverlapInfo, sampler_pad_key,
    sampler_zone_row_key,
};
pub use view::{SamplerMatrixViewProps, build_sampler_matrix_panel};
