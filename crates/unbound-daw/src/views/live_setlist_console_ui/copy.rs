pub const COPY_ROOT_ACCESSIBILITY: &str = "现场曲目表控制台";
pub const COPY_HEADER_TITLE: &str = "现场演出控制台";
pub const COPY_SHOW_LOCK_ACTIVE: &str = "演出锁定";
pub const COPY_SHOW_LOCK_UNLOCKED: &str = "编辑解锁";
pub const COPY_SHOW_LOCK_ACTION_LOCK: &str = "锁定演出";
pub const COPY_SHOW_LOCK_ACTION_UNLOCK: &str = "解锁编辑";
pub const COPY_LATENCY_LABEL: &str = "总延迟";
pub const COPY_LATENCY_UNIT_MS: &str = "毫秒";
pub const COPY_BPM_UNIT: &str = "拍每分";
pub const COPY_KEY_PREFIX: &str = "调性";
pub const COPY_METER_PREFIX: &str = "拍号";
pub const COPY_QUEUE_TITLE: &str = "演出曲目队列";
pub const COPY_QUEUE_EMPTY: &str = "当前筛选下暂无曲目";
pub const COPY_QUEUE_WINDOW_PREFIX: &str = "显示";
pub const COPY_FILTER_ALL: &str = "全部";
pub const COPY_FILTER_READY: &str = "已预载";
pub const COPY_FILTER_ARMED: &str = "待切换";
pub const COPY_PRELOAD_IDLE: &str = "待加载";
pub const COPY_PRELOAD_LOADING: &str = "预载中";
pub const COPY_PRELOAD_READY: &str = "已就绪";
pub const COPY_PRELOAD_DEGRADED: &str = "降级";
pub const COPY_BADGE_PLAYING: &str = "演出中";
pub const COPY_BADGE_ARMED: &str = "已布防";
pub const COPY_CUE_CURRENT_LABEL: &str = "当前段落";
pub const COPY_CUE_NEXT_LABEL: &str = "下一段落";
pub const COPY_CUE_NONE: &str = "暂无段落提示";
pub const COPY_CUE_COUNTDOWN_LABEL: &str = "倒计时";
pub const COPY_CUE_BAR_UNIT: &str = "小节";
pub const COPY_CUE_QUICK_TITLE: &str = "快捷段落跳转";
pub const COPY_CONTROL_ARM_NEXT: &str = "布防下一首";
pub const COPY_CONTROL_SWITCH_NOW: &str = "立即切换";
pub const COPY_CONTROL_CROSSFADE_PREFIX: &str = "交叉淡入淡出";
pub const COPY_CONTROL_MODE_PREFIX: &str = "切换方式";
pub const COPY_MODE_BAR_QUANTIZED: &str = "按小节对齐";
pub const COPY_MODE_IMMEDIATE: &str = "即时平滑";
pub const COPY_MODE_BEAT_QUANTIZED: &str = "按拍点对齐";
pub const COPY_STATUS_NO_ARMED: &str = "未选择待切换曲目";
pub const COPY_STATUS_ARMED_PREFIX: &str = "待切换";
pub const COPY_STATUS_LOCK_GUARD: &str = "演出锁定中，切换与跳转已受保护";

pub const COPY_SECTION_INTRO: &str = "前奏";
pub const COPY_SECTION_VERSE: &str = "主歌";
pub const COPY_SECTION_PRE_CHORUS: &str = "导歌";
pub const COPY_SECTION_CHORUS: &str = "副歌";
pub const COPY_SECTION_BRIDGE: &str = "桥段";
pub const COPY_SECTION_SOLO: &str = "独奏";
pub const COPY_SECTION_OUTRO: &str = "尾奏";

