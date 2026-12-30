pub const COPY_ACC_ROOT: &str = "现场片段发射矩阵与场景主控工作台";
pub const COPY_ACC_CANVAS: &str =
    "八乘八片段发射矩阵画布、顶部轨头状态栏、右侧场景主控列与底部按轨停止区";
pub const COPY_VIEW_TITLE: &str = "现场片段发射矩阵";
pub const COPY_VIEW_SUBTITLE: &str = "八乘八现场矩阵 · 实时进度环 · 量化倒计时 · 场景主控";

pub const COPY_PAN_LEFT: &str = "左移轨";
pub const COPY_PAN_RIGHT: &str = "右移轨";
pub const COPY_PAN_UP: &str = "上移场景";
pub const COPY_PAN_DOWN: &str = "下移场景";

pub const COPY_TRACK_MUTE_SHORT: &str = "静";
pub const COPY_TRACK_SOLO_SHORT: &str = "独";
pub const COPY_TRACK_ARM_SHORT: &str = "录";
pub const COPY_TRACK_STOP: &str = "停止";
pub const COPY_STOP_ALL: &str = "全部停止";

pub const COPY_SCENE_HEADER_TITLE: &str = "场景主控";
pub const COPY_SCENE_LAUNCH: &str = "发射";
pub const COPY_SCENE_ACTIVE: &str = "运行中";
pub const COPY_SCENE_QUEUED: &str = "待发";

pub const COPY_MODE_TRIGGER: &str = "触发";
pub const COPY_MODE_GATE: &str = "门控";
pub const COPY_MODE_TOGGLE: &str = "切换";
pub const COPY_MODE_REPEAT: &str = "连发";

pub const COPY_BADGE_LOOP: &str = "循环";
pub const COPY_BADGE_LEGATO: &str = "连奏";
pub const COPY_SLOT_EMPTY: &str = "空槽位";
pub const COPY_SLOT_PLAYING: &str = "播放中";
pub const COPY_SLOT_QUEUED: &str = "待触发";
pub const COPY_SLOT_STOPPING: &str = "待停止";

pub const COPY_QUANTIZE_NONE: &str = "即时发射";
pub const COPY_QUANTIZE_QUARTER: &str = "量化 1/4 拍";
pub const COPY_QUANTIZE_BAR1: &str = "量化 1 小节";
pub const COPY_QUANTIZE_BAR2: &str = "量化 2 小节";
pub const COPY_QUANTIZE_BAR4: &str = "量化 4 小节";

pub const COPY_STATUS_READY: &str =
    "现场矩阵就绪 · 点击任意片段槽位、场景发射键或轨头状态按钮即可交互";
pub const COPY_STATUS_CLIP_TRIGGERED: &str = "已触发片段发射 · 按当前量化网格对齐节拍";
pub const COPY_STATUS_SCENE_TRIGGERED: &str = "已触发场景整行发射 · 同步切换速度与拍号覆盖";
pub const COPY_STATUS_TRACK_STOPPED: &str = "已发送单轨停止指令 · 该轨将在量化点平滑停止";
pub const COPY_STATUS_ALL_STOPPED: &str = "已发送全部停止指令 · 所有轨道已进入待命状态";
pub const COPY_STATUS_PANNED: &str = "已平移矩阵视窗 · 可在六十四轨与一百二十八场景间自由浏览";
pub const COPY_STATUS_TRACK_FLAG_TOGGLED: &str = "已切换轨头状态 · 静音、独奏与预录指示已实时更新";

pub const COPY_DEFAULT_TRACK_NAMES: [&str; 8] = [
    "底鼓节拍",
    "军鼓律动",
    "低音合成",
    "主奏琶音",
    "铺底和弦",
    "电钢声部",
    "主唱切片",
    "氛围纹理",
];

pub const COPY_DEFAULT_SCENE_NAMES: [&str; 8] = [
    "序曲引入",
    "主歌律动",
    "预副歌推升",
    "副歌高潮",
    "间奏分解",
    "桥段蓄力",
    "终段齐奏",
    "尾声渐弱",
];

