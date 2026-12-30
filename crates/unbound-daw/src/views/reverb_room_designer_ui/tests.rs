use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw_core::convolution_reverb_studio::{
    ConvolutionReverbProjectState, IrChannelTopology,
};
use unbound_ui::math::Rect;

use crate::views::ir_envelope_waterfall_ui::IR_ENVELOPE_WATERFALL_MAX_PRIMITIVES;
use crate::views::reverb_room_designer_ui::copy::{
    UI_COPY_CATALOG, format_alpha, format_db_signed, format_meters, format_percent,
    format_room_summary, format_seconds, format_telemetry_badge, format_ts_and_volume,
    topology_pill_label,
};
use crate::views::reverb_room_designer_ui::{
    KEY_ROOM_DESIGNER_CANVAS, KEY_ROOM_DESIGNER_ROOT, MAX_ACTIVE_TAB_PRIMITIVES,
    MAX_HEADER_AND_TABS_PRIMITIVES, MAX_ISO_SIDEBAR_PRIMITIVES,
    REVERB_ROOM_DESIGNER_MAX_PRIMITIVES, ReverbRoomDesignerView, RoomDesignerColors,
    RoomDesignerDemoBundle, RoomDesignerEvent, RoomDesignerLayoutMetrics, RoomDesignerTab,
    apply_room_designer_event, build_reverb_room_designer_view,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

struct RoomDesignerTestApp {
    theme_id: DawThemeId,
    bundle: RoomDesignerDemoBundle,
    width: f32,
    height: f32,
}

impl RoomDesignerTestApp {
    fn new(theme_id: DawThemeId, bundle: RoomDesignerDemoBundle, width: f32, height: f32) -> Self {
        Self {
            theme_id,
            bundle,
            width,
            height,
        }
    }
}

impl Application for RoomDesignerTestApp {
    type State = RoomDesignerDemoBundle;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.bundle.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(room_event) = event.action::<RoomDesignerEvent>(ctx) {
            apply_room_designer_event(&mut state.project_state, &mut state.ui_state, &room_event);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let tokens = StudioThemeTokens::for_theme(self.theme_id);
        let _ = build_reverb_room_designer_view(
            tokens,
            &state.project_state,
            &state.metrics,
            &state.telemetry,
            &state.ui_state,
            self.width,
            self.height,
            builder,
        );
    }
}

fn room_designer_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/reverb_room_designer_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read reverb_room_designer_ui dir");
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
    let files = room_designer_source_files();
    assert_eq!(files.len(), 10);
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
            "forbidden low-level block keyword found in {file_name}"
        );
        assert!(
            !content.contains(extern_kw),
            "forbidden ffi linkage keyword found in {file_name}"
        );
        assert!(
            !content.contains(hash_map),
            "forbidden map type found in {file_name}"
        );
        assert!(
            !content.contains(hash_set),
            "forbidden set type found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba),
            "hardcoded rgba color found in {file_name}"
        );
        if file_name != "tests.rs" {
            assert!(
                !content.contains(unwrap_call),
                "forbidden unchecked unwrap found in {file_name}"
            );
            assert!(
                !content.contains(expect_call),
                "forbidden unchecked expect found in {file_name}"
            );
            assert!(
                !content.contains(panic_macro),
                "forbidden abort macro found in {file_name}"
            );
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden_jargon = [
        "CONVRV-W1",
        "CONVRV-W2",
        "CONVRV-W3",
        "CONVRV-W4",
        "CONVRV-W5",
        "Draw2d",
        "ViewBuilder",
        "BTreeMap",
        "BTreeSet",
        "NaN",
        "RFC",
        "ADR",
        "JSON",
        "DSP",
        "OffscreenTestHarness",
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

    assert!(topology_pill_label(IrChannelTopology::TrueStereo4Ch).contains("立体声"));
    assert!(format_seconds(2.15).contains("2.15 s"));
    assert!(format_seconds(f64::NAN).contains("0.00 s"));
    assert!(format_db_signed(-1.5).contains("-1.5 dB"));
    assert!(format_percent(48.2).contains("48.2%"));
    assert!(format_meters(28.0).contains("28.0 m"));
    assert!(format_room_summary(28.0, 18.0, 14.0).contains("7056"));
    assert!(format_ts_and_volume(142.0, 7056.0).contains("142 ms"));
    assert!(format_telemetry_badge(4.6, -11.8, -12.3).contains("4.6%"));
    assert!(format_alpha(0.35).contains("0.35"));
    assert!(format_alpha(f64::NAN).contains("0.10"));
}

#[test]
fn room_designer_all_four_themes_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let colors = RoomDesignerColors::for_theme(theme_id);
        assert_eq!(colors.theme_id, theme_id);

        let min_text_ratio = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };

        assert!(
            contrast_ratio(colors.text_primary, colors.canvas_bg) >= min_text_ratio,
            "theme {:?} primary text on canvas_bg below {}",
            theme_id,
            min_text_ratio
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.panel_bg) >= min_text_ratio,
            "theme {:?} primary text on panel_bg below {}",
            theme_id,
            min_text_ratio
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.card_bg) >= min_text_ratio,
            "theme {:?} primary text on card_bg below {}",
            theme_id,
            min_text_ratio
        );
        assert!(
            contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= 4.5,
            "theme {:?} lcd digits contrast below 4.5",
            theme_id
        );

        let mut distinct_accents = BTreeSet::new();
        for c in [
            colors.source_fill,
            colors.listener_fill,
            colors.reflection_ray,
        ] {
            distinct_accents.insert((c.r, c.g, c.b));
        }
        assert!(distinct_accents.len() >= 2);
    }

    for legacy_id in [
        StudioThemeId::MidnightStudio,
        StudioThemeId::WarmAnalog,
        StudioThemeId::DaylightHighContrast,
    ] {
        let bridged = RoomDesignerColors::for_studio_theme(legacy_id);
        assert!(contrast_ratio(bridged.text_primary, bridged.card_bg) >= 4.5);
    }
}

