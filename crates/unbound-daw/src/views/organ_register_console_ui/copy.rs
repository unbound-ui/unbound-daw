use crate::views::studio_theme::ssot::DawThemeId;

pub const COPY_CONSOLE_TITLE: &str = "电声音轮风琴控制台";
pub const COPY_PREV_PRESET: &str = "上一套";
pub const COPY_NEXT_PRESET: &str = "下一套";
pub const COPY_SLOT_A: &str = "A";
pub const COPY_SLOT_B: &str = "B";
pub const COPY_COPY_SLOT: &str = "复制";
pub const COPY_MODEL_LABEL: &str = "音轮型号";
pub const COPY_MANUAL_LABEL: &str = "键盘区";
pub const COPY_ROTARY_TITLE: &str = "半月旋转变速器";
pub const COPY_PERCUSSION_TITLE: &str = "谐波打击音";
pub const COPY_SCANNER_TITLE: &str = "扫描器颤音与合唱";
pub const COPY_SCANNER_UPPER: &str = "上键扫描";
pub const COPY_SCANNER_LOWER: &str = "下键扫描";
pub const COPY_KNOB_CONSOLE_TITLE: &str = "精密模拟参数旋钮";
pub const COPY_ACC_ROOT: &str = "电声音轮风琴与旋转音箱控制台";
pub const COPY_ACC_CANVAS: &str =
    "音轮预设栏、半月旋转变速开关、谐波打击音、扫描器与六枚精密矢量旋钮画布";

pub const COPY_PRESET_CATEGORIES: [&str; 6] = [
    "爵士灵魂",
    "摇滚过载",
    "福音教堂",
    "雷鬼放克",
    "复古迷幻",
    "现代铺底",
];

pub const COPY_PRESET_NAMES: [&str; 24] = [
    "经典三音栓爵士",
    "圆润夜间俱乐部",
    "三连音清脆打击",
    "蓝调温暖合唱",
    "电子管咆哮全开",
    "硬摇滚撕裂号角",
    "迷幻强力风琴",
    "重型失真独奏",
    "宏伟全音栓圣咏",
    "温暖礼堂慢转",
    "灵动高音赞美",
    "深沉低音管风琴",
    "牙买加反拍气泡",
    "放克干脆切分",
    "律动中频扫弦",
    "复古灵魂伴奏",
    "六十年代车库风琴",
    "高速颤音眩晕",
    "老旧漏音磁感",
    "暖色模拟独奏",
    "宽幅立体声云层",
    "极简正弦铺底",
    "静止制动纯净音",
    "深海低频共振垫",
];

pub const COPY_TONEWHEEL_MODELS: [&str; 4] = ["经典五八型", "清亮六五型", "柔和三型", "现代平均律"];

pub const COPY_MANUAL_NAMES: [&str; 3] = ["上键盘", "下键盘", "低音脚键盘"];

pub const COPY_ROTARY_SPEEDS: [&str; 3] = ["静止制动", "慢速合唱", "快速颤音"];

pub const COPY_ROTARY_SUBTITLES: [&str; 3] = ["停转锁定", "柔和宽广", "澎湃震荡"];

pub const COPY_SCANNER_MODES: [&str; 7] = [
    "关闭",
    "颤音一",
    "颤音二",
    "颤音三",
    "合唱一",
    "合唱二",
    "合唱三",
];

pub const COPY_KNOB_LABELS: [&str; 6] = [
    "电子管过载",
    "按键机械声",
    "音轮串扰度",
    "号角加速时长",
    "麦克风夹角",
    "箱体干湿比",
];

pub const UI_COPY_CATALOG: [&str; 16] = [
    COPY_CONSOLE_TITLE,
    COPY_PREV_PRESET,
    COPY_NEXT_PRESET,
    COPY_SLOT_A,
    COPY_SLOT_B,
    COPY_COPY_SLOT,
    COPY_MODEL_LABEL,
    COPY_MANUAL_LABEL,
    COPY_ROTARY_TITLE,
    COPY_PERCUSSION_TITLE,
    COPY_SCANNER_TITLE,
    COPY_SCANNER_UPPER,
    COPY_SCANNER_LOWER,
    COPY_KNOB_CONSOLE_TITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
];

#[must_use]
pub fn category_name_zh(index: u8) -> &'static str {
    COPY_PRESET_CATEGORIES[(index as usize) % COPY_PRESET_CATEGORIES.len()]
}

#[must_use]
pub fn preset_name_zh(preset_id: u16) -> &'static str {
    COPY_PRESET_NAMES[(preset_id as usize) % COPY_PRESET_NAMES.len()]
}

#[must_use]
pub fn format_preset_readout_zh(preset_id: u16, custom_name: &str) -> String {
    let idx = (preset_id as usize) % COPY_PRESET_NAMES.len();
    let name = if custom_name.trim().is_empty() {
        COPY_PRESET_NAMES[idx]
    } else {
        custom_name.trim()
    };
    format!("{:02}/24 · {name}", idx + 1)
}

#[must_use]
pub fn tonewheel_model_name_zh(index: u8) -> &'static str {
    COPY_TONEWHEEL_MODELS[(index as usize) % COPY_TONEWHEEL_MODELS.len()]
}

#[must_use]
pub fn manual_name_zh(index: u8) -> &'static str {
    COPY_MANUAL_NAMES[(index as usize) % COPY_MANUAL_NAMES.len()]
}

#[must_use]
pub fn rotary_speed_name_zh(index: u8) -> &'static str {
    COPY_ROTARY_SPEEDS[(index as usize) % COPY_ROTARY_SPEEDS.len()]
}

#[must_use]
pub fn rotary_speed_subtitle_zh(index: u8) -> &'static str {
    COPY_ROTARY_SUBTITLES[(index as usize) % COPY_ROTARY_SUBTITLES.len()]
}

#[must_use]
pub fn scanner_mode_name_zh(index: u8) -> &'static str {
    COPY_SCANNER_MODES[(index as usize) % COPY_SCANNER_MODES.len()]
}

#[must_use]
pub fn percussion_enabled_label_zh(enabled: bool) -> &'static str {
    if enabled {
        "打击音·开"
    } else {
        "打击音·关"
    }
}

#[must_use]
pub fn percussion_soft_label_zh(soft: bool) -> &'static str {
    if soft { "柔和电平" } else { "标准电平" }
}

#[must_use]
pub fn percussion_fast_label_zh(fast: bool) -> &'static str {
    if fast { "快衰减" } else { "慢衰减" }
}

#[must_use]
pub fn percussion_harmonic_label_zh(third: bool) -> &'static str {
    if third {
        "三次泛音"
    } else {
        "二次泛音"
    }
}

#[must_use]
pub fn theme_name_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => "暗夜",
        DawThemeId::Light => "浅色",
        DawThemeId::WarmAnalog => "暖模拟",
        DawThemeId::HighContrast => "高对比",
    }
}

#[must_use]
pub fn format_knob_value_zh(knob_index: u8, value: f32) -> String {
    let safe = if value.is_finite() { value } else { 0.0 };
    match knob_index {
        0 => format!("+{:.1} 分贝", safe.clamp(0.0, 24.0)),
        1 => format!("{:.0}%", (safe.clamp(0.0, 1.0) * 100.0)),
        2 => format!("{:.0}%", (safe.clamp(0.0, 1.0) * 100.0)),
        3 => format!("{:.1} 秒", safe.clamp(0.3, 4.0)),
        4 => format!("{:.0}°", safe.clamp(30.0, 180.0)),
        _ => format!("{:.0}%", (safe.clamp(0.0, 1.0) * 100.0)),
    }
}
