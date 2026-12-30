pub const COPY_CANVAS_TITLE: &str = "三维极坐标声像画布";
pub const COPY_CANVAS_SUBTITLE: &str = "俯视声场定位、仰角侧视弧、扩散圈与运动轨迹实时预览";

pub const COPY_LAYOUT_PREFIX: &str = "当前阵型：";
pub const COPY_LAYOUT_FALLBACK: &str = "未命名阵型";

pub const COPY_BINAURAL_ON: &str = "双耳监听：开启";
pub const COPY_BINAURAL_OFF: &str = "双耳监听：关闭";

pub const COPY_HEAD_YAW_PREFIX: &str = "头动偏航：";
pub const COPY_UNIT_DEG: &str = "度";
pub const COPY_UNIT_PCT: &str = "百分";

pub const COPY_DISC_TITLE: &str = "俯视极坐标声场";
pub const COPY_ELEVATION_TITLE: &str = "仰角侧视弧";
pub const COPY_INSPECTOR_TITLE: &str = "选中对象与场景摘要";

pub const COPY_AXIS_FRONT: &str = "正前";
pub const COPY_AXIS_FRONT_LEFT: &str = "左前";
pub const COPY_AXIS_FRONT_RIGHT: &str = "右前";
pub const COPY_AXIS_LEFT: &str = "左侧";
pub const COPY_AXIS_RIGHT: &str = "右侧";
pub const COPY_AXIS_BACK_LEFT: &str = "左后";
pub const COPY_AXIS_BACK_RIGHT: &str = "右后";
pub const COPY_AXIS_BACK: &str = "正后";

pub const COPY_ELEV_ZENITH: &str = "天顶";
pub const COPY_ELEV_HIGH: &str = "高位";
pub const COPY_ELEV_HORIZON: &str = "水平";
pub const COPY_ELEV_LOW: &str = "低位";
pub const COPY_ELEV_NADIR: &str = "底部";

pub const COPY_LISTENER_LABEL: &str = "听者";
pub const COPY_OBJECT_FALLBACK: &str = "未命名对象";
pub const COPY_EMPTY_OBJECTS: &str = "当前声场暂无可显示对象";
pub const COPY_NO_SELECTION: &str = "未选中具体对象，请在声场中点选";

pub const COPY_FIELD_AZIMUTH: &str = "方位角";
pub const COPY_FIELD_ELEVATION: &str = "仰角";
pub const COPY_FIELD_DISTANCE: &str = "距离";
pub const COPY_FIELD_SPREAD: &str = "扩散度";
pub const COPY_FIELD_STATUS: &str = "状态";

pub const COPY_STATUS_SELECTED: &str = "已选中";
pub const COPY_STATUS_ACTIVE: &str = "正常发声";
pub const COPY_STATUS_MUTED: &str = "已静音";

pub const COPY_LEGEND_OBJECT: &str = "声像对象";
pub const COPY_LEGEND_SELECTED: &str = "选中锚点";
pub const COPY_LEGEND_SPREAD: &str = "扩散范围";
pub const COPY_LEGEND_TRAIL: &str = "运动轨迹";
pub const COPY_LEGEND_MUTED: &str = "静音对象";

