use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;

use crate::views::expression_map_matrix_ui::copy::{
    UI_COPY_CATALOG, format_cc_percent, format_lookahead_readout, format_midi_note_name,
    format_smooth_ms,
};
use crate::views::expression_map_matrix_ui::render::{
    MatrixWorkspaceLayout, build_expression_map_matrix_draw_commands,
    build_expression_map_matrix_view, count_expression_map_matrix_primitives,
    hit_test_expression_map_matrix,
};
use crate::views::expression_map_matrix_ui::state::{
    ArticulationModeKind, EXPMAP_LANE_BUDGET_RESERVE, EXPMAP_MATRIX_MAX_PRIMITIVES,
    EXPMAP_STUDIO_COMBINED_MAX_PRIMITIVES, ExpressionMapMatrixAction, ExpressionMapMatrixState,
    LookaheadUnitKind, OrchestralSectionKind, parse_expressionmap_xml,
};
use crate::views::expression_map_matrix_ui::theme::ExpressionMapMatrixColors;
use crate::views::studio_theme::contrast::{audit_theme_tokens, contrast_ratio};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn module_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/views/expression_map_matrix_ui")
}

struct ExpressionMapMatrixTestApp {
    state: ExpressionMapMatrixState,
    width: f32,
    height: f32,
}

impl Application for ExpressionMapMatrixTestApp {
    type State = ExpressionMapMatrixState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<ExpressionMapMatrixAction>(ctx) {
            *state = state.apply_action(&action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_expression_map_matrix_view(state, self.width, self.height, builder);
    }
}

#[test]
fn primitive_budget_max_load_all_themes_and_viewports() {
    for theme in DawThemeId::ALL {
        let state = ExpressionMapMatrixState::default_demo(theme);
        assert_eq!(state.presets.len(), 5);
        assert_eq!(state.presets[0].slots.len(), 8);
        for (w, h) in [(1280.0, 800.0), (1024.0, 720.0)] {
            let stats = count_expression_map_matrix_primitives(&state, w, h);
            assert!(stats.total_primitives > 100);
            assert!(
                stats.total_primitives <= EXPMAP_MATRIX_MAX_PRIMITIVES,
                "theme={theme:?} viewport={w}x{h} primitives={}",
                stats.total_primitives
            );
            assert!(
                EXPMAP_LANE_BUDGET_RESERVE + stats.total_primitives <= 2350,
                "combined primitives exceed 2350"
            );
        }
    }
    const {
        assert!(
            EXPMAP_LANE_BUDGET_RESERVE + EXPMAP_MATRIX_MAX_PRIMITIVES
                <= EXPMAP_STUDIO_COMBINED_MAX_PRIMITIVES
        );
    }
}

#[test]
fn four_themes_pass_wcag_contrast_audit() {
    for theme in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme);
        let report = audit_theme_tokens(tokens);
        assert!(
            report.all_passed(),
            "theme {theme:?} contrast failures: {:?}",
            report.failures()
        );
        let colors = ExpressionMapMatrixColors::for_theme(theme);
        let min_body = theme.min_body_contrast_ratio();
        let min_ui = theme.min_ui_contrast_ratio();
        assert!(contrast_ratio(colors.text_primary, colors.panel_bg) >= min_body);
        assert!(contrast_ratio(colors.text_primary, colors.card_bg) >= min_body);
        assert!(contrast_ratio(colors.text_on_accent, colors.accent_primary) >= min_body);
        assert!(contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= min_body);
        assert!(contrast_ratio(colors.accent_primary, colors.card_bg) >= min_ui);
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        "ADR",
        "Issue",
        "PR",
        "RFC",
        "unbound-ui",
        "unbound-webview",
        "Vulkan",
        "FFI",
        "MCP",
        "Consolidator",
        "PatchGraph",
        "BpmMilli",
        "SampleFrame",
        "PPQ",
        "EngineSnapshot",
        "ViewBuilder",
        "OffscreenTestHarness",
        "Lavapipe",
        "WinVDD",
        "EXPMAP-W5",
        "HashMap",
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        for term in forbidden {
            assert!(!entry.contains(term), "forbidden term {term} in {entry}");
        }
    }
    assert_eq!(format_midi_note_name(24), "C0");
    assert_eq!(format_midi_note_name(60), "C3");
    assert_eq!(format_lookahead_readout(85.0, 0), "-85 毫秒");
    assert_eq!(format_lookahead_readout(f64::NAN, 0), "--");
    assert_eq!(format_cc_percent(127), "127 (100%)");
    assert_eq!(format_smooth_ms(14.5), "14.5 毫秒");
    assert_eq!(format_smooth_ms(f32::INFINITY), "-- 毫秒");
}

