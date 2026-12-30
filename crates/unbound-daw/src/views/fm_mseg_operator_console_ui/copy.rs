use crate::views::fm_mseg_operator_console_ui::state::{
    ConsoleLoopMode, ConsoleModMode, ConsoleOversample, FM_CONSOLE_PRESET_COUNT,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const COPY_ACC_ROOT: &str = "多段包络与算子控制台根容器";
pub const COPY_ACC_CANVAS: &str = "多段包络与算子控制台画布";

pub const COPY_VIEW_TITLE: &str = "多段包络与算子控制台";
pub const COPY_VIEW_SUBTITLE: &str = "八通道包络编辑 · 算子参数精调 · 三十二组出厂音色预设";

pub const COPY_SECTION_MSEG: &str = "多段包络编辑";
pub const COPY_SECTION_OPERATOR: &str = "算子精调栏";
pub const COPY_SECTION_PRESET: &str = "出厂音色预设";

pub const COPY_LOOP_ONE_SHOT: &str = "单次触发";
pub const COPY_LOOP_SUSTAIN: &str = "延音循环";
pub const COPY_LOOP_FREE: &str = "自由循环";

pub const COPY_TEMPO_SYNC_ON: &str = "节拍同步：开";
pub const COPY_TEMPO_SYNC_OFF: &str = "节拍同步：关";

pub const COPY_BTN_ADD_POINT: &str = "新增节点";
pub const COPY_BTN_REMOVE_POINT: &str = "删除节点";
pub const COPY_BTN_PREV_PRESET: &str = "上一组";
pub const COPY_BTN_NEXT_PRESET: &str = "下一组";

pub const COPY_MOD_PHASE: &str = "相位调制";
pub const COPY_MOD_THRU_ZERO: &str = "通零调频";
pub const COPY_MOD_RING: &str = "环形调制";

pub const COPY_FREQ_RATIO: &str = "倍频比";
pub const COPY_FREQ_FIXED: &str = "固定频率";

pub const COPY_LABEL_WAVEFORM: &str = "算子波形";
pub const COPY_LABEL_MOD_MODE: &str = "调制模式";
pub const COPY_LABEL_FREQ_MODE: &str = "频率模式";
pub const COPY_LABEL_DETUNE: &str = "失谐音分";
pub const COPY_LABEL_FEEDBACK: &str = "自反馈";
pub const COPY_LABEL_DAMPING: &str = "反馈阻尼";
pub const COPY_LABEL_VELOCITY: &str = "力度灵敏度";
pub const COPY_LABEL_KEY_TRACK: &str = "键位跟踪";
pub const COPY_LABEL_WAVE_PREVIEW: &str = "波形实时预览";
pub const COPY_LABEL_MORPH: &str = "音色变形";
pub const COPY_LABEL_OVERSAMPLE: &str = "过采样";
pub const COPY_LABEL_LOOP_ZONE: &str = "循环区间";
pub const COPY_LABEL_RELEASE_MARK: &str = "释放点";
pub const COPY_LABEL_DEPTH: &str = "包络深度";

pub const COPY_AXIS_LEVEL_HIGH: &str = "100%";
pub const COPY_AXIS_LEVEL_MID: &str = "50%";
pub const COPY_AXIS_LEVEL_LOW: &str = "0%";

pub const COPY_OP_ENABLED: &str = "已启用";
pub const COPY_OP_BYPASSED: &str = "已旁通";

pub const COPY_CHANNEL_LABELS: [&str; 8] = [
    "通道 1", "通道 2", "通道 3", "通道 4", "通道 5", "通道 6", "通道 7", "通道 8",
];

pub const COPY_WAVEFORM_NAMES: [&str; 8] = [
    "正弦波",
    "锯齿波",
    "方波",
    "三角波",
    "半整流正弦",
    "绝对值正弦",
    "偶次谐波",
    "奇次脉冲",
];

pub const COPY_PRESET_CATEGORIES: [&str; 8] = [
    "电钢琴",
    "金属钟声",
    "深沉贝斯",
    "人声共振",
    "水晶铺底",
    "酸性主音",
    "打击瞬态",
    "电影铜管",
];

pub const COPY_FACTORY_PRESETS: [&str; FM_CONSOLE_PRESET_COUNT] = [
    "经典暖绒电钢",
    "晶莹数码电钢",
    "琥珀电颤琴",
    "爵士柔音键",
    "通零青铜编钟",
    "冰晶管钟共鸣",
    "深渊钟摆泛音",
    "琉璃风铃碎光",
    "地核次低频贝斯",
    "弹性滤波贝斯",
    "锯齿脉冲低音",
    "拉弦合成贝斯",
    "丝绒女声共振",
    "教堂圣咏合唱",
    "玻璃气声人声",
    "暖管元音扫频",
    "极光流云铺底",
    "星尘慢攻长音",
    "深海谐波氛围",
    "晨雾丝绸弦垫",
    "锐利共鸣主音",
    "方波滑音主旋律",
    "双算子金属主音",
    "通零穿梭铅音",
    "木质马林巴击键",
    "钢鼓瞬态敲击",
    "电子拨弦短音",
    "机械齿轮微响",
    "史诗齐奏圆号",
    "宏伟黄铜长鸣",
    "复古合成铜管",
    "影院低音号角",
];

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_SECTION_MSEG,
    COPY_SECTION_OPERATOR,
    COPY_SECTION_PRESET,
    COPY_LOOP_ONE_SHOT,
    COPY_LOOP_SUSTAIN,
    COPY_LOOP_FREE,
    COPY_TEMPO_SYNC_ON,
    COPY_TEMPO_SYNC_OFF,
    COPY_BTN_ADD_POINT,
    COPY_BTN_REMOVE_POINT,
    COPY_BTN_PREV_PRESET,
    COPY_BTN_NEXT_PRESET,
    COPY_MOD_PHASE,
    COPY_MOD_THRU_ZERO,
    COPY_MOD_RING,
    COPY_FREQ_RATIO,
    COPY_FREQ_FIXED,
    COPY_LABEL_WAVEFORM,
    COPY_LABEL_MOD_MODE,
    COPY_LABEL_FREQ_MODE,
    COPY_LABEL_DETUNE,
    COPY_LABEL_FEEDBACK,
    COPY_LABEL_DAMPING,
    COPY_LABEL_VELOCITY,
    COPY_LABEL_KEY_TRACK,
    COPY_LABEL_WAVE_PREVIEW,
    COPY_LABEL_MORPH,
    COPY_LABEL_OVERSAMPLE,
    COPY_LABEL_LOOP_ZONE,
    COPY_LABEL_RELEASE_MARK,
    COPY_LABEL_DEPTH,
    COPY_AXIS_LEVEL_HIGH,
    COPY_AXIS_LEVEL_MID,
    COPY_AXIS_LEVEL_LOW,
    COPY_OP_ENABLED,
    COPY_OP_BYPASSED,
];

