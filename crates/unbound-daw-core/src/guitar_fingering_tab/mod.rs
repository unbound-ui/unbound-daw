pub mod ascii_tab;
pub mod dp_optimizer;
pub mod gp_exchange;
pub mod tab_document;

#[cfg(test)]
mod tests;

use thiserror::Error;

pub use ascii_tab::{export_ascii_tab, parse_ascii_tab};
pub use dp_optimizer::{
    FingeringCostWeights, FingeringStylePreset, MidiFingeringInputEvent,
    OptimizedFingeringSolution, optimize_midi_fingering,
};
pub use gp_exchange::{GP_EXCHANGE_FORMAT_HEADER, decode_gp_style_tab, encode_gp_style_tab};
pub use tab_document::{
    BendPoint, FretPosition, GuitarTechnique, GuitarTuningPreset, HarmonicKind,
    InstrumentStringKind, MAX_CAPO_FRET, MAX_GUITAR_FRETS, MAX_GUITAR_STRINGS, MIN_GUITAR_STRINGS,
    NoteDuration, SlideKind, StringTuningProfile, StrumDirection, TabBeat, TabDocument, TabMeasure,
    TabNoteEvent, TabTrack,
};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum GuitarFingeringTabError {
    #[error("无效的调弦配置: {reason}")]
    InvalidTuning { reason: String },
    #[error("无效的指法权重配置: {reason}")]
    InvalidWeights { reason: String },
    #[error("无效的弦品位置 (弦={string_index}, 品={fret}): {reason}")]
    InvalidFretPosition {
        string_index: u8,
        fret: u8,
        reason: String,
    },
    #[error("无效的演奏技法参数: {reason}")]
    InvalidTechnique { reason: String },
    #[error("六线谱文档校验失败: {reason}")]
    ValidationError { reason: String },
    #[error("ASCII Tab 解析失败 (第 {line} 行): {reason}")]
    AsciiTabParseError { line: usize, reason: String },
    #[error("GP 风格 Tab 编解码失败 (第 {line} 行): {reason}")]
    GpExchangeError { line: usize, reason: String },
}
