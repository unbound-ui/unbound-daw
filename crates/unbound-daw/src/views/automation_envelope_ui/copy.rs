pub const COPY_TITLE: &str = "自动化包络节点编辑器";
pub const COPY_SUBTITLE: &str = "节点曲线绘制与模式状态监控";

pub const COPY_MODE_READ: &str = "读取";
pub const COPY_MODE_WRITE: &str = "覆写";
pub const COPY_MODE_TOUCH: &str = "轻触";
pub const COPY_MODE_LATCH: &str = "锁定";
pub const COPY_MODE_TRIM: &str = "微调";

pub const COPY_CURVE_STEP: &str = "阶梯";
pub const COPY_CURVE_LINEAR: &str = "线性";
pub const COPY_CURVE_EXPONENTIAL: &str = "指数";
pub const COPY_CURVE_SCURVE: &str = "双弯曲线";
pub const COPY_CURVE_BEZIER: &str = "三次贝塞尔";

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM_ANALOG: &str = "暖色模拟";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比";

pub const COPY_STATUS_IDLE: &str = "就绪";
pub const COPY_STATUS_TOUCHING: &str = "触摸接管中";
pub const COPY_STATUS_RECORDING: &str = "录制写入中";
pub const COPY_STATUS_OVERRIDE: &str = "人工覆盖";

pub const COPY_PANEL_LANES: &str = "包络通道";
pub const COPY_PANEL_CANVAS: &str = "曲线节点画布";
pub const COPY_PANEL_INSPECTOR: &str = "节点检查器";
pub const COPY_PANEL_THINNING: &str = "抽稀指标";

pub const COPY_LABEL_NODE_ID: &str = "节点编号";
pub const COPY_LABEL_TICK: &str = "时基刻度";
pub const COPY_LABEL_VALUE: &str = "参数数值";
pub const COPY_LABEL_CURVE: &str = "插值曲线";
pub const COPY_LABEL_TOUCH_RETURN: &str = "轻触回退";
pub const COPY_LABEL_TRIM_OFFSET: &str = "微调偏移";
pub const COPY_LABEL_SNAP: &str = "网格吸附";
pub const COPY_LABEL_ENABLED: &str = "已启用";
pub const COPY_LABEL_DISABLED: &str = "已停用";
pub const COPY_LABEL_LOCKED: &str = "已锁定";
pub const COPY_LABEL_TOUCH_REC: &str = "触摸录制点";
pub const COPY_LABEL_NO_SELECTION: &str = "未选中节点";
pub const COPY_LABEL_ORIGINAL: &str = "原始点数";
pub const COPY_LABEL_SIMPLIFIED: &str = "抽稀点数";
pub const COPY_LABEL_COMPRESSION: &str = "压缩率";
pub const COPY_LABEL_MAX_ERR: &str = "最大误差";
pub const COPY_LABEL_BUDGET: &str = "图元预算";
pub const COPY_LABEL_RANGE_SEL: &str = "区间选择";
pub const COPY_LABEL_PLAYHEAD: &str = "播放头";
pub const COPY_LABEL_POINTS_UNIT: &str = "点";
pub const COPY_LABEL_MS_UNIT: &str = "毫秒";
pub const COPY_LABEL_BAR_PREFIX: &str = "小节";

pub const COPY_FOOTER_HINT: &str = "双击添加节点，拖动调整参数值与贝塞尔控制柄";

pub const COPY_DEFAULT_LANE_VOLUME: &str = "主轨音量";
pub const COPY_DEFAULT_LANE_PAN: &str = "声像定位";
pub const COPY_DEFAULT_LANE_FILTER: &str = "低通截止频率";
pub const COPY_DEFAULT_LANE_SEND: &str = "混响发送量";

pub const COPY_DEFAULT_TARGET_VOLUME: &str = "推子增益";
pub const COPY_DEFAULT_TARGET_PAN: &str = "立体声平衡";
pub const COPY_DEFAULT_TARGET_FILTER: &str = "滤波器频率";
pub const COPY_DEFAULT_TARGET_SEND: &str = "辅助总线一";

