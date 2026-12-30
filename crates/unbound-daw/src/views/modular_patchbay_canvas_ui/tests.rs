use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::modular_patchbay_canvas_ui::copy::{
    UI_COPY_CATALOG, format_hp_badge_zh, format_rack_summary_zh, format_scope_stats_zh,
};
use crate::views::modular_patchbay_canvas_ui::render::{
    KEY_MODULAR_PATCHBAY_CANVAS, KEY_MODULAR_PATCHBAY_ROOT, build_modular_patchbay_commands,
    build_modular_patchbay_commands_with_stats, build_modular_patchbay_view, handle_pointer_event,
};
use crate::views::modular_patchbay_canvas_ui::state::{
    CABLE_BEZIER_SEGMENTS, CableVisualState, MODULAR_PATCHBAY_MAX_PRIMITIVES,
    ModularPatchbayIntent, ModularPatchbayLayout, ModularPatchbayState, PointerPhase, SignalDomain,
    apply_intent, compute_cable_bezier_points, hit_test_cable, hit_test_module, hit_test_port,
};
use crate::views::modular_patchbay_canvas_ui::theme_bridge::ModularPatchbayColors;
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

struct ModularPatchbayTestApp {
    state: ModularPatchbayState,
    width: f32,
    height: f32,
}

impl ModularPatchbayTestApp {
    fn new(state: ModularPatchbayState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for ModularPatchbayTestApp {
    type State = ModularPatchbayState;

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
        build_modular_patchbay_view(state, Vec2::new(self.width, self.height), builder);
    }
}

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/modular_patchbay_canvas_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read modular_patchbay_canvas_ui dir");
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

#[test]
fn source_hygiene_guard() {
    let files = source_files();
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
    let todo_macro = concat!("to", "do!(");
    let unimpl_macro = concat!("unimple", "mented!(");
    let hardcoded_rgba = concat!("Draw2d", "Color::", "Rgba");
    let color_ctor_from = concat!("from_", "rgba");
    let color_ctor_new = concat!("Rgba8", "::new(");
    let color_ctor_rgb = concat!("Rgba8", "::rgb(");

    for path in files {
        let content = fs::read_to_string(&path).expect("read source file");
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        assert!(
            !content.contains(line_comment),
            "line comment in {file_name}"
        );
        assert!(
            !content.contains(block_comment),
            "block comment in {file_name}"
        );
        assert!(
            !content.contains(unsafe_kw),
            "forbidden keyword {unsafe_kw} in {file_name}"
        );
        assert!(
            !content.contains(extern_kw),
            "forbidden keyword {extern_kw} in {file_name}"
        );
        assert!(
            !content.contains(hash_map),
            "forbidden collection {hash_map} in {file_name}"
        );
        assert!(
            !content.contains(hash_set),
            "forbidden collection {hash_set} in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba),
            "hardcoded color {hardcoded_rgba} in {file_name}"
        );
        assert!(
            !content.contains(color_ctor_from),
            "hardcoded color ctor {color_ctor_from} in {file_name}"
        );
        assert!(
            !content.contains(color_ctor_new),
            "hardcoded color ctor {color_ctor_new} in {file_name}"
        );
        assert!(
            !content.contains(color_ctor_rgb),
            "hardcoded color ctor {color_ctor_rgb} in {file_name}"
        );
        if file_name != "tests.rs" {
            assert!(!content.contains(unwrap_call), "unwrap in {file_name}");
            assert!(!content.contains(expect_call), "expect in {file_name}");
            assert!(!content.contains(panic_macro), "panic in {file_name}");
            assert!(!content.contains(todo_macro), "todo in {file_name}");
            assert!(
                !content.contains(unimpl_macro),
                "unimplemented in {file_name}"
            );
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden = [
        "TODO",
        "FIXME",
        "MODULAR",
        "RFC",
        "Draw2dCommand",
        "OffscreenTestHarness",
        "StudioThemeTokens",
        "VCV",
        "Eurorack",
        "VCO",
        "VCF",
        "ADSR",
        "LFO",
        "VCA",
        "PitchVOct",
        "CvBipolar",
        "CvUnipolar",
        "Gate",
        "Trigger",
        "Audio",
        concat!("un", "wrap"),
        concat!("pa", "nic"),
        concat!("Hash", "Map"),
    ];
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
            "copy entry must contain Chinese characters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "forbidden jargon {token} found in copy entry: {entry}"
            );
        }
    }

    assert!(format_rack_summary_zh(7, 11, 1).contains("模块 7"));
    assert!(format_scope_stats_zh(0.84, 0.52).contains("峰值 0.84"));
    assert_eq!(format_hp_badge_zh(24), "24 格");
}