pub const COPY_FOOTER_OBJECTS_PREFIX: &str = "已渲染对象：";
pub const COPY_FOOTER_TRAIL_PREFIX: &str = "轨迹点数：";
pub const COPY_FOOTER_PRIMITIVES_PREFIX: &str = "图元数：";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("画布标题", COPY_CANVAS_TITLE),
    ("画布副标题", COPY_CANVAS_SUBTITLE),
    ("阵型前缀", COPY_LAYOUT_PREFIX),
    ("阵型兜底", COPY_LAYOUT_FALLBACK),
    ("双耳开启", COPY_BINAURAL_ON),
    ("双耳关闭", COPY_BINAURAL_OFF),
    ("头动偏航前缀", COPY_HEAD_YAW_PREFIX),
    ("角度单位", COPY_UNIT_DEG),
    ("俯视图标题", COPY_DISC_TITLE),
    ("仰角图标题", COPY_ELEVATION_TITLE),
    ("摘要标题", COPY_INSPECTOR_TITLE),
    ("方位正前", COPY_AXIS_FRONT),
    ("方位左前", COPY_AXIS_FRONT_LEFT),
    ("方位右前", COPY_AXIS_FRONT_RIGHT),
    ("方位左侧", COPY_AXIS_LEFT),
    ("方位右侧", COPY_AXIS_RIGHT),
    ("方位左后", COPY_AXIS_BACK_LEFT),
    ("方位右后", COPY_AXIS_BACK_RIGHT),
    ("方位正后", COPY_AXIS_BACK),
    ("仰角天顶", COPY_ELEV_ZENITH),
    ("仰角高位", COPY_ELEV_HIGH),
    ("仰角水平", COPY_ELEV_HORIZON),
    ("仰角低位", COPY_ELEV_LOW),
    ("仰角底部", COPY_ELEV_NADIR),
    ("听者标签", COPY_LISTENER_LABEL),
    ("对象兜底", COPY_OBJECT_FALLBACK),
    ("空态提示", COPY_EMPTY_OBJECTS),
    ("未选中提示", COPY_NO_SELECTION),
    ("字段方位角", COPY_FIELD_AZIMUTH),
    ("字段仰角", COPY_FIELD_ELEVATION),
    ("字段距离", COPY_FIELD_DISTANCE),
    ("字段扩散度", COPY_FIELD_SPREAD),
    ("字段状态", COPY_FIELD_STATUS),
    ("状态已选中", COPY_STATUS_SELECTED),
    ("状态正常", COPY_STATUS_ACTIVE),
    ("状态静音", COPY_STATUS_MUTED),
    ("图例对象", COPY_LEGEND_OBJECT),
    ("图例选中", COPY_LEGEND_SELECTED),
    ("图例扩散", COPY_LEGEND_SPREAD),
    ("图例轨迹", COPY_LEGEND_TRAIL),
    ("图例静音", COPY_LEGEND_MUTED),
    ("页脚对象前缀", COPY_FOOTER_OBJECTS_PREFIX),
    ("页脚轨迹前缀", COPY_FOOTER_TRAIL_PREFIX),
    ("页脚图元前缀", COPY_FOOTER_PRIMITIVES_PREFIX),
];

#[must_use]
pub fn format_layout_badge(layout_label: &str) -> String {
    let trimmed = layout_label.trim();
    if trimmed.is_empty() {
        format!("{COPY_LAYOUT_PREFIX}{COPY_LAYOUT_FALLBACK}")
    } else {
        format!("{COPY_LAYOUT_PREFIX}{trimmed}")
    }
}

#[must_use]
pub fn format_head_yaw_badge(yaw_deg: f32) -> String {
    let safe = if yaw_deg.is_finite() { yaw_deg } else { 0.0 };
    format!("{COPY_HEAD_YAW_PREFIX}{safe:+.0}{COPY_UNIT_DEG}")
}

#[must_use]
pub fn format_degrees(deg: f32) -> String {
    let safe = if deg.is_finite() { deg } else { 0.0 };
    format!("{safe:+.1}{COPY_UNIT_DEG}")
}

#[must_use]
pub fn format_ratio_percent(ratio: f32) -> String {
    let safe = if ratio.is_finite() {
        ratio.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pct = (safe * 100.0).round() as i32;
    format!("{pct}%")
}

#[must_use]
pub fn format_object_display_name(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        COPY_OBJECT_FALLBACK.to_owned()
    } else {
        trimmed.to_owned()
    }
}

#[must_use]
pub fn format_footer_objects(rendered: usize, total: usize) -> String {
    format!("{COPY_FOOTER_OBJECTS_PREFIX}{rendered}/{total}")
}

#[must_use]
pub fn format_footer_trail(trail_count: usize) -> String {
    format!("{COPY_FOOTER_TRAIL_PREFIX}{trail_count}")
}
