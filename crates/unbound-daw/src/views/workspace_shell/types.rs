use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_ui::math::Rect;
use unbound_ui::theme::ThemeKind;

pub const LEFT_BROWSER_MIN_WIDTH_PX: f32 = 200.0;
pub const LEFT_BROWSER_MAX_WIDTH_PX: f32 = 360.0;
pub const LEFT_BROWSER_DEFAULT_WIDTH_PX: f32 = 256.0;

pub const RIGHT_INSPECTOR_MIN_WIDTH_PX: f32 = 220.0;
pub const RIGHT_INSPECTOR_MAX_WIDTH_PX: f32 = 380.0;
pub const RIGHT_INSPECTOR_DEFAULT_WIDTH_PX: f32 = 276.0;

pub const CENTER_MAIN_MIN_WIDTH_PX: f32 = 420.0;
pub const CENTER_MAIN_MIN_HEIGHT_PX: f32 = 160.0;

pub const BOTTOM_DRAWER_MIN_HEIGHT_PX: f32 = 150.0;
pub const BOTTOM_DRAWER_MAX_HEIGHT_PX: f32 = 460.0;
pub const BOTTOM_DRAWER_DEFAULT_HEIGHT_PX: f32 = 240.0;
pub const BOTTOM_DRAWER_COLLAPSED_HEIGHT_PX: f32 = 36.0;

pub const TOP_TOOLBAR_HEIGHT_PX: f32 = 38.0;
pub const STATUS_STRIP_HEIGHT_PX: f32 = 26.0;
pub const SPLITTER_THICKNESS_PX: f32 = 6.0;
pub const SHELL_OUTER_PADDING_PX: f32 = 6.0;

pub const fn workspace_shell_key(name: &str) -> u64 {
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

pub const fn indexed_shell_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64).wrapping_add(1).wrapping_mul(0x9e37_79b9))
}

pub const KEY_WORKSPACE_SHELL_ROOT: u64 = workspace_shell_key("ws_shell_root");
pub const KEY_WORKSPACE_TOP_BAR: u64 = workspace_shell_key("ws_shell_top_bar");
pub const KEY_WORKSPACE_PRESET_BAR: u64 = workspace_shell_key("ws_shell_preset_bar");
pub const KEY_WORKSPACE_PRESET_BTN_BASE: u64 = workspace_shell_key("ws_shell_preset_btn");
pub const KEY_WORKSPACE_RESET_LAYOUT_BTN: u64 = workspace_shell_key("ws_shell_reset_layout_btn");
pub const KEY_WORKSPACE_TOGGLE_LEFT_BTN: u64 = workspace_shell_key("ws_shell_toggle_left_btn");
pub const KEY_WORKSPACE_TOGGLE_RIGHT_BTN: u64 = workspace_shell_key("ws_shell_toggle_right_btn");
pub const KEY_WORKSPACE_TOGGLE_BOTTOM_BTN: u64 = workspace_shell_key("ws_shell_toggle_bottom_btn");
pub const KEY_WORKSPACE_MAIN_ROW: u64 = workspace_shell_key("ws_shell_main_row");
pub const KEY_WORKSPACE_CENTER_COL: u64 = workspace_shell_key("ws_shell_center_col");
pub const KEY_WORKSPACE_CENTER_SLOT: u64 = workspace_shell_key("ws_shell_center_slot");
pub const KEY_WORKSPACE_BOTTOM_DRAWER: u64 = workspace_shell_key("ws_shell_bottom_drawer");
pub const KEY_WORKSPACE_BOTTOM_NAV: u64 = workspace_shell_key("ws_shell_bottom_nav");
pub const KEY_WORKSPACE_BOTTOM_GROUP_BASE: u64 = workspace_shell_key("ws_shell_bottom_group");
pub const KEY_WORKSPACE_BOTTOM_SLOT: u64 = workspace_shell_key("ws_shell_bottom_slot");
pub const KEY_WORKSPACE_STATUS_STRIP: u64 = workspace_shell_key("ws_shell_status_strip");

pub const KEY_SPLITTER_LEFT: u64 = workspace_shell_key("ws_shell_splitter_left");
pub const KEY_SPLITTER_RIGHT: u64 = workspace_shell_key("ws_shell_splitter_right");
pub const KEY_SPLITTER_BOTTOM: u64 = workspace_shell_key("ws_shell_splitter_bottom");

