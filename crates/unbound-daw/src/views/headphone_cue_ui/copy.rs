pub const COPY_PANEL_TITLE: &str = "耳机返听与声场监听";
pub const COPY_PANEL_SUBTITLE: &str = "四路乐手返听混音 · 耳机声场交叠 · 四模式监听频响";
pub const COPY_SECTION_CUE_MATRIX: &str = "四路乐手返听混音矩阵";
pub const COPY_SECTION_CROSSFEED: &str = "耳机声场交叠与定位";
pub const COPY_SECTION_MONITOR_SIM: &str = "监听环境模拟与频响曲线";

pub const COPY_CUE_BUS_1: &str = "乐手返听 1";
pub const COPY_CUE_BUS_2: &str = "乐手返听 2";
pub const COPY_CUE_BUS_3: &str = "乐手返听 3";
pub const COPY_CUE_BUS_4: &str = "乐手返听 4";

pub const COPY_CUE_ON: &str = "启用";
pub const COPY_CUE_OFF: &str = "关闭";
pub const COPY_CUE_PRE: &str = "推子前";
pub const COPY_CUE_POST: &str = "推子后";
pub const COPY_CUE_MUTE: &str = "静音";
pub const COPY_CUE_SOLO: &str = "独听";
pub const COPY_CUE_TALKBACK_ON: &str = "对讲接入";
pub const COPY_CUE_TALKBACK_OFF: &str = "对讲屏蔽";
pub const COPY_CUE_TALKBACK_LIVE: &str = "对讲通话中";
pub const COPY_CUE_CLICK_ON: &str = "节拍开";
pub const COPY_CUE_CLICK_OFF: &str = "节拍关";
pub const COPY_CUE_MIX_LABEL: &str = "主混音混合比";
pub const COPY_CUE_PAN_LABEL: &str = "声像";
pub const COPY_CUE_LEVEL_LABEL: &str = "发送电平";

pub const COPY_CROSSFEED_ENABLED: &str = "声场交叠已开启";
pub const COPY_CROSSFEED_BYPASSED: &str = "声场交叠已直通";
pub const COPY_CROSSFEED_TOGGLE: &str = "切换声场交叠";
pub const COPY_PRESET_OFF: &str = "关闭交叠";
pub const COPY_PRESET_LIGHT: &str = "轻度近场";
pub const COPY_PRESET_STANDARD: &str = "标准棚内";
pub const COPY_PRESET_WIDE: &str = "宽声场";

pub const COPY_METRIC_FEED_DEPTH: &str = "交叠深度";
pub const COPY_METRIC_CUTOFF: &str = "头部阴影转折";
pub const COPY_METRIC_BINAURAL_DELAY: &str = "双耳微差";
pub const COPY_METRIC_HEAD_SHADOW: &str = "侧耳衰减";
pub const COPY_METRIC_CORRELATION: &str = "声像相关度";
pub const COPY_STAGE_LEFT_EAR: &str = "左耳";
pub const COPY_STAGE_RIGHT_EAR: &str = "右耳";
pub const COPY_STAGE_VIRTUAL_SPEAKER: &str = "虚拟监听方位";

pub const COPY_SIM_ENABLED: &str = "监听模拟已启用";
pub const COPY_SIM_BYPASSED: &str = "标准直通参考";
pub const COPY_SIM_TOGGLE: &str = "切换监听模拟";
pub const COPY_SIM_NEARFIELD: &str = "近场监听";
pub const COPY_SIM_MAIN_CONSOLE: &str = "主控大箱";
pub const COPY_SIM_MONO_CUBE: &str = "单声道小方块";
pub const COPY_SIM_CONSUMER: &str = "消费级终端";

pub const COPY_SIM_DESC_NEARFIELD: &str = "平坦参考轮廓，适度低频缓降与清晰中高频";
pub const COPY_SIM_DESC_MAIN_CONSOLE: &str = "全频段宽广下潜与大空间控制室能量响应";
pub const COPY_SIM_DESC_MONO_CUBE: &str = "中频聚焦检查声像平衡，收束极低与极高频";
pub const COPY_SIM_DESC_CONSUMER: &str = "便携设备与日常耳机听感校验，突出人声频段";

pub const COPY_LEGEND_DIRECT: &str = "直达与监听响应";
pub const COPY_LEGEND_CROSSFEED: &str = "对侧声场交叠响应";
pub const COPY_AXIS_FREQ: &str = "频率刻度";
pub const COPY_AXIS_GAIN: &str = "增益刻度";

pub const COPY_FOOTER_HINT: &str = "耳机监听与乐手返听仅作用于控制室通路，不改变导出母带";
pub const COPY_ACC_PANEL_ROOT: &str = "耳机返听与监听模拟主面板";
pub const COPY_ACC_CUE_MATRIX: &str = "四路乐手返听混音矩阵画布";
pub const COPY_ACC_HEAD_STAGE: &str = "耳机交叉馈送虚拟声场定位画布";
pub const COPY_ACC_SPEAKER_CURVE: &str = "监听模拟与实时解析频响曲线画布";

