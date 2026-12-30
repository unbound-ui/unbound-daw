use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Rect;

use crate::views::foley_timeline_canvas_ui::composite_preview::MAX_COMPOSITE_PRIMITIVES;
use crate::views::foley_timeline_canvas_ui::copy::{
    UI_COPY_CATALOG, default_layer_role_label, format_gain_db_readout, format_limiter_gr_readout,
    format_offset_ms_readout, format_tick_ms_label, format_true_peak_readout,
};
use crate::views::foley_timeline_canvas_ui::layer_lanes::{
    MAX_LAYERS_PRIMITIVES, MAX_RULER_PRIMITIVES,
};
use crate::views::foley_timeline_canvas_ui::{
    FOLEY_LAYER_COUNT, FOLEY_OFFSET_MAX_MS, FOLEY_OFFSET_MIN_MS,
    FOLEY_TIMELINE_CANVAS_MAX_PRIMITIVES, FoleyLayerDragHandle, FoleyTimelineCanvasAction,
    FoleyTimelineCanvasState, FoleyTimelineColors, FoleyTimelineLayoutMetrics,
    KEY_FOLEY_TIMELINE_CANVAS, KEY_FOLEY_TIMELINE_ROOT, build_foley_timeline_canvas_draw_commands,
    build_foley_timeline_canvas_view, hit_test_foley_timeline_canvas,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::DawThemeId;

struct FoleyTimelineTestApp {
    state: FoleyTimelineCanvasState,
    width: f32,
    height: f32,
}

impl FoleyTimelineTestApp {
    fn new(theme_id: DawThemeId, width: f32, height: f32) -> Self {
        Self {
            state: FoleyTimelineCanvasState::new(theme_id),
            width,
            height,
        }
    }
}

impl Application for FoleyTimelineTestApp {
    type State = FoleyTimelineCanvasState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<FoleyTimelineCanvasAction>(ctx) {
            state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ = build_foley_timeline_canvas_view(state, self.width, self.height, builder);
    }
}

fn foley_timeline_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/foley_timeline_canvas_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read foley_timeline_canvas_ui dir");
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
fn foley_timeline_zero_hardcoded_draw2d_rgba_static_scan() {
    let forbidden = concat!("Draw2d", "Color::", "Rgba");
    let files = foley_timeline_source_files();
    assert_eq!(files.len(), 8);
    let mut hits = Vec::new();
    for path in files {
        let content = fs::read_to_string(&path).expect("read source");
        if content.contains(forbidden) {
            hits.push(path.display().to_string());
        }
    }
    assert!(hits.is_empty(), "hardcoded Draw2d rgba found in: {hits:?}");
}

#[test]
fn foley_timeline_static_engineering_redlines_guard() {
    let files = foley_timeline_source_files();
    let line_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let unsafe_kw = concat!("un", "safe ");
    let extern_kw = concat!("ex", "tern ");
    let hash_map = concat!("Hash", "Map");
    let hash_set = concat!("Hash", "Set");
    let unwrap_call = concat!(".un", "wrap(");
    let expect_call = concat!(".ex", "pect(");
    let panic_macro = concat!("pa", "nic!(");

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
            "forbidden non-deterministic map found in {file_name}"
        );
        assert!(
            !content.contains(hash_set),
            "forbidden non-deterministic set found in {file_name}"
        );
        if file_name != "tests.rs" {
            assert!(
                !content.contains(unwrap_call),
                "forbidden unchecked unwrapping found in production file {file_name}"
            );
            assert!(
                !content.contains(expect_call),
                "forbidden unchecked expectation found in production file {file_name}"
            );
            assert!(
                !content.contains(panic_macro),
                "forbidden abort macro found in production file {file_name}"
            );
        }
    }
}

