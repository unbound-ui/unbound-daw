use std::collections::BTreeSet;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::views::orchestral_conductor_ui::copy::{
    COPY_BTN_AUTO_DIVISI, COPY_CONFLICT_NONE, COPY_EMPTY_CONFLICTS, COPY_EMPTY_DIVISI,
    COPY_PANEL_TITLE, COPY_ZONE_ERROR, COPY_ZONE_SAFE, COPY_ZONE_WARN, MIC_CHANNEL_LABELS_ZH,
    PRESET_NAMES_ZH, UI_COPY_CATALOG, conflict_severity_label_zh, format_conflict_badge,
    format_decay_seconds, format_divisi_alloc, format_percent_norm, next_preset_name_zh,
    zone_status_label_zh,
};
use unbound_daw::views::orchestral_conductor_ui::{
    ConductorMicFadersVm, ConflictCardVm, DivisiMonitorRowVm, KEY_ORCHESTRAL_CONDUCTOR_CANVAS,
    KEY_ORCHESTRAL_CONDUCTOR_ROOT, MAX_VISIBLE_CONFLICT_CARDS, MAX_VISIBLE_DIVISI_ROWS,
    MIC_FADER_CHANNEL_COUNT, ORCHESTRAL_COMBINED_MAX_PRIMITIVES,
    ORCHESTRAL_CONDUCTOR_MAX_PRIMITIVES, ORCHESTRAL_STAGE_MAX_PRIMITIVES,
    OrchestralConductorAction, OrchestralConductorColors, OrchestralConductorLayoutMetrics,
    OrchestralConductorUiState, OrchestralConductorView, apply_conductor_action,
    build_orchestral_conductor_view, hit_test_conductor_panel, render_orchestral_conductor_panel,
};
use unbound_daw::views::studio_theme::contrast::contrast_ratio;
use unbound_daw::views::studio_theme::preset::StudioThemeId;
use unbound_daw::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

const FORBIDDEN_COPY_TERMS: [&str; 22] = [
    "ORCH-W1",
    "ORCH-W2",
    "ORCH-W3",
    "ORCH-W4",
    "ORCH-W5",
    "Draw2d",
    "ViewBuilder",
    "BTreeMap",
    "BTreeSet",
    "NaN",
    "inf",
    "RFC",
    "ADR",
    "JSON",
    "DSP",
    "Divisi",
    "CC1",
    "CC11",
    "TODO",
    "FIXME",
    "debug",
    "unwrap",
];

struct SuiteConductorApp {
    state: OrchestralConductorUiState,
    theme_id: DawThemeId,
    width: f32,
    height: f32,
}

