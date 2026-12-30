use crate::views::aoip_routing_matrix_ui::state::MatrixCellStatus;

pub const COPY_VIEW_TITLE: &str = "多房间网络音频交叉点路由矩阵";
pub const COPY_VIEW_SUBTITLE: &str = "双网冗余主备状态与发送接收通道调度";
pub const COPY_AXIS_TX_HEADER: &str = "发送端";
pub const COPY_AXIS_RX_HEADER: &str = "接收端";
pub const COPY_AXIS_CORNER_TITLE: &str = "发送 / 接收";
pub const COPY_AXIS_CORNER_SUB: &str = "主备指示灯";

pub const COPY_STATUS_UNPATCHED: &str = "未连接";
pub const COPY_STATUS_PATCHED_PRIMARY: &str = "主链路";
pub const COPY_STATUS_PATCHED_SECONDARY: &str = "备链路";
pub const COPY_STATUS_PATCHED_HITLESS_BOTH: &str = "主备无感";
pub const COPY_STATUS_MUTED: &str = "已静音";
pub const COPY_STATUS_LOCKED: &str = "已锁定";
pub const COPY_STATUS_FAULT: &str = "链路故障";

pub const COPY_LINK_PRIMARY_SHORT: &str = "主";
pub const COPY_LINK_SECONDARY_SHORT: &str = "备";
pub const COPY_LINK_LEGEND: &str = "左灯主网 · 右灯备网 · 绿正常 · 红离线";

pub const COPY_SNAPSHOT_PREFIX: &str = "快照";
pub const COPY_EMPTY_MATRIX_HINT: &str = "当前暂无可用交叉点通道";
pub const COPY_ACC_ROOT: &str = "多房间网络音频交叉点路由矩阵视图";
pub const COPY_ACC_CANVAS: &str = "交叉点路由矩阵与主备链路状态画布";

pub const COPY_DEFAULT_SNAPSHOT: &str = "默认演出路由";
pub const COPY_ROOM_CTRL_A: &str = "控制室甲";
pub const COPY_ROOM_LIVE_B: &str = "录音棚乙";
pub const COPY_ROOM_MIX_C: &str = "混音室丙";
pub const COPY_ROOM_AIR_D: &str = "播出间丁";
pub const COPY_CH_MASTER_L: &str = "主输出左";
pub const COPY_CH_MASTER_R: &str = "主输出右";
pub const COPY_CH_TALKBACK: &str = "对讲母线";
pub const COPY_CH_DRUM_BUS: &str = "鼓组总线";
pub const COPY_CH_VOCAL_MAIN: &str = "主唱干声";
pub const COPY_CH_CUE_MIX: &str = "返听混合";
pub const COPY_CH_STEM_SYNC: &str = "分轨同步";
pub const COPY_CH_PGM_L: &str = "播出左路";
pub const COPY_CH_PGM_R: &str = "播出右路";
pub const COPY_CH_MON_L: &str = "监听左路";
pub const COPY_CH_MON_R: &str = "监听右路";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_AXIS_TX_HEADER,
    COPY_AXIS_RX_HEADER,
    COPY_AXIS_CORNER_TITLE,
    COPY_AXIS_CORNER_SUB,
    COPY_STATUS_UNPATCHED,
    COPY_STATUS_PATCHED_PRIMARY,
    COPY_STATUS_PATCHED_SECONDARY,
    COPY_STATUS_PATCHED_HITLESS_BOTH,
    COPY_STATUS_MUTED,
    COPY_STATUS_LOCKED,
    COPY_STATUS_FAULT,
    COPY_LINK_PRIMARY_SHORT,
    COPY_LINK_SECONDARY_SHORT,
    COPY_LINK_LEGEND,
    COPY_SNAPSHOT_PREFIX,
    COPY_EMPTY_MATRIX_HINT,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_DEFAULT_SNAPSHOT,
    COPY_ROOM_CTRL_A,
    COPY_ROOM_LIVE_B,
    COPY_ROOM_MIX_C,
    COPY_ROOM_AIR_D,
];

#[must_use]
pub fn format_cell_status_zh(status: MatrixCellStatus) -> &'static str {
    match status {
        MatrixCellStatus::Unpatched => COPY_STATUS_UNPATCHED,
        MatrixCellStatus::PatchedPrimary => COPY_STATUS_PATCHED_PRIMARY,
        MatrixCellStatus::PatchedSecondary => COPY_STATUS_PATCHED_SECONDARY,
        MatrixCellStatus::PatchedHitlessBoth => COPY_STATUS_PATCHED_HITLESS_BOTH,
        MatrixCellStatus::Muted => COPY_STATUS_MUTED,
        MatrixCellStatus::Locked => COPY_STATUS_LOCKED,
        MatrixCellStatus::Fault => COPY_STATUS_FAULT,
    }
}

#[must_use]
pub fn format_cell_short_zh(status: MatrixCellStatus) -> &'static str {
    match status {
        MatrixCellStatus::Unpatched => "空",
        MatrixCellStatus::PatchedPrimary => "主",
        MatrixCellStatus::PatchedSecondary => "备",
        MatrixCellStatus::PatchedHitlessBoth => "双",
        MatrixCellStatus::Muted => "静",
        MatrixCellStatus::Locked => "锁",
        MatrixCellStatus::Fault => "障",
    }
}

#[must_use]
pub fn format_gain_centidb_zh(gain_centidb: i16) -> String {
    let whole = gain_centidb / 100;
    let frac = (gain_centidb % 100).unsigned_abs() / 10;
    if gain_centidb > 0 {
        format!("+{whole}.{frac}分贝")
    } else if gain_centidb < 0 {
        format!("{whole}.{frac}分贝")
    } else {
        "0.0分贝".to_string()
    }
}

#[must_use]
pub fn format_snapshot_zh(snapshot_name: &str) -> String {
    format!("{COPY_SNAPSHOT_PREFIX}：{snapshot_name}")
}

#[must_use]
pub fn format_matrix_summary_zh(
    tx_count: usize,
    rx_count: usize,
    patched_count: usize,
    fault_count: usize,
) -> String {
    if fault_count > 0 {
        format!("发送 {tx_count} · 接收 {rx_count} · 已连 {patched_count} · 故障 {fault_count}")
    } else {
        format!("发送 {tx_count} · 接收 {rx_count} · 已连 {patched_count} · 链路正常")
    }
}

#[must_use]
pub fn format_viewport_window_zh(
    row_offset: u16,
    visible_rows: usize,
    total_rows: usize,
    col_offset: u16,
    visible_cols: usize,
    total_cols: usize,
) -> String {
    let r_start = usize::from(row_offset).saturating_add(usize::from(visible_rows > 0));
    let r_end = usize::from(row_offset).saturating_add(visible_rows);
    let c_start = usize::from(col_offset).saturating_add(usize::from(visible_cols > 0));
    let c_end = usize::from(col_offset).saturating_add(visible_cols);
    format!("视口 行 {r_start}-{r_end}/{total_rows} · 列 {c_start}-{c_end}/{total_cols}")
}

#[must_use]
pub fn format_budget_zh(estimated: usize, max_budget: usize) -> String {
    format!("图元 {estimated}/{max_budget}")
}
