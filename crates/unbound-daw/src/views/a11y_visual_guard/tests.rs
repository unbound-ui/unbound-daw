use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, OffscreenTestHarness, ViewBuilder,
};
use unbound_ui::math::Rect;
use unbound_ui::theme::ThemeKind;

use crate::views::a11y_visual_guard::contrast_matrix::{
    A11yContrastSlot, audit_contrast_matrix, compute_a11y_token_override,
};
use crate::views::a11y_visual_guard::copy::{
    COPY_TRACK_SHORT_TAGS, UI_COPY_CATALOG, format_contrast_pass_summary, format_cvd_pass_summary,
    format_hit_target_summary,
};
use crate::views::a11y_visual_guard::cvd_sim::{
    CvdSimulationMode, delta_e_cie76, delta_e_under_cvd, simulate_cvd, simulate_cvd_with_severity,
};
use crate::views::a11y_visual_guard::hit_target::{
    HitTargetCandidate, HitTargetKind, MIN_HIT_TARGET_PX, audit_hit_targets,
    compute_expanded_hit_rect, default_workspace_hit_target_samples,
};
use crate::views::a11y_visual_guard::inspector_view::{
    A11yVisualInspectorState, MAX_INSPECTOR_DRAW2D_PRIMITIVES,
    build_a11y_inspector_canvas_commands, build_a11y_visual_inspector_view,
};
use crate::views::a11y_visual_guard::safe_palette::{
    METER_ADJACENT_MIN_DELTA_E, MeterSegmentRole, STATUS_PAIR_MIN_DELTA_E, TrackControlRole,
    audit_safe_palette, build_safe_palette,
};
use crate::views::a11y_visual_guard::{A11yVisualGuardAction, audit_theme_visual_guard};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[test]
fn contrast_matrix_override_passes_all_four_themes() {
    for theme_id in DawThemeId::ALL {
        let report = audit_contrast_matrix(theme_id, true);
        assert!(
            report.all_passed(),
            "theme {:?} had contrast failures: {:?}",
            theme_id,
            report.failures()
        );
        let ui_min = theme_id.min_ui_contrast_ratio();
        let body_min = theme_id.min_body_contrast_ratio();

        assert!(
            report.min_ratio_by_slot[&A11yContrastSlot::BorderSubtle] >= ui_min,
            "theme {:?} border.subtle below {ui_min}",
            theme_id
        );
        assert!(
            report.min_ratio_by_slot[&A11yContrastSlot::BorderDivider] >= ui_min,
            "theme {:?} border.divider below {ui_min}",
            theme_id
        );
        assert!(
            report.min_ratio_by_slot[&A11yContrastSlot::TextDisabled] >= body_min,
            "theme {:?} text.disabled below {body_min}",
            theme_id
        );
        assert!(
            report.min_ratio_by_slot[&A11yContrastSlot::BorderFocusRing] >= ui_min,
            "theme {:?} border.focus_ring below {ui_min}",
            theme_id
        );

        for idx in 0..12 {
            assert!(
                report.min_ratio_by_slot[&A11yContrastSlot::TrackLabel(idx)] >= body_min,
                "theme {:?} track[{idx}] label below {body_min}",
                theme_id
            );
        }
    }
}

#[test]
fn baseline_contrast_matrix_detects_known_subtle_border_gaps() {
    for theme_id in [DawThemeId::Dark, DawThemeId::Light, DawThemeId::WarmAnalog] {
        let baseline = audit_contrast_matrix(theme_id, false);
        assert!(
            !baseline.all_passed(),
            "expected baseline {:?} to expose subtle/divider contrast gaps",
            theme_id
        );
        let fixed = audit_contrast_matrix(theme_id, true);
        assert!(fixed.all_passed());
        let override_table = compute_a11y_token_override(theme_id);
        let base_tokens = StudioThemeTokens::for_theme(theme_id);
        assert_ne!(override_table.border_subtle, base_tokens.border.subtle);
    }
}