#[test]
fn room_designer_full_load_primitive_budget_hard_cap() {
    const {
        assert!(REVERB_ROOM_DESIGNER_MAX_PRIMITIVES == 1050);
        assert!(IR_ENVELOPE_WATERFALL_MAX_PRIMITIVES + REVERB_ROOM_DESIGNER_MAX_PRIMITIVES <= 2350);
        assert!(IR_ENVELOPE_WATERFALL_MAX_PRIMITIVES + REVERB_ROOM_DESIGNER_MAX_PRIMITIVES <= 2400);
        assert!(
            MAX_HEADER_AND_TABS_PRIMITIVES + MAX_ACTIVE_TAB_PRIMITIVES + MAX_ISO_SIDEBAR_PRIMITIVES
                <= REVERB_ROOM_DESIGNER_MAX_PRIMITIVES
        );
    }

    let mut bundle = RoomDesignerDemoBundle::concert_hall_demo(RoomDesignerTab::PresetBrowser);
    assert_eq!(ConvolutionReverbProjectState::builtin_library().len(), 18);

    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        for tab in RoomDesignerTab::ALL {
            bundle.ui_state.active_tab = tab;
            for (w, h) in [(1280.0_f32, 800.0_f32), (1024.0_f32, 720.0_f32)] {
                let mut cmds = Vec::new();
                let stats = ReverbRoomDesignerView::render_with_stats(
                    &mut cmds,
                    Rect::new(0.0, 0.0, w, h),
                    tokens,
                    &bundle.project_state,
                    &bundle.metrics,
                    &bundle.telemetry,
                    &bundle.ui_state,
                );
                assert_eq!(stats.total_primitives, cmds.len());
                assert!(stats.total_primitives > 40);
                assert!(
                    stats.total_primitives <= REVERB_ROOM_DESIGNER_MAX_PRIMITIVES,
                    "tab {:?} primitive count {} exceeded {}",
                    tab,
                    stats.total_primitives,
                    REVERB_ROOM_DESIGNER_MAX_PRIMITIVES
                );
                assert!(stats.header_and_tabs_primitives <= MAX_HEADER_AND_TABS_PRIMITIVES);
                assert!(stats.active_tab_primitives <= MAX_ACTIVE_TAB_PRIMITIVES);
                assert!(stats.iso_sidebar_primitives <= MAX_ISO_SIDEBAR_PRIMITIVES);
            }
        }
    }
}

