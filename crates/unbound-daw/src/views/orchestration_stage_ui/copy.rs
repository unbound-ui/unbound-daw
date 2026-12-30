pub const COPY_ACC_ROOT: &str = "管弦厅堂摆位舞台工作台";
pub const COPY_ACC_CANVAS: &str = "管弦乐团舞台声部与话筒阵列画布";
pub const COPY_VIEW_TITLE: &str = "管弦厅堂摆位舞台";
pub const COPY_STAGE_SUBTITLE: &str = "二维音乐厅声场 · 声部拖拽摆位与四组话筒阵列";
pub const COPY_CONDUCTOR_PODIUM: &str = "指挥台";

pub const COPY_LAYOUT_AMERICAN: &str = "美式摆位";
pub const COPY_LAYOUT_GERMAN: &str = "德式摆位";

pub const COPY_FAMILY_STRINGS: &str = "弦乐组";
pub const COPY_FAMILY_WOODWINDS: &str = "木管组";
pub const COPY_FAMILY_BRASS: &str = "铜管组";
pub const COPY_FAMILY_PERCUSSION: &str = "打击乐组";

pub const COPY_MIC_CLOSE: &str = "近距麦";
pub const COPY_MIC_DECCA_TREE: &str = "迪卡树";
pub const COPY_MIC_DECCA_LEFT: &str = "迪卡左";
pub const COPY_MIC_DECCA_CENTER: &str = "迪卡中";
pub const COPY_MIC_DECCA_RIGHT: &str = "迪卡右";
pub const COPY_MIC_OUTRIGGER: &str = "侧翼麦";
pub const COPY_MIC_OUTRIGGER_LEFT: &str = "侧翼左";
pub const COPY_MIC_OUTRIGGER_RIGHT: &str = "侧翼右";
pub const COPY_MIC_AMBIENT: &str = "环境麦";
pub const COPY_MIC_AMBIENT_LEFT: &str = "环境左";
pub const COPY_MIC_AMBIENT_RIGHT: &str = "环境右";

pub const COPY_TOGGLE_MIC_ON: &str = "话筒阵列：显示";
pub const COPY_TOGGLE_MIC_OFF: &str = "话筒阵列：隐藏";
pub const COPY_TOGGLE_RAYS_ON: &str = "早期反射：显示";
pub const COPY_TOGGLE_RAYS_OFF: &str = "早期反射：隐藏";

pub const COPY_AXIS_LEFT: &str = "舞台左侧";
pub const COPY_AXIS_RIGHT: &str = "舞台右侧";
pub const COPY_AXIS_BACK: &str = "后排台深";
pub const COPY_EMPTY_HINT: &str = "当前舞台暂无声部节点，加载编制模板后即可调整摆位";

pub const COPY_SECTION_VIOLIN_1: &str = "第一小提琴";
pub const COPY_SECTION_VIOLIN_2: &str = "第二小提琴";
pub const COPY_SECTION_VIOLA: &str = "中提琴";
pub const COPY_SECTION_CELLO: &str = "大提琴";
pub const COPY_SECTION_BASS: &str = "低音提琴";
pub const COPY_SECTION_FLUTE: &str = "长笛";
pub const COPY_SECTION_OBOE: &str = "双簧管";
pub const COPY_SECTION_CLARINET: &str = "单簧管";
pub const COPY_SECTION_BASSOON: &str = "巴松";
pub const COPY_SECTION_HORN: &str = "圆号";
pub const COPY_SECTION_TRUMPET: &str = "小号";
pub const COPY_SECTION_TROMBONE: &str = "长号";
pub const COPY_SECTION_TUBA: &str = "大号";
pub const COPY_SECTION_TIMPANI: &str = "定音鼓";
pub const COPY_SECTION_PERC: &str = "打击乐";
pub const COPY_SECTION_HARP: &str = "竖琴";

pub const COPY_STATUS_MUTED: &str = "静音";
pub const COPY_STATUS_SOLO: &str = "独奏";
pub const COPY_STATUS_WARNING: &str = "音域警示";
pub const COPY_STATUS_ERROR: &str = "越界告警";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_VIEW_TITLE,
    COPY_STAGE_SUBTITLE,
    COPY_CONDUCTOR_PODIUM,
    COPY_LAYOUT_AMERICAN,
    COPY_LAYOUT_GERMAN,
    COPY_FAMILY_STRINGS,
    COPY_FAMILY_WOODWINDS,
    COPY_FAMILY_BRASS,
    COPY_FAMILY_PERCUSSION,
    COPY_MIC_CLOSE,
    COPY_MIC_DECCA_TREE,
    COPY_MIC_DECCA_LEFT,
    COPY_MIC_DECCA_CENTER,
    COPY_MIC_DECCA_RIGHT,
    COPY_MIC_OUTRIGGER,
    COPY_MIC_OUTRIGGER_LEFT,
    COPY_MIC_OUTRIGGER_RIGHT,
    COPY_MIC_AMBIENT,
    COPY_MIC_AMBIENT_LEFT,
    COPY_MIC_AMBIENT_RIGHT,
    COPY_TOGGLE_MIC_ON,
    COPY_TOGGLE_MIC_OFF,
    COPY_TOGGLE_RAYS_ON,
    COPY_TOGGLE_RAYS_OFF,
    COPY_AXIS_LEFT,
    COPY_AXIS_RIGHT,
    COPY_AXIS_BACK,
    COPY_EMPTY_HINT,
    COPY_SECTION_VIOLIN_1,
    COPY_SECTION_VIOLIN_2,
    COPY_SECTION_VIOLA,
    COPY_SECTION_CELLO,
    COPY_SECTION_BASS,
    COPY_SECTION_FLUTE,
    COPY_SECTION_OBOE,
    COPY_SECTION_CLARINET,
    COPY_SECTION_BASSOON,
    COPY_SECTION_HORN,
    COPY_SECTION_TRUMPET,
    COPY_SECTION_TROMBONE,
    COPY_SECTION_TUBA,
    COPY_SECTION_TIMPANI,
    COPY_SECTION_PERC,
    COPY_SECTION_HARP,
    COPY_STATUS_MUTED,
    COPY_STATUS_SOLO,
    COPY_STATUS_WARNING,
    COPY_STATUS_ERROR,
];

#[must_use]
pub fn format_header_badge(section_count: usize, layout_label: &str) -> String {
    format!("{layout_label} · {section_count} 声部")
}

#[must_use]
pub fn format_selected_section_status(
    label_zh: &str,
    players: u8,
    stage_x: f32,
    stage_y: f32,
    early_reflection_ms: f32,
) -> String {
    format!(
        "当前声部：{label_zh}（{players} 人） · 坐标 ({stage_x:.1}米, {stage_y:.1}米) · 早期反射 {early_reflection_ms:.1} 毫秒"
    )
}

#[must_use]
pub fn format_players_badge(players: u8) -> String {
    format!("{players}")
}

#[must_use]
pub fn format_depth_label(meters: f32) -> String {
    format!("{meters:.0}米")
}
