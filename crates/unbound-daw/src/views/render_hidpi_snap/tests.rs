use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::render_hidpi_snap::{
    AlignmentViolationKind, BaselineAligner, DEFAULT_PHYSICAL_TOLERANCE_PX, HiDpiAlignmentAuditor,
    HiDpiPreset, HiDpiScaleContext, HiDpiScaleError, PixelSnapper, RenderHiDpiPreviewState,
    TextAnchorKind, UI_COPY_CATALOG, build_hidpi_snap_preview_commands,
    build_render_hidpi_preview_panel,
};
use crate::views::studio_theme::DawThemeId;

struct RenderHiDpiHarnessApp {
    state: RenderHiDpiPreviewState,
    width: f32,
    height: f32,
}

impl Application for RenderHiDpiHarnessApp {
    type State = RenderHiDpiPreviewState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state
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
        build_render_hidpi_preview_panel(state, self.width, self.height, builder);
    }
}

#[test]
fn scale_context_validates_all_five_presets_and_rejects_invalid_scales() {
    for preset in HiDpiPreset::ALL {
        let ctx = HiDpiScaleContext::from_preset(preset);
        assert_eq!(ctx.preset(), Some(preset));
        assert_eq!(ctx.scale_percent(), preset.scale_percent());
        assert_eq!(ctx.scale_milli(), preset.scale_milli());
        assert!((ctx.scale_factor() - preset.scale_factor()).abs() < 1e-6);

        let parsed = HiDpiScaleContext::try_new(preset.scale_factor()).expect("valid preset");
        assert_eq!(parsed.scale_milli(), ctx.scale_milli());
    }

    let custom = HiDpiScaleContext::try_new(1.75).expect("valid custom scale");
    assert_eq!(custom.preset(), None);
    assert_eq!(custom.scale_milli(), 1750);
    assert!(custom.is_fractional());

    assert_eq!(
        HiDpiScaleContext::try_new(f32::NAN),
        Err(HiDpiScaleError::NonFiniteScale)
    );
    assert_eq!(
        HiDpiScaleContext::try_new(f32::INFINITY),
        Err(HiDpiScaleError::NonFiniteScale)
    );
    assert_eq!(
        HiDpiScaleContext::try_new(f32::NEG_INFINITY),
        Err(HiDpiScaleError::NonFiniteScale)
    );
    assert_eq!(
        HiDpiScaleContext::try_new(0.0),
        Err(HiDpiScaleError::NonPositiveScale)
    );
    assert_eq!(
        HiDpiScaleContext::try_new(-1.5),
        Err(HiDpiScaleError::NonPositiveScale)
    );
    assert_eq!(
        HiDpiScaleContext::try_new(0.25),
        Err(HiDpiScaleError::OutOfRangeScale)
    );
    assert_eq!(
        HiDpiScaleContext::try_new(12.0),
        Err(HiDpiScaleError::OutOfRangeScale)
    );

    assert_eq!(
        HiDpiScaleContext::from_raw_sanitized(f32::NAN).scale_factor(),
        1.0
    );
    assert_eq!(
        HiDpiScaleContext::from_raw_sanitized(-2.0).scale_factor(),
        1.0
    );
    assert_eq!(
        HiDpiScaleContext::from_raw_sanitized(99.0).scale_factor(),
        8.0
    );
}