pub const COPY_ERR_NON_FINITE: &str = "输入数值不是有效有限值";
pub const COPY_ERR_NODE_NOT_FOUND: &str = "未找到指定包络节点";
pub const COPY_ERR_NODE_LOCKED: &str = "当前节点已锁定，无法修改或删除";
pub const COPY_ERR_INVALID_RANGE: &str = "选区起止刻度顺序无效";
pub const COPY_ERR_MAX_NODES: &str = "包络节点数量已达上限";
pub const COPY_ERR_INVALID_OFFSET: &str = "微调偏移超出允许范围";
pub const COPY_ERR_INVALID_CURVE: &str = "曲线参数超出有效区间";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_TITLE,
    COPY_SUBTITLE,
    COPY_MODE_READ,
    COPY_MODE_WRITE,
    COPY_MODE_TOUCH,
    COPY_MODE_LATCH,
    COPY_MODE_TRIM,
    COPY_CURVE_STEP,
    COPY_CURVE_LINEAR,
    COPY_CURVE_EXPONENTIAL,
    COPY_CURVE_SCURVE,
    COPY_CURVE_BEZIER,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_THEME_WARM_ANALOG,
    COPY_THEME_HIGH_CONTRAST,
    COPY_STATUS_IDLE,
    COPY_STATUS_TOUCHING,
    COPY_STATUS_RECORDING,
    COPY_STATUS_OVERRIDE,
    COPY_PANEL_LANES,
    COPY_PANEL_CANVAS,
    COPY_PANEL_INSPECTOR,
    COPY_PANEL_THINNING,
    COPY_LABEL_NODE_ID,
    COPY_LABEL_TICK,
    COPY_LABEL_VALUE,
    COPY_LABEL_CURVE,
    COPY_LABEL_TOUCH_RETURN,
    COPY_LABEL_TRIM_OFFSET,
    COPY_LABEL_SNAP,
    COPY_LABEL_ENABLED,
    COPY_LABEL_DISABLED,
    COPY_LABEL_LOCKED,
    COPY_LABEL_TOUCH_REC,
    COPY_LABEL_NO_SELECTION,
    COPY_LABEL_ORIGINAL,
    COPY_LABEL_SIMPLIFIED,
    COPY_LABEL_COMPRESSION,
    COPY_LABEL_MAX_ERR,
    COPY_LABEL_BUDGET,
    COPY_LABEL_RANGE_SEL,
    COPY_LABEL_PLAYHEAD,
    COPY_FOOTER_HINT,
    COPY_ERR_NON_FINITE,
    COPY_ERR_NODE_NOT_FOUND,
    COPY_ERR_NODE_LOCKED,
    COPY_ERR_INVALID_RANGE,
    COPY_ERR_MAX_NODES,
    COPY_ERR_INVALID_OFFSET,
    COPY_ERR_INVALID_CURVE,
];

#[must_use]
pub fn format_tick_pos(tick: u64) -> String {
    format!("{tick}")
}

#[must_use]
pub fn format_value_pct(norm: f64) -> String {
    let clamped = if norm.is_finite() {
        norm.clamp(0.0, 1.0) * 100.0
    } else {
        0.0
    };
    format!("{clamped:.1}%")
}

#[must_use]
pub fn format_signed_pct(offset: f64) -> String {
    let clamped = if offset.is_finite() {
        offset.clamp(-1.0, 1.0) * 100.0
    } else {
        0.0
    };
    format!("{clamped:+.1}%")
}

#[must_use]
pub fn format_ms(ms: u32) -> String {
    format!("{ms} {COPY_LABEL_MS_UNIT}")
}

#[must_use]
pub fn format_point_count(count: usize) -> String {
    format!("{count} {COPY_LABEL_POINTS_UNIT}")
}

#[must_use]
pub fn format_bar_label(bar_index: u64) -> String {
    format!("{COPY_LABEL_BAR_PREFIX} {bar_index}")
}

#[must_use]
pub fn format_budget_status(used: usize, limit: usize) -> String {
    format!("{COPY_LABEL_BUDGET} {used}/{limit}")
}