#[test]
fn machado_cvd_simulation_invariants_and_delta_e() {
    let sample = Rgba8::rgb(46, 213, 115);
    assert_eq!(simulate_cvd(sample, CvdSimulationMode::Normal), sample);
    assert_eq!(
        simulate_cvd_with_severity(sample, CvdSimulationMode::Deuteranopia, 0.0),
        sample
    );

    let neutral = Rgba8::rgb(140, 140, 140);
    for mode in CvdSimulationMode::ALL {
        let sim = simulate_cvd(neutral, mode);
        let drift = delta_e_cie76(neutral, sim);
        assert!(
            drift < 1.5,
            "neutral grey should remain achromatic under {:?}, got delta_e={drift}",
            mode
        );
    }

    let c1 = Rgba8::rgb(220, 40, 40);
    let c2 = Rgba8::rgb(40, 190, 60);
    assert!(delta_e_cie76(c1, c1) < 1e-6);
    assert!((delta_e_cie76(c1, c2) - delta_e_cie76(c2, c1)).abs() < 1e-6);
    assert!(
        delta_e_under_cvd(c1, c2, CvdSimulationMode::Deuteranopia) < delta_e_cie76(c1, c2),
        "deuteranopia must compress red-green separation"
    );
}

#[test]
fn safe_palette_passes_all_four_themes_times_three_cvd_modes() {
    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let ui_min = theme_id.min_ui_contrast_ratio();
        let body_min = theme_id.min_body_contrast_ratio();

        let baseline = build_safe_palette(theme_id, false);
        let baseline_report = audit_safe_palette(&baseline);

        let safe = build_safe_palette(theme_id, true);
        let report = audit_safe_palette(&safe);

        assert!(
            report.all_meter_passed,
            "theme {:?} meter failed CVD gate: min_de={:.2}, report={:#?}",
            theme_id, report.min_meter_delta_e_across_cvd, report.by_mode
        );
        assert!(
            report.min_meter_delta_e_across_cvd >= METER_ADJACENT_MIN_DELTA_E,
            "theme {:?} min meter Delta-E {:.2} < {}",
            theme_id,
            report.min_meter_delta_e_across_cvd,
            METER_ADJACENT_MIN_DELTA_E
        );

        assert!(
            report.all_status_passed,
            "theme {:?} status failed CVD gate: min_de={:.2}, report={:#?}",
            theme_id, report.min_status_delta_e_across_cvd, report.by_mode
        );
        assert!(
            report.min_status_delta_e_across_cvd >= STATUS_PAIR_MIN_DELTA_E,
            "theme {:?} min status Delta-E {:.2} < {}",
            theme_id,
            report.min_status_delta_e_across_cvd,
            STATUS_PAIR_MIN_DELTA_E
        );

        for role in MeterSegmentRole::ALL {
            let ratio = contrast_ratio(safe.meter.color_for_role(role), safe.meter.track_bg);
            assert!(
                ratio >= ui_min,
                "theme {:?} meter {:?} contrast {:.2} < {ui_min}",
                theme_id,
                role,
                ratio
            );
        }

        for status_color in [safe.status.success, safe.status.warning, safe.status.error] {
            let ratio = contrast_ratio(status_color, tokens.surface.card);
            assert!(
                ratio >= ui_min,
                "theme {:?} status contrast {:.2} < {ui_min}",
                theme_id,
                ratio
            );
        }

        for swatch in safe.tracks {
            let ratio = contrast_ratio(swatch.label_on_fill, swatch.fill);
            assert!(
                ratio >= body_min,
                "theme {:?} track[{}] label contrast {:.2} < {body_min}",
                theme_id,
                swatch.index,
                ratio
            );
            assert!(!swatch.cue.short_label.is_empty());
        }

        let safe_collisions: usize = report
            .by_mode
            .values()
            .map(|summary| summary.track_collision_pairs)
            .sum();
        let baseline_collisions: usize = baseline_report
            .by_mode
            .values()
            .map(|summary| summary.track_collision_pairs)
            .sum();
        assert!(
            safe_collisions < baseline_collisions,
            "theme {:?} safe tracks should reduce CVD collisions ({safe_collisions} vs {baseline_collisions})",
            theme_id
        );
    }
}

