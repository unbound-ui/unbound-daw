use crate::views::studio_theme::ssot::DawThemeId;

pub const COPY_VIEW_TITLE: &str = "线阵吊挂与声场覆盖仿真";
pub const COPY_SPLAY_SECTION: &str = "箱体张角配置";
pub const COPY_AUDIENCE_SPL: &str = "观众席声压分布";
pub const COPY_RIGGING_SAFETY: &str = "吊挂载荷安全";
pub const COPY_POLAR_TITLE: &str = "超低音阵列极坐标指向";
pub const COPY_FRONT_LOBE: &str = "前向主瓣";
pub const COPY_REAR_REJECTION: &str = "舞台后向抵消";
pub const COPY_AUTO_OPTIMIZE: &str = "自动优化张角";
pub const COPY_MODE_SINGLE_POINT: &str = "单点吊挂";
pub const COPY_MODE_DUAL_POINT: &str = "双点前后吊挂";
pub const COPY_MODE_GROUND_STACK: &str = "地面堆叠";
pub const COPY_TOPO_END_FIRE: &str = "端射阵列";
pub const COPY_TOPO_CARDIOID: &str = "心形阵列";
pub const COPY_TOPO_ARC: &str = "电子弧形延时";
pub const COPY_METRIC_FRONT_SPL: &str = "前向声压";
pub const COPY_METRIC_FBR: &str = "前后抑制比";
pub const COPY_METRIC_UNIFORMITY: &str = "均匀度偏差";
pub const COPY_METRIC_AIR_LOSS: &str = "高频空气吸收";
pub const COPY_SAFETY_OK: &str = "安全系数达标";
pub const COPY_SAFETY_ALERT: &str = "载荷超限告警";
pub const COPY_ANGLE_FRONT: &str = "0° 前向";
pub const COPY_ANGLE_RIGHT: &str = "90° 右侧";
pub const COPY_ANGLE_REAR: &str = "180° 后向";
pub const COPY_ANGLE_LEFT: &str = "270° 左侧";
pub const COPY_ACC_ROOT: &str = "线阵覆盖与极坐标视图";
pub const COPY_ACC_RIGGING: &str = "线阵吊挂与声压分布画布";
pub const COPY_ACC_POLAR: &str = "超低音极坐标指向画布";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_VIEW_TITLE,
    COPY_SPLAY_SECTION,
    COPY_AUDIENCE_SPL,
    COPY_RIGGING_SAFETY,
    COPY_POLAR_TITLE,
    COPY_FRONT_LOBE,
    COPY_REAR_REJECTION,
    COPY_AUTO_OPTIMIZE,
    COPY_MODE_SINGLE_POINT,
    COPY_MODE_DUAL_POINT,
    COPY_MODE_GROUND_STACK,
    COPY_TOPO_END_FIRE,
    COPY_TOPO_CARDIOID,
    COPY_TOPO_ARC,
    COPY_METRIC_FRONT_SPL,
    COPY_METRIC_FBR,
    COPY_METRIC_UNIFORMITY,
    COPY_METRIC_AIR_LOSS,
    COPY_SAFETY_OK,
    COPY_SAFETY_ALERT,
];

#[must_use]
pub const fn theme_label_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => "深色工作室",
        DawThemeId::Light => "浅色工作室",
        DawThemeId::WarmAnalog => "暖色模拟",
        DawThemeId::HighContrast => "高对比度",
    }
}

#[must_use]
pub const fn safety_status_label(compliant: bool) -> &'static str {
    if compliant {
        COPY_SAFETY_OK
    } else {
        COPY_SAFETY_ALERT
    }
}

#[must_use]
pub const fn topology_label_by_slot(slot: u8) -> &'static str {
    match slot % 3 {
        0 => COPY_TOPO_CARDIOID,
        1 => COPY_TOPO_END_FIRE,
        _ => COPY_TOPO_ARC,
    }
}
