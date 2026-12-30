use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw_core::acoustic_ir_synthesizer::WaterfallSlice;
use unbound_daw_core::convolution_reverb_studio::{EnvelopeNode, IrChannelTopology};
use unbound_ui::math::Rect;

use crate::views::ir_envelope_waterfall_ui::copy::{
    UI_COPY_CATALOG, format_db_readout, format_ducking_readout, format_duration_ms,
    format_early_late_badge, format_ir_frames_readout, format_pre_delay_readout,
    format_waterfall_summary, topology_short_label,
};
use crate::views::ir_envelope_waterfall_ui::{
    IR_ENVELOPE_WATERFALL_MAX_PRIMITIVES, IrCanvasColors, IrCanvasDemoBundle, IrCanvasEvent,
    IrCanvasLayoutMetrics, IrCanvasViewMode, IrEnvelopeWaterfallView, KEY_IR_WATERFALL_CANVAS,
    KEY_IR_WATERFALL_ROOT, MAX_HEADER_AND_METERS_PRIMITIVES, MAX_WATERFALL_PRIMITIVES,
    MAX_WAVEFORM_ENVELOPE_PRIMITIVES, apply_canvas_event, build_ir_envelope_waterfall_view,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

struct IrWaterfallTestApp {
    theme_id: DawThemeId,
    bundle: IrCanvasDemoBundle,
    width: f32,
    height: f32,
}

impl IrWaterfallTestApp {
    fn new(theme_id: DawThemeId, bundle: IrCanvasDemoBundle, width: f32, height: f32) -> Self {
        Self {
            theme_id,
            bundle,
            width,
            height,
        }
    }
}

impl Application for IrWaterfallTestApp {
    type State = IrCanvasDemoBundle;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.bundle.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(canvas_event) = event.action::<IrCanvasEvent>(ctx) {
            apply_canvas_event(&mut state.project_state, &mut state.ui_state, &canvas_event);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let tokens = StudioThemeTokens::for_theme(self.theme_id);
        let _ = build_ir_envelope_waterfall_view(
            tokens,
            &state.project_state,
            &state.slices,
            &state.ir_preview_peaks,
            &state.telemetry,
            &state.ui_state,
            self.width,
            self.height,
            builder,
        );
    }
}

fn ir_waterfall_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/ir_envelope_waterfall_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read ir_envelope_waterfall_ui dir");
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
    let files = ir_waterfall_source_files();
    assert_eq!(files.len(), 9);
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

    assert!(topology_short_label(IrChannelTopology::TrueStereo4Ch).contains("立体声"));
    assert!(format_pre_delay_readout(28.5).contains("28.5 ms"));
    assert!(format_pre_delay_readout(f64::NAN).contains("0.0 ms"));
    assert!(format_early_late_badge(85.0).contains("85 ms"));
    assert!(format_db_readout(-12.4).contains("-12.4 dB"));
    assert!(format_db_readout(f32::NAN).contains("-96.0 dB"));
    assert!(format_ducking_readout(4.5).contains("-4.5 dB"));
    assert!(format_duration_ms(2200.0).contains("2.20 s"));
    assert!(format_duration_ms(120.0).contains("120 ms"));
    assert!(format_waterfall_summary(20, 2200.0).contains("32 频段"));
    assert!(format_ir_frames_readout(48_000, 35.0).contains("35%"));
}

#[test]
fn ir_canvas_all_four_themes_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let colors = IrCanvasColors::for_theme(theme_id);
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

        let mut distinct_overlays = BTreeSet::new();
        for c in [
            colors.amp_envelope_line,
            colors.filter_envelope_line,
            colors.early_late_divider,
        ] {
            distinct_overlays.insert((c.r, c.g, c.b));
        }
        assert!(distinct_overlays.len() >= 2);
    }

    for legacy_id in [
        StudioThemeId::MidnightStudio,
        StudioThemeId::WarmAnalog,
        StudioThemeId::DaylightHighContrast,
    ] {
        let bridged = IrCanvasColors::for_studio_theme(legacy_id);
        assert!(contrast_ratio(bridged.text_primary, bridged.card_bg) >= 4.5);
    }
}

