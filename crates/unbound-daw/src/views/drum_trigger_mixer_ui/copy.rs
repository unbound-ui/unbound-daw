use crate::views::drum_trigger_mixer_ui::state::{DrumPieceKind, PhaseAlignMode, RoundRobinMode};

pub const COPY_PANEL_TITLE: &str = "8 槽位采样混音";
pub const COPY_ACC_ROOT: &str = "鼓组触发替换混音台主面板";
pub const COPY_ACC_CANVAS: &str = "八槽位采样混音与力度轮询矩阵画布";
pub const COPY_SECTION_STRIPS: &str = "采样通道条";
pub const COPY_SECTION_STRIPS_HINT: &str =
    "点击槽位切换下方力度矩阵 · 支持独立静音、独奏与相位翻转";
pub const COPY_SECTION_MATRIX: &str = "力度分层与轮询矩阵";
pub const COPY_MATRIX_RANGE_HEADER: &str = "力度区间（1–127）";
pub const COPY_MATRIX_RR_HEADER: &str = "连击轮询变体网格";
pub const COPY_MASTER_DRUM_PIECE: &str = "鼓件类型";
pub const COPY_MASTER_PHASE_ALIGN: &str = "相位对齐";
pub const COPY_MASTER_POLARITY: &str = "全局极性翻转";
pub const COPY_MASTER_DRY_WET: &str = "干湿混合";
pub const COPY_MASTER_DYNAMICS: &str = "动态保留";
pub const COPY_BTN_EXPORT_MIDI: &str = "导出 MIDI 鼓轨";
pub const COPY_BTN_EXTRACT_GROOVE: &str = "提取律动模板";
pub const COPY_LABEL_POLARITY_SHORT: &str = "极性翻转";
pub const COPY_BTN_MUTE: &str = "静";
pub const COPY_BTN_SOLO: &str = "独";
pub const COPY_LABEL_ENABLE_ON: &str = "启用";
pub const COPY_LABEL_ENABLE_OFF: &str = "旁通";
pub const COPY_LABEL_PAN_CENTER: &str = "居中";
pub const COPY_LABEL_TUNE: &str = "音高";
pub const COPY_LABEL_ATTACK: &str = "起音";
pub const COPY_LABEL_DECAY: &str = "衰减";
pub const COPY_LABEL_FINE_DELAY: &str = "微延迟";
pub const COPY_LABEL_RR_MODE: &str = "轮询模式";
pub const COPY_LABEL_AUDITION_IDLE: &str = "单击单元格试听对应力度与轮询采样";
pub const COPY_STATUS_READY: &str = "相位锁相就绪";
pub const COPY_STATUS_PHASE_WARN: &str = "检测到反相风险，建议翻转极性";
pub const COPY_STATUS_EXPORTED_MIDI: &str = "已导出多鼓件 MIDI 鼓轨";
pub const COPY_STATUS_EXTRACTED_GROOVE: &str = "已提取鼓组律动模板";
pub const COPY_EMPTY_MATRIX: &str = "当前槽位尚未加载力度分层采样";

pub const COPY_PIECE_KICK: &str = "底鼓";
pub const COPY_PIECE_SNARE_TOP: &str = "军鼓上面麦";
pub const COPY_PIECE_SNARE_BOTTOM: &str = "军鼓底面麦";
pub const COPY_PIECE_RACK_TOM: &str = "高音嗵鼓";
pub const COPY_PIECE_FLOOR_TOM: &str = "落地嗵鼓";
pub const COPY_PIECE_HIHAT: &str = "踩镲";
pub const COPY_PIECE_CRASH: &str = "吊镲";
pub const COPY_PIECE_RIDE: &str = "叮叮镲";
pub const COPY_PIECE_OH_LEFT: &str = "左头顶麦";
pub const COPY_PIECE_OH_RIGHT: &str = "右头顶麦";
pub const COPY_PIECE_ROOM: &str = "房间环境麦";
pub const COPY_PIECE_PERCUSSION: &str = "打击乐";

