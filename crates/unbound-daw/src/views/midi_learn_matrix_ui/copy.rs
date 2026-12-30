pub const COPY_WORKBENCH_TITLE: &str = "全局控制器学习与映射矩阵";
pub const COPY_WORKBENCH_SUBTITLE: &str = "实时硬件学习、映射冲突消解与网络路由监视";

pub const COPY_LEARN_PANEL_TITLE: &str = "全局控制器学习监听";
pub const COPY_LEARN_START_BTN: &str = "开始监听";
pub const COPY_LEARN_CANCEL_BTN: &str = "取消监听";
pub const COPY_LEARN_CONFIRM_BTN: &str = "确认绑定";
pub const COPY_LEARN_TARGET_LABEL: &str = "当前目标参数";
pub const COPY_LEARN_SOURCE_LABEL: &str = "捕获来源信号";
pub const COPY_LEARN_WAITING_SOURCE: &str = "等待转动硬件旋钮或推子";

pub const COPY_PHASE_IDLE: &str = "待机";
pub const COPY_PHASE_LISTENING: &str = "监听中";
pub const COPY_PHASE_CAPTURED: &str = "已捕获";
pub const COPY_PHASE_CONFLICT: &str = "冲突告警";

pub const COPY_PHASE_HINT_IDLE: &str = "点击开始监听并触碰硬件控制器以建立映射";
pub const COPY_PHASE_HINT_LISTENING: &str = "正在实时监听所有接入端口的连续控制信号";
pub const COPY_PHASE_HINT_CAPTURED: &str = "已锁定来源通道与控制号，点击确认完成绑定";
pub const COPY_PHASE_HINT_CONFLICT: &str = "检测到同源地址已被占用，请在下方选择冲突处理方式";

pub const COPY_MATRIX_PANEL_TITLE: &str = "绑定映射矩阵";
pub const COPY_COL_PROTOCOL: &str = "来源协议";
pub const COPY_COL_CHANNEL: &str = "通道";
pub const COPY_COL_ADDRESS: &str = "控制地址";
pub const COPY_COL_TARGET: &str = "目标参数";
pub const COPY_COL_CURVE: &str = "响应曲线";
pub const COPY_COL_TAKEOVER: &str = "接管模式";

pub const COPY_PROTOCOL_MIDI_CC: &str = "标准控制";
pub const COPY_PROTOCOL_MIDI_NRPN: &str = "高精控制";
pub const COPY_PROTOCOL_OSC: &str = "网络协议";

pub const COPY_CONFLICT_BADGE: &str = "冲突";
pub const COPY_CONFLICT_BAR_TITLE: &str = "映射冲突内联解决";
pub const COPY_CONFLICT_REPLACE_BTN: &str = "替换旧绑定";
pub const COPY_CONFLICT_KEEP_BTN: &str = "保留原绑定";
pub const COPY_CONFLICT_RELATIVE_BTN: &str = "切换相对模式";

pub const COPY_CURVE_PANEL_TITLE: &str = "响应曲线与接管模式";
pub const COPY_CURVE_LINEAR: &str = "线性";
pub const COPY_CURVE_LOG: &str = "对数";
pub const COPY_CURVE_EXP: &str = "指数";
pub const COPY_CURVE_SCURVE: &str = "平滑曲线";
pub const COPY_CURVE_STEPPED: &str = "阶梯";
pub const COPY_CURVE_AXIS_IN: &str = "输入";
pub const COPY_CURVE_AXIS_OUT: &str = "输出";

pub const COPY_TAKEOVER_SECTION_TITLE: &str = "接管模式";
pub const COPY_TAKEOVER_JUMP: &str = "直接跳变";
pub const COPY_TAKEOVER_PICKUP: &str = "拾取对齐";
pub const COPY_TAKEOVER_SCALING: &str = "比例缩放";
pub const COPY_TAKEOVER_RELATIVE: &str = "相对增量";

pub const COPY_TAKEOVER_DESC_JUMP: &str = "立即跳变至硬件当前物理位置，响应最快";
pub const COPY_TAKEOVER_DESC_PICKUP: &str = "硬件数值穿过当前参数值后平滑接管，避免突变";
pub const COPY_TAKEOVER_DESC_SCALING: &str = "按剩余行程比例连续缩放，抵达端点时自动对齐";
pub const COPY_TAKEOVER_DESC_RELATIVE: &str = "按旋钮增减步进相对微调，适合无极编码器";

pub const COPY_OSC_PANEL_TITLE: &str = "网络路由实时监视器";
pub const COPY_OSC_FILTER_ALL: &str = "全部";
pub const COPY_OSC_FILTER_IN: &str = "仅入站";
pub const COPY_OSC_FILTER_OUT: &str = "仅出站";
pub const COPY_OSC_CLEAR_BTN: &str = "清空记录";
pub const COPY_OSC_SEARCH_PLACEHOLDER: &str = "按路由地址或参数过滤";
pub const COPY_OSC_DIR_IN: &str = "入站";
pub const COPY_OSC_DIR_OUT: &str = "出站";
pub const COPY_OSC_EMPTY_HINT: &str = "当前过滤条件下暂无路由消息";

