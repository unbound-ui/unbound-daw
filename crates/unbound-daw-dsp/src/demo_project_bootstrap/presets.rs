use thiserror::Error;

use super::synth_stems::DemoVoiceKind;
use super::{DEMO_BOOTSTRAP_MAX_TRACKS, DemoBootstrapSpec, DemoProjectId};

pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 192_000;
pub const MIN_BPM_MILLI: u32 = 40_000;
pub const MAX_BPM_MILLI: u32 = 240_000;
pub const MAX_TOTAL_BARS: u16 = 256;

pub const ALL_DEMO_PROJECT_IDS: [DemoProjectId; 3] = [
    DemoProjectId::SynthwaveCityNight,
    DemoProjectId::LoFiStudyGroove,
    DemoProjectId::AcousticPopSketch,
];

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum DemoBootstrapError {
    #[error("sample rate {0} Hz is outside supported range [8000, 192000]")]
    InvalidSampleRate(u32),
    #[error("bpm_milli {0} is outside supported range [40000, 240000]")]
    InvalidBpmMilli(u32),
    #[error("total_bars {0} is outside supported range [1, 256]")]
    InvalidTotalBars(u16),
    #[error("block_size {0} must be greater than zero")]
    InvalidBlockSize(usize),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DemoTrackPreset {
    pub track_index: usize,
    pub title_zh: &'static str,
    pub voice_kind: DemoVoiceKind,
    pub gain: f32,
    pub pan: f32,
    pub delay_send: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DemoPresetMetadata {
    pub demo_id: DemoProjectId,
    pub title_zh: &'static str,
    pub default_bpm_milli: u32,
    pub track_count: usize,
    pub drive_gain: f32,
    pub delay_time_ratio_beats: f32,
    pub delay_feedback: f32,
    pub tracks: [DemoTrackPreset; DEMO_BOOTSTRAP_MAX_TRACKS],
}

const EMPTY_TRACK: DemoTrackPreset = DemoTrackPreset {
    track_index: 0,
    title_zh: "",
    voice_kind: DemoVoiceKind::Silent,
    gain: 0.0,
    pan: 0.0,
    delay_send: 0.0,
};

const SYNTHWAVE_PRESET: DemoPresetMetadata = DemoPresetMetadata {
    demo_id: DemoProjectId::SynthwaveCityNight,
    title_zh: "霓虹合成器之夜",
    default_bpm_milli: 118_000,
    track_count: 8,
    drive_gain: 4.4,
    delay_time_ratio_beats: 0.75,
    delay_feedback: 0.36,
    tracks: [
        DemoTrackPreset {
            track_index: 0,
            title_zh: "底鼓",
            voice_kind: DemoVoiceKind::Kick,
            gain: 0.36,
            pan: 0.0,
            delay_send: 0.0,
        },
        DemoTrackPreset {
            track_index: 1,
            title_zh: "军鼓噪声包络",
            voice_kind: DemoVoiceKind::Snare,
            gain: 0.22,
            pan: 0.02,
            delay_send: 0.12,
        },
        DemoTrackPreset {
            track_index: 2,
            title_zh: "踩镲",
            voice_kind: DemoVoiceKind::HiHat,
            gain: 0.11,
            pan: 0.22,
            delay_send: 0.05,
        },
        DemoTrackPreset {
            track_index: 3,
            title_zh: "模拟锯齿贝斯",
            voice_kind: DemoVoiceKind::SawBass,
            gain: 0.28,
            pan: 0.0,
            delay_send: 0.04,
        },
        DemoTrackPreset {
            track_index: 4,
            title_zh: "双失谐铺底和弦",
            voice_kind: DemoVoiceKind::DetunedPad,
            gain: 0.24,
            pan: -0.25,
            delay_send: 0.28,
        },
        DemoTrackPreset {
            track_index: 5,
            title_zh: "琶音主音",
            voice_kind: DemoVoiceKind::ArpLead,
            gain: 0.20,
            pan: 0.26,
            delay_send: 0.34,
        },
        DemoTrackPreset {
            track_index: 6,
            title_zh: "立体声延迟氛围",
            voice_kind: DemoVoiceKind::ShimmerAtmo,
            gain: 0.14,
            pan: -0.18,
            delay_send: 0.55,
        },
        DemoTrackPreset {
            track_index: 7,
            title_zh: "母线柔和限幅",
            voice_kind: DemoVoiceKind::MasterLimiterBus,
            gain: 0.0,
            pan: 0.0,
            delay_send: 0.0,
        },
    ],
};

const LOFI_PRESET: DemoPresetMetadata = DemoPresetMetadata {
    demo_id: DemoProjectId::LoFiStudyGroove,
    title_zh: "雨夜松弛节拍",
    default_bpm_milli: 84_000,
    track_count: 6,
    drive_gain: 4.8,
    delay_time_ratio_beats: 0.5,
    delay_feedback: 0.30,
    tracks: [
        DemoTrackPreset {
            track_index: 0,
            title_zh: "柔和底鼓",
            voice_kind: DemoVoiceKind::SoftKick,
            gain: 0.34,
            pan: 0.0,
            delay_send: 0.0,
        },
        DemoTrackPreset {
            track_index: 1,
            title_zh: "木质边击",
            voice_kind: DemoVoiceKind::Rimshot,
            gain: 0.20,
            pan: -0.12,
            delay_send: 0.18,
        },
        DemoTrackPreset {
            track_index: 2,
            title_zh: "电钢和弦",
            voice_kind: DemoVoiceKind::EpChord,
            gain: 0.28,
            pan: -0.16,
            delay_send: 0.25,
        },
        DemoTrackPreset {
            track_index: 3,
            title_zh: "温暖次低音",
            voice_kind: DemoVoiceKind::SubBass,
            gain: 0.30,
            pan: 0.0,
            delay_send: 0.0,
        },
        DemoTrackPreset {
            track_index: 4,
            title_zh: "柔和磁带沙沙纹理",
            voice_kind: DemoVoiceKind::TapeTexture,
            gain: 0.09,
            pan: 0.15,
            delay_send: 0.0,
        },
        DemoTrackPreset {
            track_index: 5,
            title_zh: "旋律独奏",
            voice_kind: DemoVoiceKind::MellowLead,
            gain: 0.22,
            pan: 0.18,
            delay_send: 0.32,
        },
        EMPTY_TRACK,
        EMPTY_TRACK,
    ],
};

const POP_PRESET: DemoPresetMetadata = DemoPresetMetadata {
    demo_id: DemoProjectId::AcousticPopSketch,
    title_zh: "明快流行编曲草图",
    default_bpm_milli: 124_000,
    track_count: 6,
    drive_gain: 4.6,
    delay_time_ratio_beats: 0.5,
    delay_feedback: 0.28,
    tracks: [
        DemoTrackPreset {
            track_index: 0,
            title_zh: "四拍底鼓",
            voice_kind: DemoVoiceKind::Kick,
            gain: 0.35,
            pan: 0.0,
            delay_send: 0.0,
        },
        DemoTrackPreset {
            track_index: 1,
            title_zh: "拍手军鼓",
            voice_kind: DemoVoiceKind::ClapSnare,
            gain: 0.22,
            pan: 0.05,
            delay_send: 0.14,
        },
        DemoTrackPreset {
            track_index: 2,
            title_zh: "拨弦分解和弦",
            voice_kind: DemoVoiceKind::PluckedArp,
            gain: 0.26,
            pan: -0.22,
            delay_send: 0.22,
        },
        DemoTrackPreset {
            track_index: 3,
            title_zh: "弹性贝斯",
            voice_kind: DemoVoiceKind::BouncyBass,
            gain: 0.29,
            pan: 0.0,
            delay_send: 0.0,
        },
        DemoTrackPreset {
            track_index: 4,
            title_zh: "副歌主旋律",
            voice_kind: DemoVoiceKind::ChorusLead,
            gain: 0.24,
            pan: 0.20,
            delay_send: 0.30,
        },
        DemoTrackPreset {
            track_index: 5,
            title_zh: "过渡扫描",
            voice_kind: DemoVoiceKind::TransitionSweep,
            gain: 0.12,
            pan: -0.10,
            delay_send: 0.26,
        },
        EMPTY_TRACK,
        EMPTY_TRACK,
    ],
};

pub const fn demo_preset_metadata(demo_id: DemoProjectId) -> DemoPresetMetadata {
    match demo_id {
        DemoProjectId::SynthwaveCityNight => SYNTHWAVE_PRESET,
        DemoProjectId::LoFiStudyGroove => LOFI_PRESET,
        DemoProjectId::AcousticPopSketch => POP_PRESET,
    }
}

pub const fn default_spec_for_demo(demo_id: DemoProjectId) -> DemoBootstrapSpec {
    let meta = demo_preset_metadata(demo_id);
    let seed = match demo_id {
        DemoProjectId::SynthwaveCityNight => 0x51A0_0001_2026_0986,
        DemoProjectId::LoFiStudyGroove => 0x10F1_0002_2026_0986,
        DemoProjectId::AcousticPopSketch => 0xAC05_0003_2026_0986,
    };
    DemoBootstrapSpec {
        demo_id,
        sample_rate_hz: 48_000,
        bpm_milli: meta.default_bpm_milli,
        total_bars: 4,
        seed,
    }
}

pub const fn validate_spec(spec: DemoBootstrapSpec) -> Result<(), DemoBootstrapError> {
    if spec.sample_rate_hz < MIN_SAMPLE_RATE_HZ || spec.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(DemoBootstrapError::InvalidSampleRate(spec.sample_rate_hz));
    }
    if spec.bpm_milli < MIN_BPM_MILLI || spec.bpm_milli > MAX_BPM_MILLI {
        return Err(DemoBootstrapError::InvalidBpmMilli(spec.bpm_milli));
    }
    if spec.total_bars == 0 || spec.total_bars > MAX_TOTAL_BARS {
        return Err(DemoBootstrapError::InvalidTotalBars(spec.total_bars));
    }
    Ok(())
}
