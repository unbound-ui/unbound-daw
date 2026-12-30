pub const COPY_WORKSPACE_TITLE: &str = "轨道宏控与调制矩阵";
pub const COPY_WORKSPACE_SUBTITLE: &str = "八旋钮跨节点宏控、实时调制光环与多源路由编辑";
pub const COPY_ACC_WORKSPACE_ROOT: &str = "轨道宏控与调制矩阵工作区";

pub const COPY_SECTION_MACRO_STRIP: &str = "轨道八旋钮宏控条";
pub const COPY_SECTION_TARGET_KNOBS: &str = "受调参数精密旋钮";
pub const COPY_SECTION_BINDING_CLAMP: &str = "宏控范围钳位与微调";
pub const COPY_SECTION_MOD_DRAWER: &str = "调制矩阵抽屉";
pub const COPY_SECTION_MOD_SOURCES: &str = "调制源波形预览";
pub const COPY_SECTION_MOD_ROUTES: &str = "调制路由列表";

pub const COPY_BTN_MAP_MODE: &str = "映射";
pub const COPY_BTN_MAP_MODE_ACTIVE: &str = "映射中";
pub const COPY_BTN_EXIT_MAP_MODE: &str = "完成映射";
pub const COPY_BTN_RENAME: &str = "改名";
pub const COPY_BTN_RENAME_COMMIT: &str = "确定";
pub const COPY_BTN_RENAME_CANCEL: &str = "取消";
pub const COPY_BTN_RESET_MACRO: &str = "归零";
pub const COPY_BTN_RESET_ALL_MACROS: &str = "全部归零";
pub const COPY_BTN_TOGGLE_DRAWER_OPEN: &str = "收起调制矩阵";
pub const COPY_BTN_TOGGLE_DRAWER_CLOSED: &str = "展开调制矩阵";
pub const COPY_BTN_ADD_ROUTE: &str = "新增路由";
pub const COPY_BTN_REMOVE_ROUTE: &str = "移除";
pub const COPY_BTN_REMOVE_BINDING: &str = "解绑";
pub const COPY_BTN_INVERT_RANGE: &str = "反转范围";
pub const COPY_BTN_BIND_TARGET: &str = "点击绑定";
pub const COPY_BTN_ROUTE_ENABLED: &str = "已启用";
pub const COPY_BTN_ROUTE_BYPASSED: &str = "已旁通";
pub const COPY_BTN_BINDING_ENABLED: &str = "生效中";
pub const COPY_BTN_BINDING_BYPASSED: &str = "已暂停";
pub const COPY_BTN_DEPTH_MINUS: &str = "减深";
pub const COPY_BTN_DEPTH_PLUS: &str = "加深";
pub const COPY_BTN_RANGE_START_MINUS: &str = "起点减";
pub const COPY_BTN_RANGE_START_PLUS: &str = "起点加";
pub const COPY_BTN_RANGE_END_MINUS: &str = "终点减";
pub const COPY_BTN_RANGE_END_PLUS: &str = "终点加";

pub const COPY_BADGE_MAPPING_HINT: &str = "映射模式已开启，请点击下方高亮旋钮建立绑定";
pub const COPY_BADGE_INVERTED_RANGE: &str = "反向扫频";
pub const COPY_BADGE_MACRO_BOUND: &str = "已绑定宏控";
pub const COPY_BADGE_NO_BINDINGS: &str = "尚未绑定参数";
pub const COPY_BADGE_NO_ROUTES: &str = "当前暂无调制路由";
pub const COPY_BADGE_VIA_NONE: &str = "无二次调制源";

pub const COPY_LABEL_VIA_SOURCE: &str = "二次调制源";
pub const COPY_LABEL_DEPTH: &str = "调制深度";
pub const COPY_LABEL_POLARITY: &str = "极性";
pub const COPY_LABEL_CURVE: &str = "映射曲线";
pub const COPY_LABEL_RANGE_START: &str = "起始范围";
pub const COPY_LABEL_RANGE_END: &str = "结束范围";
pub const COPY_PLACEHOLDER_MACRO_NAME: &str = "输入宏控中文名称";

pub const COPY_POLARITY_UNIPOLAR: &str = "单极";
pub const COPY_POLARITY_BIPOLAR: &str = "双极";

pub const COPY_CURVE_LINEAR: &str = "线性";
pub const COPY_CURVE_EXPONENTIAL: &str = "指数";
pub const COPY_CURVE_LOGARITHMIC: &str = "对数";
pub const COPY_CURVE_S_CURVE: &str = "柔和曲线";

