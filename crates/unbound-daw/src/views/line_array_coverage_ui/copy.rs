pub const UI_COPY_CATALOG: &[&str] = &[
    "线阵吊挂与声场覆盖仿真",
    "箱体张角配置",
    "观众席声压分布",
    "吊挂载荷安全",
    "超低音阵列极坐标指向",
    "前向主瓣",
    "舞台后向抵消",
    "自动优化张角",
    "单点吊挂",
    "双点前后吊挂",
    "地面堆叠",
    "端射阵列",
    "心形阵列",
    "电子弧形延时",
    "前向声压",
    "前后抑制比",
    "均匀度偏差",
    "高频空气吸收",
    "安全系数达标",
    "载荷超限告警",
];

pub const COPY_PANEL_TITLE: &str = "线阵吊挂与声场覆盖仿真";
pub const COPY_RIGGING_SECTION_TITLE: &str = "观众席声压分布";
pub const COPY_SPLAY_BAR_TITLE: &str = "箱体张角配置";
pub const COPY_LOAD_SAFETY_TITLE: &str = "吊挂载荷安全";
pub const COPY_POLAR_SECTION_TITLE: &str = "超低音阵列极坐标指向";
pub const COPY_FRONT_LOBE_LABEL: &str = "前向主瓣";
pub const COPY_REAR_CANCEL_LABEL: &str = "舞台后向抵消";
pub const COPY_BTN_AUTO_OPTIMIZE: &str = "自动优化张角";
pub const COPY_SUSPENSION_SINGLE: &str = "单点吊挂";
pub const COPY_SUSPENSION_DUAL: &str = "双点前后吊挂";
pub const COPY_SUSPENSION_GROUND: &str = "地面堆叠";
pub const COPY_TOPOLOGY_END_FIRE: &str = "端射阵列";
pub const COPY_TOPOLOGY_CARDIOID: &str = "心形阵列";
pub const COPY_TOPOLOGY_ARC: &str = "电子弧形延时";
pub const COPY_METRIC_FRONT_SPL: &str = "前向声压";
pub const COPY_METRIC_FBR: &str = "前后抑制比";
pub const COPY_METRIC_UNIFORMITY: &str = "均匀度偏差";
pub const COPY_METRIC_AIR_LOSS: &str = "高频空气吸收";
pub const COPY_LOAD_OK: &str = "安全系数达标";
pub const COPY_LOAD_OVERLOAD: &str = "载荷超限告警";

pub const COPY_ANGLE_FRONT: &str = "0度 前";
pub const COPY_ANGLE_RIGHT: &str = "90度 右";
pub const COPY_ANGLE_REAR: &str = "180度 后";
pub const COPY_ANGLE_LEFT: &str = "270度 左";

pub fn format_header_metrics(
    trim_height_m: f32,
    total_weight_kg: f32,
    safety_factor: f32,
) -> String {
    format!(
        "吊高 {:.1} 米 · 总重 {:.0} 千克 · 安全系数 {:.2}",
        trim_height_m, total_weight_kg, safety_factor
    )
}

pub fn format_coverage_summary(uniformity_std_dev_db: f32, probe_count: usize) -> String {
    format!(
        "{} {:.2} 分贝 · {} 个测点",
        COPY_METRIC_UNIFORMITY, uniformity_std_dev_db, probe_count
    )
}

pub fn format_selected_cabinet(index: u8, splay_deg: f32, cumulative_tilt_deg: f32) -> String {
    format!(
        "第 {} 箱 · 张角 {:.1} 度 · 倾角 {:.1} 度",
        index.saturating_add(1),
        splay_deg,
        cumulative_tilt_deg
    )
}

pub fn format_polar_summary(fbr_db: f32, bin_count: usize) -> String {
    format!(
        "{} {:.1} 分贝 · {} 个方位",
        COPY_METRIC_FBR, fbr_db, bin_count
    )
}

pub fn format_distance_tick(distance_m: f32) -> String {
    format!("{:.0}米", distance_m)
}

pub fn format_height_tick(height_m: f32) -> String {
    format!("{:.0}米", height_m)
}

pub fn format_db_ring(db_rel: f32) -> String {
    format!("{:.0}分贝", db_rel)
}

pub fn format_spl_tick(spl_db: f32) -> String {
    format!("{:.0}分贝", spl_db)
}
