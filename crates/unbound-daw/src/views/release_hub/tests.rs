use std::collections::BTreeMap;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

use crate::views::release_hub::copy::UI_COPY_CATALOG;
use crate::views::release_hub::diagnostics::{
    AudioDiagnosticsSummary, DiagnosticsBundleInput, DiagnosticsError, DiagnosticsManifest,
    ENV_WHITELIST, HardwarePrefsSnapshot, MAX_DIAGNOSTICS_BUNDLE_BYTES, PrivacyRedactor,
    RecoveryAuditSnapshot, RedactionConfig, RedactionReport, build_diagnostics_bundle,
    build_diagnostics_preview, crc32_ieee, default_bundle_filename, fnv1a_64_hex8,
};
use crate::views::release_hub::state::{ReleaseHubState, apply_release_hub_action};
use crate::views::release_hub::types::{
    AudioLatencyPreset, ReleaseChannel, ReleaseHubAction, ReleaseHubEvent, ReleaseHubTab,
    ReleaseHubViewportMetrics, UpdateStage, UpdateTransitionError,
};
use crate::views::release_hub::view::{
    build_bundle_budget_bar_commands, build_health_overview_bar_commands, build_release_hub_view,
};

struct ReleaseHubHarnessApp {
    state: ReleaseHubState,
    metrics: ReleaseHubViewportMetrics,
}

impl ReleaseHubHarnessApp {
    fn new(theme: ThemeKind, width: f32, height: f32, scale: f32) -> Self {
        let state = ReleaseHubState::new_sample(theme);
        Self {
            state,
            metrics: ReleaseHubViewportMetrics::from_viewport(width, height, scale),
        }
    }
}

impl Application for ReleaseHubHarnessApp {
    type State = ReleaseHubState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<ReleaseHubAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_release_hub_view(state, self.metrics, builder);
    }
}

fn parse_stored_zip(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut entries = BTreeMap::new();
    let mut offset = 0usize;
    while offset + 30 <= bytes.len() {
        let sig = u32::from_le_bytes(
            bytes[offset..offset + 4]
                .try_into()
                .expect("zip local header sig"),
        );
        if sig != 0x0403_4b50 {
            break;
        }
        let expected_crc =
            u32::from_le_bytes(bytes[offset + 14..offset + 18].try_into().expect("zip crc"));
        let compressed_len = u32::from_le_bytes(
            bytes[offset + 18..offset + 22]
                .try_into()
                .expect("zip comp len"),
        ) as usize;
        let uncompressed_len = u32::from_le_bytes(
            bytes[offset + 22..offset + 26]
                .try_into()
                .expect("zip uncomp len"),
        ) as usize;
        assert_eq!(compressed_len, uncompressed_len);
        let name_len = u16::from_le_bytes(
            bytes[offset + 26..offset + 28]
                .try_into()
                .expect("zip name len"),
        ) as usize;
        let extra_len = u16::from_le_bytes(
            bytes[offset + 28..offset + 30]
                .try_into()
                .expect("zip extra len"),
        ) as usize;
        let name_start = offset + 30;
        let name_end = name_start + name_len;
        let data_start = name_end + extra_len;
        let data_end = data_start + compressed_len;
        let name = String::from_utf8(bytes[name_start..name_end].to_vec()).expect("utf8 name");
        let payload = bytes[data_start..data_end].to_vec();
        assert_eq!(
            crc32_ieee(&payload),
            expected_crc,
            "CRC-32 mismatch for {name}"
        );
        entries.insert(name, payload);
        offset = data_end;
    }
    entries
}