impl Application for SuiteConductorApp {
    type State = OrchestralConductorUiState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<OrchestralConductorAction>(ctx) {
            apply_conductor_action(state, &action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ = build_orchestral_conductor_view(
            state,
            self.theme_id,
            Vec2::new(self.width, self.height),
            builder,
        );
    }
}

fn rect_is_finite(rect: Rect) -> bool {
    rect.origin.x.is_finite()
        && rect.origin.y.is_finite()
        && rect.size.x.is_finite()
        && rect.size.y.is_finite()
        && rect.size.x >= 0.0
        && rect.size.y >= 0.0
}

fn assert_all_commands_finite(commands: &[Draw2dCommand]) {
    for cmd in commands {
        match cmd {
            Draw2dCommand::RoundedRect { rect, radii, .. } => {
                assert!(rect_is_finite(*rect));
                for r in radii {
                    assert!(r.is_finite() && *r >= 0.0);
                }
            }
            Draw2dCommand::Text { bounds, .. } => {
                assert!(rect_is_finite(*bounds));
            }
            Draw2dCommand::Line { start, end, .. } => {
                assert!(start.x.is_finite() && start.y.is_finite());
                assert!(end.x.is_finite() && end.y.is_finite());
            }
            Draw2dCommand::Circle { center, radius, .. } => {
                assert!(center.x.is_finite() && center.y.is_finite());
                assert!(radius.is_finite() && *radius >= 0.0);
            }
            _ => {}
        }
    }
}

fn collect_rendered_texts(commands: &[Draw2dCommand]) -> Vec<String> {
    let mut out = Vec::new();
    for cmd in commands {
        if let Draw2dCommand::Text { text, .. } = cmd {
            out.push(text.clone());
        }
    }
    out
}

fn color_key(color: Draw2dColor) -> String {
    format!("{color:?}")
}

fn contains_simplified_chinese(text: &str) -> bool {
    text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

fn assert_no_jargon_leak(text: &str) {
    for term in FORBIDDEN_COPY_TERMS {
        assert!(
            !text.contains(term),
            "forbidden term `{term}` leaked in text: {text}"
        );
    }
}

#[test]
fn sixteen_divisi_rows_and_safe_pitch_range_rulers_render_correctly() {
    let state = OrchestralConductorUiState::demo_full_load();
    assert_eq!(state.divisi_rows.len(), MAX_VISIBLE_DIVISI_ROWS);
    assert_eq!(MAX_VISIBLE_DIVISI_ROWS, 16);

    let cmds = render_orchestral_conductor_panel(&state, DawThemeId::Dark, 1280.0, 800.0);
    assert_all_commands_finite(&cmds);
    let texts = collect_rendered_texts(&cmds);

    for row in &state.divisi_rows {
        assert!(
            texts.iter().any(|t| t == &row.label_zh),
            "missing divisi row label: {}",
            row.label_zh
        );
        let expected_alloc = format_divisi_alloc(
            &row.strategy_label_zh,
            row.players_total,
            row.active_sub_parts,
        );
        assert!(
            texts.iter().any(|t| t == &expected_alloc),
            "missing divisi allocation text: {expected_alloc}"
        );
    }

    assert!(texts.iter().any(|t| t == COPY_ZONE_SAFE));
    assert!(texts.iter().any(|t| t == COPY_ZONE_WARN));
    assert!(texts.iter().any(|t| t == COPY_ZONE_ERROR));

    let colors = OrchestralConductorColors::for_theme(DawThemeId::Dark);
    assert_eq!(colors.zone_color(0), colors.status_success);
    assert_eq!(colors.zone_color(1), colors.status_warning);
    assert_eq!(colors.zone_color(2), colors.status_error);

    let mut overflow_state = state;
    for idx in 16..20 {
        overflow_state.divisi_rows.push(DivisiMonitorRowVm {
            section_id: format!("extra_{idx}"),
            label_zh: format!("溢出声部{idx}"),
            strategy_label_zh: "全员齐奏".to_string(),
            players_total: 2,
            active_sub_parts: 1,
            lowest_pitch: Some(127),
            highest_pitch: Some(0),
            safe_min: 90,
            safe_max: 40,
            zone_status: 2,
        });
    }
    let overflow_cmds =
        render_orchestral_conductor_panel(&overflow_state, DawThemeId::Light, 1280.0, 800.0);
    assert_all_commands_finite(&overflow_cmds);
    assert!(overflow_cmds.len() <= ORCHESTRAL_CONDUCTOR_MAX_PRIMITIVES);
    let overflow_texts = collect_rendered_texts(&overflow_cmds);
    for idx in 16..20 {
        let hidden = format!("溢出声部{idx}");
        assert!(
            !overflow_texts.iter().any(|t| t == &hidden),
            "overflow row must be capped at 16: {hidden}"
        );
    }

    let mut edge_pitch_state = OrchestralConductorUiState::demo_full_load();
    edge_pitch_state.divisi_rows[0].lowest_pitch = None;
    edge_pitch_state.divisi_rows[0].highest_pitch = None;
    edge_pitch_state.divisi_rows[1].lowest_pitch = Some(127);
    edge_pitch_state.divisi_rows[1].highest_pitch = Some(0);
    edge_pitch_state.divisi_rows[1].safe_min = 100;
    edge_pitch_state.divisi_rows[1].safe_max = 20;
    let edge_cmds =
        render_orchestral_conductor_panel(&edge_pitch_state, DawThemeId::Dark, 1024.0, 720.0);
    assert_all_commands_finite(&edge_cmds);
    assert!(edge_cmds.len() <= ORCHESTRAL_CONDUCTOR_MAX_PRIMITIVES);
}

#[test]
fn four_themes_full_load_primitive_budget_and_contrast_audit() {
    let state = OrchestralConductorUiState::demo_full_load();
    assert_eq!(state.divisi_rows.len(), MAX_VISIBLE_DIVISI_ROWS);
    assert_eq!(state.conflicts.len(), MAX_VISIBLE_CONFLICT_CARDS);
    assert_eq!(ORCHESTRAL_CONDUCTOR_MAX_PRIMITIVES, 1000);
    assert_eq!(ORCHESTRAL_COMBINED_MAX_PRIMITIVES, 2400);

    let mut distinct_root_fills = BTreeSet::new();

    for theme_id in DawThemeId::ALL {
        let theme = StudioThemeTokens::for_theme(theme_id);
        let colors = OrchestralConductorColors::from_tokens(theme);
        assert_eq!(colors.theme_id, theme_id);

        let min_ratio = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };
        assert!(contrast_ratio(colors.text_primary, colors.canvas_bg) >= min_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.panel_bg) >= min_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.card_bg) >= min_ratio);
        assert!(contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= 4.5);

