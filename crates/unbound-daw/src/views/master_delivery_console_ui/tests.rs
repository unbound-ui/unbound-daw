use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use unbound_ui::math::Vec2;

use crate::views::master_delivery_console_ui::copy::{
    UI_COPY_CATALOG, filter_label_zh, format_label_zh, severity_label_zh, sign_off_state_label_zh,
};
use crate::views::master_delivery_console_ui::layout::{
    compute_master_delivery_layout, hit_test_master_delivery_console,
};
use crate::views::master_delivery_console_ui::render::{
    build_master_delivery_console_commands, build_master_delivery_console_commands_with_stats,
};
use crate::views::master_delivery_console_ui::state::{
    MASTER_DELIVERY_COMBINED_BUDGET_LIMIT, MASTER_DELIVERY_CONSOLE_MAX_PRIMITIVES,
    MASTER_DELIVERY_MAX_VISIBLE_ROWS, MasterDeliveryAction, MasterDeliveryConsoleState,
    MasterDeliveryEvent, MasterDeliveryFormat, MasterSignOffState, MasterTrackQcRow, QcFilterMode,
    QcIssueSeverity,
};
use crate::views::master_delivery_console_ui::theme_bridge::MasterDeliveryColors;
use crate::views::studio_theme::ssot::DawThemeId;

fn make_large_rows(count: usize, severity: QcIssueSeverity) -> Vec<MasterTrackQcRow> {
    let mut rows = Vec::with_capacity(count);
    for idx in 0..count {
        let num = (idx + 1) as u16;
        rows.push(MasterTrackQcRow {
            track_id: format!("trk-{num:03}"),
            track_number: num,
            title: format!("测试母带轨道{num}"),
            isrc: Some(format!("CN-A01-26-{num:05}")),
            format: MasterDeliveryFormat::WavPcm24,
            sample_rate_hz: 48_000,
            bit_depth: 24,
            channel_count: 2,
            head_silence_ms: 250,
            tail_silence_ms: 1200,
            integrated_lufs: -14.0,
            true_peak_dbtp: -1.1,
            lra_lu: 7.5,
            dc_offset_abs: 0.0002,
            clipped_samples: 0,
            severity,
            passed: severity == QcIssueSeverity::Info,
        });
    }
    rows
}

#[test]
fn all_four_daw_themes_resolve_and_render_cleanly() {
    let mut seen_bg = BTreeSet::new();
    for theme_id in DawThemeId::ALL {
        let colors = MasterDeliveryColors::for_theme(theme_id);
        assert_eq!(colors.theme_id, theme_id);
        seen_bg.insert((
            colors.canvas_bg.r,
            colors.canvas_bg.g,
            colors.canvas_bg.b,
            colors.accent_primary.r,
        ));
        let mut state = MasterDeliveryConsoleState::with_sample_data();
        state.theme_id = theme_id;
        let (cmds, stats) =
            build_master_delivery_console_commands_with_stats(&state, Vec2::new(1920.0, 1080.0));
        assert!(!cmds.is_empty());
        assert_eq!(stats.total_primitives, cmds.len());
        assert!(stats.total_primitives <= MASTER_DELIVERY_CONSOLE_MAX_PRIMITIVES);
    }
    assert_eq!(seen_bg.len(), 4);
}

#[test]
fn primitive_budget_holds_across_viewports_with_max_rows() {
    let state = MasterDeliveryConsoleState::new(
        "大专辑母带测试".to_owned(),
        "测试艺人".to_owned(),
        make_large_rows(30, QcIssueSeverity::Info),
        Vec::new(),
    );
    let viewports = [
        Vec2::new(1920.0, 1080.0),
        Vec2::new(3840.0, 2160.0),
        Vec2::new(1280.0, 720.0),
    ];
    for vp in viewports {
        let (_, stats) = build_master_delivery_console_commands_with_stats(&state, vp);
        assert_eq!(stats.visible_row_count, MASTER_DELIVERY_MAX_VISIBLE_ROWS);
        assert!(stats.total_primitives <= MASTER_DELIVERY_CONSOLE_MAX_PRIMITIVES);
        assert!(stats.total_primitives + 950 <= MASTER_DELIVERY_COMBINED_BUDGET_LIMIT);
    }
}

