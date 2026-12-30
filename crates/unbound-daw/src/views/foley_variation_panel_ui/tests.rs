use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;

use crate::views::foley_variation_panel_ui::batch_matrix::{
    BatchMatrixLayoutMetrics, MAX_BATCH_MATRIX_PRIMITIVES, build_batch_matrix_draw_commands,
    hit_test_batch_matrix,
};
use crate::views::foley_variation_panel_ui::copy::{
    COPY_UCS_PRESETS, UI_COPY_CATALOG, format_batch_count_label, format_lufs_readout,
    format_seed_badge, format_spread_readout, format_true_peak_readout, format_variation_index,
    verdict_label_zh,
};
use crate::views::foley_variation_panel_ui::randomizer_controls::{
    MAX_RANDOMIZER_PRIMITIVES, RandomizerLayoutMetrics, build_randomizer_draw_commands,
    hit_test_randomizer_controls,
};
use crate::views::foley_variation_panel_ui::render::{
    build_foley_variation_panel_view, count_foley_variation_panel_primitives,
    hit_test_foley_variation_panel,
};
use crate::views::foley_variation_panel_ui::state::{
    FOLEY_TIMELINE_BUDGET_RESERVE, FOLEY_VARIATION_PANEL_MAX_PRIMITIVES,
    FOLEY_WORKBENCH_COMBINED_MAX_PRIMITIVES, FoleyVariationPanelAction, FoleyVariationPanelState,
    VariationMatrixCellVm,
};
use crate::views::foley_variation_panel_ui::theme_bridge::FoleyVariationColors;
use crate::views::foley_variation_panel_ui::ucs_selector::{
    MAX_UCS_SELECTOR_PRIMITIVES, UcsSelectorLayoutMetrics, build_ucs_selector_draw_commands,
    hit_test_ucs_selector,
};
use crate::views::studio_theme::contrast::{audit_theme_tokens, contrast_ratio};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn make_max_load_state(theme_id: DawThemeId) -> FoleyVariationPanelState {
    let variations = (0u16..32)
        .map(|idx| VariationMatrixCellVm {
            variation_index: idx,
            filename_short: format!("v{:02}", idx + 1),
            lufs_value: -16.5 + (idx % 5) as f32 * 0.25,
            true_peak_dbtp: -1.6 + (idx % 4) as f32 * 0.2,
            verdict_code: (idx % 3) as u8,
            is_playing: idx == 3,
            selected: idx == 3,
        })
        .collect();
    FoleyVariationPanelState {
        theme_id,
        batch_count_option: 32,
        variations,
        ..Default::default()
    }
}

fn module_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/views/foley_variation_panel_ui")
}

#[test]
fn primitive_budget_max_load_32_variations() {
    let state = make_max_load_state(DawThemeId::Dark);
    let stats = count_foley_variation_panel_primitives(&state, 560.0, 760.0);
    assert!(stats.randomizer_primitives <= MAX_RANDOMIZER_PRIMITIVES);
    assert!(stats.ucs_selector_primitives <= MAX_UCS_SELECTOR_PRIMITIVES);
    assert!(stats.matrix_primitives <= MAX_BATCH_MATRIX_PRIMITIVES);
    assert!(stats.total_primitives <= FOLEY_VARIATION_PANEL_MAX_PRIMITIVES);
    const {
        assert!(
            FOLEY_TIMELINE_BUDGET_RESERVE + FOLEY_VARIATION_PANEL_MAX_PRIMITIVES
                <= FOLEY_WORKBENCH_COMBINED_MAX_PRIMITIVES
        );
    }
    assert!(FOLEY_TIMELINE_BUDGET_RESERVE + stats.total_primitives <= 2350);
}

struct FoleyVariationTestApp {
    state: FoleyVariationPanelState,
    width: f32,
    height: f32,
}

impl Application for FoleyVariationTestApp {
    type State = FoleyVariationPanelState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<FoleyVariationPanelAction>(ctx) {
            *state = state.apply_action(&action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_foley_variation_panel_view(state, self.width, self.height, builder);
    }
}

#[test]
fn build_view_renders_all_four_themes() {
    let out_dir = std::env::var_os("FOLEY_W5_VISUAL_DIR").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        fs::create_dir_all(dir).expect("create visual dir");
    }
    let themes = [
        (DawThemeId::Dark, "dark"),
        (DawThemeId::Light, "light"),
        (DawThemeId::WarmAnalog, "warm-analog"),
        (DawThemeId::HighContrast, "high-contrast"),
    ];
    for (theme, slug) in themes {
        let state = make_max_load_state(theme);
        let stats = count_foley_variation_panel_primitives(&state, 560.0, 760.0);
        assert!(stats.total_primitives <= FOLEY_VARIATION_PANEL_MAX_PRIMITIVES);
        let app = FoleyVariationTestApp {
            state,
            width: 560.0,
            height: 760.0,
        };
        if let Ok(mut harness) = OffscreenTestHarness::try_new(app, 560, 760) {
            harness.runtime_mut().set_theme(theme.theme_kind());
            let img = harness.render_frame(0.0).expect("render offscreen frame");
            let full_rect = unbound_app::prelude::Rect::new(0.0, 0.0, 560.0, 760.0);
            assert!(!img.region_is_uniform(full_rect));
            if let Some(dir) = &out_dir {
                let png_path = dir.join(format!("foley-variation-panel-{slug}.png"));
                img.save_png(&png_path).expect("save preview png");
            }
        }
    }
}

