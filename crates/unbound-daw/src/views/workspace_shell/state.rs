use unbound_app::prelude::{AppRuntime, Application};
use unbound_ui::math::Rect;
use unbound_ui::theme::ThemeKind;

use crate::views::workspace_shell::copy::{
    COPY_STATUS_BROWSER_LOADED, COPY_STATUS_FILTER_CLEARED, COPY_STATUS_LAYOUT_RESET,
    COPY_STATUS_PRESET_SWITCHED, COPY_STATUS_READY, COPY_STATUS_SPLITTER_RESET,
};
use crate::views::workspace_shell::presets::preset_spec;
use crate::views::workspace_shell::types::{
    BOTTOM_DRAWER_COLLAPSED_HEIGHT_PX, BOTTOM_DRAWER_DEFAULT_HEIGHT_PX,
    BOTTOM_DRAWER_MAX_HEIGHT_PX, BOTTOM_DRAWER_MIN_HEIGHT_PX, BottomDrawerGroup, BrowserCategory,
    BrowserItem, CENTER_MAIN_MIN_HEIGHT_PX, CENTER_MAIN_MIN_WIDTH_PX, ClipInspectorData,
    InspectorContext, LEFT_BROWSER_DEFAULT_WIDTH_PX, LEFT_BROWSER_MAX_WIDTH_PX,
    LEFT_BROWSER_MIN_WIDTH_PX, MeterSummaryData, PaneGeometry, RIGHT_INSPECTOR_DEFAULT_WIDTH_PX,
    RIGHT_INSPECTOR_MAX_WIDTH_PX, RIGHT_INSPECTOR_MIN_WIDTH_PX, SHELL_OUTER_PADDING_PX,
    SPLITTER_THICKNESS_PX, STATUS_STRIP_HEIGHT_PX, SplitterId, SplitterVisualState,
    TOP_TOOLBAR_HEIGHT_PX, TrackInspectorData, ViewportSpec, WorkspaceLayoutPreset,
    WorkspaceShellAction, WorkspaceShellError, WorkspaceShellEvent,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActiveSplitterDrag {
    pub splitter: SplitterId,
    pub start_pointer_px: f32,
    pub start_size_px: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkspaceShellState {
    pub theme: ThemeKind,
    pub active_preset: WorkspaceLayoutPreset,
    pub left_browser_open: bool,
    pub left_browser_width_px: f32,
    pub right_inspector_open: bool,
    pub right_inspector_width_px: f32,
    pub bottom_drawer_open: bool,
    pub bottom_drawer_height_px: f32,
    pub active_bottom_group: BottomDrawerGroup,
    pub browser_category: BrowserCategory,
    pub browser_filter_query: String,
    pub selected_browser_item_id: Option<String>,
    pub browser_items: Vec<BrowserItem>,
    pub inspector_context: InspectorContext,
    pub track_snapshot: TrackInspectorData,
    pub clip_snapshot: ClipInspectorData,
    pub meter_summary: MeterSummaryData,
    pub hovered_splitter: Option<SplitterId>,
    pub active_drag: Option<ActiveSplitterDrag>,
    pub status_message: String,
    pub revision: u64,
    pending_events: Vec<WorkspaceShellEvent>,
}

impl Default for WorkspaceShellState {
    fn default() -> Self {
        Self::from_preset(WorkspaceLayoutPreset::DefaultArrangement, ThemeKind::Dark)
    }
}

impl WorkspaceShellState {
    pub fn from_preset(preset: WorkspaceLayoutPreset, theme: ThemeKind) -> Self {
        let spec = preset_spec(preset);
        let items = default_browser_items();
        let selected_id = items.first().map(|item| item.id.clone());
        let track_snapshot = TrackInspectorData::default();
        let clip_snapshot = ClipInspectorData::default();
        Self {
            theme,
            active_preset: preset,
            left_browser_open: spec.left_browser_open,
            left_browser_width_px: clamp_left_width(spec.left_browser_width_px),
            right_inspector_open: spec.right_inspector_open,
            right_inspector_width_px: clamp_right_width(spec.right_inspector_width_px),
            bottom_drawer_open: spec.bottom_drawer_open,
            bottom_drawer_height_px: clamp_bottom_height(spec.bottom_drawer_height_px),
            active_bottom_group: spec.active_bottom_group,
            browser_category: spec.browser_category,
            browser_filter_query: String::new(),
            selected_browser_item_id: selected_id,
            browser_items: items,
            inspector_context: InspectorContext::Track(track_snapshot.clone()),
            track_snapshot,
            clip_snapshot,
            meter_summary: MeterSummaryData::default(),
            hovered_splitter: None,
            active_drag: None,
            status_message: COPY_STATUS_READY.to_string(),
            revision: 1,
            pending_events: Vec::new(),
        }
    }

    pub fn drain_events(&mut self) -> Vec<WorkspaceShellEvent> {
        std::mem::take(&mut self.pending_events)
    }

    pub fn auto_collapse_for_compact_viewport(&mut self, viewport: ViewportSpec) -> bool {
        if !viewport.is_compact() {
            return false;
        }
        let mut changed = false;
        if self.left_browser_open && self.right_inspector_open {
            self.left_browser_open = false;
            self.right_inspector_open = false;
            changed = true;
        } else if self.left_browser_open && viewport.width_px < 1080.0 {
            self.left_browser_open = false;
            changed = true;
        } else if self.right_inspector_open && viewport.width_px < 1080.0 {
            self.right_inspector_open = false;
            changed = true;
        }
        if changed {
            self.revision = self.revision.saturating_add(1);
        }
        changed
    }

    pub fn splitter_visual_state(&self, splitter: SplitterId) -> SplitterVisualState {
        if self.active_drag.is_some_and(|d| d.splitter == splitter) {
            SplitterVisualState::Dragging
        } else if self.hovered_splitter == Some(splitter) {
            SplitterVisualState::Hovered
        } else {
            SplitterVisualState::Idle
        }
    }

    pub fn filtered_browser_items(&self) -> Vec<&BrowserItem> {
        let query = self.browser_filter_query.trim().to_lowercase();
        self.browser_items
            .iter()
            .filter(|item| item.category == self.browser_category)
            .filter(|item| {
                if query.is_empty() {
                    true
                } else {
                    item.title.to_lowercase().contains(&query)
                        || item.subtitle.to_lowercase().contains(&query)
                        || item.tag.to_lowercase().contains(&query)
                }
            })
            .collect()
    }

    pub fn total_items_in_active_category(&self) -> usize {
        self.browser_items
            .iter()
            .filter(|item| item.category == self.browser_category)
            .count()
    }

    pub fn compute_pane_geometry(&self, viewport: ViewportSpec) -> PaneGeometry {
        let pad = SHELL_OUTER_PADDING_PX;
        let inner_x = pad;
        let inner_w = (viewport.width_px - pad * 2.0).max(120.0);
        let top_bar = Rect::new(inner_x, pad, inner_w, TOP_TOOLBAR_HEIGHT_PX);
        let status_y = (viewport.height_px - pad - STATUS_STRIP_HEIGHT_PX)
            .max(top_bar.origin.y + top_bar.height());
        let status_strip = Rect::new(inner_x, status_y, inner_w, STATUS_STRIP_HEIGHT_PX);

        let body_y = top_bar.origin.y + top_bar.height() + 4.0;
        let body_h = (status_strip.origin.y - body_y - 4.0).max(180.0);

        let left_splitter_w = if self.left_browser_open {
            SPLITTER_THICKNESS_PX
        } else {
            0.0
        };
        let right_splitter_w = if self.right_inspector_open {
            SPLITTER_THICKNESS_PX
        } else {
            0.0
        };
        let total_splitter_w = left_splitter_w + right_splitter_w;

        let mut left_w = if self.left_browser_open {
            clamp_left_width(self.left_browser_width_px)
        } else {
            0.0
        };
        let mut right_w = if self.right_inspector_open {
            clamp_right_width(self.right_inspector_width_px)
        } else {
            0.0
        };

        let protected_center = CENTER_MAIN_MIN_WIDTH_PX.min((inner_w - total_splitter_w).max(0.0));
        let max_side_budget = (inner_w - total_splitter_w - protected_center).max(0.0);
        let desired_side_sum = left_w + right_w;
        if desired_side_sum > max_side_budget && desired_side_sum > 0.0 {
            let ratio = max_side_budget / desired_side_sum;
            left_w = (left_w * ratio).floor();
            right_w = (max_side_budget - left_w).max(0.0);
        }

        let mut cursor_x = inner_x;
        let left_browser = if self.left_browser_open && left_w > 0.0 {
            let r = Rect::new(cursor_x, body_y, left_w, body_h);
            cursor_x += left_w;
            Some(r)
        } else {
            None
        };

        let left_splitter = if left_browser.is_some() {
            let r = Rect::new(cursor_x, body_y, SPLITTER_THICKNESS_PX, body_h);
            cursor_x += SPLITTER_THICKNESS_PX;
            Some(r)
        } else {
            None
        };

        let center_w = (inner_w
            - left_w
            - right_w
            - left_splitter.map_or(0.0, |r| r.width())
            - right_splitter_w)
            .max(0.0);

        let bottom_splitter_h = if self.bottom_drawer_open {
            SPLITTER_THICKNESS_PX
        } else {
            0.0
        };
        let bottom_h = if self.bottom_drawer_open {
            let max_by_ratio = (body_h * 0.55).max(BOTTOM_DRAWER_MIN_HEIGHT_PX);
            let max_by_center = (body_h - CENTER_MAIN_MIN_HEIGHT_PX - bottom_splitter_h)
                .max(BOTTOM_DRAWER_COLLAPSED_HEIGHT_PX);
            let upper = BOTTOM_DRAWER_MAX_HEIGHT_PX
                .min(max_by_ratio)
                .min(max_by_center);
            let lower = BOTTOM_DRAWER_MIN_HEIGHT_PX.min(upper);
            self.bottom_drawer_height_px.clamp(lower, upper)
        } else {
            BOTTOM_DRAWER_COLLAPSED_HEIGHT_PX.min(body_h)
        };
        let center_main_h = (body_h - bottom_h - bottom_splitter_h).max(0.0);

        let center_main = Rect::new(cursor_x, body_y, center_w, center_main_h);
        let bottom_splitter = if self.bottom_drawer_open {
            Some(Rect::new(
                cursor_x,
                body_y + center_main_h,
                center_w,
                SPLITTER_THICKNESS_PX,
            ))
        } else {
            None
        };
        let bottom_drawer = Rect::new(
            cursor_x,
            body_y + center_main_h + bottom_splitter_h,
            center_w,
            bottom_h,
        );
        cursor_x += center_w;

        let right_splitter = if self.right_inspector_open && right_w > 0.0 {
            let r = Rect::new(cursor_x, body_y, SPLITTER_THICKNESS_PX, body_h);
            cursor_x += SPLITTER_THICKNESS_PX;
            Some(r)
        } else {
            None
        };

        let right_inspector = if self.right_inspector_open && right_w > 0.0 {
            Some(Rect::new(cursor_x, body_y, right_w, body_h))
        } else {
            None
        };

        PaneGeometry {
            viewport,
            top_bar,
            left_browser,
            left_splitter,
            center_main,
            bottom_splitter,
            bottom_drawer,
            right_splitter,
            right_inspector,
            status_strip,
        }
    }

    pub fn apply_action(
        &mut self,
        action: WorkspaceShellAction,
    ) -> Result<bool, WorkspaceShellError> {
        let mut changed = false;
        match action {
            WorkspaceShellAction::ApplyPreset(preset) => {
                let spec = preset_spec(preset);
                self.active_preset = preset;
                self.left_browser_open = spec.left_browser_open;
                self.left_browser_width_px = clamp_left_width(spec.left_browser_width_px);
                self.right_inspector_open = spec.right_inspector_open;
                self.right_inspector_width_px = clamp_right_width(spec.right_inspector_width_px);
                self.bottom_drawer_open = spec.bottom_drawer_open;
                self.bottom_drawer_height_px = clamp_bottom_height(spec.bottom_drawer_height_px);
                self.active_bottom_group = spec.active_bottom_group;
                self.browser_category = spec.browser_category;
                self.active_drag = None;
                self.status_message = COPY_STATUS_PRESET_SWITCHED.to_string();
                self.pending_events
                    .push(WorkspaceShellEvent::PresetApplied(preset));
                changed = true;
            }
            WorkspaceShellAction::ResetDefaultLayout => {
                let spec = preset_spec(WorkspaceLayoutPreset::DefaultArrangement);
                self.active_preset = WorkspaceLayoutPreset::DefaultArrangement;
                self.left_browser_open = spec.left_browser_open;
                self.left_browser_width_px = spec.left_browser_width_px;
                self.right_inspector_open = spec.right_inspector_open;
                self.right_inspector_width_px = spec.right_inspector_width_px;
                self.bottom_drawer_open = spec.bottom_drawer_open;
                self.bottom_drawer_height_px = spec.bottom_drawer_height_px;
                self.active_bottom_group = spec.active_bottom_group;
                self.browser_category = spec.browser_category;
                self.active_drag = None;
                self.status_message = COPY_STATUS_LAYOUT_RESET.to_string();
                self.pending_events
                    .push(WorkspaceShellEvent::LayoutResetToDefault);
                changed = true;
            }
            WorkspaceShellAction::ToggleLeftBrowser => {
                self.left_browser_open = !self.left_browser_open;
                changed = true;
            }
            WorkspaceShellAction::ToggleRightInspector => {
                self.right_inspector_open = !self.right_inspector_open;
                changed = true;
            }
            WorkspaceShellAction::ToggleBottomDrawer => {
                self.bottom_drawer_open = !self.bottom_drawer_open;
                changed = true;
            }
            WorkspaceShellAction::SelectBottomGroup(group) => {
                self.active_bottom_group = group;
                self.bottom_drawer_open = true;
                self.pending_events
                    .push(WorkspaceShellEvent::BottomGroupSelected(group));
                changed = true;
            }
            WorkspaceShellAction::HoverSplitter(target) => {
                if self.hovered_splitter != target {
                    self.hovered_splitter = target;
                    changed = true;
                }
            }
            WorkspaceShellAction::BeginSplitterDrag {
                splitter,
                pointer_px,
            } => {
                if !pointer_px.is_finite() {
                    return Err(WorkspaceShellError::InvalidPointerCoordinate);
                }
                let start_size_px = match splitter {
                    SplitterId::LeftBrowser => self.left_browser_width_px,
                    SplitterId::RightInspector => self.right_inspector_width_px,
                    SplitterId::BottomDrawer => self.bottom_drawer_height_px,
                };
                self.active_drag = Some(ActiveSplitterDrag {
                    splitter,
                    start_pointer_px: pointer_px,
                    start_size_px,
                });
                self.hovered_splitter = Some(splitter);
                changed = true;
            }
            WorkspaceShellAction::UpdateSplitterDrag {
                pointer_px,
                viewport,
            } => {
                if !pointer_px.is_finite() {
                    return Err(WorkspaceShellError::InvalidPointerCoordinate);
                }
                let drag = self
                    .active_drag
                    .ok_or(WorkspaceShellError::NoActiveSplitterDrag)?;
                let delta = pointer_px - drag.start_pointer_px;
                match drag.splitter {
                    SplitterId::LeftBrowser => {
                        let max_for_viewport = (viewport.width_px
                            - SHELL_OUTER_PADDING_PX * 2.0
                            - CENTER_MAIN_MIN_WIDTH_PX
                            - SPLITTER_THICKNESS_PX * 2.0
                            - if self.right_inspector_open {
                                self.right_inspector_width_px
                            } else {
                                0.0
                            })
                        .clamp(LEFT_BROWSER_MIN_WIDTH_PX, LEFT_BROWSER_MAX_WIDTH_PX);
                        let next = (drag.start_size_px + delta)
                            .clamp(LEFT_BROWSER_MIN_WIDTH_PX, max_for_viewport);
                        if (next - self.left_browser_width_px).abs() > 0.25 {
                            self.left_browser_width_px = next;
                            changed = true;
                        }
                    }
                    SplitterId::RightInspector => {
                        let max_for_viewport = (viewport.width_px
                            - SHELL_OUTER_PADDING_PX * 2.0
                            - CENTER_MAIN_MIN_WIDTH_PX
                            - SPLITTER_THICKNESS_PX * 2.0
                            - if self.left_browser_open {
                                self.left_browser_width_px
                            } else {
                                0.0
                            })
                        .clamp(RIGHT_INSPECTOR_MIN_WIDTH_PX, RIGHT_INSPECTOR_MAX_WIDTH_PX);
                        let next = (drag.start_size_px - delta)
                            .clamp(RIGHT_INSPECTOR_MIN_WIDTH_PX, max_for_viewport);
                        if (next - self.right_inspector_width_px).abs() > 0.25 {
                            self.right_inspector_width_px = next;
                            changed = true;
                        }
                    }
                    SplitterId::BottomDrawer => {
                        let body_h = (viewport.height_px
                            - SHELL_OUTER_PADDING_PX * 2.0
                            - TOP_TOOLBAR_HEIGHT_PX
                            - STATUS_STRIP_HEIGHT_PX
                            - 8.0)
                            .max(200.0);
                        let max_for_viewport = BOTTOM_DRAWER_MAX_HEIGHT_PX
                            .min(body_h * 0.55)
                            .min(
                                (body_h - CENTER_MAIN_MIN_HEIGHT_PX - SPLITTER_THICKNESS_PX)
                                    .max(BOTTOM_DRAWER_MIN_HEIGHT_PX),
                            )
                            .max(BOTTOM_DRAWER_MIN_HEIGHT_PX);
                        let next = (drag.start_size_px - delta)
                            .clamp(BOTTOM_DRAWER_MIN_HEIGHT_PX, max_for_viewport);
                        if (next - self.bottom_drawer_height_px).abs() > 0.25 {
                            self.bottom_drawer_height_px = next;
                            changed = true;
                        }
                    }
                }
            }
            WorkspaceShellAction::EndSplitterDrag => {
                if self.active_drag.take().is_some() {
                    changed = true;
                }
            }
            WorkspaceShellAction::DoubleClickResetSplitter(splitter) => {
                match splitter {
                    SplitterId::LeftBrowser => {
                        self.left_browser_width_px = LEFT_BROWSER_DEFAULT_WIDTH_PX;
                    }
                    SplitterId::RightInspector => {
                        self.right_inspector_width_px = RIGHT_INSPECTOR_DEFAULT_WIDTH_PX;
                    }
                    SplitterId::BottomDrawer => {
                        self.bottom_drawer_height_px = BOTTOM_DRAWER_DEFAULT_HEIGHT_PX;
                    }
                }
                self.active_drag = None;
                self.status_message = COPY_STATUS_SPLITTER_RESET.to_string();
                changed = true;
            }
            WorkspaceShellAction::SelectBrowserCategory(category) => {
                if self.browser_category != category {
                    self.browser_category = category;
                    self.selected_browser_item_id = self
                        .filtered_browser_items()
                        .first()
                        .map(|item| item.id.clone());
                    changed = true;
                }
            }
            WorkspaceShellAction::SetBrowserFilter(query) => {
                if self.browser_filter_query != query {
                    self.browser_filter_query = query;
                    changed = true;
                }
            }
            WorkspaceShellAction::ClearBrowserFilter => {
                if !self.browser_filter_query.is_empty() {
                    self.browser_filter_query.clear();
                    self.status_message = COPY_STATUS_FILTER_CLEARED.to_string();
                    changed = true;
                }
            }
            WorkspaceShellAction::SelectBrowserItem(id) => {
                if !self.browser_items.iter().any(|item| item.id == id) {
                    return Err(WorkspaceShellError::BrowserItemNotFound(id));
                }
                if self.selected_browser_item_id.as_deref() != Some(id.as_str()) {
                    self.selected_browser_item_id = Some(id);
                    changed = true;
                }
            }
            WorkspaceShellAction::ActivateBrowserItem(id) => {
                let category = self
                    .browser_items
                    .iter()
                    .find(|item| item.id == id)
                    .map(|item| item.category)
                    .ok_or_else(|| WorkspaceShellError::BrowserItemNotFound(id.clone()))?;
                self.selected_browser_item_id = Some(id.clone());
                self.status_message = COPY_STATUS_BROWSER_LOADED.to_string();
                self.pending_events
                    .push(WorkspaceShellEvent::BrowserItemActivated { id, category });
                changed = true;
            }
            WorkspaceShellAction::SwitchInspectorToTrack => {
                self.inspector_context = InspectorContext::Track(self.track_snapshot.clone());
                changed = true;
            }
            WorkspaceShellAction::SwitchInspectorToClip => {
                self.inspector_context = InspectorContext::Clip(self.clip_snapshot.clone());
                changed = true;
            }
            WorkspaceShellAction::ToggleTrackMute => {
                self.track_snapshot.muted = !self.track_snapshot.muted;
                self.inspector_context = InspectorContext::Track(self.track_snapshot.clone());
                self.pending_events
                    .push(WorkspaceShellEvent::TrackMuteToggled {
                        track_id: self.track_snapshot.track_id,
                        muted: self.track_snapshot.muted,
                    });
                changed = true;
            }
            WorkspaceShellAction::ToggleTrackSolo => {
                self.track_snapshot.soloed = !self.track_snapshot.soloed;
                self.inspector_context = InspectorContext::Track(self.track_snapshot.clone());
                self.pending_events
                    .push(WorkspaceShellEvent::TrackSoloToggled {
                        track_id: self.track_snapshot.track_id,
                        soloed: self.track_snapshot.soloed,
                    });
                changed = true;
            }
            WorkspaceShellAction::ToggleTrackFreeze => {
                self.track_snapshot.frozen = !self.track_snapshot.frozen;
                self.inspector_context = InspectorContext::Track(self.track_snapshot.clone());
                self.pending_events
                    .push(WorkspaceShellEvent::TrackFreezeToggled {
                        track_id: self.track_snapshot.track_id,
                        frozen: self.track_snapshot.frozen,
                    });
                changed = true;
            }
            WorkspaceShellAction::AdjustClipTranspose(delta) => {
                let next = (self.clip_snapshot.transpose_semitones + delta).clamp(-24, 24);
                if next != self.clip_snapshot.transpose_semitones {
                    self.clip_snapshot.transpose_semitones = next;
                    self.inspector_context = InspectorContext::Clip(self.clip_snapshot.clone());
                    self.pending_events
                        .push(WorkspaceShellEvent::ClipTransposeChanged {
                            clip_id: self.clip_snapshot.clip_id,
                            semitones: next,
                        });
                    changed = true;
                }
            }
            WorkspaceShellAction::ToggleClipElasticStretch => {
                self.clip_snapshot.elastic_stretch_enabled =
                    !self.clip_snapshot.elastic_stretch_enabled;
                self.inspector_context = InspectorContext::Clip(self.clip_snapshot.clone());
                self.pending_events
                    .push(WorkspaceShellEvent::ClipElasticToggled {
                        clip_id: self.clip_snapshot.clip_id,
                        enabled: self.clip_snapshot.elastic_stretch_enabled,
                    });
                changed = true;
            }
            WorkspaceShellAction::SetTheme(theme) => {
                if self.theme != theme {
                    self.theme = theme;
                    changed = true;
                }
            }
        }

        if changed {
            self.revision = self.revision.saturating_add(1);
        }
        Ok(changed)
    }
}

pub fn apply_workspace_shell_action<A: Application>(
    state: &mut WorkspaceShellState,
    runtime: &mut AppRuntime<A>,
    action: WorkspaceShellAction,
) -> Result<bool, WorkspaceShellError> {
    let changed = state.apply_action(action)?;
    if changed {
        runtime.invalidate();
    }
    Ok(changed)
}

pub fn clamp_left_width(width_px: f32) -> f32 {
    if width_px.is_finite() {
        width_px.clamp(LEFT_BROWSER_MIN_WIDTH_PX, LEFT_BROWSER_MAX_WIDTH_PX)
    } else {
        LEFT_BROWSER_DEFAULT_WIDTH_PX
    }
}

pub fn clamp_right_width(width_px: f32) -> f32 {
    if width_px.is_finite() {
        width_px.clamp(RIGHT_INSPECTOR_MIN_WIDTH_PX, RIGHT_INSPECTOR_MAX_WIDTH_PX)
    } else {
        RIGHT_INSPECTOR_DEFAULT_WIDTH_PX
    }
}

pub fn clamp_bottom_height(height_px: f32) -> f32 {
    if height_px.is_finite() {
        height_px.clamp(BOTTOM_DRAWER_MIN_HEIGHT_PX, BOTTOM_DRAWER_MAX_HEIGHT_PX)
    } else {
        BOTTOM_DRAWER_DEFAULT_HEIGHT_PX
    }
}

pub fn default_browser_items() -> Vec<BrowserItem> {
    vec![
        BrowserItem {
            id: "preset_warm_analog_pad".to_string(),
            title: "温暖模拟铺底".to_string(),
            subtitle: "双振荡器立体声缓慢起音".to_string(),
            category: BrowserCategory::Presets,
            tag: "铺底".to_string(),
        },
        BrowserItem {
            id: "preset_punchy_sub_bass".to_string(),
            title: "紧实低频贝斯".to_string(),
            subtitle: "单声道饱和低频核心".to_string(),
            category: BrowserCategory::Presets,
            tag: "贝斯".to_string(),
        },
        BrowserItem {
            id: "preset_crystal_pluck".to_string(),
            title: "晶莹拨弦主音".to_string(),
            subtitle: "清脆瞬态与短延迟空间".to_string(),
            category: BrowserCategory::Presets,
            tag: "拨弦".to_string(),
        },
        BrowserItem {
            id: "inst_whitebox_poly".to_string(),
            title: "复音白盒合成器".to_string(),
            subtitle: "全参数透明调制引擎".to_string(),
            category: BrowserCategory::Instruments,
            tag: "合成器".to_string(),
        },
        BrowserItem {
            id: "inst_studio_drum_kit".to_string(),
            title: "录音室打击乐鼓组".to_string(),
            subtitle: "16 鼓垫多力度分层采样".to_string(),
            category: BrowserCategory::Instruments,
            tag: "鼓组".to_string(),
        },
        BrowserItem {
            id: "audio_acoustic_loop_120".to_string(),
            title: "原声吉他律动循环".to_string(),
            subtitle: "120 BPM · 4 小节立体声".to_string(),
            category: BrowserCategory::AudioAssets,
            tag: "循环".to_string(),
        },
        BrowserItem {
            id: "audio_vocal_chop_am".to_string(),
            title: "人声切片氛围层".to_string(),
            subtitle: "A 小调 · 弹性时间对齐".to_string(),
            category: BrowserCategory::AudioAssets,
            tag: "人声".to_string(),
        },
        BrowserItem {
            id: "fx_vocal_polish_chain".to_string(),
            title: "人声润色效果链".to_string(),
            subtitle: "均衡、压缩与板式混响".to_string(),
            category: BrowserCategory::EffectChains,
            tag: "人声链".to_string(),
        },
        BrowserItem {
            id: "fx_master_clean_chain".to_string(),
            title: "清透母带总线链".to_string(),
            subtitle: "动态均衡与真峰值限幅".to_string(),
            category: BrowserCategory::EffectChains,
            tag: "母带链".to_string(),
        },
    ]
}
