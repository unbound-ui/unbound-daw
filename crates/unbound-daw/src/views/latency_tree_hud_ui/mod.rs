pub mod copy;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{Dim, RawNodeDesc, Role, TextStyle};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

pub use crate::views::latency_tree_hud_ui::copy::UI_COPY_CATALOG;
use crate::views::latency_tree_hud_ui::copy::{
    COPY_ACC_PANEL_CANVAS, COPY_ACC_PANEL_ROOT, COPY_BADGE_MAX_PATH_LABEL,
    COPY_BADGE_TOTAL_COMP_LABEL, COPY_BTN_CYCLE_THEME, COPY_BTN_UNIT_TO_MS,
    COPY_BTN_UNIT_TO_SAMPLES, COPY_BTN_WARNING_ONLY_OFF, COPY_BTN_WARNING_ONLY_ON, COPY_COL_BAR,
    COPY_COL_KIND, COPY_COL_NODE, COPY_COL_READOUT, COPY_COL_STATUS, COPY_DEFAULT_BASS_TRACK,
    COPY_DEFAULT_DRUMS_BUS, COPY_DEFAULT_DRUM_REVERB, COPY_DEFAULT_KEYS_AUX,
    COPY_DEFAULT_LEAD_VOCAL, COPY_DEFAULT_MASTER, COPY_DEFAULT_VOCAL_BUS,
    COPY_DEFAULT_VOCAL_LIMITER, COPY_EMPTY_LIST, COPY_EXPAND_CLOSED, COPY_EXPAND_OPEN,
    COPY_KIND_AUX, COPY_KIND_BUS, COPY_KIND_MASTER, COPY_KIND_PLUGIN, COPY_KIND_TRACK,
    COPY_LEGEND_COMP, COPY_LEGEND_CRIT_LINE, COPY_LEGEND_OWN, COPY_LEGEND_WARN_LINE,
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_STATUS_BYPASSED, COPY_STATUS_CRITICAL,
    COPY_STATUS_NORMAL, COPY_STATUS_WARNING, COPY_SUMMARY_CRITICAL, COPY_SUMMARY_NODES,
    COPY_SUMMARY_OVER_THRESHOLD, COPY_SUMMARY_WARNING, COPY_THEME_DARK, COPY_THEME_HIGH_CONTRAST,
    COPY_THEME_LIGHT, COPY_THEME_WARM_ANALOG, format_alert_message, format_count_label, format_ms,
    format_sample_rate, format_samples,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const MAX_LATENCY_TREE_HUD_COMMANDS: usize = 960;
pub const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
pub const DEFAULT_WARNING_THRESHOLD_MS: f32 = 10.0;
pub const DEFAULT_CRITICAL_THRESHOLD_MS: f32 = 25.0;

const MIN_VIEW_WIDTH: f32 = 680.0;
const MIN_VIEW_HEIGHT: f32 = 440.0;
const OUTER_PAD: f32 = 12.0;
const SECTION_GAP: f32 = 8.0;
const HEADER_HEIGHT: f32 = 54.0;
const ALERT_HEIGHT: f32 = 30.0;
const TOOLBAR_HEIGHT: f32 = 38.0;
const TABLE_HEADER_HEIGHT: f32 = 26.0;
const FOOTER_HEIGHT: f32 = 26.0;
const ROW_HEIGHT: f32 = 38.0;
const ROW_GAP: f32 = 4.0;
const DEPTH_INDENT_PX: f32 = 16.0;
const TOOLBAR_BTN_H: f32 = 24.0;

const fn hud_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_LATENCY_TREE_HUD_ROOT: u64 = hud_key("daw_latency_tree_hud_root");
pub const KEY_LATENCY_TREE_HUD_HEADER: u64 = hud_key("daw_latency_tree_hud_header");
pub const KEY_LATENCY_TREE_HUD_CANVAS: u64 = hud_key("daw_latency_tree_hud_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatencyNodeKind {
    Master,
    Bus,
    Aux,
    Track,
    InsertPlugin,
}

impl LatencyNodeKind {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Master => COPY_KIND_MASTER,
            Self::Bus => COPY_KIND_BUS,
            Self::Aux => COPY_KIND_AUX,
            Self::Track => COPY_KIND_TRACK,
            Self::InsertPlugin => COPY_KIND_PLUGIN,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LatencySeverity {
    Normal,
    Warning,
    Critical,
}

impl LatencySeverity {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => COPY_STATUS_NORMAL,
            Self::Warning => COPY_STATUS_WARNING,
            Self::Critical => COPY_STATUS_CRITICAL,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatencyDisplayUnit {
    Milliseconds,
    Samples,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatencyTreeNode {
    pub id: u64,
    pub parent_id: Option<u64>,
    pub label: String,
    pub kind: LatencyNodeKind,
    pub depth: u8,
    pub own_latency_samples: u32,
    pub path_latency_samples: u32,
    pub compensation_delay_samples: u32,
    pub bypassed: bool,
    pub expanded: bool,
}

impl LatencyTreeNode {
    #[must_use]
    pub fn own_latency_ms(&self, sample_rate_hz: u32) -> f32 {
        samples_to_ms(self.own_latency_samples, sample_rate_hz)
    }

    #[must_use]
    pub fn path_latency_ms(&self, sample_rate_hz: u32) -> f32 {
        samples_to_ms(self.path_latency_samples, sample_rate_hz)
    }

    #[must_use]
    pub fn compensation_delay_ms(&self, sample_rate_hz: u32) -> f32 {
        samples_to_ms(self.compensation_delay_samples, sample_rate_hz)
    }

    #[must_use]
    pub fn total_aligned_samples(&self) -> u32 {
        self.path_latency_samples
            .saturating_add(self.compensation_delay_samples)
    }

    #[must_use]
    pub fn total_aligned_ms(&self, sample_rate_hz: u32) -> f32 {
        samples_to_ms(self.total_aligned_samples(), sample_rate_hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatencyTreeHudAction {
    SelectNode(u64),
    ToggleExpand(u64),
    ToggleWarningOnly,
    ToggleUnit,
    CycleTheme,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LatencyTreeHudSummary {
    pub total_nodes: usize,
    pub max_path_samples: u32,
    pub total_compensation_samples: u32,
    pub max_path_ms: f32,
    pub total_compensation_ms: f32,
    pub warning_count: usize,
    pub critical_count: usize,
    pub over_threshold_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LatencyTreeHudState {
    pub theme_id: DawThemeId,
    pub sample_rate_hz: u32,
    pub warning_threshold_ms: f32,
    pub critical_threshold_ms: f32,
    pub unit: LatencyDisplayUnit,
    pub warning_only: bool,
    pub selected_node_id: Option<u64>,
    pub nodes: Vec<LatencyTreeNode>,
}

impl Default for LatencyTreeHudState {
    fn default() -> Self {
        Self::sample_session()
    }
}

impl LatencyTreeHudState {
    #[must_use]
    pub fn sample_session() -> Self {
        let mut state = Self {
            theme_id: DawThemeId::Dark,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            warning_threshold_ms: DEFAULT_WARNING_THRESHOLD_MS,
            critical_threshold_ms: DEFAULT_CRITICAL_THRESHOLD_MS,
            unit: LatencyDisplayUnit::Milliseconds,
            warning_only: false,
            selected_node_id: Some(4),
            nodes: vec![
                LatencyTreeNode {
                    id: 1,
                    parent_id: None,
                    label: COPY_DEFAULT_MASTER.to_string(),
                    kind: LatencyNodeKind::Master,
                    depth: 0,
                    own_latency_samples: 192,
                    path_latency_samples: 192,
                    compensation_delay_samples: 0,
                    bypassed: false,
                    expanded: true,
                },
                LatencyTreeNode {
                    id: 2,
                    parent_id: Some(1),
                    label: COPY_DEFAULT_VOCAL_BUS.to_string(),
                    kind: LatencyNodeKind::Bus,
                    depth: 1,
                    own_latency_samples: 128,
                    path_latency_samples: 320,
                    compensation_delay_samples: 0,
                    bypassed: false,
                    expanded: true,
                },
                LatencyTreeNode {
                    id: 3,
                    parent_id: Some(2),
                    label: COPY_DEFAULT_LEAD_VOCAL.to_string(),
                    kind: LatencyNodeKind::Track,
                    depth: 2,
                    own_latency_samples: 256,
                    path_latency_samples: 576,
                    compensation_delay_samples: 0,
                    bypassed: false,
                    expanded: true,
                },
                LatencyTreeNode {
                    id: 4,
                    parent_id: Some(3),
                    label: COPY_DEFAULT_VOCAL_LIMITER.to_string(),
                    kind: LatencyNodeKind::InsertPlugin,
                    depth: 3,
                    own_latency_samples: 768,
                    path_latency_samples: 1344,
                    compensation_delay_samples: 0,
                    bypassed: false,
                    expanded: true,
                },
                LatencyTreeNode {
                    id: 5,
                    parent_id: Some(1),
                    label: COPY_DEFAULT_DRUMS_BUS.to_string(),
                    kind: LatencyNodeKind::Bus,
                    depth: 1,
                    own_latency_samples: 64,
                    path_latency_samples: 256,
                    compensation_delay_samples: 0,
                    bypassed: false,
                    expanded: true,
                },
                LatencyTreeNode {
                    id: 6,
                    parent_id: Some(5),
                    label: COPY_DEFAULT_DRUM_REVERB.to_string(),
                    kind: LatencyNodeKind::InsertPlugin,
                    depth: 2,
                    own_latency_samples: 512,
                    path_latency_samples: 768,
                    compensation_delay_samples: 0,
                    bypassed: false,
                    expanded: true,
                },
                LatencyTreeNode {
                    id: 7,
                    parent_id: Some(1),
                    label: COPY_DEFAULT_BASS_TRACK.to_string(),
                    kind: LatencyNodeKind::Track,
                    depth: 1,
                    own_latency_samples: 128,
                    path_latency_samples: 320,
                    compensation_delay_samples: 0,
                    bypassed: false,
                    expanded: true,
                },
                LatencyTreeNode {
                    id: 8,
                    parent_id: Some(1),
                    label: COPY_DEFAULT_KEYS_AUX.to_string(),
                    kind: LatencyNodeKind::Aux,
                    depth: 1,
                    own_latency_samples: 96,
                    path_latency_samples: 288,
                    compensation_delay_samples: 0,
                    bypassed: true,
                    expanded: true,
                },
            ],
        };
        state.recompute_compensation();
        state
    }

    #[must_use]
    pub fn safe_sample_rate(&self) -> u32 {
        if self.sample_rate_hz == 0 {
            DEFAULT_SAMPLE_RATE_HZ
        } else {
            self.sample_rate_hz
        }
    }

    #[must_use]
    pub fn safe_warning_threshold_ms(&self) -> f32 {
        if self.warning_threshold_ms.is_finite() && self.warning_threshold_ms > 0.0 {
            self.warning_threshold_ms
        } else {
            DEFAULT_WARNING_THRESHOLD_MS
        }
    }

    #[must_use]
    pub fn safe_critical_threshold_ms(&self) -> f32 {
        let warn = self.safe_warning_threshold_ms();
        if self.critical_threshold_ms.is_finite() && self.critical_threshold_ms >= warn {
            self.critical_threshold_ms
        } else {
            warn.max(DEFAULT_CRITICAL_THRESHOLD_MS)
        }
    }

    pub fn recompute_compensation(&mut self) {
        let len = self.nodes.len();
        for idx in 0..len {
            let parent_id = self.nodes[idx].parent_id;
            let parent_path = match parent_id.and_then(|pid| {
                self.nodes
                    .iter()
                    .find(|candidate| candidate.id == pid)
                    .map(|parent| parent.path_latency_samples)
            }) {
                Some(v) => v,
                None => 0,
            };
            let effective_own = if self.nodes[idx].bypassed {
                0
            } else {
                self.nodes[idx].own_latency_samples
            };
            self.nodes[idx].path_latency_samples = parent_path.saturating_add(effective_own);
        }

        let max_path = match self
            .nodes
            .iter()
            .filter(|node| !node.bypassed)
            .map(|node| node.path_latency_samples)
            .max()
        {
            Some(v) => v,
            None => 0,
        };

        for node in &mut self.nodes {
            if node.bypassed {
                node.compensation_delay_samples = 0;
            } else {
                node.compensation_delay_samples = max_path.saturating_sub(node.path_latency_samples);
            }
        }
    }

    #[must_use]
    pub fn classify_node(&self, node: &LatencyTreeNode) -> LatencySeverity {
        if node.bypassed {
            return LatencySeverity::Normal;
        }
        let ms = node.path_latency_ms(self.safe_sample_rate());
        if ms >= self.safe_critical_threshold_ms() {
            LatencySeverity::Critical
        } else if ms >= self.safe_warning_threshold_ms() {
            LatencySeverity::Warning
        } else {
            LatencySeverity::Normal
        }
    }

    #[must_use]
    pub fn has_children(&self, node_id: u64) -> bool {
        self.nodes
            .iter()
            .any(|node| node.parent_id == Some(node_id))
    }

    #[must_use]
    pub fn is_node_ancestor_collapsed(&self, node: &LatencyTreeNode) -> bool {
        let mut cursor = node.parent_id;
        let mut steps = 0usize;
        while let Some(pid) = cursor {
            steps += 1;
            if steps > self.nodes.len() {
                return false;
            }
            if let Some(parent) = self.nodes.iter().find(|n| n.id == pid) {
                if !parent.expanded {
                    return true;
                }
                cursor = parent.parent_id;
            } else {
                return false;
            }
        }
        false
    }

    #[must_use]
    pub fn visible_nodes(&self) -> Vec<&LatencyTreeNode> {
        self.nodes
            .iter()
            .filter(|node| {
                if self.warning_only {
                    self.classify_node(node) != LatencySeverity::Normal
                } else {
                    !self.is_node_ancestor_collapsed(node)
                }
            })
            .collect()
    }

    #[must_use]
    pub fn summary(&self) -> LatencyTreeHudSummary {
        let sr = self.safe_sample_rate();
        let mut max_path_samples: u32 = 0;
        let mut total_compensation_samples: u32 = 0;
        let mut warning_count: usize = 0;
        let mut critical_count: usize = 0;

        for node in &self.nodes {
            if !node.bypassed && node.path_latency_samples > max_path_samples {
                max_path_samples = node.path_latency_samples;
            }
            total_compensation_samples =
                total_compensation_samples.saturating_add(node.compensation_delay_samples);
            match self.classify_node(node) {
                LatencySeverity::Warning => warning_count += 1,
                LatencySeverity::Critical => critical_count += 1,
                LatencySeverity::Normal => {}
            }
        }

        LatencyTreeHudSummary {
            total_nodes: self.nodes.len(),
            max_path_samples,
            total_compensation_samples,
            max_path_ms: samples_to_ms(max_path_samples, sr),
            total_compensation_ms: samples_to_ms(total_compensation_samples, sr),
            warning_count,
            critical_count,
            over_threshold_count: warning_count + critical_count,
        }
    }

    pub fn apply_action(&mut self, action: LatencyTreeHudAction) {
        match action {
            LatencyTreeHudAction::SelectNode(id) => {
                if self.nodes.iter().any(|n| n.id == id) {
                    self.selected_node_id = Some(id);
                }
            }
            LatencyTreeHudAction::ToggleExpand(id) => {
                if let Some(node) = self.nodes.iter_mut().find(|n| n.id == id) {
                    node.expanded = !node.expanded;
                }
            }
            LatencyTreeHudAction::ToggleWarningOnly => {
                self.warning_only = !self.warning_only;
            }
            LatencyTreeHudAction::ToggleUnit => {
                self.unit = match self.unit {
                    LatencyDisplayUnit::Milliseconds => LatencyDisplayUnit::Samples,
                    LatencyDisplayUnit::Samples => LatencyDisplayUnit::Milliseconds,
                };
            }
            LatencyTreeHudAction::CycleTheme => {
                let next_idx = (self.theme_id.index() + 1) % DawThemeId::ALL.len();
                if let Some(next_theme) = DawThemeId::from_index(next_idx) {
                    self.theme_id = next_theme;
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LatencyNodeRowLayout {
    pub node_id: u64,
    pub depth: u8,
    pub has_children: bool,
    pub row_rect: Rect,
    pub expand_button_rect: Option<Rect>,
    pub label_rect: Rect,
    pub kind_badge_rect: Rect,
    pub bar_track_rect: Rect,
    pub own_fill_rect: Rect,
    pub comp_fill_rect: Rect,
    pub warn_tick_x: f32,
    pub crit_tick_x: f32,
    pub readout_rect: Rect,
    pub status_badge_rect: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LatencyTreeHudLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub total_comp_badge_rect: Rect,
    pub max_path_badge_rect: Rect,
    pub alert_banner_rect: Rect,
    pub toolbar_rect: Rect,
    pub warning_only_button_rect: Rect,
    pub unit_button_rect: Rect,
    pub theme_button_rect: Rect,
    pub list_card_rect: Rect,
    pub table_header_rect: Rect,
    pub footer_rect: Rect,
    pub scale_max_ms: f32,
    pub rows: Vec<LatencyNodeRowLayout>,
}

#[must_use]
const fn to_draw2d(color: Rgba8) -> Draw2dColor {
    color.to_draw2d()
}

#[must_use]
fn samples_to_ms(samples: u32, sample_rate_hz: u32) -> f32 {
    let sr = if sample_rate_hz == 0 {
        DEFAULT_SAMPLE_RATE_HZ
    } else {
        sample_rate_hz
    };
    (samples as f32) * 1000.0 / (sr as f32)
}

#[must_use]
fn bounded_rect(x: f32, y: f32, w: f32, h: f32, bounds: Rect) -> Rect {
    let cx = x.clamp(bounds.origin.x, bounds.origin.x + bounds.size.x);
    let cy = y.clamp(bounds.origin.y, bounds.origin.y + bounds.size.y);
    let max_w = (bounds.origin.x + bounds.size.x - cx).max(0.0);
    let max_h = (bounds.origin.y + bounds.size.y - cy).max(0.0);
    Rect::new(cx, cy, w.clamp(0.0, max_w), h.clamp(0.0, max_h))
}

#[must_use]
fn point_in_rect(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

#[must_use]
const fn theme_label_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => COPY_THEME_DARK,
        DawThemeId::Light => COPY_THEME_LIGHT,
        DawThemeId::WarmAnalog => COPY_THEME_WARM_ANALOG,
        DawThemeId::HighContrast => COPY_THEME_HIGH_CONTRAST,
    }
}

#[must_use]
pub fn compute_latency_tree_hud_layout(
    state: &LatencyTreeHudState,
    width: f32,
    height: f32,
) -> LatencyTreeHudLayout {
    let safe_w = if width.is_finite() {
        width.max(MIN_VIEW_WIDTH)
    } else {
        MIN_VIEW_WIDTH
    };
    let safe_h = if height.is_finite() {
        height.max(MIN_VIEW_HEIGHT)
    } else {
        MIN_VIEW_HEIGHT
    };
    let root_rect = Rect::new(0.0, 0.0, safe_w, safe_h);
    let content_w = (safe_w - OUTER_PAD * 2.0).max(320.0);

    let header_rect = bounded_rect(OUTER_PAD, OUTER_PAD, content_w, HEADER_HEIGHT, root_rect);
    let total_badge_w = 132.0;
    let max_badge_w = 132.0;
    let header_right = header_rect.origin.x + header_rect.size.x - 10.0;
    let total_comp_badge_rect = bounded_rect(
        header_right - total_badge_w,
        header_rect.origin.y + 8.0,
        total_badge_w,
        header_rect.size.y - 16.0,
        header_rect,
    );
    let max_path_badge_rect = bounded_rect(
        total_comp_badge_rect.origin.x - 8.0 - max_badge_w,
        header_rect.origin.y + 8.0,
        max_badge_w,
        header_rect.size.y - 16.0,
        header_rect,
    );

    let alert_y = header_rect.origin.y + header_rect.size.y + SECTION_GAP;
    let alert_banner_rect = bounded_rect(OUTER_PAD, alert_y, content_w, ALERT_HEIGHT, root_rect);

    let toolbar_y = alert_banner_rect.origin.y + alert_banner_rect.size.y + SECTION_GAP;
    let toolbar_rect = bounded_rect(OUTER_PAD, toolbar_y, content_w, TOOLBAR_HEIGHT, root_rect);

    let theme_btn_w = 92.0;
    let unit_btn_w = 96.0;
    let warn_btn_w = 104.0;
    let tb_right = toolbar_rect.origin.x + toolbar_rect.size.x - 10.0;
    let tb_btn_y = toolbar_rect.origin.y + (TOOLBAR_HEIGHT - TOOLBAR_BTN_H) * 0.5;

    let theme_button_rect = bounded_rect(
        tb_right - theme_btn_w,
        tb_btn_y,
        theme_btn_w,
        TOOLBAR_BTN_H,
        toolbar_rect,
    );
    let unit_button_rect = bounded_rect(
        theme_button_rect.origin.x - 6.0 - unit_btn_w,
        tb_btn_y,
        unit_btn_w,
        TOOLBAR_BTN_H,
        toolbar_rect,
    );
    let warning_only_button_rect = bounded_rect(
        unit_button_rect.origin.x - 6.0 - warn_btn_w,
        tb_btn_y,
        warn_btn_w,
        TOOLBAR_BTN_H,
        toolbar_rect,
    );

    let footer_rect = bounded_rect(
        OUTER_PAD,
        safe_h - OUTER_PAD - FOOTER_HEIGHT,
        content_w,
        FOOTER_HEIGHT,
        root_rect,
    );

    let list_y = toolbar_rect.origin.y + toolbar_rect.size.y + SECTION_GAP;
    let list_h = (footer_rect.origin.y - SECTION_GAP - list_y).max(120.0);
    let list_card_rect = bounded_rect(OUTER_PAD, list_y, content_w, list_h, root_rect);

    let table_header_rect = bounded_rect(
        list_card_rect.origin.x + 8.0,
        list_card_rect.origin.y + 6.0,
        (list_card_rect.size.x - 16.0).max(200.0),
        TABLE_HEADER_HEIGHT,
        list_card_rect,
    );

    let summary = state.summary();
    let crit_ms = state.safe_critical_threshold_ms();
    let scale_max_ms = summary.max_path_ms.max(crit_ms).max(1.0) * 1.1;

    let rows_top = table_header_rect.origin.y + table_header_rect.size.y + 4.0;
    let rows_avail_h =
        (list_card_rect.origin.y + list_card_rect.size.y - rows_top - 6.0).max(0.0);
    let max_visible_rows = if rows_avail_h < ROW_HEIGHT {
        0
    } else {
        (((rows_avail_h + ROW_GAP) / (ROW_HEIGHT + ROW_GAP)).floor()).max(1.0) as usize
    };

    let visible = state.visible_nodes();
    let sr = state.safe_sample_rate();
    let warn_ms = state.safe_warning_threshold_ms();

    let inner_w = table_header_rect.size.x;
    let node_col_w = (inner_w * 0.31).clamp(170.0, 290.0);
    let kind_col_w = 56.0;
    let status_col_w = 58.0;
    let readout_col_w = 96.0;
    let col_gap = 8.0;
    let bar_col_w = (inner_w - node_col_w - kind_col_w - status_col_w - readout_col_w - col_gap * 4.0)
        .max(110.0);

    let mut rows = Vec::new();
    for (idx, node) in visible.iter().take(max_visible_rows).enumerate() {
        let row_y = rows_top + (idx as f32) * (ROW_HEIGHT + ROW_GAP);
        let row_rect = bounded_rect(
            table_header_rect.origin.x,
            row_y,
            inner_w,
            ROW_HEIGHT,
            list_card_rect,
        );

        let indent = (node.depth.min(5) as f32) * DEPTH_INDENT_PX;
        let has_children = state.has_children(node.id);
        let expand_button_rect = if has_children {
            Some(bounded_rect(
                row_rect.origin.x + 6.0 + indent,
                row_rect.origin.y + 9.0,
                20.0,
                20.0,
                row_rect,
            ))
        } else {
            None
        };
        let label_x = row_rect.origin.x + 8.0 + indent + if has_children { 24.0 } else { 4.0 };
        let label_w = (row_rect.origin.x + node_col_w - label_x).max(60.0);
        let label_rect = Rect::new(label_x, row_rect.origin.y + 9.0, label_w, 20.0);

        let kind_x = row_rect.origin.x + node_col_w + col_gap;
        let kind_badge_rect = Rect::new(kind_x, row_rect.origin.y + 9.0, kind_col_w, 20.0);

        let bar_x = kind_x + kind_col_w + col_gap;
        let bar_track_rect = Rect::new(bar_x, row_rect.origin.y + 11.0, bar_col_w, 16.0);

        let path_ms = node.path_latency_ms(sr);
        let comp_ms = node.compensation_delay_ms(sr);
        let own_ratio = (path_ms / scale_max_ms).clamp(0.0, 1.0);
        let comp_ratio = (comp_ms / scale_max_ms).clamp(0.0, (1.0 - own_ratio).max(0.0));

        let own_fill_w = bar_track_rect.size.x * own_ratio;
        let own_fill_rect = Rect::new(
            bar_track_rect.origin.x,
            bar_track_rect.origin.y,
            own_fill_w,
            bar_track_rect.size.y,
        );
        let comp_fill_rect = Rect::new(
            bar_track_rect.origin.x + own_fill_w,
            bar_track_rect.origin.y,
            bar_track_rect.size.x * comp_ratio,
            bar_track_rect.size.y,
        );

        let warn_tick_x =
            bar_track_rect.origin.x + bar_track_rect.size.x * (warn_ms / scale_max_ms).clamp(0.0, 1.0);
        let crit_tick_x =
            bar_track_rect.origin.x + bar_track_rect.size.x * (crit_ms / scale_max_ms).clamp(0.0, 1.0);

        let readout_x = bar_x + bar_col_w + col_gap;
        let readout_rect = Rect::new(readout_x, row_rect.origin.y + 9.0, readout_col_w, 20.0);

        let status_x = readout_x + readout_col_w + col_gap;
        let status_badge_rect = Rect::new(status_x, row_rect.origin.y + 9.0, status_col_w, 20.0);

        rows.push(LatencyNodeRowLayout {
            node_id: node.id,
            depth: node.depth,
            has_children,
            row_rect,
            expand_button_rect,
            label_rect,
            kind_badge_rect,
            bar_track_rect,
            own_fill_rect,
            comp_fill_rect,
            warn_tick_x,
            crit_tick_x,
            readout_rect,
            status_badge_rect,
        });
    }

    LatencyTreeHudLayout {
        root_rect,
        header_rect,
        total_comp_badge_rect,
        max_path_badge_rect,
        alert_banner_rect,
        toolbar_rect,
        warning_only_button_rect,
        unit_button_rect,
        theme_button_rect,
        list_card_rect,
        table_header_rect,
        footer_rect,
        scale_max_ms,
        rows,
    }
}

#[must_use]
pub fn hit_test_latency_tree_hud(
    state: &LatencyTreeHudState,
    width: f32,
    height: f32,
    x: f32,
    y: f32,
) -> Option<LatencyTreeHudAction> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let layout = compute_latency_tree_hud_layout(state, width, height);
    if point_in_rect(layout.warning_only_button_rect, x, y) {
        return Some(LatencyTreeHudAction::ToggleWarningOnly);
    }
    if point_in_rect(layout.unit_button_rect, x, y) {
        return Some(LatencyTreeHudAction::ToggleUnit);
    }
    if point_in_rect(layout.theme_button_rect, x, y) {
        return Some(LatencyTreeHudAction::CycleTheme);
    }
    for row in &layout.rows {
        if let Some(expand_rect) = row.expand_button_rect
            && point_in_rect(expand_rect, x, y)
        {
            return Some(LatencyTreeHudAction::ToggleExpand(row.node_id));
        }
        if point_in_rect(row.row_rect, x, y) {
            return Some(LatencyTreeHudAction::SelectNode(row.node_id));
        }
    }
    None
}

fn severity_colors(
    severity: LatencySeverity,
    bypassed: bool,
    tokens: &StudioThemeTokens,
) -> (Rgba8, Rgba8, Rgba8) {
    if bypassed {
        return (
            tokens.surface.overlay,
            tokens.border.control_border,
            tokens.text.disabled,
        );
    }
    match severity {
        LatencySeverity::Normal => (
            tokens.status.success_soft,
            tokens.status.success,
            tokens.status.success,
        ),
        LatencySeverity::Warning => (
            tokens.status.warning_soft,
            tokens.status.warning,
            tokens.status.warning,
        ),
        LatencySeverity::Critical => (
            tokens.status.error_soft,
            tokens.status.error,
            tokens.status.error,
        ),
    }
}

fn push_solid_rect(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    radii: [f32; 4],
    fill: Rgba8,
    stroke: Rgba8,
    stroke_width: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii,
        fill: to_draw2d(fill),
        stroke: to_draw2d(stroke),
        stroke_width,
        opacity: 1.0,
    });
}

fn push_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    fill: Rgba8,
    stroke: Rgba8,
    text_color: Rgba8,
    font_size: f32,
) {
    push_solid_rect(cmds, rect, [5.0; 4], fill, stroke, 1.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + ((rect.size.y - font_size - 2.0) * 0.5).max(2.0),
            (rect.size.x - 12.0).max(12.0),
            font_size + 4.0,
        ),
        label,
        font_size,
        to_draw2d(text_color),
    ));
}

#[must_use]
pub fn render_latency_tree_hud_commands(
    state: &LatencyTreeHudState,
    tokens: &StudioThemeTokens,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let layout = compute_latency_tree_hud_layout(state, width, height);
    let summary = state.summary();
    let sr = state.safe_sample_rate();
    let mut cmds = Vec::with_capacity(224);

    push_solid_rect(
        &mut cmds,
        layout.root_rect,
        [0.0; 4],
        tokens.surface.canvas,
        tokens.surface.canvas,
        0.0,
    );

    push_solid_rect(
        &mut cmds,
        layout.header_rect,
        [8.0; 4],
        tokens.surface.card,
        tokens.border.subtle,
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 14.0,
            layout.header_rect.origin.y + 9.0,
            240.0,
            18.0,
        ),
        COPY_PANEL_TITLE,
        14.0,
        to_draw2d(tokens.text.primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 14.0,
            layout.header_rect.origin.y + 29.0,
            (layout.max_path_badge_rect.origin.x - layout.header_rect.origin.x - 20.0).max(120.0),
            16.0,
        ),
        COPY_PANEL_SUBTITLE,
        11.0,
        to_draw2d(tokens.text.secondary),
    ));

    push_solid_rect(
        &mut cmds,
        layout.max_path_badge_rect,
        [6.0; 4],
        tokens.lcd.background,
        tokens.lcd.border,
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.max_path_badge_rect.origin.x + 8.0,
            layout.max_path_badge_rect.origin.y + 4.0,
            layout.max_path_badge_rect.size.x - 16.0,
            13.0,
        ),
        COPY_BADGE_MAX_PATH_LABEL,
        10.0,
        to_draw2d(tokens.lcd.secondary_label),
    ));
    let max_path_text = match state.unit {
        LatencyDisplayUnit::Milliseconds => format_ms(summary.max_path_ms),
        LatencyDisplayUnit::Samples => format_samples(summary.max_path_samples),
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.max_path_badge_rect.origin.x + 8.0,
            layout.max_path_badge_rect.origin.y + 18.0,
            layout.max_path_badge_rect.size.x - 16.0,
            16.0,
        ),
        max_path_text,
        12.0,
        to_draw2d(tokens.lcd.primary_digits),
    ));

    let total_severity = if summary.critical_count > 0 {
        LatencySeverity::Critical
    } else if summary.warning_count > 0 {
        LatencySeverity::Warning
    } else {
        LatencySeverity::Normal
    };
    let (badge_bg, badge_stroke, badge_fg) = severity_colors(total_severity, false, tokens);
    push_solid_rect(
        &mut cmds,
        layout.total_comp_badge_rect,
        [6.0; 4],
        badge_bg,
        badge_stroke,
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.total_comp_badge_rect.origin.x + 8.0,
            layout.total_comp_badge_rect.origin.y + 4.0,
            layout.total_comp_badge_rect.size.x - 16.0,
            13.0,
        ),
        COPY_BADGE_TOTAL_COMP_LABEL,
        10.0,
        to_draw2d(tokens.text.secondary),
    ));
    let total_comp_text = match state.unit {
        LatencyDisplayUnit::Milliseconds => format_ms(summary.total_compensation_ms),
        LatencyDisplayUnit::Samples => format_samples(summary.total_compensation_samples),
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.total_comp_badge_rect.origin.x + 8.0,
            layout.total_comp_badge_rect.origin.y + 18.0,
            layout.total_comp_badge_rect.size.x - 16.0,
            16.0,
        ),
        total_comp_text,
        12.0,
        to_draw2d(badge_fg),
    ));

    let (alert_bg, alert_stroke, alert_fg) = severity_colors(total_severity, false, tokens);
    push_solid_rect(
        &mut cmds,
        layout.alert_banner_rect,
        [6.0; 4],
        alert_bg,
        alert_stroke,
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.alert_banner_rect.origin.x + 12.0,
            layout.alert_banner_rect.origin.y + 7.0,
            (layout.alert_banner_rect.size.x - 24.0).max(160.0),
            16.0,
        ),
        format_alert_message(summary.warning_count, summary.critical_count),
        11.0,
        to_draw2d(alert_fg),
    ));

    push_solid_rect(
        &mut cmds,
        layout.toolbar_rect,
        [6.0; 4],
        tokens.surface.card,
        tokens.border.subtle,
        1.0,
    );
    let summary_chips = [
        (COPY_SUMMARY_NODES, summary.total_nodes, tokens.text.primary),
        (
            COPY_SUMMARY_OVER_THRESHOLD,
            summary.over_threshold_count,
            if summary.over_threshold_count > 0 {
                tokens.status.warning
            } else {
                tokens.status.success
            },
        ),
        (
            COPY_SUMMARY_WARNING,
            summary.warning_count,
            tokens.status.warning,
        ),
        (
            COPY_SUMMARY_CRITICAL,
            summary.critical_count,
            tokens.status.error,
        ),
    ];
    let mut chip_x = layout.toolbar_rect.origin.x + 12.0;
    let chip_limit = layout.warning_only_button_rect.origin.x - 10.0;
    for (label, count, color) in summary_chips {
        if chip_x + 68.0 > chip_limit {
            break;
        }
        cmds.push(Draw2dCommand::text(
            Rect::new(chip_x, layout.toolbar_rect.origin.y + 11.0, 66.0, 16.0),
            format_count_label(label, count),
            11.0,
            to_draw2d(color),
        ));
        chip_x += 70.0;
    }

    push_button(
        &mut cmds,
        layout.warning_only_button_rect,
        if state.warning_only {
            COPY_BTN_WARNING_ONLY_ON
        } else {
            COPY_BTN_WARNING_ONLY_OFF
        },
        if state.warning_only {
            tokens.accent.primary
        } else {
            tokens.surface.overlay
        },
        if state.warning_only {
            tokens.accent.selection_border
        } else {
            tokens.border.control_border
        },
        if state.warning_only {
            tokens.text.on_accent
        } else {
            tokens.text.primary
        },
        11.0,
    );
    push_button(
        &mut cmds,
        layout.unit_button_rect,
        match state.unit {
            LatencyDisplayUnit::Milliseconds => COPY_BTN_UNIT_TO_SAMPLES,
            LatencyDisplayUnit::Samples => COPY_BTN_UNIT_TO_MS,
        },
        tokens.surface.overlay,
        tokens.border.control_border,
        tokens.text.primary,
        11.0,
    );
    push_button(
        &mut cmds,
        layout.theme_button_rect,
        format!("{COPY_BTN_CYCLE_THEME}·{}", theme_label_zh(state.theme_id)).as_str(),
        tokens.surface.overlay,
        tokens.border.control_border,
        tokens.text.primary,
        10.0,
    );

    push_solid_rect(
        &mut cmds,
        layout.list_card_rect,
        [8.0; 4],
        tokens.surface.card,
        tokens.border.subtle,
        1.0,
    );
    push_solid_rect(
        &mut cmds,
        layout.table_header_rect,
        [4.0; 4],
        tokens.surface.panel,
        tokens.border.divider,
        1.0,
    );

    let th_y = layout.table_header_rect.origin.y + 6.0;
    let th_w = layout.table_header_rect.size.x;
    let node_col_w = (th_w * 0.31).clamp(170.0, 290.0);
    let kind_col_w = 56.0;
    let status_col_w = 58.0;
    let readout_col_w = 96.0;
    let col_gap = 8.0;
    let bar_col_w =
        (th_w - node_col_w - kind_col_w - status_col_w - readout_col_w - col_gap * 4.0).max(110.0);
    let th_x0 = layout.table_header_rect.origin.x;

    cmds.push(Draw2dCommand::text(
        Rect::new(th_x0 + 8.0, th_y, node_col_w - 8.0, 14.0),
        COPY_COL_NODE,
        11.0,
        to_draw2d(tokens.text.secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(th_x0 + node_col_w + col_gap, th_y, kind_col_w, 14.0),
        COPY_COL_KIND,
        11.0,
        to_draw2d(tokens.text.secondary),
    ));
    let bar_col_x = th_x0 + node_col_w + col_gap + kind_col_w + col_gap;
    cmds.push(Draw2dCommand::text(
        Rect::new(bar_col_x, th_y, bar_col_w, 14.0),
        COPY_COL_BAR,
        11.0,
        to_draw2d(tokens.text.secondary),
    ));
    let readout_col_x = bar_col_x + bar_col_w + col_gap;
    cmds.push(Draw2dCommand::text(
        Rect::new(readout_col_x, th_y, readout_col_w, 14.0),
        COPY_COL_READOUT,
        11.0,
        to_draw2d(tokens.text.secondary),
    ));
    let status_col_x = readout_col_x + readout_col_w + col_gap;
    cmds.push(Draw2dCommand::text(
        Rect::new(status_col_x, th_y, status_col_w, 14.0),
        COPY_COL_STATUS,
        11.0,
        to_draw2d(tokens.text.secondary),
    ));

    if layout.rows.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.list_card_rect.origin.x + 16.0,
                layout.table_header_rect.origin.y + layout.table_header_rect.size.y + 24.0,
                (layout.list_card_rect.size.x - 32.0).max(160.0),
                18.0,
            ),
            COPY_EMPTY_LIST,
            12.0,
            to_draw2d(tokens.text.disabled),
        ));
    } else {
        for row_layout in &layout.rows {
            if let Some(node) = state.nodes.iter().find(|n| n.id == row_layout.node_id) {
                let is_selected = state.selected_node_id == Some(node.id);
                let severity = state.classify_node(node);
                let (sev_bg, sev_stroke, sev_fg) =
                    severity_colors(severity, node.bypassed, tokens);

                push_solid_rect(
                    &mut cmds,
                    row_layout.row_rect,
                    [5.0; 4],
                    if is_selected {
                        tokens.accent.selection_fill
                    } else {
                        tokens.surface.panel
                    },
                    if is_selected {
                        tokens.accent.selection_border
                    } else {
                        tokens.border.subtle
                    },
                    if is_selected { 1.5 } else { 1.0 },
                );

                if row_layout.depth > 0 {
                    let conn_x =
                        row_layout.row_rect.origin.x + 4.0 + ((row_layout.depth - 1).min(4) as f32) * DEPTH_INDENT_PX + 8.0;
                    push_solid_rect(
                        &mut cmds,
                        Rect::new(conn_x, row_layout.row_rect.origin.y, 1.5, row_layout.row_rect.size.y),
                        [0.0; 4],
                        tokens.border.divider,
                        tokens.border.divider,
                        0.0,
                    );
                    push_solid_rect(
                        &mut cmds,
                        Rect::new(conn_x, row_layout.row_rect.origin.y + row_layout.row_rect.size.y * 0.5, 10.0, 1.5),
                        [0.0; 4],
                        tokens.border.divider,
                        tokens.border.divider,
                        0.0,
                    );
                }

                if let Some(expand_rect) = row_layout.expand_button_rect {
                    push_button(
                        &mut cmds,
                        expand_rect,
                        if node.expanded {
                            COPY_EXPAND_OPEN
                        } else {
                            COPY_EXPAND_CLOSED
                        },
                        tokens.surface.overlay,
                        tokens.border.control_border,
                        tokens.text.secondary,
                        10.0,
                    );
                }

                cmds.push(Draw2dCommand::text(
                    row_layout.label_rect,
                    node.label.as_str(),
                    12.0,
                    to_draw2d(if node.bypassed {
                        tokens.text.disabled
                    } else {
                        tokens.text.primary
                    }),
                ));

                push_solid_rect(
                    &mut cmds,
                    row_layout.kind_badge_rect,
                    [4.0; 4],
                    tokens.surface.overlay,
                    tokens.border.control_border,
                    1.0,
                );
                cmds.push(Draw2dCommand::text(
                    Rect::new(
                        row_layout.kind_badge_rect.origin.x + 6.0,
                        row_layout.kind_badge_rect.origin.y + 4.0,
                        row_layout.kind_badge_rect.size.x - 10.0,
                        12.0,
                    ),
                    node.kind.label_zh(),
                    10.0,
                    to_draw2d(tokens.text.secondary),
                ));

                push_solid_rect(
                    &mut cmds,
                    row_layout.bar_track_rect,
                    [4.0; 4],
                    tokens.acoustic_meter.track_bg,
                    tokens.border.subtle,
                    1.0,
                );

                let own_color = if node.bypassed {
                    tokens.text.disabled
                } else {
                    match severity {
                        LatencySeverity::Normal => tokens.accent.primary,
                        LatencySeverity::Warning => tokens.status.warning,
                        LatencySeverity::Critical => tokens.status.error,
                    }
                };
                if row_layout.own_fill_rect.size.x > 0.5 {
                    push_solid_rect(
                        &mut cmds,
                        row_layout.own_fill_rect,
                        [4.0; 4],
                        own_color,
                        own_color,
                        0.0,
                    );
                }
                if row_layout.comp_fill_rect.size.x > 0.5 {
                    push_solid_rect(
                        &mut cmds,
                        row_layout.comp_fill_rect,
                        [3.0; 4],
                        tokens.status.collab_diff,
                        tokens.status.collab_diff,
                        0.0,
                    );
                }

                push_solid_rect(
                    &mut cmds,
                    Rect::new(
                        row_layout.warn_tick_x,
                        row_layout.bar_track_rect.origin.y - 2.0,
                        1.5,
                        row_layout.bar_track_rect.size.y + 4.0,
                    ),
                    [0.0; 4],
                    tokens.status.warning,
                    tokens.status.warning,
                    0.0,
                );
                push_solid_rect(
                    &mut cmds,
                    Rect::new(
                        row_layout.crit_tick_x,
                        row_layout.bar_track_rect.origin.y - 2.0,
                        1.5,
                        row_layout.bar_track_rect.size.y + 4.0,
                    ),
                    [0.0; 4],
                    tokens.status.error,
                    tokens.status.error,
                    0.0,
                );

                let readout_text = match state.unit {
                    LatencyDisplayUnit::Milliseconds => format_ms(node.path_latency_ms(sr)),
                    LatencyDisplayUnit::Samples => format_samples(node.path_latency_samples),
                };
                cmds.push(Draw2dCommand::text(
                    row_layout.readout_rect,
                    readout_text,
                    11.0,
                    to_draw2d(if node.bypassed {
                        tokens.text.disabled
                    } else {
                        tokens.text.primary
                    }),
                ));

                push_solid_rect(
                    &mut cmds,
                    row_layout.status_badge_rect,
                    [4.0; 4],
                    sev_bg,
                    sev_stroke,
                    1.0,
                );
                cmds.push(Draw2dCommand::text(
                    Rect::new(
                        row_layout.status_badge_rect.origin.x + 8.0,
                        row_layout.status_badge_rect.origin.y + 4.0,
                        row_layout.status_badge_rect.size.x - 12.0,
                        12.0,
                    ),
                    if node.bypassed {
                        COPY_STATUS_BYPASSED
                    } else {
                        severity.label_zh()
                    },
                    10.0,
                    to_draw2d(sev_fg),
                ));
            }
        }
    }

    push_solid_rect(
        &mut cmds,
        layout.footer_rect,
        [5.0; 4],
        tokens.surface.card,
        tokens.border.subtle,
        1.0,
    );
    let legend_items = [
        (COPY_LEGEND_OWN, tokens.accent.primary),
        (COPY_LEGEND_COMP, tokens.status.collab_diff),
        (COPY_LEGEND_WARN_LINE, tokens.status.warning),
        (COPY_LEGEND_CRIT_LINE, tokens.status.error),
    ];
    let mut lx = layout.footer_rect.origin.x + 12.0;
    let ly = layout.footer_rect.origin.y + 6.0;
    for (label, color) in legend_items {
        push_solid_rect(
            &mut cmds,
            Rect::new(lx, ly + 2.0, 10.0, 10.0),
            [2.0; 4],
            color,
            color,
            0.0,
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(lx + 14.0, ly, 58.0, 14.0),
            label,
            10.0,
            to_draw2d(tokens.text.secondary),
        ));
        lx += 78.0;
    }
    cmds.push(Draw2dCommand::text(
        Rect::new(
            (layout.footer_rect.origin.x + layout.footer_rect.size.x - 140.0).max(lx + 8.0),
            ly,
            128.0,
            14.0,
        ),
        format_sample_rate(sr),
        10.0,
        to_draw2d(tokens.text.secondary),
    ));

    cmds.truncate(MAX_LATENCY_TREE_HUD_COMMANDS);
    cmds
}

