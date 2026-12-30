pub const COPY_PANEL_TITLE: &str = "键区映射画布";
pub const COPY_PANEL_SUBTITLE: &str = "多力度分层与轮循矩阵";
pub const COPY_BTN_AUTO_FILL: &str = "自动铺满键区";
pub const COPY_BTN_TUNE_DOWN: &str = "音分减一";
pub const COPY_BTN_TUNE_UP: &str = "音分加一";
pub const COPY_BTN_RELEASE_LAYER: &str = "离键采样层";
pub const COPY_BTN_RR_ALL: &str = "全部轮循组";
pub const COPY_BTN_KS_ALL: &str = "全部演奏法";
pub const COPY_LABEL_KEYSWITCH_GROUP: &str = "演奏法切换组";
pub const COPY_LABEL_ROUND_ROBIN: &str = "轮循组";
pub const COPY_LABEL_ROOT_KEY: &str = "根音";
pub const COPY_LABEL_VELOCITY_LAYER: &str = "力度分层";
pub const COPY_LABEL_TUNE_ADJUST: &str = "多选音分微调";
pub const COPY_LABEL_RELEASE_TAG: &str = "离键";
pub const COPY_LABEL_EMPTY_ZONES: &str = "当前筛选下暂无键区，点击自动铺满或切换筛选";
pub const COPY_LABEL_PIANO_KEYSWITCH_ZONE: &str = "切换键区";
pub const COPY_ACC_ROOT: &str = "键区映射矩阵工作区";
pub const COPY_ACC_CANVAS: &str = "交互式钢琴键盘与二维键区力度映射画布";
pub const COPY_ACC_TOOLBAR: &str = "键区映射工具栏";
pub const COPY_ACC_KEYBOARD: &str = "交互式钢琴键盘";
pub const COPY_LABEL_OCTAVE_AXIS: &str = "音高键位";
pub const COPY_LABEL_VELOCITY_AXIS: &str = "力度";
pub const COPY_LABEL_SELECTED_PREFIX: &str = "已选";
pub const COPY_LABEL_UNIT_ZONES: &str = "个键区";
pub const COPY_LABEL_CENTS_SUFFIX: &str = "音分";
pub const COPY_LABEL_RR_PREFIX: &str = "轮循";
pub const COPY_LABEL_DEMO_KS_SUSTAIN: &str = "持续音";
pub const COPY_LABEL_DEMO_KS_STACCATO: &str = "断奏";
pub const COPY_LABEL_DEMO_KS_LEGATO: &str = "连奏";
pub const COPY_LABEL_DEMO_KS_PIZZ: &str = "拨弦";
pub const COPY_LABEL_DEMO_ZONE_BASS: &str = "低音共鸣";
pub const COPY_LABEL_DEMO_ZONE_WARM: &str = "中低温暖";
pub const COPY_LABEL_DEMO_ZONE_MAIN: &str = "主音色层";
pub const COPY_LABEL_DEMO_ZONE_BRIGHT: &str = "明亮高音";
pub const COPY_LABEL_DEMO_ZONE_REL: &str = "琴键离键声";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_BTN_AUTO_FILL,
    COPY_BTN_TUNE_DOWN,
    COPY_BTN_TUNE_UP,
    COPY_BTN_RELEASE_LAYER,
    COPY_BTN_RR_ALL,
    COPY_BTN_KS_ALL,
    COPY_LABEL_KEYSWITCH_GROUP,
    COPY_LABEL_ROUND_ROBIN,
    COPY_LABEL_ROOT_KEY,
    COPY_LABEL_VELOCITY_LAYER,
    COPY_LABEL_TUNE_ADJUST,
    COPY_LABEL_RELEASE_TAG,
    COPY_LABEL_EMPTY_ZONES,
    COPY_LABEL_PIANO_KEYSWITCH_ZONE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_ACC_TOOLBAR,
    COPY_ACC_KEYBOARD,
    COPY_LABEL_OCTAVE_AXIS,
    COPY_LABEL_VELOCITY_AXIS,
    COPY_LABEL_SELECTED_PREFIX,
    COPY_LABEL_UNIT_ZONES,
    COPY_LABEL_CENTS_SUFFIX,
    COPY_LABEL_RR_PREFIX,
    COPY_LABEL_DEMO_KS_SUSTAIN,
    COPY_LABEL_DEMO_KS_STACCATO,
    COPY_LABEL_DEMO_KS_LEGATO,
    COPY_LABEL_DEMO_KS_PIZZ,
    COPY_LABEL_DEMO_ZONE_BASS,
    COPY_LABEL_DEMO_ZONE_WARM,
    COPY_LABEL_DEMO_ZONE_MAIN,
    COPY_LABEL_DEMO_ZONE_BRIGHT,
    COPY_LABEL_DEMO_ZONE_REL,
];

const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

#[must_use]
pub fn format_midi_note_name(midi_key: u8) -> String {
    let clamped = midi_key.min(127);
    let pitch_class = usize::from(clamped % 12);
    let octave = i16::from(clamped / 12) - 1;
    let name = NOTE_NAMES[pitch_class];
    format!("{name}{octave}")
}

#[must_use]
pub fn format_rr_badge(rr_group: u8) -> String {
    format!("{COPY_LABEL_RR_PREFIX}{}", rr_group.saturating_add(1))
}

#[must_use]
pub fn format_selected_summary(selected_count: usize, avg_cents: i16) -> String {
    if selected_count == 0 {
        return format!("{COPY_LABEL_SELECTED_PREFIX} 0 {COPY_LABEL_UNIT_ZONES}");
    }
    let sign = if avg_cents > 0 { "+" } else { "" };
    format!(
        "{COPY_LABEL_SELECTED_PREFIX} {selected_count} {COPY_LABEL_UNIT_ZONES} · {sign}{avg_cents} {COPY_LABEL_CENTS_SUFFIX}"
    )
}

#[must_use]
pub fn format_tune_badge(tune_cents: i16) -> String {
    if tune_cents > 0 {
        format!("+{tune_cents}")
    } else {
        format!("{tune_cents}")
    }
}
