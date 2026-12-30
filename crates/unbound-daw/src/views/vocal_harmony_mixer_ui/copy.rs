pub const COPY_PANEL_TITLE: &str = "人声和声调音台";
pub const COPY_PANEL_SUBTITLE: &str =
    "八声部人声和声推子、驱动规则预设、人性化自然度与实时和声键盘指示";
pub const COPY_FOOTER_HINT: &str =
    "点击顶部切换和声模式与预设，拖动声部参数塑形共振峰，点击底部琴键试听主唱参考音";

pub const COPY_SECTION_RULE_BAR: &str = "和声规则与快捷预设";
pub const COPY_SECTION_VOICE_MIXER: &str = "八声部和声调音台";
pub const COPY_SECTION_HUMANIZE_BAR: &str = "人性化与自然度控制";
pub const COPY_SECTION_KEYBOARD_BAR: &str = "实时和声键盘指示";

pub const COPY_LABEL_DRIVE_MODE: &str = "驱动模式";
pub const COPY_LABEL_ROOT_NOTE: &str = "根音";
pub const COPY_LABEL_SCALE_MODE: &str = "调式";
pub const COPY_LABEL_PRESETS: &str = "快捷预设";
pub const COPY_LABEL_LEAD_DRY: &str = "主唱直通";
pub const COPY_LABEL_DRY_WET: &str = "干湿比";

pub const COPY_MODE_FIXED_INTERVAL: &str = "固定音程";
pub const COPY_MODE_SCALE_LOCK: &str = "调式锁轨";
pub const COPY_MODE_MIDI_CHORD: &str = "MIDI 和弦跟随";
pub const COPY_MODE_AUTO_SATB: &str = "SATB 智能求解";

pub const COPY_SCALE_MAJOR: &str = "自然大调";
pub const COPY_SCALE_NATURAL_MINOR: &str = "自然小调";
pub const COPY_SCALE_HARMONIC_MINOR: &str = "和声小调";
pub const COPY_SCALE_DORIAN: &str = "多利亚";
pub const COPY_SCALE_PENTATONIC_MAJOR: &str = "大调五声";
pub const COPY_SCALE_CHROMATIC: &str = "半音阶";

pub const COPY_PRESET_SATB: &str = "四部圣咏 SATB";
pub const COPY_PRESET_POP_DOUBLE: &str = "流行双轨加厚";
pub const COPY_PRESET_WIDE_CHOIR: &str = "八声部宽幅合唱";
pub const COPY_PRESET_FORMANT_SWAP: &str = "男女共振峰互换";

pub const COPY_VOICE_BTN_ENABLE: &str = "启";
pub const COPY_VOICE_BTN_MUTE: &str = "静";
pub const COPY_VOICE_BTN_SOLO: &str = "独";
pub const COPY_VOICE_PARAM_INTERVAL: &str = "音程";
pub const COPY_VOICE_PARAM_FORMANT: &str = "共振峰";
pub const COPY_VOICE_PARAM_THROAT: &str = "咽喉";
pub const COPY_VOICE_PARAM_DELAY: &str = "微延迟";
pub const COPY_VOICE_PARAM_PAN: &str = "声像";
pub const COPY_VOICE_PARAM_GAIN: &str = "增益";

pub const COPY_HUMANIZE_PITCH_SPREAD: &str = "微音分散布";
pub const COPY_HUMANIZE_TIMING_SPREAD: &str = "微时序散布";
pub const COPY_HUMANIZE_FORMANT_DRIFT: &str = "共振峰微漂移";
pub const COPY_HUMANIZE_SIBILANCE_SENS: &str = "齿音旁通灵敏度";
pub const COPY_HUMANIZE_BREATH_GUARD: &str = "呼吸保护";
pub const COPY_HUMANIZE_BYPASS_LIVE: &str = "齿音旁通活跃";

pub const COPY_KEYBOARD_LEAD_LEGEND: &str = "主唱参考音";
pub const COPY_KEYBOARD_HARMONY_LEGEND: &str = "实时和声";
pub const COPY_KEYBOARD_NONE_ACTIVE: &str = "当前无发声和声";

pub const COPY_STATE_ON: &str = "开启";
pub const COPY_STATE_OFF: &str = "关闭";
pub const COPY_BADGE_READY: &str = "零分配就绪";

