pub const COPY_ACC_ROOT: &str = "虚拟硬件控台画布工作台";
pub const COPY_ACC_CANVAS: &str =
    "八通道电动推子通道条、主总线推子、双行液晶字符屏、旋钮环形灯、七段时间码与走带控制区";
pub const COPY_VIEW_TITLE: &str = "虚拟硬件控台";
pub const COPY_VIEW_SUBTITLE: &str = "八通道电动推子 · 环形编码灯 · 双行液晶屏 · 双向软接管";
pub const COPY_LINK_ACTIVE: &str = "双向反馈在线";
pub const COPY_LINK_STANDBY: &str = "虚拟控台待命";

pub const COPY_LCD_HEADER_LABEL: &str = "双行字符屏";
pub const COPY_MASTER_SHORT_NAME: &str = "主总线";
pub const COPY_MASTER_TITLE: &str = "主控";

pub const COPY_LED_MUTE_SHORT: &str = "静";
pub const COPY_LED_SOLO_SHORT: &str = "独";
pub const COPY_LED_ARM_SHORT: &str = "录";
pub const COPY_LED_SELECT_SHORT: &str = "选";

pub const COPY_VPOT_SINGLE: &str = "单点";
pub const COPY_VPOT_BOOST_CUT: &str = "双向";
pub const COPY_VPOT_WRAP: &str = "环绕";
pub const COPY_VPOT_SPREAD: &str = "展宽";

pub const COPY_TAKEOVER_LOCKED: &str = "已同步";
pub const COPY_TAKEOVER_UP: &str = "上推接管";
pub const COPY_TAKEOVER_DOWN: &str = "下拉接管";
pub const COPY_TOUCH_ACTIVE: &str = "触摸中";

pub const COPY_TIMECODE_LABEL: &str = "时码";
pub const COPY_TIMECODE_MODE_BEATS: &str = "小节拍";
pub const COPY_TIMECODE_MODE_SMPTE: &str = "时分秒帧";

pub const COPY_TRANSPORT_REWIND: &str = "快退";
pub const COPY_TRANSPORT_FORWARD: &str = "快进";
pub const COPY_TRANSPORT_STOP: &str = "停止";
pub const COPY_TRANSPORT_PLAY: &str = "播放";
pub const COPY_TRANSPORT_RECORD: &str = "录音";
pub const COPY_TRANSPORT_LOOP: &str = "循环";

pub const COPY_BANK_PREV: &str = "上组八轨";
pub const COPY_BANK_NEXT: &str = "下组八轨";
pub const COPY_NUDGE_LEFT: &str = "左移一轨";
pub const COPY_NUDGE_RIGHT: &str = "右移一轨";

pub const COPY_DB_NEG_INF: &str = "-∞";
pub const COPY_DB_UNIT: &str = "分贝";

pub const COPY_STATUS_READY: &str =
    "控台就绪 · 拖动电动推子、点按环形旋钮、通道状态灯、翻组或走带键即可实时交互";
pub const COPY_STATUS_FADER_MOVED: &str = "已更新电动推子位置 · 液晶字符屏与软接管指引已同步刷新";
pub const COPY_STATUS_MASTER_MOVED: &str = "已更新主总线推子电平 · 主控读数已实时刷新";
pub const COPY_STATUS_VPOT_CHANGED: &str = "已旋转环形编码器 · 十一段指示灯环已同步更新";
pub const COPY_STATUS_LED_TOGGLED: &str = "已切换通道状态灯 · 静音、独奏、预录与选中指示已同步";
pub const COPY_STATUS_BANK_SHIFTED: &str = "已切换控台轨道分组 · 八通道液晶字符屏与推子已对齐刷新";
pub const COPY_STATUS_TRANSPORT_CHANGED: &str = "已触发走带控制指令 · 时码与走带指示灯已同步更新";

pub const COPY_DEFAULT_CHANNEL_NAMES: [&str; 8] = [
    "底鼓组",
    "军鼓轨",
    "低音线",
    "主奏琴",
    "弦乐铺",
    "电钢轨",
    "主唱轨",
    "混响返",
];

