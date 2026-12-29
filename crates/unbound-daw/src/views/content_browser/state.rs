use std::collections::BTreeSet;

use unbound_app::prelude::{AppRuntime, Application};
use unbound_daw_core::preset_library::{PresetCatalog, PresetSummary};
use unbound_ui::theme::ThemeKind;

use crate::views::content_browser::audition::{AuditionController, DEFAULT_AUDITION_DURATION_MS};
use crate::views::content_browser::copy::{
    COPY_STATUS_AUDITION_STARTED, COPY_STATUS_AUDITION_STOPPED, COPY_STATUS_DRAG_CANCELLED,
    COPY_STATUS_DRAG_COMMITTED, COPY_STATUS_DRAG_REJECTED, COPY_STATUS_DRAG_STARTED,
    COPY_STATUS_FAVORITE_ADDED, COPY_STATUS_FAVORITE_REMOVED, COPY_STATUS_FILTER_CLEARED,
    COPY_STATUS_FILTER_UPDATED, COPY_STATUS_QUICK_LOADED, COPY_STATUS_READY,
};
use crate::views::content_browser::drag_drop::{
    ActiveDragSession, resolve_drop_action, resolve_quick_load_action,
};
use crate::views::content_browser::filter::{
    BrowserFilterState, FavoritesStore, available_tags, filter_and_sort_items,
};
use crate::views::content_browser::tree::{
    BrowserTreeNode, VisibleTreeRow, build_category_tree, flatten_visible_tree, navigate_tree,
};
use crate::views::content_browser::types::{
    BrowserItem, BrowserItemKind, BrowserItemSource, BrowserRootKind, ContentBrowserAction,
    ContentBrowserError, DemoSongMetadata, EmittedBrowserEvent, QuickLoadContext, TreeNodeKey,
};

#[derive(Debug, Clone, PartialEq)]
pub struct ContentBrowserViewState {
    pub open: bool,
    pub items: Vec<BrowserItem>,
    pub selected_node: TreeNodeKey,
    pub expanded_nodes: BTreeSet<TreeNodeKey>,
    pub selected_item_id: Option<String>,
    pub filter: BrowserFilterState,
    pub favorites: FavoritesStore,
    pub audition: AuditionController,
    pub active_drag: Option<ActiveDragSession>,
    pub quick_load_context: QuickLoadContext,
    pub emitted_events: Vec<EmittedBrowserEvent>,
    pub theme: ThemeKind,
    pub status_message: String,
    pub revision: u64,
}

impl Default for ContentBrowserViewState {
    fn default() -> Self {
        Self::with_default_catalog(ThemeKind::Dark)
    }
}

impl ContentBrowserViewState {
    pub fn with_default_catalog(theme: ThemeKind) -> Self {
        let catalog = PresetCatalog::with_builtins().unwrap_or_else(|_| PresetCatalog::new());
        let presets = catalog.list_all();
        let demos = default_factory_demo_songs();
        let mut state = Self::from_sources(&presets, &demos, theme);
        for extra in default_factory_fx_items() {
            if !state.items.iter().any(|existing| existing.id == extra.id) {
                state.items.push(extra);
            }
        }
        state.ensure_valid_selection();
        state
    }

    pub fn from_sources(
        presets: &[PresetSummary],
        demo_songs: &[DemoSongMetadata],
        theme: ThemeKind,
    ) -> Self {
        let mut items = Vec::with_capacity(presets.len() + demo_songs.len());
        for summary in presets {
            items.push(BrowserItem::from_preset_summary(summary));
        }
        for song in demo_songs {
            items.push(BrowserItem::from_demo_song(song));
        }

        let mut expanded_nodes = BTreeSet::new();
        for root in [
            BrowserRootKind::Instruments,
            BrowserRootKind::Drums,
            BrowserRootKind::FxChains,
            BrowserRootKind::Mastering,
            BrowserRootKind::DemoSongs,
        ] {
            expanded_nodes.insert(TreeNodeKey::Root(root));
        }

        let selected_item_id = items.first().map(|item| item.id.clone());
        Self {
            open: true,
            items,
            selected_node: TreeNodeKey::Root(BrowserRootKind::All),
            expanded_nodes,
            selected_item_id,
            filter: BrowserFilterState::default(),
            favorites: FavoritesStore::new(),
            audition: AuditionController::default(),
            active_drag: None,
            quick_load_context: QuickLoadContext::default(),
            emitted_events: Vec::new(),
            theme,
            status_message: COPY_STATUS_READY.to_string(),
            revision: 0,
        }
    }

    pub fn tree_nodes(&self) -> Vec<BrowserTreeNode> {
        build_category_tree(&self.items, &self.favorites.ids)
    }

