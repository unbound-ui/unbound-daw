use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::orchestral_conductor_ui::copy::{
    PRESET_NAMES_ZH, UI_COPY_CATALOG, conflict_severity_label_zh, format_conflict_badge,
    format_decay_seconds, format_divisi_alloc, format_percent_norm, next_preset_name_zh,
    zone_status_label_zh,
};
use crate::views::orchestral_conductor_ui::{
    ConductorMicFadersVm, KEY_ORCHESTRAL_CONDUCTOR_CANVAS, KEY_ORCHESTRAL_CONDUCTOR_ROOT,
    MAX_VISIBLE_CONFLICT_CARDS, MAX_VISIBLE_DIVISI_ROWS, ORCHESTRAL_COMBINED_MAX_PRIMITIVES,
    ORCHESTRAL_CONDUCTOR_MAX_PRIMITIVES, ORCHESTRAL_STAGE_MAX_PRIMITIVES,
    OrchestralConductorAction, OrchestralConductorColors, OrchestralConductorLayoutMetrics,
    OrchestralConductorUiState, OrchestralConductorView, apply_conductor_action,
    build_orchestral_conductor_view, hit_test_conductor_panel, render_orchestral_conductor_panel,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

struct ConductorPanelTestApp {
    state: OrchestralConductorUiState,
    theme_id: DawThemeId,
    width: f32,
    height: f32,
}

impl Application for ConductorPanelTestApp {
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

fn module_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir
        .join("src")
        .join("views")
        .join("orchestral_conductor_ui");
    let mut files = Vec::new();
    for entry in fs::read_dir(&dir).expect("read orchestral_conductor_ui dir") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

#[test]
fn source_hygiene_and_zero_hardcoded_rgba_guard() {
    let files = module_source_files();
    assert_eq!(files.len(), 6);
    let line_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let unsafe_kw = concat!("un", "safe ");
    let extern_kw = concat!("ex", "tern ");
    let hash_map = concat!("Hash", "Map");
    let hash_set = concat!("Hash", "Set");
    let unwrap_call = concat!(".un", "wrap(");
    let expect_call = concat!(".ex", "pect(");
    let panic_macro = concat!("pa", "nic!(");
    let hardcoded_rgba = concat!("Draw2d", "Color::", "Rgba");

    for path in files {
        let content = fs::read_to_string(&path).expect("read source");
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        assert!(
            !content.contains(line_comment),
            "line comment found in {file_name}"
        );
        assert!(
            !content.contains(block_comment),
            "block comment found in {file_name}"
        );
        assert!(
            !content.contains(unsafe_kw),
            "forbidden kw u found in {file_name}"
        );
        assert!(
            !content.contains(extern_kw),
            "forbidden kw e found in {file_name}"
        );
        assert!(
            !content.contains(hash_map),
            "forbidden map found in {file_name}"
        );
        assert!(
            !content.contains(hash_set),
            "forbidden set found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba),
            "hardcoded rgba found in {file_name}"
        );
        if file_name != "tests.rs" {
            assert!(
                !content.contains(unwrap_call),
                "unwrap found in {file_name}"
            );
            assert!(
                !content.contains(expect_call),
                "expect found in {file_name}"
            );
            assert!(!content.contains(panic_macro), "panic found in {file_name}");
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden_jargon = [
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
        "RFC",
        "ADR",
        "JSON",
        "DSP",
        "Divisi",
        "CC1",
        "CC11",
    ];
    let mut seen = BTreeSet::new();
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "copy must contain Simplified Chinese: {entry}"
        );
        for term in forbidden_jargon {
            assert!(
                !entry.contains(term),
                "forbidden jargon `{term}` in copy: {entry}"
            );
        }
        seen.insert(entry);
    }
    assert_eq!(seen.len(), UI_COPY_CATALOG.len());
}

#[test]
fn copy_formatters_handle_normal_and_non_finite_values() {
    assert_eq!(format_conflict_badge(0), "配器无冲突");
    assert_eq!(format_conflict_badge(5), "冲突 5 项");
    assert_eq!(format_percent_norm(0.75), "75%");
    assert_eq!(format_percent_norm(f32::NAN), "0%");
    assert_eq!(format_percent_norm(f32::INFINITY), "0%");
    assert_eq!(format_decay_seconds(0.0), "0.6秒");
    assert_eq!(format_decay_seconds(1.0), "4.0秒");
    assert_eq!(format_decay_seconds(f32::NAN), "0.6秒");
    assert_eq!(
        format_divisi_alloc("二分声部", 16, 2),
        "二分声部 · 16人/2部"
    );
    assert_eq!(format_divisi_alloc("全员齐奏", 8, 0), "全员齐奏 · 8人/1部");
    assert_eq!(zone_status_label_zh(0), "安全音域");
    assert_eq!(zone_status_label_zh(1), "音域警示");
    assert_eq!(zone_status_label_zh(2), "音域越界");
    assert_eq!(conflict_severity_label_zh(0), "提示");
    assert_eq!(conflict_severity_label_zh(1), "警示");
    assert_eq!(conflict_severity_label_zh(2), "越界");
    assert_eq!(next_preset_name_zh(PRESET_NAMES_ZH[0]), PRESET_NAMES_ZH[1]);
    assert_eq!(next_preset_name_zh("未知编制"), PRESET_NAMES_ZH[0]);
}

#[test]
fn all_four_themes_pass_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let colors = OrchestralConductorColors::for_theme(theme_id);
        assert_eq!(colors.theme_id, theme_id);

        let min_text_ratio = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };
        assert!(contrast_ratio(colors.text_primary, colors.canvas_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.panel_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.card_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= 4.5);

        let mut distinct = BTreeSet::new();
        for c in [colors.curve_cc1, colors.curve_cc11, colors.status_error] {
            distinct.insert((c.r, c.g, c.b));
        }
        assert!(distinct.len() >= 2);
    }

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
fn full_load_primitive_budget_within_limit_all_four_themes() {
    let state = OrchestralConductorUiState::demo_full_load();
    assert_eq!(state.divisi_rows.len(), MAX_VISIBLE_DIVISI_ROWS);
    assert_eq!(state.conflicts.len(), MAX_VISIBLE_CONFLICT_CARDS);

    for theme_id in DawThemeId::ALL {
        let theme = StudioThemeTokens::for_theme(theme_id);
        for (w, h) in [(1280.0f32, 800.0f32), (1024.0f32, 720.0f32)] {
            let mut cmds = Vec::new();
            let stats = OrchestralConductorView::render_with_stats(
                &mut cmds,
                Rect::new(0.0, 0.0, w, h),
                theme,
                &state,
            );
            assert!(stats.total_primitives > 100);
            assert!(stats.total_primitives <= ORCHESTRAL_CONDUCTOR_MAX_PRIMITIVES);
            assert_eq!(stats.total_primitives, cmds.len());
            assert!(
                stats.total_primitives + ORCHESTRAL_STAGE_MAX_PRIMITIVES
                    <= ORCHESTRAL_COMBINED_MAX_PRIMITIVES
            );

            let via_api = render_orchestral_conductor_panel(&state, theme_id, w, h);
            assert_eq!(via_api.len(), cmds.len());
        }
    }
}

#[test]
fn render_empty_state_stays_clean_and_within_budget() {
    let state = OrchestralConductorUiState {
        active_preset_name_zh: PRESET_NAMES_ZH[0].to_string(),
        cc1_dynamics: 0.5,
        cc11_expression: 0.5,
        vibrato_depth: 0.2,
        cc1_history: [0.5; 32],
        cc11_history: [0.5; 32],
        divisi_rows: Vec::new(),
        conflicts: Vec::new(),
        mic_faders: ConductorMicFadersVm::default(),
        selected_conflict_index: None,
    };
    let cmds = render_orchestral_conductor_panel(&state, DawThemeId::Dark, 960.0, 640.0);
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= ORCHESTRAL_CONDUCTOR_MAX_PRIMITIVES);
}

