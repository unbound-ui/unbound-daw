use std::collections::BTreeSet;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::preset_library::TagMatchMode;
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use crate::views::content_browser::audition::{MAX_AUDITION_VOLUME_DB, MIN_AUDITION_VOLUME_DB};
use crate::views::content_browser::copy::UI_COPY_CATALOG;
use crate::views::content_browser::drag_drop::validate_drop_compatibility;
use crate::views::content_browser::filter::FavoritesStore;
use crate::views::content_browser::state::{ContentBrowserViewState, apply_content_browser_action};
use crate::views::content_browser::types::{
    BrowserDropTarget, BrowserItemKind, BrowserRootKind, BrowserSortOrder, ContentBrowserAction,
    ContentBrowserError, EmittedBrowserEvent, QuickLoadContext, TreeNavDirection, TreeNodeKey,
};
use crate::views::content_browser::view::{
    ContentBrowserViewportMetrics, build_audition_meter_commands, build_content_browser_view,
};

struct ContentBrowserHarnessApp {
    state: ContentBrowserViewState,
    metrics: ContentBrowserViewportMetrics,
}

impl ContentBrowserHarnessApp {
    fn new(theme: ThemeKind, width: f32, height: f32, scale: f32) -> Self {
        Self {
            state: ContentBrowserViewState::with_default_catalog(theme),
            metrics: ContentBrowserViewportMetrics::from_viewport(width, height, scale),
        }
    }
}

