pub const COPY_ACC_ROOT: &str = "网络音频时钟与抖动缓冲监控面板";
pub const COPY_ACC_CANVAS: &str =
    "精确时钟同步锁定状态、时钟漂移曲线、抖动缓冲水位、延迟分布直方图与主备冗余切换控制";
pub const COPY_VIEW_TITLE: &str = "时钟与抖动监控";
pub const COPY_VIEW_SUBTITLE: &str = "主从时钟漂移追踪 · 自适应抖动缓冲 · 双链路无感冗余切换";

pub const COPY_PTP_STATUS_LOCKED: &str = "已锁定";
pub const COPY_PTP_STATUS_ACQUIRING: &str = "捕获中";
pub const COPY_PTP_STATUS_HOLDOVER: &str = "保持中";
pub const COPY_PTP_STATUS_FREE_RUN: &str = "自由运行";
pub const COPY_PTP_STATUS_FAULT: &str = "时钟故障";

pub const COPY_LABEL_DOMAIN: &str = "时钟域";
pub const COPY_LABEL_GRANDMASTER: &str = "主时钟";
pub const COPY_LABEL_OFFSET: &str = "时间偏差";
pub const COPY_LABEL_PACKET_LOSS: &str = "丢包率";
pub const COPY_LABEL_DUPLICATE_MERGED: &str = "双流合并包";

pub const COPY_SECTION_DRIFT_CURVE: &str = "时钟漂移曲线";
pub const COPY_SECTION_JITTER_WATERMARK: &str = "抖动缓冲水位";
pub const COPY_SECTION_LATENCY_HISTOGRAM: &str = "延迟分布直方图";
pub const COPY_SECTION_REDUNDANCY: &str = "冗余切换控制";

pub const COPY_DRIFT_UNIT_LABEL: &str = "十亿分比";
pub const COPY_DRIFT_EMPTY: &str = "暂无漂移采样数据";
pub const COPY_HISTOGRAM_EMPTY: &str = "暂无延迟统计数据";
pub const COPY_TARGET_MARKER: &str = "目标水位";
pub const COPY_MAX_MARKER: &str = "上限";

pub const COPY_LINK_PRIMARY_UP: &str = "主链路正常";
pub const COPY_LINK_PRIMARY_DOWN: &str = "主链路中断";
pub const COPY_LINK_SECONDARY_UP: &str = "备链路正常";
pub const COPY_LINK_SECONDARY_DOWN: &str = "备链路中断";
pub const COPY_CURRENT_POLICY: &str = "当前策略";

pub const COPY_MODE_HITLESS_MERGE: &str = "无感合并";
pub const COPY_MODE_PREFER_PRIMARY: &str = "主链优先";
pub const COPY_MODE_PREFER_SECONDARY: &str = "备链优先";
pub const COPY_MODE_LOCK_PRIMARY: &str = "锁定主链";
pub const COPY_MODE_LOCK_SECONDARY: &str = "锁定备链";

pub const COPY_UNIT_NS: &str = "纳秒";
pub const COPY_UNIT_PACKETS: &str = "包";
pub const COPY_UNIT_MS: &str = "毫秒";
pub const COPY_UNIT_PERMILLE: &str = "千分之";

pub const COPY_FOOTER_HEALTHY: &str = "网络音频同步稳定 · 双链路冗余监控运行中";
pub const COPY_FOOTER_DEGRADED: &str = "链路或时钟存在波动 · 请关注漂移曲线与抖动水位";
pub const COPY_FOOTER_FAULT: &str = "检测到时钟或双链路异常 · 建议立即检查冗余切换";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_PTP_STATUS_LOCKED,
    COPY_PTP_STATUS_ACQUIRING,
    COPY_PTP_STATUS_HOLDOVER,
    COPY_PTP_STATUS_FREE_RUN,
    COPY_PTP_STATUS_FAULT,
    COPY_LABEL_DOMAIN,
    COPY_LABEL_GRANDMASTER,
    COPY_LABEL_OFFSET,
    COPY_LABEL_PACKET_LOSS,
    COPY_LABEL_DUPLICATE_MERGED,
    COPY_SECTION_DRIFT_CURVE,
    COPY_SECTION_JITTER_WATERMARK,
    COPY_SECTION_LATENCY_HISTOGRAM,
    COPY_SECTION_REDUNDANCY,
    COPY_DRIFT_UNIT_LABEL,
    COPY_DRIFT_EMPTY,
    COPY_HISTOGRAM_EMPTY,
    COPY_TARGET_MARKER,
    COPY_MAX_MARKER,
    COPY_LINK_PRIMARY_UP,
    COPY_LINK_PRIMARY_DOWN,
    COPY_LINK_SECONDARY_UP,
    COPY_LINK_SECONDARY_DOWN,
    COPY_CURRENT_POLICY,
    COPY_MODE_HITLESS_MERGE,
    COPY_MODE_PREFER_PRIMARY,
    COPY_MODE_PREFER_SECONDARY,
    COPY_MODE_LOCK_PRIMARY,
    COPY_MODE_LOCK_SECONDARY,
    COPY_UNIT_NS,
    COPY_UNIT_PACKETS,
    COPY_UNIT_MS,
    COPY_UNIT_PERMILLE,
    COPY_FOOTER_HEALTHY,
    COPY_FOOTER_DEGRADED,
    COPY_FOOTER_FAULT,
];

#[must_use]
pub fn format_domain_zh(domain: u8) -> String {
    format!("{COPY_LABEL_DOMAIN} {domain}")
}

#[must_use]
pub fn format_offset_ns_zh(offset_ns: i64) -> String {
    if offset_ns > 0 {
        format!("{COPY_LABEL_OFFSET} +{offset_ns} {COPY_UNIT_NS}")
    } else {
        format!("{COPY_LABEL_OFFSET} {offset_ns} {COPY_UNIT_NS}")
    }
}

#[must_use]
pub fn format_packet_loss_zh(permille: u16) -> String {
    let whole = permille / 10;
    let frac = permille % 10;
    format!("{COPY_LABEL_PACKET_LOSS} {whole}.{frac}%")
}

#[must_use]
pub fn format_duplicate_merged_zh(count: u64) -> String {
    format!("{COPY_LABEL_DUPLICATE_MERGED} {count}")
}

#[must_use]
pub fn format_jitter_depth_zh(depth: u16, target: u16, max_depth: u16) -> String {
    format!(
        "当前 {depth} / {COPY_TARGET_MARKER} {target} / {COPY_MAX_MARKER} {max_depth} {COPY_UNIT_PACKETS}"
    )
}

#[must_use]
pub fn format_drift_range_zh(min_ppb: i32, max_ppb: i32) -> String {
    format!("范围 {min_ppb} 至 {max_ppb} {COPY_DRIFT_UNIT_LABEL}")
}

#[must_use]
pub fn format_link_state_zh(is_primary: bool, up: bool) -> &'static str {
    match (is_primary, up) {
        (true, true) => COPY_LINK_PRIMARY_UP,
        (true, false) => COPY_LINK_PRIMARY_DOWN,
        (false, true) => COPY_LINK_SECONDARY_UP,
        (false, false) => COPY_LINK_SECONDARY_DOWN,
    }
}