#[test]
fn room_designer_pointer_hit_test_and_events() {
    let mut bundle = RoomDesignerDemoBundle::concert_hall_demo(RoomDesignerTab::RoomGeometry);
    let rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
    let layout = RoomDesignerLayoutMetrics::compute(rect);
    let center = |r: Rect| [r.origin.x + r.size.x * 0.5, r.origin.y + r.size.y * 0.5];

    let mono_ev = ReverbRoomDesignerView::handle_pointer_event(
        rect,
        center(layout.topology_btn_rects[0]),
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert_eq!(
        mono_ev,
        vec![RoomDesignerEvent::SetTopology(IrChannelTopology::Mono)]
    );
    apply_room_designer_event(&mut bundle.project_state, &mut bundle.ui_state, &mono_ev[0]);
    assert_eq!(bundle.project_state.topology, IrChannelTopology::Mono);

    let preview_ev = ReverbRoomDesignerView::handle_pointer_event(
        rect,
        center(layout.preview_btn_rect),
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert_eq!(preview_ev, vec![RoomDesignerEvent::TriggerPreviewImpulse]);

    let plan = layout.room_plan_rect(&bundle.project_state.room);
    let src_px = RoomDesignerLayoutMetrics::room_meters_to_px(
        plan,
        &bundle.project_state.room,
        bundle.project_state.room.source_pos_m[0],
        bundle.project_state.room.source_pos_m[1],
    );
    let drag_src = ReverbRoomDesignerView::handle_pointer_event(
        rect,
        [src_px[0] + 4.0, src_px[1] + 4.0],
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert!(matches!(
        drag_src.as_slice(),
        [RoomDesignerEvent::DragSourcePos { .. }]
    ));
    apply_room_designer_event(
        &mut bundle.project_state,
        &mut bundle.ui_state,
        &drag_src[0],
    );

    let lis_px = RoomDesignerLayoutMetrics::room_meters_to_px(
        plan,
        &bundle.project_state.room,
        bundle.project_state.room.listener_pos_m[0],
        bundle.project_state.room.listener_pos_m[1],
    );
    let drag_lis = ReverbRoomDesignerView::handle_pointer_event(
        rect,
        [lis_px[0] - 4.0, lis_px[1] + 3.0],
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert!(matches!(
        drag_lis.as_slice(),
        [RoomDesignerEvent::DragListenerPos { .. }]
    ));
    apply_room_designer_event(
        &mut bundle.project_state,
        &mut bundle.ui_state,
        &drag_lis[0],
    );

    let dim_ev = ReverbRoomDesignerView::handle_pointer_event(
        rect,
        center(layout.dim_slider_rects[0]),
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert!(matches!(
        dim_ev.as_slice(),
        [RoomDesignerEvent::UpdateRoomDimensions { .. }]
    ));
    apply_room_designer_event(&mut bundle.project_state, &mut bundle.ui_state, &dim_ev[0]);

    let _ = ReverbRoomDesignerView::handle_pointer_event(
        rect,
        center(layout.tab_rects[0]),
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert_eq!(bundle.ui_state.active_tab, RoomDesignerTab::PresetBrowser);
    let preset_ev = ReverbRoomDesignerView::handle_pointer_event(
        rect,
        center(layout.preset_card_rects[1]),
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert!(matches!(
        preset_ev.as_slice(),
        [RoomDesignerEvent::SelectPreset(_)]
    ));
    apply_room_designer_event(
        &mut bundle.project_state,
        &mut bundle.ui_state,
        &preset_ev[0],
    );

    let _ = ReverbRoomDesignerView::handle_pointer_event(
        rect,
        center(layout.tab_rects[2]),
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert_eq!(bundle.ui_state.active_tab, RoomDesignerTab::WallMaterials);
    let _ = ReverbRoomDesignerView::handle_pointer_event(
        rect,
        center(layout.wall_selector_rects[3]),
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert_eq!(bundle.ui_state.selected_wall_index, 3);

    let mat_ev = ReverbRoomDesignerView::handle_pointer_event(
        rect,
        center(layout.material_preset_rects[1]),
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert_eq!(mat_ev.len(), 6);
    for ev in &mat_ev {
        apply_room_designer_event(&mut bundle.project_state, &mut bundle.ui_state, ev);
    }

    let bar_ev = ReverbRoomDesignerView::handle_pointer_event(
        rect,
        center(layout.absorption_bar_rects[2]),
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert!(matches!(
        bar_ev.as_slice(),
        [RoomDesignerEvent::UpdateWallAbsorption {
            wall_index: 3,
            band_index: 2,
            ..
        }]
    ));

    let _ = ReverbRoomDesignerView::handle_pointer_event(
        rect,
        center(layout.tab_rects[3]),
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert_eq!(bundle.ui_state.active_tab, RoomDesignerTab::ModAndDucking);
    let mod_ev = ReverbRoomDesignerView::handle_pointer_event(
        rect,
        center(layout.mod_slider_rects[7]),
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert!(matches!(
        mod_ev.as_slice(),
        [RoomDesignerEvent::UpdateModParams(_)]
    ));
    apply_room_designer_event(&mut bundle.project_state, &mut bundle.ui_state, &mod_ev[0]);

    let _ = ReverbRoomDesignerView::handle_pointer_event(
        rect,
        center(layout.tab_rects[4]),
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert_eq!(bundle.ui_state.active_tab, RoomDesignerTab::SweepCapture);
    let gen_ev = ReverbRoomDesignerView::handle_pointer_event(
        rect,
        center(layout.sweep_generate_btn_rect),
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert_eq!(gen_ev, vec![RoomDesignerEvent::TriggerGenerateSweep]);
    apply_room_designer_event(&mut bundle.project_state, &mut bundle.ui_state, &gen_ev[0]);

    let dec_ev = ReverbRoomDesignerView::handle_pointer_event(
        rect,
        center(layout.sweep_deconvolve_btn_rect),
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert_eq!(dec_ev, vec![RoomDesignerEvent::TriggerDeconvolveCapture]);
    apply_room_designer_event(&mut bundle.project_state, &mut bundle.ui_state, &dec_ev[0]);

    let nan_ev = ReverbRoomDesignerView::handle_pointer_event(
        rect,
        [f32::NAN, 100.0],
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert!(nan_ev.is_empty());
}

#[test]
fn room_designer_offscreen_render_visual_acceptance() {
    let capture_dir = std::env::var_os("ROOM_DESIGNER_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create room designer capture dir");
    }

    let dark_1280 = RoomDesignerDemoBundle::concert_hall_demo(RoomDesignerTab::RoomGeometry);
    let light_1280 = RoomDesignerDemoBundle::concert_hall_demo(RoomDesignerTab::WallMaterials);
    let dark_1024 = RoomDesignerDemoBundle::concert_hall_demo(RoomDesignerTab::PresetBrowser);
    let light_1024 = RoomDesignerDemoBundle::concert_hall_demo(RoomDesignerTab::ModAndDucking);

    let cases = [
        (
            "reverb_room_designer_dark_1280x800",
            DawThemeId::Dark,
            dark_1280,
            1280u32,
            800u32,
        ),
        (
            "reverb_room_designer_light_1280x800",
            DawThemeId::Light,
            light_1280,
            1280u32,
            800u32,
        ),
        (
            "reverb_room_designer_dark_1024x720",
            DawThemeId::Dark,
            dark_1024,
            1024u32,
            720u32,
        ),
        (
            "reverb_room_designer_light_1024x720",
            DawThemeId::Light,
            light_1024,
            1024u32,
            720u32,
        ),
    ];

    let mut pair_1280 = Vec::new();
    for (name, theme_id, bundle, width, height) in cases {
        let app = RoomDesignerTestApp::new(theme_id, bundle, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render reverb room designer frame");

        let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ROOM_DESIGNER_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ROOM_DESIGNER_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save room designer png");
        }
        if width == 1280 {
            pair_1280.push(img);
        }
    }

    if pair_1280.len() == 2 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(pair_1280[0].diff_region_ratio(&pair_1280[1], full_rect, 4) > 0.15);
    }
}
