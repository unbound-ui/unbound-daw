use unbound_app::Edges;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ViewBuilder,
};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;

use crate::views::audio_to_midi_preview_ui::copy::{
    COPY_ACC_COMMIT_MIDI, COPY_ACC_PREVIEW_CANVAS, COPY_ACC_REANALYZE, COPY_BTN_COMMIT_MIDI,
    COPY_BTN_DEC, COPY_BTN_INC, COPY_BTN_REANALYZE, COPY_LABEL_CONFIDENCE, COPY_LAYER_CHORDS,
    COPY_LAYER_NOTES, COPY_LAYER_TRANSIENTS, COPY_LAYER_WAVEFORM, COPY_MODE_LABEL,
    COPY_PARAM_MAX_POLYPHONY, COPY_PARAM_MIN_NOTE_LEN, COPY_PARAM_QUANTIZE_GRID,
    COPY_PARAM_QUANTIZE_STRENGTH, COPY_PARAM_SENSITIVITY, COPY_SECTION_PREVIEW,
};
use crate::views::audio_to_midi_preview_ui::preview_state::{
    AudioToMidiPreviewAction, AudioToMidiPreviewState, AudioToMidiViewportMetrics, ConversionMode,
    KEY_COMMIT_MIDI_BTN, KEY_GRID_CYCLE_BTN, KEY_LAYER_CHORDS_BTN, KEY_LAYER_NOTES_BTN,
    KEY_LAYER_TRANS_BTN, KEY_LAYER_WAVE_BTN, KEY_MINDUR_DEC_BTN, KEY_MINDUR_INC_BTN,
    KEY_MODE_BTN_BASE, KEY_POLY_DEC_BTN, KEY_POLY_INC_BTN, KEY_PREVIEW_CANVAS, KEY_PREVIEW_FOOTER,
    KEY_PREVIEW_PANEL, KEY_PREVIEW_PARAM_BAR, KEY_PREVIEW_TOOLBAR, KEY_QSTR_DEC_BTN,
    KEY_QSTR_INC_BTN, KEY_REANALYZE_BTN, KEY_SENS_DEC_BTN, KEY_SENS_INC_BTN, indexed_preview_key,
    preview_ui_key,
};
use crate::views::audio_to_midi_preview_ui::transient_overlay::build_transient_and_note_overlay_commands;

pub fn count_preview_overlay_primitives(
    state: &AudioToMidiPreviewState,
    metrics: AudioToMidiViewportMetrics,
) -> usize {
    build_transient_and_note_overlay_commands(state, metrics.preview_canvas_size, metrics.compact)
        .len()
}