#[must_use]
pub const fn theme_name_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => "深色主题",
        DawThemeId::Light => "浅色主题",
        DawThemeId::WarmAnalog => "暖模拟主题",
        DawThemeId::HighContrast => "高对比度主题",
    }
}

#[must_use]
pub const fn loop_mode_zh(mode: ConsoleLoopMode) -> &'static str {
    match mode {
        ConsoleLoopMode::OneShot => COPY_LOOP_ONE_SHOT,
        ConsoleLoopMode::SustainLoop => COPY_LOOP_SUSTAIN,
        ConsoleLoopMode::FreeLoop => COPY_LOOP_FREE,
    }
}

#[must_use]
pub const fn mod_mode_zh(mode: ConsoleModMode) -> &'static str {
    match mode {
        ConsoleModMode::PhaseMod => COPY_MOD_PHASE,
        ConsoleModMode::ThruZeroLinearFm => COPY_MOD_THRU_ZERO,
        ConsoleModMode::RingMod => COPY_MOD_RING,
    }
}

#[must_use]
pub const fn oversample_zh(factor: ConsoleOversample) -> &'static str {
    match factor {
        ConsoleOversample::X1 => "1×",
        ConsoleOversample::X2 => "2×",
        ConsoleOversample::X4 => "4×",
    }
}

