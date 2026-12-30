pub const COPY_PANEL_TITLE: &str = "冻结与无损回滚工作台";
pub const COPY_PANEL_SUBTITLE: &str = "原位并轨历史快照、局部槽位冻结、响度匹配对比与缓存清理";

pub const COPY_TAB_STACK: &str = "并轨回滚栈";
pub const COPY_TAB_PARTIAL: &str = "局部槽位冻结";
pub const COPY_TAB_BATCH: &str = "批量冻结与缓存";

pub const COPY_THEME_DARK: &str = "深色主题";
pub const COPY_THEME_LIGHT: &str = "浅色主题";

pub const COPY_AB_TITLE: &str = "冻结与原音实时对比";
pub const COPY_AB_SOURCE_FROZEN: &str = "当前试听：冻结音频";
pub const COPY_AB_SOURCE_LIVE: &str = "当前试听：实时源信号";
pub const COPY_AB_TOGGLE_BTN: &str = "切换试听源";
pub const COPY_AB_LOUDNESS_ON: &str = "响度自动校准：开启";
pub const COPY_AB_LOUDNESS_OFF: &str = "响度自动校准：关闭";
pub const COPY_AB_PEAK_WARN: &str = "峰值差异偏大";
pub const COPY_AB_TAIL_WARN: &str = "尾音疑似截断";
pub const COPY_AB_MATCH_OK: &str = "渲染一致性良好";

pub const COPY_STACK_TITLE: &str = "原位并轨无损历史栈";
pub const COPY_STACK_EMPTY: &str = "当前音轨暂无原位并轨快照，执行原位并轨后将自动保存历史版本。";
pub const COPY_STACK_ACTIVE_BADGE: &str = "当前版本";
pub const COPY_STACK_BTN_ROLLBACK: &str = "无损回滚";
pub const COPY_STACK_BTN_DERIVE: &str = "派生对照轨";
pub const COPY_ROLLBACK_CONFIRM_TITLE: &str = "确认回滚至此历史版本？";
pub const COPY_ROLLBACK_CONFIRM_DESC: &str =
    "回滚将完整恢复并轨前的音符片段、效果器参数、路由与自动化曲线，避免误触覆盖当前编辑。";
pub const COPY_ROLLBACK_CONFIRM_YES: &str = "确认无损回滚";
pub const COPY_ROLLBACK_CONFIRM_NO: &str = "取消返回";

pub const COPY_PARTIAL_TITLE: &str = "局部槽位冻结（保留后级实时混音）";
pub const COPY_PARTIAL_DESC: &str =
    "选择冻结截止槽位后，前级乐器与染色效果将写保护并释放算力，后级均衡、动态与发送仍可实时微调。";
pub const COPY_PARTIAL_EMPTY: &str = "当前音轨暂无可用效果器槽位。";
pub const COPY_PARTIAL_SLOT_FROZEN: &str = "已冻结 · 写保护";
pub const COPY_PARTIAL_SLOT_LIVE: &str = "实时可编辑";
pub const COPY_PARTIAL_SLOT_CUTOFF: &str = "冻结截止点";
pub const COPY_PARTIAL_SENDS_OPEN: &str = "后级发送与推子实时放行";
pub const COPY_PARTIAL_BTN_APPLY: &str = "冻结至所选槽位";
pub const COPY_PARTIAL_BTN_UNFREEZE: &str = "解除局部冻结";

pub const COPY_BATCH_TITLE: &str = "多轨批量冻结队列与缓存空间管家";
pub const COPY_BATCH_EMPTY: &str = "暂无可管理的音轨，请先在工程中添加音轨。";
pub const COPY_BATCH_BTN_FREEZE: &str = "批量冻结所选音轨";
pub const COPY_BATCH_BTN_UNFREEZE: &str = "批量解冻所选音轨";
pub const COPY_BATCH_SELECTED: &str = "已勾选";
pub const COPY_BATCH_UNSELECTED: &str = "未勾选";
pub const COPY_BATCH_STATE_FULL: &str = "全轨已冻结";
pub const COPY_BATCH_STATE_PARTIAL: &str = "局部冻结中";
pub const COPY_BATCH_STATE_LIVE: &str = "实时运行";

pub const COPY_CACHE_CLEANUP_BTN: &str = "安全清理孤儿缓存";
pub const COPY_CACHE_SAFE_HINT: &str =
    "仅清理未被引用的失效缓存文件，绝不删除快照栈与活跃冻结音频。";
pub const COPY_CACHE_CONFIRM_TITLE: &str = "确认清理孤儿冻结缓存？";
pub const COPY_CACHE_CONFIRM_YES: &str = "确认安全清理";
pub const COPY_CACHE_CONFIRM_NO: &str = "暂不清理";

pub const COPY_STATUS_READY: &str = "冻结与回滚工作台已就绪";
pub const COPY_STATUS_ROLLBACK_QUEUED: &str = "已确认无损回滚请求，准备恢复所选快照版本";
pub const COPY_STATUS_DERIVE_QUEUED: &str = "已请求从历史快照派生独立对照轨";
pub const COPY_STATUS_PARTIAL_QUEUED: &str = "已提交局部槽位冻结，后级效果与发送保持可调";
pub const COPY_STATUS_UNFREEZE_QUEUED: &str = "已提交解除局部冻结请求";
pub const COPY_STATUS_BATCH_FREEZE_QUEUED: &str = "已提交多轨批量冻结队列";
pub const COPY_STATUS_BATCH_UNFREEZE_QUEUED: &str = "已提交多轨批量解冻队列";
pub const COPY_STATUS_CACHE_CLEANUP_QUEUED: &str = "已确认安全清理失效孤儿缓存文件";

