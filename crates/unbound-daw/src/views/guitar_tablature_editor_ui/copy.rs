pub const COPY_ACC_ROOT: &str = "六线谱滚动编辑器与扫弦技法属性工作台";
pub const COPY_ACC_CANVAS: &str = "六线谱滚动编辑与扫弦技法画布";

pub const COPY_TITLE_MAIN: &str = "六线谱滚动编辑器";
pub const COPY_SUBTITLE_TUNING_SIX: &str = "标准六弦调弦";
pub const COPY_SUBTITLE_TUNING_SEVEN: &str = "七弦标准调弦";
pub const COPY_SUBTITLE_TUNING_EIGHT: &str = "八弦低音调弦";
pub const COPY_SUBTITLE_TUNING_BASS: &str = "四弦贝斯调弦";
pub const COPY_CAPO_PREFIX: &str = "变调夹第";
pub const COPY_CAPO_SUFFIX: &str = "品";
pub const COPY_CAPO_NONE: &str = "无变调夹";

pub const COPY_BTN_FOLLOW_ON: &str = "跟随播放头：开";
pub const COPY_BTN_FOLLOW_OFF: &str = "跟随播放头：关";
pub const COPY_BTN_AUTO_OPTIMIZE: &str = "自动优化指法";
pub const COPY_BTN_EXPORT_ASCII: &str = "导出文字六线谱";
pub const COPY_BTN_IMPORT_TAB: &str = "导入六线谱";

pub const COPY_SECTION_CHORD_STRIP: &str = "当前可见和弦指型";
pub const COPY_SECTION_INSPECTOR: &str = "扫弦与演奏技法属性";
pub const COPY_SECTION_TECHNIQUES: &str = "演奏技法速选";
pub const COPY_SECTION_PICK_DIRECTION: &str = "拨片方向";
pub const COPY_SECTION_FINGERING_STYLE: &str = "自动指法策略";
pub const COPY_SECTION_STRUM_SLIDERS: &str = "扫弦与共鸣调制";
pub const COPY_SECTION_SELECTION_SUMMARY: &str = "选中音符与护弦摘要";

pub const COPY_TECH_HAMMER_ON: &str = "击弦";
pub const COPY_TECH_PULL_OFF: &str = "勾弦";
pub const COPY_TECH_SLIDE: &str = "滑音";
pub const COPY_TECH_BEND: &str = "推弦";
pub const COPY_TECH_VIBRATO: &str = "揉弦";
pub const COPY_TECH_PALM_MUTE: &str = "护弦闷音";
pub const COPY_TECH_HARMONIC: &str = "泛音";
pub const COPY_TECH_TAP: &str = "点弦";
pub const COPY_TECH_LET_RING: &str = "延音";

pub const COPY_PICK_DOWNSTROKE: &str = "下扫";
pub const COPY_PICK_UPSTROKE: &str = "上扫";
pub const COPY_PICK_ALTERNATE: &str = "交替";
pub const COPY_PICK_FINGERSTYLE: &str = "指弹";

pub const COPY_STYLE_BALANCED: &str = "均衡";
pub const COPY_STYLE_OPEN_POSITION: &str = "开放把位";
pub const COPY_STYLE_HIGH_FRET_LEAD: &str = "高把位主音";
pub const COPY_STYLE_SHRED_ECONOMY: &str = "速弹经济";
pub const COPY_STYLE_BASS_GROOVE: &str = "贝斯律动";

pub const COPY_SLIDER_STRUM_SPREAD: &str = "扫弦展开时长";
pub const COPY_SLIDER_ACCEL_CURVE: &str = "扫弦加速曲线";
pub const COPY_SLIDER_TIMING_JITTER: &str = "人性化微抖动";
pub const COPY_SLIDER_PALM_MUTE: &str = "护弦闷音深度";
pub const COPY_SLIDER_SYMPATHETIC: &str = "开放弦共鸣比例";
pub const COPY_SLIDER_BEND_SEMITONES: &str = "推弦音高偏移";

pub const COPY_STATUS_READY: &str = "就绪：点击音符编辑品位，或切换右侧技法开关";
pub const COPY_STATUS_OPTIMIZED: &str = "已完成自动指法优化并收敛把位跨度";
pub const COPY_STATUS_EXPORTED: &str = "已生成标准文字六线谱文本";
pub const COPY_STATUS_IMPORTED: &str = "已导入六线谱乐句并对齐小节节拍";

