use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Rect;

use crate::views::release_cert_dashboard_ui::ReleaseCertDashboardHarnessApp;
use crate::views::release_cert_dashboard_ui::copy::{
    COPY_STATUS_CERT_COMPLETED, COPY_STATUS_FILTER_UPDATED, COPY_STATUS_RESET_DONE,
    COPY_STATUS_SCENARIO_SELECTED, COPY_STATUS_SERIES_UPDATED, COPY_VERDICT_APPROVED,
    COPY_VERDICT_BLOCKED, COPY_VERDICT_DEGRADED, UI_COPY_CATALOG,
};
use crate::views::release_cert_dashboard_ui::render::count_release_cert_frame_primitives;
use crate::views::release_cert_dashboard_ui::state::{
    CertScenarioProfile, RELEASE_CERT_DASHBOARD_MAX_PRIMITIVES, RELEASE_CERT_SCENARIO_COUNT,
    RELEASE_CERT_SLA_CARD_COUNT, RELEASE_CERT_TREND_POINT_CAP, ReleaseCertDashboardAction,
    ReleaseCertDashboardState, ReleaseCertViewportMetrics, ReleaseGateVerdict, ScenarioFilterMode,
    SlaMetricId, TelemetrySeriesMode,
};
use crate::views::release_cert_dashboard_ui::theme_bridge::audit_release_cert_theme_contrast;
use crate::views::studio_theme::ssot::DawThemeId;

#[test]
fn state_transitions_run_cert_filter_series_and_reset() {
    let mut state = ReleaseCertDashboardState::new(DawThemeId::Dark);
    assert_eq!(state.snapshot.global_verdict, ReleaseGateVerdict::Approved);
    assert_eq!(state.snapshot.scenarios.len(), RELEASE_CERT_SCENARIO_COUNT);
    assert_eq!(
        state.snapshot.telemetry_history.len(),
        RELEASE_CERT_TREND_POINT_CAP
    );
    assert_eq!(state.snapshot.last_run_sequence, 1);

    assert!(state.apply_action(ReleaseCertDashboardAction::Run128TrackCert));
    assert_eq!(state.snapshot.last_run_sequence, 2);
    assert_eq!(state.status_notice, COPY_STATUS_CERT_COMPLETED);

    assert!(
        state.apply_action(ReleaseCertDashboardAction::SelectScenario(
            CertScenarioProfile::LongForm60MinMixdown
        ))
    );
    assert_eq!(
        state.selected_scenario,
        CertScenarioProfile::LongForm60MinMixdown
    );
    assert_eq!(state.status_notice, COPY_STATUS_SCENARIO_SELECTED);
    assert!(
        !state.apply_action(ReleaseCertDashboardAction::SelectScenario(
            CertScenarioProfile::LongForm60MinMixdown
        ))
    );

    assert!(
        state.apply_action(ReleaseCertDashboardAction::SetScenarioFilter(
            ScenarioFilterMode::PassedOnly
        ))
    );
    assert_eq!(state.filter_mode, ScenarioFilterMode::PassedOnly);
    assert_eq!(state.status_notice, COPY_STATUS_FILTER_UPDATED);
    assert!(
        !state.apply_action(ReleaseCertDashboardAction::SetScenarioFilter(
            ScenarioFilterMode::PassedOnly
        ))
    );

    assert!(
        state.apply_action(ReleaseCertDashboardAction::SelectTelemetrySeries(
            TelemetrySeriesMode::MemoryFootprint
        ))
    );
    assert_eq!(state.telemetry_series, TelemetrySeriesMode::MemoryFootprint);
    assert_eq!(state.status_notice, COPY_STATUS_SERIES_UPDATED);

    assert!(state.apply_action(ReleaseCertDashboardAction::SetTheme(DawThemeId::WarmAnalog)));
    assert_eq!(state.theme_id, DawThemeId::WarmAnalog);
    assert!(!state.apply_action(ReleaseCertDashboardAction::SetTheme(DawThemeId::WarmAnalog)));

    assert!(state.apply_action(ReleaseCertDashboardAction::ToggleCompactSummary));
    assert!(state.compact_summary);

    assert!(state.apply_action(ReleaseCertDashboardAction::ResetCertification));
    assert_eq!(state.snapshot.last_run_sequence, 1);
    assert_eq!(state.filter_mode, ScenarioFilterMode::All);
    assert_eq!(state.telemetry_series, TelemetrySeriesMode::AudioCpuLoad);
    assert!(!state.compact_summary);
    assert_eq!(state.status_notice, COPY_STATUS_RESET_DONE);
}

#[test]
fn global_verdict_and_scenario_filtering_cover_approved_degraded_and_blocked() {
    let approved = ReleaseCertDashboardState::new_full_load_sample(DawThemeId::Dark);
    assert_eq!(
        approved.snapshot.global_verdict,
        ReleaseGateVerdict::Approved
    );
    assert_eq!(
        approved.snapshot.global_verdict.label(),
        COPY_VERDICT_APPROVED
    );
    assert!(approved.snapshot.rt_replay_certified);
    assert_eq!(approved.snapshot.xrun_total, 0);
    assert_eq!(approved.snapshot.nan_inf_total, 0);

    let mut degraded = ReleaseCertDashboardState::new_degraded_sample(DawThemeId::Dark);
    assert_eq!(
        degraded.snapshot.global_verdict,
        ReleaseGateVerdict::DegradedWarning
    );
    assert_eq!(
        degraded.snapshot.global_verdict.label(),
        COPY_VERDICT_DEGRADED
    );
    assert!(
        degraded.apply_action(ReleaseCertDashboardAction::SetScenarioFilter(
            ScenarioFilterMode::WarningOrBlocked
        ))
    );
    assert_eq!(degraded.filtered_scenarios().len(), 1);
    assert!(
        degraded.apply_action(ReleaseCertDashboardAction::SetScenarioFilter(
            ScenarioFilterMode::PassedOnly
        ))
    );
    assert_eq!(degraded.filtered_scenarios().len(), 4);

    let mut blocked = ReleaseCertDashboardState::new_blocked_sample(DawThemeId::Light);
    assert_eq!(blocked.snapshot.global_verdict, ReleaseGateVerdict::Blocked);
    assert_eq!(
        blocked.snapshot.global_verdict.label(),
        COPY_VERDICT_BLOCKED
    );
    assert!(!blocked.snapshot.rt_replay_certified);
    assert_eq!(blocked.snapshot.xrun_total, 2);
    assert!(
        blocked.apply_action(ReleaseCertDashboardAction::SetScenarioFilter(
            ScenarioFilterMode::WarningOrBlocked
        ))
    );
    assert_eq!(blocked.filtered_scenarios().len(), 1);
    assert_eq!(
        blocked.filtered_scenarios()[0].profile,
        CertScenarioProfile::Commercial128TrackFullStudio
    );
}

