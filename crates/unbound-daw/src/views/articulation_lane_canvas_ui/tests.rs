use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Rect;

use crate::views::articulation_lane_canvas_ui::copy::{
    UI_COPY_CATALOG, dynamic_marking_for_value, format_bar_label, format_clamped_readout,
    format_dynamic_zone_readout, format_footer_summary, format_group_header, format_lookahead_ms,
    format_quantize_badge, format_trigger_summary, format_zoom_badge,
};
use crate::views::articulation_lane_canvas_ui::{
    ARTICULATION_LANE_MAX_PRIMITIVES, ArticulationKind, ArticulationLaneCanvasState,
    ArticulationLaneCanvasView, ArticulationLaneColors, ArticulationLaneEvent,
    ArticulationLaneLayoutMetrics, ArticulationLaneMode, ArticulationSpanVm, DEFAULT_TICKS_PER_BAR,
    DynamicCurveLayer, DynamicCurvePointVm, KEY_ARTICULATION_LANE_CANVAS,
    KEY_ARTICULATION_LANE_ROOT, MAX_DYNAMIC_CURVE_PRIMITIVES, MAX_SWIMLANES_PRIMITIVES,
    MAX_TOOLBAR_PRIMITIVES, SwimlaneGroupVm, apply_articulation_lane_event,
    build_articulation_lane_canvas_view,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

struct ArticulationLaneTestApp {
    theme_id: DawThemeId,
    initial_state: ArticulationLaneCanvasState,
    width: f32,
    height: f32,
}

impl ArticulationLaneTestApp {
    fn new(
        theme_id: DawThemeId,
        initial_state: ArticulationLaneCanvasState,
        width: f32,
        height: f32,
    ) -> Self {
        Self {
            theme_id,
            initial_state,
            width,
            height,
        }
    }
}

impl Application for ArticulationLaneTestApp {
    type State = ArticulationLaneCanvasState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(lane_event) = event.action::<ArticulationLaneEvent>(ctx) {
            apply_articulation_lane_event(state, &lane_event);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let tokens = StudioThemeTokens::for_theme(self.theme_id);
        let _ =
            build_articulation_lane_canvas_view(tokens, state, self.width, self.height, builder);
    }
}

fn articulation_lane_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/articulation_lane_canvas_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read articulation_lane_canvas_ui dir");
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
    let files = articulation_lane_source_files();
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
        "EXPMAP-W1",
        "EXPMAP-W2",
        "EXPMAP-W3",
        "EXPMAP-W4",
        "EXPMAP-W5",
        "Draw2d",
        "ViewBuilder",
        "BTreeMap",
        "BTreeSet",
        "NaN",
        "RFC",
        "ADR",
        "JSON",
        "OffscreenTestHarness",
        "ExpressionMap",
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

    assert!(format_quantize_badge(16).contains("1/16"));
    assert!(format_zoom_badge(1.5).contains("1.5x"));
    assert!(format_zoom_badge(f32::NAN).contains("1.0x"));
    assert!(format_group_header(0, "弓法与连奏", false).contains("组1"));
    assert!(format_bar_label(3).contains("第 3 小节"));
    assert!(format_lookahead_ms(85.0).contains("-85 ms"));
    assert!(format_lookahead_ms(f32::NAN).contains("-0 ms"));
    assert!(format_clamped_readout(0).contains("正常"));
    assert!(format_clamped_readout(2).contains("2 处"));
    assert!(format_dynamic_zone_readout(96, 82).contains("f"));
    assert_eq!(dynamic_marking_for_value(12), "pp");
    assert_eq!(dynamic_marking_for_value(40), "mp");
    assert_eq!(dynamic_marking_for_value(64), "mf");
    assert_eq!(dynamic_marking_for_value(92), "f");
    assert_eq!(dynamic_marking_for_value(120), "ff");
    assert!(format_trigger_summary("C0", 1).contains("通道 1"));
    assert!(format_footer_summary(3, 4, 4, 7, 7).contains("互斥组 3"));
}