fn build_hostile_diagnostics_input() -> DiagnosticsBundleInput {
    let mut raw_env = BTreeMap::new();
    raw_env.insert("UNBOUND_THEME".to_string(), "dark".to_string());
    raw_env.insert("UNBOUND_AUDIO_BACKEND".to_string(), "wasapi".to_string());
    raw_env.insert("RUST_LOG".to_string(), "debug".to_string());
    raw_env.insert("LANG".to_string(), "zh_CN.UTF-8".to_string());
    raw_env.insert("LC_ALL".to_string(), "zh_CN.UTF-8".to_string());
    raw_env.insert(
        "GITHUB_TOKEN".to_string(),
        "ghp_SuperSecretToken9876543210abcdef".to_string(),
    );
    raw_env.insert(
        "AWS_SECRET_ACCESS_KEY".to_string(),
        "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY".to_string(),
    );
    raw_env.insert("HOME".to_string(), "/home/alice_chen".to_string());
    raw_env.insert("USER".to_string(), "alice_chen".to_string());
    raw_env.insert(
        "USERPROFILE".to_string(),
        "C:\\Users\\AliceStudio".to_string(),
    );

    let secret_project_linux = "/home/alice_chen/Music/UnreleasedAlbum/MidnightSecret.udaw";
    let secret_project_win = "C:\\Users\\AliceStudio\\Projects\\ClientMaster2026.udaw";

    DiagnosticsBundleInput {
        app_version: "1.0.0".to_string(),
        channel: ReleaseChannel::Stable,
        os_family: "linux".to_string(),
        arch: "x86_64".to_string(),
        locale: "zh-CN".to_string(),
        theme: "dark".to_string(),
        window_logical_size: [1280, 800],
        audio_summary: AudioDiagnosticsSummary {
            backend_kind: "CoreAudio /home/alice_chen/dev".to_string(),
            sample_rate_hz: 48_000,
            buffer_frames: 256,
            round_trip_latency_ms: 10.67,
            xrun_count: 2,
        },
        crash_loop_count: 1,
        recovery_audit: RecoveryAuditSnapshot {
            status: "recovery_available".to_string(),
            read_only: true,
            project_path: Some(secret_project_linux.to_string()),
            autosave_dir: Some("/home/alice_chen/.local/share/unbound-daw/autosave".to_string()),
            valid_slots: 2,
            corrupt_slots: 0,
            recovery_ready: true,
            recommendations: vec![format!(
                "请检查 {} 与账户 alice.chen@secret-studio.org 的本地快照",
                secret_project_win
            )],
        },
        hardware_prefs: HardwarePrefsSnapshot {
            theme: "dark".to_string(),
            locale: "zh-CN".to_string(),
            preferred_sample_rate_hz: 48_000,
            preferred_buffer_frames: 256,
            auto_fallback_safe_audio: true,
        },
        recent_logs: vec![
            format!("open project {secret_project_linux} by user alice_chen"),
            format!("backup mirror {secret_project_win} from C:\\Users\\AliceStudio\\Desktop"),
            "mac path /Users/bob_mixer/Documents/session.log".to_string(),
            "auth header Authorization: Bearer eyJhbGciOiJIUzI1NiJ9.secretpayload.sig12345"
                .to_string(),
            "gh cli token ghp_AbCdEfGhIjKlMnOpQrStUvWxYz1234567890".to_string(),
            "openai key sk-proj-99887766554433221100aabbccdd".to_string(),
            "query api_key=my_private_api_secret_value&password=UltraSecretPass99".to_string(),
            "contact producer alice.chen@secret-studio.org from 192.168.42.199 and fe80::1ff:fe23:4567:890a"
                .to_string(),
            "hardware dongle serial 9876543210987654 active".to_string(),
        ],
        raw_env_vars: raw_env,
        redaction_config: RedactionConfig {
            user_home_dirs: vec![
                "/home/alice_chen".to_string(),
                "C:\\Users\\AliceStudio".to_string(),
            ],
            known_usernames: vec!["alice_chen".to_string(), "AliceStudio".to_string()],
            project_paths: vec![
                secret_project_linux.to_string(),
                secret_project_win.to_string(),
            ],
        },
        extra_attachment_names: Vec::new(),
    }
}