#[test]
fn six_sla_cards_cover_all_mandatory_metrics() {
    let state = ReleaseCertDashboardState::new_full_load_sample(DawThemeId::Dark);
    let cards = state.snapshot.build_sla_cards();
    assert_eq!(cards.len(), RELEASE_CERT_SLA_CARD_COUNT);

    let expected_ids = [
        SlaMetricId::AudioCpuP99,
        SlaMetricId::PeakMemoryMib,
        SlaMetricId::UiFpsP01,
        SlaMetricId::FramePrimitivesPeak,
        SlaMetricId::RtOfflineMaxError,
        SlaMetricId::CrashRecoveryRtoMs,
    ];
    for (card, expected_id) in cards.iter().zip(expected_ids.iter()) {
        assert_eq!(card.id, *expected_id);
        assert!(!card.measured_display.is_empty());
        assert!(!card.threshold_display.is_empty());
        assert_eq!(card.verdict, ReleaseGateVerdict::Approved);
    }
}

#[test]
fn all_four_daw_themes_pass_wcag_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let report = audit_release_cert_theme_contrast(theme_id);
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
fn full_load_primitive_budget_strictly_within_1150_across_themes_and_viewports() {
    for theme_id in DawThemeId::ALL {
        for (w, h) in [(1280.0_f32, 800.0_f32), (1024.0_f32, 720.0_f32)] {
            let state = ReleaseCertDashboardState::new_full_load_sample(theme_id);
            let metrics = ReleaseCertViewportMetrics::from_viewport(w, h, 1.5);
            let count = count_release_cert_frame_primitives(&state, metrics);
            println!(
                "CERT-W4 primitive_count theme={:?} viewport={}x{} count={} limit={}",
                theme_id, w as u32, h as u32, count, RELEASE_CERT_DASHBOARD_MAX_PRIMITIVES
            );
            assert!(
                count > 40,
                "expected rich dashboard primitives for {:?} at {}x{}, got {}",
                theme_id,
                w,
                h,
                count
            );
            assert!(
                count <= RELEASE_CERT_DASHBOARD_MAX_PRIMITIVES,
                "dashboard primitives {} exceeded cap {} for {:?} at {}x{}",
                count,
                RELEASE_CERT_DASHBOARD_MAX_PRIMITIVES,
                theme_id,
                w,
                h
            );
        }
    }
}

#[test]
fn release_cert_dashboard_redline_guard() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/views/release_cert_dashboard_ui");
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

    let entries = fs::read_dir(&dir).expect("read release_cert_dashboard_ui dir");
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
    assert!(checked >= 7);
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        concat!("CERT", "-W"),
        concat!("Draw", "2d"),
        concat!("View", "Builder"),
        concat!("Offscreen", "TestHarness"),
        concat!("BTree", "Map"),
        concat!("JS", "ON"),
        concat!("TO", "DO"),
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("R", "FC"),
        concat!("P", "R"),
        concat!("To", "ken"),
        concat!("Bud", "get"),
        concat!("Ti", "er"),
        concat!("Vul", "kan"),
        concat!("F", "FI"),
        concat!("M", "CP"),
        concat!("L", "OD"),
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
fn release_cert_dashboard_offscreen_render_four_themes_and_viewports() {
    let out_dir = std::env::var_os("UNBOUND_RELEASE_CERT_SCREENSHOT_DIR").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        fs::create_dir_all(dir).expect("create screenshot dir");
    }

    let viewports = [
        ("1280x800", 1280u32, 800u32, 1.0_f32),
        ("1024x720", 1024u32, 720u32, 1.0_f32),
    ];

    for (vp_slug, width, height, scale) in viewports {
        let mut rendered_samples = Vec::new();
        for theme_id in DawThemeId::ALL {
            let state = ReleaseCertDashboardState::new_full_load_sample(theme_id);
            let app =
                ReleaseCertDashboardHarnessApp::new(state, width as f32, height as f32, scale);
            let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
                continue;
            };
            harness.runtime_mut().set_theme(theme_id.theme_kind());
            let img = harness.render_frame(0.0).expect("render offscreen frame");
            let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
            assert!(!img.region_is_uniform(full_rect));

            if let Some(dir) = &out_dir {
                let png_path = dir.join(format!(
                    "release-cert-dashboard-{vp_slug}-{}.png",
                    theme_id.slug()
                ));
                img.save_png(&png_path)
                    .expect("save release cert dashboard png");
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
        if rendered_samples.len() >= 2 {
            assert_ne!(
                rendered_samples[0], rendered_samples[1],
                "dark and light renders must differ visually for {vp_slug}"
            );
        }
    }
}
