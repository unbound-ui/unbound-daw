pub const COPY_STAGE_TITLE: &str = "演出舞台模式";
pub const COPY_STAGE_SUBTITLE: &str = "现场演奏高对比控制台";
pub const COPY_SECTION_SETLIST: &str = "演出歌单";
pub const COPY_SECTION_SCENES: &str = "段落场景触发";
pub const COPY_SECTION_MACROS: &str = "八路现场宏控";
pub const COPY_SECTION_MASTER_METER: &str = "主输出电平";
pub const COPY_SECTION_SAFETY: &str = "演出安全栏";

pub const COPY_BTN_PLAY: &str = "播放";
pub const COPY_BTN_PAUSE: &str = "暂停";
pub const COPY_BTN_STOP: &str = "停止";
pub const COPY_BTN_PREV_SONG: &str = "上一首";
pub const COPY_BTN_NEXT_SONG: &str = "下一首";
pub const COPY_BTN_LOCK_ENGAGE: &str = "开启防误触锁";
pub const COPY_BTN_LOCK_HOLD_UNLOCK: &str = "长按解锁";
pub const COPY_BTN_PANIC_ALL_NOTES_OFF: &str = "紧急止音";
pub const COPY_BTN_MASTER_MUTE: &str = "主输出静音";
pub const COPY_BTN_MASTER_UNMUTE: &str = "取消静音";
pub const COPY_BTN_LIMITER_ON: &str = "限幅保护已开";
pub const COPY_BTN_LIMITER_OFF: &str = "限幅保护关闭";
pub const COPY_BTN_CLEAR_CLIP: &str = "清除削波";
pub const COPY_BTN_MACRO_MINUS: &str = "减";
pub const COPY_BTN_MACRO_PLUS: &str = "加";
pub const COPY_BTN_MACRO_RESET: &str = "归零";

pub const COPY_BADGE_LOCKED: &str = "已锁定防误触";
pub const COPY_BADGE_UNLOCKED: &str = "自由操作态";
pub const COPY_BADGE_SEAMLESS_READY: &str = "下一首已预载 · 无缝切歌就绪";
pub const COPY_BADGE_SEAMLESS_LOADING: &str = "正在预载下一首曲目";
pub const COPY_BADGE_SEAMLESS_END: &str = "当前为歌单压轴曲目";
pub const COPY_BADGE_CLIP_ALERT: &str = "主输出削波告警";
pub const COPY_BADGE_SAFE_HEADROOM: &str = "电平安全";

pub const COPY_PRELOAD_PENDING: &str = "待预载";
pub const COPY_PRELOAD_LOADING: &str = "预载中";
pub const COPY_PRELOAD_READY: &str = "已就绪";
pub const COPY_PRELOAD_FAILED: &str = "预载异常";
pub const COPY_SONG_SKIPPED: &str = "已跳过";

pub const COPY_THEME_DARK_STAGE: &str = "深色舞台";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比度";
pub const COPY_THEME_LIGHT_REHEARSAL: &str = "浅色排练";

pub const COPY_CPU_NORMAL: &str = "负载正常";
pub const COPY_CPU_WARNING: &str = "高负载警告";
pub const COPY_CPU_CRITICAL: &str = "过载告警";

pub const COPY_LOCK_BLOCKED_NOTICE: &str = "防误触锁已拦截编辑操作，请长按解锁后再修改";
pub const COPY_PANIC_EXECUTED_NOTICE: &str = "已发送全音符紧急止音指令";
pub const COPY_UNLOCKED_NOTICE: &str = "防误触安全锁已解除";
pub const COPY_LOCKED_NOTICE: &str = "防误触安全锁已开启，仅保留演出安全操作";

pub const COPY_HUD_BAR_LABEL: &str = "当前小节";
pub const COPY_HUD_BEAT_LABEL: &str = "当前拍";
pub const COPY_HUD_NEXT_COUNTDOWN: &str = "切换倒计时";
pub const COPY_HUD_CUE_PREFIX: &str = "舞台提示";
pub const COPY_HUD_NEXT_SONG_PREFIX: &str = "下一首";

