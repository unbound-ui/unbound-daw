pub const COPY_HUD_TITLE: &str = "实时性能监视面板";
pub const COPY_HUD_SUBTITLE: &str = "实时追踪音频回调耗时、处理负载、活跃声部、欠载告警与热点轨道";

pub const COPY_HUD_MODE_COMPACT: &str = "紧凑顶栏";
pub const COPY_HUD_MODE_EXPANDED: &str = "展开详情";
pub const COPY_HUD_TOGGLE_EXPAND: &str = "展开性能详情";
pub const COPY_HUD_TOGGLE_COMPACT: &str = "收起为顶栏";

pub const COPY_HUD_METRIC_LOAD: &str = "处理负载";
pub const COPY_HUD_METRIC_LATENCY: &str = "高分位回调耗时";
pub const COPY_HUD_METRIC_BUFFER: &str = "缓冲与采样率";
pub const COPY_HUD_METRIC_VOICES: &str = "活跃声部";
pub const COPY_HUD_METRIC_XRUN: &str = "累计欠载";
pub const COPY_HUD_METRIC_TRUE_PEAK: &str = "母带真峰值";
pub const COPY_HUD_BUDGET_BAR_LABEL: &str = "音频回调时间预算占比";
pub const COPY_HUD_HOTSPOT_SECTION: &str = "热点轨道摘要";
pub const COPY_HUD_HOTSPOT_EMPTY: &str = "当前无高负载热点轨道";
pub const COPY_HUD_TRACK_FROZEN: &str = "已冻结";
pub const COPY_HUD_TRACK_ACTIVE: &str = "实时运算";

pub const COPY_HUD_ALERT_NORMAL: &str = "运行平稳";
pub const COPY_HUD_ALERT_WARNING: &str = "负载偏高";
pub const COPY_HUD_ALERT_CRITICAL: &str = "实时告警";
pub const COPY_HUD_ALERT_XRUN_DESC: &str = "检测到音频欠载，建议冻结高负载热点轨道以恢复流畅回放";
pub const COPY_HUD_ALERT_PEAK_DESC: &str =
    "母带真峰值已超过安全上限，请适当降低母带输出或启用限幅保护";
pub const COPY_HUD_BTN_SUGGEST_FREEZE: &str = "建议冻结热点轨道";
pub const COPY_HUD_BTN_RESET_XRUN: &str = "清零欠载计数";

pub const COPY_EXPORT_TITLE: &str = "成品与分轨导出向导";
pub const COPY_EXPORT_SUBTITLE: &str =
    "配置无损音频格式、分轨范围、响度标准与真峰值上限，并核验交付摘要";

pub const COPY_EXPORT_SECTION_FORMAT: &str = "音频格式与位深";
pub const COPY_EXPORT_SECTION_SCOPE: &str = "导出范围";
pub const COPY_EXPORT_SECTION_LOUDNESS: &str = "响度标准化与真峰值上限";
pub const COPY_EXPORT_SECTION_PROGRESS: &str = "导出进度与交付审计";
pub const COPY_EXPORT_SECTION_BACKUP: &str = "崩溃恢复备份状态";

pub const COPY_FMT_WAV_16: &str = "波形音频 16 位";
pub const COPY_FMT_WAV_24: &str = "波形音频 24 位";
pub const COPY_FMT_WAV_32F: &str = "浮点波形 32 位";
pub const COPY_FMT_FLAC_16: &str = "无损压缩 16 位";
pub const COPY_FMT_FLAC_24: &str = "无损压缩 24 位";

pub const COPY_SCOPE_MASTER_ONLY: &str = "母带混音";
pub const COPY_SCOPE_SELECTED_STEMS: &str = "选中分轨";
pub const COPY_SCOPE_ALL_STEMS_MASTER: &str = "全部分轨与母带";

pub const COPY_LOUDNESS_STREAMING: &str = "流媒体标准（负 14 响度单位）";
pub const COPY_LOUDNESS_RELEASE: &str = "发行标准（负 9 响度单位）";
pub const COPY_LOUDNESS_ORIGINAL: &str = "保留原始动态";

pub const COPY_CEILING_STEP_DOWN: &str = "下调上限";
pub const COPY_CEILING_STEP_UP: &str = "上调上限";
pub const COPY_EXPORT_BTN_START: &str = "开始导出成品";
pub const COPY_EXPORT_BTN_CANCEL: &str = "取消当前导出";
pub const COPY_EXPORT_BTN_BACKUP_NOW: &str = "立即创建备份快照";
pub const COPY_EXPORT_BTN_RECOVER_NOW: &str = "恢复最近健康快照";

