use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Rect;

use crate::views::render_perf_inspector::copy::UI_COPY_CATALOG;
use crate::views::render_perf_inspector::state::{
    RENDER_PERF_INSPECTOR_MAX_FRAME_PRIMITIVES, RenderHealthLevel, RenderModeLabel,
    RenderPerfInspectorAction, RenderPerfInspectorState, RenderPerfInspectorViewportMetrics,
    RenderPerfSummary, RenderQualityPreference,
};
use crate::views::render_perf_inspector::stress_bench_suite::{
    STRESS_AUTOMATION_POINT_COUNT, STRESS_CLIPS_PER_TRACK, STRESS_HIDPI_SCALES,
    STRESS_MAX_FRAME_PRIMITIVES, STRESS_MIN_CACHE_HIT_RATE_PERCENT,
    STRESS_MIN_CACHE_SPEEDUP_PERCENT, STRESS_NOTE_COUNT, STRESS_TRACK_COUNT,
    audit_hidpi_alignment_for_scale, run_stress_bench_suite,
};
use crate::views::render_perf_inspector::theme_bridge::audit_render_perf_theme_contrast;
use crate::views::render_perf_inspector::{
    RenderPerfInspectorHarnessApp, count_inspector_frame_primitives,
};
use crate::views::studio_theme::ssot::DawThemeId;

#[test]
fn quality_preference_switching_and_collapse_state_transitions() {
    let mut state = RenderPerfInspectorState::new(DawThemeId::Dark);
    assert_eq!(
        state.quality_preference,
        RenderQualityPreference::AutoBalanced
    );
    assert!(state.expanded);
    assert_eq!(
        state.summary.mode_value,
        RenderModeLabel::BalancedDetail.label()
    );

    assert!(state.apply_action(RenderPerfInspectorAction::SelectQuality(
        RenderQualityPreference::HighClarity
    )));
    assert_eq!(
        state.quality_preference,
        RenderQualityPreference::HighClarity
    );
    assert_eq!(
        state.summary.mode_value,
        RenderModeLabel::FullDetail.label()
    );

    assert!(state.apply_action(RenderPerfInspectorAction::SelectQuality(
        RenderQualityPreference::SmoothFirst
    )));
    assert_eq!(
        state.quality_preference,
        RenderQualityPreference::SmoothFirst
    );
    assert_eq!(
        state.summary.mode_value,
        RenderModeLabel::SmoothPriority.label()
    );
    assert_eq!(state.snapshot.primitive_limit, 1_800);

    assert!(state.apply_action(RenderPerfInspectorAction::ToggleExpanded));
    assert!(!state.expanded);
    assert!(state.apply_action(RenderPerfInspectorAction::SetExpanded(true)));
    assert!(state.expanded);
    assert!(!state.apply_action(RenderPerfInspectorAction::SetExpanded(true)));
}

#[test]
fn render_perf_summary_formats_natural_chinese_metrics() {
    let state = RenderPerfInspectorState::new_full_load_sample(DawThemeId::Dark);
    let summary = RenderPerfSummary::from_snapshot(&state.snapshot, state.quality_preference);

    assert_eq!(summary.fluency_label, "流畅度");
    assert_eq!(summary.draw_cost_label, "画面绘制开销");
    assert_eq!(summary.reuse_rate_label, "画面复用率");
    assert_eq!(summary.scale_label, "显示缩放倍率");
    assert_eq!(summary.mode_label, "当前渲染模式");
    assert_eq!(summary.health_level, RenderHealthLevel::Smooth);
    assert!(summary.fluency_value.contains("帧/秒"));
    assert!(summary.draw_cost_value.contains("毫秒"));
    assert!(summary.reuse_rate_value.ends_with('%'));
    assert!(summary.scale_value.ends_with('×'));
}