        for (w, h) in [
            (1280.0f32, 800.0f32),
            (1024.0f32, 720.0f32),
            (640.0f32, 480.0f32),
        ] {
            let mut cmds = Vec::new();
            let stats = OrchestralConductorView::render_with_stats(
                &mut cmds,
                Rect::new(0.0, 0.0, w, h),
                theme,
                &state,
            );
            assert_all_commands_finite(&cmds);

            let region_sum = stats.header_primitives
                + stats.expression_primitives
                + stats.mic_faders_primitives
                + stats.divisi_primitives
                + stats.conflicts_primitives;
            assert_eq!(region_sum, stats.total_primitives);
            assert_eq!(stats.total_primitives, cmds.len());
            assert!(stats.total_primitives > 100);
            assert!(stats.total_primitives <= ORCHESTRAL_CONDUCTOR_MAX_PRIMITIVES);
            assert!(
                stats.total_primitives + ORCHESTRAL_STAGE_MAX_PRIMITIVES
                    <= ORCHESTRAL_COMBINED_MAX_PRIMITIVES
            );

            let via_panel = render_orchestral_conductor_panel(&state, theme_id, w, h);
            assert_eq!(via_panel.len(), cmds.len());

            if (w - 1280.0).abs() < f32::EPSILON {
                if let Some(Draw2dCommand::RoundedRect { fill, .. }) = cmds.first() {
                    distinct_root_fills.insert(color_key(*fill));
                }
            }
        }
    }

    assert_eq!(distinct_root_fills.len(), DawThemeId::ALL.len());

    for legacy in [
        StudioThemeId::MidnightStudio,
        StudioThemeId::WarmAnalog,
        StudioThemeId::DaylightHighContrast,
    ] {
        let bridged = OrchestralConductorColors::for_studio_theme(legacy);
        assert!(contrast_ratio(bridged.text_primary, bridged.card_bg) >= 4.5);
    }
}

#[test]
fn chinese_copy_catalog_and_rendered_text_prevent_jargon_leak() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let mut seen = BTreeSet::new();
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            contains_simplified_chinese(entry),
            "copy catalog entry must contain Simplified Chinese: {entry}"
        );
        assert_no_jargon_leak(entry);
        assert!(seen.insert(entry), "duplicate copy entry: {entry}");
    }

    for &preset in &PRESET_NAMES_ZH {
        assert!(contains_simplified_chinese(preset));
        assert_no_jargon_leak(preset);
    }
    for &mic in &MIC_CHANNEL_LABELS_ZH {
        assert!(contains_simplified_chinese(mic));
        assert_no_jargon_leak(mic);
    }

    assert_eq!(format_conflict_badge(0), COPY_CONFLICT_NONE);
    assert_eq!(format_conflict_badge(4), "冲突 4 项");
    assert_eq!(format_percent_norm(0.62), "62%");
    assert_eq!(format_percent_norm(1.5), "100%");
    assert_eq!(format_percent_norm(-0.2), "0%");
    assert_eq!(format_percent_norm(f32::NAN), "0%");
    assert_eq!(format_percent_norm(f32::INFINITY), "0%");
    assert_eq!(format_decay_seconds(0.0), "0.6秒");
    assert_eq!(format_decay_seconds(1.0), "4.0秒");
    assert_eq!(format_decay_seconds(f32::NEG_INFINITY), "0.6秒");
    assert_eq!(zone_status_label_zh(0), COPY_ZONE_SAFE);
    assert_eq!(zone_status_label_zh(1), COPY_ZONE_WARN);
    assert_eq!(zone_status_label_zh(2), COPY_ZONE_ERROR);
    assert_eq!(conflict_severity_label_zh(0), "提示");
    assert_eq!(conflict_severity_label_zh(1), "警示");
    assert_eq!(conflict_severity_label_zh(2), "越界");
    assert_eq!(next_preset_name_zh(PRESET_NAMES_ZH[5]), PRESET_NAMES_ZH[0]);
    assert_eq!(next_preset_name_zh("未知"), PRESET_NAMES_ZH[0]);

    let full_state = OrchestralConductorUiState::demo_full_load();
    for theme_id in DawThemeId::ALL {
        let cmds = render_orchestral_conductor_panel(&full_state, theme_id, 1280.0, 800.0);
        let texts = collect_rendered_texts(&cmds);
        assert!(texts.len() >= 40);
        assert!(texts.iter().any(|t| t == COPY_PANEL_TITLE));
        assert!(texts.iter().any(|t| t == COPY_BTN_AUTO_DIVISI));
        for text in &texts {
            assert!(!text.trim().is_empty());
            assert_no_jargon_leak(text);
        }
    }
}