#[test]
fn articulation_lane_all_four_themes_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let colors = ArticulationLaneColors::for_theme(theme_id);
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
            contrast_ratio(colors.text_primary, colors.overlay_bg) >= min_text_ratio,
            "theme {:?} primary text on overlay_bg below {}",
            theme_id,
            min_text_ratio
        );
        assert!(
            contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= 4.5,
            "theme {:?} lcd digits contrast below 4.5",
            theme_id
        );
        assert!(
            contrast_ratio(colors.text_on_accent, colors.accent_primary) >= 4.5,
            "theme {:?} text_on_accent contrast below 4.5",
            theme_id
        );

        let mut distinct_curves = BTreeSet::new();
        for c in [colors.cc1_line, colors.cc11_line, colors.playhead] {
            distinct_curves.insert((c.r, c.g, c.b));
        }
        assert!(distinct_curves.len() >= 2);
    }

    for legacy_id in [
        StudioThemeId::MidnightStudio,
        StudioThemeId::WarmAnalog,
        StudioThemeId::DaylightHighContrast,
    ] {
        let bridged = ArticulationLaneColors::for_studio_theme(legacy_id);
        assert!(contrast_ratio(bridged.text_primary, bridged.card_bg) >= 4.5);
    }
}

#[test]
fn articulation_lane_full_load_primitive_budget_hard_cap() {
    const {
        assert!(ARTICULATION_LANE_MAX_PRIMITIVES == 1300);
        assert!(ARTICULATION_LANE_MAX_PRIMITIVES + 1050 <= 2350);
        assert!(ARTICULATION_LANE_MAX_PRIMITIVES + 1050 <= 2400);
        assert!(
            MAX_TOOLBAR_PRIMITIVES + MAX_SWIMLANES_PRIMITIVES + MAX_DYNAMIC_CURVE_PRIMITIVES
                <= ARTICULATION_LANE_MAX_PRIMITIVES
        );
    }

    let mut state =
        ArticulationLaneCanvasState::orchestral_strings_demo(ArticulationLaneMode::LinkedOverlay);
    state.groups = (0..8)
        .map(|g| SwimlaneGroupVm {
            group_id: g,
            name: format!("互斥组{}", usize::from(g) + 1),
            color_index: usize::from(g),
            collapsed: false,
        })
        .collect();
    state.spans = (0..64)
        .map(|i| {
            let group_id = (i % 8) as u8;
            let start = (i as u64) * 480;
            let is_attr = i % 3 == 0;
            ArticulationSpanVm {
                id: (i as u32) + 1,
                group_id,
                kind: if is_attr {
                    ArticulationKind::Attribute
                } else {
                    ArticulationKind::Direction
                },
                label: if is_attr {
                    "跳音".to_string()
                } else {
                    "连奏".to_string()
                },
                keyswitch_label: "C0".to_string(),
                channel_one_based: 1,
                start_tick: start,
                end_tick: start + 420,
                lookahead_ms: 80.0,
                lookahead_ticks: 240,
                is_clamped: i < 4,
                is_legato_overlap: i % 2 == 0,
            }
        })
        .collect();
    state.cc1_points = (0..48)
        .map(|i| {
            DynamicCurvePointVm::new(
                (i as u64) * (DEFAULT_TICKS_PER_BAR * 8 / 47),
                ((i * 7 + 20) % 127) as u8,
                0.0,
            )
        })
        .collect();
    state.cc11_points = (0..48)
        .map(|i| {
            DynamicCurvePointVm::new(
                (i as u64) * (DEFAULT_TICKS_PER_BAR * 8 / 47),
                ((i * 5 + 36) % 127) as u8,
                0.0,
            )
        })
        .collect();

    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        for mode in ArticulationLaneMode::ALL {
            state.mode = mode;
            for (w, h) in [(1280.0_f32, 800.0_f32), (1024.0_f32, 720.0_f32)] {
                let mut cmds = Vec::new();
                let stats = ArticulationLaneCanvasView::render_with_stats(
                    &mut cmds,
                    Rect::new(0.0, 0.0, w, h),
                    tokens,
                    &state,
                );
                assert_eq!(stats.total_primitives, cmds.len());
                assert!(stats.total_primitives > 40);
                assert!(
                    stats.total_primitives <= ARTICULATION_LANE_MAX_PRIMITIVES,
                    "primitive count {} exceeded {}",
                    stats.total_primitives,
                    ARTICULATION_LANE_MAX_PRIMITIVES
                );
                assert!(stats.toolbar_primitives <= MAX_TOOLBAR_PRIMITIVES);
                assert!(stats.swimlanes_primitives <= MAX_SWIMLANES_PRIMITIVES);
                assert!(stats.dynamic_curve_primitives <= MAX_DYNAMIC_CURVE_PRIMITIVES);
            }
        }
    }
}