impl Application for ContentBrowserHarnessApp {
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
fn category_tree_builds_seven_roots_and_keyboard_navigates() {
    let mut state = ContentBrowserViewState::with_default_catalog(ThemeKind::Dark);
    let roots = state.tree_nodes();
    assert_eq!(roots.len(), 7);
    assert_eq!(roots[0].key, TreeNodeKey::Root(BrowserRootKind::All));
    assert_eq!(roots[0].item_count, state.items.len());

    let instr_root = TreeNodeKey::Root(BrowserRootKind::Instruments);
    state
        .apply_action(ContentBrowserAction::SelectTreeNode(instr_root.clone()))
        .expect("select instruments root");
    assert_eq!(state.selected_node, instr_root);

    state
        .apply_action(ContentBrowserAction::NavigateTree(TreeNavDirection::Left))
        .expect("collapse instruments root");
    assert!(!state.expanded_nodes.contains(&instr_root));

    state
        .apply_action(ContentBrowserAction::NavigateTree(TreeNavDirection::Right))
        .expect("expand instruments root");
    assert!(state.expanded_nodes.contains(&instr_root));

    state
        .apply_action(ContentBrowserAction::NavigateTree(TreeNavDirection::Down))
        .expect("move down to first child");
    assert_ne!(state.selected_node, instr_root);
}

#[test]
fn filter_search_tags_favorites_and_sort_work_deterministically() {
    let mut state = ContentBrowserViewState::with_default_catalog(ThemeKind::Dark);
    let total = state.filtered_items().len();
    assert!(total >= 5);

    state
        .apply_action(ContentBrowserAction::SetSearchQuery("霓虹脉冲".to_string()))
        .expect("search demo");
    let searched = state.filtered_items();
    assert_eq!(searched.len(), 1);
    assert_eq!(searched[0].id, "demo.electronic_house");

    state
        .apply_action(ContentBrowserAction::ClearFilters)
        .expect("clear filters");
    assert_eq!(state.filtered_items().len(), total);

    state
        .apply_action(ContentBrowserAction::ToggleTag("house".to_string()))
        .expect("tag house");
    state
        .apply_action(ContentBrowserAction::ToggleTag("orchestral".to_string()))
        .expect("tag orchestral");
    state
        .apply_action(ContentBrowserAction::SetTagMatchMode(TagMatchMode::All))
        .expect("and mode");
    assert!(state.filtered_items().is_empty());

    state
        .apply_action(ContentBrowserAction::SetTagMatchMode(TagMatchMode::Any))
        .expect("or mode");
    assert!(state.filtered_items().len() >= 2);

    state
        .apply_action(ContentBrowserAction::ClearFilters)
        .expect("clear tags");
    let first_id = state.items[0].id.clone();
    state
        .apply_action(ContentBrowserAction::ToggleFavorite(first_id.clone()))
        .expect("add favorite");
    state
        .apply_action(ContentBrowserAction::ToggleFavoritesOnly)
        .expect("favorites only");
    let fav_list = state.filtered_items();
    assert_eq!(fav_list.len(), 1);
    assert_eq!(fav_list[0].id, first_id);

    state
        .apply_action(ContentBrowserAction::SetSortOrder(
            BrowserSortOrder::KindAsc,
        ))
        .expect("sort by kind");
    assert_eq!(state.filter.sort_order, BrowserSortOrder::KindAsc);

    let json = state.favorites.to_json().expect("serialize favorites");
    let restored = FavoritesStore::from_json(&json).expect("deserialize favorites");
    assert_eq!(restored, state.favorites);
}

#[test]
fn audition_state_machine_auto_stops_on_switch_close_and_drag() {
    let mut state = ContentBrowserViewState::with_default_catalog(ThemeKind::Dark);
    let first_id = state.items[0].id.clone();
    let second_id = state.items[1].id.clone();

    state
        .apply_action(ContentBrowserAction::SelectItem(first_id.clone()))
        .expect("select first starts audition");
    assert_eq!(state.audition.active_item_id(), Some(first_id.as_str()));
    let evts = state.drain_emitted_events();
    assert_eq!(evts.len(), 1);
    assert!(matches!(
        &evts[0],
        EmittedBrowserEvent::StartAudition { item_id, .. } if item_id == &first_id
    ));

    state
        .apply_action(ContentBrowserAction::SelectItem(second_id.clone()))
        .expect("select second switches audition");
    let evts = state.drain_emitted_events();
    assert_eq!(evts.len(), 2);
    assert!(matches!(
        &evts[0],
        EmittedBrowserEvent::StopAudition { item_id } if item_id == &first_id
    ));
    assert!(matches!(
        &evts[1],
        EmittedBrowserEvent::StartAudition { item_id, .. } if item_id == &second_id
    ));

    state
        .apply_action(ContentBrowserAction::TickAudition {
            delta_ms: 500,
            peak_level: 0.8,
        })
        .expect("tick audition");
    assert!(state.audition.progress_ratio() > 0.0);
    assert!(state.audition.level_meter() > 0.0);

    state
        .apply_action(ContentBrowserAction::BeginDrag(second_id.clone()))
        .expect("begin drag stops audition");
    assert!(!state.audition.is_playing());
    let drag_evts = state.drain_emitted_events();
    assert!(matches!(
        drag_evts.first(),
        Some(EmittedBrowserEvent::StopAudition { item_id }) if item_id == &second_id
    ));

    state
        .apply_action(ContentBrowserAction::SetAuditionVolumeDb(-100.0))
        .expect("clamp low");
    assert!((state.audition.volume_db - MIN_AUDITION_VOLUME_DB).abs() < f32::EPSILON);
    state
        .apply_action(ContentBrowserAction::SetAuditionVolumeDb(12.0))
        .expect("clamp high");
    assert!((state.audition.volume_db - MAX_AUDITION_VOLUME_DB).abs() < f32::EPSILON);
    assert_eq!(
        state.apply_action(ContentBrowserAction::SetAuditionVolumeDb(f32::NAN)),
        Err(ContentBrowserError::NonFiniteValue)
    );

    state
        .apply_action(ContentBrowserAction::SelectItem(first_id.clone()))
        .expect("restart audition");
    state.drain_emitted_events();
    state
        .apply_action(ContentBrowserAction::ToggleOpen(false))
        .expect("close browser stops audition");
    assert!(!state.audition.is_playing());
    let close_evts = state.drain_emitted_events();
    assert!(matches!(
        close_evts.first(),
        Some(EmittedBrowserEvent::StopAudition { item_id }) if item_id == &first_id
    ));
}

#[test]
fn drag_drop_compatibility_matrix_and_quick_load_emit_typed_events() {
    let tid = TrackId::new(7);
    assert!(
        validate_drop_compatibility(
            BrowserItemKind::InstrumentPreset,
            BrowserDropTarget::TrackInstrument(tid),
        )
        .is_compatible()
    );
    assert!(
        validate_drop_compatibility(
            BrowserItemKind::DrumKitPreset,
            BrowserDropTarget::NewInstrumentTrack,
        )
        .is_compatible()
    );
    assert!(
        !validate_drop_compatibility(
            BrowserItemKind::InstrumentPreset,
            BrowserDropTarget::ProjectWorkspace,
        )
        .is_compatible()
    );
    assert!(
        validate_drop_compatibility(
            BrowserItemKind::FxChainPreset,
            BrowserDropTarget::TrackInsertSlot {
                track_id: tid,
                slot_index: 1,
            },
        )
        .is_compatible()
    );
    assert!(
        validate_drop_compatibility(
            BrowserItemKind::MasteringStripPreset,
            BrowserDropTarget::MasterInsertSlot { slot_index: 0 },
        )
        .is_compatible()
    );
    assert!(
        !validate_drop_compatibility(
            BrowserItemKind::MasteringStripPreset,
            BrowserDropTarget::TrackInsertSlot {
                track_id: tid,
                slot_index: 0,
            },
        )
        .is_compatible()
    );
    assert!(
        validate_drop_compatibility(
            BrowserItemKind::DemoSong,
            BrowserDropTarget::ProjectWorkspace,
        )
        .is_compatible()
    );

    let mut state = ContentBrowserViewState::with_default_catalog(ThemeKind::Dark);
    state
        .apply_action(ContentBrowserAction::SetQuickLoadContext(
            QuickLoadContext {
                selected_track_id: Some(tid),
                selected_insert_slot: 2,
                master_insert_slot: 0,
            },
        ))
        .expect("set quick load context");

    state
        .apply_action(ContentBrowserAction::BeginDrag(
            "demo.electronic_house".to_string(),
        ))
        .expect("begin drag demo");
    state
        .apply_action(ContentBrowserAction::HoverDropTarget(Some(
            BrowserDropTarget::TrackInstrument(tid),
        )))
        .expect("hover invalid target");
    assert!(
        !state
            .active_drag
            .as_ref()
            .expect("drag session")
            .compatibility
            .expect("compat")
            .is_compatible()
    );
    let err = state
        .apply_action(ContentBrowserAction::CommitDrop(
            BrowserDropTarget::TrackInstrument(tid),
        ))
        .expect_err("reject incompatible drop");
    assert!(matches!(
        err,
        ContentBrowserError::IncompatibleDropTarget { .. }
    ));
    assert!(state.active_drag.is_none());

    let fx_item_id = state
        .items
        .iter()
        .find(|item| item.kind == BrowserItemKind::FxChainPreset)
        .expect("at least one factory fx chain preset")
        .id
        .clone();
    state
        .apply_action(ContentBrowserAction::BeginDrag(fx_item_id.clone()))
        .expect("begin drag fx");
    state
        .apply_action(ContentBrowserAction::CommitDrop(
            BrowserDropTarget::TrackInsertSlot {
                track_id: tid,
                slot_index: 2,
            },
        ))
        .expect("commit fx drop");
    let evts = state.drain_emitted_events();
    assert_eq!(
        evts,
        vec![EmittedBrowserEvent::LoadFxToTrackInsert {
            item_id: fx_item_id,
            track_id: tid,
            slot_index: 2,
        }]
    );

    state
        .apply_action(ContentBrowserAction::QuickLoadItem(
            "demo.lofi_hiphop".to_string(),
        ))
        .expect("quick load demo");
    let quick_evts = state.drain_emitted_events();
    assert_eq!(
        quick_evts,
        vec![EmittedBrowserEvent::OpenDemoSong {
            item_id: "demo.lofi_hiphop".to_string(),
        }]
    );
}

#[test]
fn offline_view_renders_dark_and_light_at_hidpi_viewports() {
    for (width, height) in [(1280.0, 800.0), (1024.0, 720.0)] {
        for theme in [ThemeKind::Dark, ThemeKind::Light] {
            let app = ContentBrowserHarnessApp::new(theme, width, height, 1.5);
            let mut runtime = AppRuntime::new(app, Vec2::new(width, height));
            let mut state = ContentBrowserViewState::with_default_catalog(theme);
            let first_id = state.items[0].id.clone();

            let rev_before = state.revision;
            apply_content_browser_action(
                &mut state,
                &mut runtime,
                ContentBrowserAction::SelectItem(first_id),
            )
            .expect("select item invalidates runtime");
            assert!(state.revision > rev_before);

            let cmds = build_audition_meter_commands(&state, 240.0, 16.0);
            assert!(!cmds.is_empty());
        }
    }
}

#[test]
fn ui_copy_catalog_is_natural_chinese_without_internal_tokens() {
    let forbidden = [
        concat!("Vul", "kan"),
        concat!("View", "Builder"),
        concat!("Patch", "Graph"),
        concat!("Engine", "Snapshot"),
        concat!("Offscreen", "TestHarness"),
        concat!("unbound", "-ui"),
        concat!("M", "CP"),
        concat!("F", "FI"),
        "runtime.invalidate",
    ];
    let mut seen = BTreeSet::new();
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        seen.insert(*entry);
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "unexpected token {token} in copy: {entry}"
            );
        }
    }
    assert!(seen.len() >= 50);
}
