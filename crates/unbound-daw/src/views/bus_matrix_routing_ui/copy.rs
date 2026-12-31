use crate::views::i18n::formatters::{format_db, format_ms};
use unbound_daw_core::bus_matrix_routing_model::{BusKind, RoutingTapPoint};

pub const COPY_PANEL_TITLE: &str = "总线矩阵路由";
pub const COPY_PANEL_SUBTITLE: &str = "多轨拓扑、抽头点、声像与累计延迟调度";
pub const COPY_FILTER_ALL: &str = "全部节点";
pub const COPY_FILTER_TRACK: &str = "轨道";
pub const COPY_FILTER_SUBGROUP: &str = "编组总线";
pub const COPY_FILTER_AUX_FX: &str = "效果辅助";
pub const COPY_FILTER_SIDECHAIN: &str = "侧链总线";
pub const COPY_FILTER_MASTER: &str = "主输出";
pub const COPY_TAP_ALL: &str = "全部抽头";
pub const COPY_TAP_PRE_FADER: &str = "推子前";
pub const COPY_TAP_POST_FADER: &str = "推子后";
pub const COPY_TAP_POST_FX: &str = "效果器后";
pub const COPY_TAP_SHORT_PRE: &str = "前";
pub const COPY_TAP_SHORT_POST: &str = "后";
pub const COPY_TAP_SHORT_FX: &str = "效";
pub const COPY_COL_SOURCE: &str = "源总线 / 轨道";
pub const COPY_COL_LATENCY: &str = "累计延迟";
pub const COPY_COL_LAYER: &str = "层级";
pub const COPY_BADGE_MUTE: &str = "静";
pub const COPY_BADGE_SOLO: &str = "独";
pub const COPY_BADGE_SOLO_SAFE: &str = "保";
pub const COPY_BADGE_PHASE: &str = "反";
pub const COPY_BADGE_DISABLED: &str = "停";
pub const COPY_BADGE_MASTER: &str = "主";
pub const COPY_STATUS_READY: &str = "总线路由矩阵就绪，点击单元格切换或编辑发送";
pub const COPY_STATUS_RESET: &str = "已恢复默认混音总线拓扑";
pub const COPY_STATUS_SELECTION_CLEARED: &str = "已清除当前矩阵选择";
pub const COPY_STATUS_EDGE_ADDED: &str = "已创建新的总线路由连接";
pub const COPY_STATUS_EDGE_TOGGLED_ON: &str = "已启用选中的路由连接";
pub const COPY_STATUS_EDGE_TOGGLED_OFF: &str = "已旁通选中的路由连接";
pub const COPY_STATUS_TAP_CYCLED: &str = "已切换发送抽头点";
pub const COPY_STATUS_GAIN_UPDATED: &str = "已更新发送增益";
pub const COPY_STATUS_PAN_UPDATED: &str = "已更新发送声像";
pub const COPY_STATUS_PHASE_INVERTED: &str = "已开启相位反转";
pub const COPY_STATUS_PHASE_NORMAL: &str = "已恢复正常相位";
pub const COPY_STATUS_MUTE_UPDATED: &str = "已切换节点静音状态";
pub const COPY_STATUS_SOLO_UPDATED: &str = "已切换节点独奏状态";
pub const COPY_STATUS_SOLO_SAFE_UPDATED: &str = "已切换独奏保护状态";
pub const COPY_STATUS_THEME_SWITCHED: &str = "已切换工作室主题";
pub const COPY_STATUS_FILTER_UPDATED: &str = "已更新矩阵显示筛选";
pub const COPY_STATUS_BUDGET_TRUNCATED: &str = "已触发单帧图元上限保护，仅渲染可见区域";
pub const COPY_ERROR_CYCLE_PREFIX: &str = "已拦截反馈环路：";
pub const COPY_ERROR_MASTER_OUT: &str = "主输出总线不能作为路由源发送到其他节点";
pub const COPY_ERROR_NODE_MISSING: &str = "未找到指定的总线节点";
pub const COPY_ERROR_EDGE_MISSING: &str = "未找到指定的路由连接";
pub const COPY_INSPECTOR_EMPTY: &str = "未选中路由单元格，点击矩阵交叉点查看增益、声像与抽头点";
pub const COPY_FOOTER_HINT: &str =
    "单击矩阵格启用或选中路由，支持推子前/推子后/效果器后抽头切换与闭环拦截";