#[test]
fn articulation_lane_pointer_interaction_and_state_machine() {
    let mut state =
        ArticulationLaneCanvasState::orchestral_strings_demo(ArticulationLaneMode::LinkedOverlay);
    let rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
    let metrics = ArticulationLaneLayoutMetrics::compute(rect, &state);
    let center = |r: Rect| [r.origin.x + r.size.x * 0.5, r.origin.y + r.size.y * 0.5];

    let mode_ev = ArticulationLaneCanvasView::handle_pointer_event(
        rect,
        center(metrics.mode_pill_rects[0]),
        true,
        false,
        &mut state,
    );
    assert_eq!(
        mode_ev,
        vec![ArticulationLaneEvent::SelectLaneMode(
            ArticulationLaneMode::ArticulationOnly
        )]
    );
    apply_articulation_lane_event(&mut state, &mode_ev[0]);
    assert_eq!(state.mode, ArticulationLaneMode::ArticulationOnly);

    apply_articulation_lane_event(
        &mut state,
        &ArticulationLaneEvent::SelectLaneMode(ArticulationLaneMode::LinkedOverlay),
    );
    let metrics = ArticulationLaneLayoutMetrics::compute(rect, &state);

    let filter_ev = ArticulationLaneCanvasView::handle_pointer_event(
        rect,
        center(metrics.filter_group_rects[0].1),
        true,
        false,
        &mut state,
    );
    assert_eq!(
        filter_ev,
        vec![ArticulationLaneEvent::SetGroupFilter(Some(0))]
    );
    apply_articulation_lane_event(&mut state, &filter_ev[0]);
    assert_eq!(state.visible_groups().len(), 1);

    let all_ev = ArticulationLaneCanvasView::handle_pointer_event(
        rect,
        center(metrics.filter_all_rect),
        true,
        false,
        &mut state,
    );
    apply_articulation_lane_event(&mut state, &all_ev[0]);
    assert_eq!(state.visible_groups().len(), 3);

    let la_ev = ArticulationLaneCanvasView::handle_pointer_event(
        rect,
        center(metrics.lookahead_toggle_rect),
        true,
        false,
        &mut state,
    );
    assert_eq!(
        la_ev,
        vec![ArticulationLaneEvent::ToggleLookaheadMarkers(false)]
    );
    apply_articulation_lane_event(&mut state, &la_ev[0]);
    assert!(!state.show_lookahead_markers);

    let quant_ev = ArticulationLaneCanvasView::handle_pointer_event(
        rect,
        center(metrics.quantize_badge_rect),
        true,
        false,
        &mut state,
    );
    apply_articulation_lane_event(&mut state, &quant_ev[0]);
    assert_eq!(state.quantize_divisor, 32);

    let collapse_ev = ArticulationLaneCanvasView::handle_pointer_event(
        rect,
        center(metrics.group_row_rects[1].1),
        true,
        false,
        &mut state,
    );
    assert_eq!(
        collapse_ev,
        vec![ArticulationLaneEvent::ToggleGroupCollapse(1)]
    );
    apply_articulation_lane_event(&mut state, &collapse_ev[0]);
    assert!(state.groups[1].collapsed);

    let cc11_rect = metrics.cc11_toggle_rect.expect("cc11 toggle");
    let layer_ev = ArticulationLaneCanvasView::handle_pointer_event(
        rect,
        center(cc11_rect),
        true,
        false,
        &mut state,
    );
    assert_eq!(
        layer_ev,
        vec![ArticulationLaneEvent::SelectDynamicLayer(
            DynamicCurveLayer::Cc11Expression
        )]
    );
    apply_articulation_lane_event(&mut state, &layer_ev[0]);
    assert_eq!(
        state.active_dynamic_layer,
        DynamicCurveLayer::Cc11Expression
    );

    let dyn_plot = metrics.dynamics_plot_rect.expect("dynamics plot");
    let before_cc11 = state.cc11_points.len();
    let add_ev = ArticulationLaneCanvasView::handle_pointer_event(
        rect,
        [
            dyn_plot.origin.x + dyn_plot.size.x * 0.31,
            dyn_plot.origin.y + dyn_plot.size.y * 0.35,
        ],
        true,
        false,
        &mut state,
    );
    assert!(matches!(
        add_ev.as_slice(),
        [ArticulationLaneEvent::AddDynamicNode {
            layer: DynamicCurveLayer::Cc11Expression,
            ..
        }]
    ));
    apply_articulation_lane_event(&mut state, &add_ev[0]);
    assert_eq!(state.cc11_points.len(), before_cc11 + 1);

    let nan_ev = ArticulationLaneCanvasView::handle_pointer_event(
        rect,
        [f32::NAN, 120.0],
        true,
        false,
        &mut state,
    );
    assert!(nan_ev.is_empty());
}

