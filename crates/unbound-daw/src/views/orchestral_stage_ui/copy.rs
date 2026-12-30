use crate::views::orchestral_stage_ui::state::StageLayoutMode;

pub const COPY_STAGE_TITLE: &str = "管弦厅堂声部摆位舞台";
pub const COPY_STAGE_SUBTITLE: &str = "交互式厅堂座位图、麦克风阵列与早期反射声场预览";
pub const COPY_LAYOUT_AMERICAN: &str = "美式摆位";
pub const COPY_LAYOUT_GERMAN: &str = "德式摆位";
pub const COPY_MIC_ARRAY_ON: &str = "麦克风阵列：开启";
pub const COPY_MIC_ARRAY_OFF: &str = "麦克风阵列：关闭";
pub const COPY_RAYS_ON: &str = "早期反射线：开启";
pub const COPY_RAYS_OFF: &str = "早期反射线：关闭";
pub const COPY_CONDUCTOR_PODIUM: &str = "指挥台";
pub const COPY_AXIS_LEFT: &str = "左声场";
pub const COPY_AXIS_RIGHT: &str = "右声场";
pub const COPY_AXIS_FRONT: &str = "舞台前缘";
pub const COPY_AXIS_BACK: &str = "舞台后区";
pub const COPY_EMPTY_SELECTION_HINT: &str =
    "点选任意声部圆点可查看早期反射与声场位置，按住拖曳即可实时重排";
pub const COPY_WARNING_NORMAL: &str = "状态正常";
pub const COPY_WARNING_CAUTION: &str = "音域或间距提示";
pub const COPY_WARNING_CRITICAL: &str = "声部拥挤或过载警告";

pub const COPY_FAMILY_NAMES: [&str; 8] = [
    "弦乐组",
    "木管组",
    "铜管组",
    "打击乐组",
    "竖琴与键盘",
    "合唱声部",
    "独奏声部",
    "扩展声部",
];

#[must_use]
pub const fn layout_mode_label(mode: StageLayoutMode) -> &'static str {
    match mode {
        StageLayoutMode::American => COPY_LAYOUT_AMERICAN,
        StageLayoutMode::German => COPY_LAYOUT_GERMAN,
    }
}

#[must_use]
pub const fn family_label(family_index: u8) -> &'static str {
    COPY_FAMILY_NAMES[(family_index as usize) % COPY_FAMILY_NAMES.len()]
}

#[must_use]
pub const fn warning_label(warning_level: u8) -> &'static str {
    match warning_level {
        0 => COPY_WARNING_NORMAL,
        1 => COPY_WARNING_CAUTION,
        _ => COPY_WARNING_CRITICAL,
    }
}

#[must_use]
pub fn format_stage_position(x_meters: f32, y_meters: f32) -> String {
    let x = if x_meters.is_finite() { x_meters } else { 0.0 };
    let y = if y_meters.is_finite() { y_meters } else { 0.0 };
    let side = if x < -0.05 {
        format!("偏左 {:.1} 米", x.abs())
    } else if x > 0.05 {
        format!("偏右 {:.1} 米", x.abs())
    } else {
        "居中 0.0 米".to_string()
    };
    format!("{} · 纵深 {:.1} 米", side, y.max(0.0))
}

#[must_use]
pub fn format_section_footer_primary(
    label_zh: &str,
    family_index: u8,
    players: u8,
    x_meters: f32,
    y_meters: f32,
) -> String {
    format!(
        "当前声部：{}（{} · 编制 {} 人）· {}",
        label_zh,
        family_label(family_index),
        players,
        format_stage_position(x_meters, y_meters),
    )
}

#[must_use]
pub fn format_section_footer_secondary(
    early_reflection_ms: f32,
    active_level: f32,
    warning_level: u8,
    layout_mode: StageLayoutMode,
) -> String {
    let delay = if early_reflection_ms.is_finite() {
        early_reflection_ms.max(0.0)
    } else {
        0.0
    };
    let level_pct = if active_level.is_finite() {
        (active_level.clamp(0.0, 1.0) * 100.0).round() as u32
    } else {
        0
    };
    format!(
        "早期反射 {:.1} 毫秒 · 声部活跃度 {}% · {} · 当前{}",
        delay,
        level_pct,
        warning_label(warning_level),
        layout_mode_label(layout_mode),
    )
}

#[must_use]
pub fn format_header_stats(section_count: usize, total_players: usize) -> String {
    format!(
        "已编排 {} 个声部 · 乐手总编制 {} 人",
        section_count, total_players
    )
}
