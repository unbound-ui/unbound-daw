pub const COPY_VIEW_TITLE: &str = "打击垫矩阵与切片工作台";
pub const COPY_ACC_ROOT: &str = "鼓机打击垫矩阵与瞬态切片工作台";
pub const COPY_ACC_CANVAS: &str = "四乘四打击垫矩阵与切片波形画布";

pub const COPY_BANK_A: &str = "库 A";
pub const COPY_BANK_B: &str = "库 B";
pub const COPY_BANK_C: &str = "库 C";
pub const COPY_BANK_D: &str = "库 D";

pub const COPY_BADGE_MUTE_SHORT: &str = "静";
pub const COPY_BADGE_SOLO_SHORT: &str = "独";
pub const COPY_BADGE_MUTE_FULL: &str = "静音";
pub const COPY_BADGE_SOLO_FULL: &str = "独奏";

pub const COPY_SLICE_PANEL_TITLE: &str = "瞬态切片波形预览";
pub const COPY_SLICE_EMPTY_HINT: &str = "暂无波形峰值数据，请加载节拍循环";
pub const COPY_BTN_AUTO_SLICE: &str = "自动切片";
pub const COPY_BTN_MAP_16_PADS: &str = "映射到 16 垫";
pub const COPY_BTN_EXPORT_MIDI: &str = "导出 MIDI 律动";

pub const COPY_PARAM_STRIP_TITLE: &str = "选中打击垫快速参数";
pub const COPY_PARAM_PITCH: &str = "音高";
pub const COPY_PARAM_DECAY: &str = "衰减";
pub const COPY_PARAM_TRANSIENT: &str = "瞬态冲击";
pub const COPY_PARAM_CHOKE: &str = "互斥组";
pub const COPY_PARAM_ROUND_ROBIN: &str = "轮循模式";

pub const COPY_CHOKE_OFF: &str = "关闭";
pub const COPY_RR_OFF: &str = "关闭";
pub const COPY_RR_CYCLE: &str = "顺序轮循";
pub const COPY_RR_PING_PONG: &str = "往返轮循";
pub const COPY_RR_RANDOM: &str = "随机轮循";

pub const COPY_STATUS_READY: &str = "工作台已就绪";
pub const COPY_STATUS_AUTO_SLICED: &str = "已触发自动瞬态切片";
pub const COPY_STATUS_MAPPED_16_PADS: &str = "已将切片映射到 16 个打击垫";
pub const COPY_STATUS_EXPORTED_MIDI: &str = "已导出切片 MIDI 律动";

pub const DEFAULT_PAD_LABELS: [&str; 16] = [
    "底鼓 01",
    "军鼓 02",
    "闭合踩镲",
    "开放踩镲",
    "拍手 05",
    "边击 06",
    "低音通鼓",
    "中音通鼓",
    "高音通鼓",
    "碎音镲",
    "叮叮镲",
    "牛铃 12",
    "沙锤 13",
    "邦戈低音",
    "邦戈高音",
    "打击乐 16",
];

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_VIEW_TITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_BANK_A,
    COPY_BANK_B,
    COPY_BANK_C,
    COPY_BANK_D,
    COPY_BADGE_MUTE_SHORT,
    COPY_BADGE_SOLO_SHORT,
    COPY_BADGE_MUTE_FULL,
    COPY_BADGE_SOLO_FULL,
    COPY_SLICE_PANEL_TITLE,
    COPY_SLICE_EMPTY_HINT,
    COPY_BTN_AUTO_SLICE,
    COPY_BTN_MAP_16_PADS,
    COPY_BTN_EXPORT_MIDI,
    COPY_PARAM_STRIP_TITLE,
    COPY_PARAM_PITCH,
    COPY_PARAM_DECAY,
    COPY_PARAM_TRANSIENT,
    COPY_PARAM_CHOKE,
    COPY_PARAM_ROUND_ROBIN,
    COPY_CHOKE_OFF,
    COPY_RR_OFF,
    COPY_RR_CYCLE,
    COPY_RR_PING_PONG,
    COPY_RR_RANDOM,
    COPY_STATUS_READY,
    COPY_STATUS_AUTO_SLICED,
    COPY_STATUS_MAPPED_16_PADS,
    COPY_STATUS_EXPORTED_MIDI,
];

#[must_use]
pub fn format_bank_label(bank_index: u8) -> &'static str {
    match bank_index % 4 {
        0 => COPY_BANK_A,
        1 => COPY_BANK_B,
        2 => COPY_BANK_C,
        _ => COPY_BANK_D,
    }
}

#[must_use]
pub fn format_choke_badge(group: u8) -> String {
    if group == 0 {
        COPY_CHOKE_OFF.to_string()
    } else {
        format!("互斥 {group}")
    }
}

#[must_use]
pub fn format_layer_count(layer_count: u8) -> String {
    format!("{} 层", layer_count.max(1))
}

#[must_use]
pub fn format_pad_header(pad_index: u8, label: &str) -> String {
    format!("{:02} {}", pad_index.saturating_add(1), label)
}

#[must_use]
pub fn format_selected_pad_summary(bank_index: u8, pad_index: u8, label: &str) -> String {
    format!(
        "{} · 打击垫 {:02} {}",
        format_bank_label(bank_index),
        pad_index.saturating_add(1),
        label
    )
}

#[must_use]
pub fn format_pitch_semitones(semitones: i8) -> String {
    if semitones > 0 {
        format!("+{semitones} 半音")
    } else {
        format!("{semitones} 半音")
    }
}

#[must_use]
pub fn format_decay_ms(decay_ms: u16) -> String {
    format!("{decay_ms} 毫秒")
}

#[must_use]
pub fn format_transient_attack(pct: i8) -> String {
    if pct > 0 {
        format!("+{pct}%")
    } else {
        format!("{pct}%")
    }
}

#[must_use]
pub fn format_slice_count_summary(slice_count: usize, bpm_text: &str) -> String {
    if bpm_text.trim().is_empty() {
        format!("已检测 {slice_count} 个切片")
    } else {
        format!("已检测 {slice_count} 个切片 · {bpm_text}")
    }
}

#[must_use]
pub fn format_slice_marker_index(slice_index: u8) -> String {
    format!("{}", slice_index.saturating_add(1))
}

#[must_use]
pub fn format_pad_triggered_status(pad_index: u8, velocity: u8) -> String {
    format!(
        "触发打击垫 {:02} · 力度 {velocity}",
        pad_index.saturating_add(1)
    )
}

#[must_use]
pub fn format_slice_moved_status(slice_index: u8, norm_pos: f32) -> String {
    let pct = (norm_pos.clamp(0.0, 1.0) * 100.0).round() as u8;
    format!("切片 {} 起点调整至 {}%", slice_index.saturating_add(1), pct)
}