#[test]
fn diagnostics_bundle_adversarial_redaction_leaks_zero_secrets_and_stays_under_2mib() {
    let input = build_hostile_diagnostics_input();
    let bundle =
        build_diagnostics_bundle(&input, "20261230-120000").expect("build redacted bundle");

    assert_eq!(
        bundle.file_name,
        "unbound-daw-diag-v1.0.0-20261230-120000.zip"
    );
    assert!(bundle.zip_bytes.len() <= MAX_DIAGNOSTICS_BUNDLE_BYTES);
    assert!(!bundle.zip_bytes.is_empty());
    assert!(bundle.redaction_report.total_redactions() >= 10);

    let extracted = parse_stored_zip(&bundle.zip_bytes);
    assert_eq!(extracted.len(), 4);
    assert!(extracted.contains_key("diagnostics-manifest.json"));
    assert!(extracted.contains_key("recovery-audit.json"));
    assert!(extracted.contains_key("recent-logs.txt"));
    assert!(extracted.contains_key("hardware-prefs-redacted.json"));

    let raw_zip_lossy = String::from_utf8_lossy(&bundle.zip_bytes);
    let forbidden_leaks = [
        "alice_chen",
        "AliceStudio",
        "bob_mixer",
        "MidnightSecret",
        "ClientMaster2026",
        "UnreleasedAlbum",
        "alice.chen@secret-studio.org",
        "ghp_SuperSecretToken9876543210abcdef",
        "ghp_AbCdEfGhIjKlMnOpQrStUvWxYz1234567890",
        "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
        "eyJhbGciOiJIUzI1NiJ9",
        "sk-proj-99887766554433221100aabbccdd",
        "my_private_api_secret_value",
        "UltraSecretPass99",
        "192.168.42.199",
        "fe80::1ff:fe23:4567:890a",
        "9876543210987654",
        "GITHUB_TOKEN",
        "AWS_SECRET_ACCESS_KEY",
        "USERPROFILE",
    ];
    for secret in forbidden_leaks {
        assert!(
            !raw_zip_lossy.contains(secret),
            "raw zip leaked sensitive string: {secret}"
        );
        for (entry_name, data) in &extracted {
            let text = String::from_utf8_lossy(data);
            assert!(
                !text.contains(secret),
                "entry {entry_name} leaked sensitive string: {secret}"
            );
        }
    }

    let manifest: DiagnosticsManifest =
        serde_json::from_slice(&extracted["diagnostics-manifest.json"]).expect("parse manifest");
    assert_eq!(manifest.schema_version, 1);
    assert!(manifest.offline_only);
    assert!(manifest.zero_telemetry);
    for key in manifest.env_whitelist.keys() {
        assert!(
            ENV_WHITELIST.contains(&key.as_str()),
            "unexpected non-whitelisted env key: {key}"
        );
    }
    assert_eq!(manifest.env_whitelist.len(), 5);
    assert_eq!(manifest.redaction_stats.env_vars_dropped, 5);

    let logs = String::from_utf8_lossy(&extracted["recent-logs.txt"]);
    assert!(logs.contains("<USER_HOME>"));
    assert!(logs.contains("<PROJECT_DIR>/"));
    assert!(logs.contains("<REDACTED_EMAIL>"));
    assert!(logs.contains("<REDACTED_TOKEN>"));
    assert!(logs.contains("<REDACTED_IP>"));
    assert!(logs.contains("<REDACTED_SERIAL>"));

    let expected_linux_hash =
        fnv1a_64_hex8("/home/alice_chen/Music/UnreleasedAlbum/MidnightSecret.udaw");
    let recovery_text = String::from_utf8_lossy(&extracted["recovery-audit.json"]);
    assert!(recovery_text.contains(&format!("<PROJECT_DIR>/{expected_linux_hash}.udaw")));
    assert!(recovery_text.contains("<USER_HOME>/.local/share/unbound-daw/autosave"));
}

#[test]
fn diagnostics_bundle_enforces_2mib_hard_size_cap_under_huge_log_flood() {
    let mut input = build_hostile_diagnostics_input();
    let long_line = format!(
        "[WARN] audio buffer spike on /home/alice_chen/Projects/HugeMix.udaw user=alice_chen payload={}",
        "X".repeat(16_384)
    );
    input.recent_logs = vec![long_line; 400];

    let bundle = build_diagnostics_bundle(&input, "20261230-120500").expect("bundle capped");
    assert!(
        bundle.zip_bytes.len() <= MAX_DIAGNOSTICS_BUNDLE_BYTES,
        "bundle exceeded 2 MiB hard cap: {} bytes",
        bundle.zip_bytes.len()
    );
    assert!(bundle.logs_truncated);

    let extracted = parse_stored_zip(&bundle.zip_bytes);
    assert_eq!(extracted.len(), 4);
    let logs = String::from_utf8_lossy(&extracted["recent-logs.txt"]);
    assert!(!logs.contains("alice_chen"));
    assert!(!logs.contains("HugeMix"));
    assert!(logs.contains("<PROJECT_DIR>/"));
}

