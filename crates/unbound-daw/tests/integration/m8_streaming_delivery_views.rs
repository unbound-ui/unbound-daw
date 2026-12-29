use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::json;
use unbound_daw::bridge::ShellEngineBridge;
use unbound_daw::control::actions::{execute_workspace_control_action, extra_control_commands};
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::streaming_delivery::{
    DeliveryProgressState, DitherModeOption, StemExportScopeOption, StreamingDeliveryAction,
    StreamingDeliveryEvent, StreamingDeliveryWizardState, StreamingFormatOption,
    StreamingPresetOption,
};
use unbound_ui::theme::ThemeKind;

static BRIDGE_TEST_SEQ: AtomicU64 = AtomicU64::new(1);

fn temp_export_dir(tag: &str) -> PathBuf {
    let seq = BRIDGE_TEST_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "unbound_daw_m8_bridge_{tag}_{}_{seq}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp export dir");
    dir
}

#[test]
fn bridge_executes_streaming_delivery_for_flac_ogg_mp3_and_populates_certificate_preview() {
    let mut bridge = ShellEngineBridge::new().expect("create shell bridge");
    let mut wizard = StreamingDeliveryWizardState::default();
    bridge.sync_streaming_delivery_stems(&mut wizard);
    assert!(!wizard.stems.is_empty());

    let formats = [
        (
            "flac24",
            StreamingFormatOption::Flac24,
            StreamingPresetOption::SpotifyStandard,
        ),
        (
            "ogg",
            StreamingFormatOption::OggVorbis,
            StreamingPresetOption::AppleMusicStandard,
        ),
        (
            "mp3",
            StreamingFormatOption::Mp3,
            StreamingPresetOption::ClubHighLoudness,
        ),
    ];

    for (tag, fmt, preset) in formats {
        let dir = temp_export_dir(tag);
        wizard
            .apply_action(StreamingDeliveryAction::SelectPreset(preset))
            .expect("select preset");
        wizard
            .apply_action(StreamingDeliveryAction::SelectFormat(fmt))
            .expect("select format");
        wizard
            .apply_action(StreamingDeliveryAction::SelectDitherMode(
                DitherModeOption::Tpdf,
            ))
            .expect("select dither");
        wizard
            .apply_action(StreamingDeliveryAction::SelectScope(
                StemExportScopeOption::AllStemsAndMaster,
            ))
            .expect("select all stems and master");
        wizard
            .apply_action(StreamingDeliveryAction::StartExport)
            .expect("start export");

        let events = wizard.drain_events();
        assert_eq!(events.len(), 1);
        let req = match &events[0] {
            StreamingDeliveryEvent::ExportRequested(req) => req.clone(),
            other => panic!("unexpected event: {other:?}"),
        };

        let result = bridge
            .execute_streaming_delivery_export(&dir, &mut wizard, &req)
            .expect("execute streaming delivery");
        assert!(result.certificate.all_passed);
        assert_eq!(wizard.progress, DeliveryProgressState::Completed);

        let preview = wizard
            .certificate_preview
            .as_ref()
            .expect("certificate preview populated");
        assert!(preview.all_passed);
        assert_eq!(preview.badges.len(), 3);
        assert_eq!(preview.files.len(), result.certificate.files.len());
        assert!(
            result
                .json_certificate_path
                .as_ref()
                .is_some_and(|p| p.exists())
        );
        assert!(
            result
                .markdown_certificate_path
                .as_ref()
                .is_some_and(|p| p.exists())
        );

        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn ctl_streaming_delivery_commands_configure_and_export_full_stem_bundle() {
    let cmds = extra_control_commands();
    for expected in [
        "daw.m8.delivery.sync_stems",
        "daw.m8.delivery.configure",
        "daw.m8.delivery.export",
    ] {
        assert!(
            cmds.iter().any(|c| c.name == expected),
            "missing ctl command {expected}"
        );
    }

    let mut bridge = ShellEngineBridge::new().expect("create shell bridge");
    let mut workspace = WorkspaceViewState::default();
    let dir = temp_export_dir("ctl_full");

    execute_workspace_control_action(
        &mut bridge,
        &mut workspace,
        ThemeKind::Dark,
        &dir,
        "daw.m8.delivery.sync_stems",
        &json!({}),
    )
    .expect("sync stems via ctl");
    assert!(!workspace.streaming_delivery.stems.is_empty());

    execute_workspace_control_action(
        &mut bridge,
        &mut workspace,
        ThemeKind::Dark,
        &dir,
        "daw.m8.delivery.configure",
        &json!({
            "preset": "spotify",
            "format": "flac24",
            "dither": "tpdf_noise_shaped",
            "enable_true_peak_limiter": true,
            "scope": "all_stems_and_master",
            "output_title": "ctl_master_pack",
            "write_certificates": true
        }),
    )
    .expect("configure delivery via ctl");

    execute_workspace_control_action(
        &mut bridge,
        &mut workspace,
        ThemeKind::Dark,
        &dir,
        "daw.m8.delivery.export",
        &json!({}),
    )
    .expect("export delivery via ctl");

    assert_eq!(
        workspace.streaming_delivery.progress,
        DeliveryProgressState::Completed
    );
    let preview = workspace
        .streaming_delivery
        .certificate_preview
        .as_ref()
        .expect("ctl export populates certificate preview");
    assert!(preview.all_passed);
    assert_eq!(preview.badges.len(), 3);
    assert!(dir.join("ctl_master_pack_master.flac").exists());
    assert!(
        dir.join("ctl_master_pack_compliance_certificate.json")
            .exists()
    );
    assert!(
        dir.join("ctl_master_pack_compliance_certificate.md")
            .exists()
    );

    let _ = fs::remove_dir_all(&dir);
}
