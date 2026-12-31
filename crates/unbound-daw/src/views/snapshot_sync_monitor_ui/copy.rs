pub const COPY_PANEL_TITLE: &str = "版本快照差异与多端回放同步监控";
pub const COPY_PANEL_SUBTITLE: &str = "哈希差异树 · 增量补丁预检 · 锁相环时钟漂移与偏移遥测";

pub const COPY_TAB_MERKLE_DIFF: &str = "快照差异树";
pub const COPY_TAB_PATCH_PREVIEW: &str = "补丁预检";
pub const COPY_TAB_SYNC_MONITOR: &str = "同步时钟监控";

pub const COPY_LABEL_BASE: &str = "基线快照";
pub const COPY_LABEL_TARGET: &str = "目标快照";
pub const COPY_LABEL_ROOT_HASH: &str = "根摘要";
pub const COPY_LABEL_CHANGED_TOTAL: &str = "变更实体";
pub const COPY_LABEL_CONFLICT_TOTAL: &str = "冲突数量";

pub const COPY_BTN_SWAP: &str = "交换基线/目标";
pub const COPY_BTN_APPLY_PATCH: &str = "应用已校验补丁";
pub const COPY_BTN_EXPORT_PATCH: &str = "导出补丁包";
pub const COPY_BTN_MANUAL_RESYNC: &str = "触发手动重同步";

pub const COPY_SECTION_DOMAIN_TABLE: &str = "七域快照哈希差异清单";
pub const COPY_COL_DOMAIN: &str = "工程语义域";
pub const COPY_COL_CHANGED: &str = "变更数";
pub const COPY_COL_PRUNED: &str = "剪枝状态";
pub const COPY_COL_CONFLICT: &str = "冲突数";
pub const COPY_COL_ROOT_HEX: &str = "域根摘要";

pub const COPY_BADGE_SKIPPED: &str = "已跳过未变更";
pub const COPY_BADGE_MODIFIED: &str = "存在变更";
pub const COPY_BADGE_CONFLICT: &str = "存在冲突";
pub const COPY_BADGE_NO_CONFLICT: &str = "无冲突";
pub const COPY_EMPTY_DOMAINS: &str = "暂无快照差异域数据";

pub const COPY_DOMAIN_GLOBAL_TRANSPORT: &str = "全局走带与节拍";
pub const COPY_DOMAIN_TRACK_METADATA: &str = "轨道元数据";
pub const COPY_DOMAIN_AUDIO_CLIP: &str = "音频片段";
pub const COPY_DOMAIN_MIDI_SEQUENCE: &str = "音符序列";
pub const COPY_DOMAIN_AUTOMATION_LANE: &str = "自动化包络";
pub const COPY_DOMAIN_MIXER_INSERT: &str = "混音台效果器";
pub const COPY_DOMAIN_ROUTING_GRAPH: &str = "信号路由图";

pub const COPY_SECTION_PATCH_GATE: &str = "补丁应用门禁与摘要核验";
pub const COPY_GATE_READY: &str = "校验通过，可安全应用确定性补丁";
pub const COPY_GATE_BLOCKED: &str = "门禁阻断：存在未解决冲突或基线校验未通过";
pub const COPY_PATCH_SUMMARY_LABEL: &str = "待变更域统计";
pub const COPY_PATCH_RULE_HINT: &str = "仅当基线根摘要匹配且三方冲突清零后允许执行补丁应用";

pub const COPY_SECTION_SYNC_TELEMETRY: &str = "多端回放锁相环时钟遥测";
pub const COPY_SECTION_OFFSET_CHART: &str = "近期时钟偏移趋势（毫秒）";
pub const COPY_METRIC_LOCK_STATE: &str = "锁定状态";
pub const COPY_METRIC_OFFSET_MS: &str = "当前偏移";
pub const COPY_METRIC_RTT_MS: &str = "往返延迟";
pub const COPY_METRIC_DRIFT_PPM: &str = "频偏补偿";
pub const COPY_METRIC_HARD_RESYNCS: &str = "硬重同步次数";