#[test]
fn articulation_lane_offscreen_render_visual_acceptance() {
    let capture_dir = std::env::var_os("ARTICULATION_LANE_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create articulation lane capture dir");
    }

    let dark_1280 =
        ArticulationLaneCanvasState::orchestral_strings_demo(ArticulationLaneMode::LinkedOverlay);

    let mut light_1280 =
        ArticulationLaneCanvasState::orchestral_strings_demo(ArticulationLaneMode::LinkedOverlay);
    light_1280.hovered_span_id = Some(1);
    light_1280.selected_span_ids.clear();
    light_1280.selected_span_ids.insert(1);
    light_1280.active_dynamic_layer = DynamicCurveLayer::Cc11Expression;

    let mut dark_1024 =
        ArticulationLaneCanvasState::orchestral_strings_demo(ArticulationLaneMode::LinkedOverlay);
    dark_1024.playhead_tick = DEFAULT_TICKS_PER_BAR * 5 + 480;

    let mut light_1024 =
        ArticulationLaneCanvasState::orchestral_strings_demo(ArticulationLaneMode::LinkedOverlay);
    light_1024.zoom = 1.5;

    let cases = [
        (
            "articulation_lane_canvas_dark_1280x800",
            DawThemeId::Dark,
            dark_1280,
            1280u32,
            800u32,
        ),
        (
            "articulation_lane_canvas_light_1280x800",
            DawThemeId::Light,
            light_1280,
            1280u32,
            800u32,
        ),
        (
            "articulation_lane_canvas_dark_1024x720",
            DawThemeId::Dark,
            dark_1024,
            1024u32,
            720u32,
        ),
        (
            "articulation_lane_canvas_light_1024x720",
            DawThemeId::Light,
            light_1024,
            1024u32,
            720u32,
        ),
    ];

    let mut pair_1280 = Vec::new();
    for (name, theme_id, state, width, height) in cases {
        let app = ArticulationLaneTestApp::new(theme_id, state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render articulation lane canvas frame");

        let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ARTICULATION_LANE_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ARTICULATION_LANE_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save articulation lane png");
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