pub const COPY_ACC_ROOT: &str = "冻结与无损回滚工作台主面板";
pub const COPY_ACC_AB_CANVAS: &str = "冻结与原音响度峰值对比图";
pub const COPY_ACC_PARTIAL_CANVAS: &str = "局部槽位冻结效果链状态图";
pub const COPY_ACC_CACHE_CANVAS: &str = "冻结缓存与孤儿空间占比图";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_TAB_STACK,
    COPY_TAB_PARTIAL,
    COPY_TAB_BATCH,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_AB_TITLE,
    COPY_AB_SOURCE_FROZEN,
    COPY_AB_SOURCE_LIVE,
    COPY_AB_TOGGLE_BTN,
    COPY_AB_LOUDNESS_ON,
    COPY_AB_LOUDNESS_OFF,
    COPY_AB_PEAK_WARN,
    COPY_AB_TAIL_WARN,
    COPY_AB_MATCH_OK,
    COPY_STACK_TITLE,
    COPY_STACK_EMPTY,
    COPY_STACK_ACTIVE_BADGE,
    COPY_STACK_BTN_ROLLBACK,
    COPY_STACK_BTN_DERIVE,
    COPY_ROLLBACK_CONFIRM_TITLE,
    COPY_ROLLBACK_CONFIRM_DESC,
    COPY_ROLLBACK_CONFIRM_YES,
    COPY_ROLLBACK_CONFIRM_NO,
    COPY_PARTIAL_TITLE,
    COPY_PARTIAL_DESC,
    COPY_PARTIAL_EMPTY,
    COPY_PARTIAL_SLOT_FROZEN,
    COPY_PARTIAL_SLOT_LIVE,
    COPY_PARTIAL_SLOT_CUTOFF,
    COPY_PARTIAL_SENDS_OPEN,
    COPY_PARTIAL_BTN_APPLY,
    COPY_PARTIAL_BTN_UNFREEZE,
    COPY_BATCH_TITLE,
    COPY_BATCH_EMPTY,
    COPY_BATCH_BTN_FREEZE,
    COPY_BATCH_BTN_UNFREEZE,
    COPY_BATCH_SELECTED,
    COPY_BATCH_UNSELECTED,
    COPY_BATCH_STATE_FULL,
    COPY_BATCH_STATE_PARTIAL,
    COPY_BATCH_STATE_LIVE,
    COPY_CACHE_CLEANUP_BTN,
    COPY_CACHE_SAFE_HINT,
    COPY_CACHE_CONFIRM_TITLE,
    COPY_CACHE_CONFIRM_YES,
    COPY_CACHE_CONFIRM_NO,
    COPY_STATUS_READY,
    COPY_STATUS_ROLLBACK_QUEUED,
    COPY_STATUS_DERIVE_QUEUED,
    COPY_STATUS_PARTIAL_QUEUED,
    COPY_STATUS_UNFREEZE_QUEUED,
    COPY_STATUS_BATCH_FREEZE_QUEUED,
    COPY_STATUS_BATCH_UNFREEZE_QUEUED,
    COPY_STATUS_CACHE_CLEANUP_QUEUED,
    COPY_ACC_ROOT,
    COPY_ACC_AB_CANVAS,
    COPY_ACC_PARTIAL_CANVAS,
    COPY_ACC_CACHE_CANVAS,
];

pub fn format_bytes_human(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let val = bytes as f64;
    if val >= GB {
        format!("{:.2} GB", val / GB)
    } else if val >= MB {
        format!("{:.1} MB", val / MB)
    } else if val >= KB {
        format!("{:.1} KB", val / KB)
    } else {
        format!("{bytes} B")
    }
}

pub fn format_ab_metrics_summary(
    loudness_delta_lu: f32,
    peak_delta_db: f32,
    tail_delta_ms: i32,
    compensation_db: f32,
) -> String {
    format!(
        "响度差 {:+.1} LU · 峰值差 {:+.1} dB · 尾音差 {:+} ms · 补偿 {:+.1} dB",
        loudness_delta_lu, peak_delta_db, tail_delta_ms, compensation_db
    )
}

pub fn format_snapshot_meta(version_number: u32, midi_clips: usize, lanes: usize) -> String {
    format!("第 {version_number} 版 · {midi_clips} 个音符片段 · {lanes} 条自动化")
}

pub fn format_slot_title(slot_index: usize, name: &str) -> String {
    format!("槽位 {} · {}", slot_index + 1, name)
}

pub fn format_orphan_summary(orphan_count: usize, reclaimable_bytes: u64) -> String {
    if orphan_count == 0 {
        "当前无失效孤儿缓存文件".to_owned()
    } else {
        format!(
            "发现 {orphan_count} 个失效孤儿缓存，可释放 {}",
            format_bytes_human(reclaimable_bytes)
        )
    }
}
