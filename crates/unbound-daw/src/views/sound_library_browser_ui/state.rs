use std::collections::BTreeSet;

use crate::views::sound_library_browser_ui::copy::facet_group_label;
use crate::views::sound_library_browser_ui::types::{
    BpmRangeFilter, BrowserAction, BrowserRowVm, DragPreviewState, FacetGroup, FacetOptionVm,
    FacetTreeGroupVm, LoopKindFilter, SmartCollectionVm, SortOrder, TagCapsuleVm,
};

#[derive(Debug, Clone, PartialEq)]
pub struct SoundLibraryBrowserState {
    pub search_text: String,
    pub expanded_facets: BTreeSet<FacetGroup>,
    pub selected_sample_id: Option<u64>,
    pub selected_sample_ids: BTreeSet<u64>,
    pub hovered_sample_id: Option<u64>,
    pub scroll_row_offset: usize,
    pub active_collection_id: Option<String>,
    pub favorites_only: bool,
    pub loop_kind_filter: LoopKindFilter,
    pub bpm_filter: BpmRangeFilter,
    pub key_filter: Option<String>,
    pub sort_order: SortOrder,
    pub sort_desc: bool,
    pub tag_capsules: Vec<TagCapsuleVm>,
    pub smart_collections: Vec<SmartCollectionVm>,
    pub facets: Vec<FacetTreeGroupVm>,
    pub rows: Vec<BrowserRowVm>,
    pub total_match_count: usize,
    pub drag_preview: Option<DragPreviewState>,
}

impl Default for SoundLibraryBrowserState {
    fn default() -> Self {
        let mut expanded_facets = BTreeSet::new();
        expanded_facets.insert(FacetGroup::Instrument);
        expanded_facets.insert(FacetGroup::Genre);
        expanded_facets.insert(FacetGroup::LoopKind);
        Self {
            search_text: String::new(),
            expanded_facets,
            selected_sample_id: None,
            selected_sample_ids: BTreeSet::new(),
            hovered_sample_id: None,
            scroll_row_offset: 0,
            active_collection_id: None,
            favorites_only: false,
            loop_kind_filter: LoopKindFilter::All,
            bpm_filter: BpmRangeFilter::default(),
            key_filter: None,
            sort_order: SortOrder::Name,
            sort_desc: false,
            tag_capsules: Vec::new(),
            smart_collections: Vec::new(),
            facets: Vec::new(),
            rows: Vec::new(),
            total_match_count: 0,
            drag_preview: None,
        }
    }
}

impl SoundLibraryBrowserState {
    pub fn apply_action(&mut self, action: BrowserAction) {
        match action {
            BrowserAction::SetSearchText(text) => {
                self.search_text = text;
                self.scroll_row_offset = 0;
            }
            BrowserAction::ToggleFacetGroup(group) => {
                if !self.expanded_facets.remove(&group) {
                    self.expanded_facets.insert(group);
                }
            }
            BrowserAction::ToggleFacetOption { group, option_id } => {
                if let Some(facet) = self.facets.iter_mut().find(|f| f.group == group)
                    && let Some(opt) = facet.options.iter_mut().find(|o| o.id == option_id)
                {
                    opt.selected = !opt.selected;
                }
                self.scroll_row_offset = 0;
            }
            BrowserAction::ToggleTagCapsule(tag_id) => {
                if let Some(tag) = self.tag_capsules.iter_mut().find(|t| t.id == tag_id) {
                    tag.active = !tag.active;
                }
                self.scroll_row_offset = 0;
            }
            BrowserAction::SelectSmartCollection(id) => {
                self.active_collection_id = id.clone();
                for col in &mut self.smart_collections {
                    col.active = id.as_deref() == Some(col.id.as_str());
                }
                self.scroll_row_offset = 0;
            }
            BrowserAction::SetLoopKindFilter(kind) => {
                self.loop_kind_filter = kind;
                self.scroll_row_offset = 0;
            }
            BrowserAction::SetBpmRange(range) => {
                self.bpm_filter = range;
                self.scroll_row_offset = 0;
            }
            BrowserAction::SetKeyFilter(key) => {
                self.key_filter = key;
                self.scroll_row_offset = 0;
            }
            BrowserAction::SetSortOrder(order) => {
                self.sort_order = order;
                self.scroll_row_offset = 0;
            }
            BrowserAction::ToggleSortDirection => {
                self.sort_desc = !self.sort_desc;
            }
            BrowserAction::ClearAllFilters => {
                self.clear_filters();
            }
            BrowserAction::MoveSelectionUp => {
                self.move_selection_up(1);
            }
            BrowserAction::MoveSelectionDown => {
                self.move_selection_down(1, 12);
            }
            BrowserAction::SelectSample(sample_id) => {
                self.select_single(sample_id);
            }
            BrowserAction::ToggleMultiSelect(sample_id) => {
                self.toggle_multi_select(sample_id);
            }
            BrowserAction::ToggleFavorite(sample_id) => {
                self.toggle_favorite(sample_id);
            }
            BrowserAction::SetRating { sample_id, rating } => {
                if let Some(row) = self.rows.iter_mut().find(|r| r.sample_id == sample_id) {
                    row.rating = rating.min(5);
                }
            }
            BrowserAction::ScrollBy(delta) => {
                self.scroll_by(delta);
            }
            BrowserAction::BeginDrag {
                sample_ids,
                label,
                pointer_x,
                pointer_y,
            } => {
                self.drag_preview = Some(DragPreviewState {
                    active: true,
                    sample_ids,
                    label,
                    pointer_x,
                    pointer_y,
                });
            }
            BrowserAction::UpdateDrag {
                pointer_x,
                pointer_y,
            } => {
                if let Some(drag) = &mut self.drag_preview {
                    drag.pointer_x = pointer_x;
                    drag.pointer_y = pointer_y;
                }
            }
            BrowserAction::EndDrag => {
                self.drag_preview = None;
            }
        }
    }

