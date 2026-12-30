pub const COPY_PANEL_TITLE: &str = "音频路由矩阵";
pub const COPY_PANEL_SUBTITLE: &str = "交叉点开关网格、反馈环告警灯与发送增益指示";
pub const COPY_FOOTER_HINT: &str = "点击网格开关交叉点，点击行头或列头静音总线，拖动底部滑条调节发送增益";

pub const COPY_ACC_PANEL_ROOT: &str = "音频路由矩阵与反馈环保护面板";
pub const COPY_ACC_MATRIX_GRID: &str = "八乘八音频总线交叉点开关网格";
pub const COPY_ACC_FEEDBACK_LED: &str = "反馈环告警指示灯";
pub const COPY_ACC_SEND_GAIN: &str = "选中交叉点发送增益指示条";

pub const COPY_HEADER_SOURCE_AXIS: &str = "源总线";
pub const COPY_HEADER_DEST_AXIS: &str = "目标总线";
pub const COPY_FEEDBACK_SAFE: &str = "回路安全";
pub const COPY_FEEDBACK_ALERT: &str = "反馈告警";
pub const COPY_GUARD_ON: &str = "防环已开";
pub const COPY_GUARD_OFF: &str = "防环已关";
pub const COPY_BTN_CLEAR_LOOPS: &str = "消除反馈环";
pub const COPY_BTN_PRESET: &str = "默认路由";
pub const COPY_BTN_CLEAR_ALL: &str = "全部清空";

pub const COPY_CELL_ON: &str = "通";
pub const COPY_CELL_MUTE: &str = "静";
pub const COPY_CELL_LOOP: &str = "环";
pub const COPY_TAP_PRE: &str = "推前";
pub const COPY_TAP_POST: &str = "推后";

pub const COPY_INSPECTOR_TITLE: &str = "当前交叉点";
pub const COPY_INSPECTOR_ACTIVE: &str = "已连通";
pub const COPY_INSPECTOR_INACTIVE: &str = "已断开";
pub const COPY_INSPECTOR_GAIN_LABEL: &str = "发送增益";
pub const COPY_INSPECTOR_LOOP_WARN: &str = "检测到闭合反馈环路";
pub const COPY_INSPECTOR_LOOP_BLOCKED: &str = "已拦截会触发反馈环的连接";
pub const COPY_INSPECTOR_LOOP_OK: &str = "当前连接无反馈风险";
pub const COPY_INSPECTOR_TOGGLE_CONNECT: &str = "切换连通";
pub const COPY_INSPECTOR_TOGGLE_MUTE: &str = "切换静音";

pub const COPY_BUS_0: &str = "主唱总线";
pub const COPY_BUS_1: &str = "鼓组总线";
pub const COPY_BUS_2: &str = "贝斯总线";
pub const COPY_BUS_3: &str = "和声总线";
pub const COPY_BUS_4: &str = "混响发送";
pub const COPY_BUS_5: &str = "延时发送";
pub const COPY_BUS_6: &str = "平行压缩";
pub const COPY_BUS_7: &str = "监听母线";

pub const COPY_DEFAULT_BUS_LABELS: [&str; 8] = [
    COPY_BUS_0,
    COPY_BUS_1,
    COPY_BUS_2,
    COPY_BUS_3,
    COPY_BUS_4,
    COPY_BUS_5,
    COPY_BUS_6,
    COPY_BUS_7,
];

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_FOOTER_HINT,
    COPY_ACC_PANEL_ROOT,
    COPY_ACC_MATRIX_GRID,
    COPY_ACC_FEEDBACK_LED,
    COPY_ACC_SEND_GAIN,
    COPY_HEADER_SOURCE_AXIS,
    COPY_HEADER_DEST_AXIS,
    COPY_FEEDBACK_SAFE,
    COPY_FEEDBACK_ALERT,
    COPY_GUARD_ON,
    COPY_GUARD_OFF,
    COPY_BTN_CLEAR_LOOPS,
    COPY_BTN_PRESET,
    COPY_BTN_CLEAR_ALL,
    COPY_CELL_ON,
    COPY_CELL_MUTE,
    COPY_CELL_LOOP,
    COPY_TAP_PRE,
    COPY_TAP_POST,
    COPY_INSPECTOR_TITLE,
    COPY_INSPECTOR_ACTIVE,
    COPY_INSPECTOR_INACTIVE,
    COPY_INSPECTOR_GAIN_LABEL,
    COPY_INSPECTOR_LOOP_WARN,
    COPY_INSPECTOR_LOOP_BLOCKED,
    COPY_INSPECTOR_LOOP_OK,
    COPY_INSPECTOR_TOGGLE_CONNECT,
    COPY_INSPECTOR_TOGGLE_MUTE,
    COPY_BUS_0,
    COPY_BUS_1,
    COPY_BUS_2,
    COPY_BUS_3,
    COPY_BUS_4,
    COPY_BUS_5,
    COPY_BUS_6,
    COPY_BUS_7,
];

#[must_use]
pub fn format_gain_db(gain_db: f32) -> String {
    if !gain_db.is_finite() || gain_db <= -59.95 {
        return "-∞ dB".to_string();
    }
    format!("{gain_db:+.1} dB")
}

#[must_use]
pub fn format_gain_short(gain_db: f32) -> String {
    if !gain_db.is_finite() || gain_db <= -59.95 {
        return "-∞".to_string();
    }
    format!("{gain_db:+.0}")
}

#[must_use]
pub fn format_active_routes_badge(active: usize, total: usize) -> String {
    format!("连通 {active}/{total}")
}

#[must_use]
pub fn format_loop_count_badge(loop_cells: usize) -> String {
    if loop_cells == 0 {
        return COPY_FEEDBACK_SAFE.to_string();
    }
    format!("{COPY_FEEDBACK_ALERT} {loop_cells}")
}

#[must_use]
pub fn format_selected_route_pair(src: &str, dst: &str) -> String {
    format!("{src} → {dst}")
}