    pub fn visible_tree_rows(&self) -> Vec<VisibleTreeRow> {
        let roots = self.tree_nodes();
        flatten_visible_tree(&roots, &self.expanded_nodes)
    }

    pub fn filtered_items(&self) -> Vec<&BrowserItem> {
        filter_and_sort_items(&self.items, &self.selected_node, &self.filter, &self.favorites)
    }

    pub fn available_tags(&self) -> Vec<String> {
        available_tags(&self.items)
    }

    pub fn find_item(&self, item_id: &str) -> Option<&BrowserItem> {
        self.items.iter().find(|item| item.id == item_id)
    }

    pub fn selected_item(&self) -> Option<&BrowserItem> {
        let id = self.selected_item_id.as_deref()?;
        self.find_item(id)
    }

    pub fn drain_emitted_events(&mut self) -> Vec<EmittedBrowserEvent> {
        std::mem::take(&mut self.emitted_events)
    }

    pub fn apply_action(
        &mut self,
        action: ContentBrowserAction,
    ) -> Result<bool, ContentBrowserError> {
        let changed = match action {
            ContentBrowserAction::ToggleOpen(open) => {
                let mut mutated = self.open != open;
                self.open = open;
                if !open {
                    if let Some(evt) = self.audition.stop() {
                        self.emitted_events.push(evt);
                        self.status_message = COPY_STATUS_AUDITION_STOPPED.to_string();
                        mutated = true;
                    }
                    if self.active_drag.take().is_some() {
                        mutated = true;
                    }
                }
                mutated
            }
            ContentBrowserAction::SelectTreeNode(node) => {
                let mutated = self.selected_node != node;
                self.selected_node = node;
                self.ensure_valid_selection();
                if mutated {
                    self.status_message = COPY_STATUS_FILTER_UPDATED.to_string();
                }
                mutated
            }
            ContentBrowserAction::ToggleTreeNodeExpand(node) => {
                if self.expanded_nodes.contains(&node) {
                    self.expanded_nodes.remove(&node);
                } else {
                    self.expanded_nodes.insert(node);
                }
                true
            }
            ContentBrowserAction::NavigateTree(direction) => {
                let rows = self.visible_tree_rows();
                let before_expanded = self.expanded_nodes.clone();
                let next = navigate_tree(
                    &rows,
                    &self.selected_node,
                    &mut self.expanded_nodes,
                    direction,
                );
                let mut mutated = self.expanded_nodes != before_expanded;
                if let Some(next_key) = next
                    && next_key != self.selected_node
                {
                    self.selected_node = next_key;
                    self.ensure_valid_selection();
                    mutated = true;
                }
                mutated
            }
            ContentBrowserAction::SelectItem(item_id) => {
                let duration_ms = self
                    .find_item(&item_id)
                    .ok_or_else(|| ContentBrowserError::ItemNotFound(item_id.clone()))?
                    .duration_sec
                    .map_or(DEFAULT_AUDITION_DURATION_MS, |s| {
                        (s.clamp(0.5, 30.0) * 1000.0) as u32
                    });
                let switched = self.selected_item_id.as_deref() != Some(item_id.as_str());
                self.selected_item_id = Some(item_id.clone());
                if self.audition.auto_audition {
                    let evts = self.audition.start(item_id, duration_ms, None)?;
                    self.emitted_events.extend(evts);
                    self.status_message = COPY_STATUS_AUDITION_STARTED.to_string();
                    true
                } else if switched {
                    if let Some(stop_evt) = self.audition.stop() {
                        self.emitted_events.push(stop_evt);
                    }
                    true
                } else {
                    false
                }
            }
            ContentBrowserAction::SetSearchQuery(query) => {
                let mutated = self.filter.search_query != query;
                self.filter.search_query = query;
                self.ensure_valid_selection();
                if mutated {
                    self.status_message = COPY_STATUS_FILTER_UPDATED.to_string();
                }
                mutated
            }
            ContentBrowserAction::ToggleTag(tag) => {
                let normalized = tag.trim().to_ascii_lowercase();
                if normalized.is_empty() {
                    false
                } else {
                    if self.filter.selected_tags.contains(&normalized) {
                        self.filter.selected_tags.remove(&normalized);
                    } else {
                        self.filter.selected_tags.insert(normalized);
                    }
                    self.ensure_valid_selection();
                    self.status_message = COPY_STATUS_FILTER_UPDATED.to_string();
                    true
                }
            }
            ContentBrowserAction::SetTagMatchMode(mode) => {
                let mutated = self.filter.tag_match_mode != mode;
                self.filter.tag_match_mode = mode;
                self.ensure_valid_selection();
                if mutated {
                    self.status_message = COPY_STATUS_FILTER_UPDATED.to_string();
                }
                mutated
            }
            ContentBrowserAction::ToggleFavoritesOnly => {
                self.filter.favorites_only = !self.filter.favorites_only;
                self.ensure_valid_selection();
                self.status_message = COPY_STATUS_FILTER_UPDATED.to_string();
                true
            }
            ContentBrowserAction::ClearFilters => {
                let cleared_filter = self.filter.clear();
                let reset_root = self.selected_node != TreeNodeKey::Root(BrowserRootKind::All);
                self.selected_node = TreeNodeKey::Root(BrowserRootKind::All);
                self.ensure_valid_selection();
                if cleared_filter || reset_root {
                    self.status_message = COPY_STATUS_FILTER_CLEARED.to_string();
                    true
                } else {
                    false
                }
            }
            ContentBrowserAction::SetSortOrder(order) => {
                let mutated = self.filter.sort_order != order;
                self.filter.sort_order = order;
                mutated
            }
            ContentBrowserAction::ToggleFavorite(item_id) => {
                if self.find_item(&item_id).is_none() {
                    return Err(ContentBrowserError::ItemNotFound(item_id));
                }
                let added = self.favorites.toggle(&item_id);
                self.ensure_valid_selection();
                self.status_message = if added {
                    COPY_STATUS_FAVORITE_ADDED.to_string()
                } else {
                    COPY_STATUS_FAVORITE_REMOVED.to_string()
                };
                true
            }
            ContentBrowserAction::StartAudition {
                item_id,
                audition_volume_db,
            } => {
                let duration_ms = self
                    .find_item(&item_id)
                    .ok_or_else(|| ContentBrowserError::ItemNotFound(item_id.clone()))?
                    .duration_sec
                    .map_or(DEFAULT_AUDITION_DURATION_MS, |s| {
                        (s.clamp(0.5, 30.0) * 1000.0) as u32
                    });
                self.selected_item_id = Some(item_id.clone());
                let evts = self
                    .audition
                    .start(item_id, duration_ms, Some(audition_volume_db))?;
                self.emitted_events.extend(evts);
                self.status_message = COPY_STATUS_AUDITION_STARTED.to_string();
                true
            }
            ContentBrowserAction::StopAudition => {
                if let Some(evt) = self.audition.stop() {
                    self.emitted_events.push(evt);
                    self.status_message = COPY_STATUS_AUDITION_STOPPED.to_string();
                    true
                } else {
                    false
                }
            }
            ContentBrowserAction::SetAutoAudition(enabled) => {
                let mutated = self.audition.auto_audition != enabled;
                self.audition.auto_audition = enabled;
                mutated
            }
            ContentBrowserAction::SetAuditionVolumeDb(volume_db) => {
                self.audition.set_volume_db(volume_db)?
            }
            ContentBrowserAction::TickAudition {
                delta_ms,
                peak_level,
            } => {
                let was_playing = self.audition.is_playing();
                if let Some(stop_evt) = self.audition.tick(delta_ms, peak_level)? {
                    self.emitted_events.push(stop_evt);
                    self.status_message = COPY_STATUS_AUDITION_STOPPED.to_string();
                    true
                } else {
                    was_playing
                }
            }
            ContentBrowserAction::BeginDrag(item_id) => {
                let item = self
                    .find_item(&item_id)
                    .ok_or_else(|| ContentBrowserError::ItemNotFound(item_id.clone()))?
                    .clone();
                if let Some(stop_evt) = self.audition.stop() {
                    self.emitted_events.push(stop_evt);
                }
                self.selected_item_id = Some(item.id.clone());
                self.active_drag = Some(ActiveDragSession::from_item(&item));
                self.status_message = COPY_STATUS_DRAG_STARTED.to_string();
                true
            }
            ContentBrowserAction::HoverDropTarget(target) => {
                let session = self
                    .active_drag
                    .as_mut()
                    .ok_or(ContentBrowserError::NoActiveDrag)?;
                let changed = session.hovered_target != target;
                session.hover(target);
                changed
            }
            ContentBrowserAction::CommitDrop(target) => {
                let session = self
                    .active_drag
                    .take()
                    .ok_or(ContentBrowserError::NoActiveDrag)?;
                match resolve_drop_action(&session.payload.item_id, session.payload.kind, target) {
                    Ok(evt) => {
                        self.emitted_events.push(evt);
                        self.status_message = COPY_STATUS_DRAG_COMMITTED.to_string();
                        true
                    }
                    Err(err) => {
                        self.status_message = COPY_STATUS_DRAG_REJECTED.to_string();
                        return Err(err);
                    }
                }
            }
            ContentBrowserAction::CancelDrag => {
                if self.active_drag.take().is_some() {
                    self.status_message = COPY_STATUS_DRAG_CANCELLED.to_string();
                    true
                } else {
                    false
                }
            }
            ContentBrowserAction::QuickLoadSelected => {
                let Some(item) = self.selected_item().cloned() else {
                    return Ok(false);
                };
                if let Some(stop_evt) = self.audition.stop() {
                    self.emitted_events.push(stop_evt);
                }
                let evt = resolve_quick_load_action(&item, self.quick_load_context);
                self.emitted_events.push(evt);
                self.status_message = COPY_STATUS_QUICK_LOADED.to_string();
                true
            }
            ContentBrowserAction::QuickLoadItem(item_id) => {
                let item = self
                    .find_item(&item_id)
                    .ok_or_else(|| ContentBrowserError::ItemNotFound(item_id.clone()))?
                    .clone();
                self.selected_item_id = Some(item.id.clone());
                if let Some(stop_evt) = self.audition.stop() {
                    self.emitted_events.push(stop_evt);
                }
                let evt = resolve_quick_load_action(&item, self.quick_load_context);
                self.emitted_events.push(evt);
                self.status_message = COPY_STATUS_QUICK_LOADED.to_string();
                true
            }
            ContentBrowserAction::SetQuickLoadContext(ctx) => {
                let mutated = self.quick_load_context != ctx;
                self.quick_load_context = ctx;
                mutated
            }
            ContentBrowserAction::SetTheme(theme) => {
                let mutated = self.theme != theme;
                self.theme = theme;
                mutated
            }
        };

        if changed {
            self.revision = self.revision.saturating_add(1);
        }
        Ok(changed)
    }