pub const COPY_SOURCE_KIND_LFO: &str = "低频振荡";
pub const COPY_SOURCE_KIND_ENV_FOLLOWER: &str = "包络跟随";
pub const COPY_SOURCE_KIND_STEP: &str = "步进调制";
pub const COPY_SOURCE_KIND_EXPRESSION: &str = "多维触控";
pub const COPY_SOURCE_KIND_MACRO: &str = "宏控旋钮";
pub const COPY_SOURCE_KIND_RANDOM_WALK: &str = "随机游走";

pub const COPY_WAVE_SINE: &str = "正弦波";
pub const COPY_WAVE_TRIANGLE: &str = "三角波";
pub const COPY_WAVE_SAW_UP: &str = "上升锯齿";
pub const COPY_WAVE_SAW_DOWN: &str = "下降锯齿";
pub const COPY_WAVE_SQUARE: &str = "方波";
pub const COPY_WAVE_SAMPLE_HOLD: &str = "阶梯采样";

pub const COPY_DEFAULT_MACRO_NAMES: [&str; 8] = [
    "音色明暗",
    "空间混响",
    "律动门限",
    "泛音染色",
    "动态冲击",
    "立体声宽",
    "共振扫频",
    "宏控八号",
];

pub const COPY_DEFAULT_TARGET_NODES: [&str; 4] = ["主合成器", "主合成器", "空间混响", "声场扩展"];

pub const COPY_DEFAULT_TARGET_PARAMS: [&str; 4] = ["截止频率", "滤波共振", "混响干湿", "声像宽度"];

pub const COPY_DEFAULT_SOURCE_NAMES: [&str; 6] = [
    "低频振荡一",
    "包络跟随器",
    "八步进序列",
    "触后压力轴",
    "宏控一联动",
    "平滑随机漂移",
];

pub const COPY_ERR_EMPTY_MACRO_NAME: &str = "宏控名称不能为空";
pub const COPY_ERR_MACRO_NAME_TOO_LONG: &str = "宏控名称最多支持十六个字符";
pub const COPY_ERR_MACRO_SLOT_OUT_OF_RANGE: &str = "宏控槽位编号超出范围";
pub const COPY_ERR_MAX_BINDINGS_REACHED: &str = "单个宏控最多绑定十六项参数";
pub const COPY_ERR_TARGET_NOT_FOUND: &str = "未找到对应的目标旋钮参数";
pub const COPY_ERR_BINDING_NOT_FOUND: &str = "未找到指定的宏控绑定项";
pub const COPY_ERR_SOURCE_NOT_FOUND: &str = "未找到指定的调制源";
pub const COPY_ERR_ROUTE_NOT_FOUND: &str = "未找到指定的调制路由";
pub const COPY_ERR_SELF_VIA_SOURCE: &str = "二次调制源不能与主调制源相同";
pub const COPY_ERR_NON_FINITE_VALUE: &str = "输入数值无效";