#[test]
fn foley_timeline_all_four_themes_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let colors = FoleyTimelineColors::for_theme(theme_id);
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
            contrast_ratio(colors.composite_wave, colors.composite_bg) >= 3.0,
            "theme {:?} composite wave contrast below 3.0",
            theme_id
        );

        let mut distinct_accents = BTreeSet::new();
        for idx in 0..FOLEY_LAYER_COUNT {
            let accent = colors.layer_accent(idx);
            distinct_accents.insert((accent.r, accent.g, accent.b));
            assert!(
                contrast_ratio(accent, colors.canvas_bg) >= 2.2,
                "theme {:?} layer {} accent contrast too low",
                theme_id,
                idx
            );
        }
        assert_eq!(distinct_accents.len(), FOLEY_LAYER_COUNT);
    }

    for legacy_id in [
        StudioThemeId::MidnightStudio,
        StudioThemeId::WarmAnalog,
        StudioThemeId::DaylightHighContrast,
    ] {
        let bridged = FoleyTimelineColors::for_studio_theme(legacy_id);
        assert!(contrast_ratio(bridged.text_primary, bridged.card_bg) >= 4.5);
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden_jargon = [
        "DSP",
        "FOLEY-W4",
        "FOLEY-W5",
        "Draw2d",
        "ViewBuilder",
        "BTreeMap",
        "BTreeSet",
        "NaN",
        "RT",
        "RFC",
        "ADR",
        "JSON",
        "CSV",
        "Biquad",
        "LR4",
        "SplitMix",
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

    assert_eq!(default_layer_role_label(0), "起音瞬态");
    assert_eq!(default_layer_role_label(1), "主体质感");
    assert_eq!(default_layer_role_label(2), "尾音空间");
    assert_eq!(default_layer_role_label(3), "亚低频冲击");
    assert!(format_offset_ms_readout(12.5).contains("毫秒"));
    assert!(format_offset_ms_readout(f32::NAN).contains("毫秒"));
    assert!(format_tick_ms_label(100.0).contains("毫秒"));
    assert_eq!(format_gain_db_readout(-60.0), "静音");
    assert!(format_gain_db_readout(1.5).contains("分贝"));
    assert!(format_true_peak_readout(-1.0).contains("真峰值"));
    assert!(format_limiter_gr_readout(2.4).contains("限幅衰减"));
}

#[test]
fn foley_timeline_full_load_primitive_budget_hard_cap() {
    const {
        assert!(FOLEY_TIMELINE_CANVAS_MAX_PRIMITIVES == 1350);
        assert!(FOLEY_TIMELINE_CANVAS_MAX_PRIMITIVES + 1000 <= 2400);
    }

    for theme_id in DawThemeId::ALL {
        let mut state = FoleyTimelineCanvasState::new(theme_id);
        for layer in &mut state.layers {
            layer.enabled = true;
            layer.muted = false;
            layer.seed_locked = true;
            layer.polarity_invert = true;
            layer.fade_in_ms = 24.0;
            layer.fade_out_ms = 42.0;
        }
        state.playhead_ms = Some(64.0);
        state.limiter_gr_db = 4.2;

        for (w, h) in [(1280.0, 720.0), (1440.0, 900.0), (800.0, 480.0)] {
            let (cmds, stats) = build_foley_timeline_canvas_draw_commands(&state, w, h);
            assert_eq!(cmds.len(), stats.total_primitives);
            assert_eq!(
                stats.ruler_primitives + stats.layers_primitives + stats.composite_primitives,
                stats.total_primitives
            );
            assert!(
                stats.ruler_primitives <= MAX_RULER_PRIMITIVES,
                "ruler primitives {} > {}",
                stats.ruler_primitives,
                MAX_RULER_PRIMITIVES
            );
            assert!(
                stats.layers_primitives <= MAX_LAYERS_PRIMITIVES,
                "layers primitives {} > {}",
                stats.layers_primitives,
                MAX_LAYERS_PRIMITIVES
            );
            assert!(
                stats.composite_primitives <= MAX_COMPOSITE_PRIMITIVES,
                "composite primitives {} > {}",
                stats.composite_primitives,
                MAX_COMPOSITE_PRIMITIVES
            );
            assert!(
                stats.total_primitives <= FOLEY_TIMELINE_CANVAS_MAX_PRIMITIVES,
                "total primitives {} > {}",
                stats.total_primitives,
                FOLEY_TIMELINE_CANVAS_MAX_PRIMITIVES
            );
        }
    }
}

#[test]
fn foley_timeline_state_actions_snap_and_clamping() {
    let mut state = FoleyTimelineCanvasState::default();
    assert_eq!(state.layers.len(), FOLEY_LAYER_COUNT);
    assert!(state.is_layer_audible(0));
    assert!(state.is_layer_audible(3));

    state.apply_action(FoleyTimelineCanvasAction::ToggleLayerSolo(1));
    assert!(!state.is_layer_audible(0));
    assert!(state.is_layer_audible(1));
    assert!(!state.is_layer_audible(2));
    state.apply_action(FoleyTimelineCanvasAction::ToggleLayerSolo(1));
    assert!(state.is_layer_audible(0));

    state.apply_action(FoleyTimelineCanvasAction::ToggleLayerMute(2));
    assert!(!state.is_layer_audible(2));

    state.apply_action(FoleyTimelineCanvasAction::ToggleLayerPolarity(0));
    assert!(state.layers[0].polarity_invert);

    state.apply_action(FoleyTimelineCanvasAction::DragLayerOffsetMs {
        layer_index: 1,
        offset_ms: 4.5,
    });
    assert!((state.layers[1].offset_ms - 0.0).abs() < 1e-4);

    state.apply_action(FoleyTimelineCanvasAction::ToggleTransientSnap(false));
    state.apply_action(FoleyTimelineCanvasAction::DragLayerOffsetMs {
        layer_index: 1,
        offset_ms: 4.5,
    });
    assert!((state.layers[1].offset_ms - 4.5).abs() < 1e-4);

    state.apply_action(FoleyTimelineCanvasAction::DragLayerOffsetMs {
        layer_index: 1,
        offset_ms: 9999.0,
    });
    assert!((state.layers[1].offset_ms - FOLEY_OFFSET_MAX_MS).abs() < 1e-4);

    state.apply_action(FoleyTimelineCanvasAction::DragLayerOffsetMs {
        layer_index: 1,
        offset_ms: -9999.0,
    });
    assert!((state.layers[1].offset_ms - FOLEY_OFFSET_MIN_MS).abs() < 1e-4);

    state.apply_action(FoleyTimelineCanvasAction::DragLayerOffsetMs {
        layer_index: 1,
        offset_ms: f32::NAN,
    });
    assert!(state.layers[1].offset_ms.is_finite());

    state.apply_action(FoleyTimelineCanvasAction::DragLayerFadeMs {
        layer_index: 0,
        is_fade_in: true,
        duration_ms: 35.0,
    });
    assert!((state.layers[0].fade_in_ms - 35.0).abs() < 1e-4);

    state.apply_action(FoleyTimelineCanvasAction::DragLayerFadeMs {
        layer_index: 0,
        is_fade_in: false,
        duration_ms: 999.0,
    });
    assert!((state.layers[0].fade_out_ms - state.layers[0].duration_ms * 0.5).abs() < 1e-4);

    state.apply_action(FoleyTimelineCanvasAction::AutoAlignLayerPhase(0));
    assert!((state.layers[0].offset_ms - 0.0).abs() < 1e-4);
    assert!(!state.layers[0].polarity_invert);

    state.apply_action(FoleyTimelineCanvasAction::TriggerAuditionComposite);
    assert_eq!(state.playhead_ms, Some(state.anchor_ms));

    let handles = [
        FoleyLayerDragHandle::ClipBodyOffset,
        FoleyLayerDragHandle::FadeInHandle,
        FoleyLayerDragHandle::FadeOutHandle,
        FoleyLayerDragHandle::SyncAnchorLine,
    ];
    assert_eq!(handles.len(), 4);
}

#[test]
fn foley_timeline_hit_testing_accuracy() {
    let state = FoleyTimelineCanvasState::new(DawThemeId::Dark);
    let w = 1200.0;
    let h = 640.0;
    let metrics = FoleyTimelineLayoutMetrics::compute(w, h);

    let center = |r: Rect| (r.origin.x + r.size.x * 0.5, r.origin.y + r.size.y * 0.5);

    let (sx, sy) = center(metrics.snap_btn_rect);
    assert_eq!(
        hit_test_foley_timeline_canvas(&state, w, h, sx, sy),
        Some(FoleyTimelineCanvasAction::ToggleTransientSnap(false))
    );

    let (ax, ay) = center(metrics.audition_btn_rect);
    assert_eq!(
        hit_test_foley_timeline_canvas(&state, w, h, ax, ay),
        Some(FoleyTimelineCanvasAction::TriggerAuditionComposite)
    );

    for lane_idx in 0..FOLEY_LAYER_COUNT {
        let geom = metrics.lanes[lane_idx];
        let id = lane_idx as u8;

        let (x, y) = center(geom.solo_btn);
        assert_eq!(
            hit_test_foley_timeline_canvas(&state, w, h, x, y),
            Some(FoleyTimelineCanvasAction::ToggleLayerSolo(id))
        );

        let (x, y) = center(geom.mute_btn);
        assert_eq!(
            hit_test_foley_timeline_canvas(&state, w, h, x, y),
            Some(FoleyTimelineCanvasAction::ToggleLayerMute(id))
        );

        let (x, y) = center(geom.polarity_btn);
        assert_eq!(
            hit_test_foley_timeline_canvas(&state, w, h, x, y),
            Some(FoleyTimelineCanvasAction::ToggleLayerPolarity(id))
        );

        let (x, y) = center(geom.align_btn);
        assert_eq!(
            hit_test_foley_timeline_canvas(&state, w, h, x, y),
            Some(FoleyTimelineCanvasAction::AutoAlignLayerPhase(id))
        );

        let fade_in = metrics.fade_in_handle_rect(&state, lane_idx);
        let (fx, fy) = center(fade_in);
        assert!(matches!(
            hit_test_foley_timeline_canvas(&state, w, h, fx, fy),
            Some(FoleyTimelineCanvasAction::DragLayerFadeMs {
                layer_index,
                is_fade_in: true,
                ..
            }) if layer_index == id
        ));

        let fade_out = metrics.fade_out_handle_rect(&state, lane_idx);
        let (ox, oy) = center(fade_out);
        assert!(matches!(
            hit_test_foley_timeline_canvas(&state, w, h, ox, oy),
            Some(FoleyTimelineCanvasAction::DragLayerFadeMs {
                layer_index,
                is_fade_in: false,
                ..
            }) if layer_index == id
        ));

        let clip = metrics.clip_rect(&state, lane_idx);
        let (cx, cy) = (
            clip.origin.x + clip.size.x * 0.5,
            clip.origin.y + clip.size.y * 0.72,
        );
        assert!(matches!(
            hit_test_foley_timeline_canvas(&state, w, h, cx, cy),
            Some(FoleyTimelineCanvasAction::DragLayerOffsetMs { layer_index, .. }) if layer_index == id
        ));
    }

    assert_eq!(
        hit_test_foley_timeline_canvas(&state, w, h, f32::NAN, 100.0),
        None
    );
}

#[test]
fn foley_timeline_offscreen_render_smoke_across_themes() {
    let capture_dir = std::env::var_os("FOLEY_TIMELINE_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create foley timeline capture dir");
    }
    let cases = [
        (
            "foley_timeline_dark_1280x720",
            DawThemeId::Dark,
            1280u32,
            720u32,
        ),
        (
            "foley_timeline_light_1280x720",
            DawThemeId::Light,
            1280u32,
            720u32,
        ),
        (
            "foley_timeline_dark_1024x640",
            DawThemeId::Dark,
            1024u32,
            640u32,
        ),
        (
            "foley_timeline_light_1024x640",
            DawThemeId::Light,
            1024u32,
            640u32,
        ),
    ];
    let mut rendered_1280 = Vec::new();
    for (name, theme_id, width, height) in cases {
        let app = FoleyTimelineTestApp::new(theme_id, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render foley timeline canvas frame");

        let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_FOLEY_TIMELINE_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_FOLEY_TIMELINE_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save foley timeline png");
        }
        if width == 1280 {
            rendered_1280.push(img);
        }
    }

    if rendered_1280.len() == 2 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 720.0);
        assert!(rendered_1280[0].diff_region_ratio(&rendered_1280[1], full_rect, 4) > 0.15);
    }
}
