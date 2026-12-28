pub const COPY_PANEL_TITLE: &str = "母带混音链与参数宏";
pub const COPY_PANEL_SUBTITLE: &str = "白盒母带预设、外部侧链路由、多段动态均衡与八路参数宏控制";

pub const COPY_SECTION_PRESETS: &str = "白盒母带预设";
pub const COPY_SECTION_SIDECHAIN: &str = "外部侧链压缩";
pub const COPY_SECTION_DYNAMIC_EQ: &str = "多段动态均衡";
pub const COPY_SECTION_MACROS: &str = "八路参数宏控制";

pub const COPY_PRESET_STREAMING_TITLE: &str = "流媒体平衡";
pub const COPY_PRESET_STREAMING_DESC: &str = "兼顾响度与动态余量，适合主流流媒体平台发行";
pub const COPY_PRESET_WARM_TAPE_TITLE: &str = "温暖胶片";
pub const COPY_PRESET_WARM_TAPE_DESC: &str = "轻柔饱和与中低频厚实感，适合流行与电子编曲";
pub const COPY_PRESET_ACOUSTIC_TITLE: &str = "高动态原声";
pub const COPY_PRESET_ACOUSTIC_DESC: &str = "保留自然瞬态与宽广动态，适合爵士与原声录制";

pub const COPY_PRESET_ACTIVE: &str = "当前启用";
pub const COPY_PRESET_APPLY: &str = "一键切换";

pub const COPY_SIDECHAIN_SOURCE_LABEL: &str = "侧链触发源";
pub const COPY_SIDECHAIN_NONE: &str = "未启用外部侧链";
pub const COPY_SIDECHAIN_SELF_DISABLED: &str = "已禁止自环";
pub const COPY_SIDECHAIN_SELF_HINT: &str = "当前目标母线不可作为自身侧链触发源，已自动拦截自环路由";
pub const COPY_SIDECHAIN_CLEAR: &str = "清除侧链";

pub const COPY_SC_THRESHOLD: &str = "阈值";
pub const COPY_SC_RATIO: &str = "压缩比";
pub const COPY_SC_ATTACK: &str = "起音";
pub const COPY_SC_RELEASE: &str = "释放";
pub const COPY_SC_KNEE: &str = "膝部";
pub const COPY_SC_MIX: &str = "干湿比";

pub const COPY_EQ_BAND_ON: &str = "已启用";
pub const COPY_EQ_BAND_OFF: &str = "已旁通";
pub const COPY_EQ_FREQ: &str = "频点";
pub const COPY_EQ_Q: &str = "带宽";
pub const COPY_EQ_STATIC_GAIN: &str = "静态增益";
pub const COPY_EQ_DYN_THRESHOLD: &str = "动态阈值";
pub const COPY_EQ_MAX_RANGE: &str = "动态幅度";
pub const COPY_EQ_PREVIEW_LABEL: &str = "频响与动态包络预览";

pub const COPY_EQ_KIND_LOW_SHELF: &str = "低架";
pub const COPY_EQ_KIND_BELL: &str = "钟形";
pub const COPY_EQ_KIND_HIGH_SHELF: &str = "高架";
pub const COPY_EQ_KIND_HIGH_PASS: &str = "高通";
pub const COPY_EQ_KIND_LOW_PASS: &str = "低通";

pub const COPY_MACRO_CURVE_LINEAR: &str = "线性";
pub const COPY_MACRO_CURVE_LOG: &str = "对数";
pub const COPY_MACRO_CURVE_BIPOLAR: &str = "双向";
pub const COPY_MACRO_RESET_ONE: &str = "重置";
pub const COPY_MACRO_RESET_ALL: &str = "全部归零";
pub const COPY_MACRO_NO_BINDINGS: &str = "未绑定目标参数";

pub const COPY_SOURCE_KIND_TRACK: &str = "轨道";
pub const COPY_SOURCE_KIND_BUS: &str = "编组";

pub const COPY_STATUS_READY: &str = "母带混音链已就绪，可切换白盒预设或微调参数";
pub const COPY_STATUS_PRESET_APPLIED: &str = "已切换白盒母带预设";
pub const COPY_STATUS_SIDECHAIN_UPDATED: &str = "已更新外部侧链路由";
pub const COPY_STATUS_SIDECHAIN_CLEARED: &str = "已清除外部侧链触发源";
pub const COPY_STATUS_SIDECHAIN_SELF_BLOCKED: &str = "无法将母线自身设为侧链源，已阻止自环连接";
pub const COPY_STATUS_SIDECHAIN_PARAM_UPDATED: &str = "已更新侧链压缩参数";
pub const COPY_STATUS_EQ_BAND_SELECTED: &str = "已切换当前编辑频段";
pub const COPY_STATUS_EQ_BAND_TOGGLED: &str = "已切换动态均衡频段启停状态";
pub const COPY_STATUS_EQ_PARAM_UPDATED: &str = "已更新动态均衡频段参数";
pub const COPY_STATUS_MACRO_UPDATED: &str = "已更新参数宏数值与绑定目标";
pub const COPY_STATUS_MACRO_RESET: &str = "已将当前参数宏恢复为默认值";
pub const COPY_STATUS_MACRO_RESET_ALL: &str = "已将全部八路参数宏归零复位";
pub const COPY_STATUS_CEILING_CLAMPED: &str = "真峰值上限已限制在安全红线以内";