#[test]
fn diagnostics_bundle_rejects_forbidden_audio_and_project_attachments() {
    for forbidden in [
        "master-bounce.wav",
        "vocal-take.flac",
        "demo-mix.mp3",
        "song-project.udaw",
        "melody.mid",
    ] {
        let mut input = build_hostile_diagnostics_input();
        input.extra_attachment_names.push(forbidden.to_string());
        let err = build_diagnostics_bundle(&input, "20261230-120000")
            .expect_err("must reject media/project payload");
        assert_eq!(
            err,
            DiagnosticsError::ForbiddenPayloadDetected(forbidden.to_string())
        );
    }
}

#[test]
fn update_state_machine_enforces_all_eight_states_and_rejects_illegal_transitions() {
    let mut state = ReleaseHubState::new_sample(ThemeKind::Dark);
    state.update_stage = UpdateStage::Idle;

    assert_eq!(
        state.start_download(),
        Err(UpdateTransitionError::InvalidTransition)
    );
    assert_eq!(
        state.mark_up_to_date(),
        Err(UpdateTransitionError::InvalidTransition)
    );
    assert_eq!(
        state.mark_ready_to_restart(),
        Err(UpdateTransitionError::InvalidTransition)
    );

    state.begin_update_check().expect("idle -> checking");
    assert_eq!(state.update_stage, UpdateStage::Checking);
    assert_eq!(
        state.begin_update_check(),
        Err(UpdateTransitionError::InvalidTransition)
    );

    state
        .mark_update_available(
            "1.1.0".to_string(),
            "新增商业发布中心".to_string(),
            1_500_000,
            24_000_000,
            true,
        )
        .expect("checking -> available");
    let target = state.start_download().expect("available -> downloading");
    assert_eq!(target, "1.1.0");

    assert_eq!(
        state.update_download_progress(101),
        Err(UpdateTransitionError::InvalidProgress(101))
    );
    state.update_download_progress(50).expect("50%");
    assert_eq!(
        state.begin_verify(),
        Err(UpdateTransitionError::InvalidTransition)
    );
    state.update_download_progress(100).expect("100%");
    state.begin_verify().expect("downloading 100% -> verifying");
    state
        .mark_ready_to_restart()
        .expect("verifying -> ready_to_restart");
    assert_eq!(
        state.update_stage,
        UpdateStage::ReadyToRestart {
            target_version: "1.1.0".to_string()
        }
    );

    let mut err_state = ReleaseHubState::new_sample(ThemeKind::Light);
    err_state.update_stage = UpdateStage::Idle;
    err_state.begin_update_check().expect("check");
    err_state
        .fail_update("网络连接超时".to_string())
        .expect("checking -> error");
    err_state.begin_update_check().expect("error -> checking");
    err_state.mark_up_to_date().expect("checking -> up_to_date");
    assert_eq!(err_state.update_stage, UpdateStage::UpToDate);
}