pub const HEADPHONE_CUE_UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_SECTION_CUE_MATRIX,
    COPY_SECTION_CROSSFEED,
    COPY_SECTION_MONITOR_SIM,
    COPY_CUE_BUS_1,
    COPY_CUE_BUS_2,
    COPY_CUE_BUS_3,
    COPY_CUE_BUS_4,
    COPY_CUE_ON,
    COPY_CUE_OFF,
    COPY_CUE_PRE,
    COPY_CUE_POST,
    COPY_CUE_MUTE,
    COPY_CUE_SOLO,
    COPY_CUE_TALKBACK_ON,
    COPY_CUE_TALKBACK_OFF,
    COPY_CUE_TALKBACK_LIVE,
    COPY_CUE_CLICK_ON,
    COPY_CUE_CLICK_OFF,
    COPY_CUE_MIX_LABEL,
    COPY_CUE_PAN_LABEL,
    COPY_CUE_LEVEL_LABEL,
    COPY_CROSSFEED_ENABLED,
    COPY_CROSSFEED_BYPASSED,
    COPY_CROSSFEED_TOGGLE,
    COPY_PRESET_OFF,
    COPY_PRESET_LIGHT,
    COPY_PRESET_STANDARD,
    COPY_PRESET_WIDE,
    COPY_METRIC_FEED_DEPTH,
    COPY_METRIC_CUTOFF,
    COPY_METRIC_BINAURAL_DELAY,
    COPY_METRIC_HEAD_SHADOW,
    COPY_METRIC_CORRELATION,
    COPY_STAGE_LEFT_EAR,
    COPY_STAGE_RIGHT_EAR,
    COPY_STAGE_VIRTUAL_SPEAKER,
    COPY_SIM_ENABLED,
    COPY_SIM_BYPASSED,
    COPY_SIM_TOGGLE,
    COPY_SIM_NEARFIELD,
    COPY_SIM_MAIN_CONSOLE,
    COPY_SIM_MONO_CUBE,
    COPY_SIM_CONSUMER,
    COPY_SIM_DESC_NEARFIELD,
    COPY_SIM_DESC_MAIN_CONSOLE,
    COPY_SIM_DESC_MONO_CUBE,
    COPY_SIM_DESC_CONSUMER,
    COPY_LEGEND_DIRECT,
    COPY_LEGEND_CROSSFEED,
    COPY_AXIS_FREQ,
    COPY_AXIS_GAIN,
    COPY_FOOTER_HINT,
    COPY_ACC_PANEL_ROOT,
    COPY_ACC_CUE_MATRIX,
    COPY_ACC_HEAD_STAGE,
    COPY_ACC_SPEAKER_CURVE,
];

pub fn cue_bus_title(index: usize) -> &'static str {
    match index {
        0 => COPY_CUE_BUS_1,
        1 => COPY_CUE_BUS_2,
        2 => COPY_CUE_BUS_3,
        _ => COPY_CUE_BUS_4,
    }
}

pub fn format_db_readout(db: f32) -> String {
    if !db.is_finite() || db <= -59.9 {
        "静音".to_string()
    } else if db > 0.05 {
        format!("+{db:.1} 分贝")
    } else {
        format!("{db:.1} 分贝")
    }
}

pub fn format_db_compact(db: f32) -> String {
    if !db.is_finite() || db <= -59.9 {
        "-∞".to_string()
    } else if db > 0.05 {
        format!("+{db:.1}")
    } else {
        format!("{db:.1}")
    }
}

pub fn format_pan_readout(pan: f32) -> String {
    let clamped = if pan.is_finite() {
        pan.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let pct = (clamped.abs() * 100.0).round() as i32;
    if pct <= 2 {
        "居中".to_string()
    } else if clamped < 0.0 {
        format!("左 {pct}%")
    } else {
        format!("右 {pct}%")
    }
}

pub fn format_mix_percent(wet_mix: f32) -> String {
    let clamped = if wet_mix.is_finite() {
        wet_mix.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pct = (clamped * 100.0).round() as i32;
    format!("专属 {pct}%")
}

pub fn format_feed_depth_readout(depth_db: f32, amount: f32) -> String {
    let pct = (amount.clamp(0.0, 1.0) * 100.0).round() as i32;
    format!("{depth_db:.1} 分贝 · {pct}%")
}

pub fn format_cutoff_hz_readout(hz: f32) -> String {
    format!("{:.0} 赫兹", hz.clamp(650.0, 900.0))
}

pub fn format_binaural_delay_readout(delay_us: f32) -> String {
    format!("{:.0} 微秒", delay_us.clamp(150.0, 450.0))
}

pub fn format_head_shadow_readout(shadow_db: f32) -> String {
    format!("-{:.1} 分贝", shadow_db.clamp(0.0, 18.0))
}

pub fn format_correlation_readout(corr: f32) -> String {
    let c = if corr.is_finite() {
        corr.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    if c >= 0.0 {
        format!("+{c:.2}")
    } else {
        format!("{c:.2}")
    }
}
