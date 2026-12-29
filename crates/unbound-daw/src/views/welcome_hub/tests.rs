use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw_dsp::DspNodeRegistry;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

use crate::views::welcome_hub::copy::{
    UI_COPY_CATALOG, abbreviate_project_path, format_bpm_and_signature, format_relative_timestamp,
};
use crate::views::welcome_hub::demo_projects::{
    DemoSongId, build_demo_song_project, demo_song_catalog,
};
use crate::views::welcome_hub::hub_view::{
    build_demo_waveform_preview_commands, build_hero_accent_banner_commands,
    build_template_accent_bar_commands, build_welcome_hub_view,
};
use crate::views::welcome_hub::recent_store::{MAX_RECENT_PROJECTS, RecentProjectStore};
use crate::views::welcome_hub::state::{WelcomeHubState, apply_welcome_hub_action};
use crate::views::welcome_hub::templates::{
    ProjectTemplateId, TemplateCategory, build_template_project, filter_templates, template_catalog,
};
use crate::views::welcome_hub::types::{
    KEY_WELCOME_CONTENT_SCROLL, KEY_WELCOME_NAV_RAIL, KEY_WELCOME_ROOT, WelcomeHubAction,
    WelcomeHubError, WelcomeHubEvent, WelcomeHubTab, WelcomeHubViewportMetrics,
};

static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

fn unique_test_dir(tag: &str) -> PathBuf {
    let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "unbound_daw_welcome_hub_{tag}_{}_{seq}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

struct WelcomeHubHarnessApp {
    state: WelcomeHubState,
    metrics: WelcomeHubViewportMetrics,
}

impl WelcomeHubHarnessApp {
    fn new(state: WelcomeHubState, width: f32, height: f32, scale: f32) -> Self {
        Self {
            state,
            metrics: WelcomeHubViewportMetrics::from_viewport(width, height, scale),
        }
    }
}

impl Application for WelcomeHubHarnessApp {
    type State = WelcomeHubState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<WelcomeHubAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_welcome_hub_view(state, self.metrics, builder);
    }
}