#[test]
fn pagination_and_virtualization_cap_visible_rows_to_twelve() {
    let mut state = MasterDeliveryConsoleState::new(
        "分页专辑".to_owned(),
        "测试艺人".to_owned(),
        make_large_rows(29, QcIssueSeverity::Info),
        Vec::new(),
    );
    assert_eq!(state.total_pages(), 3);
    assert_eq!(state.visible_rows().len(), 12);
    assert_eq!(
        state.apply_action(MasterDeliveryAction::NextPage),
        MasterDeliveryEvent::PageChanged(1)
    );
    assert_eq!(state.visible_rows().len(), 12);
    assert_eq!(
        state.apply_action(MasterDeliveryAction::NextPage),
        MasterDeliveryEvent::PageChanged(2)
    );
    assert_eq!(state.visible_rows().len(), 5);
    assert_eq!(
        state.apply_action(MasterDeliveryAction::NextPage),
        MasterDeliveryEvent::PageChanged(2)
    );
    assert_eq!(
        state.apply_action(MasterDeliveryAction::PrevPage),
        MasterDeliveryEvent::PageChanged(1)
    );
}

#[test]
fn filtering_modes_match_severity_and_summary_counts() {
    let mut state = MasterDeliveryConsoleState::with_sample_data();
    let counts = state.summary_counts();
    assert_eq!(counts.total, 8);
    assert_eq!(counts.passed, 5);
    assert_eq!(counts.warning, 2);
    assert_eq!(counts.blocker, 1);

    state.apply_action(MasterDeliveryAction::SetFilter(QcFilterMode::BlockersOnly));
    assert_eq!(state.visible_rows().len(), counts.blocker);

    state.apply_action(MasterDeliveryAction::SetFilter(QcFilterMode::WarningsOnly));
    assert_eq!(state.visible_rows().len(), counts.warning);

    state.apply_action(MasterDeliveryAction::SetFilter(QcFilterMode::PassedOnly));
    assert_eq!(state.visible_rows().len(), counts.passed);

    state.apply_action(MasterDeliveryAction::SetFilter(QcFilterMode::All));
    assert_eq!(state.visible_rows().len(), counts.total);
}

#[test]
fn sign_off_blocks_approval_when_blockers_exist() {
    let mut state = MasterDeliveryConsoleState::with_sample_data();
    assert!(!state.can_approve_release());
    assert_eq!(
        state.apply_action(MasterDeliveryAction::ApproveRelease),
        MasterDeliveryEvent::SignOffRejectedByBlockers(1)
    );
    assert_eq!(state.sign_off_state, MasterSignOffState::PendingQc);
}

#[test]
fn sign_off_allows_full_lifecycle_when_zero_blockers() {
    let mut state = MasterDeliveryConsoleState::new(
        "合规发行专辑".to_owned(),
        "测试艺人".to_owned(),
        make_large_rows(4, QcIssueSeverity::Info),
        Vec::new(),
    );
    state.sign_off_state = MasterSignOffState::Draft;
    assert!(!state.can_approve_release());
    assert_eq!(
        state.apply_action(MasterDeliveryAction::SubmitQc),
        MasterDeliveryEvent::SignOffTransitioned {
            from: MasterSignOffState::Draft,
            to: MasterSignOffState::PendingQc,
        }
    );
    assert!(state.can_approve_release());
    assert_eq!(
        state.apply_action(MasterDeliveryAction::RequestChanges),
        MasterDeliveryEvent::SignOffTransitioned {
            from: MasterSignOffState::PendingQc,
            to: MasterSignOffState::ChangesRequired,
        }
    );
    assert_eq!(
        state.apply_action(MasterDeliveryAction::SubmitQc),
        MasterDeliveryEvent::SignOffTransitioned {
            from: MasterSignOffState::ChangesRequired,
            to: MasterSignOffState::PendingQc,
        }
    );
    assert_eq!(
        state.apply_action(MasterDeliveryAction::ApproveRelease),
        MasterDeliveryEvent::SignOffTransitioned {
            from: MasterSignOffState::PendingQc,
            to: MasterSignOffState::ApprovedForRelease,
        }
    );
}

#[test]
fn invalid_sign_off_transition_is_rejected() {
    let mut state = MasterDeliveryConsoleState::new(
        "非法跳转测试".to_owned(),
        "测试艺人".to_owned(),
        make_large_rows(2, QcIssueSeverity::Info),
        Vec::new(),
    );
    state.sign_off_state = MasterSignOffState::Draft;
    assert_eq!(
        state.apply_action(MasterDeliveryAction::ApproveRelease),
        MasterDeliveryEvent::InvalidTransition {
            from: MasterSignOffState::Draft,
            to: MasterSignOffState::ApprovedForRelease,
        }
    );
}

