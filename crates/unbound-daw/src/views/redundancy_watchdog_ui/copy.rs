pub const COPY_ACC_ROOT: &str = "冗余热备看门狗监控面板";
pub const COPY_ACC_CANVAS: &str = "冗余热备看门狗状态画布";
pub const COPY_PANEL_TITLE: &str = "冗余热备看门狗";
pub const COPY_PANEL_SUBTITLE: &str = "主备节点心跳监测、时钟同步校验与无感热切控制";

pub const COPY_STATUS_ALL_NOMINAL: &str = "双机热备正常";
pub const COPY_STATUS_DEGRADED: &str = "存在降级风险";
pub const COPY_STATUS_CRITICAL: &str = "需要立即介入";

pub const COPY_ROLE_PRIMARY: &str = "主用引擎";
pub const COPY_ROLE_HOT_STANDBY: &str = "热备引擎";
pub const COPY_ROLE_COLD_SPARE: &str = "冷备节点";
pub const COPY_ROLE_MONITOR: &str = "仲裁监视";

pub const COPY_HEALTH_HEALTHY: &str = "运行正常";
pub const COPY_HEALTH_DEGRADED: &str = "性能降级";
pub const COPY_HEALTH_UNRESPONSIVE: &str = "心跳超时";
pub const COPY_HEALTH_OFFLINE: &str = "节点离线";

pub const COPY_POLICY_AUTO: &str = "自动无感切换";
pub const COPY_POLICY_ASSISTED: &str = "确认后切换";
pub const COPY_POLICY_LOCKED: &str = "锁定仅手动";

pub const COPY_SEVERITY_INFO: &str = "通知";
pub const COPY_SEVERITY_WARNING: &str = "告警";
pub const COPY_SEVERITY_CRITICAL: &str = "严重";

pub const COPY_ARMED_ON: &str = "热切守卫已布防";
pub const COPY_ARMED_OFF: &str = "热切守卫已暂停";

pub const COPY_CLOCK_LOCKED: &str = "时钟已锁定";
pub const COPY_CLOCK_UNLOCKED: &str = "时钟未锁定";

pub const COPY_SECTION_NODES: &str = "节点健康状态";
pub const COPY_SECTION_HEARTBEAT: &str = "心跳往返延迟趋势";
pub const COPY_SECTION_EVENTS: &str = "最近切换与告警记录";

pub const COPY_LABEL_RTT: &str = "心跳延迟";
pub const COPY_LABEL_CPU: &str = "处理负载";
pub const COPY_LABEL_SYNC_LAG: &str = "同步滞后";
pub const COPY_LABEL_UNDERRUNS: &str = "缓冲欠载";
pub const COPY_LABEL_MISSED: &str = "丢包次数";
pub const COPY_LABEL_SWITCHOVERS: &str = "累计切换";
pub const COPY_LABEL_NO_EVENTS: &str = "暂无切换或告警记录";

pub const COPY_BTN_POLICY: &str = "切换策略";
pub const COPY_BTN_ARM_TOGGLE: &str = "切换布防";
pub const COPY_BTN_MANUAL_FAILOVER: &str = "手动热切主备";
pub const COPY_BTN_ACK_ALERTS: &str = "确认告警";
pub const COPY_BTN_RESET_COUNTERS: &str = "清零统计";

pub const COPY_EVENT_MANUAL_SWITCH: &str = "已完成主备节点手动热切";
pub const COPY_EVENT_AUTO_ARM_ON: &str = "热切守卫已重新布防";
pub const COPY_EVENT_AUTO_ARM_OFF: &str = "热切守卫已暂停自动动作";
pub const COPY_EVENT_FAILOVER_BLOCKED: &str = "当前没有可用热备节点，热切已阻止";
pub const COPY_EVENT_FAILOVER_LOCKED: &str = "当前策略为锁定仅手动，请先切换策略或解除锁定";
pub const COPY_EVENT_COUNTERS_RESET: &str = "已清零累计切换与欠载统计";
pub const COPY_EVENT_ALERTS_ACKED: &str = "已确认全部待处理告警";

pub const COPY_DEFAULT_PRIMARY_NAME: &str = "主机甲（演出主控）";
pub const COPY_DEFAULT_STANDBY_NAME: &str = "主机乙（热备镜像）";
pub const COPY_DEFAULT_COLD_NAME: &str = "主机丙（冷备归档）";
pub const COPY_DEFAULT_MONITOR_NAME: &str = "仲裁节点丁";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_STATUS_ALL_NOMINAL,
    COPY_STATUS_DEGRADED,
    COPY_STATUS_CRITICAL,
    COPY_ROLE_PRIMARY,
    COPY_ROLE_HOT_STANDBY,
    COPY_ROLE_COLD_SPARE,
    COPY_ROLE_MONITOR,
    COPY_HEALTH_HEALTHY,
    COPY_HEALTH_DEGRADED,
    COPY_HEALTH_UNRESPONSIVE,
    COPY_HEALTH_OFFLINE,
    COPY_POLICY_AUTO,
    COPY_POLICY_ASSISTED,
    COPY_POLICY_LOCKED,
    COPY_SEVERITY_INFO,
    COPY_SEVERITY_WARNING,
    COPY_SEVERITY_CRITICAL,
    COPY_ARMED_ON,
    COPY_ARMED_OFF,
    COPY_CLOCK_LOCKED,
    COPY_CLOCK_UNLOCKED,
    COPY_SECTION_NODES,
    COPY_SECTION_HEARTBEAT,
    COPY_SECTION_EVENTS,
    COPY_LABEL_RTT,
    COPY_LABEL_CPU,
    COPY_LABEL_SYNC_LAG,
    COPY_LABEL_UNDERRUNS,
    COPY_LABEL_MISSED,
    COPY_LABEL_SWITCHOVERS,
    COPY_LABEL_NO_EVENTS,
    COPY_BTN_POLICY,
    COPY_BTN_ARM_TOGGLE,
    COPY_BTN_MANUAL_FAILOVER,
    COPY_BTN_ACK_ALERTS,
    COPY_BTN_RESET_COUNTERS,
    COPY_EVENT_MANUAL_SWITCH,
    COPY_EVENT_AUTO_ARM_ON,
    COPY_EVENT_AUTO_ARM_OFF,
    COPY_EVENT_FAILOVER_BLOCKED,
    COPY_EVENT_FAILOVER_LOCKED,
    COPY_EVENT_COUNTERS_RESET,
    COPY_EVENT_ALERTS_ACKED,
    COPY_DEFAULT_PRIMARY_NAME,
    COPY_DEFAULT_STANDBY_NAME,
    COPY_DEFAULT_COLD_NAME,
    COPY_DEFAULT_MONITOR_NAME,
];