#[test]
fn release_hub_actions_and_preview_flow_work_end_to_end() {
    let mut state = ReleaseHubState::new_sample(ThemeKind::Dark);
    let app = ReleaseHubHarnessApp::new(ThemeKind::Dark, 1280.0, 800.0, 1.0);
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));

    assert!(apply_release_hub_action(
        &mut state,
        &mut runtime,
        ReleaseHubAction::SelectChannel(ReleaseChannel::Beta),
    ));
    assert!(apply_release_hub_action(
        &mut state,
        &mut runtime,
        ReleaseHubAction::SelectLatencyPreset(AudioLatencyPreset::LowLatency),
    ));
    assert!(apply_release_hub_action(
        &mut state,
        &mut runtime,
        ReleaseHubAction::SelectTab(ReleaseHubTab::Diagnostics),
    ));
    assert!(apply_release_hub_action(
        &mut state,
        &mut runtime,
        ReleaseHubAction::ToggleDiagnosticsPreview,
    ));
    assert!(!state.preview_expanded);
    assert!(apply_release_hub_action(
        &mut state,
        &mut runtime,
        ReleaseHubAction::ExportDiagnosticsBundle,
    ));
    assert!(state.last_exported_bundle.is_some());

    let events = state.drain_events();
    assert!(matches!(
        events.first(),
        Some(ReleaseHubEvent::ChannelChanged(ReleaseChannel::Beta))
    ));
    assert!(matches!(
        events.get(1),
        Some(ReleaseHubEvent::LatencyPresetSelected(
            AudioLatencyPreset::LowLatency
        ))
    ));
    assert!(matches!(
        events.last(),
        Some(ReleaseHubEvent::DiagnosticsBundleExported { .. })
    ));

    let preview = build_diagnostics_preview(&state.diagnostics_input).expect("preview");
    assert_eq!(preview.len(), 4);
    assert_eq!(
        default_bundle_filename("1.0.0", "20261230-120000"),
        "unbound-daw-diag-v1.0.0-20261230-120000.zip"
    );
    let redactor = PrivacyRedactor::new(RedactionConfig::default());
    let mut rep = RedactionReport::default();
    let cleaned = redactor.redact_text("email test@example.com", &mut rep);
    assert_eq!(cleaned, "email <REDACTED_EMAIL>");
    assert_eq!(rep.emails_redacted, 1);
}

#[test]
fn release_hub_ui_copy_catalog_is_pure_chinese_without_internal_jargon() {
    let forbidden = [
        concat!("Vul", "kan"),
        concat!("unbound-", "ui"),
        concat!("unbound-", "webview"),
        concat!("View", "Builder"),
        concat!("Engine", "Snapshot"),
        concat!("Offscreen", "TestHarness"),
        concat!("Patch", "Graph"),
        concat!("Sample", "Frame"),
        concat!("Bpm", "Milli"),
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("P", "R"),
        concat!("F", "FI"),
        concat!("M", "CP"),
        concat!("Con", "solidator"),
        concat!("Lava", "pipe"),
        concat!("Win", "VDD"),
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "copy entry must contain Chinese characters: {entry}"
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
fn release_hub_offscreen_render_dark_and_light_at_standard_and_narrow_viewports() {
    let out_dir = std::env::var_os("UNBOUND_RELEASE_HUB_SCREENSHOT_DIR").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        std::fs::create_dir_all(dir).expect("create screenshot dir");
    }

    let viewports = [
        ("1280x800", 1280u32, 800u32, 1.0_f32),
        ("1024x720", 1024u32, 720u32, 1.0_f32),
    ];
    for (vp_slug, width, height, scale) in viewports {
        for (theme, theme_slug) in [(ThemeKind::Dark, "dark"), (ThemeKind::Light, "light")] {
            let state = ReleaseHubState::new_sample(theme);
            let metrics =
                ReleaseHubViewportMetrics::from_viewport(width as f32, height as f32, scale);
            assert!(
                !build_bundle_budget_bar_commands(
                    &state,
                    metrics.budget_bar_size.x,
                    metrics.budget_bar_size.y,
                )
                .is_empty()
            );
            assert!(
                !build_health_overview_bar_commands(
                    &state,
                    metrics.health_bar_size.x,
                    metrics.health_bar_size.y,
                )
                .is_empty()
            );

            let app = ReleaseHubHarnessApp::new(theme, width as f32, height as f32, scale);
            let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
                continue;
            };
            harness.runtime_mut().set_theme(theme);
            let img = harness.render_frame(0.0).expect("render offscreen frame");
            let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
            assert!(!img.region_is_uniform(full_rect));

            if let Some(dir) = &out_dir {
                let png_path = dir.join(format!("release-hub-{vp_slug}-{theme_slug}.png"));
                img.save_png(&png_path).expect("save release hub png");
            }
        }
    }
}
