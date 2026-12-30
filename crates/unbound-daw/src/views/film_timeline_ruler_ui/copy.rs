use unbound_daw_core::film_hitpoint_solver::HitPointImportance;
use unbound_daw_core::film_timecode::{FilmFrameRate, SubframeMode};

pub const COPY_VIEW_TITLE: &str = "影视配乐时间码标尺";
pub const COPY_VIEW_SUBTITLE: &str = "多帧率标尺 · 画面切点轨 · 扫线与闪点提示";
pub const COPY_RULER_LANE_TITLE: &str = "时间码标尺";
pub const COPY_HITPOINT_LANE_TITLE: &str = "画面切点轨";
pub const COPY_STREAMER_BAR_TITLE: &str = "扫线与闪点提示";
pub const COPY_FRAME_RATE_LABEL: &str = "帧率";
pub const COPY_FRAME_OFFSET_LABEL: &str = "帧偏移";
pub const COPY_OFFSET_DEC_LABEL: &str = "减一帧";
pub const COPY_OFFSET_INC_LABEL: &str = "加一帧";
pub const COPY_SUBFRAME_80_LABEL: &str = "八十子帧";
pub const COPY_SUBFRAME_100_LABEL: &str = "百分子帧";
pub const COPY_SYNC_LOCKED_LABEL: &str = "同步已锁";
pub const COPY_SYNC_FREE_LABEL: &str = "自由走带";
pub const COPY_ADD_HITPOINT_LABEL: &str = "新增切点";
pub const COPY_IMPORTANCE_CRITICAL: &str = "关键切点";
pub const COPY_IMPORTANCE_MAJOR: &str = "主要切点";
pub const COPY_IMPORTANCE_MINOR: &str = "次要切点";
pub const COPY_STATUS_LOCKED: &str = "帧已锁定";
pub const COPY_STATUS_UNLOCKED: &str = "可调位置";
pub const COPY_STATUS_DOWNBEAT: &str = "强拍对齐";
pub const COPY_STREAMER_ON: &str = "扫线开启";
pub const COPY_STREAMER_OFF: &str = "扫线关闭";
pub const COPY_PUNCH_ON: &str = "闪点开启";
pub const COPY_PUNCH_OFF: &str = "闪点关闭";
pub const COPY_PUNCH_IDLE: &str = "待机监控";
pub const COPY_PUNCH_PREROLL: &str = "预备倒数";
pub const COPY_PUNCH_FLASHING: &str = "切点触发";
pub const COPY_NO_ACTIVE_CUE: &str = "当前无活动扫线提示";
pub const COPY_EMPTY_HITPOINTS: &str = "暂无画面切点，点击右上角新增";
pub const COPY_DROP_FRAME_BADGE: &str = "丢帧";
pub const COPY_NON_DROP_FRAME_BADGE: &str = "不丢帧";
pub const COPY_ACC_ROOT: &str = "影视配乐多帧率时间码标尺与画面切点视图";
pub const COPY_ACC_CANVAS: &str = "时间码刻度、画面切点旗标与扫线闪点提示画布";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_RULER_LANE_TITLE,
    COPY_HITPOINT_LANE_TITLE,
    COPY_STREAMER_BAR_TITLE,
    COPY_FRAME_RATE_LABEL,
    COPY_FRAME_OFFSET_LABEL,
    COPY_OFFSET_DEC_LABEL,
    COPY_OFFSET_INC_LABEL,
    COPY_SUBFRAME_80_LABEL,
    COPY_SUBFRAME_100_LABEL,
    COPY_SYNC_LOCKED_LABEL,
    COPY_SYNC_FREE_LABEL,
    COPY_ADD_HITPOINT_LABEL,
    COPY_IMPORTANCE_CRITICAL,
    COPY_IMPORTANCE_MAJOR,
    COPY_IMPORTANCE_MINOR,
    COPY_STATUS_LOCKED,
    COPY_STATUS_UNLOCKED,
    COPY_STATUS_DOWNBEAT,
    COPY_STREAMER_ON,
    COPY_STREAMER_OFF,
    COPY_PUNCH_ON,
    COPY_PUNCH_OFF,
    COPY_PUNCH_IDLE,
    COPY_PUNCH_PREROLL,
    COPY_PUNCH_FLASHING,
    COPY_NO_ACTIVE_CUE,
    COPY_EMPTY_HITPOINTS,
    COPY_DROP_FRAME_BADGE,
    COPY_NON_DROP_FRAME_BADGE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
];

#[must_use]
pub const fn frame_rate_chip_label(rate: FilmFrameRate) -> &'static str {
    match rate {
        FilmFrameRate::Fps23_976 => "23.976 帧",
        FilmFrameRate::Fps24 => "24 帧",
        FilmFrameRate::Fps25 => "25 帧",
        FilmFrameRate::Fps29_97Drop => "29.97 丢帧",
        FilmFrameRate::Fps29_97NonDrop => "29.97 整帧",
        FilmFrameRate::Fps30 => "30 帧",
        FilmFrameRate::Fps50 => "50 帧",
        FilmFrameRate::Fps59_94 => "59.94 帧",
        FilmFrameRate::Fps60 => "60 帧",
    }
}

#[must_use]
pub const fn subframe_mode_label(mode: SubframeMode) -> &'static str {
    match mode {
        SubframeMode::Bit80 => COPY_SUBFRAME_80_LABEL,
        SubframeMode::Hundred => COPY_SUBFRAME_100_LABEL,
    }
}

#[must_use]
pub const fn importance_label(importance: HitPointImportance) -> &'static str {
    match importance {
        HitPointImportance::Critical => COPY_IMPORTANCE_CRITICAL,
        HitPointImportance::Major => COPY_IMPORTANCE_MAJOR,
        HitPointImportance::Minor => COPY_IMPORTANCE_MINOR,
    }
}

#[must_use]
pub fn format_frame_offset_badge(offset: i64) -> String {
    let clamped = offset.clamp(-99_999, 99_999);
    if clamped > 0 {
        format!("{COPY_FRAME_OFFSET_LABEL} +{clamped} 帧")
    } else if clamped < 0 {
        format!("{COPY_FRAME_OFFSET_LABEL} {clamped} 帧")
    } else {
        format!("{COPY_FRAME_OFFSET_LABEL} 0 帧")
    }
}

#[must_use]
pub fn format_hitpoint_summary(visible_count: usize, locked_count: usize) -> String {
    format!("已显示 {visible_count} 枚 · 锁定 {locked_count} 枚")
}

#[must_use]
pub fn format_countdown_readout(remaining_frames: u64, fps: u8, beats: u8) -> String {
    let safe_fps = f32::from(fps.max(1));
    let secs = (remaining_frames as f32) / safe_fps;
    format!("{COPY_PUNCH_PREROLL} {secs:.2} 秒 · 倒数 {beats} 拍")
}

#[must_use]
pub fn format_streamer_cue_readout(label: &str, progress: f32) -> String {
    let pct = if progress.is_finite() {
        (progress.clamp(0.0, 1.0) * 100.0).round() as u32
    } else {
        0
    };
    format!("提示目标：{label}（进度 {pct}%）")
}
