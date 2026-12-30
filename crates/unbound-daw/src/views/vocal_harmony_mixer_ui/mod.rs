pub mod copy;
pub mod render;
pub mod state;
pub mod theme;

#[cfg(test)]
mod tests;

pub use copy::{
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, UI_COPY_CATALOG, format_dry_wet_percent,
    format_formant_semitones, format_gain_db, format_interval_semitones, format_micro_delay_ms,
    format_midi_note_name, format_pan_label, format_percent_q8, format_throat_ratio,
    root_pitch_class_name,
};
pub use render::{
    KEY_VOCAL_HARMONY_MIXER_CANVAS, KEY_VOCAL_HARMONY_MIXER_FOOTER, KEY_VOCAL_HARMONY_MIXER_HEADER,
    KEY_VOCAL_HARMONY_MIXER_ROOT, VocalHarmonyMixerLayout, build_vocal_harmony_mixer_draw_commands,
    build_vocal_harmony_mixer_view, count_vocal_harmony_mixer_primitives,
    hit_test_vocal_harmony_mixer,
};
pub use state::{
    ScaleKind, VOCALHARM_MIXER_MAX_PRIMITIVES, VOCALHARM_STAGE_BUDGET_RESERVE,
    VOCALHARM_STUDIO_COMBINED_MAX_PRIMITIVES, VOCALHARM_STUDIO_TARGET_COMBINED_PRIMITIVES,
    VocalHarmonyMixerAction, VocalHarmonyMixerRenderStats, VocalHarmonyMixerState,
};
pub use theme::VocalHarmonyMixerColors;
