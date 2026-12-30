pub const COPY_VIEW_TITLE: &str = "演奏法轨道与动态双层画布";
pub const COPY_ACC_ROOT: &str = "钢琴卷帘底部演奏法轨道与动态双层画布容器";
pub const COPY_ACC_CANVAS: &str = "演奏法色带与动态曲线叠绘画布";

pub const COPY_MODE_ARTICULATION: &str = "演奏法色带";
pub const COPY_MODE_DYNAMICS: &str = "动态双层";
pub const COPY_MODE_LINKED: &str = "联动叠绘";

pub const COPY_FILTER_ALL_GROUPS: &str = "全部互斥组";
pub const COPY_TOGGLE_LOOKAHEAD: &str = "提前量标尺";
pub const COPY_LEGATO_OVERLAP_TAG: &str = "连奏重叠";
pub const COPY_CLAMP_WARNING_BADGE: &str = "提前量已钳位";
pub const COPY_CLAMP_OK_BADGE: &str = "时序正常";

pub const COPY_ARTICULATION_DIRECTION: &str = "持续技法";
pub const COPY_ARTICULATION_ATTRIBUTE: &str = "单音技法";
pub const COPY_SWIMLANE_HEADING: &str = "互斥组泳道";
pub const COPY_DYNAMICS_HEADING: &str = "动态双层曲线";
pub const COPY_CC1_LABEL: &str = "主动态 (CC1)";
pub const COPY_CC11_LABEL: &str = "表情曲线 (CC11)";
pub const COPY_DYNAMIC_RULER_TITLE: &str = "动态分层";
pub const COPY_ACTIVE_LAYER_PREFIX: &str = "当前编辑：";
pub const COPY_TOOLTIP_TITLE: &str = "技法详情";
pub const COPY_TOOLTIP_TRIGGER: &str = "触发输出";
pub const COPY_TOOLTIP_LOOKAHEAD: &str = "提前量补偿";
pub const COPY_TOOLTIP_CLAMP_ALERT: &str = "已触及时间轴起点并安全钳位";

pub const COPY_PRESET_STRINGS_ENSEMBLE: &str = "弦乐合奏映射";
pub const COPY_GROUP_BOWING: &str = "弓法与连奏";
pub const COPY_GROUP_ORNAMENT: &str = "单音与装饰";
pub const COPY_GROUP_MUTE: &str = "音色与弱音";

pub const COPY_ARTIC_LEGATO: &str = "连奏";
pub const COPY_ARTIC_SUSTAIN: &str = "长音";
pub const COPY_ARTIC_SPICCATO: &str = "跳音";
pub const COPY_ARTIC_STACCATO: &str = "断奏";
pub const COPY_ARTIC_PIZZICATO: &str = "拨弦";
pub const COPY_ARTIC_TREMOLO: &str = "颤弓";
pub const COPY_ARTIC_SORDINO: &str = "弱音器";
pub const COPY_ARTIC_MARCATO: &str = "强音重奏";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_VIEW_TITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_MODE_ARTICULATION,
    COPY_MODE_DYNAMICS,
    COPY_MODE_LINKED,
    COPY_FILTER_ALL_GROUPS,
    COPY_TOGGLE_LOOKAHEAD,
    COPY_LEGATO_OVERLAP_TAG,
    COPY_CLAMP_WARNING_BADGE,
    COPY_CLAMP_OK_BADGE,
    COPY_ARTICULATION_DIRECTION,
    COPY_ARTICULATION_ATTRIBUTE,
    COPY_SWIMLANE_HEADING,
    COPY_DYNAMICS_HEADING,
    COPY_CC1_LABEL,
    COPY_CC11_LABEL,
    COPY_DYNAMIC_RULER_TITLE,
    COPY_ACTIVE_LAYER_PREFIX,
    COPY_TOOLTIP_TITLE,
    COPY_TOOLTIP_TRIGGER,
    COPY_TOOLTIP_LOOKAHEAD,
    COPY_TOOLTIP_CLAMP_ALERT,
    COPY_PRESET_STRINGS_ENSEMBLE,
    COPY_GROUP_BOWING,
    COPY_GROUP_ORNAMENT,
    COPY_GROUP_MUTE,
    COPY_ARTIC_LEGATO,
    COPY_ARTIC_SUSTAIN,
    COPY_ARTIC_SPICCATO,
    COPY_ARTIC_STACCATO,
    COPY_ARTIC_PIZZICATO,
    COPY_ARTIC_TREMOLO,
    COPY_ARTIC_SORDINO,
    COPY_ARTIC_MARCATO,
];

#[must_use]
pub fn format_quantize_badge(divisor: u16) -> String {
    let safe_div = divisor.clamp(1, 64);
    format!("吸附 1/{safe_div}")
}

#[must_use]
pub fn format_zoom_badge(zoom: f32) -> String {
    let safe = if zoom.is_finite() {
        zoom.clamp(0.25, 8.0)
    } else {
        1.0
    };
    format!("缩放 {safe:.1}x")
}

#[must_use]
pub fn format_group_header(group_id: u8, name: &str, collapsed: bool) -> String {
    let arrow = if collapsed { "▸" } else { "▾" };
    let num = usize::from(group_id) + 1;
    format!("{arrow} 组{num} · {name}")
}

#[must_use]
pub fn format_bar_label(bar_index_one_based: u32) -> String {
    format!("第 {bar_index_one_based} 小节")
}

#[must_use]
pub fn format_lookahead_ms(ms: f32) -> String {
    let safe = if ms.is_finite() {
        ms.abs().clamp(0.0, 500.0)
    } else {
        0.0
    };
    format!("-{safe:.0} ms")
}

#[must_use]
pub fn format_clamped_readout(clamped_count: usize) -> String {
    if clamped_count == 0 {
        COPY_CLAMP_OK_BADGE.to_string()
    } else {
        format!("钳位告警 {clamped_count} 处")
    }
}

#[must_use]
pub fn format_dynamic_zone_readout(cc1_value: u8, cc11_value: u8) -> String {
    let zone = dynamic_marking_for_value(cc1_value);
    format!("动态层 {zone} · 主动态 {cc1_value} · 表情 {cc11_value}")
}

#[must_use]
pub const fn dynamic_marking_for_value(value: u8) -> &'static str {
    if value < 26 {
        "pp"
    } else if value < 52 {
        "mp"
    } else if value < 78 {
        "mf"
    } else if value < 104 {
        "f"
    } else {
        "ff"
    }
}

#[must_use]
pub fn format_trigger_summary(keyswitch_label: &str, channel_one_based: u8) -> String {
    let ch = channel_one_based.clamp(1, 16);
    format!("键切换 {keyswitch_label} · 通道 {ch}")
}

#[must_use]
pub fn format_footer_summary(
    group_count: usize,
    span_count: usize,
    attribute_count: usize,
    cc1_nodes: usize,
    cc11_nodes: usize,
) -> String {
    format!(
        "互斥组 {group_count} · 持续技法 {span_count} · 单音标记 {attribute_count} · 动态节点 {cc1_nodes}/{cc11_nodes}"
    )
}
