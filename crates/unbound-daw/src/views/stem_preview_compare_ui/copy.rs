pub const COPY_TITLE: &str = "非破坏分轨预览对比";
pub const COPY_SUBTITLE: &str = "试听槽位 A/B 切换与快照回滚";
pub const COPY_SLOT_DRY: &str = "原始干声";
pub const COPY_SLOT_A: &str = "试听槽位 A";
pub const COPY_SLOT_B: &str = "试听槽位 B";
pub const COPY_BTN_UNDO: &str = "撤销";
pub const COPY_BTN_REDO: &str = "重做";
pub const COPY_BTN_ROLLBACK: &str = "回滚快照";
pub const COPY_BADGE_MUTED: &str = "静音";
pub const COPY_BADGE_SOLO: &str = "独奏";
pub const COPY_EMPTY_REGIONS: &str = "暂无非破坏编辑区间";
pub const COPY_EMPTY_SNAPSHOTS: &str = "暂无历史快照";

pub const COPY_LANE_SECTION: &str = "分轨预览轨条";
pub const COPY_SNAPSHOT_SECTION: &str = "回滚快照列表";
pub const COPY_BADGE_CURRENT: &str = "当前";
pub const COPY_LANE_HARMONIC_MID: &str = "谐波 · 中置";
pub const COPY_LANE_HARMONIC_SIDE: &str = "谐波 · 侧边";
pub const COPY_LANE_PERCUSSIVE_MID: &str = "瞬态 · 中置";
pub const COPY_LANE_PERCUSSIVE_SIDE: &str = "瞬态 · 侧边";
pub const COPY_SLOT_STATUS_DRY: &str = "当前试听：原始干声旁通";
pub const COPY_SLOT_STATUS_A: &str = "当前试听：槽位 A 湿声";
pub const COPY_SLOT_STATUS_B: &str = "当前试听：槽位 B 湿声";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("title", COPY_TITLE),
    ("subtitle", COPY_SUBTITLE),
    ("slot_dry", COPY_SLOT_DRY),
    ("slot_a", COPY_SLOT_A),
    ("slot_b", COPY_SLOT_B),
    ("btn_undo", COPY_BTN_UNDO),
    ("btn_redo", COPY_BTN_REDO),
    ("btn_rollback", COPY_BTN_ROLLBACK),
    ("badge_muted", COPY_BADGE_MUTED),
    ("badge_solo", COPY_BADGE_SOLO),
    ("empty_regions", COPY_EMPTY_REGIONS),
    ("empty_snapshots", COPY_EMPTY_SNAPSHOTS),
];

#[must_use]
pub fn format_gain_db(gain_db: f32) -> String {
    let clamped = if gain_db.is_finite() {
        gain_db.clamp(-60.0, 12.0)
    } else {
        0.0
    };
    if clamped > 0.0 {
        format!("+{clamped:.1} dB")
    } else {
        format!("{clamped:.1} dB")
    }
}

#[must_use]
pub fn format_region_range(start_ratio: f32, end_ratio: f32) -> String {
    let start_pct = (sanitize_ratio(start_ratio) * 100.0).round() as u32;
    let end_pct = (sanitize_ratio(end_ratio) * 100.0).round() as u32;
    format!("{start_pct}%-{end_pct}%")
}

#[must_use]
pub fn format_region_summary(visible: usize, total: usize) -> String {
    if total > visible {
        format!("显示 {visible} / 共 {total} 条区间")
    } else {
        format!("共 {total} 条区间")
    }
}

#[must_use]
pub fn format_snapshot_summary(visible: usize, total: usize) -> String {
    if total > visible {
        format!("显示 {visible} / 共 {total} 个快照")
    } else {
        format!("共 {total} 个快照")
    }
}

#[must_use]
pub const fn sanitize_ratio(value: f32) -> f32 {
    if !value.is_finite() {
        0.0
    } else if value < 0.0 {
        0.0
    } else if value > 1.0 {
        1.0
    } else {
        value
    }
}