pub const COPY_PHASE_AUTO: &str = "自动互相关锁相";
pub const COPY_PHASE_MANUAL: &str = "手动微调偏移";
pub const COPY_PHASE_OFF: &str = "关闭相位对齐";

pub const COPY_RR_SEQUENTIAL: &str = "顺序轮询";
pub const COPY_RR_NO_REPEAT: &str = "防连击轮询";
pub const COPY_RR_ALT_LR: &str = "左右交替";
pub const COPY_RR_WEIGHTED: &str = "加权循环";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_SECTION_STRIPS,
    COPY_SECTION_STRIPS_HINT,
    COPY_SECTION_MATRIX,
    COPY_MATRIX_RANGE_HEADER,
    COPY_MATRIX_RR_HEADER,
    COPY_MASTER_DRUM_PIECE,
    COPY_MASTER_PHASE_ALIGN,
    COPY_MASTER_POLARITY,
    COPY_MASTER_DRY_WET,
    COPY_MASTER_DYNAMICS,
    COPY_BTN_EXPORT_MIDI,
    COPY_BTN_EXTRACT_GROOVE,
    COPY_LABEL_POLARITY_SHORT,
    COPY_BTN_MUTE,
    COPY_BTN_SOLO,
    COPY_LABEL_ENABLE_ON,
    COPY_LABEL_ENABLE_OFF,
    COPY_LABEL_PAN_CENTER,
    COPY_LABEL_TUNE,
    COPY_LABEL_ATTACK,
    COPY_LABEL_DECAY,
    COPY_LABEL_FINE_DELAY,
    COPY_LABEL_RR_MODE,
    COPY_LABEL_AUDITION_IDLE,
    COPY_STATUS_READY,
    COPY_STATUS_PHASE_WARN,
    COPY_STATUS_EXPORTED_MIDI,
    COPY_STATUS_EXTRACTED_GROOVE,
    COPY_EMPTY_MATRIX,
    COPY_PIECE_KICK,
    COPY_PIECE_SNARE_TOP,
    COPY_PIECE_SNARE_BOTTOM,
    COPY_PIECE_RACK_TOM,
    COPY_PIECE_FLOOR_TOM,
    COPY_PIECE_HIHAT,
    COPY_PIECE_CRASH,
    COPY_PIECE_RIDE,
    COPY_PIECE_OH_LEFT,
    COPY_PIECE_OH_RIGHT,
    COPY_PIECE_ROOM,
    COPY_PIECE_PERCUSSION,
    COPY_PHASE_AUTO,
    COPY_PHASE_MANUAL,
    COPY_PHASE_OFF,
    COPY_RR_SEQUENTIAL,
    COPY_RR_NO_REPEAT,
    COPY_RR_ALT_LR,
    COPY_RR_WEIGHTED,
];

#[must_use]
pub const fn drum_piece_label(kind: DrumPieceKind) -> &'static str {
    match kind {
        DrumPieceKind::Kick => COPY_PIECE_KICK,
        DrumPieceKind::SnareTop => COPY_PIECE_SNARE_TOP,
        DrumPieceKind::SnareBottom => COPY_PIECE_SNARE_BOTTOM,
        DrumPieceKind::RackTom => COPY_PIECE_RACK_TOM,
        DrumPieceKind::FloorTom => COPY_PIECE_FLOOR_TOM,
        DrumPieceKind::HiHat => COPY_PIECE_HIHAT,
        DrumPieceKind::Crash => COPY_PIECE_CRASH,
        DrumPieceKind::Ride => COPY_PIECE_RIDE,
        DrumPieceKind::OverheadLeft => COPY_PIECE_OH_LEFT,
        DrumPieceKind::OverheadRight => COPY_PIECE_OH_RIGHT,
        DrumPieceKind::Room => COPY_PIECE_ROOM,
        DrumPieceKind::Percussion => COPY_PIECE_PERCUSSION,
    }
}