#[test]
fn empty_state_and_non_finite_inputs_render_safely() {
    let empty_state = OrchestralConductorUiState {
        active_preset_name_zh: PRESET_NAMES_ZH[0].to_string(),
        cc1_dynamics: 0.5,
        cc11_expression: 0.5,
        vibrato_depth: 0.25,
        cc1_history: [0.5; 32],
        cc11_history: [0.5; 32],
        divisi_rows: Vec::new(),
        conflicts: Vec::new(),
        mic_faders: ConductorMicFadersVm::default(),
        selected_conflict_index: None,
    };
    let empty_cmds =
        render_orchestral_conductor_panel(&empty_state, DawThemeId::Dark, 960.0, 640.0);
    assert_all_commands_finite(&empty_cmds);
    assert!(empty_cmds.len() <= ORCHESTRAL_CONDUCTOR_MAX_PRIMITIVES);
    let empty_texts = collect_rendered_texts(&empty_cmds);
    assert!(empty_texts.iter().any(|t| t == COPY_EMPTY_DIVISI));
    assert!(empty_texts.iter().any(|t| t == COPY_EMPTY_CONFLICTS));
    assert!(empty_texts.iter().any(|t| t == COPY_CONFLICT_NONE));
    for text in &empty_texts {
        assert_no_jargon_leak(text);
    }

    let mut malformed = OrchestralConductorUiState::demo_full_load();
    malformed.cc1_dynamics = f32::NAN;
    malformed.cc11_expression = f32::INFINITY;
    malformed.vibrato_depth = f32::NEG_INFINITY;
    malformed.cc1_history[0] = f32::NAN;
    malformed.cc1_history[15] = f32::NEG_INFINITY;
    malformed.cc11_history[31] = f32::INFINITY;
    malformed.mic_faders.close_norm = f32::NAN;
    malformed.mic_faders.decca_tree_norm = -2.0;
    malformed.mic_faders.outrigger_norm = 3.0;
    malformed.mic_faders.ambient_norm = f32::NEG_INFINITY;
    malformed.mic_faders.hall_decay_norm = f32::INFINITY;

    let safe_cmds =
        render_orchestral_conductor_panel(&malformed, DawThemeId::WarmAnalog, f32::NAN, -100.0);
    assert_all_commands_finite(&safe_cmds);
    assert!(safe_cmds.len() <= ORCHESTRAL_CONDUCTOR_MAX_PRIMITIVES);
    for text in collect_rendered_texts(&safe_cmds) {
        assert_no_jargon_leak(&text);
    }
}