pub const COPY_ACC_PANEL_ROOT: &str = "人声和声调音台主面板";
pub const COPY_ACC_MAIN_CANVAS: &str = "八声部人声和声调音台、规则控制与实时键盘画布";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_FOOTER_HINT,
    COPY_SECTION_RULE_BAR,
    COPY_SECTION_VOICE_MIXER,
    COPY_SECTION_HUMANIZE_BAR,
    COPY_SECTION_KEYBOARD_BAR,
    COPY_LABEL_DRIVE_MODE,
    COPY_LABEL_ROOT_NOTE,
    COPY_LABEL_SCALE_MODE,
    COPY_LABEL_PRESETS,
    COPY_LABEL_LEAD_DRY,
    COPY_LABEL_DRY_WET,
    COPY_MODE_FIXED_INTERVAL,
    COPY_MODE_SCALE_LOCK,
    COPY_MODE_MIDI_CHORD,
    COPY_MODE_AUTO_SATB,
    COPY_SCALE_MAJOR,
    COPY_SCALE_NATURAL_MINOR,
    COPY_SCALE_HARMONIC_MINOR,
    COPY_SCALE_DORIAN,
    COPY_SCALE_PENTATONIC_MAJOR,
    COPY_SCALE_CHROMATIC,
    COPY_PRESET_SATB,
    COPY_PRESET_POP_DOUBLE,
    COPY_PRESET_WIDE_CHOIR,
    COPY_PRESET_FORMANT_SWAP,
    COPY_VOICE_BTN_ENABLE,
    COPY_VOICE_BTN_MUTE,
    COPY_VOICE_BTN_SOLO,
    COPY_VOICE_PARAM_INTERVAL,
    COPY_VOICE_PARAM_FORMANT,
    COPY_VOICE_PARAM_THROAT,
    COPY_VOICE_PARAM_DELAY,
    COPY_VOICE_PARAM_PAN,
    COPY_VOICE_PARAM_GAIN,
    COPY_HUMANIZE_PITCH_SPREAD,
    COPY_HUMANIZE_TIMING_SPREAD,
    COPY_HUMANIZE_FORMANT_DRIFT,
    COPY_HUMANIZE_SIBILANCE_SENS,
    COPY_HUMANIZE_BREATH_GUARD,
    COPY_HUMANIZE_BYPASS_LIVE,
    COPY_KEYBOARD_LEAD_LEGEND,
    COPY_KEYBOARD_HARMONY_LEGEND,
    COPY_KEYBOARD_NONE_ACTIVE,
    COPY_STATE_ON,
    COPY_STATE_OFF,
    COPY_BADGE_READY,
    COPY_ACC_PANEL_ROOT,
    COPY_ACC_MAIN_CANVAS,
];

const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

#[must_use]
pub const fn root_pitch_class_name(root_pc: u8) -> &'static str {
    NOTE_NAMES[(root_pc % 12) as usize]
}

#[must_use]
pub fn format_midi_note_name(midi: u8) -> String {
    let clamped = midi.min(127);
    let note = NOTE_NAMES[usize::from(clamped % 12)];
    let octave = i32::from(clamped / 12) - 1;
    format!("{note}{octave}")
}

#[must_use]
pub fn format_interval_semitones(semitones: i8) -> String {
    let clamped = semitones.clamp(-24, 24);
    if clamped > 0 {
        format!("+{clamped} 半音")
    } else if clamped < 0 {
        format!("{clamped} 半音")
    } else {
        "同度 0".to_owned()
    }
}

#[must_use]
pub fn format_formant_semitones(formant_cents: i16) -> String {
    let semi = f32::from(formant_cents.clamp(-1200, 1200)) / 100.0;
    if semi > 0.05 {
        format!("+{semi:.1}")
    } else if semi < -0.05 {
        format!("{semi:.1}")
    } else {
        "0.0".to_owned()
    }
}

#[must_use]
pub fn format_throat_ratio(throat_q12: u16) -> String {
    let ratio = f32::from(throat_q12.clamp(2048, 8192)) / 4096.0;
    format!("{ratio:.2}x")
}

#[must_use]
pub fn format_micro_delay_ms(delay_q4: u16) -> String {
    let ms = f32::from(delay_q4.clamp(0, 640)) / 16.0;
    format!("{ms:.1} 毫秒")
}

#[must_use]
pub fn format_pan_label(pan_q12: i16) -> String {
    let clamped = pan_q12.clamp(-4096, 4096);
    let pct = ((i32::from(clamped) * 100) / 4096).clamp(-100, 100);
    if pct.abs() < 3 {
        "居中".to_owned()
    } else if pct < 0 {
        format!("左{}", pct.abs())
    } else {
        format!("右{pct}")
    }
}

#[must_use]
pub fn format_gain_db(gain_dbfs_q8: i16) -> String {
    let db = f32::from(gain_dbfs_q8.clamp(-15360, 3072)) / 256.0;
    if db <= -59.5 {
        "-∞ dB".to_owned()
    } else if db > 0.05 {
        format!("+{db:.1} dB")
    } else {
        format!("{db:.1} dB")
    }
}

#[must_use]
pub fn format_percent_q8(val_q8: u8) -> String {
    let pct = (u32::from(val_q8) * 100 + 127) / 255;
    format!("{pct}%")
}

#[must_use]
pub fn format_dry_wet_percent(dry_wet_q12: u16) -> String {
    let clamped = u32::from(dry_wet_q12.min(4096));
    let pct = (clamped * 100 + 2048) / 4096;
    format!("{pct}%")
}