#[test]
fn render_sanitizes_non_finite_viewport_and_state_values() {
    let mut state = OrchestralConductorUiState::demo_full_load();
    state.cc1_dynamics = f32::NAN;
    state.cc11_expression = f32::INFINITY;
    state.vibrato_depth = f32::NEG_INFINITY;
    state.cc1_history[0] = f32::NAN;
    state.cc11_history[31] = f32::INFINITY;
    state.mic_faders.close_norm = f32::NAN;
    state.mic_faders.hall_decay_norm = f32::INFINITY;

    let cmds =
        render_orchestral_conductor_panel(&state, DawThemeId::WarmAnalog, f32::NAN, f32::INFINITY);
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= ORCHESTRAL_CONDUCTOR_MAX_PRIMITIVES);
}

#[test]
fn rendered_text_commands_contain_only_natural_chinese_and_no_jargon() {
    let state = OrchestralConductorUiState::demo_full_load();
    let cmds = render_orchestral_conductor_panel(&state, DawThemeId::Dark, 1280.0, 800.0);
    let mut text_count = 0usize;
    for cmd in &cmds {
        if let Draw2dCommand::Text { text, .. } = cmd {
            text_count += 1;
            assert!(!text.contains("ORCH-W"));
            assert!(!text.contains("Draw2d"));
            assert!(!text.contains("Divisi"));
            assert!(!text.contains("CC1"));
            assert!(!text.contains("NaN"));
        }
    }
    assert!(text_count >= 40);
}