    fn ensure_valid_selection(&mut self) {
        let filtered = self.filtered_items();
        if let Some(current) = self.selected_item_id.as_deref()
            && filtered.iter().any(|item| item.id == current)
        {
            return;
        }
        self.selected_item_id = filtered.first().map(|item| item.id.clone());
    }
}

pub fn apply_content_browser_action<A: Application>(
    state: &mut ContentBrowserViewState,
    runtime: &mut AppRuntime<A>,
    action: ContentBrowserAction,
) -> Result<bool, ContentBrowserError> {
    let result = state.apply_action(action);
    if matches!(result, Ok(true)) || result.is_err() {
        runtime.invalidate();
    }
    result
}

fn default_factory_fx_items() -> Vec<BrowserItem> {
    vec![
        BrowserItem {
            id: "factory.fx.vocal_air_chain".to_string(),
            name: "人声空气感效果链".to_string(),
            kind: BrowserItemKind::FxChainPreset,
            source: BrowserItemSource::Factory,
            category_path: "fx/vocal".to_string(),
            tags: BTreeSet::from([
                "vocal".to_string(),
                "bright".to_string(),
                "pop".to_string(),
            ]),
            author: "原厂音色团队".to_string(),
            description: "清亮高频空气感与轻柔压缩组合，适合流行与民谣人声".to_string(),
            bpm: None,
            duration_sec: Some(3.5),
            builtin_readonly: true,
        },
        BrowserItem {
            id: "factory.fx.wide_hall_reverb".to_string(),
            name: "宽阔音乐厅空间混响".to_string(),
            kind: BrowserItemKind::FxChainPreset,
            source: BrowserItemSource::Factory,
            category_path: "fx/reverb".to_string(),
            tags: BTreeSet::from(["ambient".to_string(), "wide".to_string()]),
            author: "原厂音色团队".to_string(),
            description: "自然细腻的立体声空间反射与尾音滤波".to_string(),
            bpm: None,
            duration_sec: Some(4.5),
            builtin_readonly: true,
        },
    ]
}

fn default_factory_demo_songs() -> Vec<DemoSongMetadata> {
    vec![
        DemoSongMetadata {
            id: "demo.neon_horizon".to_string(),
            title: "霓虹地平线".to_string(),
            genre: "synthwave".to_string(),
            bpm: 118,
            duration_sec: 16.0,
            track_count: 6,
            tags: BTreeSet::from(["retro".to_string(), "analog".to_string()]),
            description: "六轨复古合成波示范工程，包含鼓组、模拟贝斯与铺底音垫".to_string(),
        },
        DemoSongMetadata {
            id: "demo.rainy_cafe".to_string(),
            title: "雨夜咖啡馆".to_string(),
            genre: "lofi".to_string(),
            bpm: 84,
            duration_sec: 14.0,
            track_count: 5,
            tags: BTreeSet::from(["warm".to_string(), "chill".to_string()]),
            description: "温暖磁带质感低保真节拍与电钢琴和弦示范工程".to_string(),
        },
    ]
}
