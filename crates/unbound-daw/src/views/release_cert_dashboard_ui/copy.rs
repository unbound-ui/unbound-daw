pub const COPY_DASHBOARD_TITLE: &str = "发布认证总控仪表盘";
pub const COPY_DASHBOARD_SUBTITLE: &str = "全链路压力认证、确定性回放校验与商业发布门禁总览";

pub const COPY_VERDICT_APPROVED: &str = "通过发布门禁";
pub const COPY_VERDICT_DEGRADED: &str = "存在降级告警";
pub const COPY_VERDICT_BLOCKED: &str = "阻断发版";

pub const COPY_ACTION_RUN_128_CERT: &str = "运行 128 轨压力认证";
pub const COPY_ACTION_RESET_CERT: &str = "重置认证状态";
pub const COPY_ACTION_COMPACT_ON: &str = "切换紧凑视图";
pub const COPY_ACTION_COMPACT_OFF: &str = "展开完整视图";

pub const COPY_FILTER_LABEL: &str = "场景筛选";
pub const COPY_FILTER_ALL: &str = "全部场景";
pub const COPY_FILTER_PASSED: &str = "仅看通过";
pub const COPY_FILTER_ATTENTION: &str = "告警与阻断";

pub const COPY_SERIES_LABEL: &str = "趋势指标";
pub const COPY_SERIES_CPU: &str = "音频负载趋势";
pub const COPY_SERIES_MEMORY: &str = "内存占用趋势";
pub const COPY_SERIES_FPS: &str = "界面帧率趋势";

pub const COPY_BANNER_FINGERPRINT_LABEL: &str = "黄金基准指纹";
pub const COPY_BANNER_REPLAY_CERTIFIED: &str = "实时与离线回放一致";
pub const COPY_BANNER_REPLAY_MISMATCH: &str = "回放一致性待复核";
pub const COPY_BANNER_XRUN_ZERO: &str = "零音频断音";
pub const COPY_BANNER_XRUN_NONZERO: &str = "检测到音频断音";
pub const COPY_BANNER_SIGNAL_CLEAN: &str = "零异常采样值";
pub const COPY_BANNER_SIGNAL_FAULT: &str = "检测到异常采样值";

pub const COPY_SECTION_SLA_GRID: &str = "六项核心达标指标卡";
pub const COPY_SECTION_SCENARIO_MATRIX: &str = "五场景压力认证矩阵";
pub const COPY_SECTION_TREND_CHART: &str = "实时负载走势曲线";

pub const COPY_SLA_CPU_TITLE: &str = "实时音频处理器九九分位";
pub const COPY_SLA_CPU_THRESHOLD: &str = "上限 65.0%";
pub const COPY_SLA_MEM_TITLE: &str = "峰值内存占用";
pub const COPY_SLA_MEM_THRESHOLD: &str = "上限 1024 兆字节";
pub const COPY_SLA_FPS_TITLE: &str = "界面最低帧率";
pub const COPY_SLA_FPS_THRESHOLD: &str = "下限 60.0 帧/秒";
pub const COPY_SLA_PRIM_TITLE: &str = "单帧图元峰值";
pub const COPY_SLA_PRIM_THRESHOLD: &str = "上限 2400 图元";
pub const COPY_SLA_REPLAY_TITLE: &str = "实时与离线最大误差";
pub const COPY_SLA_REPLAY_THRESHOLD: &str = "上限百万分之一";
pub const COPY_SLA_RTO_TITLE: &str = "崩溃热备恢复耗时";
pub const COPY_SLA_RTO_THRESHOLD: &str = "上限 1500 毫秒";

pub const COPY_SCENARIO_128_TRACK_NAME: &str = "128 轨全开商用工程";
pub const COPY_SCENARIO_128_TRACK_DESC: &str = "满轨播放、总线效果链与实时多表头并发压测";
pub const COPY_SCENARIO_AUTOMATION_NAME: &str = "密集自动化风暴";
pub const COPY_SCENARIO_AUTOMATION_DESC: &str = "高频参数包络与平滑插值并发调度压测";
pub const COPY_SCENARIO_UNDO_REDO_NAME: &str = "高频撤销重做冲击";
pub const COPY_SCENARIO_UNDO_REDO_DESC: &str = "连续状态回滚与工程快照一致性校验";
pub const COPY_SCENARIO_MULTI_STUDIO_NAME: &str = "多工作台连续切换";
pub const COPY_SCENARIO_MULTI_STUDIO_DESC: &str = "混音、编曲、母带与修复工作台快速切换稳定性校验";
pub const COPY_SCENARIO_LONG_MIXDOWN_NAME: &str = "60 分钟长工程缩混";
pub const COPY_SCENARIO_LONG_MIXDOWN_DESC: &str = "长时间连续渲染内存零泄漏与黄金指纹一致性校验";

pub const COPY_TABLE_COL_SCENARIO: &str = "压测场景";
pub const COPY_TABLE_COL_CPU: &str = "音频负载";
pub const COPY_TABLE_COL_MEM: &str = "内存峰值";
pub const COPY_TABLE_COL_FPS: &str = "最低帧率";
pub const COPY_TABLE_COL_REPLAY: &str = "回放误差";
pub const COPY_TABLE_COL_STATUS: &str = "门禁结论";