#[test]
fn hit_testing_routes_rows_filters_and_buttons() {
    let state = MasterDeliveryConsoleState::with_sample_data();
    let vp = Vec2::new(1920.0, 1080.0);
    let layout =
        compute_master_delivery_layout(vp, state.visible_rows().len(), state.details_expanded);

    let theme_center = Vec2::new(
        layout.theme_btn_rect.origin.x + 12.0,
        layout.theme_btn_rect.origin.y + 12.0,
    );
    assert_eq!(
        hit_test_master_delivery_console(&state, vp, theme_center),
        Some(MasterDeliveryAction::CycleTheme)
    );

    let filter_center = Vec2::new(
        layout.filter_pills[1].origin.x + 12.0,
        layout.filter_pills[1].origin.y + 12.0,
    );
    assert_eq!(
        hit_test_master_delivery_console(&state, vp, filter_center),
        Some(MasterDeliveryAction::SetFilter(QcFilterMode::BlockersOnly))
    );

    let row_center = Vec2::new(
        layout.row_rects[2].origin.x + 12.0,
        layout.row_rects[2].origin.y + 10.0,
    );
    assert_eq!(
        hit_test_master_delivery_console(&state, vp, row_center),
        Some(MasterDeliveryAction::SelectRow(2))
    );

    let approve_center = Vec2::new(
        layout.btn_approve_rect.origin.x + 12.0,
        layout.btn_approve_rect.origin.y + 12.0,
    );
    assert_eq!(
        hit_test_master_delivery_console(&state, vp, approve_center),
        Some(MasterDeliveryAction::ApproveRelease)
    );
}

#[test]
fn non_finite_and_tiny_viewports_clamp_safely() {
    let state = MasterDeliveryConsoleState::with_sample_data();
    for vp in [
        Vec2::new(f32::NAN, f32::INFINITY),
        Vec2::new(0.0, 0.0),
        Vec2::new(320.0, 200.0),
    ] {
        let cmds = build_master_delivery_console_commands(&state, vp);
        assert!(!cmds.is_empty());
        assert!(cmds.len() <= MASTER_DELIVERY_CONSOLE_MAX_PRIMITIVES);
    }
}

#[test]
fn copy_catalog_has_unique_keys_and_non_empty_values() {
    let mut keys = BTreeSet::new();
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!value.is_empty());
        assert!(keys.insert(*key), "duplicate key: {key}");
    }
    assert!(keys.len() >= 40);
}

#[test]
fn label_helpers_cover_every_enum_variant() {
    let formats = [
        MasterDeliveryFormat::WavPcm24,
        MasterDeliveryFormat::WavFloat32,
        MasterDeliveryFormat::BwfBroadcast,
        MasterDeliveryFormat::FlacLossless,
        MasterDeliveryFormat::AdmBwfAtmos,
        MasterDeliveryFormat::Mp3Cbr320,
        MasterDeliveryFormat::AacLc256,
    ];
    for fmt in formats {
        assert!(!format_label_zh(fmt).is_empty());
    }
    for st in [
        MasterSignOffState::Draft,
        MasterSignOffState::PendingQc,
        MasterSignOffState::ChangesRequired,
        MasterSignOffState::ApprovedForRelease,
        MasterSignOffState::Superseded,
    ] {
        assert!(!sign_off_state_label_zh(st).is_empty());
    }
    for sev in [
        QcIssueSeverity::Info,
        QcIssueSeverity::Warning,
        QcIssueSeverity::Blocker,
    ] {
        assert!(!severity_label_zh(sev).is_empty());
    }
    for flt in QcFilterMode::ALL {
        assert!(!filter_label_zh(flt).is_empty());
    }
}

#[test]
fn module_sources_obey_zero_forbidden_token_redlines() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("master_delivery_console_ui");
    let files = [
        "mod.rs",
        "copy.rs",
        "theme_bridge.rs",
        "state.rs",
        "layout.rs",
        "render.rs",
    ];
    let rgba_token = format!("{}{}", "Draw2dColor::", "Rgba");
    let u_token = format!("{}{}", "un", "safe");
    let e_token = format!("{}{}", "ext", "ern");
    let hash_map_token = format!("{}{}", "Hash", "Map");
    let hash_set_token = format!("{}{}", "Hash", "Set");
    let unwrap_token = format!("{}{}", ".unw", "rap(");
    let expect_token = format!("{}{}", ".exp", "ect(");
    let panic_token = format!("{}{}", "pan", "ic!(");
    let comment_token = format!("{}{}", "/", "/");

    for filename in files {
        let path = dir.join(filename);
        let content = fs::read_to_string(&path).unwrap_or_default();
        assert!(!content.is_empty(), "empty file: {filename}");
        assert!(!content.contains(&rgba_token), "rgba literal in {filename}");
        assert!(
            !content.contains(&u_token),
            "forbidden u token in {filename}"
        );
        assert!(
            !content.contains(&e_token),
            "forbidden e token in {filename}"
        );
        assert!(!content.contains(&hash_map_token), "hashmap in {filename}");
        assert!(!content.contains(&hash_set_token), "hashset in {filename}");
        assert!(!content.contains(&unwrap_token), "unwrap in {filename}");
        assert!(!content.contains(&expect_token), "expect in {filename}");
        assert!(!content.contains(&panic_token), "panic in {filename}");
        assert!(!content.contains(&comment_token), "comment in {filename}");
    }
}
