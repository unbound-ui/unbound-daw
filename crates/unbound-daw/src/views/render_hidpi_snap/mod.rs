pub mod auditor;
pub mod baseline;
pub mod copy;
pub mod preview_view;
pub mod scale;
pub mod snapper;

pub use auditor::{
    AlignmentViolation, AlignmentViolationKind, DEFAULT_PHYSICAL_TOLERANCE_PX,
    HiDpiAlignmentAuditor, HiDpiAuditReport, PanShimmerReport,
};
pub use baseline::{
    AlignedTextLayout, BaselineAligner, MAX_FONT_PHYSICAL_PX, MIN_FONT_PHYSICAL_PX, TextAnchorKind,
};
pub use copy::{UI_COPY_CATALOG, format_audit_summary, format_scale_badge, preset_display_label};
pub use preview_view::{
    RenderHiDpiPreviewState, build_hidpi_snap_preview_commands, build_render_hidpi_preview_panel,
};
pub use scale::{
    DEFAULT_SCALE_FACTOR, HiDpiPreset, HiDpiScaleContext, HiDpiScaleError, MAX_SCALE_FACTOR,
    MIN_SCALE_FACTOR,
};
pub use snapper::{
    MAX_PHYSICAL_STROKE_PX, MIN_PHYSICAL_STROKE_PX, PixelSnapper, SnappedLine, SnappedRect,
    SnappedStroke,
};

#[cfg(test)]
mod tests;
