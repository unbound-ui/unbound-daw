pub const COPY_BTN_FREEZE: &str = "冻结";
pub const COPY_BTN_UNFREEZE: &str = "解冻";
pub const COPY_BTN_UNFREEZE_NOW: &str = "立即解冻";
pub const COPY_BTN_BOUNCE_IN_PLACE: &str = "原地并轨";
pub const COPY_BTN_START_BOUNCE: &str = "开始并轨";
pub const COPY_BTN_BOUNCING: &str = "正在并轨渲染…";
pub const COPY_BTN_CANCEL: &str = "取消";
pub const COPY_BTN_DISMISS: &str = "知道了";
pub const COPY_BTN_REFRESH_TELEMETRY: &str = "刷新遥测";
pub const COPY_BTN_QUICK_FREEZE: &str = "一键冻结";

pub const COPY_BADGE_FROZEN: &str = "已冻结";
pub const COPY_BADGE_FROZEN_READONLY: &str = "已冻结 · 只读";
pub const COPY_BADGE_RECOMMEND_FREEZE: &str = "建议冻结";
pub const COPY_BADGE_RECOMMEND_HINT: &str = "负载较高，建议冻结";
pub const COPY_BADGE_CLIPPING: &str = "过载";
pub const COPY_BADGE_IDLE: &str = "空闲";

pub const COPY_WRITE_GUARD_PRIMARY: &str = "当前轨道已冻结，请先解冻后再编辑";
pub const COPY_WRITE_GUARD_SECONDARY: &str = "解冻后将恢复全部音符与效果器编辑能力";

pub const COPY_BOUNCE_DIALOG_TITLE: &str = "原地并轨设置";
pub const COPY_BOUNCE_MODE_LABEL: &str = "并轨模式";
pub const COPY_BOUNCE_MODE_REPLACE: &str = "原地替换片段";
pub const COPY_BOUNCE_MODE_NEW_TRACK: &str = "新建音频轨并静音源轨";
pub const COPY_BOUNCE_TAIL_LABEL: &str = "尾音时长";
pub const COPY_BOUNCE_RANGE_LABEL: &str = "并轨范围";
pub const COPY_BOUNCE_RANGE_FULL: &str = "整轨范围";
pub const COPY_BOUNCE_RANGE_LOOP: &str = "循环区间";
pub const COPY_BOUNCE_NORMALIZE_LABEL: &str = "响度归一化";
pub const COPY_BOUNCE_NORMALIZE_ON: &str = "已开启";
pub const COPY_BOUNCE_NORMALIZE_OFF: &str = "已关闭";
pub const COPY_BOUNCE_DONE_REPLACE: &str = "原地并轨完成：已生成音频片段";
pub const COPY_BOUNCE_DONE_NEW_TRACK: &str = "原地并轨完成：已新建并轨音轨并静音源轨";

pub const COPY_STEM_DRAWER_TITLE: &str = "分轨响度与负载遥测";
pub const COPY_STEM_EMPTY_HINT: &str =
    "暂无分轨遥测数据，点击刷新遥测后可查看各轨响度与活跃效果负载。";
pub const COPY_STEM_RECOMMEND_TITLE: &str = "冻结推荐";
pub const COPY_STEM_RECOMMEND_SUBTITLE: &str = "以下音轨活跃效果较多，冻结后可显著释放实时算力";
pub const COPY_STEM_LOUDNESS_LABEL: &str = "响度";
pub const COPY_STEM_TRUE_PEAK_LABEL: &str = "真峰值";
pub const COPY_STEM_EFFECTS_LABEL: &str = "活跃效果";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_BTN_FREEZE,
    COPY_BTN_UNFREEZE,
    COPY_BTN_UNFREEZE_NOW,
    COPY_BTN_BOUNCE_IN_PLACE,
    COPY_BTN_START_BOUNCE,
    COPY_BTN_BOUNCING,
    COPY_BTN_CANCEL,
    COPY_BTN_DISMISS,
    COPY_BTN_REFRESH_TELEMETRY,
    COPY_BTN_QUICK_FREEZE,
    COPY_BADGE_FROZEN,
    COPY_BADGE_FROZEN_READONLY,
    COPY_BADGE_RECOMMEND_FREEZE,
    COPY_BADGE_RECOMMEND_HINT,
    COPY_BADGE_CLIPPING,
    COPY_BADGE_IDLE,
    COPY_WRITE_GUARD_PRIMARY,
    COPY_WRITE_GUARD_SECONDARY,
    COPY_BOUNCE_DIALOG_TITLE,
    COPY_BOUNCE_MODE_LABEL,
    COPY_BOUNCE_MODE_REPLACE,
    COPY_BOUNCE_MODE_NEW_TRACK,
    COPY_BOUNCE_TAIL_LABEL,
    COPY_BOUNCE_RANGE_LABEL,
    COPY_BOUNCE_RANGE_FULL,
    COPY_BOUNCE_RANGE_LOOP,
    COPY_BOUNCE_NORMALIZE_LABEL,
    COPY_BOUNCE_NORMALIZE_ON,
    COPY_BOUNCE_NORMALIZE_OFF,
    COPY_BOUNCE_DONE_REPLACE,
    COPY_BOUNCE_DONE_NEW_TRACK,
    COPY_STEM_DRAWER_TITLE,
    COPY_STEM_EMPTY_HINT,
    COPY_STEM_RECOMMEND_TITLE,
    COPY_STEM_RECOMMEND_SUBTITLE,
    COPY_STEM_LOUDNESS_LABEL,
    COPY_STEM_TRUE_PEAK_LABEL,
    COPY_STEM_EFFECTS_LABEL,
];

pub fn format_cpu_saving_badge(saving_pct: u8) -> String {
    format!("省 {}%", saving_pct.min(100))
}

pub fn format_frozen_duration(duration_secs: f32) -> String {
    if !duration_secs.is_finite() || duration_secs < 0.0 {
        return "0.0s".to_string();
    }
    format!("{duration_secs:.1}s")
}

pub fn format_tail_seconds_label(tail_seconds: f32) -> String {
    let clamped = if tail_seconds.is_finite() {
        tail_seconds.clamp(0.0, 10.0)
    } else {
        2.0
    };
    format!("{clamped:.1} 秒")
}

pub fn format_lufs_label(lufs_integrated: f32) -> String {
    if !lufs_integrated.is_finite() || lufs_integrated <= -120.0 {
        return "-- LUFS".to_string();
    }
    format!("{lufs_integrated:.1} LUFS")
}

pub fn format_true_peak_label(true_peak_dbtp: f32) -> String {
    if !true_peak_dbtp.is_finite() || true_peak_dbtp <= -120.0 {
        return "-- dBTP".to_string();
    }
    format!("{true_peak_dbtp:.1} dBTP")
}

pub fn format_active_effects_label(active_nodes: u32) -> String {
    if active_nodes == 0 {
        COPY_BADGE_IDLE.to_string()
    } else {
        format!("{active_nodes} 个效果")
    }
}

pub fn format_bounce_done_toast(replace_in_place: bool) -> &'static str {
    if replace_in_place {
        COPY_BOUNCE_DONE_REPLACE
    } else {
        COPY_BOUNCE_DONE_NEW_TRACK
    }
}