pub const KEY_BROWSER_PANE: u64 = workspace_shell_key("ws_shell_browser_pane");
pub const KEY_BROWSER_CATEGORY_TABS: u64 = workspace_shell_key("ws_shell_browser_cat_tabs");
pub const KEY_BROWSER_CATEGORY_BTN_BASE: u64 = workspace_shell_key("ws_shell_browser_cat_btn");
pub const KEY_BROWSER_FILTER_BAR: u64 = workspace_shell_key("ws_shell_browser_filter_bar");
pub const KEY_BROWSER_FILTER_INPUT: u64 = workspace_shell_key("ws_shell_browser_filter_input");
pub const KEY_BROWSER_FILTER_CLEAR_BTN: u64 = workspace_shell_key("ws_shell_browser_filter_clear");
pub const KEY_BROWSER_LIST_SCROLL: u64 = workspace_shell_key("ws_shell_browser_list_scroll");
pub const KEY_BROWSER_ITEM_ROW_BASE: u64 = workspace_shell_key("ws_shell_browser_item_row");
pub const KEY_BROWSER_ITEM_ACTIVATE_BASE: u64 = workspace_shell_key("ws_shell_browser_item_act");

pub const KEY_INSPECTOR_PANE: u64 = workspace_shell_key("ws_shell_inspector_pane");
pub const KEY_INSPECTOR_SCROLL: u64 = workspace_shell_key("ws_shell_inspector_scroll");
pub const KEY_INSPECTOR_MODE_SWITCH: u64 = workspace_shell_key("ws_shell_inspector_mode_switch");
pub const KEY_INSPECTOR_TRACK_CARD: u64 = workspace_shell_key("ws_shell_inspector_track_card");
pub const KEY_INSPECTOR_TRACK_COLOR_CANVAS: u64 = workspace_shell_key("ws_shell_inspector_color");
pub const KEY_INSPECTOR_TRACK_MUTE_BTN: u64 = workspace_shell_key("ws_shell_inspector_mute");
pub const KEY_INSPECTOR_TRACK_SOLO_BTN: u64 = workspace_shell_key("ws_shell_inspector_solo");
pub const KEY_INSPECTOR_TRACK_FREEZE_BTN: u64 = workspace_shell_key("ws_shell_inspector_freeze");
pub const KEY_INSPECTOR_CLIP_CARD: u64 = workspace_shell_key("ws_shell_inspector_clip_card");
pub const KEY_INSPECTOR_CLIP_ELASTIC_BTN: u64 = workspace_shell_key("ws_shell_inspector_elastic");
pub const KEY_INSPECTOR_CLIP_TRANSPOSE_DOWN_BTN: u64 =
    workspace_shell_key("ws_shell_inspector_tr_down");
pub const KEY_INSPECTOR_CLIP_TRANSPOSE_UP_BTN: u64 =
    workspace_shell_key("ws_shell_inspector_tr_up");
pub const KEY_INSPECTOR_METER_CARD: u64 = workspace_shell_key("ws_shell_inspector_meter_card");
pub const KEY_INSPECTOR_METER_CANVAS: u64 = workspace_shell_key("ws_shell_inspector_meter_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceLayoutPreset {
    #[default]
    DefaultArrangement,
    FocusedMixing,
    SoundDesign,
    MinimalArrange,
}

