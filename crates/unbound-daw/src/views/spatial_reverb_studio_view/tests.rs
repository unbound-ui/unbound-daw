use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw_audio::SpatialReverbEngineTelemetry;
use unbound_daw_dsp::SpatialReverbEngineMode;
use unbound_ui::math::{Rect, Vec2};

use crate::views::acoustic_room_floorplan_ui::{
    AcousticRoomFloorplanIntent, AcousticRoomFloorplanView, MAX_ACOUSTIC_FLOORPLAN_PRIMITIVES,
    WallFace, WallMaterialPreset,
};
use crate::views::ir_envelope_waterfall_ui::{
    IR_ENVELOPE_WATERFALL_MAX_PRIMITIVES, IrEnvelopeWaterfallView,
};
use crate::views::reverb_decay_console_ui::{
    ConsoleFaderId, MAX_REVERB_DECAY_CONSOLE_PRIMITIVES, ReverbDecayConsoleAction,
    ReverbDecayConsoleView,
};
use crate::views::reverb_room_designer_ui::{
    REVERB_ROOM_DESIGNER_MAX_PRIMITIVES, ReverbRoomDesignerView,
};
use crate::views::spatial_reverb_studio_view::render::{
    KEY_SPATIAL_REVERB_MODE_BAR, KEY_SPATIAL_REVERB_STUDIO_ROOT, MAX_MODE_SWITCH_BAR_PRIMITIVES,
    MODE_SWITCH_BAR_HEIGHT_PX, build_spatial_reverb_studio_view_with_stats,
    hit_test_mode_switch_bar, push_mode_switch_bar_commands,
};
use crate::views::spatial_reverb_studio_view::state::{
    SPATIAL_REVERB_STUDIO_COMBINED_BUDGET, SPATIAL_REVERB_STUDIO_HARD_CAP, SpatialReverbEngineTab,
    SpatialReverbStudioState,
};
use crate::views::studio_theme::ssot::{DawThemeId, tokens_for};

struct SpatialReverbStudioTestApp {
    state: SpatialReverbStudioState,
    width: f32,
    height: f32,
    last_total_primitives: usize,
}

impl SpatialReverbStudioTestApp {
    fn new(state: SpatialReverbStudioState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
            last_total_primitives: 0,
        }
    }
}

