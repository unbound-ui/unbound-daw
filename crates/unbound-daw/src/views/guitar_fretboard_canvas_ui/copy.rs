use crate::views::guitar_fretboard_canvas_ui::state::{
    FretLabelMode, GuitarTuningPreset, Handedness,
};

pub const COPY_ACC_ROOT: &str = "交互式矢量指板工作区";
pub const COPY_ACC_CANVAS: &str = "二十四品吉他矢量指板画布";
pub const COPY_VIEW_TITLE: &str = "交互式二十四品矢量指板";
pub const COPY_HANDED_RIGHT: &str = "右手模式";
pub const COPY_HANDED_LEFT: &str = "左手镜像";
pub const COPY_LABEL_NOTE_NAME: &str = "音名";
pub const COPY_LABEL_SCALE_DEGREE: &str = "级数";
pub const COPY_LABEL_FINGER_NUMBER: &str = "指法";
pub const COPY_LABEL_FRET_NUMBER: &str = "品位";
pub const COPY_RANGE_FULL: &str = "全景零至二十四品";
pub const COPY_RANGE_LOW: &str = "低把位";
pub const COPY_RANGE_MID: &str = "中把位";
pub const COPY_RANGE_HIGH: &str = "高把位";
pub const COPY_CAPO_NONE: &str = "无变调夹";
pub const COPY_CAPO_DEC: &str = "降品";
pub const COPY_CAPO_INC: &str = "升品";
pub const COPY_LEGEND_ROOT: &str = "根音双圈";
pub const COPY_LEGEND_CHORD: &str = "和弦按弦";
pub const COPY_LEGEND_SCALE: &str = "音阶热力";
pub const COPY_LEGEND_AUDITION: &str = "点弦试奏";
pub const COPY_STATUS_READY: &str = "点击任意弦品即可试奏发声";
pub const COPY_TUNING_STANDARD_SIX: &str = "标准六弦";
pub const COPY_TUNING_DROP_D: &str = "降低音六弦";
pub const COPY_TUNING_DADGAD: &str = "凯尔特六弦";
pub const COPY_TUNING_OPEN_G: &str = "开放大三六弦";
pub const COPY_TUNING_OPEN_D: &str = "开放大调六弦";
pub const COPY_TUNING_HALF_STEP_DOWN: &str = "降半音六弦";
pub const COPY_TUNING_SEVEN_STANDARD: &str = "标准七弦";
pub const COPY_TUNING_SEVEN_DROP_A: &str = "降底音七弦";
pub const COPY_TUNING_EIGHT_STANDARD: &str = "标准八弦";
pub const COPY_TUNING_BASS_FOUR: &str = "四弦贝斯";
pub const COPY_TUNING_BASS_FIVE: &str = "五弦贝斯";
pub const COPY_TUNING_BASS_SIX: &str = "六弦贝斯";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_VIEW_TITLE,
    COPY_HANDED_RIGHT,
    COPY_HANDED_LEFT,
    COPY_LABEL_NOTE_NAME,
    COPY_LABEL_SCALE_DEGREE,
    COPY_LABEL_FINGER_NUMBER,
    COPY_LABEL_FRET_NUMBER,
    COPY_RANGE_FULL,
    COPY_RANGE_LOW,
    COPY_RANGE_MID,
    COPY_RANGE_HIGH,
    COPY_CAPO_NONE,
    COPY_CAPO_DEC,
    COPY_CAPO_INC,
    COPY_LEGEND_ROOT,
    COPY_LEGEND_CHORD,
    COPY_LEGEND_SCALE,
    COPY_LEGEND_AUDITION,
    COPY_STATUS_READY,
    COPY_TUNING_STANDARD_SIX,
    COPY_TUNING_DROP_D,
    COPY_TUNING_DADGAD,
    COPY_TUNING_OPEN_G,
    COPY_TUNING_OPEN_D,
    COPY_TUNING_HALF_STEP_DOWN,
    COPY_TUNING_SEVEN_STANDARD,
    COPY_TUNING_SEVEN_DROP_A,
    COPY_TUNING_EIGHT_STANDARD,
    COPY_TUNING_BASS_FOUR,
    COPY_TUNING_BASS_FIVE,
    COPY_TUNING_BASS_SIX,
];