#[test]
fn hairline_and_even_stroke_snapping_zero_error_across_all_five_scales() {
    let raw_coords = [0.0_f32, 0.37, 1.13, 13.7, 48.25, 127.83, 511.6, 1024.91];

    for preset in HiDpiPreset::ALL {
        let ctx = HiDpiScaleContext::from_preset(preset);
        let snapper = PixelSnapper::new(ctx);
        let auditor = HiDpiAlignmentAuditor::with_default_tolerance(ctx);

        let hairline = snapper.snap_hairline_stroke();
        assert_eq!(hairline.physical_pixels, 1);
        assert!(hairline.is_odd_physical);

        for (idx, &coord) in raw_coords.iter().enumerate() {
            let vline = snapper.snap_vertical_line(coord, 0.33, 240.77, hairline.logical_width);
            assert!(
                auditor.audit_snapped_line(idx, vline).is_none(),
                "hairline vertical drift at scale {}x coord {}",
                preset.scale_factor(),
                coord
            );
            let center_err = auditor.half_pixel_center_error(vline.start.x);
            assert!(
                center_err <= auditor.effective_tolerance_for(vline.start.x),
                "expected <= effective physical center tolerance, got {center_err}"
            );
            if coord <= 512.0 {
                assert!(
                    center_err < DEFAULT_PHYSICAL_TOLERANCE_PX,
                    "expected < 1e-4 physical center error, got {center_err}"
                );
            }

            let hline = snapper.snap_horizontal_line(1.2, 640.8, coord, hairline.logical_width);
            assert!(
                auditor.audit_snapped_line(idx, hline).is_none(),
                "hairline horizontal drift at scale {}x coord {}",
                preset.scale_factor(),
                coord
            );

            let even_stroke = snapper.snap_stroke(2.0 / ctx.scale_factor());
            assert_eq!(even_stroke.physical_pixels, 2);
            assert!(!even_stroke.is_odd_physical);
            let even_line =
                snapper.snap_vertical_line(coord, 0.0, 120.0, even_stroke.logical_width);
            assert!(auditor.audit_snapped_line(idx, even_line).is_none());
            assert!(
                auditor.integer_pixel_error(even_line.start.x)
                    <= auditor.effective_tolerance_for(even_line.start.x)
            );
        }
    }
}

#[test]
fn minimum_physical_stroke_protection_prevents_subpixel_dropout() {
    for preset in HiDpiPreset::ALL {
        let ctx = HiDpiScaleContext::from_preset(preset);
        let snapper = PixelSnapper::new(ctx);
        for requested in [0.0_f32, -1.0, f32::NAN, 0.1, 0.25, 0.5, 0.65, 0.75] {
            let stroke = snapper.snap_stroke(requested);
            assert!(stroke.physical_pixels >= 1);
            let physical_w = ctx.to_physical(stroke.logical_width);
            assert!(physical_w + DEFAULT_PHYSICAL_TOLERANCE_PX >= 1.0);
        }
    }
}

#[test]
fn rect_four_edges_snap_with_zero_physical_error_across_all_five_scales() {
    let sample_rects = [
        Rect::new(0.13, 0.27, 100.41, 42.63),
        Rect::new(15.7, 28.3, 240.9, 64.1),
        Rect::new(333.33, 111.11, 0.2, 0.2),
        Rect::new(768.45, 512.88, 319.72, 188.34),
    ];

    for preset in HiDpiPreset::ALL {
        let ctx = HiDpiScaleContext::from_preset(preset);
        let snapper = PixelSnapper::new(ctx);
        let auditor = HiDpiAlignmentAuditor::with_default_tolerance(ctx);

        for (idx, &raw_rect) in sample_rects.iter().enumerate() {
            let snapped = snapper.snap_rect(raw_rect);
            assert!(snapped.width_physical() >= 1);
            assert!(snapped.height_physical() >= 1);
            let (max_err, violations) = auditor.audit_rect(idx, snapped.rect);
            assert!(
                violations.is_empty(),
                "rect violations at {}x: {violations:?}",
                preset.scale_factor()
            );
            let max_coord = (snapped.rect.origin.x + snapped.rect.size.x)
                .max(snapped.rect.origin.y + snapped.rect.size.y);
            assert!(
                max_err <= auditor.effective_tolerance_for(max_coord),
                "rect edge error {max_err} at {}x",
                preset.scale_factor()
            );
            if max_coord <= 512.0 {
                assert!(
                    max_err < DEFAULT_PHYSICAL_TOLERANCE_PX,
                    "rect edge error {max_err} at {}x",
                    preset.scale_factor()
                );
            }
        }
    }
}

