use unbound_daw_core::automation_pro::{
    BeatDivision, FollowClipEdit, FreehandStrokeSample, RangeTransformOp, RhythmModifier,
    StampWaveform,
};
use unbound_daw_core::id::AutomationLaneId;
use unbound_daw_core::timebase::TickRange;
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

pub const fn auto_pro_key(name: &str) -> u64 {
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

pub const fn indexed_auto_pro_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64)
        .wrapping_add(1)
        .wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

pub const KEY_AUTO_PRO_ROOT: u64 = auto_pro_key("daw_auto_pro_root");
pub const KEY_AUTO_PRO_HEADER: u64 = auto_pro_key("daw_auto_pro_header");
pub const KEY_AUTO_PRO_TOOLBAR: u64 = auto_pro_key("daw_auto_pro_toolbar");
pub const KEY_AUTO_PRO_TOOL_BTN_BASE: u64 = auto_pro_key("daw_auto_pro_tool_btn");
pub const KEY_AUTO_PRO_FOLLOW_CLIP_BTN: u64 = auto_pro_key("daw_auto_pro_follow_clip_btn");
pub const KEY_AUTO_PRO_STACK_TOGGLE_BTN: u64 = auto_pro_key("daw_auto_pro_stack_toggle_btn");
pub const KEY_AUTO_PRO_STAMP_BAR: u64 = auto_pro_key("daw_auto_pro_stamp_bar");
pub const KEY_AUTO_PRO_WAVE_BTN_BASE: u64 = auto_pro_key("daw_auto_pro_wave_btn");
pub const KEY_AUTO_PRO_DIV_BTN_BASE: u64 = auto_pro_key("daw_auto_pro_div_btn");
pub const KEY_AUTO_PRO_RHYTHM_BTN_BASE: u64 = auto_pro_key("daw_auto_pro_rhythm_btn");
pub const KEY_AUTO_PRO_DEPTH_DOWN_BTN: u64 = auto_pro_key("daw_auto_pro_depth_down_btn");
pub const KEY_AUTO_PRO_DEPTH_UP_BTN: u64 = auto_pro_key("daw_auto_pro_depth_up_btn");
pub const KEY_AUTO_PRO_STAMP_APPLY_BTN: u64 = auto_pro_key("daw_auto_pro_stamp_apply_btn");
pub const KEY_AUTO_PRO_TOL_DOWN_BTN: u64 = auto_pro_key("daw_auto_pro_tol_down_btn");
pub const KEY_AUTO_PRO_TOL_UP_BTN: u64 = auto_pro_key("daw_auto_pro_tol_up_btn");
pub const KEY_AUTO_PRO_TRANSFORM_BAR: u64 = auto_pro_key("daw_auto_pro_transform_bar");
pub const KEY_AUTO_PRO_TRANSFORM_BTN_BASE: u64 = auto_pro_key("daw_auto_pro_transform_btn");
pub const KEY_AUTO_PRO_COMMIT_PREVIEW_BTN: u64 = auto_pro_key("daw_auto_pro_commit_preview_btn");
pub const KEY_AUTO_PRO_CANCEL_PREVIEW_BTN: u64 = auto_pro_key("daw_auto_pro_cancel_preview_btn");
pub const KEY_AUTO_PRO_SUBLANE_LIST: u64 = auto_pro_key("daw_auto_pro_sublane_list");
pub const KEY_AUTO_PRO_SUBLANE_BTN_BASE: u64 = auto_pro_key("daw_auto_pro_sublane_btn");
pub const KEY_AUTO_PRO_CANVAS: u64 = auto_pro_key("daw_auto_pro_canvas");
pub const KEY_AUTO_PRO_RESET_DEPTH_BTN: u64 = auto_pro_key("daw_auto_pro_reset_depth_btn");
pub const KEY_AUTO_PRO_RESET_TOL_BTN: u64 = auto_pro_key("daw_auto_pro_reset_tol_btn");
pub const KEY_AUTO_PRO_TOOLTIP_OVERLAY: u64 = auto_pro_key("daw_auto_pro_tooltip_overlay");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AutomationDrawTool {
    #[default]
    Select,
    Pencil,
    Bezier,
    SCurve,
    WaveStamp,
    RangeTransform,
}

impl AutomationDrawTool {
    pub const ALL: [Self; 6] = [
        Self::Select,
        Self::Pencil,
        Self::Bezier,
        Self::SCurve,
        Self::WaveStamp,
        Self::RangeTransform,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AutomationProNavKey {
    NextTool,
    PrevTool,
    NudgeUp,
    NudgeDown,
    CommitPreview,
    CancelPreview,
    ToggleFollowClip,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AutomationProAction {
    SelectTool(AutomationDrawTool),
    SetThinningTolerance(f64),
    AdjustThinningTolerance(f64),
    ApplyFreehandStroke(Vec<FreehandStrokeSample>),
    SelectWaveform(StampWaveform),
    SelectDivision(BeatDivision),
    SelectRhythm(RhythmModifier),
    AdjustStampDepth(f64),
    SetStampPhase(f64),
    SetStampFade {
        fade_in: f64,
        fade_out: f64,
    },
    ApplyWaveStamp,
    SetSelectionRange(TickRange),
    PreviewTransform(RangeTransformOp),
    CommitTransformPreview,
    CancelTransformPreview,
    ToggleFollowClip,
    ApplyFollowClip(FollowClipEdit),
    ToggleSublaneStackExpanded,
    SelectActiveSublane(AutomationLaneId),
    ToggleSublaneVisibility(AutomationLaneId),
    HandleNavKey(AutomationProNavKey),
    SetTheme(ThemeKind),
    ResetStampDepth,
    ResetThinningTolerance,
    HoverControl {
        target_key: u64,
        param_name: String,
        formatted_value: String,
        gesture_hint: Option<String>,
    },
    TickTooltip(u64),
    ClearHover,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationProViewportMetrics {
    pub width_px: f32,
    pub height_px: f32,
    pub scale_factor: f32,
    pub compact: bool,
    pub canvas_size: Vec2,
    pub sidebar_width_px: f32,
}

impl AutomationProViewportMetrics {
    pub fn from_viewport(width_px: f32, height_px: f32, scale_factor: f32) -> Self {
        let w = width_px.max(640.0);
        let h = height_px.max(420.0);
        let compact = w < 1080.0;
        let sidebar_width_px = if compact { 180.0 } else { 230.0 };
        let canvas_w = (w - sidebar_width_px - 36.0).max(320.0);
        let canvas_h = (h - 210.0).max(160.0);
        Self {
            width_px: w,
            height_px: h,
            scale_factor: scale_factor.clamp(1.0, 3.0),
            compact,
            canvas_size: Vec2::new(canvas_w, canvas_h),
            sidebar_width_px,
        }
    }
}