pub const COPY_ACC_ROOT: &str = "全局控制器学习与映射矩阵工作台";
pub const COPY_ACC_CANVAS: &str = "控制器学习、映射矩阵、响应曲线与网络监视画布";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_WORKBENCH_TITLE,
    COPY_WORKBENCH_SUBTITLE,
    COPY_LEARN_PANEL_TITLE,
    COPY_LEARN_START_BTN,
    COPY_LEARN_CANCEL_BTN,
    COPY_LEARN_CONFIRM_BTN,
    COPY_LEARN_TARGET_LABEL,
    COPY_LEARN_SOURCE_LABEL,
    COPY_LEARN_WAITING_SOURCE,
    COPY_PHASE_IDLE,
    COPY_PHASE_LISTENING,
    COPY_PHASE_CAPTURED,
    COPY_PHASE_CONFLICT,
    COPY_PHASE_HINT_IDLE,
    COPY_PHASE_HINT_LISTENING,
    COPY_PHASE_HINT_CAPTURED,
    COPY_PHASE_HINT_CONFLICT,
    COPY_MATRIX_PANEL_TITLE,
    COPY_COL_PROTOCOL,
    COPY_COL_CHANNEL,
    COPY_COL_ADDRESS,
    COPY_COL_TARGET,
    COPY_COL_CURVE,
    COPY_COL_TAKEOVER,
    COPY_PROTOCOL_MIDI_CC,
    COPY_PROTOCOL_MIDI_NRPN,
    COPY_PROTOCOL_OSC,
    COPY_CONFLICT_BADGE,
    COPY_CONFLICT_BAR_TITLE,
    COPY_CONFLICT_REPLACE_BTN,
    COPY_CONFLICT_KEEP_BTN,
    COPY_CONFLICT_RELATIVE_BTN,
    COPY_CURVE_PANEL_TITLE,
    COPY_CURVE_LINEAR,
    COPY_CURVE_LOG,
    COPY_CURVE_EXP,
    COPY_CURVE_SCURVE,
    COPY_CURVE_STEPPED,
    COPY_CURVE_AXIS_IN,
    COPY_CURVE_AXIS_OUT,
    COPY_TAKEOVER_SECTION_TITLE,
    COPY_TAKEOVER_JUMP,
    COPY_TAKEOVER_PICKUP,
    COPY_TAKEOVER_SCALING,
    COPY_TAKEOVER_RELATIVE,
    COPY_TAKEOVER_DESC_JUMP,
    COPY_TAKEOVER_DESC_PICKUP,
    COPY_TAKEOVER_DESC_SCALING,
    COPY_TAKEOVER_DESC_RELATIVE,
    COPY_OSC_PANEL_TITLE,
    COPY_OSC_FILTER_ALL,
    COPY_OSC_FILTER_IN,
    COPY_OSC_FILTER_OUT,
    COPY_OSC_CLEAR_BTN,
    COPY_OSC_SEARCH_PLACEHOLDER,
    COPY_OSC_DIR_IN,
    COPY_OSC_DIR_OUT,
    COPY_OSC_EMPTY_HINT,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
];

#[must_use]
pub fn format_mapping_count_zh(total: usize, conflicts: usize) -> String {
    if conflicts > 0 {
        format!("共 {total} 条映射 · {conflicts} 处冲突")
    } else {
        format!("共 {total} 条映射 · 状态正常")
    }
}

#[must_use]
pub fn format_channel_zh(channel: u8, is_network: bool) -> String {
    if is_network {
        format!("端口 {channel}")
    } else {
        format!("通道 {channel:02}")
    }
}

#[must_use]
pub fn format_captured_value_zh(value: f32) -> String {
    let pct = (value.clamp(0.0, 1.0) * 100.0).round() as u32;
    format!("实时数值 {pct}%")
}

#[must_use]
pub fn format_curve_io_zh(input: f32, output: f32) -> String {
    let in_pct = (input.clamp(0.0, 1.0) * 100.0).round() as u32;
    let out_pct = (output.clamp(0.0, 1.0) * 100.0).round() as u32;
    format!("输入 {in_pct}% → 输出 {out_pct}%")
}

#[must_use]
pub fn format_osc_counters_zh(inbound: u64, outbound: u64) -> String {
    format!("入站 {inbound} · 出站 {outbound}")
}

#[must_use]
pub fn format_conflict_summary_zh(existing_target: &str) -> String {
    format!("冲突对象：{existing_target}")
}

#[must_use]
pub fn format_search_filter_zh(query: &str) -> String {
    if query.trim().is_empty() {
        format!("筛选：{}", COPY_OSC_SEARCH_PLACEHOLDER)
    } else {
        format!("筛选：{}", query.trim())
    }
}