#[test]
fn hit_test_auto_divisi_and_preset_buttons() {
    let state = OrchestralConductorUiState::demo_full_load();
    let layout = OrchestralConductorLayoutMetrics::compute(Rect::new(0.0, 0.0, 1280.0, 800.0));

    let auto_cx =
        layout.auto_divisi_button_rect.origin.x + layout.auto_divisi_button_rect.size.x * 0.5;
    let auto_cy =
        layout.auto_divisi_button_rect.origin.y + layout.auto_divisi_button_rect.size.y * 0.5;
    assert_eq!(
        hit_test_conductor_panel(&state, auto_cx, auto_cy, 1280.0, 800.0),
        Some(OrchestralConductorAction::TriggerAutoDivisi)
    );

    let preset_cx = layout.preset_button_rect.origin.x + layout.preset_button_rect.size.x * 0.5;
    let preset_cy = layout.preset_button_rect.origin.y + layout.preset_button_rect.size.y * 0.5;
    assert_eq!(
        hit_test_conductor_panel(&state, preset_cx, preset_cy, 1280.0, 800.0),
        Some(OrchestralConductorAction::SelectPreset(
            PRESET_NAMES_ZH[3].to_string()
        ))
    );
}

#[test]
fn hit_test_macro_expression_sliders() {
    let state = OrchestralConductorUiState::demo_full_load();
    let layout = OrchestralConductorLayoutMetrics::compute(Rect::new(0.0, 0.0, 1280.0, 800.0));

    let s0 = layout.macro_slider_rects[0];
    let action = hit_test_conductor_panel(
        &state,
        s0.origin.x + s0.size.x * 0.25,
        s0.origin.y + s0.size.y * 0.5,
        1280.0,
        800.0,
    );
    match action {
        Some(OrchestralConductorAction::SetMacroExpression { cc1, .. }) => {
            assert!((cc1 - 0.25).abs() < 0.02);
        }
        other => panic!("unexpected macro slider hit: {other:?}"),
    }

    let s2 = layout.macro_slider_rects[2];
    let action_vib = hit_test_conductor_panel(
        &state,
        s2.origin.x + s2.size.x * 0.8,
        s2.origin.y + s2.size.y * 0.5,
        1280.0,
        800.0,
    );
    match action_vib {
        Some(OrchestralConductorAction::SetMacroExpression { vibrato, .. }) => {
            assert!((vibrato - 0.8).abs() < 0.02);
        }
        other => panic!("unexpected vibrato slider hit: {other:?}"),
    }
}