#[test]
fn recent_store_pin_dedup_cap_atomic_roundtrip_and_corruption_recovery() {
    let dir = unique_test_dir("recent_store");
    let store_path = dir.join("recent_projects.json");

    let mut store = RecentProjectStore::new();
    for idx in 0..15usize {
        let project_path = dir.join(format!("song_{idx:02}.udaw"));
        fs::write(&project_path, "{}").expect("write dummy project");
        store
            .record_open(
                project_path,
                format!("灵感工程 {idx:02}"),
                1_767_000_000 + (idx as u64) * 60,
                120_000 + (idx as u32) * 1_000,
                4,
                4,
                idx % 6 + 1,
            )
            .expect("record open");
    }

    assert_eq!(store.len(), MAX_RECENT_PROJECTS);
    assert_eq!(store.entries()[0].name, "灵感工程 14");

    let oldest_kept = store.entries()[MAX_RECENT_PROJECTS - 1].path.clone();
    assert!(store.toggle_pin(&oldest_kept));
    assert!(store.entries()[0].pinned);
    assert_eq!(store.entries()[0].path, oldest_kept);

    store
        .record_open(
            oldest_kept.clone(),
            "置顶工程更新版",
            1_767_005_000,
            128_000,
            4,
            4,
            8,
        )
        .expect("dedup pinned");
    assert_eq!(store.len(), MAX_RECENT_PROJECTS);
    assert_eq!(store.entries()[0].name, "置顶工程更新版");
    assert!(store.entries()[0].pinned);

    let extra_path = dir.join("extra_latest.udaw");
    fs::write(&extra_path, "{}").expect("write extra project");
    store
        .record_open(
            extra_path.clone(),
            "最新工程",
            1_767_009_000,
            118_000,
            4,
            4,
            5,
        )
        .expect("record extra");
    assert_eq!(store.len(), MAX_RECENT_PROJECTS);
    assert_eq!(store.entries()[0].path, oldest_kept);
    assert_eq!(store.entries()[1].path, extra_path);

    store.save_to_path(&store_path).expect("atomic save");
    let loaded = RecentProjectStore::load_or_recover(&store_path);
    assert!(!loaded.recovered_from_corruption);
    assert_eq!(loaded.store.len(), MAX_RECENT_PROJECTS);
    assert_eq!(loaded.store.entries()[0].path, oldest_kept);
    assert!(loaded.store.entries()[0].pinned);

    fs::remove_file(&extra_path).expect("remove extra file");
    let mut loaded_after_delete = RecentProjectStore::load_or_recover(&store_path).store;
    assert_eq!(loaded_after_delete.missing_count(), 1);
    assert_eq!(loaded_after_delete.prune_missing(), 1);
    assert_eq!(loaded_after_delete.missing_count(), 0);

    fs::write(&store_path, "{broken json!!!").expect("corrupt json");
    let recovered = RecentProjectStore::load_or_recover(&store_path);
    assert!(recovered.recovered_from_corruption);
    assert!(recovered.warning.is_some());
    assert!(recovered.store.is_empty());

    fs::write(&store_path, "{\"schema_version\": 99, \"entries\": []}")
        .expect("write unsupported version");
    let recovered_ver = RecentProjectStore::load_or_recover(&store_path);
    assert!(recovered_ver.recovered_from_corruption);
    assert!(recovered_ver.store.is_empty());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn all_six_templates_build_valid_deterministic_projects_and_filter_correctly() {
    let catalog = template_catalog();
    assert_eq!(catalog.len(), 6);
    let registry = DspNodeRegistry::new();

    for desc in catalog {
        let project_a = build_template_project(desc.id).expect("build template project A");
        let project_b = build_template_project(desc.id).expect("build template project B");
        assert_eq!(project_a, project_b);
        assert_eq!(project_a.tracks.len(), desc.tracks.len());
        assert!(!project_a.tracks.is_empty());
        assert_eq!(project_a.timebase.bpm_milli().get(), desc.bpm_milli);
        assert_eq!(
            project_a.timebase.time_signature().numerator(),
            desc.time_sig_numerator
        );
        project_a
            .validate(&registry)
            .expect("validate template project");
    }

    assert_eq!(filter_templates(None, "").len(), 6);
    assert_eq!(
        filter_templates(Some(TemplateCategory::Electronic), "").len(),
        1
    );
    assert_eq!(filter_templates(Some(TemplateCategory::Chill), "").len(), 2);
    assert_eq!(filter_templates(None, "管弦").len(), 1);
    assert_eq!(filter_templates(None, "不存在的风格词").len(), 0);
}

#[test]
fn both_demo_songs_build_valid_playable_projects_with_notes() {
    let demos = demo_song_catalog();
    assert_eq!(demos.len(), 2);
    let registry = DspNodeRegistry::new();

    for desc in demos {
        let project_a = build_demo_song_project(desc.id).expect("build demo project A");
        let project_b = build_demo_song_project(desc.id).expect("build demo project B");
        assert_eq!(project_a, project_b);
        assert_eq!(project_a.tracks.len(), desc.track_count);
        assert!(project_a.loop_enabled);
        assert!(project_a.loop_region.is_some());
        project_a
            .validate(&registry)
            .expect("validate demo project");

        let total_notes: usize = project_a
            .tracks
            .values()
            .flat_map(|track| track.clips.values())
            .map(|clip| clip.notes.len())
            .sum();
        assert!(
            total_notes >= 40,
            "demo song {} should have rich playable notes, got {}",
            desc.title,
            total_notes
        );
        for track in project_a.tracks.values() {
            assert!(!track.clips.is_empty());
            assert!(track.clips.values().any(|clip| !clip.notes.is_empty()));
        }
    }
}

#[test]
fn state_machine_emits_decoupled_actions_and_guards_missing_recent_paths() {
    let mut store = RecentProjectStore::new();
    let valid_path = PathBuf::from("/studio/projects/night_session.udaw");
    let missing_path = PathBuf::from("/studio/projects/deleted_session.udaw");
    store
        .record_open(
            valid_path.clone(),
            "夜航编曲",
            1_767_000_000,
            124_000,
            4,
            4,
            4,
        )
        .expect("record valid");
    store
        .record_open(
            missing_path.clone(),
            "已删除工程",
            1_766_999_000,
            110_000,
            4,
            4,
            3,
        )
        .expect("record missing");
    assert!(store.mark_missing(&missing_path, true));

    let mut state = WelcomeHubState::new(ThemeKind::Dark, store, 1_767_000_600);
    assert!(state.show_on_startup());

    state
        .apply_action(WelcomeHubAction::CreateBlankProject)
        .expect("blank");
    state
        .apply_action(WelcomeHubAction::CreateFromTemplate(
            ProjectTemplateId::PopFullArrangement,
        ))
        .expect("template");
    state
        .apply_action(WelcomeHubAction::OpenRecentProject(valid_path.clone()))
        .expect("open valid recent");
    state
        .apply_action(WelcomeHubAction::OpenDemoSong {
            id: DemoSongId::NeonNightDrive,
            autoplay: true,
        })
        .expect("open demo autoplay");
    state
        .apply_action(WelcomeHubAction::OpenLocalFileDialog)
        .expect("open dialog");
    state
        .apply_action(WelcomeHubAction::ToggleShowOnStartup)
        .expect("toggle startup");
    assert!(!state.show_on_startup());
    state
        .apply_action(WelcomeHubAction::DismissWelcomeHub)
        .expect("dismiss");
    assert!(!state.visible);

    let events = state.drain_events();
    assert_eq!(
        events,
        vec![
            WelcomeHubEvent::CreateBlankProject,
            WelcomeHubEvent::CreateFromTemplate(ProjectTemplateId::PopFullArrangement),
            WelcomeHubEvent::OpenRecentProject(valid_path),
            WelcomeHubEvent::OpenDemoSong {
                id: DemoSongId::NeonNightDrive,
                autoplay: true,
            },
            WelcomeHubEvent::OpenFileDialog,
            WelcomeHubEvent::StartupPreferenceChanged {
                show_on_startup: false,
            },
            WelcomeHubEvent::Dismiss {
                show_on_startup: false,
            },
        ]
    );

    let err = state.apply_action(WelcomeHubAction::OpenRecentProject(missing_path));
    assert!(matches!(err, Err(WelcomeHubError::MissingRecentPath(_))));
}

#[test]
fn formatting_and_path_abbreviation_preserve_filename_and_natural_chinese() {
    assert_eq!(format_bpm_and_signature(128_000, 4, 4), "128 BPM · 4/4 拍");
    assert_eq!(format_bpm_and_signature(92_500, 3, 4), "92.5 BPM · 3/4 拍");
    assert_eq!(format_relative_timestamp(1000, 1020), "刚刚打开");
    assert_eq!(format_relative_timestamp(1000, 1600), "10 分钟前");
    assert_eq!(format_relative_timestamp(1000, 8200), "2 小时前");

    let long_path =
        Path::new("/Users/composer/Music/UnboundProjects/2026/AlbumMaster/midnight_pulse.udaw");
    let abbr = abbreviate_project_path(long_path, 36);
    assert!(abbr.ends_with("midnight_pulse.udaw"));
    assert!(abbr.contains("..."));
    assert!(abbr.chars().count() <= 40);
}

#[test]
fn ui_copy_catalog_is_pure_natural_chinese_without_internal_tokens() {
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
        concat!("Con", "solidator"),
        concat!("Lava", "pipe"),
        concat!("Win", "VDD"),
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("P", "R"),
        concat!("F", "FI"),
        concat!("M", "CP"),
        concat!("P", "PQ"),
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

fn build_rich_sample_state(tab: WelcomeHubTab, theme: ThemeKind) -> WelcomeHubState {
    let mut store = RecentProjectStore::new();
    let samples = [
        (
            "/studio/albums/2026/neon_skyline.udaw",
            "霓虹天际线 · 混音终版",
            1_767_000_000_u64,
            126_000_u32,
            4_u8,
            4_u8,
            12_usize,
            true,
            false,
        ),
        (
            "/studio/drafts/midnight_lofi_sketch.udaw",
            "午夜雨声节拍草稿",
            1_766_996_400_u64,
            84_000_u32,
            4_u8,
            4_u8,
            6_usize,
            false,
            false,
        ),
        (
            "/studio/scoring/autumn_strings_theme.udaw",
            "秋日弦乐配乐主题",
            1_766_913_600_u64,
            72_000_u32,
            3_u8,
            4_u8,
            9_usize,
            false,
            false,
        ),
        (
            "/Volumes/ExternalDrive/old_live_set.udaw",
            "外置盘现场演出工程",
            1_766_700_000_u64,
            120_000_u32,
            4_u8,
            4_u8,
            16_usize,
            false,
            true,
        ),
    ];
    for (path, name, ts, bpm, num, den, tracks, pinned, missing) in samples {
        let p = PathBuf::from(path);
        store
            .record_open(p.clone(), name, ts, bpm, num, den, tracks)
            .expect("seed recent");
        if pinned {
            store.toggle_pin(&p);
        }
        if missing {
            store.mark_missing(&p, true);
        }
    }

    let mut state = WelcomeHubState::new(theme, store, 1_767_001_200);
    state.active_tab = tab;
    state
}

#[test]
fn multi_viewport_layout_and_offscreen_render_without_overflow() {
    let viewports = [
        (1024.0_f32, 720.0_f32, 1.5_f32),
        (1280.0_f32, 800.0_f32, 1.5_f32),
        (1920.0_f32, 1080.0_f32, 1.0_f32),
    ];

    for theme in [ThemeKind::Dark, ThemeKind::Light] {
        for (width, height, scale) in viewports {
            let metrics = WelcomeHubViewportMetrics::from_viewport(width, height, scale);
            assert!(metrics.nav_rail_width_px + metrics.content_width_px <= width);

            let banner_cmds = build_hero_accent_banner_commands(
                theme,
                metrics.hero_banner_size.x,
                metrics.hero_banner_size.y,
            );
            assert!(!banner_cmds.is_empty());

            let accent_cmds = build_template_accent_bar_commands(
                [56, 189, 248],
                4,
                metrics.template_accent_size.x,
                metrics.template_accent_size.y,
            );
            assert_eq!(accent_cmds.len(), 4);

            let wave_cmds = build_demo_waveform_preview_commands(
                &demo_song_catalog()[0],
                theme,
                metrics.demo_waveform_size.x,
                metrics.demo_waveform_size.y,
            );
            assert!(!wave_cmds.is_empty());

            for tab in WelcomeHubTab::ALL {
                let mut state = build_rich_sample_state(tab, theme);
                if tab == WelcomeHubTab::Templates {
                    state.active_category = Some(TemplateCategory::Chill);
                }
                let app = WelcomeHubHarnessApp::new(state.clone(), width, height, scale);
                let mut runtime = AppRuntime::new(app, Vec2::new(width, height));
                runtime.set_theme(theme);
                let _ = runtime.frame(0.0);

                let root_rect = runtime
                    .widget_rect(KEY_WELCOME_ROOT)
                    .expect("welcome root mounted");
                let nav_rect = runtime
                    .widget_rect(KEY_WELCOME_NAV_RAIL)
                    .expect("nav rail mounted");
                let scroll_rect = runtime
                    .widget_rect(KEY_WELCOME_CONTENT_SCROLL)
                    .expect("scroll mounted");

                assert!(root_rect.size.x <= width + 1.0);
                assert!(root_rect.size.y <= height + 1.0);
                assert!(nav_rect.origin.x >= -0.5);
                assert!(nav_rect.origin.x + nav_rect.size.x <= width + 1.0);
                assert!(scroll_rect.origin.x >= nav_rect.origin.x + nav_rect.size.x - 1.0);
                assert!(scroll_rect.origin.x + scroll_rect.size.x <= width + 1.0);
                assert!(scroll_rect.origin.y + scroll_rect.size.y <= height + 1.0);

                let rev_before = state.revision;
                assert!(
                    apply_welcome_hub_action(
                        &mut state,
                        &mut runtime,
                        WelcomeHubAction::CreateBlankProject,
                    )
                    .expect("apply blank action")
                );
                assert!(state.revision > rev_before);
            }
        }
    }

    let out_dir = std::env::var_os("WELCOME_HUB_VISUAL_OUT_DIR").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        fs::create_dir_all(dir).expect("create visual output dir");
    }

    let capture_cases = [
        ("recent-projects", WelcomeHubTab::RecentProjects, None),
        (
            "templates-filtered",
            WelcomeHubTab::Templates,
            Some(TemplateCategory::Chill),
        ),
        ("demo-songs", WelcomeHubTab::DemoSongs, None),
        ("quick-start", WelcomeHubTab::QuickStart, None),
    ];

    for (slug, tab, cat_filter) in capture_cases {
        for (theme, theme_slug) in [(ThemeKind::Dark, "dark"), (ThemeKind::Light, "light")] {
            let mut state = build_rich_sample_state(tab, theme);
            state.active_category = cat_filter;
            let app = WelcomeHubHarnessApp::new(state, 1280.0, 800.0, 1.5);
            let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 800) else {
                continue;
            };
            harness.runtime_mut().set_theme(theme);
            let img = harness.render_frame(0.0).expect("render offscreen frame");
            let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
            assert!(!img.region_is_uniform(full_rect));

            if let Some(dir) = &out_dir {
                let png_path = dir.join(format!("welcome-hub-{slug}-{theme_slug}.png"));
                img.save_png(&png_path).expect("save welcome hub png");
            }
        }
    }
}
