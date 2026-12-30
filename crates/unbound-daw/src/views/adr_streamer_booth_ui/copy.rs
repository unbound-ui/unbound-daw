pub const COPY_PANEL_TITLE: &str = "棚内对白补录倒计时提词器";
pub const COPY_PANEL_SUBTITLE: &str = "扫掠倒计时 · 三连提示灯 · 台词提词 · 精选镜次评分";
pub const COPY_SECTION_STREAMER: &str = "倒计时扫掠条";
pub const COPY_SECTION_BEEPS: &str = "三连提示灯";
pub const COPY_SECTION_TELEPROMPTER: &str = "棚内台词提词器";
pub const COPY_SECTION_TAKE_RATING: &str = "镜次评分与口型校验";

pub const COPY_LABEL_CUE_CODE: &str = "提示编号";
pub const COPY_LABEL_CHARACTER: &str = "角色";
pub const COPY_LABEL_TIMECODE: &str = "当前时间码";
pub const COPY_LABEL_TAKE_NUM: &str = "当前镜次";
pub const COPY_LABEL_LIP_SYNC: &str = "口型偏移";
pub const COPY_LABEL_PROGRESS: &str = "扫掠进度";
pub const COPY_LABEL_RATING: &str = "镜次星级";

pub const COPY_STATUS_ARMED: &str = "录音待命";
pub const COPY_STATUS_DISARMED: &str = "安全监听";
pub const COPY_STATUS_CIRCLE_ON: &str = "已标精选";
pub const COPY_STATUS_CIRCLE_OFF: &str = "普通镜次";
pub const COPY_STATUS_BEEP_IDLE: &str = "等待提示";
pub const COPY_STATUS_BEEP_ONE: &str = "第一声";
pub const COPY_STATUS_BEEP_TWO: &str = "第二声";
pub const COPY_STATUS_BEEP_THREE: &str = "第三声入画";

pub const COPY_LIP_SYNC_OK: &str = "口型精准";
pub const COPY_LIP_SYNC_WARN: &str = "轻微偏差";
pub const COPY_LIP_SYNC_BAD: &str = "需重新对齐";

pub const COPY_BTN_ARM_ON: &str = "解除待命";
pub const COPY_BTN_ARM_OFF: &str = "录音待命";
pub const COPY_BTN_CIRCLE_ON: &str = "取消精选";
pub const COPY_BTN_CIRCLE_OFF: &str = "标为精选";
pub const COPY_BTN_PREV_CUE: &str = "上一提示";
pub const COPY_BTN_NEXT_CUE: &str = "下一提示";
pub const COPY_BTN_TEST_BEEP: &str = "试听三连音";

pub const COPY_THEME_OBSIDIAN: &str = "暗夜棚内";
pub const COPY_THEME_DAYLIGHT: &str = "日光审片";
pub const COPY_THEME_WARM_TAPE: &str = "暖调磁带";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比度";

pub const COPY_EMPTY_DIALOGUE: &str = "暂无台词内容，请选择提示条目后开始录制";
pub const COPY_FOOTER_HINT: &str = "请盯紧扫掠条末端与三连灯，第三声结束后立即入画读词";

pub const COPY_BEEP_LABEL_1: &str = "预备一";
pub const COPY_BEEP_LABEL_2: &str = "预备二";
pub const COPY_BEEP_LABEL_3: &str = "入画三";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_SECTION_STREAMER,
    COPY_SECTION_BEEPS,
    COPY_SECTION_TELEPROMPTER,
    COPY_SECTION_TAKE_RATING,
    COPY_LABEL_CUE_CODE,
    COPY_LABEL_CHARACTER,
    COPY_LABEL_TIMECODE,
    COPY_LABEL_TAKE_NUM,
    COPY_LABEL_LIP_SYNC,
    COPY_LABEL_PROGRESS,
    COPY_LABEL_RATING,
    COPY_STATUS_ARMED,
    COPY_STATUS_DISARMED,
    COPY_STATUS_CIRCLE_ON,
    COPY_STATUS_CIRCLE_OFF,
    COPY_STATUS_BEEP_IDLE,
    COPY_STATUS_BEEP_ONE,
    COPY_STATUS_BEEP_TWO,
    COPY_STATUS_BEEP_THREE,
    COPY_LIP_SYNC_OK,
    COPY_LIP_SYNC_WARN,
    COPY_LIP_SYNC_BAD,
    COPY_BTN_ARM_ON,
    COPY_BTN_ARM_OFF,
    COPY_BTN_CIRCLE_ON,
    COPY_BTN_CIRCLE_OFF,
    COPY_BTN_PREV_CUE,
    COPY_BTN_NEXT_CUE,
    COPY_BTN_TEST_BEEP,
    COPY_THEME_OBSIDIAN,
    COPY_THEME_DAYLIGHT,
    COPY_THEME_WARM_TAPE,
    COPY_THEME_HIGH_CONTRAST,
    COPY_EMPTY_DIALOGUE,
    COPY_FOOTER_HINT,
    COPY_BEEP_LABEL_1,
    COPY_BEEP_LABEL_2,
    COPY_BEEP_LABEL_3,
];

#[must_use]
pub const fn beep_status_label_zh(active_beep_index: u8) -> &'static str {
    match active_beep_index {
        1 => COPY_STATUS_BEEP_ONE,
        2 => COPY_STATUS_BEEP_TWO,
        3 => COPY_STATUS_BEEP_THREE,
        _ => COPY_STATUS_BEEP_IDLE,
    }
}

#[must_use]
pub const fn beep_lamp_label_zh(index: u8) -> &'static str {
    match index {
        1 => COPY_BEEP_LABEL_1,
        2 => COPY_BEEP_LABEL_2,
        _ => COPY_BEEP_LABEL_3,
    }
}

#[must_use]
pub fn lip_sync_status_label_zh(offset_ms: f32) -> &'static str {
    let abs_ms = if offset_ms.is_finite() {
        offset_ms.abs()
    } else {
        f32::INFINITY
    };
    if abs_ms <= 20.0 {
        COPY_LIP_SYNC_OK
    } else if abs_ms <= 45.0 {
        COPY_LIP_SYNC_WARN
    } else {
        COPY_LIP_SYNC_BAD
    }
}

#[must_use]
pub fn format_lip_sync_offset_zh(offset_ms: f32) -> String {
    let val = if offset_ms.is_finite() {
        offset_ms
    } else {
        0.0
    };
    if val >= 0.0 {
        format!("+{val:.1} 毫秒")
    } else {
        format!("{val:.1} 毫秒")
    }
}

#[must_use]
pub fn format_progress_percent_zh(progress_0_to_1: f32) -> String {
    let clamped = if progress_0_to_1.is_finite() {
        progress_0_to_1.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pct = (clamped * 100.0).round() as u32;
    format!("{pct}%")
}

#[must_use]
pub fn format_take_label_zh(take_number: u16) -> String {
    format!("第 {take_number} 镜")
}

#[must_use]
pub fn format_rating_label_zh(rating: u8) -> String {
    let clamped = rating.min(5);
    format!("{clamped} / 5 星")
}