pub const COPY_EXPORT_STAGE_IDLE: &str = "等待开始导出";
pub const COPY_EXPORT_STAGE_RUNNING: &str = "正在渲染导出";
pub const COPY_EXPORT_STAGE_COMPLETED: &str = "导出已完成并已通过核验";
pub const COPY_EXPORT_STAGE_FAILED: &str = "导出未完成";

pub const COPY_AUDIT_EMPTY: &str = "尚未生成成品交付审计摘要";
pub const COPY_AUDIT_CLIP_CLEAN: &str = "无削波失真";
pub const COPY_AUDIT_CLIP_DETECTED: &str = "检测到削波，建议复核峰值上限";

pub const COPY_BACKUP_HEALTHY: &str = "自动保护已就绪";
pub const COPY_BACKUP_IN_PROGRESS: &str = "正在写入恢复快照";
pub const COPY_BACKUP_NEEDS_RECOVERY: &str = "发现可恢复的工程快照";
pub const COPY_BACKUP_UNAVAILABLE: &str = "暂未开启自动备份";

pub const COPY_PRESET_SECTION_TITLE: &str = "预设一键载入行";
pub const COPY_PRESET_BTN_LOAD: &str = "载入";
pub const COPY_PRESET_BTN_LOADED: &str = "已载入";
pub const COPY_PRESET_EMPTY_LIST: &str = "当前没有可载入的预设条目";

pub const COPY_A11Y_SECTION_TITLE: &str = "键盘导航与无障碍快捷键";
pub const COPY_A11Y_FOCUS_PREV: &str = "上一焦点";
pub const COPY_A11Y_FOCUS_NEXT: &str = "下一焦点";
pub const COPY_A11Y_HINT_TAB_ORDER: &str = "按制表键顺序切换控件焦点，按回车或空格键触发当前按钮";
pub const COPY_A11Y_HINT_TOGGLE_HUD: &str = "快捷键：切换性能面板展开或收起";
pub const COPY_A11Y_HINT_FREEZE_HOTSPOT: &str = "快捷键：发射建议冻结热点轨道指令";
pub const COPY_A11Y_HINT_START_EXPORT: &str = "快捷键：校验参数并开始导出成品";
pub const COPY_A11Y_HINT_PRESET_LOAD: &str = "快捷键：回车或空格键直接载入当前聚焦预设";

pub const COPY_STATUS_READY: &str = "性能监视与导出向导已就绪";
pub const COPY_STATUS_HUD_MODE_UPDATED: &str = "已切换性能监视面板显示模式";
pub const COPY_STATUS_XRUN_RESET: &str = "已清零累计欠载告警计数";
pub const COPY_STATUS_FREEZE_EMITTED: &str = "已发出冻结热点轨道建议，等待工作区执行";
pub const COPY_STATUS_NO_FREEZABLE_TRACK: &str = "当前没有需要冻结的热点轨道";
pub const COPY_STATUS_FORMAT_UPDATED: &str = "已更新导出音频格式";
pub const COPY_STATUS_SCOPE_UPDATED: &str = "已更新导出范围";
pub const COPY_STATUS_LOUDNESS_UPDATED: &str = "已更新响度标准化目标";
pub const COPY_STATUS_CEILING_UPDATED: &str = "已更新真峰值安全上限";
pub const COPY_STATUS_CEILING_REJECTED: &str = "真峰值上限不可超过负 1.0 分贝安全红线";
pub const COPY_STATUS_EXPORT_STARTED: &str = "已提交导出任务，正在渲染成品音频";
pub const COPY_STATUS_EXPORT_CANCELLED: &str = "已取消当前导出任务";
pub const COPY_STATUS_EXPORT_NO_STEMS: &str = "请至少选择一个分轨后再执行选中分轨导出";
pub const COPY_STATUS_BACKUP_REQUESTED: &str = "已触发工程安全备份快照";
pub const COPY_STATUS_RECOVER_REQUESTED: &str = "已触发健康备份快照恢复";
pub const COPY_STATUS_PRESET_LOADED: &str = "已触发预设载入请求";
pub const COPY_STATUS_FOCUS_MOVED: &str = "已切换键盘焦点位置";

pub const COPY_THEME_DARK: &str = "深色主题";
pub const COPY_THEME_LIGHT: &str = "浅色主题";

