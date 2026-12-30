use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw_audio::ModularEngineTelemetry;
use unbound_daw_core::modular_patch_graph::compile_patch_plan;
use unbound_ui::math::{Rect, Vec2};

use crate::views::modular_macro_browser_ui::{
    MODULAR_MACRO_BROWSER_MAX_PRIMITIVES, ModularMacroBrowserAction, ModularMacroBrowserView,
};
use crate::views::modular_patchbay_canvas_ui::{
    MODULAR_PATCHBAY_MAX_PRIMITIVES, ModularPatchbayIntent,
    build_modular_patchbay_commands_with_stats,
};
use crate::views::modular_studio_view::render::{
    KEY_MODULAR_STUDIO_ROOT, build_modular_studio_view_with_stats,
};
use crate::views::modular_studio_view::state::{
    MODULAR_STUDIO_COMBINED_BUDGET, ModularStudioState,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

struct ModularStudioTestApp {
    state: ModularStudioState,
    width: f32,
    height: f32,
    last_total_primitives: usize,
}

impl ModularStudioTestApp {
    fn new(state: ModularStudioState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
            last_total_primitives: 0,
        }
    }
}

impl Application for ModularStudioTestApp {
    type State = ModularStudioState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let stats = build_modular_studio_view_with_stats(
            state,
            Vec2::new(self.width, self.height),
            builder,
        );
        self.last_total_primitives = stats.total_primitives;
    }
}

#[test]
fn source_hygiene_guard() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/modular_studio_view");
    let mut files = Vec::new();
    for entry in fs::read_dir(&dir).expect("read modular_studio_view dir") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    assert_eq!(files.len(), 4);

    let line_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let unsafe_kw = concat!("un", "safe ");
    let extern_kw = concat!("ex", "tern ");
    let hash_map = concat!("Hash", "Map");
    let hash_set = concat!("Hash", "Set");
    let hardcoded_rgba = concat!("Draw2d", "Color::", "Rgba");
    let unwrap_call = concat!(".un", "wrap(");
    let expect_call = concat!(".ex", "pect(");
    let panic_macro = concat!("pa", "nic!(");

    for path in files {
        let content = fs::read_to_string(&path).expect("read source");
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        assert!(!content.contains(line_comment), "line comment in {name}");
        assert!(!content.contains(block_comment), "block comment in {name}");
        assert!(!content.contains(unsafe_kw), "forbidden kw in {name}");
        assert!(!content.contains(extern_kw), "forbidden ext in {name}");
        assert!(!content.contains(hash_map), "forbidden map in {name}");
        assert!(!content.contains(hash_set), "forbidden set in {name}");
        assert!(
            !content.contains(hardcoded_rgba),
            "hardcoded rgba in {name}"
        );
        if name != "tests.rs" {
            assert!(!content.contains(unwrap_call), "forbidden unwrap in {name}");
            assert!(!content.contains(expect_call), "forbidden expect in {name}");
            assert!(!content.contains(panic_macro), "forbidden panic in {name}");
        }
    }
}

#[test]
fn combined_primitive_budget_strictly_under_2350_all_themes() {
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let viewports = [Vec2::new(1680.0, 860.0), Vec2::new(1288.0, 720.0)];

    for theme_id in themes {
        for vp in viewports {
            let state = ModularStudioState::new(theme_id);
            let left_w = ((vp.x - 8.0) * 0.58).clamp(640.0, (vp.x - 8.0 - 640.0).max(640.0));
            let right_w = (vp.x - left_w - 8.0).max(640.0);
            let (_, pb_stats) = build_modular_patchbay_commands_with_stats(
                &state.patchbay,
                Vec2::new(left_w, vp.y),
                theme_id,
            );
            let mut browser_cmds = Vec::new();
            let br_stats = ModularMacroBrowserView::render_with_stats(
                &mut browser_cmds,
                Rect::new(0.0, 0.0, right_w, vp.y),
                StudioThemeTokens::for_theme(theme_id),
                &state.macro_browser,
            );
            let total = pb_stats.total_primitives + br_stats.total_primitives;
            assert!(
                pb_stats.total_primitives <= MODULAR_PATCHBAY_MAX_PRIMITIVES,
                "patchbay exceeded budget: {}",
                pb_stats.total_primitives
            );
            assert!(
                br_stats.total_primitives <= MODULAR_MACRO_BROWSER_MAX_PRIMITIVES,
                "browser exceeded budget: {}",
                br_stats.total_primitives
            );
            assert!(
                total <= MODULAR_STUDIO_COMBINED_BUDGET,
                "combined exceeded 2350: {total}"
            );
            assert!(total <= 2400);
            assert!(total > 0);
        }
    }
}

#[test]
fn cross_panel_interaction_and_telemetry_sync() {
    let mut studio = ModularStudioState::new(DawThemeId::Dark);
    studio.apply_patchbay_intent(ModularPatchbayIntent::SelectModule(1));
    studio.apply_browser_action(&ModularMacroBrowserAction::SetMacroValue {
        slot_index: 0,
        value_norm: 0.72,
    });
    assert!((studio.macro_browser.macros[0].value_norm - 0.72).abs() < 1e-4);

    let mut telemetry = ModularEngineTelemetry::initial();
    telemetry.active = true;
    telemetry.total_frames_processed = 512;
    telemetry.macro_values[0] = 0.65;
    telemetry.scope_preview[0] = 0.5;
    telemetry.scope_preview[1] = -0.5;
    studio.sync_telemetry(telemetry);
    assert!((studio.macro_browser.macros[0].value_norm - 0.65).abs() < 1e-4);
    assert!(studio.patchbay.scope.peak >= 0.49);

    let core_patch = studio.build_core_patch();
    let compiled = compile_patch_plan(&core_patch).expect("core patch must compile");
    assert_eq!(compiled.execution_order.len(), core_patch.modules.len());
}

#[test]
fn offscreen_render_joint_visual_acceptance() {
    let capture_dir = std::env::var_os("MODULAR_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create modular studio capture dir");
    }

    let cases = [
        ("w2_modular_studio_dark_1680x860", DawThemeId::Dark),
        ("w2_modular_studio_light_1680x860", DawThemeId::Light),
        (
            "w2_modular_studio_warm_analog_1680x860",
            DawThemeId::WarmAnalog,
        ),
        (
            "w2_modular_studio_high_contrast_1680x860",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let mut state = ModularStudioState::new(theme_id);
        let mut telemetry = ModularEngineTelemetry::initial();
        telemetry.active = true;
        telemetry.total_frames_processed = 2048;
        for (i, sample) in telemetry.scope_preview.iter_mut().enumerate() {
            let phase = (i as f32) * 0.28;
            *sample = phase.sin() * 0.72;
        }
        state.sync_telemetry(telemetry);

        let app = ModularStudioTestApp::new(state, 1680.0, 860.0);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1680, 860) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render joint modular studio frame");

        let full_rect = Rect::new(0.0, 0.0, 1680.0, 860.0);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_MODULAR_STUDIO_ROOT)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save joint modular studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        let full_rect = Rect::new(0.0, 0.0, 1680.0, 860.0);
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
    }
}