#[test]
fn hit_test_mic_faders_all_five_channels() {
    let state = OrchestralConductorUiState::demo_full_load();
    let layout = OrchestralConductorLayoutMetrics::compute(Rect::new(0.0, 0.0, 1280.0, 800.0));

    for (ch, &track) in layout.mic_track_rects.iter().enumerate() {
        let x = track.origin.x + track.size.x * 0.5;
        let y = track.origin.y + track.size.y * 0.2;
        let hit = hit_test_conductor_panel(&state, x, y, 1280.0, 800.0);
        match hit {
            Some(OrchestralConductorAction::SetMicFader {
                channel,
                value_norm,
            }) => {
                assert_eq!(channel, ch as u8);
                assert!((value_norm - 0.8).abs() < 0.02);
            }
            other => panic!("unexpected mic fader hit for channel {ch}: {other:?}"),
        }
    }
}

#[test]
fn hit_test_conflict_cards_and_non_finite_pointer_rejected() {
    let state = OrchestralConductorUiState::demo_full_load();
    let layout = OrchestralConductorLayoutMetrics::compute(Rect::new(0.0, 0.0, 1280.0, 800.0));

    let x = layout.conflict_list_rect.origin.x + 20.0;
    let y = layout.conflict_list_rect.origin.y + 8.0;
    assert_eq!(
        hit_test_conductor_panel(&state, x, y, 1280.0, 800.0),
        Some(OrchestralConductorAction::FocusConflict(0))
    );

    assert_eq!(
        hit_test_conductor_panel(&state, f32::NAN, 100.0, 1280.0, 800.0),
        None
    );
    assert_eq!(
        hit_test_conductor_panel(&state, -50.0, -50.0, 1280.0, 800.0),
        None
    );
}

#[test]
fn apply_actions_update_state_deterministically() {
    let mut state = OrchestralConductorUiState::demo_full_load();

    apply_conductor_action(
        &mut state,
        &OrchestralConductorAction::SelectPreset(PRESET_NAMES_ZH[0].to_string()),
    );
    assert_eq!(state.active_preset_name_zh, PRESET_NAMES_ZH[0]);

    apply_conductor_action(
        &mut state,
        &OrchestralConductorAction::SetMacroExpression {
            cc1: 0.91,
            cc11: 0.63,
            vibrato: 0.35,
        },
    );
    assert!((state.cc1_dynamics - 0.91).abs() < 1e-6);
    assert!((state.cc11_expression - 0.63).abs() < 1e-6);
    assert!((state.vibrato_depth - 0.35).abs() < 1e-6);
    assert!((state.cc1_history[31] - 0.91).abs() < 1e-6);
    assert!((state.cc11_history[31] - 0.63).abs() < 1e-6);

    apply_conductor_action(
        &mut state,
        &OrchestralConductorAction::SetMicFader {
            channel: 1,
            value_norm: 0.94,
        },
    );
    assert!((state.mic_faders.decca_tree_norm - 0.94).abs() < 1e-6);

    apply_conductor_action(&mut state, &OrchestralConductorAction::FocusConflict(3));
    assert_eq!(state.selected_conflict_index, Some(3));

    apply_conductor_action(&mut state, &OrchestralConductorAction::TriggerAutoDivisi);
    let cb = state
        .divisi_rows
        .iter()
        .find(|r| r.section_id == "cb")
        .expect("contrabass row");
    assert_eq!(cb.active_sub_parts, 2);
}

#[test]
fn offscreen_render_visual_smoke_dark_and_light() {
    let mut pair = Vec::new();
    for theme_id in [DawThemeId::Dark, DawThemeId::Light] {
        let app = ConductorPanelTestApp {
            state: OrchestralConductorUiState::demo_full_load(),
            theme_id,
            width: 1280.0,
            height: 800.0,
        };
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 800) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render orchestral conductor frame");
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
        pair.push(img);
    }

    if pair.len() == 2 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(pair[0].diff_region_ratio(&pair[1], full_rect, 4) > 0.15);
    }
}