impl Application for SpatialReverbStudioTestApp {
    type State = SpatialReverbStudioState;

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
        let stats = build_spatial_reverb_studio_view_with_stats(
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
    let dir = manifest_dir.join("src/views/spatial_reverb_studio_view");
    let mut files = Vec::new();
    for entry in fs::read_dir(&dir).expect("read spatial_reverb_studio_view dir") {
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
fn combined_primitive_budget_strictly_under_cap_both_modes_all_themes() {
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let viewports = [Vec2::new(1680.0, 860.0), Vec2::new(1288.0, 720.0)];

    for theme_id in themes {
        let theme = tokens_for(theme_id);
        for vp in viewports {
            let mut state = SpatialReverbStudioState::new(theme_id);
            let body_h = (vp.y - MODE_SWITCH_BAR_HEIGHT_PX).max(444.0);
            let left_w = ((vp.x - 8.0) * 0.55).clamp(640.0, (vp.x - 8.0 - 640.0).max(640.0));
            let right_w = (vp.x - left_w - 8.0).max(640.0);

            let mut bar_cmds = Vec::with_capacity(MAX_MODE_SWITCH_BAR_PRIMITIVES);
            let bar_prims = push_mode_switch_bar_commands(theme, &state, vp.x, &mut bar_cmds);
            assert!(bar_prims <= MAX_MODE_SWITCH_BAR_PRIMITIVES);
            assert!(bar_prims > 0);

            let mut fp_cmds = Vec::with_capacity(512);
            let fp_stats = AcousticRoomFloorplanView::render_with_stats(
                &mut fp_cmds,
                Rect::new(0.0, 0.0, left_w, body_h),
                theme,
                &state.floorplan,
            );
            let mut dc_cmds = Vec::with_capacity(512);
            let dc_stats = ReverbDecayConsoleView::render_with_stats(
                &mut dc_cmds,
                Rect::new(0.0, 0.0, right_w, body_h),
                theme,
                &state.decay_console,
            );
            let mode1_body = fp_stats.total_primitives + dc_stats.total_primitives;
            let mode1_total = bar_prims + mode1_body;
            assert!(fp_stats.total_primitives <= MAX_ACOUSTIC_FLOORPLAN_PRIMITIVES);
            assert!(dc_stats.total_primitives <= MAX_REVERB_DECAY_CONSOLE_PRIMITIVES);
            assert!(mode1_body <= SPATIAL_REVERB_STUDIO_COMBINED_BUDGET);
            assert!(mode1_total <= 2374);
            assert!(mode1_total <= SPATIAL_REVERB_STUDIO_HARD_CAP);

            state.set_active_tab(SpatialReverbEngineTab::TrueStereoConvIr);
            let mut bar2_cmds = Vec::with_capacity(MAX_MODE_SWITCH_BAR_PRIMITIVES);
            let bar2_prims = push_mode_switch_bar_commands(theme, &state, vp.x, &mut bar2_cmds);
            assert!(bar2_prims <= MAX_MODE_SWITCH_BAR_PRIMITIVES);

            let mut wf_cmds = Vec::with_capacity(512);
            let ui_tel = state.ui_conv_telemetry();
            let wf_stats = IrEnvelopeWaterfallView::render_with_stats(
                &mut wf_cmds,
                Rect::new(0.0, 0.0, left_w, body_h),
                theme,
                &state.conv_state,
                &state.conv_waterfall_slices,
                &state.conv_ir_preview_peaks,
                &ui_tel,
                &state.conv_waterfall_ui,
            );
            let mut rd_cmds = Vec::with_capacity(512);
            let rd_stats = ReverbRoomDesignerView::render_with_stats(
                &mut rd_cmds,
                Rect::new(0.0, 0.0, right_w, body_h),
                theme,
                &state.conv_state,
                &state.conv_iso3382,
                &state.conv_telemetry,
                &state.conv_room_designer_ui,
            );
            let mode2_body = wf_stats.total_primitives + rd_stats.total_primitives;
            let mode2_total = bar2_prims + mode2_body;
            assert!(wf_stats.total_primitives <= IR_ENVELOPE_WATERFALL_MAX_PRIMITIVES);
            assert!(rd_stats.total_primitives <= REVERB_ROOM_DESIGNER_MAX_PRIMITIVES);
            assert!(mode2_body <= SPATIAL_REVERB_STUDIO_COMBINED_BUDGET);
            assert!(mode2_total <= 2374);
            assert!(mode2_total <= SPATIAL_REVERB_STUDIO_HARD_CAP);
            assert!(mode2_total > 0);
        }
    }
}

#[test]
fn mode_switch_bar_hit_test_and_cross_panel_sync() {
    assert_eq!(
        hit_test_mode_switch_bar(1680.0, Vec2::new(260.0, 18.0)),
        Some(SpatialReverbEngineTab::HybridSpatialRoom)
    );
    assert_eq!(
        hit_test_mode_switch_bar(1680.0, Vec2::new(450.0, 18.0)),
        Some(SpatialReverbEngineTab::TrueStereoConvIr)
    );
    assert_eq!(
        hit_test_mode_switch_bar(1680.0, Vec2::new(260.0, 50.0)),
        None
    );

    let mut studio = SpatialReverbStudioState::new(DawThemeId::WarmAnalog);
    studio.apply_floorplan_intent(&AcousticRoomFloorplanIntent::SetWallMaterial {
        face: WallFace::Front,
        preset: WallMaterialPreset::MarbleStone,
    });
    studio.apply_console_action(&ReverbDecayConsoleAction::SetFaderNorm {
        fader: ConsoleFaderId::DryWet,
        norm: 0.62,
    });
    assert!((studio.decay_console.active_snapshot().params.dry_wet_pct() - 62.0).abs() < 0.5);
    assert!((studio.conv_state.room.length_m - studio.floorplan.room.length_m).abs() < 1e-6);

    studio.set_active_tab(SpatialReverbEngineTab::TrueStereoConvIr);
    let rt_params = studio.build_rt_params();
    assert_eq!(
        rt_params.engine_mode,
        SpatialReverbEngineMode::TrueStereoConvIr
    );

    let telemetry = SpatialReverbEngineTelemetry {
        active: true,
        engine_mode: SpatialReverbEngineMode::TrueStereoConvIr,
        mode_crossfade_norm: 1.0,
        early_rms_db: -18.5,
        late_rms_db: -22.0,
        wet_peak_l_db: -9.2,
        wet_peak_r_db: -9.6,
        crossfade_progress: 1.0,
        active_partitions: 64,
        effective_rt60_mid_s: 2.35,
        total_frames_processed: 4096,
        conv_active: true,
        conv_ir_frames: 76_800,
        conv_ducking_gr_db: 2.4,
        conv_cpu_load_pct: 4.1,
    };
    studio.sync_telemetry(telemetry);
    assert!((studio.floorplan.telemetry.early_rms_db - (-18.5)).abs() < 1e-3);
    assert!((studio.conv_telemetry.wet_peak_l_db - (-9.2)).abs() < 1e-3);
    assert_eq!(studio.conv_telemetry.active_ir_frames, 76_800);

    let core_state = studio.build_core_state();
    let json = core_state
        .to_extra_field_json()
        .expect("serialize spatial reverb state");
    let decoded =
        unbound_daw_core::spatial_reverb_model::SpatialReverbProjectState::from_extra_field_json(
            &json,
        )
        .expect("deserialize spatial reverb state");
    assert_eq!(decoded.checksum_fnv1a, core_state.checksum_fnv1a);
    assert!((decoded.tail.dry_wet_pct - 62.0).abs() < 0.5);
}

#[test]
fn offscreen_render_joint_visual_acceptance() {
    let capture_dir = std::env::var_os("SPATIAL_REVERB_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create spatial reverb studio capture dir");
    }

    let cases = [
        ("w2_spatial_reverb_studio_dark_1680x860", DawThemeId::Dark),
        ("w2_spatial_reverb_studio_light_1680x860", DawThemeId::Light),
        (
            "w2_spatial_reverb_studio_warm_analog_1680x860",
            DawThemeId::WarmAnalog,
        ),
        (
            "w2_spatial_reverb_studio_high_contrast_1680x860",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let mut state = SpatialReverbStudioState::new(theme_id);
        let telemetry = SpatialReverbEngineTelemetry {
            active: true,
            engine_mode: SpatialReverbEngineMode::HybridSpatialRoom,
            mode_crossfade_norm: 1.0,
            early_rms_db: -15.4,
            late_rms_db: -19.8,
            wet_peak_l_db: -7.5,
            wet_peak_r_db: -8.1,
            crossfade_progress: 1.0,
            active_partitions: 64,
            effective_rt60_mid_s: 2.15,
            total_frames_processed: 8192,
            conv_active: true,
            conv_ir_frames: 76_800,
            conv_ducking_gr_db: 1.8,
            conv_cpu_load_pct: 3.4,
        };
        state.sync_telemetry(telemetry);

        let app = SpatialReverbStudioTestApp::new(state, 1680.0, 860.0);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1680, 860) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render joint spatial reverb studio frame");

        let full_rect = Rect::new(0.0, 0.0, 1680.0, 860.0);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SPATIAL_REVERB_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SPATIAL_REVERB_MODE_BAR)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save joint spatial reverb studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        let full_rect = Rect::new(0.0, 0.0, 1680.0, 860.0);
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
    }
}