#[test]
fn four_themes_pass_wcag_contrast_audit() {
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    for theme in themes {
        let tokens = StudioThemeTokens::for_theme(theme);
        let report = audit_theme_tokens(tokens);
        assert!(
            report.all_passed(),
            "theme {theme:?} contrast failures: {:?}",
            report.failures()
        );
        let colors = FoleyVariationColors::for_theme(theme);
        let min_body = theme.min_body_contrast_ratio();
        assert!(contrast_ratio(colors.text_primary, colors.panel_bg) >= min_body);
        assert!(contrast_ratio(colors.text_primary, colors.card_bg) >= min_body);
        assert!(contrast_ratio(colors.text_on_accent, colors.accent_primary) >= min_body);
        assert!(contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= min_body);
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        "ADR",
        "Issue",
        "PR",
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
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        for term in forbidden {
            assert!(!entry.contains(term), "forbidden term {term} in {entry}");
        }
    }
    assert_eq!(verdict_label_zh(0), "达标");
    assert_eq!(verdict_label_zh(1), "临界");
    assert_eq!(verdict_label_zh(2), "超标");
    assert_eq!(format_batch_count_label(8), "8 组");
    assert_eq!(format_batch_count_label(16), "16 组");
    assert_eq!(format_batch_count_label(32), "32 组");
    assert!(format_seed_badge(0x1234_5678).contains("12345678"));
    assert_eq!(format_variation_index(0), "变体 01");
    assert_eq!(format_lufs_readout(f32::NAN), "静音");
    assert_eq!(format_true_peak_readout(f32::INFINITY), "静音");
    assert_eq!(format_spread_readout(-1.0), "0.0 LU");
}

#[test]
fn static_source_hygiene_and_zero_hardcoded_rgba() {
    let dir = module_dir();
    let entries = match fs::read_dir(&dir) {
        Ok(e) => e,
        Err(err) => panic!("read_dir failed: {err}"),
    };
    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let rgba_token = ["Draw2dColor", "::", "Rgba"].concat();
    let hash_map_token = ["Hash", "Map"].concat();
    let hash_set_token = ["Hash", "Set"].concat();
    let unwrap_token = [".unwrap", "("].concat();
    let expect_token = [".expect", "("].concat();
    let panic_token = ["panic!", "("].concat();
    let unsafe_token = ["un", "safe "].concat();
    let extern_token = ["ex", "tern "].concat();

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
        assert!(!text.contains(&slash_star), "block comment in {name}");
        assert!(!text.contains(&rgba_token), "hardcoded color in {name}");
        assert!(!text.contains(&unsafe_token), "forbidden kw1 in {name}");
        assert!(!text.contains(&extern_token), "forbidden kw2 in {name}");
        assert!(!text.contains(&hash_map_token), "forbidden col1 in {name}");
        assert!(!text.contains(&hash_set_token), "forbidden col2 in {name}");
        if name != "tests.rs" {
            assert!(!text.contains(&unwrap_token), "unwrap in {name}");
            assert!(!text.contains(&expect_token), "expect in {name}");
            assert!(!text.contains(&panic_token), "panic in {name}");
        }
    }
    assert!(checked >= 8);
}