pub const COPY_ACC_MOD_DRAWER: &str = "调制矩阵抽屉面板";
pub const COPY_ACC_MACRO_STRIP: &str = "轨道八旋钮宏控条";
pub const COPY_ACC_SOURCE_WAVEFORM_CANVAS: &str = "调制源实时波形预览画布";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_WORKSPACE_TITLE,
    COPY_WORKSPACE_SUBTITLE,
    COPY_ACC_WORKSPACE_ROOT,
    COPY_SECTION_MACRO_STRIP,
    COPY_SECTION_TARGET_KNOBS,
    COPY_SECTION_BINDING_CLAMP,
    COPY_SECTION_MOD_DRAWER,
    COPY_SECTION_MOD_SOURCES,
    COPY_SECTION_MOD_ROUTES,
    COPY_BTN_MAP_MODE,
    COPY_BTN_MAP_MODE_ACTIVE,
    COPY_BTN_EXIT_MAP_MODE,
    COPY_BTN_RENAME,
    COPY_BTN_RENAME_COMMIT,
    COPY_BTN_RENAME_CANCEL,
    COPY_BTN_RESET_MACRO,
    COPY_BTN_RESET_ALL_MACROS,
    COPY_BTN_TOGGLE_DRAWER_OPEN,
    COPY_BTN_TOGGLE_DRAWER_CLOSED,
    COPY_BTN_ADD_ROUTE,
    COPY_BTN_REMOVE_ROUTE,
    COPY_BTN_REMOVE_BINDING,
    COPY_BTN_INVERT_RANGE,
    COPY_BTN_BIND_TARGET,
    COPY_BTN_ROUTE_ENABLED,
    COPY_BTN_ROUTE_BYPASSED,
    COPY_BTN_BINDING_ENABLED,
    COPY_BTN_BINDING_BYPASSED,
    COPY_BTN_DEPTH_MINUS,
    COPY_BTN_DEPTH_PLUS,
    COPY_BTN_RANGE_START_MINUS,
    COPY_BTN_RANGE_START_PLUS,
    COPY_BTN_RANGE_END_MINUS,
    COPY_BTN_RANGE_END_PLUS,
    COPY_BADGE_MAPPING_HINT,
    COPY_BADGE_INVERTED_RANGE,
    COPY_BADGE_MACRO_BOUND,
    COPY_BADGE_NO_BINDINGS,
    COPY_BADGE_NO_ROUTES,
    COPY_BADGE_VIA_NONE,
    COPY_LABEL_VIA_SOURCE,
    COPY_LABEL_DEPTH,
    COPY_LABEL_POLARITY,
    COPY_LABEL_CURVE,
    COPY_LABEL_RANGE_START,
    COPY_LABEL_RANGE_END,
    COPY_PLACEHOLDER_MACRO_NAME,
    COPY_POLARITY_UNIPOLAR,
    COPY_POLARITY_BIPOLAR,
    COPY_CURVE_LINEAR,
    COPY_CURVE_EXPONENTIAL,
    COPY_CURVE_LOGARITHMIC,
    COPY_CURVE_S_CURVE,
    COPY_SOURCE_KIND_LFO,
    COPY_SOURCE_KIND_ENV_FOLLOWER,
    COPY_SOURCE_KIND_STEP,
    COPY_SOURCE_KIND_EXPRESSION,
    COPY_SOURCE_KIND_MACRO,
    COPY_SOURCE_KIND_RANDOM_WALK,
    COPY_WAVE_SINE,
    COPY_WAVE_TRIANGLE,
    COPY_WAVE_SAW_UP,
    COPY_WAVE_SAW_DOWN,
    COPY_WAVE_SQUARE,
    COPY_WAVE_SAMPLE_HOLD,
    COPY_ERR_EMPTY_MACRO_NAME,
    COPY_ERR_MACRO_NAME_TOO_LONG,
    COPY_ERR_MACRO_SLOT_OUT_OF_RANGE,
    COPY_ERR_MAX_BINDINGS_REACHED,
    COPY_ERR_TARGET_NOT_FOUND,
    COPY_ERR_BINDING_NOT_FOUND,
    COPY_ERR_SOURCE_NOT_FOUND,
    COPY_ERR_ROUTE_NOT_FOUND,
    COPY_ERR_SELF_VIA_SOURCE,
    COPY_ERR_NON_FINITE_VALUE,
    COPY_ACC_MOD_DRAWER,
    COPY_ACC_MACRO_STRIP,
    COPY_ACC_SOURCE_WAVEFORM_CANVAS,
];

pub fn format_binding_count(count: usize) -> String {
    if count == 0 {
        COPY_BADGE_NO_BINDINGS.to_string()
    } else {
        format!("已绑定 {count} 项")
    }
}

pub fn format_route_count(active: usize, total: usize) -> String {
    format!("启用 {active} / 共 {total} 条路由")
}

pub fn format_percent_signed(value: f64) -> String {
    let pct = (value * 100.0).round();
    if pct > 0.0 {
        format!("+{pct:.0}%")
    } else {
        format!("{pct:.0}%")
    }
}

pub fn format_percent_unsigned(value: f64) -> String {
    format!("{:.0}%", value.clamp(0.0, 1.0) * 100.0)
}

pub fn format_range_summary(start_norm: f64, end_norm: f64) -> String {
    let s = format_percent_unsigned(start_norm);
    let e = format_percent_unsigned(end_norm);
    if start_norm > end_norm {
        format!("{s} → {e}（反向）")
    } else {
        format!("{s} → {e}")
    }
}

pub fn format_modulated_knob_accessible_name(
    label: &str,
    base_value_text: &str,
    live_norm: f64,
    active_mod: bool,
    mapping_highlight: bool,
) -> String {
    if mapping_highlight {
        format!("{label}，当前 {base_value_text}，可点击建立宏控绑定")
    } else if active_mod {
        format!(
            "{label}，基值 {base_value_text}，实时调制位置 {}",
            format_percent_unsigned(live_norm)
        )
    } else {
        format!("{label}，当前 {base_value_text}")
    }
}

pub fn format_macro_mapping_status(macro_name: &str) -> String {
    format!("正在为「{macro_name}」建立映射，点击任意高亮旋钮即可绑定")
}

pub fn format_source_rate_hz(rate_hz: f64) -> String {
    format!("{rate_hz:.2} Hz")
}

pub fn format_via_source_label(via_name: Option<&str>) -> String {
    match via_name {
        Some(name) => format!("二次调制：{name}"),
        None => COPY_BADGE_VIA_NONE.to_string(),
    }
}