#[test]
fn all_four_themes_wcag_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let colors = ModularPatchbayColors::for_theme(theme_id);
        let min_body = theme_id.min_body_contrast_ratio();
        let text_on_panel = contrast_ratio(colors.text_primary, colors.panel_bg);
        let text_on_rail = contrast_ratio(colors.text_primary, colors.rack_rail_bg);
        let text_on_canvas = contrast_ratio(colors.text_primary, colors.canvas_bg);
        let accent_on_canvas = contrast_ratio(colors.accent_primary, colors.canvas_bg);
        let success_on_panel = contrast_ratio(colors.status_success, colors.panel_bg);
        let warn_on_panel = contrast_ratio(colors.status_warning, colors.panel_bg);
        let err_on_panel = contrast_ratio(colors.status_error, colors.panel_bg);

        assert!(
            text_on_panel >= min_body,
            "text_on_panel failed for {theme_id:?}: {text_on_panel} < {min_body}"
        );
        assert!(
            text_on_rail >= min_body,
            "text_on_rail failed for {theme_id:?}: {text_on_rail} < {min_body}"
        );
        assert!(
            text_on_canvas >= min_body,
            "text_on_canvas failed for {theme_id:?}: {text_on_canvas} < {min_body}"
        );
        assert!(
            accent_on_canvas >= 3.0,
            "accent_on_canvas failed for {theme_id:?}: {accent_on_canvas}"
        );
        assert!(
            success_on_panel >= 3.0,
            "success_on_panel failed for {theme_id:?}: {success_on_panel}"
        );
        assert!(
            warn_on_panel >= 3.0,
            "warn_on_panel failed for {theme_id:?}: {warn_on_panel}"
        );
        assert!(
            err_on_panel >= 3.0,
            "err_on_panel failed for {theme_id:?}: {err_on_panel}"
        );
    }
}

#[test]
fn signal_domain_color_mapping_all_themes() {
    for theme_id in DawThemeId::ALL {
        let colors = ModularPatchbayColors::for_theme(theme_id);
        for domain in SignalDomain::ALL {
            let c = colors.signal_color(domain);
            let _d = ModularPatchbayColors::draw2d(c);
            assert!(c.a > 0, "signal domain {domain:?} must be opaque");
        }
        assert_ne!(
            colors.signal_color(SignalDomain::Audio),
            colors.signal_color(SignalDomain::PitchVOct)
        );
        assert_ne!(
            colors.signal_color(SignalDomain::Gate),
            colors.signal_color(SignalDomain::CvBipolar)
        );
    }
}

#[test]
fn cable_bezier_geometry_and_hit_testing() {
    let start = Vec2::new(140.0, 260.0);
    let end = Vec2::new(620.0, 260.0);
    let pts = compute_cable_bezier_points(start, end, 1.0, CABLE_BEZIER_SEGMENTS);
    assert_eq!(pts.len(), CABLE_BEZIER_SEGMENTS + 1);
    assert!((pts[0].x - start.x).abs() < 1e-3);
    assert!((pts[0].y - start.y).abs() < 1e-3);
    let last = pts[pts.len() - 1];
    assert!((last.x - end.x).abs() < 1e-3);
    assert!((last.y - end.y).abs() < 1e-3);
    let mid = pts[pts.len() / 2];
    assert!(
        mid.y > start.y + 50.0,
        "gravity sag must droop midpoint downward: mid.y={}",
        mid.y
    );

    let viewport = Vec2::new(1280.0, 800.0);
    let state = ModularPatchbayState::eurorack_showcase(DawThemeId::Dark);
    let layout = ModularPatchbayLayout::compute(viewport, &state);
    let p_start = layout.port_center(1, 13).expect("vco audio out");
    let p_end = layout.port_center(2, 21).expect("vcf audio in");
    let cable_pts = compute_cable_bezier_points(p_start, p_end, 1.0, CABLE_BEZIER_SEGMENTS);
    let cable_mid = cable_pts[cable_pts.len() / 2];
    let mut single_cable_state = ModularPatchbayState::default_idle(DawThemeId::Dark);
    single_cable_state.cables.push(state.cables[1].clone());
    assert_eq!(
        hit_test_cable(&layout, &single_cable_state, cable_mid, 10.0),
        Some(2)
    );
    assert!(hit_test_cable(&layout, &state, cable_mid, 10.0).is_some());
    assert_eq!(hit_test_port(&layout, p_start), Some((1, 13)));
    assert_eq!(
        hit_test_module(&layout, Vec2::new(p_start.x, p_start.y - 40.0)),
        Some(1)
    );
    assert_eq!(
        hit_test_cable(&layout, &state, Vec2::new(20.0, 20.0), 8.0),
        None
    );
}