pub fn build_midi_preview_panel(
    state: &AudioToMidiPreviewState,
    metrics: AudioToMidiViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let panel_w = if state.workbench_harmony_dock_open {
        metrics.preview_canvas_size.x + 16.0
    } else {
        (metrics.viewport_width - 24.0).max(520.0)
    };
    let canvas_size = if state.workbench_harmony_dock_open {
        metrics.preview_canvas_size
    } else {
        unbound_ui::math::Vec2::new(panel_w - 16.0, metrics.preview_canvas_size.y)
    };

    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(panel_w))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .gap(6.0);

    view.container(KEY_PREVIEW_PANEL, panel_desc, |panel| {
        let toolbar_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(KEY_PREVIEW_TOOLBAR, toolbar_desc, |row| {
            row.text(
                preview_ui_key("a2m_preview_title"),
                COPY_SECTION_PREVIEW,
                TextStyle::sized(13.0),
            );
            row.badge(
                preview_ui_key("a2m_mode_label_badge"),
                BadgeDesc::label(COPY_MODE_LABEL),
            );
            for (idx, mode) in ConversionMode::ALL.iter().copied().enumerate() {
                let selected = state.params.mode == mode;
                let btn = ButtonDesc::new(Rect::ZERO, mode.label())
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(format!("切换为{}转换模式", mode.label()));
                row.button_action(
                    indexed_preview_key(KEY_MODE_BTN_BASE, idx),
                    btn,
                    AudioToMidiPreviewAction::SelectMode(mode),
                );
            }

            let reanalyze_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_REANALYZE)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_ACC_REANALYZE);
            row.button_action(
                KEY_REANALYZE_BTN,
                reanalyze_btn,
                AudioToMidiPreviewAction::ReanalyzeAudio,
            );

            let commit_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_COMMIT_MIDI)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(COPY_ACC_COMMIT_MIDI);
            row.button_action(
                KEY_COMMIT_MIDI_BTN,
                commit_btn,
                AudioToMidiPreviewAction::CommitToNewMidiTrack,
            );
        });

        let param_bar_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(5.0);
        panel.container(KEY_PREVIEW_PARAM_BAR, param_bar_desc, |row| {
            let sens_pct = (state.params.sensitivity * 100.0).round() as i32;
            row.badge(
                preview_ui_key("a2m_sens_badge"),
                BadgeDesc::label(format!("{} {}%", COPY_PARAM_SENSITIVITY, sens_pct)),
            );
            row.button_action(
                KEY_SENS_DEC_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_BTN_DEC)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name("降低触发灵敏度"),
                AudioToMidiPreviewAction::AdjustSensitivity(-0.1),
            );
            row.button_action(
                KEY_SENS_INC_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_BTN_INC)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name("提高触发灵敏度"),
                AudioToMidiPreviewAction::AdjustSensitivity(0.1),
            );

            let grid_btn = ButtonDesc::new(
                Rect::ZERO,
                format!(
                    "{}：{}",
                    COPY_PARAM_QUANTIZE_GRID,
                    state.params.quantize_grid.label()
                ),
            )
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name("切换节拍量化网格");
            row.button_action(
                KEY_GRID_CYCLE_BTN,
                grid_btn,
                AudioToMidiPreviewAction::CycleQuantizeGrid,
            );

            let qstr_pct = (state.params.quantize_strength * 100.0).round() as i32;
            row.badge(
                preview_ui_key("a2m_qstr_badge"),
                BadgeDesc::label(format!("{} {}%", COPY_PARAM_QUANTIZE_STRENGTH, qstr_pct)),
            );
            row.button_action(
                KEY_QSTR_DEC_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_BTN_DEC)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name("降低量化强度"),
                AudioToMidiPreviewAction::AdjustQuantizeStrength(-0.1),
            );
            row.button_action(
                KEY_QSTR_INC_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_BTN_INC)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name("提高量化强度"),
                AudioToMidiPreviewAction::AdjustQuantizeStrength(0.1),
            );

            if !metrics.compact {
                row.badge(
                    preview_ui_key("a2m_mindur_badge"),
                    BadgeDesc::label(format!(
                        "{} {}",
                        COPY_PARAM_MIN_NOTE_LEN, state.params.min_note_duration_ticks
                    )),
                );
                row.button_action(
                    KEY_MINDUR_DEC_BTN,
                    ButtonDesc::new(Rect::ZERO, COPY_BTN_DEC)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name("缩短最短音符时长"),
                    AudioToMidiPreviewAction::AdjustMinNoteDurationTicks(-30),
                );
                row.button_action(
                    KEY_MINDUR_INC_BTN,
                    ButtonDesc::new(Rect::ZERO, COPY_BTN_INC)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name("延长最短音符时长"),
                    AudioToMidiPreviewAction::AdjustMinNoteDurationTicks(30),
                );
            }

            if state.params.mode == ConversionMode::Harmony {
                row.badge(
                    preview_ui_key("a2m_poly_badge"),
                    BadgeDesc::label(format!(
                        "{} {}",
                        COPY_PARAM_MAX_POLYPHONY, state.params.max_polyphony
                    )),
                );
                row.button_action(
                    KEY_POLY_DEC_BTN,
                    ButtonDesc::new(Rect::ZERO, COPY_BTN_DEC)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name("减少最大复音数"),
                    AudioToMidiPreviewAction::SetMaxPolyphony(
                        state.params.max_polyphony.saturating_sub(1),
                    ),
                );
                row.button_action(
                    KEY_POLY_INC_BTN,
                    ButtonDesc::new(Rect::ZERO, COPY_BTN_INC)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name("增加最大复音数"),
                    AudioToMidiPreviewAction::SetMaxPolyphony(
                        state.params.max_polyphony.saturating_add(1),
                    ),
                );
            }
        });

        let cmds = build_transient_and_note_overlay_commands(state, canvas_size, metrics.compact);
        panel.canvas_draw_list(KEY_PREVIEW_CANVAS, Some(canvas_size), cmds);
        panel.declare_semantic(KEY_PREVIEW_CANVAS, Role::Group, COPY_ACC_PREVIEW_CANVAS);

        let footer_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(KEY_PREVIEW_FOOTER, footer_desc, |row| {
            let layer_toggles = [
                (
                    KEY_LAYER_WAVE_BTN,
                    COPY_LAYER_WAVEFORM,
                    state.params.show_waveform,
                    AudioToMidiPreviewAction::ToggleLayerWaveform,
                ),
                (
                    KEY_LAYER_TRANS_BTN,
                    COPY_LAYER_TRANSIENTS,
                    state.params.show_transients,
                    AudioToMidiPreviewAction::ToggleLayerTransients,
                ),
                (
                    KEY_LAYER_NOTES_BTN,
                    COPY_LAYER_NOTES,
                    state.params.show_notes,
                    AudioToMidiPreviewAction::ToggleLayerNotes,
                ),
                (
                    KEY_LAYER_CHORDS_BTN,
                    COPY_LAYER_CHORDS,
                    state.params.show_chord_strip,
                    AudioToMidiPreviewAction::ToggleLayerChords,
                ),
            ];
            for (key, label, active, action) in layer_toggles {
                let btn = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(format!("切换{}显示", label));
                row.button_action(key, btn, action);
            }

            let avg_conf = (state.average_chord_confidence() * 100.0).round() as i32;
            row.badge(
                preview_ui_key("a2m_footer_summary_badge"),
                BadgeDesc::label(format!(
                    "瞬态 {} 处 · 音符 {} 个 · 平均{} {}%",
                    state.transients.len(),
                    state.preview_notes.len(),
                    COPY_LABEL_CONFIDENCE,
                    avg_conf
                )),
            );

            if let Some(seg) = state
                .selected_chord_index
                .and_then(|idx| state.chord_segments.get(idx))
            {
                let seg_conf = (seg.confidence * 100.0).round() as i32;
                row.badge(
                    preview_ui_key("a2m_footer_selected_chord"),
                    BadgeDesc::label(format!(
                        "当前和弦：{}（{} · {} {}%）",
                        seg.symbol, seg.zh_label, COPY_LABEL_CONFIDENCE, seg_conf
                    )),
                );
            }
        });
    });
}