#[test]
fn source_hygiene_guard() {
    let dir = module_dir();
    let entries = match fs::read_dir(&dir) {
        Ok(e) => e,
        Err(err) => panic!("read_dir failed: {err}"),
    };
    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();
    let rgba_token = ["Draw2dColor", "::", "Rgba"].concat();
    let hash_map_token = ["Hash", "Map"].concat();
    let hash_set_token = ["Hash", "Set"].concat();
    let unwrap_token = [".unwrap", "("].concat();
    let expect_token = [".expect", "("].concat();
    let panic_token = ["panic!", "("].concat();
    let todo_token = ["todo!", "("].concat();
    let unimpl_token = ["unimplemented!", "("].concat();
    let unsafe_token = ["un", "safe "].concat();
    let extern_token = ["ex", "tern "].concat();
    let dark_branch_a = ["is_dark", "_theme"].concat();
    let dark_branch_b = ["if ", "dark"].concat();

    let mut checked = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(err) => panic!("read_to_string failed for {name}: {err}"),
        };
        checked += 1;
        assert!(!text.contains(&slash_slash), "line comment in {name}");
        assert!(!text.contains(&slash_star), "block comment open in {name}");
        assert!(!text.contains(&star_slash), "block comment close in {name}");
        assert!(!text.contains(&rgba_token), "hardcoded color in {name}");
        assert!(!text.contains(&unsafe_token), "forbidden kw1 in {name}");
        assert!(!text.contains(&extern_token), "forbidden kw2 in {name}");
        assert!(!text.contains(&dark_branch_a), "theme branch a in {name}");
        assert!(!text.contains(&dark_branch_b), "theme branch b in {name}");
        if name != "tests.rs" {
            assert!(!text.contains(&hash_map_token), "forbidden col1 in {name}");
            assert!(!text.contains(&hash_set_token), "forbidden col2 in {name}");
            assert!(!text.contains(&unwrap_token), "unwrap in {name}");
            assert!(!text.contains(&expect_token), "expect in {name}");
            assert!(!text.contains(&panic_token), "panic in {name}");
            assert!(!text.contains(&todo_token), "todo in {name}");
            assert!(!text.contains(&unimpl_token), "unimplemented in {name}");
        }
    }
    assert!(checked >= 5);
}