    pub fn clear_filters(&mut self) {
        self.search_text.clear();
        self.active_collection_id = None;
        self.favorites_only = false;
        self.loop_kind_filter = LoopKindFilter::All;
        self.bpm_filter = BpmRangeFilter::default();
        self.key_filter = None;
        for col in &mut self.smart_collections {
            col.active = false;
        }
        for tag in &mut self.tag_capsules {
            tag.active = false;
        }
        for facet in &mut self.facets {
            for opt in &mut facet.options {
                opt.selected = false;
            }
        }
        self.scroll_row_offset = 0;
    }

    pub fn select_single(&mut self, sample_id: u64) {
        self.selected_sample_id = Some(sample_id);
        self.selected_sample_ids.clear();
        self.selected_sample_ids.insert(sample_id);
        self.sync_row_selection_flags();
    }

    pub fn toggle_multi_select(&mut self, sample_id: u64) {
        if !self.selected_sample_ids.remove(&sample_id) {
            self.selected_sample_ids.insert(sample_id);
            self.selected_sample_id = Some(sample_id);
        } else if self.selected_sample_id == Some(sample_id) {
            self.selected_sample_id = self.selected_sample_ids.iter().copied().next();
        }
        self.sync_row_selection_flags();
    }

    pub fn move_selection_up(&mut self, step: usize) {
        if self.rows.is_empty() {
            return;
        }
        let current_idx = self
            .selected_sample_id
            .and_then(|id| self.rows.iter().position(|r| r.sample_id == id))
            .unwrap_or(0);
        let next_idx = current_idx.saturating_sub(step);
        let next_id = self.rows[next_idx].sample_id;
        self.select_single(next_id);
        if next_idx < self.scroll_row_offset {
            self.scroll_row_offset = next_idx;
        }
    }

    pub fn move_selection_down(&mut self, step: usize, viewport_rows: usize) {
        if self.rows.is_empty() {
            return;
        }
        let current_idx = self
            .selected_sample_id
            .and_then(|id| self.rows.iter().position(|r| r.sample_id == id));
        let max_idx = self.rows.len().saturating_sub(1);
        let next_idx = match current_idx {
            Some(idx) => idx.saturating_add(step).min(max_idx),
            None => 0,
        };
        let next_id = self.rows[next_idx].sample_id;
        self.select_single(next_id);
        let cap = viewport_rows.max(1);
        if next_idx >= self.scroll_row_offset.saturating_add(cap) {
            self.scroll_row_offset = next_idx.saturating_add(1).saturating_sub(cap);
        }
    }

    pub fn toggle_favorite(&mut self, sample_id: u64) {
        if let Some(row) = self.rows.iter_mut().find(|r| r.sample_id == sample_id) {
            row.favorite = !row.favorite;
        }
    }

    pub fn scroll_by(&mut self, delta: isize) {
        if delta < 0 {
            let amount = delta.unsigned_abs();
            self.scroll_row_offset = self.scroll_row_offset.saturating_sub(amount);
        } else {
            let max_offset = self.rows.len().saturating_sub(1);
            self.scroll_row_offset = self
                .scroll_row_offset
                .saturating_add(delta as usize)
                .min(max_offset);
        }
    }

    pub fn sync_row_selection_flags(&mut self) {
        for row in &mut self.rows {
            row.selected = self.selected_sample_ids.contains(&row.sample_id)
                || self.selected_sample_id == Some(row.sample_id);
        }
    }

    pub fn visible_row_range(&self, max_rows: usize) -> (usize, usize) {
        if self.rows.is_empty() || max_rows == 0 {
            return (0, 0);
        }
        let start = self
            .scroll_row_offset
            .min(self.rows.len().saturating_sub(1));
        let end = start.saturating_add(max_rows).min(self.rows.len());
        (start, end)
    }