pub const COPY_HINT_READY_SWITCH: &str = "下一首已预载完成，可无缝切换";
pub const COPY_HINT_LOADING_WAIT: &str = "正在预载音频分轨，请稍候";
pub const COPY_HINT_DEGRADED_WARN: &str = "预载降级，建议核查备用通道";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ROOT_ACCESSIBILITY,
    COPY_HEADER_TITLE,
    COPY_SHOW_LOCK_ACTIVE,
    COPY_SHOW_LOCK_UNLOCKED,
    COPY_SHOW_LOCK_ACTION_LOCK,
    COPY_SHOW_LOCK_ACTION_UNLOCK,
    COPY_LATENCY_LABEL,
    COPY_LATENCY_UNIT_MS,
    COPY_BPM_UNIT,
    COPY_KEY_PREFIX,
    COPY_METER_PREFIX,
    COPY_QUEUE_TITLE,
    COPY_QUEUE_EMPTY,
    COPY_QUEUE_WINDOW_PREFIX,
    COPY_FILTER_ALL,
    COPY_FILTER_READY,
    COPY_FILTER_ARMED,
    COPY_PRELOAD_IDLE,
    COPY_PRELOAD_LOADING,
    COPY_PRELOAD_READY,
    COPY_PRELOAD_DEGRADED,
    COPY_BADGE_PLAYING,
    COPY_BADGE_ARMED,
    COPY_CUE_CURRENT_LABEL,
    COPY_CUE_NEXT_LABEL,
    COPY_CUE_NONE,
    COPY_CUE_COUNTDOWN_LABEL,
    COPY_CUE_BAR_UNIT,
    COPY_CUE_QUICK_TITLE,
    COPY_CONTROL_ARM_NEXT,
    COPY_CONTROL_SWITCH_NOW,
    COPY_CONTROL_CROSSFADE_PREFIX,
    COPY_CONTROL_MODE_PREFIX,
    COPY_MODE_BAR_QUANTIZED,
    COPY_MODE_IMMEDIATE,
    COPY_MODE_BEAT_QUANTIZED,
    COPY_STATUS_NO_ARMED,
    COPY_STATUS_ARMED_PREFIX,
    COPY_STATUS_LOCK_GUARD,
    COPY_SECTION_INTRO,
    COPY_SECTION_VERSE,
    COPY_SECTION_PRE_CHORUS,
    COPY_SECTION_CHORUS,
    COPY_SECTION_BRIDGE,
    COPY_SECTION_SOLO,
    COPY_SECTION_OUTRO,
    COPY_HINT_READY_SWITCH,
    COPY_HINT_LOADING_WAIT,
    COPY_HINT_DEGRADED_WARN,
];

#[must_use]
pub fn format_latency_ms(latency_ms: f32) -> String {
    format!("{COPY_LATENCY_LABEL} {latency_ms:.1} {COPY_LATENCY_UNIT_MS}")
}

#[must_use]
pub fn format_bpm(bpm: u16) -> String {
    format!("{bpm} {COPY_BPM_UNIT}")
}

#[must_use]
pub fn format_meter(numerator: u8, denominator: u8) -> String {
    format!("{COPY_METER_PREFIX} {numerator}/{denominator}")
}

#[must_use]
pub fn format_key(key_name: &str) -> String {
    format!("{COPY_KEY_PREFIX} {key_name}")
}

#[must_use]
pub fn format_crossfade_ms(duration_ms: u16) -> String {
    format!("{COPY_CONTROL_CROSSFADE_PREFIX} {duration_ms} {COPY_LATENCY_UNIT_MS}")
}

#[must_use]
pub fn format_window_summary(start_one_based: usize, end_inclusive: usize, total: usize) -> String {
    if total == 0 {
        return COPY_QUEUE_EMPTY.to_string();
    }
    format!("{COPY_QUEUE_WINDOW_PREFIX} {start_one_based}-{end_inclusive} / {total}")
}

#[must_use]
pub fn format_countdown_bars(bars: u16) -> String {
    format!("{COPY_CUE_COUNTDOWN_LABEL} {bars} {COPY_CUE_BAR_UNIT}")
}

#[must_use]
pub fn format_armed_song(title: &str) -> String {
    format!("{COPY_STATUS_ARMED_PREFIX}: {title}")
}

#[must_use]
pub fn format_sample_song_title(index_one_based: usize) -> String {
    format!("第 {index_one_based:02} 首演出曲目")
}
