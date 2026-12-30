use crate::views::extension_sdk_ui::copy::{
    COPY_BADGE_SIG_INVALID, COPY_BTN_EXPORT_BUNDLE, COPY_BTN_EXPORT_DISABLED,
    COPY_EMPTY_EXTENSIONS_TITLE, COPY_INTEGRITY_FAILED, COPY_INTEGRITY_OK,
    COPY_STATUS_SIGNATURE_INVALID, UI_COPY_CATALOG,
};
use crate::views::extension_sdk_ui::layout::{
    EXTENSION_SDK_UI_MAX_PRIMITIVES, PanelColors, render_extension_sdk_panel,
    render_extension_sdk_panel_with_stats,
};
use crate::views::extension_sdk_ui::view_model::{
    ExtensionCardStatus, ExtensionCardView, ExtensionPanelAction, ExtensionPanelTab,
    ExtensionSdkPanelViewModel,
};
use crate::views::studio_theme::ssot::DawThemeId;
use unbound_ui::widgets::Draw2dCommand;

fn sample_extensions() -> Vec<ExtensionCardView> {
    vec![
        ExtensionCardView {
            extension_id: "ext.eq.clean".to_string(),
            display_name: "纯净线性相位均衡器".to_string(),
            version: "1.2.0".to_string(),
            status: ExtensionCardStatus::VerifiedEnabled,
            cert_score: 100,
            param_count: 16,
        },
        ExtensionCardView {
            extension_id: "ext.comp.bus".to_string(),
            display_name: "母带总线压缩器".to_string(),
            version: "0.9.4".to_string(),
            status: ExtensionCardStatus::VerifiedDisabled,
            cert_score: 96,
            param_count: 12,
        },
        ExtensionCardView {
            extension_id: "ext.tape.warn".to_string(),
            display_name: "实验性磁带饱和".to_string(),
            version: "0.3.1".to_string(),
            status: ExtensionCardStatus::Quarantined,
            cert_score: 72,
            param_count: 8,
        },
        ExtensionCardView {
            extension_id: "ext.bad.sig".to_string(),
            display_name: "未签名第三方混响".to_string(),
            version: "0.1.0".to_string(),
            status: ExtensionCardStatus::SignatureInvalid,
            cert_score: 0,
            param_count: 6,
        },
    ]
}

fn contains_text(cmds: &[Draw2dCommand], needle: &str) -> bool {
    cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains(needle),
        _ => false,
    })
}

#[test]
fn all_four_themes_render_within_budget() {
    let mut vm = ExtensionSdkPanelViewModel {
        telemetry_consent_enabled: true,
        last_bundle_id: Some("diag-2026-0001".to_string()),
        scrubbed_total_count: 14,
        integrity_ok: true,
        extensions: sample_extensions(),
        active_tab_index: 0,
    };

    for theme_id in DawThemeId::ALL {
        vm.active_tab_index = 0;
        let (diag_cmds, diag_stats) =
            render_extension_sdk_panel_with_stats(&vm, theme_id, 1280.0, 720.0);
        assert!(diag_stats.within_budget);
        assert_eq!(diag_stats.tab_rendered, ExtensionPanelTab::Diagnostics);
        assert!(diag_cmds.len() <= EXTENSION_SDK_UI_MAX_PRIMITIVES);
        assert!(!diag_cmds.is_empty());

        vm.active_tab_index = 1;
        let (ext_cmds, ext_stats) =
            render_extension_sdk_panel_with_stats(&vm, theme_id, 1280.0, 720.0);
        assert!(ext_stats.within_budget);
        assert_eq!(ext_stats.tab_rendered, ExtensionPanelTab::Extensions);
        assert_eq!(ext_stats.extensions_rendered, 4);
        assert!(!ext_stats.extensions_truncated);
        assert!(ext_cmds.len() <= EXTENSION_SDK_UI_MAX_PRIMITIVES);
    }
}

#[test]
fn empty_extensions_list_renders_empty_state() {
    let vm = ExtensionSdkPanelViewModel {
        telemetry_consent_enabled: false,
        last_bundle_id: None,
        scrubbed_total_count: 0,
        integrity_ok: false,
        extensions: Vec::new(),
        active_tab_index: 1,
    };
    let (cmds, stats) = render_extension_sdk_panel_with_stats(&vm, DawThemeId::Dark, 1024.0, 640.0);
    assert!(stats.within_budget);
    assert_eq!(stats.extensions_rendered, 0);
    assert!(contains_text(&cmds, COPY_EMPTY_EXTENSIONS_TITLE));
}