#[test]
fn state_action_machine_xml_roundtrip_and_hit_testing() {
    let state = ExpressionMapMatrixState::default_demo(DawThemeId::Dark);
    let filtered_brass = state.apply_action(&ExpressionMapMatrixAction::SelectSectionFilter(Some(
        OrchestralSectionKind::Brass,
    )));
    assert_eq!(filtered_brass.filtered_preset_indices().len(), 1);
    assert_eq!(filtered_brass.selected_preset_index, 2);

    let searched = state.apply_action(&ExpressionMapMatrixAction::SetSearchQuery(
        "跳弓".to_owned(),
    ));
    assert_eq!(searched.filtered_preset_indices(), vec![0]);

    let duplicated = state.apply_action(&ExpressionMapMatrixAction::DuplicateCurrentPreset);
    assert_eq!(duplicated.presets.len(), 6);
    assert_eq!(duplicated.selected_preset_index, 5);

    let toggled_mode = duplicated.apply_action(&ExpressionMapMatrixAction::ToggleSelectedSlotMode);
    assert_eq!(
        toggled_mode.current_slot().map(|s| s.mode),
        Some(ArticulationModeKind::Attribute)
    );

    let cycled_unit =
        toggled_mode.apply_action(&ExpressionMapMatrixAction::CycleSelectedSlotLookaheadUnit);
    assert_eq!(
        cycled_unit.current_slot().map(|s| s.lookahead_unit),
        Some(LookaheadUnitKind::Samples)
    );

    let auditioned = cycled_unit.apply_action(&ExpressionMapMatrixAction::AuditionPad(2));
    assert_eq!(auditioned.selected_slot_index, 2);
    assert_eq!(auditioned.telemetry.audition_count, 2);

    let exported = auditioned.apply_action(&ExpressionMapMatrixAction::TriggerExportMap);
    assert_eq!(exported.export_count, 1);
    let parsed = parse_expressionmap_xml(&exported.last_exported_xml, 900);
    assert!(parsed.is_some());
    assert_eq!(
        parsed.map(|p| p.slots.len()),
        exported.current_preset().map(|p| p.slots.len())
    );
    let imported = exported.apply_action(&ExpressionMapMatrixAction::TriggerImportMap);
    assert_eq!(imported.import_count, 1);
    assert!(parse_expressionmap_xml("invalid xml", 1).is_none());

    let layout = MatrixWorkspaceLayout::from_viewport(1280.0, 800.0);
    let filter_btn = layout.filter_chip_rect(3);
    assert_eq!(
        hit_test_expression_map_matrix(
            &state,
            1280.0,
            800.0,
            filter_btn.origin.x + 8.0,
            filter_btn.origin.y + 8.0
        ),
        Some(ExpressionMapMatrixAction::SelectSectionFilter(Some(
            OrchestralSectionKind::Brass
        )))
    );

    let pad_btn = layout.remote_pad_rect(4);
    assert_eq!(
        hit_test_expression_map_matrix(
            &state,
            1280.0,
            800.0,
            pad_btn.origin.x + 12.0,
            pad_btn.origin.y + 12.0
        ),
        Some(ExpressionMapMatrixAction::AuditionPad(4))
    );

    let grp_cell = layout.mutex_group_cell_rect(5);
    assert_eq!(
        hit_test_expression_map_matrix(
            &state,
            1280.0,
            800.0,
            grp_cell.origin.x + 10.0,
            grp_cell.origin.y + 10.0
        ),
        Some(ExpressionMapMatrixAction::SelectMutexGroup(6))
    );

    let meter = layout.remote_meter_track_rect(1);
    let cc_hit = hit_test_expression_map_matrix(
        &state,
        1280.0,
        800.0,
        meter.origin.x + meter.size.x * 0.5,
        meter.origin.y + 5.0,
    );
    assert!(matches!(
        cc_hit,
        Some(ExpressionMapMatrixAction::SetLiveCc { controller: 11, .. })
    ));

    let mut empty_state = state.clone();
    empty_state.presets[0].slots.clear();
    let (_, empty_stats) = build_expression_map_matrix_draw_commands(&empty_state, 1024.0, 720.0);
    assert!(empty_stats.total_primitives <= EXPMAP_MATRIX_MAX_PRIMITIVES);
}

#[test]
fn offscreen_render_dark_light_two_viewports_and_capture() {
    let out_dir = std::env::var_os("EXPMAP_W5_VISUAL_DIR").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        fs::create_dir_all(dir).expect("create visual dir");
    }

    for (width, height) in [(1280u32, 800u32), (1024u32, 720u32)] {
        let mut dark_img_opt = None;
        let mut light_img_opt = None;
        for (theme, slug) in [(DawThemeId::Dark, "dark"), (DawThemeId::Light, "light")] {
            let state = ExpressionMapMatrixState::default_demo(theme);
            let app = ExpressionMapMatrixTestApp {
                state,
                width: width as f32,
                height: height as f32,
            };
            if let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) {
                harness.runtime_mut().set_theme(theme.theme_kind());
                let img = harness.render_frame(0.0).expect("render offscreen frame");
                let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
                assert!(!img.region_is_uniform(full_rect));
                if let Some(dir) = &out_dir {
                    let png_path =
                        dir.join(format!("expression_map_matrix_{slug}_{width}x{height}.png"));
                    img.save_png(&png_path).expect("save visual png");
                }
                if theme == DawThemeId::Dark {
                    dark_img_opt = Some(img);
                } else {
                    light_img_opt = Some(img);
                }
            }
        }
        if let (Some(dark_img), Some(light_img)) = (dark_img_opt, light_img_opt) {
            let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
            assert!(dark_img.diff_region_ratio(&light_img, full_rect, 4) > 0.05);
        }
    }

    for theme in [DawThemeId::WarmAnalog, DawThemeId::HighContrast] {
        let state = ExpressionMapMatrixState::default_demo(theme);
        let app = ExpressionMapMatrixTestApp {
            state,
            width: 1280.0,
            height: 800.0,
        };
        if let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 800) {
            harness.runtime_mut().set_theme(theme.theme_kind());
            let img = harness.render_frame(0.0).expect("render extra theme frame");
            let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
            assert!(!img.region_is_uniform(full_rect));
        }
    }
}