#[must_use]
pub const fn tuning_preset_label(preset: GuitarTuningPreset) -> &'static str {
    match preset {
        GuitarTuningPreset::StandardSix => COPY_TUNING_STANDARD_SIX,
        GuitarTuningPreset::DropD => COPY_TUNING_DROP_D,
        GuitarTuningPreset::Dadgad => COPY_TUNING_DADGAD,
        GuitarTuningPreset::OpenG => COPY_TUNING_OPEN_G,
        GuitarTuningPreset::OpenD => COPY_TUNING_OPEN_D,
        GuitarTuningPreset::HalfStepDown => COPY_TUNING_HALF_STEP_DOWN,
        GuitarTuningPreset::SevenStringStandard => COPY_TUNING_SEVEN_STANDARD,
        GuitarTuningPreset::SevenStringDropA => COPY_TUNING_SEVEN_DROP_A,
        GuitarTuningPreset::EightStringStandard => COPY_TUNING_EIGHT_STANDARD,
        GuitarTuningPreset::BassFourStandard => COPY_TUNING_BASS_FOUR,
        GuitarTuningPreset::BassFiveStandard => COPY_TUNING_BASS_FIVE,
        GuitarTuningPreset::BassSixStandard => COPY_TUNING_BASS_SIX,
    }
}

#[must_use]
pub const fn handedness_label(handedness: Handedness) -> &'static str {
    match handedness {
        Handedness::RightHanded => COPY_HANDED_RIGHT,
        Handedness::LeftHanded => COPY_HANDED_LEFT,
    }
}

#[must_use]
pub const fn fret_label_mode_text(mode: FretLabelMode) -> &'static str {
    match mode {
        FretLabelMode::NoteName => COPY_LABEL_NOTE_NAME,
        FretLabelMode::ScaleDegree => COPY_LABEL_SCALE_DEGREE,
        FretLabelMode::FingerNumber => COPY_LABEL_FINGER_NUMBER,
        FretLabelMode::FretNumber => COPY_LABEL_FRET_NUMBER,
    }
}

#[must_use]
pub fn format_capo_badge(capo_fret: u8) -> String {
    if capo_fret == 0 {
        COPY_CAPO_NONE.to_string()
    } else {
        format!("变调夹第{capo_fret}品")
    }
}

#[must_use]
pub fn format_header_summary(
    tuning_name: &str,
    string_count: usize,
    start_fret: u8,
    end_fret: u8,
    capo_fret: u8,
) -> String {
    let capo = format_capo_badge(capo_fret);
    format!("{tuning_name} · {string_count}弦 · 第{start_fret}至{end_fret}品 · {capo}")
}

#[must_use]
pub fn format_audition_readout(string_index: u8, fret: u8, midi_pitch: u8) -> String {
    let string_num = usize::from(string_index) + 1;
    let note = pitch_name_with_octave(midi_pitch);
    if fret == 0 {
        format!("当前试奏：第{string_num}弦 空弦 · {note}")
    } else {
        format!("当前试奏：第{string_num}弦 第{fret}品 · {note}")
    }
}

#[must_use]
pub fn pitch_class_name(pitch_class: u8) -> &'static str {
    match pitch_class % 12 {
        0 => "C",
        1 => "C#",
        2 => "D",
        3 => "Eb",
        4 => "E",
        5 => "F",
        6 => "F#",
        7 => "G",
        8 => "Ab",
        9 => "A",
        10 => "Bb",
        _ => "B",
    }
}

#[must_use]
pub fn pitch_name_with_octave(midi_pitch: u8) -> String {
    let name = pitch_class_name(midi_pitch % 12);
    let octave = i32::from(midi_pitch / 12) - 1;
    format!("{name}{octave}")
}

#[must_use]
pub fn scale_degree_name(pitch_class: u8, root_pitch_class: u8) -> &'static str {
    let interval = (pitch_class + 12 - (root_pitch_class % 12)) % 12;
    match interval {
        0 => "1",
        1 => "b2",
        2 => "2",
        3 => "b3",
        4 => "3",
        5 => "4",
        6 => "b5",
        7 => "5",
        8 => "b6",
        9 => "6",
        10 => "b7",
        _ => "7",
    }
}