pub const COPY_DEFAULT_CLIP_NAMES: [&str; 16] = [
    "四拍底鼓",
    "切分底鼓",
    "紧致军鼓",
    "滚奏过渡",
    "酸音低音",
    "长音贝斯",
    "八分琶音",
    "十六分琶音",
    "温暖铺底",
    "宽广弦乐",
    "电钢切分",
    "爵士和弦",
    "主唱钩子",
    "和声切片",
    "海浪铺底",
    "铃声点缀",
];

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_PAN_LEFT,
    COPY_PAN_RIGHT,
    COPY_PAN_UP,
    COPY_PAN_DOWN,
    COPY_TRACK_MUTE_SHORT,
    COPY_TRACK_SOLO_SHORT,
    COPY_TRACK_ARM_SHORT,
    COPY_TRACK_STOP,
    COPY_STOP_ALL,
    COPY_SCENE_HEADER_TITLE,
    COPY_SCENE_LAUNCH,
    COPY_SCENE_ACTIVE,
    COPY_SCENE_QUEUED,
    COPY_MODE_TRIGGER,
    COPY_MODE_GATE,
    COPY_MODE_TOGGLE,
    COPY_MODE_REPEAT,
    COPY_BADGE_LOOP,
    COPY_BADGE_LEGATO,
    COPY_SLOT_EMPTY,
    COPY_SLOT_PLAYING,
    COPY_SLOT_QUEUED,
    COPY_SLOT_STOPPING,
    COPY_QUANTIZE_NONE,
    COPY_QUANTIZE_QUARTER,
    COPY_QUANTIZE_BAR1,
    COPY_QUANTIZE_BAR2,
    COPY_QUANTIZE_BAR4,
    COPY_STATUS_READY,
    COPY_STATUS_CLIP_TRIGGERED,
    COPY_STATUS_SCENE_TRIGGERED,
    COPY_STATUS_TRACK_STOPPED,
    COPY_STATUS_ALL_STOPPED,
    COPY_STATUS_PANNED,
    COPY_STATUS_TRACK_FLAG_TOGGLED,
];

#[must_use]
pub fn format_viewport_window_zh(
    track_offset: usize,
    scene_offset: usize,
    total_tracks: usize,
    total_scenes: usize,
) -> String {
    let t_start = track_offset.saturating_add(1);
    let t_end = track_offset.saturating_add(8).min(total_tracks);
    let s_start = scene_offset.saturating_add(1);
    let s_end = scene_offset.saturating_add(8).min(total_scenes);
    format!("轨道 {t_start}–{t_end}/{total_tracks} · 场景 {s_start}–{s_end}/{total_scenes}")
}

#[must_use]
pub fn format_global_tempo_zh(bpm_milli: u32, numerator: u8, denominator: u8) -> String {
    let clamped = bpm_milli.clamp(20_000, 300_000);
    let whole = clamped / 1000;
    let tenths = (clamped % 1000) / 100;
    format!("速度 {whole}.{tenths} 拍/分 · {numerator}/{denominator}")
}

#[must_use]
pub fn format_scene_override_zh(bpm_milli: Option<u32>, time_sig: Option<(u8, u8)>) -> String {
    match (bpm_milli, time_sig) {
        (Some(bpm), Some((n, d))) => {
            let whole = bpm.clamp(20_000, 300_000) / 1000;
            format!("{whole} 拍/分 · {n}/{d}")
        }
        (Some(bpm), None) => {
            let whole = bpm.clamp(20_000, 300_000) / 1000;
            format!("{whole} 拍/分")
        }
        (None, Some((n, d))) => format!("拍号 {n}/{d}"),
        (None, None) => "沿用全局".to_string(),
    }
}

#[must_use]
pub fn format_countdown_beats_zh(beats_remaining: u8, stopping: bool) -> String {
    let clamped = beats_remaining.max(1);
    if stopping {
        format!("待停 {clamped}拍")
    } else {
        format!("倒计 {clamped}拍")
    }
}

#[must_use]
pub fn format_clip_flags_zh(mode_label: &str, looped: bool, legato: bool) -> String {
    match (looped, legato) {
        (true, true) => format!("{mode_label} · {COPY_BADGE_LOOP} · {COPY_BADGE_LEGATO}"),
        (true, false) => format!("{mode_label} · {COPY_BADGE_LOOP}"),
        (false, true) => format!("{mode_label} · {COPY_BADGE_LEGATO}"),
        (false, false) => mode_label.to_string(),
    }
}

#[must_use]
pub fn format_scene_title_zh(scene_index: usize, name: &str) -> String {
    let num = scene_index.saturating_add(1);
    format!("{num:02} {name}")
}