#[test]
fn non_color_redundant_cues_cover_meter_and_track_controls() {
    for role in MeterSegmentRole::ALL {
        let cue = role.redundant_cue();
        assert!(!cue.short_label.is_empty());
        assert!(!cue.accessible_name.is_empty());
    }
    for role in TrackControlRole::ALL {
        let cue = role.redundant_cue();
        assert!(!cue.short_label.is_empty());
        assert!(!cue.accessible_name.is_empty());
    }
}

#[test]
fn hit_target_auditor_detects_all_sub_24px_and_expands() {
    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let samples = default_workspace_hit_target_samples();
    let report = audit_hit_targets(&samples, Some(bounds));

    assert_eq!(report.total_count, samples.len());
    assert_eq!(report.failed_count, 4);
    assert_eq!(report.passed_count, 2);
    assert_eq!(report.expanded_count, 4);
    assert!(report.all_expanded_compliant());

    for entry in &report.entries {
        if entry.visual_rect.size.x < MIN_HIT_TARGET_PX
            || entry.visual_rect.size.y < MIN_HIT_TARGET_PX
        {
            assert!(!entry.passed);
            assert!(entry.needs_expansion);
            assert!(entry.expanded_rect.size.x >= MIN_HIT_TARGET_PX);
            assert!(entry.expanded_rect.size.y >= MIN_HIT_TARGET_PX);
            assert!(entry.expanded_rect.origin.x >= bounds.origin.x);
            assert!(entry.expanded_rect.origin.y >= bounds.origin.y);
            assert!(
                entry.expanded_rect.origin.x + entry.expanded_rect.size.x
                    <= bounds.origin.x + bounds.size.x
            );
            assert!(
                entry.expanded_rect.origin.y + entry.expanded_rect.size.y
                    <= bounds.origin.y + bounds.size.y
            );
        } else {
            assert!(entry.passed);
            assert!(!entry.needs_expansion);
            assert_eq!(entry.expanded_rect, entry.visual_rect);
        }
    }

    let edge_splitter = Rect::new(0.0, 100.0, 6.0, 300.0);
    let expanded_edge = compute_expanded_hit_rect(edge_splitter, MIN_HIT_TARGET_PX, Some(bounds));
    assert!((expanded_edge.origin.x - 0.0).abs() < 1e-4);
    assert!((expanded_edge.size.x - MIN_HIT_TARGET_PX).abs() < 1e-4);

    let borderline = vec![HitTargetCandidate::new(
        "borderline_23_9",
        "窄按钮",
        HitTargetKind::Button,
        Rect::new(100.0, 100.0, 23.9, 24.0),
    )];
    let borderline_report = audit_hit_targets(&borderline, Some(bounds));
    assert_eq!(borderline_report.failed_count, 1);
    assert!(borderline_report.all_expanded_compliant());
}

#[test]
fn inspector_draw2d_budget_within_320_across_all_modes() {
    let samples = default_workspace_hit_target_samples();
    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);

    for theme_id in DawThemeId::ALL {
        for cvd_mode in CvdSimulationMode::ALL {
            let state = A11yVisualInspectorState {
                theme_id,
                cvd_mode,
                cvd_safe_enabled: true,
                contrast_override_enabled: true,
                show_hit_target_overlay: true,
            };
            let snapshot = audit_theme_visual_guard(&state, &samples, Some(bounds));
            assert!(snapshot.all_gates_passed());

            let cmds = build_a11y_inspector_canvas_commands(&state, &snapshot, 760.0, 360.0);
            assert!(!cmds.is_empty());
            assert!(
                cmds.len() <= MAX_INSPECTOR_DRAW2D_PRIMITIVES,
                "theme {:?} mode {:?} emitted {} primitives > {}",
                theme_id,
                cvd_mode,
                cmds.len(),
                MAX_INSPECTOR_DRAW2D_PRIMITIVES
            );
        }
    }
}