pub const COPY_ACC_ROOT: &str = "总线矩阵路由视图根容器";
pub const COPY_ACC_HEADER: &str = "总线矩阵路由工具栏";
pub const COPY_ACC_CANVAS: &str = "总线矩阵路由绘制画布";
pub const COPY_ACC_FOOTER: &str = "总线矩阵路由检查器与状态栏";
pub const COPY_THEME_DARK: &str = "暗色";
pub const COPY_THEME_LIGHT: &str = "亮色";
pub const COPY_THEME_WARM_ANALOG: &str = "暖色模拟";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比";
pub const COPY_NODE_VOCAL: &str = "主唱";
pub const COPY_NODE_DRUMS: &str = "鼓组";
pub const COPY_NODE_BASS: &str = "贝斯";
pub const COPY_NODE_GUITAR: &str = "吉他";
pub const COPY_NODE_VOCAL_GROUP: &str = "人声编组";
pub const COPY_NODE_RHYTHM_GROUP: &str = "节奏编组";
pub const COPY_NODE_PLATE_REVERB: &str = "板式混响";
pub const COPY_NODE_SIDECHAIN_BUS: &str = "低频侧链";
pub const COPY_NODE_MASTER_OUT: &str = "主输出总线";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_FILTER_ALL,
    COPY_FILTER_TRACK,
    COPY_FILTER_SUBGROUP,
    COPY_FILTER_AUX_FX,
    COPY_FILTER_SIDECHAIN,
    COPY_FILTER_MASTER,
    COPY_TAP_ALL,
    COPY_TAP_PRE_FADER,
    COPY_TAP_POST_FADER,
    COPY_TAP_POST_FX,
    COPY_TAP_SHORT_PRE,
    COPY_TAP_SHORT_POST,
    COPY_TAP_SHORT_FX,
    COPY_COL_SOURCE,
    COPY_COL_LATENCY,
    COPY_COL_LAYER,
    COPY_BADGE_MUTE,
    COPY_BADGE_SOLO,
    COPY_BADGE_SOLO_SAFE,
    COPY_BADGE_PHASE,
    COPY_BADGE_DISABLED,
    COPY_BADGE_MASTER,
    COPY_STATUS_READY,
    COPY_STATUS_RESET,
    COPY_STATUS_SELECTION_CLEARED,
    COPY_STATUS_EDGE_ADDED,
    COPY_STATUS_EDGE_TOGGLED_ON,
    COPY_STATUS_EDGE_TOGGLED_OFF,
    COPY_STATUS_TAP_CYCLED,
    COPY_STATUS_GAIN_UPDATED,
    COPY_STATUS_PAN_UPDATED,
    COPY_STATUS_PHASE_INVERTED,
    COPY_STATUS_PHASE_NORMAL,
    COPY_STATUS_MUTE_UPDATED,
    COPY_STATUS_SOLO_UPDATED,
    COPY_STATUS_SOLO_SAFE_UPDATED,
    COPY_STATUS_THEME_SWITCHED,
    COPY_STATUS_FILTER_UPDATED,
    COPY_STATUS_BUDGET_TRUNCATED,
    COPY_ERROR_CYCLE_PREFIX,
    COPY_ERROR_MASTER_OUT,
    COPY_ERROR_NODE_MISSING,
    COPY_ERROR_EDGE_MISSING,
    COPY_INSPECTOR_EMPTY,
    COPY_FOOTER_HINT,
    COPY_ACC_ROOT,
    COPY_ACC_HEADER,
    COPY_ACC_CANVAS,
    COPY_ACC_FOOTER,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_THEME_WARM_ANALOG,
    COPY_THEME_HIGH_CONTRAST,
    COPY_NODE_VOCAL,
    COPY_NODE_DRUMS,
    COPY_NODE_BASS,
    COPY_NODE_GUITAR,
    COPY_NODE_VOCAL_GROUP,
    COPY_NODE_RHYTHM_GROUP,
    COPY_NODE_PLATE_REVERB,
    COPY_NODE_SIDECHAIN_BUS,
    COPY_NODE_MASTER_OUT,
];

