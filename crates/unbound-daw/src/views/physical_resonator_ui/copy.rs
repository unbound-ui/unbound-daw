pub const COPY_ACC_ROOT: &str = "物理建模谐振腔交互工作台";
pub const COPY_ACC_CANVAS: &str =
    "二维物理材质变形板、振动体几何激励拾音画布与三十二阶实时模态频谱";

pub const COPY_VIEW_TITLE: &str = "物理建模谐振腔";
pub const COPY_VIEW_SUBTITLE: &str = "材质变形板 · 振动体几何 · 三十二阶实时模态频谱";

pub const COPY_GEO_STRING: &str = "弦线";
pub const COPY_GEO_BAR: &str = "自由梁";
pub const COPY_GEO_MEMBRANE: &str = "圆形鼓膜";
pub const COPY_GEO_TUBE: &str = "圆柱气腔";

pub const COPY_PANEL_MORPH_TITLE: &str = "物理材质变形板";
pub const COPY_PANEL_GEOMETRY_TITLE: &str = "振动体几何与激励拾音";
pub const COPY_PANEL_SPECTRUM_TITLE: &str = "三十二阶实时模态频谱";

pub const COPY_AXIS_STIFFNESS_LOW: &str = "柔韧";
pub const COPY_AXIS_STIFFNESS_HIGH: &str = "刚硬";
pub const COPY_AXIS_DAMPING_LOW: &str = "余韵";
pub const COPY_AXIS_DAMPING_HIGH: &str = "干脆";
pub const COPY_AXIS_STIFFNESS_NAME: &str = "刚度";
pub const COPY_AXIS_DAMPING_NAME: &str = "阻尼";

pub const COPY_MATERIAL_NYLON: &str = "尼龙";
pub const COPY_MATERIAL_WOOD: &str = "木材";
pub const COPY_MATERIAL_VELLUM: &str = "羊皮";
pub const COPY_MATERIAL_GLASS: &str = "玻璃";
pub const COPY_MATERIAL_STEEL: &str = "精钢";

pub const COPY_HANDLE_EXCITER: &str = "激励点";
pub const COPY_HANDLE_PICKUP_LEFT: &str = "左拾音";
pub const COPY_HANDLE_PICKUP_RIGHT: &str = "右拾音";

pub const COPY_SPECTRUM_AXIS_RATIO: &str = "相对频率比与非谐波色散刻度";
pub const COPY_SPECTRUM_PEAK_LEGEND: &str = "峰值保持包络";
pub const COPY_SPECTRUM_DISPERSION_LEGEND: &str = "谐波参考刻度";

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HC: &str = "高对比";

pub const COPY_STATUS_READY: &str =
    "谐振腔画布就绪 · 拖动材质游标、切换振动体或移动激励与拾音手柄以实时塑形音色";
pub const COPY_STATUS_MORPH_UPDATED: &str = "已更新材质刚度与阻尼坐标 · 模态衰减与频谱色散同步刷新";
pub const COPY_STATUS_GEOMETRY_CHANGED: &str =
    "已切换振动体几何模型 · 三十二阶特征频率比已重新分布";
pub const COPY_STATUS_HANDLE_MOVED: &str =
    "已调整物理手柄位置 · 驻波模态耦合与立体声拾音比例已更新";
pub const COPY_STATUS_EXCITED: &str = "已注入瞬态激励脉冲 · 三十二阶模态能量与峰值保持线已激活";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_GEO_STRING,
    COPY_GEO_BAR,
    COPY_GEO_MEMBRANE,
    COPY_GEO_TUBE,
    COPY_PANEL_MORPH_TITLE,
    COPY_PANEL_GEOMETRY_TITLE,
    COPY_PANEL_SPECTRUM_TITLE,
    COPY_AXIS_STIFFNESS_LOW,
    COPY_AXIS_STIFFNESS_HIGH,
    COPY_AXIS_DAMPING_LOW,
    COPY_AXIS_DAMPING_HIGH,
    COPY_AXIS_STIFFNESS_NAME,
    COPY_AXIS_DAMPING_NAME,
    COPY_MATERIAL_NYLON,
    COPY_MATERIAL_WOOD,
    COPY_MATERIAL_VELLUM,
    COPY_MATERIAL_GLASS,
    COPY_MATERIAL_STEEL,
    COPY_HANDLE_EXCITER,
    COPY_HANDLE_PICKUP_LEFT,
    COPY_HANDLE_PICKUP_RIGHT,
    COPY_SPECTRUM_AXIS_RATIO,
    COPY_SPECTRUM_PEAK_LEGEND,
    COPY_SPECTRUM_DISPERSION_LEGEND,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_THEME_WARM,
    COPY_THEME_HC,
    COPY_STATUS_READY,
    COPY_STATUS_MORPH_UPDATED,
    COPY_STATUS_GEOMETRY_CHANGED,
    COPY_STATUS_HANDLE_MOVED,
    COPY_STATUS_EXCITED,
];

#[must_use]
pub fn format_stiffness_badge_zh(stiffness: f32) -> String {
    let pct = (stiffness.clamp(0.0, 1.0) * 100.0).round() as u32;
    format!("刚度 {pct}%")
}

#[must_use]
pub fn format_damping_badge_zh(damping: f32) -> String {
    let pct = (damping.clamp(0.0, 1.0) * 100.0).round() as u32;
    format!("阻尼 {pct}%")
}

#[must_use]
pub fn format_morph_coord_zh(stiffness: f32, damping: f32) -> String {
    let s = (stiffness.clamp(0.0, 1.0) * 100.0).round() as u32;
    let d = (damping.clamp(0.0, 1.0) * 100.0).round() as u32;
    format!("刚度 {s}% · 阻尼 {d}%")
}

#[must_use]
pub fn format_handles_summary_zh(exciter: f32, pickup_left: f32, pickup_right: f32) -> String {
    let e = (exciter.clamp(0.0, 1.0) * 100.0).round() as u32;
    let l = (pickup_left.clamp(0.0, 1.0) * 100.0).round() as u32;
    let r = (pickup_right.clamp(0.0, 1.0) * 100.0).round() as u32;
    format!("激励 {e}% · 左拾音 {l}% · 右拾音 {r}%")
}

#[must_use]
pub fn format_dispersion_summary_zh(inharmonicity: f32, active_modes: usize) -> String {
    let pct = (inharmonicity.clamp(0.0, 1.0) * 100.0).round() as u32;
    format!("非谐波色散 {pct}% · 活跃模态 {active_modes} 阶")
}

#[must_use]
pub fn format_ratio_tick_zh(ratio_whole: u32) -> String {
    format!("{ratio_whole}倍频")
}

#[must_use]
pub fn format_scale_percent_zh(percent: u32) -> String {
    format!("{percent}%")
}