pub const COPY_LOCK_FREE_RUNNING: &str = "自由运行";
pub const COPY_LOCK_ACQUIRING: &str = "锁定收敛中";
pub const COPY_LOCK_LOCKED: &str = "已精确锁定";
pub const COPY_LOCK_HARD_CATCHUP: &str = "平滑追赶中";

pub const COPY_EMPTY_HISTORY: &str = "暂无时钟偏移采样记录";
pub const COPY_UNIT_MS: &str = "毫秒";
pub const COPY_UNIT_PPM: &str = "百万分比";
pub const COPY_UNIT_COUNT: &str = "次";
pub const COPY_ACC_ROOT: &str = "版本快照差异与多端回放同步监控面板";
pub const COPY_ACC_CANVAS: &str = "快照差异树与同步监控画布";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_TAB_MERKLE_DIFF,
    COPY_TAB_PATCH_PREVIEW,
    COPY_TAB_SYNC_MONITOR,
    COPY_LABEL_BASE,
    COPY_LABEL_TARGET,
    COPY_LABEL_ROOT_HASH,
    COPY_LABEL_CHANGED_TOTAL,
    COPY_LABEL_CONFLICT_TOTAL,
    COPY_BTN_SWAP,
    COPY_BTN_APPLY_PATCH,
    COPY_BTN_EXPORT_PATCH,
    COPY_BTN_MANUAL_RESYNC,
    COPY_SECTION_DOMAIN_TABLE,
    COPY_COL_DOMAIN,
    COPY_COL_CHANGED,
    COPY_COL_PRUNED,
    COPY_COL_CONFLICT,
    COPY_COL_ROOT_HEX,
    COPY_BADGE_SKIPPED,
    COPY_BADGE_MODIFIED,
    COPY_BADGE_CONFLICT,
    COPY_BADGE_NO_CONFLICT,
    COPY_EMPTY_DOMAINS,
    COPY_DOMAIN_GLOBAL_TRANSPORT,
    COPY_DOMAIN_TRACK_METADATA,
    COPY_DOMAIN_AUDIO_CLIP,
    COPY_DOMAIN_MIDI_SEQUENCE,
    COPY_DOMAIN_AUTOMATION_LANE,
    COPY_DOMAIN_MIXER_INSERT,
    COPY_DOMAIN_ROUTING_GRAPH,
    COPY_SECTION_PATCH_GATE,
    COPY_GATE_READY,
    COPY_GATE_BLOCKED,
    COPY_PATCH_SUMMARY_LABEL,
    COPY_PATCH_RULE_HINT,
    COPY_SECTION_SYNC_TELEMETRY,
    COPY_SECTION_OFFSET_CHART,
    COPY_METRIC_LOCK_STATE,
    COPY_METRIC_OFFSET_MS,
    COPY_METRIC_RTT_MS,
    COPY_METRIC_DRIFT_PPM,
    COPY_METRIC_HARD_RESYNCS,
    COPY_LOCK_FREE_RUNNING,
    COPY_LOCK_ACQUIRING,
    COPY_LOCK_LOCKED,
    COPY_LOCK_HARD_CATCHUP,
    COPY_EMPTY_HISTORY,
    COPY_UNIT_MS,
    COPY_UNIT_PPM,
    COPY_UNIT_COUNT,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
];

#[must_use]
pub fn format_signed_ms(value: f32) -> String {
    let safe = if value.is_finite() { value } else { 0.0 };
    if safe > 0.0 {
        format!("+{safe:.2} {COPY_UNIT_MS}")
    } else {
        format!("{safe:.2} {COPY_UNIT_MS}")
    }
}

#[must_use]
pub fn format_unsigned_ms(value: f32) -> String {
    let safe = if value.is_finite() && value >= 0.0 {
        value
    } else {
        0.0
    };
    format!("{safe:.2} {COPY_UNIT_MS}")
}

#[must_use]
pub fn format_signed_ppm(value: f32) -> String {
    let safe = if value.is_finite() { value } else { 0.0 };
    if safe > 0.0 {
        format!("+{safe:.1} {COPY_UNIT_PPM}")
    } else {
        format!("{safe:.1} {COPY_UNIT_PPM}")
    }
}

#[must_use]
pub fn format_count(value: u64) -> String {
    format!("{value} {COPY_UNIT_COUNT}")
}