#[must_use]
pub fn render_latency_tree_hud_for_theme(
    state: &LatencyTreeHudState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let tokens = StudioThemeTokens::for_theme(state.theme_id);
    render_latency_tree_hud_commands(state, tokens, width, height)
}

pub fn build_latency_tree_hud_view(
    state: &LatencyTreeHudState,
    width: f32,
    height: f32,
    view: &mut ViewBuilder<'_>,
) {
    let tokens = StudioThemeTokens::for_theme(state.theme_id);
    let panel_w = if width.is_finite() {
        width.max(MIN_VIEW_WIDTH)
    } else {
        MIN_VIEW_WIDTH
    };
    let panel_h = if height.is_finite() {
        height.max(MIN_VIEW_HEIGHT)
    } else {
        MIN_VIEW_HEIGHT
    };
    let canvas_w = (panel_w - 16.0).max(MIN_VIEW_WIDTH - 16.0);
    let canvas_h = (panel_h - 46.0).max(MIN_VIEW_HEIGHT - 46.0);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(panel_w))
        .height(Dim::px(panel_h))
        .fill_rgba(tokens.surface.panel.to_rgba_array())
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .gap(6.0);

    view.container(KEY_LATENCY_TREE_HUD_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(tokens.surface.card.to_rgba_array())
            .padding(Edges::ltrb(10.0, 5.0, 10.0, 5.0))
            .gap(10.0);
        root.container(KEY_LATENCY_TREE_HUD_HEADER, header_desc, |header| {
            header.text(
                hud_key("daw_latency_tree_hud_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(14.0),
            );
            header.text(
                hud_key("daw_latency_tree_hud_subtitle"),
                COPY_PANEL_SUBTITLE,
                TextStyle::sized(11.0),
            );
        });

        let commands = render_latency_tree_hud_commands(state, tokens, canvas_w, canvas_h);
        root.canvas_draw_list(
            KEY_LATENCY_TREE_HUD_CANVAS,
            Some(Vec2::new(canvas_w, canvas_h)),
            commands,
        );
        root.declare_semantic(
            KEY_LATENCY_TREE_HUD_CANVAS,
            Role::Region,
            COPY_ACC_PANEL_CANVAS,
        );
        root.declare_semantic(
            KEY_LATENCY_TREE_HUD_ROOT,
            Role::Group,
            COPY_ACC_PANEL_ROOT,
        );
    });
}
