use std::collections::BTreeSet;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw::views::content_browser::{
    BrowserDropTarget, BrowserRootKind, ContentBrowserAction, ContentBrowserViewState,
    ContentBrowserViewportMetrics, DemoSongMetadata, EmittedBrowserEvent, QuickLoadContext,
    TreeNodeKey, apply_content_browser_action, build_content_browser_view,
};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::preset_library::{PresetCatalog, TagMatchMode};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

struct BrowserIntegrationApp {
    state: ContentBrowserViewState,
    metrics: ContentBrowserViewportMetrics,
}

impl Application for BrowserIntegrationApp {
    type State = ContentBrowserViewState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<ContentBrowserAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_content_browser_view(state, self.metrics, builder);
    }
}

#[test]
fn m7_content_browser_end_to_end_filter_audition_drag_and_hidpi_render() {
    let catalog = PresetCatalog::with_builtins().expect("builtin preset catalog");
    let presets = catalog.list_all();
    let demo_songs = vec![DemoSongMetadata {
        id: "demo.integration_track".to_string(),
        title: "集成示范曲".to_string(),
        genre: "pop".to_string(),
        bpm: 124,
        duration_sec: 12.0,
        track_count: 8,
        tags: BTreeSet::from(["bright".to_string(), "upbeat".to_string()]),
        description: "用于验证内容浏览器端到端链路的多轨示范曲".to_string(),
    }];

    for (w, h) in [(1280.0_f32, 800.0_f32), (1024.0_f32, 720.0_f32)] {
        for theme in [ThemeKind::Dark, ThemeKind::Light] {
            let mut state = ContentBrowserViewState::from_sources(&presets, &demo_songs, theme);
            let metrics = ContentBrowserViewportMetrics::from_viewport(w, h, 1.5);
            let app = BrowserIntegrationApp {
                state: state.clone(),
                metrics,
            };
            let mut runtime = AppRuntime::new(app, Vec2::new(w, h));

            assert_eq!(state.tree_nodes().len(), 7);
            assert_eq!(state.items.len(), presets.len() + 1);

            let track_id = TrackId::new(3);
            apply_content_browser_action(
                &mut state,
                &mut runtime,
                ContentBrowserAction::SetQuickLoadContext(QuickLoadContext {
                    selected_track_id: Some(track_id),
                    selected_insert_slot: 1,
                    master_insert_slot: 0,
                }),
            )
            .expect("set quick load context");

            apply_content_browser_action(
                &mut state,
                &mut runtime,
                ContentBrowserAction::SelectTreeNode(TreeNodeKey::Root(BrowserRootKind::DemoSongs)),
            )
            .expect("select demo songs root");
            assert_eq!(state.filtered_items().len(), 1);

            apply_content_browser_action(
                &mut state,
                &mut runtime,
                ContentBrowserAction::SelectItem("demo.integration_track".to_string()),
            )
            .expect("click to audition demo song");
            assert!(state.audition.is_playing());

            apply_content_browser_action(
                &mut state,
                &mut runtime,
                ContentBrowserAction::BeginDrag("demo.integration_track".to_string()),
            )
            .expect("begin drag stops audition");
            assert!(!state.audition.is_playing());

            apply_content_browser_action(
                &mut state,
                &mut runtime,
                ContentBrowserAction::CommitDrop(BrowserDropTarget::ProjectWorkspace),
            )
            .expect("commit drop demo song");
            let events = state.drain_emitted_events();
            assert!(events.iter().any(|evt| matches!(
                evt,
                EmittedBrowserEvent::OpenDemoSong { item_id } if item_id == "demo.integration_track"
            )));

            apply_content_browser_action(
                &mut state,
                &mut runtime,
                ContentBrowserAction::ClearFilters,
            )
            .expect("clear filters");
            apply_content_browser_action(
                &mut state,
                &mut runtime,
                ContentBrowserAction::SetTagMatchMode(TagMatchMode::Any),
            )
            .expect("switch tag match mode");
        }
    }
}

#[test]
fn m7_wave3_factory_catalog_fx_categorization_and_five_demo_songs_quick_load() {
    use unbound_daw::app::DawApp;
    use unbound_daw::config::LaunchConfig;
    use unbound_daw::views::content_browser::BrowserItemKind;

    let catalog = PresetCatalog::with_factory_m7().expect("factory m7 catalog");
    let all = catalog.list_all();
    assert!(
        all.len() >= 155,
        "expected >= 155 factory M7 presets, got {}",
        all.len()
    );

    let browser = ContentBrowserViewState::with_default_catalog(ThemeKind::Dark);
    let fx_count = browser
        .items
        .iter()
        .filter(|i| i.kind == BrowserItemKind::FxChainPreset)
        .count();
    let mastering_count = browser
        .items
        .iter()
        .filter(|i| i.kind == BrowserItemKind::MasteringStripPreset)
        .count();
    assert!(
        fx_count >= 30 && fx_count + mastering_count >= 40,
        "expected >= 30 FxChainPreset and >= 40 combined FX/Mastering presets, got fx={fx_count}, mastering={mastering_count}"
    );

    let app = DawApp::new(LaunchConfig::default()).expect("daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1440.0, 900.0));
    let _ = runtime.frame(0.0);

    let demo_ids = [
        "demo.electronic_house",
        "demo.lofi_hiphop",
        "demo.synthwave",
        "demo.cinematic_ambient",
        "demo.funk_pop",
    ];
    for demo_id in demo_ids {
        let (app, state) = runtime.application_and_state_mut();
        let dirty = app.apply_content_browser_action(
            state,
            ContentBrowserAction::QuickLoadItem(demo_id.to_string()),
        );
        assert!(dirty.contains(DirtyFlags::PAINT));
        assert!(
            state.snapshot.transport == unbound_daw::bridge::TransportState::Playing,
            "demo song {demo_id} should autoplay after 1-click load"
        );
        assert!(
            !app.active_project().tracks.is_empty(),
            "demo song {demo_id} should populate project tracks"
        );
    }
}

#[test]
fn m7_wave3_content_browser_offscreen_render_dark_and_light() {
    use std::path::PathBuf;
    use unbound_app::testing::OffscreenTestHarness;
    use unbound_ui::math::Rect;

    let out_dir = std::env::var_os("UNBOUND_DAW_M7_VISUAL_DIR").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        std::fs::create_dir_all(dir).expect("create visual dir");
    }

    for (theme, tag) in [(ThemeKind::Dark, "dark"), (ThemeKind::Light, "light")] {
        let mut state = ContentBrowserViewState::with_default_catalog(theme);
        let _ = state.apply_action(ContentBrowserAction::SelectItem(
            "demo.electronic_house".to_string(),
        ));
        let metrics = ContentBrowserViewportMetrics::from_viewport(1280.0, 800.0, 1.0);
        let app = BrowserIntegrationApp { state, metrics };
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 800) else {
            return;
        };
        harness.runtime_mut().set_theme(theme);
        let img = harness.render_frame(0.0).expect("render frame");
        assert!(!img.region_is_uniform(Rect::new(0.0, 0.0, 1280.0, 800.0)));
        if let Some(dir) = &out_dir {
            img.save_png(dir.join(format!("m7_content_browser_{tag}.png")))
                .expect("save snapshot png");
        }
    }
}