pub const COPY_ZOOM_PREFIX: &str = "缩放";
pub const COPY_MEASURE_PREFIX: &str = "第";
pub const COPY_MEASURE_SUFFIX: &str = "小节";
pub const COPY_SELECTED_PREFIX: &str = "已选音符";
pub const COPY_SELECTED_UNIT: &str = "个";
pub const COPY_STRING_UNIT: &str = "弦";
pub const COPY_FRET_UNIT: &str = "品";
pub const COPY_SEMITONE_UNIT: &str = "半音";
pub const COPY_MS_UNIT: &str = "毫秒";
pub const COPY_BPM_PREFIX: &str = "速度";
pub const COPY_PALM_MUTE_BADGE: &str = "护弦";
pub const COPY_BEND_FULL: &str = "全音推";
pub const COPY_BEND_HALF: &str = "半音推";
pub const COPY_EMPTY_SELECTION: &str = "未选中音符，点击谱面品位数字即可编辑";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_TITLE_MAIN,
    COPY_SUBTITLE_TUNING_SIX,
    COPY_SUBTITLE_TUNING_SEVEN,
    COPY_SUBTITLE_TUNING_EIGHT,
    COPY_SUBTITLE_TUNING_BASS,
    COPY_CAPO_PREFIX,
    COPY_CAPO_NONE,
    COPY_BTN_FOLLOW_ON,
    COPY_BTN_FOLLOW_OFF,
    COPY_BTN_AUTO_OPTIMIZE,
    COPY_BTN_EXPORT_ASCII,
    COPY_BTN_IMPORT_TAB,
    COPY_SECTION_CHORD_STRIP,
    COPY_SECTION_INSPECTOR,
    COPY_SECTION_TECHNIQUES,
    COPY_SECTION_PICK_DIRECTION,
    COPY_SECTION_FINGERING_STYLE,
    COPY_SECTION_STRUM_SLIDERS,
    COPY_SECTION_SELECTION_SUMMARY,
    COPY_TECH_HAMMER_ON,
    COPY_TECH_PULL_OFF,
    COPY_TECH_SLIDE,
    COPY_TECH_BEND,
    COPY_TECH_VIBRATO,
    COPY_TECH_PALM_MUTE,
    COPY_TECH_HARMONIC,
    COPY_TECH_TAP,
    COPY_TECH_LET_RING,
    COPY_PICK_DOWNSTROKE,
    COPY_PICK_UPSTROKE,
    COPY_PICK_ALTERNATE,
    COPY_PICK_FINGERSTYLE,
    COPY_STYLE_BALANCED,
    COPY_STYLE_OPEN_POSITION,
    COPY_STYLE_HIGH_FRET_LEAD,
    COPY_STYLE_SHRED_ECONOMY,
    COPY_STYLE_BASS_GROOVE,
    COPY_SLIDER_STRUM_SPREAD,
    COPY_SLIDER_ACCEL_CURVE,
    COPY_SLIDER_TIMING_JITTER,
    COPY_SLIDER_PALM_MUTE,
    COPY_SLIDER_SYMPATHETIC,
    COPY_SLIDER_BEND_SEMITONES,
    COPY_STATUS_READY,
    COPY_STATUS_OPTIMIZED,
    COPY_STATUS_EXPORTED,
    COPY_STATUS_IMPORTED,
    COPY_ZOOM_PREFIX,
    COPY_MEASURE_PREFIX,
    COPY_MEASURE_SUFFIX,
    COPY_SELECTED_PREFIX,
    COPY_SELECTED_UNIT,
    COPY_STRING_UNIT,
    COPY_FRET_UNIT,
    COPY_SEMITONE_UNIT,
    COPY_MS_UNIT,
    COPY_BPM_PREFIX,
    COPY_PALM_MUTE_BADGE,
    COPY_BEND_FULL,
    COPY_BEND_HALF,
    COPY_EMPTY_SELECTION,
];

#[must_use]
pub fn format_ms(value: f32) -> String {
    let clamped = if value.is_finite() {
        value.clamp(0.0, 250.0)
    } else {
        0.0
    };
    format!("{clamped:.1} {COPY_MS_UNIT}")
}

#[must_use]
pub fn format_percent_ratio(ratio: f32) -> String {
    let pct = if ratio.is_finite() {
        (ratio.clamp(0.0, 1.0) * 100.0).round() as u32
    } else {
        0
    };
    format!("{pct}%")
}

#[must_use]
pub fn format_curve_factor(value: f32) -> String {
    let clamped = if value.is_finite() {
        value.clamp(0.3, 3.0)
    } else {
        1.0
    };
    format!("{clamped:.2}x")
}

#[must_use]
pub fn format_semitones(value: f32) -> String {
    let clamped = if value.is_finite() {
        value.clamp(0.0, 3.0)
    } else {
        0.0
    };
    format!("+{clamped:.1} {COPY_SEMITONE_UNIT}")
}

#[must_use]
pub fn format_tuning_badge(string_count: u8, capo_fret: u8, bpm: u16) -> String {
    let tuning_label = match string_count {
        4 => COPY_SUBTITLE_TUNING_BASS,
        7 => COPY_SUBTITLE_TUNING_SEVEN,
        8 => COPY_SUBTITLE_TUNING_EIGHT,
        _ => COPY_SUBTITLE_TUNING_SIX,
    };
    let capo_label = if capo_fret == 0 {
        COPY_CAPO_NONE.to_string()
    } else {
        format!("{COPY_CAPO_PREFIX}{capo_fret}{COPY_CAPO_SUFFIX}")
    };
    format!("{tuning_label} · {capo_label} · {COPY_BPM_PREFIX} {bpm}")
}

#[must_use]
pub fn format_zoom_badge(zoom: f32) -> String {
    let pct = if zoom.is_finite() {
        (zoom.clamp(0.5, 2.5) * 100.0).round() as u32
    } else {
        100
    };
    format!("{COPY_ZOOM_PREFIX} {pct}%")
}

#[must_use]
pub fn format_selection_summary(
    selected_count: usize,
    primary_string: Option<u8>,
    primary_fret: Option<u8>,
    active_tech_count: usize,
) -> String {
    if selected_count == 0 {
        return COPY_EMPTY_SELECTION.to_string();
    }
    match (primary_string, primary_fret) {
        (Some(s), Some(f)) => {
            let display_s = u16::from(s) + 1;
            format!(
                "{COPY_SELECTED_PREFIX} {selected_count} {COPY_SELECTED_UNIT} · 第{display_s}{COPY_STRING_UNIT} {f}{COPY_FRET_UNIT} · 技法 {active_tech_count} 项"
            )
        }
        _ => format!(
            "{COPY_SELECTED_PREFIX} {selected_count} {COPY_SELECTED_UNIT} · 技法 {active_tech_count} 项"
        ),
    }
}