#[test]
fn interaction_state_machine_and_intents() {
    let viewport = Vec2::new(1280.0, 800.0);
    let mut state = ModularPatchbayState::eurorack_showcase(DawThemeId::Dark);
    let layout = ModularPatchbayLayout::compute(viewport, &state);
    let initial_cables = state.cables.len();

    let p_src = layout.port_center(1, 14).expect("src port");
    let p_dst = layout.port_center(5, 51).expect("dst port");

    let start = handle_pointer_event(&state, viewport, p_src, PointerPhase::Down)
        .expect("start cable drag");
    assert!(matches!(
        start,
        ModularPatchbayIntent::StartCableDrag {
            from_module: 1,
            from_port: 14,
            ..
        }
    ));
    apply_intent(&mut state, &start);
    assert!(state.drag_cable.is_some());

    let drag_move = handle_pointer_event(
        &state,
        viewport,
        Vec2::new(500.0, 480.0),
        PointerPhase::Move,
    )
    .expect("update drag");
    apply_intent(&mut state, &drag_move);
    assert_eq!(
        state.drag_cable.expect("drag exists").cursor,
        Vec2::new(500.0, 480.0)
    );

    let finish = handle_pointer_event(&state, viewport, p_dst, PointerPhase::Up)
        .expect("complete cable drag");
    apply_intent(&mut state, &finish);
    assert!(state.drag_cable.is_none());
    assert_eq!(state.cables.len(), initial_cables + 1);

    let new_cable_id = state.selected_cable.expect("new cable selected");
    assert_eq!(
        state
            .cables
            .iter()
            .find(|c| c.cable_id == new_cable_id)
            .expect("cable")
            .visual_state,
        CableVisualState::Selected
    );

    apply_intent(
        &mut state,
        &ModularPatchbayIntent::RemoveCable(new_cable_id),
    );
    assert_eq!(state.cables.len(), initial_cables);

    apply_intent(
        &mut state,
        &ModularPatchbayIntent::MoveModulePreview {
            module_id: 2,
            target_row: 0,
            target_hp_offset: 30,
        },
    );
    assert!(state.module_move_preview.is_some());
    apply_intent(&mut state, &ModularPatchbayIntent::CommitModuleMove(2));
    assert!(state.module_move_preview.is_none());

    apply_intent(
        &mut state,
        &ModularPatchbayIntent::AdjustKnob {
            module_id: 1,
            knob_id: 1,
            normalized: 0.92,
        },
    );
    assert!(
        (state.modules[0].knobs[0].normalized - 0.92).abs() < 1e-4,
        "knob updated"
    );

    let fb_before = state.highlight_feedback_edges;
    apply_intent(&mut state, &ModularPatchbayIntent::ToggleFeedbackHighlight);
    assert_ne!(state.highlight_feedback_edges, fb_before);
}

#[test]
fn full_load_primitive_budget_four_themes_two_resolutions() {
    let viewports = [Vec2::new(1280.0, 800.0), Vec2::new(1024.0, 720.0)];

    for theme_id in DawThemeId::ALL {
        let states = [
            ModularPatchbayState::default_idle(theme_id),
            ModularPatchbayState::eurorack_showcase(theme_id),
            ModularPatchbayState::full_load_stress_showcase(theme_id),
        ];
        for state in &states {
            for viewport in viewports {
                let (cmds, stats) =
                    build_modular_patchbay_commands_with_stats(state, viewport, theme_id);
                let direct_cmds = build_modular_patchbay_commands(state, viewport, theme_id);
                assert_eq!(cmds.len(), direct_cmds.len());
                assert_eq!(cmds.len(), stats.total_primitives);
                assert!(
                    stats.total_primitives <= MODULAR_PATCHBAY_MAX_PRIMITIVES,
                    "primitive budget exceeded for {theme_id:?} @ {viewport:?}: {}",
                    stats.total_primitives
                );
                assert!(stats.total_primitives >= 120);
            }
        }
    }
}

#[test]
fn offscreen_render_visual_acceptance() {
    let capture_dir = std::env::var_os("MODULAR_PATCHBAY_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create modular patchbay capture dir");
    }

    let cases = [
        (
            "modular_patchbay_dark_1280x800",
            DawThemeId::Dark,
            ModularPatchbayState::eurorack_showcase(DawThemeId::Dark),
        ),
        (
            "modular_patchbay_light_1280x800",
            DawThemeId::Light,
            ModularPatchbayState::eurorack_showcase(DawThemeId::Light),
        ),
        (
            "modular_patchbay_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
            ModularPatchbayState::eurorack_showcase(DawThemeId::WarmAnalog),
        ),
        (
            "modular_patchbay_high_contrast_1280x800",
            DawThemeId::HighContrast,
            ModularPatchbayState::eurorack_showcase(DawThemeId::HighContrast),
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id, state) in cases {
        let app = ModularPatchbayTestApp::new(state, 1280.0, 800.0);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 800) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render modular patchbay frame");

        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_MODULAR_PATCHBAY_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_MODULAR_PATCHBAY_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save modular patchbay png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
    }
}