pub const COPY_ACC_STAGE_ROOT: &str = "演出舞台模式控制台";
pub const COPY_ACC_HUD_CANVAS: &str = "大字号节拍与曲目状态画布";
pub const COPY_ACC_SETLIST_PANEL: &str = "演出歌单队列面板";
pub const COPY_ACC_MASTER_METER: &str = "立体声主输出大表头";
pub const COPY_ACC_MACRO_DECK: &str = "八路现场宏控快捷面板";
pub const COPY_ACC_SAFETY_BAR: &str = "现场演出防误触与应急安全栏";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_STAGE_TITLE,
    COPY_STAGE_SUBTITLE,
    COPY_SECTION_SETLIST,
    COPY_SECTION_SCENES,
    COPY_SECTION_MACROS,
    COPY_SECTION_MASTER_METER,
    COPY_SECTION_SAFETY,
    COPY_BTN_PLAY,
    COPY_BTN_PAUSE,
    COPY_BTN_STOP,
    COPY_BTN_PREV_SONG,
    COPY_BTN_NEXT_SONG,
    COPY_BTN_LOCK_ENGAGE,
    COPY_BTN_LOCK_HOLD_UNLOCK,
    COPY_BTN_PANIC_ALL_NOTES_OFF,
    COPY_BTN_MASTER_MUTE,
    COPY_BTN_MASTER_UNMUTE,
    COPY_BTN_LIMITER_ON,
    COPY_BTN_LIMITER_OFF,
    COPY_BTN_CLEAR_CLIP,
    COPY_BTN_MACRO_MINUS,
    COPY_BTN_MACRO_PLUS,
    COPY_BTN_MACRO_RESET,
    COPY_BADGE_LOCKED,
    COPY_BADGE_UNLOCKED,
    COPY_BADGE_SEAMLESS_READY,
    COPY_BADGE_SEAMLESS_LOADING,
    COPY_BADGE_SEAMLESS_END,
    COPY_BADGE_CLIP_ALERT,
    COPY_BADGE_SAFE_HEADROOM,
    COPY_PRELOAD_PENDING,
    COPY_PRELOAD_LOADING,
    COPY_PRELOAD_READY,
    COPY_PRELOAD_FAILED,
    COPY_SONG_SKIPPED,
    COPY_THEME_DARK_STAGE,
    COPY_THEME_HIGH_CONTRAST,
    COPY_THEME_LIGHT_REHEARSAL,
    COPY_CPU_NORMAL,
    COPY_CPU_WARNING,
    COPY_CPU_CRITICAL,
    COPY_LOCK_BLOCKED_NOTICE,
    COPY_PANIC_EXECUTED_NOTICE,
    COPY_UNLOCKED_NOTICE,
    COPY_LOCKED_NOTICE,
    COPY_HUD_BAR_LABEL,
    COPY_HUD_BEAT_LABEL,
    COPY_HUD_NEXT_COUNTDOWN,
    COPY_HUD_CUE_PREFIX,
    COPY_HUD_NEXT_SONG_PREFIX,
    COPY_ACC_STAGE_ROOT,
    COPY_ACC_HUD_CANVAS,
    COPY_ACC_SETLIST_PANEL,
    COPY_ACC_MASTER_METER,
    COPY_ACC_MACRO_DECK,
    COPY_ACC_SAFETY_BAR,
];

pub fn format_tempo_and_meter(bpm_milli: u32, num: u8, den: u8) -> String {
    let whole = bpm_milli / 1_000;
    let tenths = (bpm_milli % 1_000) / 100;
    if tenths == 0 {
        format!("{whole} BPM · {num}/{den}")
    } else {
        format!("{whole}.{tenths} BPM · {num}/{den}")
    }
}

pub fn format_bar_beat_readout(bar: u32, beat: u8, sixteenth: u8) -> String {
    format!("{bar:03} : {beat} : {sixteenth}")
}

pub fn format_timecode_mmss(elapsed_secs: f32) -> String {
    let clamped = elapsed_secs.max(0.0);
    let total_tenths = (clamped * 10.0).round() as u64;
    let minutes = total_tenths / 600;
    let seconds = (total_tenths % 600) / 10;
    let tenths = total_tenths % 10;
    format!("{minutes:02}:{seconds:02}.{tenths}")
}

pub fn format_cpu_badge(cpu_load_percent: f32, level_label: &str) -> String {
    format!(
        "处理器 {:.0}% · {level_label}",
        cpu_load_percent.clamp(0.0, 100.0)
    )
}

pub fn format_master_db_readout(left_db: f32, right_db: f32) -> String {
    format!(
        "L/R {:+.1} / {:+.1} dB",
        left_db.clamp(-96.0, 6.0),
        right_db.clamp(-96.0, 6.0)
    )
}

pub fn format_macro_percent(value_norm: f32) -> String {
    format!("{:.0}%", (value_norm.clamp(0.0, 1.0) * 100.0).round())
}

pub fn format_unlock_progress(progress: f32) -> String {
    let pct = (progress.clamp(0.0, 1.0) * 100.0).round() as u32;
    format!("按住解锁 {pct}%")
}

pub fn format_setlist_position(current_one_based: usize, total: usize) -> String {
    format!("第 {current_one_based} / {total} 首")
}

pub fn format_countdown_beats(remaining_beats: u32) -> String {
    format!("剩余 {remaining_beats} 拍切换")
}