#[must_use]
pub const fn phase_align_mode_label(mode: PhaseAlignMode) -> &'static str {
    match mode {
        PhaseAlignMode::AutoCrossCorr => COPY_PHASE_AUTO,
        PhaseAlignMode::ManualSamples => COPY_PHASE_MANUAL,
        PhaseAlignMode::Disabled => COPY_PHASE_OFF,
    }
}

#[must_use]
pub const fn round_robin_mode_label(mode: RoundRobinMode) -> &'static str {
    match mode {
        RoundRobinMode::Sequential => COPY_RR_SEQUENTIAL,
        RoundRobinMode::NoRepeatDeterministic => COPY_RR_NO_REPEAT,
        RoundRobinMode::AlternatingLeftRight => COPY_RR_ALT_LR,
        RoundRobinMode::WeightedCycle => COPY_RR_WEIGHTED,
    }
}

#[must_use]
pub fn format_gain_db(gain_db: f32) -> String {
    let v = if gain_db.is_finite() {
        gain_db.clamp(-60.0, 12.0)
    } else {
        0.0
    };
    if v <= -59.9 {
        "-∞ dB".to_string()
    } else if v >= 0.05 {
        format!("+{v:.1} dB")
    } else {
        format!("{v:.1} dB")
    }
}

#[must_use]
pub fn format_pan_label(pan: f32) -> String {
    let v = if pan.is_finite() {
        pan.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let pct = (v.abs() * 100.0).round() as u32;
    if pct == 0 {
        COPY_LABEL_PAN_CENTER.to_string()
    } else if v < 0.0 {
        format!("左 {pct}")
    } else {
        format!("右 {pct}")
    }
}

#[must_use]
pub fn format_tune_semitones(semitones: f32) -> String {
    let v = if semitones.is_finite() {
        semitones.clamp(-24.0, 24.0)
    } else {
        0.0
    };
    if v >= 0.05 {
        format!("+{v:.1} 半音")
    } else {
        format!("{v:.1} 半音")
    }
}

#[must_use]
pub fn format_envelope_summary(attack_ms: f32, decay_ms: f32) -> String {
    let a = if attack_ms.is_finite() {
        attack_ms.clamp(0.0, 100.0)
    } else {
        0.0
    };
    let d = if decay_ms.is_finite() {
        decay_ms.clamp(10.0, 2000.0)
    } else {
        250.0
    };
    format!("起 {a:.1} / 衰 {d:.0}ms")
}

#[must_use]
pub fn format_fine_delay_samples(samples: f32) -> String {
    let v = if samples.is_finite() {
        samples.clamp(-256.0, 256.0)
    } else {
        0.0
    };
    if v >= 0.05 {
        format!("+{v:.1} 采样")
    } else {
        format!("{v:.1} 采样")
    }
}

#[must_use]
pub fn format_percent_norm(norm: f32) -> String {
    let v = if norm.is_finite() {
        (norm.clamp(0.0, 1.0) * 100.0).round() as u32
    } else {
        0
    };
    format!("{v}%")
}

#[must_use]
pub fn format_phase_readout(corr: f32, offset_samples: f32) -> String {
    let c = if corr.is_finite() {
        corr.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let o = if offset_samples.is_finite() {
        offset_samples.clamp(-256.0, 256.0)
    } else {
        0.0
    };
    format!("相位 {c:+.2} · 偏移 {o:+.2} 采样")
}

#[must_use]
pub fn format_velocity_range(min_vel: u8, max_vel: u8) -> String {
    let lo = min_vel.clamp(1, 127);
    let hi = max_vel.clamp(lo, 127);
    format!("{lo:3}–{hi:3}")
}

#[must_use]
pub fn format_audition_badge(layer_idx: usize, rr_idx: usize) -> String {
    format!("试听：第 {} 层 · 轮询 {}", layer_idx + 1, rr_idx + 1)
}
