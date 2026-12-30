pub mod articulation;
pub mod chord_library;
pub mod fretboard;
pub mod persistence;
pub mod tuning;

#[cfg(test)]
mod tests;

use thiserror::Error;

pub const GUITAR_TAB_STUDIO_EXTRA_KEY: &str = "guitar_tab_studio_v1";
pub const GUITAR_TAB_STUDIO_SCHEMA_VERSION: u32 = 1;
pub const MIN_GUITAR_STRINGS: usize = 4;
pub const MAX_GUITAR_STRINGS: usize = 8;
pub const MAX_GUITAR_FRETS: u8 = 24;
pub const MAX_CAPO_FRET: u8 = 12;
pub const MAX_MIDI_PITCH: u8 = 127;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum GuitarModelError {
    #[error("调弦配置名称不能为空")]
    EmptyTuningName,
    #[error("弦数 {count} 超出支持范围 {min}..={max}")]
    InvalidStringCount {
        count: usize,
        min: usize,
        max: usize,
    },
    #[error("乐器类型 {kind:?} 要求 {expected} 根弦，实际提供了 {actual} 根弦")]
    StringCountKindMismatch {
        kind: InstrumentStringKind,
        expected: usize,
        actual: usize,
    },
    #[error("第 {string_index} 弦空弦音高 {pitch} 超出 MIDI 范围 0..=127")]
    InvalidOpenPitch { string_index: usize, pitch: u8 },
    #[error("品数 {fret_count} 非法，有效范围为 1..={max}")]
    InvalidFretCount { fret_count: u8, max: u8 },
    #[error("变调夹品位 {capo_fret} 非法，不得超过上限 {max_capo} 或指板总品数 {fret_count}")]
    InvalidCapoFret {
        capo_fret: u8,
        max_capo: u8,
        fret_count: u8,
    },
    #[error(
        "音位 (弦 {string_index}, 品 {fret}) 超出当前调弦边界 (弦数 {string_count}, 品数 {fret_count})"
    )]
    FretPositionOutOfBounds {
        string_index: u8,
        string_count: usize,
        fret: u8,
        fret_count: u8,
    },
    #[error("推弦控制点列表不能为空")]
    EmptyBendPoints,
    #[error("推弦控制点 #{index} 包含非有限浮点值")]
    NonFiniteBendValue { index: usize },
    #[error("推弦控制点 #{index} 归一化时间超出 [0.0, 1.0]")]
    InvalidBendTime { index: usize },
    #[error("推弦控制点 #{index} 时间未严格单调递增")]
    NonMonotonicBendTime { index: usize },
    #[error("推弦控制点 #{index} 半音偏移超出合法范围")]
    BendSemitoneOutOfRange { index: usize },
    #[error("揉弦参数包含非有限浮点值")]
    NonFiniteVibrato,
    #[error("揉弦深度超出合法范围")]
    VibratoDepthOutOfRange,
    #[error("揉弦速率超出合法范围")]
    VibratoRateOutOfRange,
    #[error("护弦闷音深度包含非有限浮点值")]
    NonFinitePalmMute,
    #[error("护弦闷音深度超出 [0.0, 1.0]")]
    PalmMuteDepthOutOfRange,
    #[error("泛音触弦品位 {touch_fret} 非法（允许范围上限 {max}）")]
    InvalidHarmonicTouchFret { touch_fret: u8, max: u8 },
    #[error("和弦指型标识不能为空")]
    EmptyVoicingId,
    #[error("和弦记号不能为空")]
    EmptyVoicingSymbol,
    #[error("根音音级 {root_pitch_class} 超出 0..=11")]
    InvalidRootPitchClass { root_pitch_class: u8 },
    #[error("和弦指型弦数 {count} 超出支持范围 {min}..={max}")]
    InvalidVoicingStringCount {
        count: usize,
        min: usize,
        max: usize,
    },
    #[error("和弦指型品位数组长度 {frets} 与指法数组长度 {fingers} 不一致")]
    VoicingFingerLengthMismatch { frets: usize, fingers: usize },
    #[error("第 {string_index} 弦指法编号 {finger} 非法")]
    InvalidFingerNumber { string_index: usize, finger: u8 },
    #[error("第 {string_index} 弦品位 {fret} 超出上限 {max}")]
    InvalidVoicingFret {
        string_index: usize,
        fret: u8,
        max: u8,
    },
    #[error("和弦基准把位 {base_fret} 超出上限 {max}")]
    InvalidVoicingBaseFret { base_fret: u8, max: u8 },
    #[error("横按品位 {barre_fret} 非法（有效范围 1..={max}）")]
    InvalidBarreFret { barre_fret: u8, max: u8 },
    #[error("和弦指型至少需要 2 根发声弦")]
    EmptyVoicingSoundingStrings,
    #[error("和弦指型 {voicing_id} 发声音级 {pitch_class} 与和弦理论组成音不匹配")]
    VoicingPitchMismatch { voicing_id: String, pitch_class: u8 },
    #[error("不支持的吉他工作台持久化版本 {version}")]
    UnsupportedSchemaVersion { version: u32 },
    #[error("轨道调弦配置键名不能为空")]
    TrackConfigKeyEmpty,
    #[error("自定义和弦键名 {key} 与指型标识 {id} 不一致")]
    CustomVoicingKeyMismatch { key: String, id: String },
    #[error("吉他工作台状态序列化或反序列化失败：{reason}")]
    SerializationFailed { reason: String },
    #[error("吉他工作台状态校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
}

pub use articulation::{
    BendPoint, GuitarTechnique, HarmonicKind, MAX_BEND_SEMITONES, MAX_VIBRATO_DEPTH_CENTS,
    MAX_VIBRATO_RATE_HZ, MIN_BEND_SEMITONES, MIN_VIBRATO_RATE_HZ, NATURAL_HARMONIC_FRETS,
    SlideKind, evaluate_bend_semitones,
};
pub use chord_library::{
    BarreSpan, CagedShape, ChordQuality, GuitarChordVoicing, chord_quality_from_symbol,
    factory_chord_voicings, find_voicings_by_root, find_voicings_by_symbol,
    find_voicings_for_string_count,
};
pub use fretboard::{
    EnharmonicSpelling, FretboardCell, FretboardMatrix, ScaleType, midi_note_name,
    pitch_class_name, scale_degree_label,
};
pub use persistence::{
    GuitarTabStudioProjectState, decode_guitar_tab_state_json, encode_guitar_tab_state_json,
    load_guitar_tab_state, save_guitar_tab_state,
};
pub use tuning::{FretPosition, GuitarTuningPreset, InstrumentStringKind, StringTuningProfile};
