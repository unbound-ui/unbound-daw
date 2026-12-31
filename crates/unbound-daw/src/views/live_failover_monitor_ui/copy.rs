pub const COPY_PANEL_TITLE: &str = "现场演出双机热备与转场监控";
pub const COPY_STAGE_PREFIX: &str = "舞台";
pub const COPY_CUE_PREFIX: &str = "当前提示段";
pub const COPY_PRIMARY_MACHINE: &str = "主机甲";
pub const COPY_STANDBY_MACHINE: &str = "备机乙";
pub const COPY_ROLE_PRIMARY: &str = "当前主控";
pub const COPY_ROLE_STANDBY: &str = "热备待命";
pub const COPY_ROLE_ISOLATED: &str = "隔离离线";
pub const COPY_HEALTH_HEALTHY: &str = "运行健康";
pub const COPY_HEALTH_WARNING: &str = "性能预警";
pub const COPY_HEALTH_CRITICAL: &str = "严重告警";
pub const COPY_HEALTH_OFFLINE: &str = "节点失联";
pub const COPY_LINK_SYNCED: &str = "双机同步正常";
pub const COPY_LINK_DEGRADED: &str = "链路质量下降";
pub const COPY_LINK_SWITCHING: &str = "正在执行切换";
pub const COPY_LINK_FAILED_OVER: &str = "备机已接管";
pub const COPY_LINK_DISCONNECTED: &str = "备机心跳中断";
pub const COPY_MODE_AUTO: &str = "自动热备";
pub const COPY_MODE_MANUAL: &str = "手动预备";
pub const COPY_MODE_LOCKED: &str = "锁定保护";
pub const COPY_METRIC_HEARTBEAT: &str = "心跳延迟";
pub const COPY_METRIC_DRIFT: &str = "时钟偏差";
pub const COPY_METRIC_CPU: &str = "处理器负载";
pub const COPY_METRIC_BUFFER: &str = "音频缓冲占用";
pub const COPY_METRIC_PACKET_LOSS: &str = "网络丢包率";
pub const COPY_METRIC_LAST_SWITCH: &str = "最近切换耗时";
pub const COPY_METRIC_SWITCH_COUNT: &str = "累计切换次数";
pub const COPY_SYNC_CHECKSUM_OK: &str = "状态校验一致";
pub const COPY_SYNC_CHECKSUM_ERR: &str = "状态校验偏移";
pub const COPY_BRIDGE_TITLE: &str = "双机同步桥";
pub const COPY_MACHINE_MUTED: &str = "输出已静音";
pub const COPY_MACHINE_LIVE: &str = "输出已放行";
pub const COPY_ACTION_SWITCHOVER: &str = "手动切备";
pub const COPY_ACTION_SWITCH_BACK: &str = "回切主机";
pub const COPY_ACTION_DRY_RUN: &str = "演练预检";
pub const COPY_ACTION_LOCK_ON: &str = "保护锁定";
pub const COPY_ACTION_LOCK_OFF: &str = "解除锁定";
pub const COPY_ACTION_ACK_ALERTS: &str = "确认告警";
pub const COPY_TIMELINE_TITLE: &str = "转场遥测时间轴";
pub const COPY_TIMELINE_EMPTY: &str = "等待遥测采样数据";
pub const COPY_TIMELINE_THRESHOLD: &str = "告警门限";
pub const COPY_EVENTS_TITLE: &str = "切换与异常事件日志";
pub const COPY_EVENTS_EMPTY: &str = "暂无异常或切换记录";
pub const COPY_ALERT_HEALTHY: &str = "双机热备状态稳定，随时可无感接管";
pub const COPY_ALERT_WARNING: &str = "检测到链路抖动或时钟漂移，请留意演练预检";
pub const COPY_ALERT_CRITICAL: &str = "检测到高危故障或失联，建议立即执行应急切备";
pub const COPY_ALERT_LOCKED_BLOCK: &str = "保护锁已启用，当前禁止触发切换";
pub const COPY_EVENT_SWITCHOVER_DONE: &str = "已完成双机主备角色切换";
pub const COPY_EVENT_SWITCH_BACK_DONE: &str = "已恢复主机甲为主控节点";
pub const COPY_EVENT_DRY_RUN_DONE: &str = "演练预检通过，热备通道就绪";
pub const COPY_EVENT_ALERTS_ACKED: &str = "操作员已确认当前告警";
pub const COPY_UNIT_MS: &str = "毫秒";
pub const COPY_UNIT_US: &str = "微秒";
pub const COPY_UNIT_PERCENT: &str = "百分之";
pub const COPY_UNIT_COUNT: &str = "次";
pub const COPY_FOOTER_READY: &str = "演出保护模式已开启";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", COPY_PANEL_TITLE),
    ("stage_prefix", COPY_STAGE_PREFIX),
    ("cue_prefix", COPY_CUE_PREFIX),
    ("primary_machine", COPY_PRIMARY_MACHINE),
    ("standby_machine", COPY_STANDBY_MACHINE),
    ("role_primary", COPY_ROLE_PRIMARY),
    ("role_standby", COPY_ROLE_STANDBY),
    ("role_isolated", COPY_ROLE_ISOLATED),
    ("health_healthy", COPY_HEALTH_HEALTHY),
    ("health_warning", COPY_HEALTH_WARNING),
    ("health_critical", COPY_HEALTH_CRITICAL),
    ("health_offline", COPY_HEALTH_OFFLINE),
    ("link_synced", COPY_LINK_SYNCED),
    ("link_degraded", COPY_LINK_DEGRADED),
    ("link_switching", COPY_LINK_SWITCHING),
    ("link_failed_over", COPY_LINK_FAILED_OVER),
    ("link_disconnected", COPY_LINK_DISCONNECTED),
    ("mode_auto", COPY_MODE_AUTO),
    ("mode_manual", COPY_MODE_MANUAL),
    ("mode_locked", COPY_MODE_LOCKED),
    ("metric_heartbeat", COPY_METRIC_HEARTBEAT),
    ("metric_drift", COPY_METRIC_DRIFT),
    ("metric_cpu", COPY_METRIC_CPU),
    ("metric_buffer", COPY_METRIC_BUFFER),
    ("metric_packet_loss", COPY_METRIC_PACKET_LOSS),
    ("metric_last_switch", COPY_METRIC_LAST_SWITCH),
    ("metric_switch_count", COPY_METRIC_SWITCH_COUNT),
    ("sync_checksum_ok", COPY_SYNC_CHECKSUM_OK),
    ("sync_checksum_err", COPY_SYNC_CHECKSUM_ERR),
    ("bridge_title", COPY_BRIDGE_TITLE),
    ("machine_muted", COPY_MACHINE_MUTED),
    ("machine_live", COPY_MACHINE_LIVE),
    ("action_switchover", COPY_ACTION_SWITCHOVER),
    ("action_switch_back", COPY_ACTION_SWITCH_BACK),
    ("action_dry_run", COPY_ACTION_DRY_RUN),
    ("action_lock_on", COPY_ACTION_LOCK_ON),
    ("action_lock_off", COPY_ACTION_LOCK_OFF),
    ("action_ack_alerts", COPY_ACTION_ACK_ALERTS),
    ("timeline_title", COPY_TIMELINE_TITLE),
    ("timeline_empty", COPY_TIMELINE_EMPTY),
    ("timeline_threshold", COPY_TIMELINE_THRESHOLD),
    ("events_title", COPY_EVENTS_TITLE),
    ("events_empty", COPY_EVENTS_EMPTY),
    ("alert_healthy", COPY_ALERT_HEALTHY),
    ("alert_warning", COPY_ALERT_WARNING),
    ("alert_critical", COPY_ALERT_CRITICAL),
    ("alert_locked_block", COPY_ALERT_LOCKED_BLOCK),
    ("event_switchover_done", COPY_EVENT_SWITCHOVER_DONE),
    ("event_switch_back_done", COPY_EVENT_SWITCH_BACK_DONE),
    ("event_dry_run_done", COPY_EVENT_DRY_RUN_DONE),
    ("event_alerts_acked", COPY_EVENT_ALERTS_ACKED),
    ("unit_ms", COPY_UNIT_MS),
    ("unit_us", COPY_UNIT_US),
    ("unit_percent", COPY_UNIT_PERCENT),
    ("unit_count", COPY_UNIT_COUNT),
    ("footer_ready", COPY_FOOTER_READY),
];

#[must_use]
pub fn copy_text(key: &str) -> &'static str {
    for &(entry_key, entry_val) in UI_COPY_CATALOG {
        if entry_key == key {
            return entry_val;
        }
    }
    COPY_PANEL_TITLE
}