pub const COPY_ACC_ROOT_PANEL: &str = "实时性能监视与成品导出向导工作区";
pub const COPY_ACC_HUD_PANEL: &str = "实时性能监视区域";
pub const COPY_ACC_HUD_BUDGET_CANVAS: &str = "音频回调耗时与预算占比可视化条";
pub const COPY_ACC_EXPORT_PANEL: &str = "成品与分轨导出向导区域";
pub const COPY_ACC_EXPORT_PROGRESS_CANVAS: &str = "导出渲染进度可视化条";
pub const COPY_ACC_PRESET_LIST: &str = "预设一键载入列表";
pub const COPY_ACC_A11Y_BAR: &str = "键盘焦点与无障碍辅助栏";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_HUD_TITLE,
    COPY_HUD_SUBTITLE,
    COPY_HUD_MODE_COMPACT,
    COPY_HUD_MODE_EXPANDED,
    COPY_HUD_TOGGLE_EXPAND,
    COPY_HUD_TOGGLE_COMPACT,
    COPY_HUD_METRIC_LOAD,
    COPY_HUD_METRIC_LATENCY,
    COPY_HUD_METRIC_BUFFER,
    COPY_HUD_METRIC_VOICES,
    COPY_HUD_METRIC_XRUN,
    COPY_HUD_METRIC_TRUE_PEAK,
    COPY_HUD_BUDGET_BAR_LABEL,
    COPY_HUD_HOTSPOT_SECTION,
    COPY_HUD_HOTSPOT_EMPTY,
    COPY_HUD_TRACK_FROZEN,
    COPY_HUD_TRACK_ACTIVE,
    COPY_HUD_ALERT_NORMAL,
    COPY_HUD_ALERT_WARNING,
    COPY_HUD_ALERT_CRITICAL,
    COPY_HUD_ALERT_XRUN_DESC,
    COPY_HUD_ALERT_PEAK_DESC,
    COPY_HUD_BTN_SUGGEST_FREEZE,
    COPY_HUD_BTN_RESET_XRUN,
    COPY_EXPORT_TITLE,
    COPY_EXPORT_SUBTITLE,
    COPY_EXPORT_SECTION_FORMAT,
    COPY_EXPORT_SECTION_SCOPE,
    COPY_EXPORT_SECTION_LOUDNESS,
    COPY_EXPORT_SECTION_PROGRESS,
    COPY_EXPORT_SECTION_BACKUP,
    COPY_FMT_WAV_16,
    COPY_FMT_WAV_24,
    COPY_FMT_WAV_32F,
    COPY_FMT_FLAC_16,
    COPY_FMT_FLAC_24,
    COPY_SCOPE_MASTER_ONLY,
    COPY_SCOPE_SELECTED_STEMS,
    COPY_SCOPE_ALL_STEMS_MASTER,
    COPY_LOUDNESS_STREAMING,
    COPY_LOUDNESS_RELEASE,
    COPY_LOUDNESS_ORIGINAL,
    COPY_CEILING_STEP_DOWN,
    COPY_CEILING_STEP_UP,
    COPY_EXPORT_BTN_START,
    COPY_EXPORT_BTN_CANCEL,
    COPY_EXPORT_BTN_BACKUP_NOW,
    COPY_EXPORT_BTN_RECOVER_NOW,
    COPY_EXPORT_STAGE_IDLE,
    COPY_EXPORT_STAGE_RUNNING,
    COPY_EXPORT_STAGE_COMPLETED,
    COPY_EXPORT_STAGE_FAILED,
    COPY_AUDIT_EMPTY,
    COPY_AUDIT_CLIP_CLEAN,
    COPY_AUDIT_CLIP_DETECTED,
    COPY_BACKUP_HEALTHY,
    COPY_BACKUP_IN_PROGRESS,
    COPY_BACKUP_NEEDS_RECOVERY,
    COPY_BACKUP_UNAVAILABLE,
    COPY_PRESET_SECTION_TITLE,
    COPY_PRESET_BTN_LOAD,
    COPY_PRESET_BTN_LOADED,
    COPY_PRESET_EMPTY_LIST,
    COPY_A11Y_SECTION_TITLE,
    COPY_A11Y_FOCUS_PREV,
    COPY_A11Y_FOCUS_NEXT,
    COPY_A11Y_HINT_TAB_ORDER,
    COPY_A11Y_HINT_TOGGLE_HUD,
    COPY_A11Y_HINT_FREEZE_HOTSPOT,
    COPY_A11Y_HINT_START_EXPORT,
    COPY_A11Y_HINT_PRESET_LOAD,
    COPY_STATUS_READY,
    COPY_STATUS_HUD_MODE_UPDATED,
    COPY_STATUS_XRUN_RESET,
    COPY_STATUS_FREEZE_EMITTED,
    COPY_STATUS_NO_FREEZABLE_TRACK,
    COPY_STATUS_FORMAT_UPDATED,
    COPY_STATUS_SCOPE_UPDATED,
    COPY_STATUS_LOUDNESS_UPDATED,
    COPY_STATUS_CEILING_UPDATED,
    COPY_STATUS_CEILING_REJECTED,
    COPY_STATUS_EXPORT_STARTED,
    COPY_STATUS_EXPORT_CANCELLED,
    COPY_STATUS_EXPORT_NO_STEMS,
    COPY_STATUS_BACKUP_REQUESTED,
    COPY_STATUS_RECOVER_REQUESTED,
    COPY_STATUS_PRESET_LOADED,
    COPY_STATUS_FOCUS_MOVED,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_ACC_ROOT_PANEL,
    COPY_ACC_HUD_PANEL,
    COPY_ACC_HUD_BUDGET_CANVAS,
    COPY_ACC_EXPORT_PANEL,
    COPY_ACC_EXPORT_PROGRESS_CANVAS,
    COPY_ACC_PRESET_LIST,
    COPY_ACC_A11Y_BAR,
];

