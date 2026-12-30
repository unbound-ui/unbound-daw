use std::collections::BTreeMap;

use unbound_ui::math::Rect;

use crate::views::a11y_dpi_layout::copy::{
    COPY_DRAWER_MORE_A11Y, COPY_DRAWER_MORE_LABEL, COPY_GROUP_ARRANGEMENT, COPY_GROUP_MASTERING,
    COPY_GROUP_MIXING, COPY_GROUP_PERFORMANCE, COPY_GROUP_SOUND_DESIGN, COPY_TAB_AUDIO_SLICING,
    COPY_TAB_AUDIO_SLICING_A11Y, COPY_TAB_AUTOMIX, COPY_TAB_AUTOMIX_A11Y, COPY_TAB_CONSOLE_STRIP,
    COPY_TAB_CONSOLE_STRIP_A11Y, COPY_TAB_ELASTIC_AUDIO, COPY_TAB_ELASTIC_AUDIO_A11Y,
    COPY_TAB_EXPR_LANE, COPY_TAB_EXPR_LANE_A11Y, COPY_TAB_GROOVE_POOL, COPY_TAB_GROOVE_POOL_A11Y,
    COPY_TAB_MASTERING_CHAIN, COPY_TAB_MASTERING_CHAIN_A11Y, COPY_TAB_MIXER, COPY_TAB_MIXER_A11Y,
    COPY_TAB_PERF_EXPORT, COPY_TAB_PERF_EXPORT_A11Y, COPY_TAB_PIANO_ROLL, COPY_TAB_PIANO_ROLL_A11Y,
    COPY_TAB_PRESET_LIBRARY, COPY_TAB_PRESET_LIBRARY_A11Y, COPY_TAB_SAMPLER_MATRIX,
    COPY_TAB_SAMPLER_MATRIX_A11Y, COPY_TAB_SOUND_MATCH, COPY_TAB_SOUND_MATCH_A11Y,
    COPY_TAB_SPECTRUM_ANALYZER, COPY_TAB_SPECTRUM_ANALYZER_A11Y, COPY_TAB_STEM_TELEMETRY,
    COPY_TAB_STEM_TELEMETRY_A11Y, COPY_TAB_STEP_SEQUENCER, COPY_TAB_STEP_SEQUENCER_A11Y,
    COPY_TAB_WHITEBOX, COPY_TAB_WHITEBOX_A11Y, COPY_TOOLBAR_ARCHIVE, COPY_TOOLBAR_ARCHIVE_A11Y,
    COPY_TOOLBAR_DELIVERY, COPY_TOOLBAR_DELIVERY_A11Y, COPY_TOOLBAR_EXPORT,
    COPY_TOOLBAR_EXPORT_A11Y, COPY_TOOLBAR_HARDWARE, COPY_TOOLBAR_HARDWARE_A11Y,
    COPY_TOOLBAR_MORE_A11Y, COPY_TOOLBAR_MORE_LABEL, COPY_TOOLBAR_REDO, COPY_TOOLBAR_REDO_A11Y,
    COPY_TOOLBAR_THEME, COPY_TOOLBAR_THEME_A11Y, COPY_TOOLBAR_UNDO, COPY_TOOLBAR_UNDO_A11Y,
};
use crate::views::a11y_dpi_layout::dpi_profile::{
    MIN_SAFE_HIT_TARGET_PX, pixel_snap_ceil, snap_rect_inside,
};
use crate::views::a11y_dpi_layout::text_ellipsis::{
    TruncatedLabel, estimate_text_width_px, truncate_cjk_safe,
};
use crate::views::workspace_shell::BottomDrawerGroup;

pub const TOOLBAR_MORE_ITEM_ID: &str = "toolbar_overflow_more";
pub const DRAWER_MORE_ITEM_ID: &str = "drawer_overflow_more";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DrawerGroupKey {
    Arrangement = 0,
    Mixing = 1,
    SoundDesign = 2,
    Mastering = 3,
    Performance = 4,
}

impl DrawerGroupKey {
    pub const ALL: [Self; 5] = [
        Self::Arrangement,
        Self::Mixing,
        Self::SoundDesign,
        Self::Mastering,
        Self::Performance,
    ];