#[test]
fn randomizer_controls_hit_testing_and_draw() {
    let state = FoleyVariationPanelState::default();
    let w = 520.0;
    let h = 186.0;
    let cmds = build_randomizer_draw_commands(&state, w, h);
    assert!(cmds.len() <= MAX_RANDOMIZER_PRIMITIVES);
    let metrics = RandomizerLayoutMetrics::new(w, h);
    let b0 = metrics.control_button_rect(0);
    assert_eq!(
        hit_test_randomizer_controls(&state, w, h, b0.origin.x + 8.0, b0.origin.y + 8.0),
        Some(FoleyVariationPanelAction::ToggleLayerSeedLock)
    );
    let b1 = metrics.control_button_rect(1);
    assert_eq!(
        hit_test_randomizer_controls(&state, w, h, b1.origin.x + 8.0, b1.origin.y + 8.0),
        Some(FoleyVariationPanelAction::RerollUnlockedVariations)
    );
    let b2 = metrics.control_button_rect(2);
    assert_eq!(
        hit_test_randomizer_controls(&state, w, h, b2.origin.x + 8.0, b2.origin.y + 8.0),
        Some(FoleyVariationPanelAction::AuditionNextVariation)
    );
    let t0 = metrics.slider_track_rect(0);
    let act =
        hit_test_randomizer_controls(&state, w, h, t0.origin.x + t0.size.x * 0.25, t0.origin.y);
    assert!(matches!(
        act,
        Some(FoleyVariationPanelAction::UpdateRangeSlider { param_slot: 0, .. })
    ));
}

#[test]
fn ucs_selector_hit_testing_and_draw() {
    let state = FoleyVariationPanelState::default();
    let w = 520.0;
    let h = 136.0;
    let cmds = build_ucs_selector_draw_commands(&state, w, h);
    assert!(cmds.len() <= MAX_UCS_SELECTOR_PRIMITIVES);
    let metrics = UcsSelectorLayoutMetrics::new(w, h);
    let p0 = metrics.category_pill_rect(0);
    assert_eq!(
        hit_test_ucs_selector(&state, w, h, p0.origin.x + 6.0, p0.origin.y + 6.0),
        Some(FoleyVariationPanelAction::SelectUcsCategory(
            COPY_UCS_PRESETS[0].0.to_string()
        ))
    );
    let c2 = metrics.batch_count_rect(2);
    assert_eq!(
        hit_test_ucs_selector(&state, w, h, c2.origin.x + 6.0, c2.origin.y + 6.0),
        Some(FoleyVariationPanelAction::SelectBatchCount(32))
    );
    let exp = metrics.export_button_rect();
    assert_eq!(
        hit_test_ucs_selector(&state, w, h, exp.origin.x + 8.0, exp.origin.y + 8.0),
        Some(FoleyVariationPanelAction::TriggerBatchRenderExport)
    );
}

#[test]
fn batch_matrix_hit_testing_and_empty_state() {
    let mut state = make_max_load_state(DawThemeId::WarmAnalog);
    let w = 520.0;
    let h = 340.0;
    let cmds = build_batch_matrix_draw_commands(&state, w, h);
    assert!(cmds.len() <= MAX_BATCH_MATRIX_PRIMITIVES);
    let metrics = BatchMatrixLayoutMetrics::new(w, h, 32);
    let c5 = metrics.cell_rect(5);
    assert_eq!(
        hit_test_batch_matrix(&state, w, h, c5.origin.x + 6.0, c5.origin.y + 6.0),
        Some(FoleyVariationPanelAction::AuditionVariationIndex(5))
    );
    state.variations.clear();
    let empty_cmds = build_batch_matrix_draw_commands(&state, w, h);
    assert_eq!(empty_cmds.len(), 3);
}

#[test]
fn state_apply_action_and_panel_hit_test_routing() {
    let state = FoleyVariationPanelState::default();
    let locked = state.apply_action(&FoleyVariationPanelAction::ToggleLayerSeedLock);
    assert!(locked.layer_seed_locked);
    let rerolled = locked.apply_action(&FoleyVariationPanelAction::RerollUnlockedVariations);
    assert_ne!(rerolled.master_seed, locked.master_seed);
    let next_aud = rerolled.apply_action(&FoleyVariationPanelAction::AuditionNextVariation);
    assert!(next_aud.variations[1].is_playing);
    let chosen = next_aud.apply_action(&FoleyVariationPanelAction::AuditionVariationIndex(4));
    assert!(chosen.variations[4].selected);
    let cat = chosen.apply_action(&FoleyVariationPanelAction::SelectUcsCategory(
        "EXPL".to_string(),
    ));
    assert!(cat.full_filename_preview.starts_with("EXPL-"));
    let count = cat.apply_action(&FoleyVariationPanelAction::SelectBatchCount(8));
    assert_eq!(count.visible_variation_count(), 8);
    let ranged = count.apply_action(&FoleyVariationPanelAction::UpdateRangeSlider {
        param_slot: 1,
        min_norm: 0.7,
        max_norm: 0.3,
    });
    assert!((ranged.gain_range.min_norm - 0.3).abs() < 1e-5);
    assert!((ranged.gain_range.max_norm - 0.7).abs() < 1e-5);
    assert_eq!(
        hit_test_foley_variation_panel(&state, 560.0, 760.0, 2.0, 100.0),
        None
    );
}