#[test]
fn signature_invalid_highlights_quarantine_and_blocks_enable() {
    let mut vm = ExtensionSdkPanelViewModel {
        extensions: sample_extensions(),
        active_tab_index: 1,
        ..ExtensionSdkPanelViewModel::default()
    };
    let cmds = render_extension_sdk_panel(&vm, DawThemeId::HighContrast, 1200.0, 760.0);
    assert!(contains_text(&cmds, COPY_STATUS_SIGNATURE_INVALID));
    assert!(contains_text(&cmds, COPY_BADGE_SIG_INVALID));

    assert!(!vm.apply_action(ExtensionPanelAction::EnableExtension(
        "ext.bad.sig".to_string()
    )));
    assert!(!vm.apply_action(ExtensionPanelAction::ReverifyExtension(
        "ext.bad.sig".to_string()
    )));
    assert_eq!(
        vm.extensions[3].status,
        ExtensionCardStatus::SignatureInvalid
    );
}

#[test]
fn quarantined_extension_requires_reverify_before_enable() {
    let mut vm = ExtensionSdkPanelViewModel {
        extensions: sample_extensions(),
        ..ExtensionSdkPanelViewModel::default()
    };
    assert!(!vm.apply_action(ExtensionPanelAction::EnableExtension(
        "ext.tape.warn".to_string()
    )));
    assert!(vm.apply_action(ExtensionPanelAction::ReverifyExtension(
        "ext.tape.warn".to_string()
    )));
    assert_eq!(
        vm.extensions[2].status,
        ExtensionCardStatus::VerifiedDisabled
    );
    assert!(vm.apply_action(ExtensionPanelAction::EnableExtension(
        "ext.tape.warn".to_string()
    )));
    assert_eq!(
        vm.extensions[2].status,
        ExtensionCardStatus::VerifiedEnabled
    );
}

#[test]
fn privacy_denied_disables_export_and_blocks_action() {
    let mut vm = ExtensionSdkPanelViewModel {
        telemetry_consent_enabled: false,
        last_bundle_id: Some("diag-009".to_string()),
        scrubbed_total_count: 3,
        integrity_ok: true,
        extensions: Vec::new(),
        active_tab_index: 0,
    };
    assert!(!vm.can_export_diagnostics());
    assert!(!vm.apply_action(ExtensionPanelAction::RequestExportDiagnosticBundle));
    let cmds = render_extension_sdk_panel(&vm, DawThemeId::Light, 960.0, 600.0);
    assert!(contains_text(&cmds, COPY_BTN_EXPORT_DISABLED));
}

#[test]
fn privacy_enabled_allows_export_action() {
    let mut vm = ExtensionSdkPanelViewModel {
        telemetry_consent_enabled: false,
        active_tab_index: 0,
        ..ExtensionSdkPanelViewModel::default()
    };
    assert!(vm.apply_action(ExtensionPanelAction::ToggleTelemetryConsent));
    assert!(vm.can_export_diagnostics());
    assert!(vm.apply_action(ExtensionPanelAction::RequestExportDiagnosticBundle));
    let cmds = render_extension_sdk_panel(&vm, DawThemeId::WarmAnalog, 960.0, 600.0);
    assert!(contains_text(&cmds, COPY_BTN_EXPORT_BUNDLE));
}

#[test]
fn integrity_ok_and_error_states_render_distinct_labels() {
    let ok_vm = ExtensionSdkPanelViewModel {
        telemetry_consent_enabled: true,
        last_bundle_id: Some("diag-ok".to_string()),
        scrubbed_total_count: 5,
        integrity_ok: true,
        extensions: Vec::new(),
        active_tab_index: 0,
    };
    let bad_vm = ExtensionSdkPanelViewModel {
        integrity_ok: false,
        ..ok_vm.clone()
    };
    let ok_cmds = render_extension_sdk_panel(&ok_vm, DawThemeId::Dark, 960.0, 600.0);
    let bad_cmds = render_extension_sdk_panel(&bad_vm, DawThemeId::Dark, 960.0, 600.0);
    assert!(contains_text(&ok_cmds, COPY_INTEGRITY_OK));
    assert!(contains_text(&bad_cmds, COPY_INTEGRITY_FAILED));
    assert!(bad_vm.has_alerts());
}

#[test]
fn huge_extension_list_respects_primitive_budget() {
    let extensions = (0..180)
        .map(|idx| ExtensionCardView {
            extension_id: format!("ext.mass.{idx}"),
            display_name: format!("批量测试扩展 {idx}"),
            version: "1.0.0".to_string(),
            status: ExtensionCardStatus::VerifiedEnabled,
            cert_score: 98,
            param_count: 10,
        })
        .collect();
    let vm = ExtensionSdkPanelViewModel {
        extensions,
        active_tab_index: 1,
        ..ExtensionSdkPanelViewModel::default()
    };
    let (cmds, stats) = render_extension_sdk_panel_with_stats(&vm, DawThemeId::Dark, 1440.0, 900.0);
    assert!(stats.within_budget);
    assert!(cmds.len() <= EXTENSION_SDK_UI_MAX_PRIMITIVES);
    assert!(stats.extensions_truncated);
    assert!(stats.extensions_rendered > 0);
    assert!(stats.extensions_rendered < 180);
}