    pub fn active_filter_count(&self) -> usize {
        let mut count = 0usize;
        if !self.search_text.trim().is_empty() {
            count += 1;
        }
        if self.favorites_only {
            count += 1;
        }
        if self.loop_kind_filter != LoopKindFilter::All {
            count += 1;
        }
        if self.bpm_filter.is_active() {
            count += 1;
        }
        if self.key_filter.is_some() {
            count += 1;
        }
        count += self.tag_capsules.iter().filter(|t| t.active).count();
        for facet in &self.facets {
            count += facet.options.iter().filter(|o| o.selected).count();
        }
        count
    }

    pub fn sample_demo_state() -> Self {
        let mut expanded_facets = BTreeSet::new();
        for group in FacetGroup::ALL {
            expanded_facets.insert(group);
        }
        let smart_collections = vec![
            SmartCollectionVm {
                id: "all".to_string(),
                name: "全部采样".to_string(),
                count: 1248,
                pinned: true,
                active: true,
            },
            SmartCollectionVm {
                id: "fav".to_string(),
                name: "我的收藏精选".to_string(),
                count: 86,
                pinned: true,
                active: false,
            },
            SmartCollectionVm {
                id: "drums_120".to_string(),
                name: "120 拍律动鼓组".to_string(),
                count: 142,
                pinned: false,
                active: false,
            },
        ];
        let facets = FacetGroup::ALL
            .iter()
            .map(|&group| FacetTreeGroupVm {
                group,
                label: facet_group_label(group).to_string(),
                options: vec![
                    FacetOptionVm {
                        id: format!("{group:?}_1"),
                        label: "鼓组".to_string(),
                        count: 240,
                        selected: group == FacetGroup::Instrument,
                    },
                    FacetOptionVm {
                        id: format!("{group:?}_2"),
                        label: "合成贝斯".to_string(),
                        count: 185,
                        selected: false,
                    },
                    FacetOptionVm {
                        id: format!("{group:?}_3"),
                        label: "环境铺底".to_string(),
                        count: 92,
                        selected: false,
                    },
                ],
            })
            .collect();
        let tag_capsules = vec![
            TagCapsuleVm {
                id: "warm".to_string(),
                label: "温暖".to_string(),
                active: true,
            },
            TagCapsuleVm {
                id: "punchy".to_string(),
                label: "冲击力".to_string(),
                active: false,
            },
            TagCapsuleVm {
                id: "analog".to_string(),
                label: "模拟味".to_string(),
                active: false,
            },
            TagCapsuleVm {
                id: "ambient".to_string(),
                label: "空间感".to_string(),
                active: false,
            },
        ];
        let rows = vec![
            BrowserRowVm {
                sample_id: 101,
                display_name: "复古模拟底鼓 01".to_string(),
                is_loop: false,
                bpm_label: "—".to_string(),
                key_label: "C".to_string(),
                duration_label: "0.62 秒".to_string(),
                lufs_label: "-9.4 LUFS".to_string(),
                rating: 5,
                favorite: true,
                missing: false,
                selected: true,
                waveform_bars: vec![0.95, 0.72, 0.45, 0.28, 0.16, 0.08],
            },
            BrowserRowVm {
                sample_id: 102,
                display_name: "城市电子鼓循环 122".to_string(),
                is_loop: true,
                bpm_label: "122".to_string(),
                key_label: "Am".to_string(),
                duration_label: "3.93 秒".to_string(),
                lufs_label: "-11.2 LUFS".to_string(),
                rating: 4,
                favorite: true,
                missing: false,
                selected: false,
                waveform_bars: vec![0.65, 0.88, 0.42, 0.91, 0.56, 0.78],
            },
            BrowserRowVm {
                sample_id: 103,
                display_name: "柔光合成铺底垫".to_string(),
                is_loop: true,
                bpm_label: "96".to_string(),
                key_label: "F".to_string(),
                duration_label: "10.00 秒".to_string(),
                lufs_label: "-16.5 LUFS".to_string(),
                rating: 3,
                favorite: false,
                missing: true,
                selected: false,
                waveform_bars: vec![0.35, 0.52, 0.61, 0.58, 0.49, 0.30],
            },
        ];
        let mut selected_sample_ids = BTreeSet::new();
        selected_sample_ids.insert(101);
        Self {
            search_text: String::new(),
            expanded_facets,
            selected_sample_id: Some(101),
            selected_sample_ids,
            hovered_sample_id: Some(102),
            scroll_row_offset: 0,
            active_collection_id: Some("all".to_string()),
            favorites_only: false,
            loop_kind_filter: LoopKindFilter::All,
            bpm_filter: BpmRangeFilter {
                min: Some(90.0),
                max: Some(140.0),
            },
            key_filter: None,
            sort_order: SortOrder::Name,
            sort_desc: false,
            tag_capsules,
            smart_collections,
            facets,
            total_match_count: rows.len(),
            rows,
            drag_preview: None,
        }
    }
}