impl WorkspaceLayoutPreset {
    pub const ALL: [Self; 4] = [
        Self::DefaultArrangement,
        Self::FocusedMixing,
        Self::SoundDesign,
        Self::MinimalArrange,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BottomDrawerGroup {
    #[default]
    Arrangement,
    Mixing,
    SoundDesign,
    Mastering,
    Performance,
}

impl BottomDrawerGroup {
    pub const ALL: [Self; 5] = [
        Self::Arrangement,
        Self::Mixing,
        Self::SoundDesign,
        Self::Mastering,
        Self::Performance,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrowserCategory {
    #[default]
    Presets,
    Instruments,
    AudioAssets,
    EffectChains,
}

impl BrowserCategory {
    pub const ALL: [Self; 4] = [
        Self::Presets,
        Self::Instruments,
        Self::AudioAssets,
        Self::EffectChains,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserItem {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub category: BrowserCategory,
    pub tag: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SplitterAxis {
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SplitterId {
    LeftBrowser,
    RightInspector,
    BottomDrawer,
}

impl SplitterId {
    pub const fn axis(self) -> SplitterAxis {
        match self {
            Self::LeftBrowser | Self::RightInspector => SplitterAxis::Vertical,
            Self::BottomDrawer => SplitterAxis::Horizontal,
        }
    }

    pub const fn widget_key(self) -> u64 {
        match self {
            Self::LeftBrowser => KEY_SPLITTER_LEFT,
            Self::RightInspector => KEY_SPLITTER_RIGHT,
            Self::BottomDrawer => KEY_SPLITTER_BOTTOM,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SplitterVisualState {
    #[default]
    Idle,
    Hovered,
    Dragging,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportSpec {
    pub width_px: f32,
    pub height_px: f32,
    pub scale_factor: f32,
}

impl ViewportSpec {
    pub fn new(width_px: f32, height_px: f32, scale_factor: f32) -> Self {
        let w = if width_px.is_finite() && width_px > 0.0 {
            width_px
        } else {
            1280.0
        };
        let h = if height_px.is_finite() && height_px > 0.0 {
            height_px
        } else {
            800.0
        };
        let s = if scale_factor.is_finite() && scale_factor > 0.0 {
            scale_factor.clamp(1.0, 3.0)
        } else {
            1.0
        };
        Self {
            width_px: w,
            height_px: h,
            scale_factor: s,
        }
    }

    pub fn is_compact(self) -> bool {
        self.width_px <= 1120.0
    }
}

impl Default for ViewportSpec {
    fn default() -> Self {
        Self::new(1280.0, 800.0, 1.5)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaneGeometry {
    pub viewport: ViewportSpec,
    pub top_bar: Rect,
    pub left_browser: Option<Rect>,
    pub left_splitter: Option<Rect>,
    pub center_main: Rect,
    pub bottom_splitter: Option<Rect>,
    pub bottom_drawer: Rect,
    pub right_splitter: Option<Rect>,
    pub right_inspector: Option<Rect>,
    pub status_strip: Rect,
}

impl PaneGeometry {
    pub fn left_width(&self) -> f32 {
        self.left_browser.map_or(0.0, |r| r.width())
    }

    pub fn right_width(&self) -> f32 {
        self.right_inspector.map_or(0.0, |r| r.width())
    }

    pub fn bottom_height(&self) -> f32 {
        self.bottom_drawer.height()
    }

    pub fn has_overlap(&self) -> bool {
        let mut rects = vec![
            self.top_bar,
            self.center_main,
            self.bottom_drawer,
            self.status_strip,
        ];
        if let Some(r) = self.left_browser {
            rects.push(r);
        }
        if let Some(r) = self.left_splitter {
            rects.push(r);
        }
        if let Some(r) = self.bottom_splitter {
            rects.push(r);
        }
        if let Some(r) = self.right_splitter {
            rects.push(r);
        }
        if let Some(r) = self.right_inspector {
            rects.push(r);
        }
        for i in 0..rects.len() {
            for j in (i + 1)..rects.len() {
                if rects_strictly_overlap(rects[i], rects[j]) {
                    return true;
                }
            }
        }
        false
    }

    pub fn fits_within_viewport(&self) -> bool {
        let max_x = self.viewport.width_px + 0.5;
        let max_y = self.viewport.height_px + 0.5;
        let check = |r: Rect| {
            r.origin.x >= -0.5
                && r.origin.y >= -0.5
                && r.width() >= 0.0
                && r.height() >= 0.0
                && (r.origin.x + r.width()) <= max_x
                && (r.origin.y + r.height()) <= max_y
        };
        check(self.top_bar)
            && check(self.center_main)
            && check(self.bottom_drawer)
            && check(self.status_strip)
            && self.left_browser.is_none_or(check)
            && self.left_splitter.is_none_or(check)
            && self.bottom_splitter.is_none_or(check)
            && self.right_splitter.is_none_or(check)
            && self.right_inspector.is_none_or(check)
    }
}

fn rects_strictly_overlap(a: Rect, b: Rect) -> bool {
    let eps = 0.25;
    let x_overlap =
        a.origin.x + a.width() > b.origin.x + eps && b.origin.x + b.width() > a.origin.x + eps;
    let y_overlap =
        a.origin.y + a.height() > b.origin.y + eps && b.origin.y + b.height() > a.origin.y + eps;
    x_overlap && y_overlap
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackInspectorData {
    pub track_id: u64,
    pub name: String,
    pub color_rgba: [u8; 4],
    pub gain_db: f32,
    pub pan: f32,
    pub input_route: String,
    pub output_route: String,
    pub muted: bool,
    pub soloed: bool,
    pub frozen: bool,
}

impl Default for TrackInspectorData {
    fn default() -> Self {
        Self {
            track_id: 1,
            name: "主合成器铺底".to_string(),
            color_rgba: [78, 168, 222, 255],
            gain_db: -2.4,
            pan: 0.0,
            input_route: "立体声输入 1/2".to_string(),
            output_route: "主输出总线".to_string(),
            muted: false,
            soloed: false,
            frozen: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipInspectorData {
    pub clip_id: u64,
    pub name: String,
    pub start_bar: u32,
    pub start_beat: u32,
    pub length_bars: f32,
    pub transpose_semitones: i32,
    pub gain_db: f32,
    pub elastic_stretch_enabled: bool,
}

impl Default for ClipInspectorData {
    fn default() -> Self {
        Self {
            clip_id: 101,
            name: "主旋律片段 1".to_string(),
            start_bar: 1,
            start_beat: 1,
            length_bars: 4.0,
            transpose_semitones: 0,
            gain_db: 0.0,
            elastic_stretch_enabled: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum InspectorContext {
    Track(TrackInspectorData),
    Clip(ClipInspectorData),
}

impl Default for InspectorContext {
    fn default() -> Self {
        Self::Track(TrackInspectorData::default())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeterSummaryData {
    pub left_peak_db: f32,
    pub right_peak_db: f32,
    pub peak_hold_db: f32,
    pub clipping: bool,
}

impl Default for MeterSummaryData {
    fn default() -> Self {
        Self {
            left_peak_db: -11.4,
            right_peak_db: -10.8,
            peak_hold_db: -8.6,
            clipping: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum WorkspaceShellAction {
    ApplyPreset(WorkspaceLayoutPreset),
    ResetDefaultLayout,
    ToggleLeftBrowser,
    ToggleRightInspector,
    ToggleBottomDrawer,
    SelectBottomGroup(BottomDrawerGroup),
    HoverSplitter(Option<SplitterId>),
    BeginSplitterDrag {
        splitter: SplitterId,
        pointer_px: f32,
    },
    UpdateSplitterDrag {
        pointer_px: f32,
        viewport: ViewportSpec,
    },
    EndSplitterDrag,
    DoubleClickResetSplitter(SplitterId),
    SelectBrowserCategory(BrowserCategory),
    SetBrowserFilter(String),
    ClearBrowserFilter,
    SelectBrowserItem(String),
    ActivateBrowserItem(String),
    SwitchInspectorToTrack,
    SwitchInspectorToClip,
    ToggleTrackMute,
    ToggleTrackSolo,
    ToggleTrackFreeze,
    AdjustClipTranspose(i32),
    ToggleClipElasticStretch,
    SetTheme(ThemeKind),
}

#[derive(Debug, Clone, PartialEq)]
pub enum WorkspaceShellEvent {
    PresetApplied(WorkspaceLayoutPreset),
    LayoutResetToDefault,
    BrowserItemActivated {
        id: String,
        category: BrowserCategory,
    },
    BottomGroupSelected(BottomDrawerGroup),
    TrackMuteToggled {
        track_id: u64,
        muted: bool,
    },
    TrackSoloToggled {
        track_id: u64,
        soloed: bool,
    },
    TrackFreezeToggled {
        track_id: u64,
        frozen: bool,
    },
    ClipTransposeChanged {
        clip_id: u64,
        semitones: i32,
    },
    ClipElasticToggled {
        clip_id: u64,
        enabled: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum WorkspaceShellError {
    #[error("无效的拖拽坐标值")]
    InvalidPointerCoordinate,
    #[error("当前未处于分隔条拖拽状态")]
    NoActiveSplitterDrag,
    #[error("未找到指定的素材条目")]
    BrowserItemNotFound(String),
}