#[must_use]
pub fn channel_label_zh(index: u8) -> &'static str {
    COPY_CHANNEL_LABELS[(index as usize) % COPY_CHANNEL_LABELS.len()]
}

#[must_use]
pub fn waveform_name_zh(index: u8) -> &'static str {
    COPY_WAVEFORM_NAMES[(index as usize) % COPY_WAVEFORM_NAMES.len()]
}

#[must_use]
pub fn preset_category_zh(index: u8) -> &'static str {
    COPY_PRESET_CATEGORIES[(index as usize) % COPY_PRESET_CATEGORIES.len()]
}

#[must_use]
pub fn preset_name_zh(index: u8) -> &'static str {
    COPY_FACTORY_PRESETS[(index as usize) % COPY_FACTORY_PRESETS.len()]
}

#[must_use]
pub fn format_operator_badge_zh(index: u8, enabled: bool) -> String {
    let status = if enabled {
        COPY_OP_ENABLED
    } else {
        COPY_OP_BYPASSED
    };
    format!("算子 {} · {}", (index % 8) + 1, status)
}

#[must_use]
pub fn format_waveform_btn_zh(waveform_index: u8) -> String {
    format!("波形：{}", waveform_name_zh(waveform_index))
}

#[must_use]
pub fn format_ratio_zh(ratio: f32) -> String {
    format!("{:.2} 倍", ratio)
}

#[must_use]
pub fn format_fixed_hz_zh(hz: f32) -> String {
    format!("{:.1} 赫兹", hz)
}

#[must_use]
pub fn format_detune_zh(cents: f32) -> String {
    if cents >= 0.0 {
        format!("+{:.1} 音分", cents)
    } else {
        format!("{:.1} 音分", cents)
    }
}

#[must_use]
pub fn format_feedback_zh(feedback: f32) -> String {
    if feedback >= 0.0 {
        format!("+{:.2}", feedback)
    } else {
        format!("{:.2}", feedback)
    }
}

#[must_use]
pub fn format_percent_zh(norm: f32) -> String {
    let pct = (norm.clamp(0.0, 1.0) * 100.0).round() as i32;
    format!("{pct}%")
}

#[must_use]
pub fn format_preset_readout_zh(category_index: u8, preset_index: u8) -> String {
    let idx = (preset_index as usize) % FM_CONSOLE_PRESET_COUNT;
    format!(
        "{:02}/32 · {} · {}",
        idx + 1,
        preset_category_zh(category_index),
        preset_name_zh(preset_index)
    )
}

#[must_use]
pub fn format_time_sec_zh(sec: f32) -> String {
    format!("{:.2} 秒", sec.max(0.0))
}

#[must_use]
pub fn format_point_summary_zh(
    point_index: Option<u8>,
    point_count: u8,
    time_sec: f32,
    level: f32,
    tension: f32,
) -> String {
    match point_index {
        Some(idx) => format!(
            "节点 {}/{} · 时间 {:.2}秒 · 电平 {}% · 张力 {:+.2}",
            idx + 1,
            point_count,
            time_sec,
            (level.clamp(0.0, 1.0) * 100.0).round() as i32,
            tension
        ),
        None => format!("总计 {} 个包络节点 · 点击节点即可精调", point_count),
    }
}

#[must_use]
pub fn format_header_summary_zh(
    channel_idx: u8,
    preset_idx: u8,
    oversample: ConsoleOversample,
) -> String {
    format!(
        "{} · {} · 过采样 {}",
        channel_label_zh(channel_idx),
        preset_name_zh(preset_idx),
        oversample_zh(oversample)
    )
}