#[test]
fn continuous_pan_100_frames_is_shimmer_free_across_all_five_scales() {
    for preset in HiDpiPreset::ALL {
        let ctx = HiDpiScaleContext::from_preset(preset);
        let auditor = HiDpiAlignmentAuditor::with_default_tolerance(ctx);

        let report = auditor.audit_pan_shimmer(100, 0.37, 24.5, 32, 1.0);
        assert!(
            report.is_shimmer_free(),
            "pan shimmer detected at {}x: {report:?}",
            preset.scale_factor()
        );
        assert_eq!(report.frames_checked, 100);
        assert_eq!(
            report.min_observed_physical_width,
            report.max_observed_physical_width
        );
        assert!(report.max_center_error_px < DEFAULT_PHYSICAL_TOLERANCE_PX);
    }
}

#[test]
fn baseline_aligner_eliminates_text_baseline_drift_across_all_five_scales() {
    let tick_xs = [12.3_f32, 60.7, 109.1, 157.5, 205.9, 254.3];
    let meter_ys = [18.4_f32, 54.6, 90.8, 127.0, 163.2];
    let font_sizes = [8.5_f32, 9.0, 9.5, 10.5, 12.0];

    for preset in HiDpiPreset::ALL {
        let ctx = HiDpiScaleContext::from_preset(preset);
        let aligner = BaselineAligner::new(ctx);
        let auditor = HiDpiAlignmentAuditor::with_default_tolerance(ctx);

        for &font_size in &font_sizes {
            let ruler_layouts = aligner.align_ruler_labels(&tick_xs, 19.35, 36.4, 14.2, font_size);
            let shared_baseline_px = ruler_layouts[0].physical_baseline_y;

            for (idx, layout) in ruler_layouts.iter().enumerate() {
                assert_eq!(
                    layout.physical_baseline_y,
                    shared_baseline_px,
                    "ruler baseline drifted between ticks at {}x",
                    preset.scale_factor()
                );
                let (baseline_err, violations) = auditor.audit_text_layout(idx, layout);
                assert!(
                    violations.is_empty(),
                    "ruler text layout violations at {}x: {violations:?}",
                    preset.scale_factor()
                );
                assert!(baseline_err < DEFAULT_PHYSICAL_TOLERANCE_PX);
            }

            let meter_layouts = aligner.align_vertical_scale_labels(
                &meter_ys,
                412.6,
                48.3,
                13.7,
                font_size,
                TextAnchorKind::MeterScale,
            );
            let shared_left_px = meter_layouts[0].physical_left;
            for (idx, layout) in meter_layouts.iter().enumerate() {
                assert_eq!(layout.physical_left, shared_left_px);
                let (baseline_err, violations) = auditor.audit_text_layout(idx, layout);
                assert!(violations.is_empty());
                assert!(baseline_err < DEFAULT_PHYSICAL_TOLERANCE_PX);
            }
        }
    }
}

#[test]
fn auditor_detects_unsnapped_commands_and_passes_snapped_pipeline() {
    let ctx = HiDpiScaleContext::from_preset(HiDpiPreset::Scale150);
    let snapper = PixelSnapper::new(ctx);
    let auditor = HiDpiAlignmentAuditor::with_default_tolerance(ctx);

    let unsnapped = vec![
        Draw2dCommand::Line {
            start: Vec2::new(10.17, 0.0),
            end: Vec2::new(10.17, 100.0),
            color: Draw2dColor::Token(Token::OUTLINE),
            width: 0.5,
            opacity: 1.0,
        },
        Draw2dCommand::Rect {
            rect: Rect::new(12.23, 8.41, 64.37, 22.19),
            fill: Draw2dColor::Token(Token::SURFACE_RAISED),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        },
        Draw2dCommand::text(
            Rect::new(14.3, 6.2, 40.5, 13.4),
            "1.1",
            9.5,
            Draw2dColor::Token(Token::ON_SURFACE),
        ),
    ];

    let bad_report = auditor.audit_commands(&unsnapped);
    assert!(!bad_report.is_clean());
    assert!(
        bad_report
            .violation_counts
            .contains_key(&AlignmentViolationKind::SubPhysicalStrokeWidth)
    );
    assert!(
        bad_report
            .violation_counts
            .contains_key(&AlignmentViolationKind::RectEdgeDrift)
    );

    let snapped = snapper.snap_draw_commands(&unsnapped);
    let good_report = auditor.audit_commands(&snapped);
    assert!(
        good_report.is_clean(),
        "snapped commands still had violations: {:?}",
        good_report.violations
    );
}