pub const COPY_EXTENDED_CHANNEL_NAMES: [&str; 16] = [
    "底鼓组",
    "军鼓轨",
    "低音线",
    "主奏琴",
    "弦乐铺",
    "电钢轨",
    "主唱轨",
    "混响返",
    "吊镲组",
    "打击乐",
    "原声琴",
    "合成垫",
    "和声左",
    "和声右",
    "延迟返",
    "编组总",
];

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_LINK_ACTIVE,
    COPY_LINK_STANDBY,
    COPY_LCD_HEADER_LABEL,
    COPY_MASTER_SHORT_NAME,
    COPY_MASTER_TITLE,
    COPY_LED_MUTE_SHORT,
    COPY_LED_SOLO_SHORT,
    COPY_LED_ARM_SHORT,
    COPY_LED_SELECT_SHORT,
    COPY_VPOT_SINGLE,
    COPY_VPOT_BOOST_CUT,
    COPY_VPOT_WRAP,
    COPY_VPOT_SPREAD,
    COPY_TAKEOVER_LOCKED,
    COPY_TAKEOVER_UP,
    COPY_TAKEOVER_DOWN,
    COPY_TOUCH_ACTIVE,
    COPY_TIMECODE_LABEL,
    COPY_TIMECODE_MODE_BEATS,
    COPY_TIMECODE_MODE_SMPTE,
    COPY_TRANSPORT_REWIND,
    COPY_TRANSPORT_FORWARD,
    COPY_TRANSPORT_STOP,
    COPY_TRANSPORT_PLAY,
    COPY_TRANSPORT_RECORD,
    COPY_TRANSPORT_LOOP,
    COPY_BANK_PREV,
    COPY_BANK_NEXT,
    COPY_NUDGE_LEFT,
    COPY_NUDGE_RIGHT,
    COPY_DB_UNIT,
    COPY_STATUS_READY,
    COPY_STATUS_FADER_MOVED,
    COPY_STATUS_MASTER_MOVED,
    COPY_STATUS_VPOT_CHANGED,
    COPY_STATUS_LED_TOGGLED,
    COPY_STATUS_BANK_SHIFTED,
    COPY_STATUS_TRANSPORT_CHANGED,
];

#[must_use]
pub fn format_bank_window_zh(bank_offset: usize, total_tracks: usize) -> String {
    let start = bank_offset.saturating_add(1);
    let end = bank_offset.saturating_add(8).min(total_tracks);
    format!("通道 {start:02}–{end:02} / {total_tracks:02}")
}

#[must_use]
pub fn format_fader_db_zh(norm: f32) -> String {
    let clamped = if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if clamped <= 0.005 {
        return COPY_DB_NEG_INF.to_string();
    }
    let db = if clamped >= 0.75 {
        (clamped - 0.75) * 40.0
    } else {
        (clamped / 0.75 - 1.0) * 60.0
    };
    if db >= 0.05 {
        format!("+{db:.1}")
    } else if db <= -0.05 {
        format!("{db:.1}")
    } else {
        "0.0".to_string()
    }
}

#[must_use]
pub fn format_fader_db_with_unit_zh(norm: f32) -> String {
    let raw = format_fader_db_zh(norm);
    format!("{raw} {COPY_DB_UNIT}")
}

#[must_use]
pub fn format_pan_value_zh(vpot_norm: f32) -> String {
    let clamped = if vpot_norm.is_finite() {
        vpot_norm.clamp(0.0, 1.0)
    } else {
        0.5
    };
    let signed = ((clamped - 0.5) * 100.0).round() as i32;
    if signed == 0 {
        "居中".to_string()
    } else if signed < 0 {
        format!("左{}", signed.unsigned_abs())
    } else {
        format!("右{signed}")
    }
}

#[must_use]
pub fn format_channel_index_zh(logical_index: usize) -> String {
    format!("{:02}", logical_index.saturating_add(1))
}

#[must_use]
pub fn format_lcd_channel_label_zh(logical_index: usize, name: &str) -> String {
    format!("{:02} {name}", logical_index.saturating_add(1))
}
