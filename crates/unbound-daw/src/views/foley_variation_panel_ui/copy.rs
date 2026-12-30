pub const COPY_PANEL_TITLE: &str = "随机变体与通用分类导出";
pub const COPY_PANEL_SUBTITLE: &str = "四维随机区间 · 锁定本层种子 · 批量变体矩阵预览";

pub const COPY_SECTION_RANDOMIZER: &str = "随机变体控制";
pub const COPY_SECTION_UCS_SELECTOR: &str = "通用音效分类与命名";
pub const COPY_SECTION_BATCH_MATRIX: &str = "批量变体导出矩阵";

pub const COPY_SLIDER_PITCH: &str = "音高范围";
pub const COPY_SLIDER_GAIN: &str = "音量范围";
pub const COPY_SLIDER_TIME: &str = "时间抖动";
pub const COPY_SLIDER_FILTER: &str = "滤波范围";

pub const COPY_LOCK_SEED_BTN: &str = "锁定本层种子";
pub const COPY_UNLOCK_SEED_BTN: &str = "已锁定本层种子";
pub const COPY_REROLL_BTN: &str = "重摇未锁层";
pub const COPY_AUDITION_BTN: &str = "一键试听变体";
pub const COPY_EXPORT_BTN: &str = "一键批量导出";

pub const COPY_SEED_LABEL: &str = "当前种子";
pub const COPY_CURRENT_LAYER_LABEL: &str = "当前层";
pub const COPY_ENABLED_BADGE: &str = "启用";
pub const COPY_BYPASSED_BADGE: &str = "直通";

pub const COPY_UCS_CAT_LABEL: &str = "通用音效分类";
pub const COPY_UCS_FILENAME_LABEL: &str = "规范文件名预览";
pub const COPY_UCS_BATCH_COUNT_LABEL: &str = "批量变体数量";
pub const COPY_CONSISTENCY_LABEL: &str = "响度一致性";
pub const COPY_LOUDNESS_SPREAD_LABEL: &str = "响度极差";
pub const COPY_TRUE_PEAK_LABEL: &str = "最大真峰值";

pub const COPY_BATCH_8: &str = "8 组";
pub const COPY_BATCH_16: &str = "16 组";
pub const COPY_BATCH_32: &str = "32 组";

pub const COPY_VERDICT_PASS: &str = "达标";
pub const COPY_VERDICT_WARN: &str = "临界";
pub const COPY_VERDICT_FAIL: &str = "超标";
pub const COPY_PLAYING_BADGE: &str = "试听中";
pub const COPY_EMPTY_MATRIX: &str = "暂无变体预览，请点击重摇或选择批量数量";

pub const COPY_FOOTER_HINT: &str = "更改随机区间或分类标签将即时刷新导出矩阵预览";
pub const COPY_ACC_PANEL_ROOT: &str = "随机变体与通用音效分类导出面板";
pub const COPY_ACC_RANDOMIZER: &str = "四维随机变体滑条与种子控制区";
pub const COPY_ACC_UCS_SELECTOR: &str = "通用音效分类标签选择与文件名预览区";
pub const COPY_ACC_BATCH_MATRIX: &str = "批量变体导出矩阵预览网格";

pub const COPY_UCS_PRESETS: &[(&str, &str)] = &[
    ("FOLEY", "拟音"),
    ("WEAP", "武器"),
    ("EXPL", "爆炸"),
    ("IMPT", "撞击"),
    ("DOOR", "门窗"),
    ("WHOOSH", "破风"),
];

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_SECTION_RANDOMIZER,
    COPY_SECTION_UCS_SELECTOR,
    COPY_SECTION_BATCH_MATRIX,
    COPY_SLIDER_PITCH,
    COPY_SLIDER_GAIN,
    COPY_SLIDER_TIME,
    COPY_SLIDER_FILTER,
    COPY_LOCK_SEED_BTN,
    COPY_UNLOCK_SEED_BTN,
    COPY_REROLL_BTN,
    COPY_AUDITION_BTN,
    COPY_EXPORT_BTN,
    COPY_SEED_LABEL,
    COPY_CURRENT_LAYER_LABEL,
    COPY_ENABLED_BADGE,
    COPY_BYPASSED_BADGE,
    COPY_UCS_CAT_LABEL,
    COPY_UCS_FILENAME_LABEL,
    COPY_UCS_BATCH_COUNT_LABEL,
    COPY_CONSISTENCY_LABEL,
    COPY_LOUDNESS_SPREAD_LABEL,
    COPY_TRUE_PEAK_LABEL,
    COPY_BATCH_8,
    COPY_BATCH_16,
    COPY_BATCH_32,
    COPY_VERDICT_PASS,
    COPY_VERDICT_WARN,
    COPY_VERDICT_FAIL,
    COPY_PLAYING_BADGE,
    COPY_EMPTY_MATRIX,
    COPY_FOOTER_HINT,
    COPY_ACC_PANEL_ROOT,
    COPY_ACC_RANDOMIZER,
    COPY_ACC_UCS_SELECTOR,
    COPY_ACC_BATCH_MATRIX,
];

#[must_use]
pub const fn verdict_label_zh(verdict_code: u8) -> &'static str {
    match verdict_code {
        0 => COPY_VERDICT_PASS,
        1 => COPY_VERDICT_WARN,
        _ => COPY_VERDICT_FAIL,
    }
}

#[must_use]
pub fn format_seed_badge(seed: u64) -> String {
    format!("{COPY_SEED_LABEL} {:08X}", seed & 0xFFFF_FFFF)
}

#[must_use]
pub fn format_lufs_readout(lufs: f32) -> String {
    if !lufs.is_finite() {
        "静音".to_string()
    } else {
        format!("{lufs:.1} LUFS")
    }
}

#[must_use]
pub fn format_true_peak_readout(dbtp: f32) -> String {
    if !dbtp.is_finite() {
        "静音".to_string()
    } else {
        format!("{dbtp:.1} dBTP")
    }
}

#[must_use]
pub fn format_spread_readout(spread_lu: f32) -> String {
    if !spread_lu.is_finite() || spread_lu < 0.0 {
        "0.0 LU".to_string()
    } else {
        format!("{spread_lu:.1} LU")
    }
}

#[must_use]
pub fn format_variation_index(idx: u16) -> String {
    format!("变体 {:02}", idx.saturating_add(1))
}

#[must_use]
pub fn format_batch_count_label(count: u16) -> &'static str {
    match count {
        8 => COPY_BATCH_8,
        16 => COPY_BATCH_16,
        _ => COPY_BATCH_32,
    }
}