pub const COPY_THEME_DARK: &str = "深色主题";
pub const COPY_THEME_LIGHT: &str = "浅色主题";

pub const COPY_ACC_PANEL_ROOT: &str = "母带混音链、侧链路由与八路参数宏控制面板";
pub const COPY_ACC_EQ_CANVAS: &str = "多段动态均衡频率响应预览画布";
pub const COPY_ACC_RESET_ALL_MACROS: &str = "将全部八路参数宏恢复为默认值";

pub const COPY_SAFETY_BADGE_PREFIX: &str = "真峰值安全红线";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_SECTION_PRESETS,
    COPY_SECTION_SIDECHAIN,
    COPY_SECTION_DYNAMIC_EQ,
    COPY_SECTION_MACROS,
    COPY_PRESET_STREAMING_TITLE,
    COPY_PRESET_STREAMING_DESC,
    COPY_PRESET_WARM_TAPE_TITLE,
    COPY_PRESET_WARM_TAPE_DESC,
    COPY_PRESET_ACOUSTIC_TITLE,
    COPY_PRESET_ACOUSTIC_DESC,
    COPY_PRESET_ACTIVE,
    COPY_PRESET_APPLY,
    COPY_SIDECHAIN_SOURCE_LABEL,
    COPY_SIDECHAIN_NONE,
    COPY_SIDECHAIN_SELF_DISABLED,
    COPY_SIDECHAIN_SELF_HINT,
    COPY_SIDECHAIN_CLEAR,
    COPY_SC_THRESHOLD,
    COPY_SC_RATIO,
    COPY_SC_ATTACK,
    COPY_SC_RELEASE,
    COPY_SC_KNEE,
    COPY_SC_MIX,
    COPY_EQ_BAND_ON,
    COPY_EQ_BAND_OFF,
    COPY_EQ_FREQ,
    COPY_EQ_Q,
    COPY_EQ_STATIC_GAIN,
    COPY_EQ_DYN_THRESHOLD,
    COPY_EQ_MAX_RANGE,
    COPY_EQ_PREVIEW_LABEL,
    COPY_EQ_KIND_LOW_SHELF,
    COPY_EQ_KIND_BELL,
    COPY_EQ_KIND_HIGH_SHELF,
    COPY_EQ_KIND_HIGH_PASS,
    COPY_EQ_KIND_LOW_PASS,
    COPY_MACRO_CURVE_LINEAR,
    COPY_MACRO_CURVE_LOG,
    COPY_MACRO_CURVE_BIPOLAR,
    COPY_MACRO_RESET_ONE,
    COPY_MACRO_RESET_ALL,
    COPY_MACRO_NO_BINDINGS,
    COPY_SOURCE_KIND_TRACK,
    COPY_SOURCE_KIND_BUS,
    COPY_STATUS_READY,
    COPY_STATUS_PRESET_APPLIED,
    COPY_STATUS_SIDECHAIN_UPDATED,
    COPY_STATUS_SIDECHAIN_CLEARED,
    COPY_STATUS_SIDECHAIN_SELF_BLOCKED,
    COPY_STATUS_SIDECHAIN_PARAM_UPDATED,
    COPY_STATUS_EQ_BAND_SELECTED,
    COPY_STATUS_EQ_BAND_TOGGLED,
    COPY_STATUS_EQ_PARAM_UPDATED,
    COPY_STATUS_MACRO_UPDATED,
    COPY_STATUS_MACRO_RESET,
    COPY_STATUS_MACRO_RESET_ALL,
    COPY_STATUS_CEILING_CLAMPED,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_ACC_PANEL_ROOT,
    COPY_ACC_EQ_CANVAS,
    COPY_ACC_RESET_ALL_MACROS,
    COPY_SAFETY_BADGE_PREFIX,
];

pub fn format_true_peak_ceiling(dbtp: f64) -> String {
    format!("真峰值上限 {dbtp:.1} 分贝")
}

pub fn format_target_lufs(lufs: f64) -> String {
    format!("响度目标 {lufs:.1} 响度单位")
}

pub fn format_safety_limit(limit_dbtp: f64) -> String {
    format!("{COPY_SAFETY_BADGE_PREFIX} ≤ {limit_dbtp:.1} 分贝")
}

pub fn format_db(val: f64) -> String {
    if val > 0.0 {
        format!("+{val:.1} 分贝")
    } else {
        format!("{val:.1} 分贝")
    }
}

pub fn format_ratio(ratio: f64) -> String {
    format!("{ratio:.1} : 1")
}

pub fn format_ms(ms: f64) -> String {
    if ms >= 100.0 {
        format!("{ms:.0} 毫秒")
    } else {
        format!("{ms:.1} 毫秒")
    }
}

pub fn format_percent_norm(norm: f64) -> String {
    format!("{:.0}%", (norm * 100.0).clamp(0.0, 100.0))
}

pub fn format_freq_hz(hz: f64) -> String {
    if hz >= 1000.0 {
        format!("{:.2} 千赫", hz / 1000.0)
    } else {
        format!("{hz:.0} 赫兹")
    }
}

pub fn format_q(q: f64) -> String {
    format!("{q:.2}")
}

pub fn format_macro_value(target_label: &str, mapped_value: f64) -> String {
    format!("{target_label}：{mapped_value:.2}")
}

pub fn format_macro_slot_header(index: u8, name: &str) -> String {
    format!("宏 {} · {name}", index + 1)
}