pub const COPY_UNIT_MIB: &str = "兆字节";
pub const COPY_UNIT_FPS: &str = "帧/秒";
pub const COPY_UNIT_MS: &str = "毫秒";
pub const COPY_UNIT_PRIMITIVES: &str = "图元";
pub const COPY_UNIT_TRACKS: &str = "轨";

pub const COPY_CHART_REF_LIMIT: &str = "达标红线";
pub const COPY_CHART_SAMPLES_LABEL: &str = "采样点数";
pub const COPY_EMPTY_FILTER_NOTICE: &str = "当前筛选条件下无匹配场景，请切换为全部场景查看完整矩阵";

pub const COPY_STATUS_READY: &str = "发布认证总控就绪，可随时触发 128 轨全链路压力认证";
pub const COPY_STATUS_CERT_COMPLETED: &str =
    "已完成 128 轨全链路压力认证与确定性回放校验，发布门禁通过";
pub const COPY_STATUS_CERT_DEGRADED: &str = "已完成全链路压力认证，部分指标接近门禁阈值，建议复核";
pub const COPY_STATUS_CERT_BLOCKED: &str = "检测到关键门禁指标超限，当前版本已阻断发版";
pub const COPY_STATUS_FILTER_UPDATED: &str = "已更新压测场景筛选条件";
pub const COPY_STATUS_SERIES_UPDATED: &str = "已切换实时负载走势曲线指标";
pub const COPY_STATUS_SCENARIO_SELECTED: &str = "已定位所选压测场景的详细达标数据";
pub const COPY_STATUS_RESET_DONE: &str = "已重置认证基准数据，恢复至默认待检状态";

pub const COPY_ACC_ROOT: &str = "商业发布认证总控仪表盘";
pub const COPY_ACC_HEADER: &str = "发布签核状态与快捷操作栏";
pub const COPY_ACC_MAIN_CANVAS: &str = "六项达标指标卡、五场景压测矩阵与实时负载走势图";
pub const COPY_ACC_FOOTER: &str = "发布门禁实时状态提示栏";

pub const UI_COPY_CATALOG: [&str; 65] = [
    COPY_DASHBOARD_TITLE,
    COPY_DASHBOARD_SUBTITLE,
    COPY_VERDICT_APPROVED,
    COPY_VERDICT_DEGRADED,
    COPY_VERDICT_BLOCKED,
    COPY_ACTION_RUN_128_CERT,
    COPY_ACTION_RESET_CERT,
    COPY_ACTION_COMPACT_ON,
    COPY_ACTION_COMPACT_OFF,
    COPY_FILTER_LABEL,
    COPY_FILTER_ALL,
    COPY_FILTER_PASSED,
    COPY_FILTER_ATTENTION,
    COPY_SERIES_LABEL,
    COPY_SERIES_CPU,
    COPY_SERIES_MEMORY,
    COPY_SERIES_FPS,
    COPY_BANNER_FINGERPRINT_LABEL,
    COPY_BANNER_REPLAY_CERTIFIED,
    COPY_BANNER_REPLAY_MISMATCH,
    COPY_BANNER_XRUN_ZERO,
    COPY_BANNER_XRUN_NONZERO,
    COPY_BANNER_SIGNAL_CLEAN,
    COPY_BANNER_SIGNAL_FAULT,
    COPY_SECTION_SLA_GRID,
    COPY_SECTION_SCENARIO_MATRIX,
    COPY_SECTION_TREND_CHART,
    COPY_SLA_CPU_TITLE,
    COPY_SLA_CPU_THRESHOLD,
    COPY_SLA_MEM_TITLE,
    COPY_SLA_MEM_THRESHOLD,
    COPY_SLA_FPS_TITLE,
    COPY_SLA_FPS_THRESHOLD,
    COPY_SLA_PRIM_TITLE,
    COPY_SLA_PRIM_THRESHOLD,
    COPY_SLA_REPLAY_TITLE,
    COPY_SLA_REPLAY_THRESHOLD,
    COPY_SLA_RTO_TITLE,
    COPY_SLA_RTO_THRESHOLD,
    COPY_SCENARIO_128_TRACK_NAME,
    COPY_SCENARIO_128_TRACK_DESC,
    COPY_SCENARIO_AUTOMATION_NAME,
    COPY_SCENARIO_AUTOMATION_DESC,
    COPY_SCENARIO_UNDO_REDO_NAME,
    COPY_SCENARIO_UNDO_REDO_DESC,
    COPY_SCENARIO_MULTI_STUDIO_NAME,
    COPY_SCENARIO_MULTI_STUDIO_DESC,
    COPY_SCENARIO_LONG_MIXDOWN_NAME,
    COPY_SCENARIO_LONG_MIXDOWN_DESC,
    COPY_TABLE_COL_SCENARIO,
    COPY_TABLE_COL_CPU,
    COPY_TABLE_COL_MEM,
    COPY_TABLE_COL_FPS,
    COPY_TABLE_COL_REPLAY,
    COPY_TABLE_COL_STATUS,
    COPY_UNIT_MIB,
    COPY_UNIT_FPS,
    COPY_UNIT_MS,
    COPY_UNIT_PRIMITIVES,
    COPY_UNIT_TRACKS,
    COPY_CHART_REF_LIMIT,
    COPY_CHART_SAMPLES_LABEL,
    COPY_EMPTY_FILTER_NOTICE,
    COPY_STATUS_READY,
    COPY_STATUS_CERT_COMPLETED,
];
