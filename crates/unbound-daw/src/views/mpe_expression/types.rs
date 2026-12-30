use unbound_daw_core::id::NoteId;
use unbound_daw_core::mpe_expression::{ExpressionLaneKind, MpeZoneConfig, VelocityRampCurve};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

pub const fn mpe_expr_key(name: &str) -> u64 {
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

pub const fn indexed_mpe_expr_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64)
        .wrapping_add(1)
        .wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

pub const KEY_MPE_ROOT: u64 = mpe_expr_key("daw_mpe_expr_root");
pub const KEY_MPE_HEADER: u64 = mpe_expr_key("daw_mpe_expr_header");
pub const KEY_MPE_TOOLBAR: u64 = mpe_expr_key("daw_mpe_expr_toolbar");
pub const KEY_MPE_SHAPING_BAR: u64 = mpe_expr_key("daw_mpe_expr_shaping_bar");
pub const KEY_MPE_CANVAS: u64 = mpe_expr_key("daw_mpe_expr_canvas");
pub const KEY_MPE_INSPECTOR: u64 = mpe_expr_key("daw_mpe_expr_inspector");
pub const KEY_MPE_UNDO_BTN: u64 = mpe_expr_key("daw_mpe_expr_undo_btn");
pub const KEY_MPE_REDO_BTN: u64 = mpe_expr_key("daw_mpe_expr_redo_btn");
pub const KEY_MPE_INLINE_TOGGLE_BTN: u64 = mpe_expr_key("daw_mpe_expr_inline_toggle_btn");
pub const KEY_MPE_CRESCENDO_BTN: u64 = mpe_expr_key("daw_mpe_expr_crescendo_btn");
pub const KEY_MPE_DECRESCENDO_BTN: u64 = mpe_expr_key("daw_mpe_expr_decrescendo_btn");
pub const KEY_MPE_BRUSH_APPLY_BTN: u64 = mpe_expr_key("daw_mpe_expr_brush_apply_btn");
pub const KEY_MPE_COMPRESS_BTN: u64 = mpe_expr_key("daw_mpe_expr_compress_btn");
pub const KEY_MPE_EXPAND_BTN: u64 = mpe_expr_key("daw_mpe_expr_expand_btn");
pub const KEY_MPE_RANDOMIZE_BTN: u64 = mpe_expr_key("daw_mpe_expr_randomize_btn");
pub const KEY_MPE_ZONE_SINGLE_BTN: u64 = mpe_expr_key("daw_mpe_expr_zone_single_btn");
pub const KEY_MPE_ZONE_SPLIT_BTN: u64 = mpe_expr_key("daw_mpe_expr_zone_split_btn");

pub const KEY_MPE_TOOL_BTN_BASE: u64 = mpe_expr_key("daw_mpe_expr_tool_btn");
pub const KEY_MPE_RAMP_BTN_BASE: u64 = mpe_expr_key("daw_mpe_expr_ramp_btn");
pub const KEY_MPE_NOTE_BTN_BASE: u64 = mpe_expr_key("daw_mpe_expr_note_btn");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MpeWorkbenchTool {
    PitchCurve,
    SlideCurve,
    PressureCurve,
    VelocityBrush,
    VelocityRamp,
    VelocityDynamics,
}

impl MpeWorkbenchTool {
    pub const ALL: [Self; 6] = [
        Self::PitchCurve,
        Self::SlideCurve,
        Self::PressureCurve,
        Self::VelocityBrush,
        Self::VelocityRamp,
        Self::VelocityDynamics,
    ];
}

#[derive(Debug, Clone, PartialEq)]
pub enum MpeWorkbenchAction {
    SelectTool(MpeWorkbenchTool),
    SelectActiveLane(ExpressionLaneKind),
    SelectNote(NoteId),
    ToggleInlinePitchOverlay,
    SetRampCurve(VelocityRampCurve),
    ApplyCrescendoRamp,
    ApplyDecrescendoRamp,
    ApplyPreviewBrushStroke,
    ApplyVelocityCompression,
    ApplyVelocityExpansion,
    ApplyVelocityRandomize,
    SetZoneConfig(MpeZoneConfig),
    Undo,
    Redo,
    SetTheme(ThemeKind),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MpeViewportMetrics {
    pub width_px: f32,
    pub height_px: f32,
    pub scale_factor: f32,
    pub inspector_width_px: f32,
    pub canvas_size: Vec2,
    pub compact: bool,
}

impl MpeViewportMetrics {
    pub fn from_viewport(width_px: f32, height_px: f32, scale_factor: f32) -> Self {
        let w = width_px.max(640.0);
        let h = height_px.max(480.0);
        let compact = w < 1120.0;
        let inspector_width_px = if compact { 250.0 } else { 290.0 };
        let horizontal_padding = 28.0;
        let chrome_height = if compact { 126.0 } else { 132.0 };
        let canvas_w = (w - inspector_width_px - horizontal_padding).max(320.0);
        let canvas_h = (h - chrome_height).max(320.0);
        Self {
            width_px: w,
            height_px: h,
            scale_factor: scale_factor.clamp(1.0, 3.0),
            inspector_width_px,
            canvas_size: Vec2::new(canvas_w, canvas_h),
            compact,
        }
    }
}