#[test]
fn preview_commands_pass_all_five_presets_and_are_deterministic() {
    let reports = HiDpiAlignmentAuditor::audit_all_five_presets(|ctx| {
        let state = RenderHiDpiPreviewState {
            theme_id: DawThemeId::Dark,
            scale: ctx,
            pan_offset_logical: 3.27,
        };
        build_hidpi_snap_preview_commands(&state, 960.0, 320.0)
    });

    assert_eq!(reports.len(), 5);
    for (percent, report) in &reports {
        assert!(
            report.is_clean(),
            "preview audit failed at {percent}%: {:?}",
            report.violations
        );
        assert!(report.checked_lines > 0);
        assert!(report.checked_rects > 0);
        assert!(report.checked_texts > 0);
    }

    let state = RenderHiDpiPreviewState::new(DawThemeId::Dark, HiDpiPreset::Scale125);
    let run_a = build_hidpi_snap_preview_commands(&state, 960.0, 320.0);
    let run_b = build_hidpi_snap_preview_commands(&state, 960.0, 320.0);
    assert_eq!(run_a, run_b);
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden = [
        "ADR",
        "Issue",
        "PR",
        "RFC",
        "RENDER-W2",
        "HiDPI",
        "LOD",
        "Draw2d",
        "Snapper",
        "PixelSnapper",
        "Subpixel",
        "Shimmer",
        "Token",
        "ViewBuilder",
        "Vulkan",
        "FFI",
        "MCP",
        "unbound-ui",
    ];
    for &entry in UI_COPY_CATALOG {
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch)),
            "UI copy entry must contain natural Simplified Chinese: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "unexpected internal token {token} in UI copy: {entry}"
            );
        }
    }
}

#[test]
fn render_hidpi_snap_offscreen_preview_dark_and_light() {
    let out_dir = std::env::var_os("UNBOUND_HIDPI_SNAP_SCREENSHOT_DIR").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        fs::create_dir_all(dir).expect("create screenshot dir");
    }

    let mut samples = Vec::new();
    for (theme_id, slug) in [(DawThemeId::Dark, "dark"), (DawThemeId::Light, "light")] {
        let state = RenderHiDpiPreviewState::new(theme_id, HiDpiPreset::Scale150);
        let app = RenderHiDpiHarnessApp {
            state,
            width: 1280.0,
            height: 720.0,
        };
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 720) else {
            continue;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness.render_frame(0.0).expect("render offscreen frame");
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 720.0);
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &out_dir {
            let png_path = dir.join(format!("render-hidpi-snap-150-{slug}.png"));
            img.save_png(&png_path).expect("save hidpi preview png");
        }

        let mut grid = Vec::with_capacity(64);
        for gy in 0..8 {
            for gx in 0..8 {
                let px = (gx * 1280 / 8).min(1279);
                let py = (gy * 720 / 8).min(719);
                grid.push(img.pixel(px, py));
            }
        }
        samples.push(grid);
    }

    if samples.len() == 2 {
        assert_ne!(
            samples[0], samples[1],
            "dark and light renders must visually differ"
        );
    }
}