pub fn format_load_percent(percent: f32) -> String {
    format!("{:.1}%", percent.clamp(0.0, 100.0))
}

pub fn format_callback_latency_and_budget(p99_us: u32, budget_us: u32) -> String {
    let ratio = if budget_us == 0 {
        0.0
    } else {
        (f64::from(p99_us) / f64::from(budget_us)) * 100.0
    };
    format!(
        "{:.2} 毫秒 / 预算 {:.2} 毫秒（{:.0}%）",
        f64::from(p99_us) / 1000.0,
        f64::from(budget_us) / 1000.0,
        ratio.clamp(0.0, 999.0)
    )
}

pub fn format_buffer_and_sample_rate(buffer_frames: u32, sample_rate_hz: u32) -> String {
    let khz = f64::from(sample_rate_hz) / 1000.0;
    format!("{buffer_frames} 帧 · {khz:.1} 千赫")
}

pub fn format_voice_usage(active: u32, max_voices: u32) -> String {
    format!("{active} / {max_voices} 声部")
}

pub fn format_xrun_count(count: u32) -> String {
    if count == 0 {
        "零欠载".to_string()
    } else {
        format!("欠载 {count} 次")
    }
}

pub fn format_true_peak_db(dbtp: f64) -> String {
    format!("{dbtp:.1} 分贝")
}

pub fn format_ceiling_badge(dbtp: f64) -> String {
    format!("真峰值上限：{dbtp:.1} 分贝")
}

pub fn format_hotspot_summary(name: &str, load_percent: f32, voices: u32, frozen: bool) -> String {
    let tag = if frozen {
        COPY_HUD_TRACK_FROZEN
    } else {
        COPY_HUD_TRACK_ACTIVE
    };
    format!("{name} · 负载 {load_percent:.1}% · {voices} 声部 · {tag}")
}

pub fn format_export_progress(percent: f32, current_item: &str) -> String {
    let clamped = percent.clamp(0.0, 100.0);
    if current_item.trim().is_empty() {
        format!("已完成 {clamped:.0}%")
    } else {
        format!("已完成 {clamped:.0}% · 正在处理：{current_item}")
    }
}

pub fn format_audit_summary(
    file_count: usize,
    measured_lufs: f64,
    measured_true_peak_dbtp: f64,
    clipped: bool,
) -> String {
    let clip_status = if clipped {
        COPY_AUDIT_CLIP_DETECTED
    } else {
        COPY_AUDIT_CLIP_CLEAN
    };
    format!(
        "共 {file_count} 个文件 · 实测响度 {measured_lufs:.1} 响度单位 · 真峰值 {measured_true_peak_dbtp:.1} 分贝 · {clip_status}"
    )
}

pub fn format_backup_age(minutes_ago: u32) -> String {
    if minutes_ago == 0 {
        "刚刚完成自动备份快照".to_string()
    } else {
        format!("最近一次自动备份：{minutes_ago} 分钟前")
    }
}

pub fn format_backup_recoverable(snapshot_count: usize) -> String {
    format!("发现 {snapshot_count} 份可恢复的崩溃备份快照")
}

pub fn format_preset_load_accessible_name(preset_name: &str, loaded: bool) -> String {
    if loaded {
        format!("预设 {preset_name} 已载入，点击或按回车重新载入")
    } else {
        format!("载入预设 {preset_name}")
    }
}

pub fn format_focus_indicator(tab_index: usize, total: usize, label: &str) -> String {
    format!("焦点 {tab_index}/{total}：{label}")
}