    #[must_use]
    pub const fn from_group(group: BottomDrawerGroup) -> Self {
        match group {
            BottomDrawerGroup::Arrangement => Self::Arrangement,
            BottomDrawerGroup::Mixing => Self::Mixing,
            BottomDrawerGroup::SoundDesign => Self::SoundDesign,
            BottomDrawerGroup::Mastering => Self::Mastering,
            BottomDrawerGroup::Performance => Self::Performance,
        }
    }

    #[must_use]
    pub const fn to_group(self) -> BottomDrawerGroup {
        match self {
            Self::Arrangement => BottomDrawerGroup::Arrangement,
            Self::Mixing => BottomDrawerGroup::Mixing,
            Self::SoundDesign => BottomDrawerGroup::SoundDesign,
            Self::Mastering => BottomDrawerGroup::Mastering,
            Self::Performance => BottomDrawerGroup::Performance,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Arrangement => COPY_GROUP_ARRANGEMENT,
            Self::Mixing => COPY_GROUP_MIXING,
            Self::SoundDesign => COPY_GROUP_SOUND_DESIGN,
            Self::Mastering => COPY_GROUP_MASTERING,
            Self::Performance => COPY_GROUP_PERFORMANCE,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolbarItemSpec {
    pub id: String,
    pub label: String,
    pub accessible_name: String,
    pub priority: u8,
    pub min_width_px: f32,
    pub pinned: bool,
}

impl ToolbarItemSpec {
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        accessible_name: impl Into<String>,
        priority: u8,
        min_width_px: f32,
        pinned: bool,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            accessible_name: accessible_name.into(),
            priority,
            min_width_px: min_width_px.max(MIN_SAFE_HIT_TARGET_PX),
            pinned,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolbarLayoutSlot {
    pub id: String,
    pub label: TruncatedLabel,
    pub accessible_name: String,
    pub rect: Rect,
    pub hit_rect: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OverflowBarResult {
    pub visible_items: Vec<ToolbarLayoutSlot>,
    pub overflow_items: Vec<ToolbarItemSpec>,
    pub more_button: Option<ToolbarLayoutSlot>,
    pub used_width_px: f32,
    pub available_width_px: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawerTabSpec {
    pub id: String,
    pub label: String,
    pub accessible_name: String,
    pub group: DrawerGroupKey,
    pub priority: u8,
    pub active: bool,
}

impl DrawerTabSpec {
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        accessible_name: impl Into<String>,
        group: DrawerGroupKey,
        priority: u8,
        active: bool,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            accessible_name: accessible_name.into(),
            group,
            priority,
            active,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrawerOverflowMenu {
    pub trigger_slot: ToolbarLayoutSlot,
    pub grouped_items: BTreeMap<DrawerGroupKey, Vec<DrawerTabSpec>>,
    pub total_overflow_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrawerTabBarResult {
    pub visible_tabs: Vec<ToolbarLayoutSlot>,
    pub overflow_menu: Option<DrawerOverflowMenu>,
    pub total_tab_count: usize,
    pub used_width_px: f32,
    pub available_width_px: f32,
}

#[must_use]
pub fn default_top_toolbar_items() -> Vec<ToolbarItemSpec> {
    vec![
        ToolbarItemSpec::new(
            "toolbar_undo",
            COPY_TOOLBAR_UNDO,
            COPY_TOOLBAR_UNDO_A11Y,
            100,
            46.0,
            true,
        ),
        ToolbarItemSpec::new(
            "toolbar_redo",
            COPY_TOOLBAR_REDO,
            COPY_TOOLBAR_REDO_A11Y,
            90,
            46.0,
            false,
        ),
        ToolbarItemSpec::new(
            "toolbar_export",
            COPY_TOOLBAR_EXPORT,
            COPY_TOOLBAR_EXPORT_A11Y,
            85,
            48.0,
            true,
        ),
        ToolbarItemSpec::new(
            "toolbar_theme",
            COPY_TOOLBAR_THEME,
            COPY_TOOLBAR_THEME_A11Y,
            80,
            48.0,
            false,
        ),
        ToolbarItemSpec::new(
            "toolbar_hardware",
            COPY_TOOLBAR_HARDWARE,
            COPY_TOOLBAR_HARDWARE_A11Y,
            60,
            48.0,
            false,
        ),
        ToolbarItemSpec::new(
            "toolbar_archive",
            COPY_TOOLBAR_ARCHIVE,
            COPY_TOOLBAR_ARCHIVE_A11Y,
            50,
            48.0,
            false,
        ),
        ToolbarItemSpec::new(
            "toolbar_delivery",
            COPY_TOOLBAR_DELIVERY,
            COPY_TOOLBAR_DELIVERY_A11Y,
            40,
            48.0,
            false,
        ),
    ]
}

#[must_use]
pub fn default_bottom_drawer_tabs(active_tab_id: &str) -> Vec<DrawerTabSpec> {
    let raw = [
        (
            "tab_piano_roll",
            COPY_TAB_PIANO_ROLL,
            COPY_TAB_PIANO_ROLL_A11Y,
            DrawerGroupKey::Arrangement,
            100,
        ),
        (
            "tab_expr_lane",
            COPY_TAB_EXPR_LANE,
            COPY_TAB_EXPR_LANE_A11Y,
            DrawerGroupKey::Arrangement,
            80,
        ),
        (
            "tab_elastic_audio",
            COPY_TAB_ELASTIC_AUDIO,
            COPY_TAB_ELASTIC_AUDIO_A11Y,
            DrawerGroupKey::Arrangement,
            70,
        ),
        (
            "tab_step_sequencer",
            COPY_TAB_STEP_SEQUENCER,
            COPY_TAB_STEP_SEQUENCER_A11Y,
            DrawerGroupKey::Arrangement,
            65,
        ),
        (
            "tab_mixer",
            COPY_TAB_MIXER,
            COPY_TAB_MIXER_A11Y,
            DrawerGroupKey::Mixing,
            98,
        ),
        (
            "tab_automix",
            COPY_TAB_AUTOMIX,
            COPY_TAB_AUTOMIX_A11Y,
            DrawerGroupKey::Mixing,
            76,
        ),
        (
            "tab_console_strip",
            COPY_TAB_CONSOLE_STRIP,
            COPY_TAB_CONSOLE_STRIP_A11Y,
            DrawerGroupKey::Mixing,
            62,
        ),
        (
            "tab_whitebox",
            COPY_TAB_WHITEBOX,
            COPY_TAB_WHITEBOX_A11Y,
            DrawerGroupKey::SoundDesign,
            95,
        ),
        (
            "tab_sound_match",
            COPY_TAB_SOUND_MATCH,
            COPY_TAB_SOUND_MATCH_A11Y,
            DrawerGroupKey::SoundDesign,
            75,
        ),
        (
            "tab_sampler_matrix",
            COPY_TAB_SAMPLER_MATRIX,
            COPY_TAB_SAMPLER_MATRIX_A11Y,
            DrawerGroupKey::SoundDesign,
            72,
        ),
        (
            "tab_preset_library",
            COPY_TAB_PRESET_LIBRARY,
            COPY_TAB_PRESET_LIBRARY_A11Y,
            DrawerGroupKey::SoundDesign,
            68,
        ),
        (
            "tab_mastering_chain",
            COPY_TAB_MASTERING_CHAIN,
            COPY_TAB_MASTERING_CHAIN_A11Y,
            DrawerGroupKey::Mastering,
            92,
        ),
        (
            "tab_spectrum_analyzer",
            COPY_TAB_SPECTRUM_ANALYZER,
            COPY_TAB_SPECTRUM_ANALYZER_A11Y,
            DrawerGroupKey::Mastering,
            74,
        ),
        (
            "tab_audio_slicing",
            COPY_TAB_AUDIO_SLICING,
            COPY_TAB_AUDIO_SLICING_A11Y,
            DrawerGroupKey::Mastering,
            60,
        ),
        (
            "tab_perf_export",
            COPY_TAB_PERF_EXPORT,
            COPY_TAB_PERF_EXPORT_A11Y,
            DrawerGroupKey::Performance,
            88,
        ),
        (
            "tab_stem_telemetry",
            COPY_TAB_STEM_TELEMETRY,
            COPY_TAB_STEM_TELEMETRY_A11Y,
            DrawerGroupKey::Performance,
            71,
        ),
        (
            "tab_groove_pool",
            COPY_TAB_GROOVE_POOL,
            COPY_TAB_GROOVE_POOL_A11Y,
            DrawerGroupKey::Performance,
            58,
        ),
    ];

    raw.into_iter()
        .map(|(id, label, a11y, group, priority)| {
            DrawerTabSpec::new(id, label, a11y, group, priority, id == active_tab_id)
        })
        .collect()
}

fn measure_button_width(
    label: &str,
    min_width_px: f32,
    font_size_px: f32,
    scale_factor: f32,
) -> f32 {
    let text_w = estimate_text_width_px(label, font_size_px);
    let raw = (text_w + 16.0)
        .max(min_width_px)
        .max(MIN_SAFE_HIT_TARGET_PX);
    pixel_snap_ceil(raw, scale_factor)
}

#[must_use]
pub fn solve_toolbar_overflow(
    items: &[ToolbarItemSpec],
    bar_rect: Rect,
    font_size_px: f32,
    gap_px: f32,
    scale_factor: f32,
    force_collapse_secondary: bool,
) -> OverflowBarResult {
    let available = bar_rect.size.x.max(0.0);
    let slot_h = bar_rect.size.y.max(MIN_SAFE_HIT_TARGET_PX);
    let button_h = slot_h.min(bar_rect.size.y).max(MIN_SAFE_HIT_TARGET_PX);
    let button_y = bar_rect.origin.y + ((bar_rect.size.y - button_h) * 0.5).max(0.0);
    let gap = gap_px.max(2.0);

    let mut ranked: Vec<(usize, &ToolbarItemSpec, f32)> = items
        .iter()
        .enumerate()
        .map(|(idx, item)| {
            let w =
                measure_button_width(&item.label, item.min_width_px, font_size_px, scale_factor);
            (idx, item, w)
        })
        .collect();

    ranked.sort_by(|a, b| {
        b.1.pinned
            .cmp(&a.1.pinned)
            .then_with(|| b.1.priority.cmp(&a.1.priority))
            .then_with(|| a.0.cmp(&b.0))
    });

    let all_fit_width: f32 = ranked.iter().map(|(_, _, w)| *w).sum::<f32>()
        + gap * ranked.len().saturating_sub(1) as f32;
    let has_secondary = ranked.iter().any(|(_, item, _)| !item.pinned);
    let needs_overflow =
        all_fit_width > available + 0.01 || (force_collapse_secondary && has_secondary);

    let more_w = measure_button_width(COPY_TOOLBAR_MORE_LABEL, 48.0, font_size_px, scale_factor);

    let mut chosen_indices = Vec::new();
    let mut overflow_indices = Vec::new();

    if !needs_overflow {
        for (idx, _, w) in &ranked {
            chosen_indices.push((*idx, *w));
        }
    } else {
        let budget_for_items = (available - more_w - gap).max(0.0);
        let mut used = 0.0_f32;
        for (idx, item, w) in &ranked {
            if force_collapse_secondary && !item.pinned {
                overflow_indices.push(*idx);
                continue;
            }
            let extra = if chosen_indices.is_empty() {
                *w
            } else {
                gap + *w
            };
            if used + extra <= budget_for_items + 0.01 {
                used += extra;
                chosen_indices.push((*idx, *w));
            } else {
                overflow_indices.push(*idx);
            }
        }
    }

    chosen_indices.sort_by_key(|(idx, _)| *idx);
    overflow_indices.sort_unstable();

    let mut visible_items = Vec::with_capacity(chosen_indices.len());
    let mut cursor_x = bar_rect.origin.x;

    for (idx, w) in chosen_indices {
        if let Some(item) = items.get(idx) {
            let max_end_x = if overflow_indices.is_empty() {
                bar_rect.origin.x + available
            } else {
                (bar_rect.origin.x + available - more_w - gap).max(cursor_x)
            };
            let clamped_w = w.min((max_end_x - cursor_x).max(0.0));
            if clamped_w < MIN_SAFE_HIT_TARGET_PX {
                overflow_indices.push(idx);
                continue;
            }
            let raw_rect = Rect::new(cursor_x, button_y, clamped_w, button_h);
            let rect = snap_rect_inside(raw_rect, bar_rect, scale_factor);
            let label = truncate_cjk_safe(&item.label, (rect.size.x - 10.0).max(0.0), font_size_px);
            visible_items.push(ToolbarLayoutSlot {
                id: item.id.clone(),
                label,
                accessible_name: item.accessible_name.clone(),
                rect,
                hit_rect: rect,
            });
            cursor_x = rect.origin.x + rect.size.x + gap;
        }
    }

    overflow_indices.sort_unstable();
    overflow_indices.dedup();
    let overflow_items: Vec<ToolbarItemSpec> = overflow_indices
        .into_iter()
        .filter_map(|idx| items.get(idx).cloned())
        .collect();

    let more_button = if !overflow_items.is_empty() && available >= MIN_SAFE_HIT_TARGET_PX {
        let actual_more_w = more_w
            .min((bar_rect.origin.x + available - cursor_x).max(MIN_SAFE_HIT_TARGET_PX))
            .min(available);
        let more_x = (bar_rect.origin.x + available - actual_more_w).max(cursor_x);
        let raw_rect = Rect::new(more_x, button_y, actual_more_w, button_h);
        let rect = snap_rect_inside(raw_rect, bar_rect, scale_factor);
        let label = truncate_cjk_safe(
            COPY_TOOLBAR_MORE_LABEL,
            (rect.size.x - 8.0).max(0.0),
            font_size_px,
        );
        Some(ToolbarLayoutSlot {
            id: TOOLBAR_MORE_ITEM_ID.to_string(),
            label,
            accessible_name: COPY_TOOLBAR_MORE_A11Y.to_string(),
            rect,
            hit_rect: rect,
        })
    } else {
        None
    };

    let used_width_px = more_button
        .as_ref()
        .map(|b| b.rect.origin.x + b.rect.size.x - bar_rect.origin.x)
        .or_else(|| {
            visible_items
                .last()
                .map(|b| b.rect.origin.x + b.rect.size.x - bar_rect.origin.x)
        })
        .unwrap_or(0.0);

    OverflowBarResult {
        visible_items,
        overflow_items,
        more_button,
        used_width_px,
        available_width_px: available,
    }
}

#[must_use]
pub fn solve_bottom_drawer_tabs(
    tabs: &[DrawerTabSpec],
    active_group: BottomDrawerGroup,
    bar_rect: Rect,
    font_size_px: f32,
    gap_px: f32,
    scale_factor: f32,
) -> DrawerTabBarResult {
    let available = bar_rect.size.x.max(0.0);
    let button_h = bar_rect
        .size
        .y
        .max(MIN_SAFE_HIT_TARGET_PX)
        .min(bar_rect.size.y);
    let button_y = bar_rect.origin.y + ((bar_rect.size.y - button_h) * 0.5).max(0.0);
    let gap = gap_px.max(2.0);
    let active_group_key = DrawerGroupKey::from_group(active_group);

    let mut ranked: Vec<(usize, &DrawerTabSpec, f32)> = tabs
        .iter()
        .enumerate()
        .map(|(idx, tab)| {
            let w = measure_button_width(&tab.label, 52.0, font_size_px, scale_factor);
            (idx, tab, w)
        })
        .collect();

    ranked.sort_by(|a, b| {
        b.1.active
            .cmp(&a.1.active)
            .then_with(|| (b.1.group == active_group_key).cmp(&(a.1.group == active_group_key)))
            .then_with(|| b.1.priority.cmp(&a.1.priority))
            .then_with(|| a.0.cmp(&b.0))
    });

    let all_fit_width: f32 = ranked.iter().map(|(_, _, w)| *w).sum::<f32>()
        + gap * ranked.len().saturating_sub(1) as f32;
    let more_w = measure_button_width(COPY_DRAWER_MORE_LABEL, 68.0, font_size_px, scale_factor);

    let mut chosen_indices = Vec::new();
    let mut overflow_indices = Vec::new();

    if all_fit_width <= available + 0.01 {
        for (idx, _, w) in &ranked {
            chosen_indices.push((*idx, *w));
        }
    } else {
        let budget_for_tabs = (available - more_w - gap).max(0.0);
        let mut used = 0.0_f32;
        for (idx, _, w) in &ranked {
            let extra = if chosen_indices.is_empty() {
                *w
            } else {
                gap + *w
            };
            if used + extra <= budget_for_tabs + 0.01 {
                used += extra;
                chosen_indices.push((*idx, *w));
            } else {
                overflow_indices.push(*idx);
            }
        }
    }

    chosen_indices.sort_by_key(|(idx, _)| *idx);

    let mut visible_tabs = Vec::with_capacity(chosen_indices.len());
    let mut cursor_x = bar_rect.origin.x;

    for (idx, w) in chosen_indices {
        if let Some(tab) = tabs.get(idx) {
            let max_end_x = if overflow_indices.is_empty() {
                bar_rect.origin.x + available
            } else {
                (bar_rect.origin.x + available - more_w - gap).max(cursor_x)
            };
            let clamped_w = w.min((max_end_x - cursor_x).max(0.0));
            if clamped_w < MIN_SAFE_HIT_TARGET_PX {
                overflow_indices.push(idx);
                continue;
            }
            let raw_rect = Rect::new(cursor_x, button_y, clamped_w, button_h);
            let rect = snap_rect_inside(raw_rect, bar_rect, scale_factor);
            let label = truncate_cjk_safe(&tab.label, (rect.size.x - 10.0).max(0.0), font_size_px);
            visible_tabs.push(ToolbarLayoutSlot {
                id: tab.id.clone(),
                label,
                accessible_name: tab.accessible_name.clone(),
                rect,
                hit_rect: rect,
            });
            cursor_x = rect.origin.x + rect.size.x + gap;
        }
    }

    overflow_indices.sort_unstable();
    overflow_indices.dedup();

    let overflow_menu = if !overflow_indices.is_empty() && available >= MIN_SAFE_HIT_TARGET_PX {
        let mut grouped_items: BTreeMap<DrawerGroupKey, Vec<DrawerTabSpec>> = BTreeMap::new();
        for idx in &overflow_indices {
            if let Some(tab) = tabs.get(*idx) {
                grouped_items
                    .entry(tab.group)
                    .or_default()
                    .push(tab.clone());
            }
        }
        let actual_more_w = more_w
            .min((bar_rect.origin.x + available - cursor_x).max(MIN_SAFE_HIT_TARGET_PX))
            .min(available);
        let more_x = (bar_rect.origin.x + available - actual_more_w).max(cursor_x);
        let raw_rect = Rect::new(more_x, button_y, actual_more_w, button_h);
        let rect = snap_rect_inside(raw_rect, bar_rect, scale_factor);
        let label = truncate_cjk_safe(
            COPY_DRAWER_MORE_LABEL,
            (rect.size.x - 8.0).max(0.0),
            font_size_px,
        );
        Some(DrawerOverflowMenu {
            trigger_slot: ToolbarLayoutSlot {
                id: DRAWER_MORE_ITEM_ID.to_string(),
                label,
                accessible_name: COPY_DRAWER_MORE_A11Y.to_string(),
                rect,
                hit_rect: rect,
            },
            grouped_items,
            total_overflow_count: overflow_indices.len(),
        })
    } else {
        None
    };

    let used_width_px = overflow_menu
        .as_ref()
        .map(|m| m.trigger_slot.rect.origin.x + m.trigger_slot.rect.size.x - bar_rect.origin.x)
        .or_else(|| {
            visible_tabs
                .last()
                .map(|b| b.rect.origin.x + b.rect.size.x - bar_rect.origin.x)
        })
        .unwrap_or(0.0);

    DrawerTabBarResult {
        visible_tabs,
        overflow_menu,
        total_tab_count: tabs.len(),
        used_width_px,
        available_width_px: available,
    }
}
