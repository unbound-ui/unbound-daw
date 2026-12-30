pub const COPY_VIEW_TITLE: &str = "交互式音乐状态转换工作台";
pub const COPY_ACC_ROOT: &str = "交互式音乐状态转换拓扑图与时间轴过渡预览工作区";
pub const COPY_ACC_CANVAS: &str = "音乐状态转换拓扑图与垂直分层电平画布";

pub const COPY_GRAPH_HEADING: &str = "状态转换拓扑图";
pub const COPY_PREVIEW_HEADING: &str = "时间轴过渡预览";
pub const COPY_LAYERS_HEADING: &str = "垂直分层实时电平";

pub const COPY_STATUS_ACTIVE: &str = "播放中";
pub const COPY_STATUS_PENDING: &str = "待切入";
pub const COPY_STATUS_WARNING: &str = "告警";
pub const COPY_STATUS_HEALTHY: &str = "拓扑正常";
pub const COPY_STATUS_TRANSITIONING: &str = "过渡中";
pub const COPY_BRIDGE_BADGE: &str = "桥段";

pub const COPY_LANE_SOURCE: &str = "源段落";
pub const COPY_LANE_DEST: &str = "目标段落";
pub const COPY_ZONE_PRE_ENTRY: &str = "预进入";
pub const COPY_ZONE_BODY: &str = "主体循环";
pub const COPY_ZONE_POST_EXIT: &str = "退出尾音";
pub const COPY_ZONE_CROSSFADE: &str = "等功率交叉淡变";

pub const COPY_CUE_ENTRY: &str = "进入标记";
pub const COPY_CUE_EXIT: &str = "退出标记";
pub const COPY_CUE_CUSTOM: &str = "自定义标记";
pub const COPY_PLAYHEAD_LABEL: &str = "播放游标";

pub const COPY_MUTE_SHORT: &str = "静";
pub const COPY_SOLO_SHORT: &str = "独";
pub const COPY_EMPTY_GRAPH_HINT: &str = "暂无音乐段落节点";
pub const COPY_EMPTY_LAYERS_HINT: &str = "暂无垂直分层轨道";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_VIEW_TITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_GRAPH_HEADING,
    COPY_PREVIEW_HEADING,
    COPY_LAYERS_HEADING,
    COPY_STATUS_ACTIVE,
    COPY_STATUS_PENDING,
    COPY_STATUS_WARNING,
    COPY_STATUS_HEALTHY,
    COPY_STATUS_TRANSITIONING,
    COPY_BRIDGE_BADGE,
    COPY_LANE_SOURCE,
    COPY_LANE_DEST,
    COPY_ZONE_PRE_ENTRY,
    COPY_ZONE_BODY,
    COPY_ZONE_POST_EXIT,
    COPY_ZONE_CROSSFADE,
    COPY_CUE_ENTRY,
    COPY_CUE_EXIT,
    COPY_CUE_CUSTOM,
    COPY_PLAYHEAD_LABEL,
    COPY_MUTE_SHORT,
    COPY_SOLO_SHORT,
    COPY_EMPTY_GRAPH_HINT,
    COPY_EMPTY_LAYERS_HINT,
];

#[must_use]
pub fn format_header_summary(node_count: usize, edge_count: usize, warnings: usize) -> String {
    if warnings == 0 {
        format!("{node_count} 段落 · {edge_count} 过渡 · {COPY_STATUS_HEALTHY}")
    } else {
        format!("{node_count} 段落 · {edge_count} 过渡 · {warnings} 项{COPY_STATUS_WARNING}")
    }
}

#[must_use]
pub fn format_crossfade_badge(progress_norm: f32) -> String {
    let clamped = if progress_norm.is_finite() {
        progress_norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pct = (clamped * 100.0).round() as u32;
    format!("{COPY_STATUS_TRANSITIONING} {pct}%")
}

#[must_use]
pub fn format_gain_db(gain_db: f32, muted: bool) -> String {
    if muted || !gain_db.is_finite() || gain_db <= -90.0 {
        "-96.0 dB".to_string()
    } else {
        format!("{gain_db:+.1} dB")
    }
}

#[must_use]
pub fn format_layers_summary(visible_count: usize, total_count: usize) -> String {
    if total_count > visible_count {
        format!("显示 {visible_count}/{total_count} 层")
    } else {
        format!("共 {total_count} 层")
    }
}