#[test]
fn stress_bench_suite_64_tracks_10k_notes_2k_automation_meets_all_thresholds() {
    let report = run_stress_bench_suite();

    assert_eq!(report.track_count, STRESS_TRACK_COUNT);
    assert_eq!(
        report.clip_count,
        STRESS_TRACK_COUNT * STRESS_CLIPS_PER_TRACK
    );
    assert_eq!(report.note_count, STRESS_NOTE_COUNT);
    assert_eq!(report.automation_point_count, STRESS_AUTOMATION_POINT_COUNT);
    assert!(
        report.frame_primitives <= STRESS_MAX_FRAME_PRIMITIVES,
        "frame primitives {} exceeded {}",
        report.frame_primitives,
        STRESS_MAX_FRAME_PRIMITIVES
    );
    assert!(report.primitive_budget_passed);
    assert_eq!(report.hidpi_scale_audits.len(), STRESS_HIDPI_SCALES.len());
    assert!(
        report.hidpi_passed,
        "hidpi alignment failed with max error {:.6}px",
        report.max_hidpi_error_px
    );
    assert!(
        report.cache_hit_rate_percent >= STRESS_MIN_CACHE_HIT_RATE_PERCENT,
        "cache hit rate {:.2}% < {:.2}%",
        report.cache_hit_rate_percent,
        STRESS_MIN_CACHE_HIT_RATE_PERCENT
    );
    assert!(
        report.cache_speedup_percent >= STRESS_MIN_CACHE_SPEEDUP_PERCENT,
        "cache speedup {:.2}% < {:.2}% (full={}us cached={}us)",
        report.cache_speedup_percent,
        STRESS_MIN_CACHE_SPEEDUP_PERCENT,
        report.full_rebuild_us,
        report.cached_playback_us
    );
    assert!(report.cache_speedup_passed);
    assert!(report.all_passed);
}

#[test]
fn hidpi_five_scales_zero_physical_pixel_alignment_error() {
    for scale in STRESS_HIDPI_SCALES {
        let audit = audit_hidpi_alignment_for_scale(scale);
        assert!(
            audit.passed,
            "scale {scale}x failed alignment: hairline={:.6} rect={:.6} baseline={:.6}",
            audit.max_hairline_error_px, audit.max_rect_edge_error_px, audit.max_baseline_error_px
        );
    }
}

#[test]
fn all_four_daw_themes_pass_wcag_contrast_audit() {
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    for theme_id in themes {
        let report = audit_render_perf_theme_contrast(theme_id);
        assert!(
            report.all_passed,
            "theme {:?} failed contrast audit: ssot={} panel={:.2} card={:.2} secondary={:.2} chart={:.2} border={:.2}",
            theme_id,
            report.ssot_passed,
            report.text_on_panel_ratio,
            report.text_on_card_ratio,
            report.secondary_on_card_ratio,
            report.chart_line_on_bg_ratio,
            report.control_border_ratio
        );
    }
}

#[test]
fn inspector_canvas_primitive_count_strictly_bounded() {
    for (w, h) in [(1280.0, 800.0), (1024.0, 720.0)] {
        let state = RenderPerfInspectorState::new_full_load_sample(DawThemeId::Dark);
        let metrics = RenderPerfInspectorViewportMetrics::from_viewport(w, h, 1.5);
        let count = count_inspector_frame_primitives(&state, metrics);
        assert!(
            count > 20,
            "expected rich diagnostic primitives, got {count}"
        );
        assert!(
            count <= RENDER_PERF_INSPECTOR_MAX_FRAME_PRIMITIVES,
            "inspector primitives {count} exceeded cap {RENDER_PERF_INSPECTOR_MAX_FRAME_PRIMITIVES}"
        );
    }
}

