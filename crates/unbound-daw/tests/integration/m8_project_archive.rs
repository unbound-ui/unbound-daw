use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw::bridge::ShellEngineBridge;
use unbound_daw::views::project_archive::{
    ArchiveDialogTab, KEY_CONFIRM_COMPAT_BTN, KEY_CONFIRM_SAVE_BTN, KEY_METADATA_SAVE_BTN,
    KEY_RELOC_BATCH_APPLY_BTN, KEY_RELOC_PLACEHOLDER_ALL_BTN, KEY_RELOC_SCAN_BTN,
    KEY_TAB_METADATA_BTN, KEY_TAB_RELOCATOR_BTN, ProjectArchiveAction, ProjectArchiveViewState,
    ProjectArchiveViewportMetrics, RelocationRowDecision, UI_COPY_CATALOG,
    apply_project_archive_action, build_dedup_savings_bar_commands, build_project_archive_panel,
};
use unbound_daw_core::id::AudioAssetId;
use unbound_daw_core::project_archive::{
    ArchiveOptions, ArchiveSourceFormat, ArchiveSummary, MissingAssetDescriptor,
    MissingAssetReason, ProjectArchiveMetadata, RelocationResolution,
};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

static M8_DAW_SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_dir(label: &str) -> PathBuf {
    let seq = M8_DAW_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("unbound_daw_m8_ui_{label}_{pid}_{seq}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

struct ArchivePanelHarnessApp {
    initial_theme: ThemeKind,
    viewport_width: f32,
    viewport_height: f32,
    scale_factor: f32,
    initial_tab: ArchiveDialogTab,
}

impl ArchivePanelHarnessApp {
    fn new(
        theme: ThemeKind,
        width: f32,
        height: f32,
        scale_factor: f32,
        tab: ArchiveDialogTab,
    ) -> Self {
        Self {
            initial_theme: theme,
            viewport_width: width,
            viewport_height: height,
            scale_factor,
            initial_tab: tab,
        }
    }
}

impl Application for ArchivePanelHarnessApp {
    type State = ProjectArchiveViewState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        let mut state = ProjectArchiveViewState {
            active_tab: self.initial_tab,
            theme: self.initial_theme,
            ..ProjectArchiveViewState::default()
        };
        state.sync_from_summary(&ArchiveSummary {
            archive_format_version: 2,
            total_asset_refs: 6,
            unique_content_blocks: 4,
            deduplicated_refs: 2,
            total_logical_bytes: 12_000_000,
            total_stored_bytes: 8_000_000,
            saved_bytes: 4_000_000,
        });
        state.sync_from_metadata(&ProjectArchiveMetadata {
            title: "城市夜曲".to_owned(),
            author: "林夏".to_owned(),
            producer: "北岸录音棚".to_owned(),
            key_signature: "D Minor".to_owned(),
            bpm_summary: "120 BPM".to_owned(),
            copyright: "2026".to_owned(),
            isrc: "CN-B02-26-00088".to_owned(),
            custom_tags: vec!["合成波".to_owned(), "混音".to_owned()],
            production_notes: "人声轨已预留混响发送通道。".to_owned(),
            archived_at_unix_secs: None,
            extra_fields: BTreeMap::new(),
        });
        state.sync_from_missing_descriptors(&[MissingAssetDescriptor {
            asset_id: AudioAssetId::new(101),
            original_name: "主歌人声.wav".to_owned(),
            original_relative_path: "/studio/主歌人声.wav".to_owned(),
            expected_bundle_rel_path: "assets/deadbeef.wav".to_owned(),
            expected_sha256: "deadbeef".to_owned(),
            expected_byte_len: 1_048_576,
            expected_sample_rate_hz: 48_000,
            expected_channels: 2,
            expected_frame_count: 48_000,
            expected_duration_ms: 1_000,
            referencing_track_ids: Vec::new(),
            referencing_track_names: vec!["主唱轨".to_owned()],
            reason: MissingAssetReason::NotFound,
        }]);
        state.active_tab = self.initial_tab;
        state
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let AppEvent::Theme { kind } = event {
            state.theme = kind;
            return EventOutcome::new(DirtyFlags::PAINT);
        }
        if let Some(action) = event.action::<ProjectArchiveAction>(ctx)
            && apply_project_archive_action(state, &action)
        {
            return EventOutcome::new(DirtyFlags::PAINT | DirtyFlags::LAYOUT);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let metrics = ProjectArchiveViewportMetrics::from_viewport(
            self.viewport_width,
            self.viewport_height,
            self.scale_factor,
        );
        build_project_archive_panel(state, metrics, view);
    }
}

#[test]
fn bridge_project_archive_save_move_load_and_metadata_roundtrip() {
    let root = temp_dir("bridge_roundtrip");
    let archive_a = root.join("studio_a").join("session_v2.udaw");
    let archive_b = root.join("studio_b").join("session_v2_moved.udaw");

    let mut bridge = ShellEngineBridge::new().unwrap();
    let meta = ProjectArchiveMetadata {
        title: "星海协奏曲".to_owned(),
        author: "陈安".to_owned(),
        producer: "南风音乐".to_owned(),
        key_signature: "G Major".to_owned(),
        bpm_summary: "120 BPM".to_owned(),
        copyright: "2026".to_owned(),
        isrc: "CN-C09-26-00001".to_owned(),
        custom_tags: vec!["流行".to_owned(), "交付".to_owned()],
        production_notes: "桥段弦乐渐强 3 dB。".to_owned(),
        archived_at_unix_secs: None,
        extra_fields: BTreeMap::new(),
    };
    let updated = bridge.update_project_archive_metadata(&meta).unwrap();
    assert_eq!(updated.title, "星海协奏曲");

    let save_res = bridge
        .collect_all_and_save_archive(&archive_a, &ArchiveOptions::default())
        .unwrap();
    assert_eq!(save_res.path, archive_a);
    assert_eq!(save_res.manifest.metadata.title, "星海协奏曲");

    fs::create_dir_all(archive_b.parent().unwrap()).unwrap();
    fs::rename(&archive_a, &archive_b).unwrap();

    let mut target_bridge = ShellEngineBridge::new().unwrap();
    let load_res = target_bridge
        .load_project_archive(&archive_b, true)
        .unwrap();
    assert_eq!(load_res.source_format, ArchiveSourceFormat::ArchiveV2);
    assert!(load_res.missing_assets.is_empty());
    assert_eq!(load_res.metadata.title, "星海协奏曲");
    assert_eq!(load_res.metadata.producer, "南风音乐");
    assert_eq!(
        target_bridge
            .project_archive_metadata()
            .unwrap()
            .production_notes,
        "桥段弦乐渐强 3 dB。"
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn project_archive_views_render_dark_light_and_narrow_viewports() {
    for tab in [
        ArchiveDialogTab::ArchiveConfirm,
        ArchiveDialogTab::MetadataEditor,
        ArchiveDialogTab::MissingAssetRelocator,
    ] {
        let mut runtime = AppRuntime::new(
            ArchivePanelHarnessApp::new(ThemeKind::Dark, 1280.0, 800.0, 1.0, tab),
            Vec2::new(1280.0, 800.0),
        );
        let dark_report = runtime.frame(1.0 / 60.0);
        assert!(dark_report.primitives > 0);

        runtime.set_theme(ThemeKind::Light);
        let light_report = runtime.frame(1.0 / 60.0);
        assert!(light_report.primitives > 0);

        let mut narrow = AppRuntime::new(
            ArchivePanelHarnessApp::new(ThemeKind::Light, 960.0, 680.0, 1.5, tab),
            Vec2::new(960.0, 680.0),
        );
        let narrow_report = narrow.frame(1.0 / 60.0);
        assert!(narrow_report.primitives > 0);
    }

    let mut dark_state = ProjectArchiveViewState::default();
    dark_state.confirm.total_logical_bytes = 10_000;
    dark_state.confirm.saved_bytes = 4_000;
    let mut light_state = dark_state.clone();
    light_state.theme = ThemeKind::Light;
    let dark_cmds = build_dedup_savings_bar_commands(&dark_state, 400.0, 20.0);
    let light_cmds = build_dedup_savings_bar_commands(&light_state, 400.0, 20.0);
    assert_eq!(dark_cmds.len(), 4);
    assert_ne!(dark_cmds, light_cmds);
}

#[test]
fn project_archive_views_interactive_dispatch_and_resolution_mapping() {
    let mut runtime = AppRuntime::new(
        ArchivePanelHarnessApp::new(
            ThemeKind::Dark,
            1280.0,
            800.0,
            1.0,
            ArchiveDialogTab::ArchiveConfirm,
        ),
        Vec2::new(1280.0, 800.0),
    );
    let _ = runtime.frame(1.0 / 60.0);

    for key in [
        KEY_CONFIRM_COMPAT_BTN,
        KEY_CONFIRM_SAVE_BTN,
        KEY_TAB_METADATA_BTN,
        KEY_METADATA_SAVE_BTN,
        KEY_TAB_RELOCATOR_BTN,
        KEY_RELOC_SCAN_BTN,
        KEY_RELOC_BATCH_APPLY_BTN,
        KEY_RELOC_PLACEHOLDER_ALL_BTN,
    ] {
        runtime.dispatch(AppEvent::Click {
            node: key,
            pos: Vec2::ZERO,
            count: 1,
        });
        let _ = runtime.frame(1.0 / 60.0);
    }

    let state = runtime.state();
    assert!(!state.confirm.write_legacy_compat);
    assert!(state.archive_save_requested);
    assert!(state.metadata_save_requested);
    assert!(state.scan_requested);
    assert!(state.batch_relocate_requested);
    assert!(state.placeholder_open_requested);
    assert_eq!(state.active_tab, ArchiveDialogTab::MissingAssetRelocator);
    assert_eq!(
        state.missing_rows[0].decision,
        RelocationRowDecision::SilentPlaceholder
    );

    let resolutions = state.to_resolutions_map();
    assert_eq!(
        resolutions.get(&AudioAssetId::new(101)),
        Some(&RelocationResolution::SilentPlaceholder)
    );
}

#[test]
fn project_archive_ui_copy_has_zero_forbidden_jargon() {
    let banned_terms = [
        "ADR",
        "MCP",
        "RPC",
        "SHA-256",
        "SHA256",
        "DSP",
        "Epoch",
        "Wave",
        "Bridge",
        "Issue",
        "PR",
        "DTO",
        "PPQ",
        "Vulkan",
        "FFI",
        "unbound-ui",
        "Revision",
        "TransactionBus",
        "LockFree",
        "JSON",
        "Manifest",
        "Bundle",
    ];
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        for term in banned_terms {
            assert!(
                !entry.contains(term),
                "forbidden engineering term '{term}' found in ui copy '{entry}'"
            );
        }
    }
}