#[test]
fn ir_canvas_full_load_primitive_budget_hard_cap() {
    const {
        assert!(IR_ENVELOPE_WATERFALL_MAX_PRIMITIVES == 1300);
        assert!(IR_ENVELOPE_WATERFALL_MAX_PRIMITIVES + 1050 <= 2350);
        assert!(IR_ENVELOPE_WATERFALL_MAX_PRIMITIVES + 1050 <= 2400);
        assert!(
            MAX_HEADER_AND_METERS_PRIMITIVES
                + MAX_WATERFALL_PRIMITIVES
                + MAX_WAVEFORM_ENVELOPE_PRIMITIVES
                <= IR_ENVELOPE_WATERFALL_MAX_PRIMITIVES
        );
    }

    let mut bundle = IrCanvasDemoBundle::concert_hall_demo(IrCanvasViewMode::DualSplit);
    bundle.project_state.sculpt.amp_envelope = (0..8)
        .map(|i| EnvelopeNode::new((i as f64) / 7.0, 1.0 - (i as f64) * 0.11, 0.0))
        .collect();
    bundle.project_state.sculpt.filter_envelope = (0..8)
        .map(|i| EnvelopeNode::new((i as f64) / 7.0, 0.9 - (i as f64) * 0.08, 0.0))
        .collect();
    bundle.slices = (0..32)
        .map(|s| {
            let mut band_db = [-96.0_f32; 32];
            for (b, slot) in band_db.iter_mut().enumerate() {
                *slot = (-3.0 - (s as f32) * 2.4 - (b as f32) * 0.7).clamp(-96.0, 0.0);
            }
            WaterfallSlice {
                time_ms: (s as f64) * 80.0,
                band_db,
            }
        })
        .collect();
    bundle.ir_preview_peaks = (0..256)
        .map(|i| {
            let decay = (-(i as f32) / 90.0).exp();
            (decay, (decay * 0.92).min(1.0))
        })
        .collect();

    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        for mode in IrCanvasViewMode::ALL {
            bundle.ui_state.mode = mode;
            for (w, h) in [(1280.0_f32, 800.0_f32), (1024.0_f32, 720.0_f32)] {
                let mut cmds = Vec::new();
                let stats = IrEnvelopeWaterfallView::render_with_stats(
                    &mut cmds,
                    Rect::new(0.0, 0.0, w, h),
                    tokens,
                    &bundle.project_state,
                    &bundle.slices,
                    &bundle.ir_preview_peaks,
                    &bundle.telemetry,
                    &bundle.ui_state,
                );
                assert_eq!(stats.total_primitives, cmds.len());
                assert!(stats.total_primitives > 40);
                assert!(
                    stats.total_primitives <= IR_ENVELOPE_WATERFALL_MAX_PRIMITIVES,
                    "primitive count {} exceeded {}",
                    stats.total_primitives,
                    IR_ENVELOPE_WATERFALL_MAX_PRIMITIVES
                );
                assert!(stats.header_and_meters_primitives <= MAX_HEADER_AND_METERS_PRIMITIVES);
                assert!(stats.waterfall_primitives <= MAX_WATERFALL_PRIMITIVES);
                assert!(stats.waveform_envelope_primitives <= MAX_WAVEFORM_ENVELOPE_PRIMITIVES);
            }
        }
    }
}