#[test]
fn inspector_state_actions_update_deterministically() {
    let mut state = A11yVisualInspectorState::default();
    assert!(state.apply_action(A11yVisualGuardAction::SelectTheme(DawThemeId::Light)));
    assert!(!state.apply_action(A11yVisualGuardAction::SelectTheme(DawThemeId::Light)));
    assert!(state.apply_action(A11yVisualGuardAction::CycleNextCvdMode));
    assert_eq!(state.cvd_mode, CvdSimulationMode::Deuteranopia);
    assert!(state.apply_action(A11yVisualGuardAction::ToggleCvdSafePalette));
    assert!(!state.cvd_safe_enabled);
    assert!(state.apply_action(A11yVisualGuardAction::ToggleContrastOverride));
    assert!(!state.contrast_override_enabled);
    assert!(state.apply_action(A11yVisualGuardAction::ToggleHitTargetOverlay));
    assert!(!state.show_hit_target_overlay);
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden = [
        "ADR",
        "Issue",
        "PR",
        "RFC",
        "A11Y",
        "WCAG",
        "CVD",
        "Machado",
        "Delta-E",
        "SSOT",
        "Draw2d",
        "Rgba",
        "HashMap",
        "HashSet",
        "Token",
        "DawThemeId",
        "StudioThemeTokens",
        "ViewBuilder",
        "unbound-ui",
        "unbound-daw",
        "FFI",
        "MCP",
    ];

    for &entry in UI_COPY_CATALOG.iter().chain(COPY_TRACK_SHORT_TAGS.iter()) {
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "UI 文案应包含自然简体中文: {entry}"
        );
        for banned in forbidden {
            assert!(
                !entry.contains(banned),
                "UI 文案不得包含内部术语或英文缩写 {banned}: {entry}"
            );
        }
    }

    let formatted = [
        format_contrast_pass_summary(44, 44),
        format_cvd_pass_summary(24.5, 28.2, true),
        format_hit_target_summary(2, 6, 4),
    ];
    for text in formatted {
        assert!(
            text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "动态文案应包含自然简体中文: {text}"
        );
        for banned in forbidden {
            assert!(
                !text.contains(banned),
                "动态文案不得包含内部术语或英文缩写 {banned}: {text}"
            );
        }
    }
}

struct InspectorHarnessApp {
    state: A11yVisualInspectorState,
    width: f32,
    height: f32,
}

impl InspectorHarnessApp {
    fn new(theme_id: DawThemeId, width: f32, height: f32) -> Self {
        Self {
            state: A11yVisualInspectorState {
                theme_id,
                ..A11yVisualInspectorState::default()
            },
            width,
            height,
        }
    }
}

impl Application for InspectorHarnessApp {
    type State = A11yVisualInspectorState;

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
        let samples = default_workspace_hit_target_samples();
        let bounds = Rect::new(0.0, 0.0, self.width, self.height);
        let snapshot = audit_theme_visual_guard(state, &samples, Some(bounds));
        build_a11y_visual_inspector_view(state, &snapshot, self.width, self.height, builder);
    }
}

#[test]
fn offscreen_dark_light_render_and_capture() {
    let specs = [
        (
            DawThemeId::Dark,
            ThemeKind::Dark,
            1280u32,
            800u32,
            "a11y_visual_guard_dark_1280x800.png",
        ),
        (
            DawThemeId::Light,
            ThemeKind::Light,
            1280u32,
            800u32,
            "a11y_visual_guard_light_1280x800.png",
        ),
    ];

    let mut dark_img = None;
    let mut light_img = None;

    for (daw_theme, theme_kind, w, h, filename) in specs {
        let app = InspectorHarnessApp::new(daw_theme, w as f32, h as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, w, h) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_kind);
        let Ok(img) = harness.render_frame(0.0) else {
            return;
        };
        let full_rect = Rect::new(0.0, 0.0, w as f32, h as f32);
        assert!(!img.region_is_uniform(full_rect));

        if let Ok(out_dir) = std::env::var("A11Y_VISUAL_GUARD_CAPTURE_DIR") {
            let dir = PathBuf::from(out_dir);
            if std::fs::create_dir_all(&dir).is_ok() {
                let _ = img.save_png(dir.join(filename));
            }
        }

        if daw_theme == DawThemeId::Dark {
            dark_img = Some(img);
        } else {
            light_img = Some(img);
        }
    }

    if let (Some(dark), Some(light)) = (dark_img, light_img) {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(light.diff_region_ratio(&dark, full_rect, 4) > 0.05);
    }
}
