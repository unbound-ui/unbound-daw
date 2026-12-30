use crate::views::scale_viewport_hud_ui::state::{MemoryPressureLevel, TrackStreamStatus};

pub const COPY_ACC_ROOT: &str = "大规模工程流式播放与波形监控面板";
pub const COPY_ACC_CANVAS: &str = "多轨流式状态与内存水位实时画布";
pub const COPY_PANEL_TITLE: &str = "多轨流式播放与波形监控";
pub const COPY_PANEL_SUBTITLE: &str = "实时监测多轨预读命中、流式读取速率、内存水位与波形精度层级";
pub const COPY_CARD_HIT_RATE: &str = "块缓存命中率";
pub const COPY_CARD_BANDWIDTH: &str = "磁盘流式读取速率";
pub const COPY_CARD_ACTIVE_TRACKS: &str = "活跃流式轨道";
pub const COPY_CARD_UNDERRUN: &str = "欠载回退次数";
pub const COPY_SECTION_WATERMARK: &str = "音频流常驻内存水位";
pub const COPY_SECTION_LOD: &str = "波形预览多级精度状态";
pub const COPY_SECTION_MATRIX: &str = "全工程轨道流式状态矩阵";
pub const COPY_WATERMARK_NORMAL: &str = "水位正常";
pub const COPY_WATERMARK_SOFT: &str = "接近上限（自动回收）";
pub const COPY_WATERMARK_HARD: &str = "触及硬上限";
pub const COPY_TRACK_READY: &str = "就绪";
pub const COPY_TRACK_PREFETCHING: &str = "预读中";
pub const COPY_TRACK_UNDERRUN: &str = "欠载";
pub const COPY_TRACK_IDLE: &str = "空闲";
pub const COPY_LOD_TIER_NAMES: [&str; 5] = [
    "超精细视图",
    "细节编辑视图",
    "小节编排视图",
    "段落浏览视图",
    "全曲总览视图",
];

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_CARD_HIT_RATE,
    COPY_CARD_BANDWIDTH,
    COPY_CARD_ACTIVE_TRACKS,
    COPY_CARD_UNDERRUN,
    COPY_SECTION_WATERMARK,
    COPY_SECTION_LOD,
    COPY_SECTION_MATRIX,
    COPY_WATERMARK_NORMAL,
    COPY_WATERMARK_SOFT,
    COPY_WATERMARK_HARD,
    COPY_TRACK_READY,
    COPY_TRACK_PREFETCHING,
    COPY_TRACK_UNDERRUN,
    COPY_TRACK_IDLE,
    COPY_LOD_TIER_NAMES[0],
    COPY_LOD_TIER_NAMES[1],
    COPY_LOD_TIER_NAMES[2],
    COPY_LOD_TIER_NAMES[3],
    COPY_LOD_TIER_NAMES[4],
];

#[must_use]
pub const fn watermark_level_label(level: MemoryPressureLevel) -> &'static str {
    match level {
        MemoryPressureLevel::Normal => COPY_WATERMARK_NORMAL,
        MemoryPressureLevel::SoftExceeded => COPY_WATERMARK_SOFT,
        MemoryPressureLevel::HardLimitReached => COPY_WATERMARK_HARD,
    }
}

#[must_use]
pub const fn track_status_label(status: TrackStreamStatus) -> &'static str {
    match status {
        TrackStreamStatus::Ready => COPY_TRACK_READY,
        TrackStreamStatus::Prefetching => COPY_TRACK_PREFETCHING,
        TrackStreamStatus::Underrun => COPY_TRACK_UNDERRUN,
        TrackStreamStatus::Idle => COPY_TRACK_IDLE,
    }
}

#[must_use]
pub fn format_percent(ratio: f32) -> String {
    let pct = (ratio.clamp(0.0, 1.0) * 100.0).clamp(0.0, 100.0);
    format!("{pct:.1}%")
}

#[must_use]
pub fn format_bandwidth_mb_s(mb_per_sec: f32) -> String {
    let val = if mb_per_sec.is_finite() {
        mb_per_sec.max(0.0)
    } else {
        0.0
    };
    format!("{val:.1} 兆字节/秒")
}

#[must_use]
pub fn format_memory_usage_mib(used_mib: f32, hard_mib: f32) -> String {
    let u = if used_mib.is_finite() {
        used_mib.max(0.0)
    } else {
        0.0
    };
    let h = if hard_mib.is_finite() {
        hard_mib.max(1.0)
    } else {
        256.0
    };
    format!("{u:.1} / {h:.0} 兆字节")
}
