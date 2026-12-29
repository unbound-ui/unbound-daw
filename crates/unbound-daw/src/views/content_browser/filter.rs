use std::cmp::Ordering;
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use unbound_daw_core::preset_library::TagMatchMode;

use crate::views::content_browser::types::{
    BrowserItem, BrowserRootKind, BrowserSortOrder, ContentBrowserError, TreeNodeKey,
};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FavoritesStore {
    pub ids: BTreeSet<String>,
}

impl FavoritesStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn toggle(&mut self, item_id: &str) -> bool {
        if self.ids.contains(item_id) {
            self.ids.remove(item_id);
            false
        } else {
            self.ids.insert(item_id.to_string());
            true
        }
    }

    pub fn contains(&self, item_id: &str) -> bool {
        self.ids.contains(item_id)
    }

    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    pub fn to_json(&self) -> Result<String, ContentBrowserError> {
        serde_json::to_string_pretty(self)
            .map_err(|e| ContentBrowserError::SerializationFailed(e.to_string()))
    }

    pub fn from_json(raw: &str) -> Result<Self, ContentBrowserError> {
        serde_json::from_str(raw)
            .map_err(|e| ContentBrowserError::SerializationFailed(e.to_string()))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BrowserFilterState {
    pub search_query: String,
    pub selected_tags: BTreeSet<String>,
    pub tag_match_mode: TagMatchMode,
    pub favorites_only: bool,
    pub sort_order: BrowserSortOrder,
}

impl BrowserFilterState {
    pub fn is_active(&self) -> bool {
        !self.search_query.trim().is_empty()
            || !self.selected_tags.is_empty()
            || self.favorites_only
    }

    pub fn clear(&mut self) -> bool {
        let was_active = self.is_active();
        self.search_query.clear();
        self.selected_tags.clear();
        self.favorites_only = false;
        was_active
    }
}

pub fn available_tags(items: &[BrowserItem]) -> Vec<String> {
    let mut set = BTreeSet::new();
    for item in items {
        for tag in &item.tags {
            set.insert(tag.clone());
        }
    }
    set.into_iter().collect()
}

pub fn filter_and_sort_items<'a>(
    items: &'a [BrowserItem],
    selected_node: &TreeNodeKey,
    filter: &BrowserFilterState,
    favorites: &FavoritesStore,
) -> Vec<&'a BrowserItem> {
    let keyword = filter.search_query.trim().to_ascii_lowercase();
    let mut matched: Vec<&'a BrowserItem> = items
        .iter()
        .filter(|item| matches_tree_node(item, selected_node, favorites))
        .filter(|item| !filter.favorites_only || favorites.contains(&item.id))
        .filter(|item| matches_tags(item, &filter.selected_tags, filter.tag_match_mode))
        .filter(|item| matches_keyword(item, &keyword))
        .collect();

    matched.sort_by(|a, b| compare_items(a, b, filter.sort_order));
    matched
}

fn matches_tree_node(
    item: &BrowserItem,
    selected_node: &TreeNodeKey,
    favorites: &FavoritesStore,
) -> bool {
    match selected_node {
        TreeNodeKey::Root(BrowserRootKind::All) => true,
        TreeNodeKey::Root(BrowserRootKind::Favorites) => favorites.contains(&item.id),
        TreeNodeKey::Root(root) => root.matches_kind(item.kind),
        TreeNodeKey::Category { root, path } => {
            root.matches_kind(item.kind) && category_matches_prefix(&item.category_path, path)
        }
    }
}

fn category_matches_prefix(category_path: &str, prefix: &str) -> bool {
    let clean = prefix.trim().trim_matches('/');
    if clean.is_empty() {
        return true;
    }
    category_path == clean
        || category_path
            .strip_prefix(clean)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn matches_tags(item: &BrowserItem, selected_tags: &BTreeSet<String>, mode: TagMatchMode) -> bool {
    if selected_tags.is_empty() {
        return true;
    }
    match mode {
        TagMatchMode::All => selected_tags.iter().all(|t| item.tags.contains(t)),
        TagMatchMode::Any => selected_tags.iter().any(|t| item.tags.contains(t)),
    }
}

fn matches_keyword(item: &BrowserItem, keyword: &str) -> bool {
    if keyword.is_empty() {
        return true;
    }
    item.name.to_ascii_lowercase().contains(keyword)
        || item.category_path.to_ascii_lowercase().contains(keyword)
        || item.description.to_ascii_lowercase().contains(keyword)
        || item.author.to_ascii_lowercase().contains(keyword)
        || item
            .tags
            .iter()
            .any(|t| t.to_ascii_lowercase().contains(keyword))
}

fn compare_items(a: &BrowserItem, b: &BrowserItem, order: BrowserSortOrder) -> Ordering {
    let primary = match order {
        BrowserSortOrder::NameAsc => a
            .name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase()),
        BrowserSortOrder::CategoryAsc => a.category_path.cmp(&b.category_path).then_with(|| {
            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
        }),
        BrowserSortOrder::KindAsc => a
            .kind
            .sort_rank()
            .cmp(&b.kind.sort_rank())
            .then_with(|| a.category_path.cmp(&b.category_path))
            .then_with(|| {
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
            }),
    };
    primary.then_with(|| a.id.cmp(&b.id))
}