#[test]
fn render_perf_inspector_redline_guard() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/views/render_perf_inspector");
    let forbidden_rgba = concat!("Draw2dColor", "::Rgba");
    let forbidden_hash_map = concat!("Hash", "Map");
    let forbidden_hash_set = concat!("Hash", "Set");
    let forbidden_u_kw = concat!("un", "safe ");
    let forbidden_e_kw = concat!("ex", "tern ");
    let forbidden_unwrap = concat!(".un", "wrap(");
    let forbidden_expect = concat!(".ex", "pect(");
    let forbidden_panic = concat!("pa", "nic!(");
    let forbidden_line_comment = concat!("/", "/");
    let forbidden_block_comment = concat!("/", "*");

    let entries = fs::read_dir(&dir).expect("read render_perf_inspector dir");
    let mut checked = 0usize;
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let content = fs::read_to_string(&path).expect("read source file");
        checked += 1;
        assert!(
            !content.contains(forbidden_rgba),
            "found hardcoded rgba in {}",
            path.display()
        );
        assert!(
            !content.contains(forbidden_hash_map),
            "found forbidden map in {}",
            path.display()
        );
        assert!(
            !content.contains(forbidden_hash_set),
            "found forbidden set in {}",
            path.display()
        );
        assert!(
            !content.contains(forbidden_u_kw),
            "found forbidden u-keyword in {}",
            path.display()
        );
        assert!(
            !content.contains(forbidden_e_kw),
            "found forbidden e-keyword in {}",
            path.display()
        );
        assert!(
            !content.contains(forbidden_line_comment),
            "found forbidden line comment in {}",
            path.display()
        );
        assert!(
            !content.contains(forbidden_block_comment),
            "found forbidden block comment in {}",
            path.display()
        );
        if file_name != "tests.rs" {
            assert!(
                !content.contains(forbidden_unwrap),
                "found unwrap in production file {}",
                path.display()
            );
            assert!(
                !content.contains(forbidden_expect),
                "found expect in production file {}",
                path.display()
            );
            assert!(
                !content.contains(forbidden_panic),
                "found panic in production file {}",
                path.display()
            );
        }
    }
    assert!(checked >= 6);
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        concat!("L", "OD"),
        concat!("Dirty", "Rect"),
        concat!("Draw", "2d"),
        concat!("Ti", "er"),
        concat!("Hyster", "esis"),
        concat!("Bud", "get"),
        concat!("To", "ken"),
        concat!("BTree", "Map"),
        concat!("JS", "ON"),
        concat!("TO", "DO"),
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("R", "FC"),
        concat!("P", "R"),
        concat!("RENDER", "-W"),
        concat!("Vul", "kan"),
        concat!("F", "FI"),
        concat!("M", "CP"),
        concat!("View", "Builder"),
        concat!("Offscreen", "TestHarness"),
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "copy entry must contain Simplified Chinese characters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "unexpected internal token {token} in copy: {entry}"
            );
        }
    }
}

#[test]
fn render_perf_inspector_offscreen_render_dark_and_light_at_standard_and_narrow_viewports() {
    let out_dir = std::env::var_os("UNBOUND_RENDER_PERF_SCREENSHOT_DIR").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        fs::create_dir_all(dir).expect("create screenshot dir");
    }

    let viewports = [
        ("1280x800", 1280u32, 800u32, 1.0_f32),
        ("1024x720", 1024u32, 720u32, 1.0_f32),
    ];

    for (vp_slug, width, height, scale) in viewports {
        let mut rendered_samples = Vec::new();
        for (theme_id, theme_slug) in [(DawThemeId::Dark, "dark"), (DawThemeId::Light, "light")] {
            let state = RenderPerfInspectorState::new_full_load_sample(theme_id);
            let app = RenderPerfInspectorHarnessApp::new(state, width as f32, height as f32, scale);
            let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
                continue;
            };
            harness.runtime_mut().set_theme(theme_id.theme_kind());
            let img = harness.render_frame(0.0).expect("render offscreen frame");
            let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
            assert!(!img.region_is_uniform(full_rect));

            if let Some(dir) = &out_dir {
                let png_path =
                    dir.join(format!("render-perf-inspector-{vp_slug}-{theme_slug}.png"));
                img.save_png(&png_path)
                    .expect("save render perf inspector png");
            }

            let mut sample_pixels = Vec::with_capacity(64);
            for gy in 0..8 {
                for gx in 0..8 {
                    let px = (gx * width / 8).min(width.saturating_sub(1));
                    let py = (gy * height / 8).min(height.saturating_sub(1));
                    sample_pixels.push(img.pixel(px, py));
                }
            }
            rendered_samples.push(sample_pixels);
        }
        if rendered_samples.len() == 2 {
            assert_ne!(
                rendered_samples[0], rendered_samples[1],
                "dark and light renders must differ visually for {vp_slug}"
            );
        }
    }
}
