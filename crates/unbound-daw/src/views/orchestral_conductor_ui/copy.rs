pub const COPY_PANEL_TITLE: &str = "管弦乐团指挥台与分声部监测";
pub const COPY_ACC_ROOT: &str = "管弦乐团指挥台表情联动、分声部监测与多麦位混音面板";
pub const COPY_ACC_CANVAS: &str = "指挥台宏观表情曲线、音域安全尺条、冲突诊断与麦位推子画布";

pub const COPY_PRESET_PREFIX: &str = "编制";
pub const COPY_BTN_AUTO_DIVISI: &str = "智能分声部";
pub const COPY_CONFLICT_NONE: &str = "配器无冲突";

pub const COPY_REGION_EXPR_TITLE: &str = "宏观表情联动曲线";
pub const COPY_EXPR_DYNAMICS: &str = "力度曲线";
pub const COPY_EXPR_EXPRESSION: &str = "表情包络";
pub const COPY_EXPR_VIBRATO: &str = "颤音深度";

pub const COPY_REGION_MICS_TITLE: &str = "厅堂多麦位混音";
pub const COPY_MIC_CLOSE: &str = "近距麦";
pub const COPY_MIC_DECCA: &str = "迪卡树";
pub const COPY_MIC_OUTRIGGER: &str = "侧翼麦";
pub const COPY_MIC_AMBIENT: &str = "厅堂环境";
pub const COPY_MIC_DECAY: &str = "混响衰减";

pub const COPY_REGION_DIVISI_TITLE: &str = "分声部实时监测与音域安全尺";
pub const COPY_COL_SECTION: &str = "声部名称";
pub const COPY_COL_ALLOC: &str = "分部与人数";
pub const COPY_COL_RANGE: &str = "安全音域标尺";
pub const COPY_COL_STATUS: &str = "状态";
pub const COPY_EMPTY_DIVISI: &str = "当前编制尚未分配活跃声部";

pub const COPY_ZONE_SAFE: &str = "安全音域";
pub const COPY_ZONE_WARN: &str = "音域警示";
pub const COPY_ZONE_ERROR: &str = "音域越界";

pub const COPY_REGION_CONFLICTS_TITLE: &str = "声部冲突审计";
pub const COPY_EMPTY_CONFLICTS: &str = "当前总谱织体未检出声部冲突";
pub const COPY_SEVERITY_INFO: &str = "提示";
pub const COPY_SEVERITY_WARN: &str = "警示";
pub const COPY_SEVERITY_ERROR: &str = "越界";

pub const PRESET_NAMES_ZH: [&str; 6] = [
    "古典双管交响编制",
    "浪漫派三管大交响编制",
    "好莱坞史诗影视管弦编制",
    "室内乐弦乐团编制",
    "现代铜管与打击乐史诗合奏",
    "木管五重奏与轻型室内管弦",
];

pub const MIC_CHANNEL_LABELS_ZH: [&str; 5] = [
    COPY_MIC_CLOSE,
    COPY_MIC_DECCA,
    COPY_MIC_OUTRIGGER,
    COPY_MIC_AMBIENT,
    COPY_MIC_DECAY,
];

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_PRESET_PREFIX,
    COPY_BTN_AUTO_DIVISI,
    COPY_CONFLICT_NONE,
    COPY_REGION_EXPR_TITLE,
    COPY_EXPR_DYNAMICS,
    COPY_EXPR_EXPRESSION,
    COPY_EXPR_VIBRATO,
    COPY_REGION_MICS_TITLE,
    COPY_MIC_CLOSE,
    COPY_MIC_DECCA,
    COPY_MIC_OUTRIGGER,
    COPY_MIC_AMBIENT,
    COPY_MIC_DECAY,
    COPY_REGION_DIVISI_TITLE,
    COPY_COL_SECTION,
    COPY_COL_ALLOC,
    COPY_COL_RANGE,
    COPY_COL_STATUS,
    COPY_EMPTY_DIVISI,
    COPY_ZONE_SAFE,
    COPY_ZONE_WARN,
    COPY_ZONE_ERROR,
    COPY_REGION_CONFLICTS_TITLE,
    COPY_EMPTY_CONFLICTS,
    COPY_SEVERITY_INFO,
    COPY_SEVERITY_WARN,
    COPY_SEVERITY_ERROR,
    PRESET_NAMES_ZH[0],
    PRESET_NAMES_ZH[1],
    PRESET_NAMES_ZH[2],
    PRESET_NAMES_ZH[3],
    PRESET_NAMES_ZH[4],
    PRESET_NAMES_ZH[5],
];

#[must_use]
pub fn format_conflict_badge(count: usize) -> String {
    if count == 0 {
        COPY_CONFLICT_NONE.to_string()
    } else {
        format!("冲突 {count} 项")
    }
}

#[must_use]
pub fn format_percent_norm(value_norm: f32) -> String {
    let safe = if value_norm.is_finite() {
        value_norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    format!("{:.0}%", safe * 100.0)
}

#[must_use]
pub fn format_decay_seconds(decay_norm: f32) -> String {
    let safe = if decay_norm.is_finite() {
        decay_norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let seconds = 0.6 + safe * 3.4;
    format!("{seconds:.1}秒")
}

#[must_use]
pub fn format_divisi_alloc(
    strategy_label_zh: &str,
    players_total: u8,
    active_sub_parts: u8,
) -> String {
    let parts = active_sub_parts.max(1);
    format!("{strategy_label_zh} · {players_total}人/{parts}部")
}

#[must_use]
pub const fn zone_status_label_zh(zone_status: u8) -> &'static str {
    match zone_status {
        0 => COPY_ZONE_SAFE,
        1 => COPY_ZONE_WARN,
        _ => COPY_ZONE_ERROR,
    }
}

#[must_use]
pub const fn conflict_severity_label_zh(severity: u8) -> &'static str {
    match severity {
        0 => COPY_SEVERITY_INFO,
        1 => COPY_SEVERITY_WARN,
        _ => COPY_SEVERITY_ERROR,
    }
}

#[must_use]
pub fn next_preset_name_zh(current: &str) -> &'static str {
    for (idx, &name) in PRESET_NAMES_ZH.iter().enumerate() {
        if name == current {
            return PRESET_NAMES_ZH[(idx + 1) % PRESET_NAMES_ZH.len()];
        }
    }
    PRESET_NAMES_ZH[0]
}