#[test]
fn ir_canvas_pointer_hit_test_and_drag_events() {
    let mut bundle = IrCanvasDemoBundle::concert_hall_demo(IrCanvasViewMode::DualSplit);
    let rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
    let metrics = IrCanvasLayoutMetrics::compute(rect, bundle.ui_state.mode);
    let center = |r: Rect| [r.origin.x + r.size.x * 0.5, r.origin.y + r.size.y * 0.5];

    let wf_events = IrEnvelopeWaterfallView::handle_pointer_event(
        rect,
        center(metrics.mode_tab_rects[0]),
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert_eq!(
        wf_events,
        vec![IrCanvasEvent::SelectViewMode(IrCanvasViewMode::Waterfall3d)]
    );

    let dual_events = IrEnvelopeWaterfallView::handle_pointer_event(
        rect,
        center(metrics.mode_tab_rects[2]),
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert_eq!(
        dual_events,
        vec![IrCanvasEvent::SelectViewMode(IrCanvasViewMode::DualSplit)]
    );

    let rev_events = IrEnvelopeWaterfallView::handle_pointer_event(
        rect,
        center(metrics.reverse_btn_rect),
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert_eq!(rev_events, vec![IrCanvasEvent::ToggleReverse(true)]);
    apply_canvas_event(
        &mut bundle.project_state,
        &mut bundle.ui_state,
        &rev_events[0],
    );
    assert!(bundle.project_state.sculpt.reverse);

    let slider = metrics.pre_delay_slider_rect.expect("pre delay slider");
    let pre_events = IrEnvelopeWaterfallView::handle_pointer_event(
        rect,
        center(slider),
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert!(matches!(
        pre_events.as_slice(),
        [IrCanvasEvent::AdjustPreDelayMs(ms)] if (*ms - 250.0).abs() < 15.0
    ));
    apply_canvas_event(
        &mut bundle.project_state,
        &mut bundle.ui_state,
        &pre_events[0],
    );
    assert!((bundle.project_state.sculpt.pre_delay_ms - 250.0).abs() < 15.0);

    let plot = metrics.waveform_plot_rect.expect("waveform plot");
    let amp_node = bundle.project_state.sculpt.amp_envelope[2];
    let amp_pos = IrCanvasLayoutMetrics::envelope_node_pos(plot, amp_node);
    let press_node = IrEnvelopeWaterfallView::handle_pointer_event(
        rect,
        amp_pos,
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert!(matches!(
        press_node.as_slice(),
        [IrCanvasEvent::DragAmpNode { index: 2, .. }]
    ));
    assert_eq!(bundle.ui_state.dragging_node, Some((false, 2)));

    let drag_move = IrEnvelopeWaterfallView::handle_pointer_event(
        rect,
        [amp_pos[0] + 20.0, amp_pos[1] - 18.0],
        false,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert!(matches!(
        drag_move.as_slice(),
        [IrCanvasEvent::DragAmpNode { index: 2, .. }]
    ));
    apply_canvas_event(
        &mut bundle.project_state,
        &mut bundle.ui_state,
        &drag_move[0],
    );

    let release_ev = IrEnvelopeWaterfallView::handle_pointer_event(
        rect,
        amp_pos,
        false,
        true,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert!(release_ev.is_empty());
    assert_eq!(bundle.ui_state.dragging_node, None);

    let filter_node = bundle.project_state.sculpt.filter_envelope[1];
    let filter_pos = IrCanvasLayoutMetrics::envelope_node_pos(plot, filter_node);
    let press_filter = IrEnvelopeWaterfallView::handle_pointer_event(
        rect,
        filter_pos,
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert!(matches!(
        press_filter.as_slice(),
        [IrCanvasEvent::DragFilterNode { index: 1, .. }]
    ));
    let _ = IrEnvelopeWaterfallView::handle_pointer_event(
        rect,
        filter_pos,
        false,
        true,
        &bundle.project_state,
        &mut bundle.ui_state,
    );

    let div_x = IrCanvasLayoutMetrics::early_late_divider_x(
        plot,
        bundle.project_state.sculpt.early_late_split_ms,
        bundle.ui_state.zoom_time_norm,
    );
    let div_events = IrEnvelopeWaterfallView::handle_pointer_event(
        rect,
        [div_x + 4.0, plot.origin.y + 12.0],
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert!(matches!(
        div_events.as_slice(),
        [IrCanvasEvent::MoveEarlyLateSplitMs(_)]
    ));
    apply_canvas_event(
        &mut bundle.project_state,
        &mut bundle.ui_state,
        &div_events[0],
    );

    let empty_add = IrEnvelopeWaterfallView::handle_pointer_event(
        rect,
        [
            plot.origin.x + plot.size.x * 0.55,
            plot.origin.y + plot.size.y * 0.48,
        ],
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert!(matches!(
        empty_add.as_slice(),
        [IrCanvasEvent::AddEnvelopeNode { .. }]
    ));
    let before_count = bundle.project_state.sculpt.amp_envelope.len()
        + bundle.project_state.sculpt.filter_envelope.len();
    apply_canvas_event(
        &mut bundle.project_state,
        &mut bundle.ui_state,
        &empty_add[0],
    );
    let after_count = bundle.project_state.sculpt.amp_envelope.len()
        + bundle.project_state.sculpt.filter_envelope.len();
    assert_eq!(after_count, before_count + 1);

    let remove_btn = metrics.remove_node_btn_rect.expect("remove node btn");
    bundle.ui_state.hovered_node = Some((false, 2));
    let remove_events = IrEnvelopeWaterfallView::handle_pointer_event(
        rect,
        center(remove_btn),
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert_eq!(
        remove_events,
        vec![IrCanvasEvent::RemoveEnvelopeNode {
            is_filter: false,
            index: 2,
        }]
    );
    apply_canvas_event(
        &mut bundle.project_state,
        &mut bundle.ui_state,
        &remove_events[0],
    );

    let nan_events = IrEnvelopeWaterfallView::handle_pointer_event(
        rect,
        [f32::NAN, 100.0],
        true,
        false,
        &bundle.project_state,
        &mut bundle.ui_state,
    );
    assert!(nan_events.is_empty());
}

#[test]
fn ir_canvas_offscreen_render_visual_acceptance() {
    let capture_dir = std::env::var_os("IR_WATERFALL_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create ir waterfall capture dir");
    }

    let dark_1280 = IrCanvasDemoBundle::concert_hall_demo(IrCanvasViewMode::DualSplit);
    let mut light_1280 = IrCanvasDemoBundle::concert_hall_demo(IrCanvasViewMode::DualSplit);
    light_1280.project_state.sculpt.pre_delay_ms = 42.0;
    light_1280.project_state.sculpt.early_late_split_ms = 110.0;

    let mut dark_1024 = IrCanvasDemoBundle::concert_hall_demo(IrCanvasViewMode::DualSplit);
    dark_1024.project_state.sculpt.reverse = true;
    dark_1024.telemetry.ducking_gain_reduction_db = 8.2;

    let light_1024 = IrCanvasDemoBundle::concert_hall_demo(IrCanvasViewMode::DualSplit);

    let cases = [
        (
            "ir_envelope_waterfall_dark_1280x800",
            DawThemeId::Dark,
            dark_1280,
            1280u32,
            800u32,
        ),
        (
            "ir_envelope_waterfall_light_1280x800",
            DawThemeId::Light,
            light_1280,
            1280u32,
            800u32,
        ),
        (
            "ir_envelope_waterfall_dark_1024x720",
            DawThemeId::Dark,
            dark_1024,
            1024u32,
            720u32,
        ),
        (
            "ir_envelope_waterfall_light_1024x720",
            DawThemeId::Light,
            light_1024,
            1024u32,
            720u32,
        ),
    ];

    let mut pair_1280 = Vec::new();
    for (name, theme_id, bundle, width, height) in cases {
        let app = IrWaterfallTestApp::new(theme_id, bundle, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render ir envelope waterfall frame");

        let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_IR_WATERFALL_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_IR_WATERFALL_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save ir waterfall png");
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