#[test]
fn narrow_and_non_finite_viewports_render_safely() {
    let vm = ExtensionSdkPanelViewModel {
        extensions: sample_extensions(),
        active_tab_index: 1,
        ..ExtensionSdkPanelViewModel::default()
    };
    for (w, h) in [(320.0, 480.0), (120.0, 120.0), (f32::NAN, f32::INFINITY)] {
        let (cmds, stats) = render_extension_sdk_panel_with_stats(&vm, DawThemeId::Dark, w, h);
        assert!(stats.within_budget);
        assert!(cmds.len() <= EXTENSION_SDK_UI_MAX_PRIMITIVES);
    }
}

#[test]
fn copy_catalog_is_non_empty_and_has_no_blank_entries() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
    }
}

#[test]
fn tab_switching_clamps_out_of_range_index() {
    let mut vm = ExtensionSdkPanelViewModel {
        active_tab_index: 9,
        ..ExtensionSdkPanelViewModel::default()
    };
    assert_eq!(vm.active_tab(), ExtensionPanelTab::Extensions);
    assert!(vm.apply_action(ExtensionPanelAction::SelectTab(0)));
    assert_eq!(vm.active_tab(), ExtensionPanelTab::Diagnostics);
    assert!(!vm.apply_action(ExtensionPanelAction::SelectTab(0)));
}

#[test]
fn average_cert_score_and_counts_match_fixtures() {
    let empty_vm = ExtensionSdkPanelViewModel::default();
    assert_eq!(empty_vm.average_cert_score(), None);
    assert_eq!(empty_vm.verified_enabled_count(), 0);
    assert_eq!(empty_vm.quarantined_or_invalid_count(), 0);

    let vm = ExtensionSdkPanelViewModel {
        extensions: sample_extensions(),
        ..ExtensionSdkPanelViewModel::default()
    };
    assert_eq!(vm.verified_enabled_count(), 1);
    assert_eq!(vm.quarantined_or_invalid_count(), 2);
    assert_eq!(vm.average_cert_score(), Some(67));
}

#[test]
fn verified_extension_disable_and_quarantine_transitions() {
    let mut vm = ExtensionSdkPanelViewModel {
        extensions: sample_extensions(),
        ..ExtensionSdkPanelViewModel::default()
    };
    assert!(vm.apply_action(ExtensionPanelAction::DisableExtension(
        "ext.eq.clean".to_string()
    )));
    assert_eq!(
        vm.extensions[0].status,
        ExtensionCardStatus::VerifiedDisabled
    );
    assert!(vm.apply_action(ExtensionPanelAction::QuarantineExtension(
        "ext.eq.clean".to_string()
    )));
    assert_eq!(vm.extensions[0].status, ExtensionCardStatus::Quarantined);
    assert!(!vm.apply_action(ExtensionPanelAction::QuarantineExtension(
        "ext.eq.clean".to_string()
    )));
}

#[test]
fn repeated_renders_are_deterministic() {
    let vm = ExtensionSdkPanelViewModel {
        telemetry_consent_enabled: true,
        last_bundle_id: Some("diag-det".to_string()),
        scrubbed_total_count: 9,
        integrity_ok: true,
        extensions: sample_extensions(),
        active_tab_index: 1,
    };
    let a = render_extension_sdk_panel(&vm, DawThemeId::Dark, 1280.0, 720.0);
    let b = render_extension_sdk_panel(&vm, DawThemeId::Dark, 1280.0, 720.0);
    assert_eq!(a.len(), b.len());
    assert_eq!(a, b);
}

#[test]
fn theme_palettes_differ_across_four_themes() {
    let dark = PanelColors::for_theme(DawThemeId::Dark);
    let light = PanelColors::for_theme(DawThemeId::Light);
    let warm = PanelColors::for_theme(DawThemeId::WarmAnalog);
    let hc = PanelColors::for_theme(DawThemeId::HighContrast);
    assert_ne!(dark.canvas_bg, light.canvas_bg);
    assert_ne!(dark.canvas_bg, warm.canvas_bg);
    assert_ne!(dark.canvas_bg, hc.canvas_bg);
    assert_ne!(light.canvas_bg, hc.canvas_bg);
}
