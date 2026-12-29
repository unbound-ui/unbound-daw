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