#[test]
fn hit_test_controls_conflict_cap_and_deterministic_actions() {
    let mut state = OrchestralConductorUiState::demo_full_load();
    for idx in 8..12 {
        state.conflicts.push(ConflictCardVm {
            severity: 0,
            bar_beat_label_zh: format!("第 {idx} 小节"),
            summary_zh: format!("溢出冲突项{idx}"),
            suggestion_zh: "保持默认编排".to_string(),
        });
    }

    let layout = OrchestralConductorLayoutMetrics::compute(Rect::new(0.0, 0.0, 1280.0, 800.0));
    assert!(rect_is_finite(layout.root_rect));
    assert!(rect_is_finite(layout.header_rect));
    assert!(rect_is_finite(layout.expression_plot_rect));
    assert!(rect_is_finite(layout.divisi_list_rect));
    assert!(rect_is_finite(layout.conflict_list_rect));

    let auto_x =
        layout.auto_divisi_button_rect.origin.x + layout.auto_divisi_button_rect.size.x * 0.5;
    let auto_y =
        layout.auto_divisi_button_rect.origin.y + layout.auto_divisi_button_rect.size.y * 0.5;
    assert_eq!(
        hit_test_conductor_panel(&state, auto_x, auto_y, 1280.0, 800.0),
        Some(OrchestralConductorAction::TriggerAutoDivisi)
    );

    let preset_x = layout.preset_button_rect.origin.x + layout.preset_button_rect.size.x * 0.5;
    let preset_y = layout.preset_button_rect.origin.y + layout.preset_button_rect.size.y * 0.5;
    assert_eq!(
        hit_test_conductor_panel(&state, preset_x, preset_y, 1280.0, 800.0),
        Some(OrchestralConductorAction::SelectPreset(
            PRESET_NAMES_ZH[3].to_string()
        ))
    );

    assert_eq!(layout.mic_track_rects.len(), MIC_FADER_CHANNEL_COUNT);
    for (ch, &track) in layout.mic_track_rects.iter().enumerate() {
        let hit = hit_test_conductor_panel(
            &state,
            track.origin.x + track.size.x * 0.5,
            track.origin.y + track.size.y * 0.25,
            1280.0,
            800.0,
        );
        assert!(matches!(
            hit,
            Some(OrchestralConductorAction::SetMicFader { channel, value_norm })
                if channel == ch as u8 && (value_norm - 0.75).abs() < 0.03
        ));
    }

    let c_x = layout.conflict_list_rect.origin.x + 16.0;
    let c_y = layout.conflict_list_rect.origin.y + 6.0;
    assert_eq!(
        hit_test_conductor_panel(&state, c_x, c_y, 1280.0, 800.0),
        Some(OrchestralConductorAction::FocusConflict(0))
    );
    assert_eq!(
        hit_test_conductor_panel(&state, f32::NAN, c_y, 1280.0, 800.0),
        None
    );
    assert_eq!(
        hit_test_conductor_panel(&state, c_x, f32::INFINITY, 1280.0, 800.0),
        None
    );

    apply_conductor_action(
        &mut state,
        &OrchestralConductorAction::SelectPreset("   ".to_string()),
    );
    assert_eq!(state.active_preset_name_zh, PRESET_NAMES_ZH[2]);

    apply_conductor_action(
        &mut state,
        &OrchestralConductorAction::SetMacroExpression {
            cc1: 1.8,
            cc11: -0.4,
            vibrato: f32::NAN,
        },
    );
    assert!((state.cc1_dynamics - 1.0).abs() < 1e-6);
    assert!(state.cc11_expression.abs() < 1e-6);
    assert!(state.vibrato_depth.abs() < 1e-6);
    assert!((state.cc1_history[31] - 1.0).abs() < 1e-6);
    assert!(state.cc11_history[31].abs() < 1e-6);

    apply_conductor_action(&mut state, &OrchestralConductorAction::FocusConflict(999));
    assert_eq!(state.selected_conflict_index, Some(0));

    apply_conductor_action(&mut state, &OrchestralConductorAction::TriggerAutoDivisi);
    for row in &state.divisi_rows {
        if row.players_total >= 4 {
            assert!(row.active_sub_parts >= 2);
        }
    }
}

#[test]
fn offscreen_smoke_renders_distinct_dark_and_light_frames() {
    let mut frames = Vec::new();
    for theme_id in [DawThemeId::Dark, DawThemeId::Light] {
        let app = SuiteConductorApp {
            state: OrchestralConductorUiState::demo_full_load(),
            theme_id,
            width: 1280.0,
            height: 800.0,
        };
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 800) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let Ok(img) = harness.render_frame(0.0) else {
            return;
        };
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ORCHESTRAL_CONDUCTOR_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ORCHESTRAL_CONDUCTOR_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));
        frames.push(img);
    }

    if frames.len() == 2 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(frames[0].diff_region_ratio(&frames[1], full_rect, 4) > 0.15);
    }
}