pub const fn bus_kind_short_label(kind: BusKind) -> &'static str {
    match kind {
        BusKind::Track => COPY_FILTER_TRACK,
        BusKind::SubGroup => COPY_FILTER_SUBGROUP,
        BusKind::AuxFx => COPY_FILTER_AUX_FX,
        BusKind::Sidechain => COPY_FILTER_SIDECHAIN,
        BusKind::Master => COPY_FILTER_MASTER,
    }
}

pub const fn tap_point_short_label(tap: RoutingTapPoint) -> &'static str {
    match tap {
        RoutingTapPoint::PreFader => COPY_TAP_SHORT_PRE,
        RoutingTapPoint::PostFader => COPY_TAP_SHORT_POST,
        RoutingTapPoint::PostFx => COPY_TAP_SHORT_FX,
    }
}

pub fn format_latency_summary(samples: u32, sample_rate_hz: f64) -> String {
    let safe_rate = if sample_rate_hz.is_finite() && sample_rate_hz > 0.0 {
        sample_rate_hz
    } else {
        48_000.0
    };
    let ms = (samples as f64 / safe_rate) * 1000.0;
    format!("{samples} 采样 · {}", format_ms(ms))
}

pub fn format_latency_compact(samples: u32) -> String {
    format!("{samples}s")
}

pub fn format_layer_badge(layer_index: usize) -> String {
    format!("第{}层", layer_index + 1)
}

pub fn format_cell_gain(gain_db: f64) -> String {
    if gain_db <= -95.5 {
        "静音".to_owned()
    } else if gain_db >= 0.0 {
        format!("+{gain_db:.1}")
    } else {
        format!("{gain_db:.1}")
    }
}

pub fn format_pan_label(pan: f64) -> String {
    if pan.abs() < 0.01 {
        "居中".to_owned()
    } else if pan < 0.0 {
        format!("左 {:.0}%", pan.abs() * 100.0)
    } else {
        format!("右 {:.0}%", pan * 100.0)
    }
}

pub fn format_inspector_edge(
    source_name: &str,
    target_name: &str,
    gain_db: f64,
    pan: f64,
    tap_point: RoutingTapPoint,
    phase_invert: bool,
    enabled: bool,
) -> String {
    let state_text = if enabled { "已启用" } else { "已旁通" };
    let phase_text = if phase_invert {
        "反相"
    } else {
        "正常相位"
    };
    format!(
        "{source_name} → {target_name} | 增益 {} | 声像 {} | 抽头 {} | {phase_text} | {state_text}",
        format_db(gain_db),
        format_pan_label(pan),
        tap_point.label_zh(),
    )
}

pub fn format_header_metrics(
    node_count: usize,
    edge_count: usize,
    layer_count: usize,
    max_latency_samples: u32,
    sample_rate_hz: f64,
) -> String {
    format!(
        "节点 {node_count} · 路由 {edge_count} · 拓扑 {layer_count} 层 · 最大累计延迟 {}",
        format_latency_summary(max_latency_samples, sample_rate_hz)
    )
}

pub fn format_primitive_badge(used: usize, limit: usize) -> String {
    format!("图元 {used}/{limit}")
}
