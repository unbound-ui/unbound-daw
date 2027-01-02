use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_MAPPED_CHANNELS: usize = 32;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginBusFormat {
    Vst3,
    Au,
    Clap,
}

impl PluginBusFormat {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Vst3 => "VST3",
            Self::Au => "AudioUnit",
            Self::Clap => "CLAP",
        }
    }

    pub fn supported_positions(self) -> &'static [SpeakerPosition] {
        match self {
            Self::Vst3 => &VST3_SUPPORTED_ORDER,
            Self::Au => &AU_SUPPORTED_ORDER,
            Self::Clap => &CLAP_SUPPORTED_ORDER,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelOrderStandard {
    Smpte,
    Film,
    Dts,
}

impl ChannelOrderStandard {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Smpte => "SMPTE",
            Self::Film => "Film",
            Self::Dts => "DTS",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerPosition {
    Mono,
    Left,
    Right,
    Center,
    Lfe,
    LeftSurround,
    RightSurround,
    LeftFrontCenter,
    RightFrontCenter,
    BackCenter,
    SideLeft,
    SideRight,
    TopCenter,
    TopFrontLeft,
    TopFrontCenter,
    TopFrontRight,
    TopRearLeft,
    TopRearCenter,
    TopRearRight,
    Lfe2,
    LeftWide,
    RightWide,
    TopSideLeft,
    TopSideRight,
    BottomFrontLeft,
    BottomFrontCenter,
    BottomFrontRight,
}

impl SpeakerPosition {
    pub fn short_label(self) -> &'static str {
        match self {
            Self::Mono => "M",
            Self::Left => "L",
            Self::Right => "R",
            Self::Center => "C",
            Self::Lfe => "LFE",
            Self::LeftSurround => "Ls",
            Self::RightSurround => "Rs",
            Self::LeftFrontCenter => "Lc",
            Self::RightFrontCenter => "Rc",
            Self::BackCenter => "Cs",
            Self::SideLeft => "Sl",
            Self::SideRight => "Sr",
            Self::TopCenter => "Tc",
            Self::TopFrontLeft => "Tfl",
            Self::TopFrontCenter => "Tfc",
            Self::TopFrontRight => "Tfr",
            Self::TopRearLeft => "Trl",
            Self::TopRearCenter => "Trc",
            Self::TopRearRight => "Trr",
            Self::Lfe2 => "LFE2",
            Self::LeftWide => "Lw",
            Self::RightWide => "Rw",
            Self::TopSideLeft => "Tsl",
            Self::TopSideRight => "Tsr",
            Self::BottomFrontLeft => "Bfl",
            Self::BottomFrontCenter => "Bfc",
            Self::BottomFrontRight => "Bfr",
        }
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Left => "左前置",
            Self::Right => "右前置",
            Self::Center => "中置",
            Self::Lfe => "低频效果",
            Self::LeftSurround => "左后环绕",
            Self::RightSurround => "右后环绕",
            Self::LeftFrontCenter => "左前中置",
            Self::RightFrontCenter => "右前中置",
            Self::BackCenter => "后中置",
            Self::SideLeft => "左侧环绕",
            Self::SideRight => "右侧环绕",
            Self::TopCenter => "顶部中置",
            Self::TopFrontLeft => "顶前左",
            Self::TopFrontCenter => "顶前中",
            Self::TopFrontRight => "顶前右",
            Self::TopRearLeft => "顶后左",
            Self::TopRearCenter => "顶后中",
            Self::TopRearRight => "顶后右",
            Self::Lfe2 => "第二低频效果",
            Self::LeftWide => "左宽前置",
            Self::RightWide => "右宽前置",
            Self::TopSideLeft => "顶侧左",
            Self::TopSideRight => "顶侧右",
            Self::BottomFrontLeft => "底前左",
            Self::BottomFrontCenter => "底前中",
            Self::BottomFrontRight => "底前右",
        }
    }

    pub fn bit_in_format(self, format: PluginBusFormat) -> Option<u64> {
        match format {
            PluginBusFormat::Vst3 => vst3_bit(self),
            PluginBusFormat::Au => au_bit(self),
            PluginBusFormat::Clap => clap_bit(self),
        }
    }

    pub fn from_bit_in_format(format: PluginBusFormat, bit_index: u32) -> Option<Self> {
        if bit_index >= 64 {
            return None;
        }
        let single_bit = 1_u64 << bit_index;
        match format {
            PluginBusFormat::Vst3 => vst3_from_bit(single_bit),
            PluginBusFormat::Au => au_from_bit(single_bit),
            PluginBusFormat::Clap => clap_from_bit(single_bit),
        }
    }
}

const VST3_SUPPORTED_ORDER: [SpeakerPosition; 27] = [
    SpeakerPosition::Left,
    SpeakerPosition::Right,
    SpeakerPosition::Center,
    SpeakerPosition::Lfe,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
    SpeakerPosition::LeftFrontCenter,
    SpeakerPosition::RightFrontCenter,
    SpeakerPosition::BackCenter,
    SpeakerPosition::SideLeft,
    SpeakerPosition::SideRight,
    SpeakerPosition::TopCenter,
    SpeakerPosition::TopFrontLeft,
    SpeakerPosition::TopFrontCenter,
    SpeakerPosition::TopFrontRight,
    SpeakerPosition::TopRearLeft,
    SpeakerPosition::TopRearCenter,
    SpeakerPosition::TopRearRight,
    SpeakerPosition::Lfe2,
    SpeakerPosition::Mono,
    SpeakerPosition::LeftWide,
    SpeakerPosition::RightWide,
    SpeakerPosition::TopSideLeft,
    SpeakerPosition::TopSideRight,
    SpeakerPosition::BottomFrontLeft,
    SpeakerPosition::BottomFrontCenter,
    SpeakerPosition::BottomFrontRight,
];

const AU_SUPPORTED_ORDER: [SpeakerPosition; 19] = [
    SpeakerPosition::Left,
    SpeakerPosition::Right,
    SpeakerPosition::Center,
    SpeakerPosition::Lfe,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
    SpeakerPosition::LeftFrontCenter,
    SpeakerPosition::RightFrontCenter,
    SpeakerPosition::BackCenter,
    SpeakerPosition::SideLeft,
    SpeakerPosition::SideRight,
    SpeakerPosition::TopCenter,
    SpeakerPosition::TopFrontLeft,
    SpeakerPosition::TopFrontCenter,
    SpeakerPosition::TopFrontRight,
    SpeakerPosition::TopRearLeft,
    SpeakerPosition::TopRearCenter,
    SpeakerPosition::TopRearRight,
    SpeakerPosition::Mono,
];

const CLAP_SUPPORTED_ORDER: [SpeakerPosition; 22] = [
    SpeakerPosition::Left,
    SpeakerPosition::Right,
    SpeakerPosition::Center,
    SpeakerPosition::Lfe,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
    SpeakerPosition::LeftFrontCenter,
    SpeakerPosition::RightFrontCenter,
    SpeakerPosition::BackCenter,
    SpeakerPosition::SideLeft,
    SpeakerPosition::SideRight,
    SpeakerPosition::TopCenter,
    SpeakerPosition::TopFrontLeft,
    SpeakerPosition::TopFrontCenter,
    SpeakerPosition::TopFrontRight,
    SpeakerPosition::TopRearLeft,
    SpeakerPosition::TopRearCenter,
    SpeakerPosition::TopRearRight,
    SpeakerPosition::TopSideLeft,
    SpeakerPosition::TopSideRight,
    SpeakerPosition::LeftWide,
    SpeakerPosition::RightWide,
];

fn vst3_bit(pos: SpeakerPosition) -> Option<u64> {
    let shift = match pos {
        SpeakerPosition::Left => 0,
        SpeakerPosition::Right => 1,
        SpeakerPosition::Center => 2,
        SpeakerPosition::Lfe => 3,
        SpeakerPosition::LeftSurround => 4,
        SpeakerPosition::RightSurround => 5,
        SpeakerPosition::LeftFrontCenter => 6,
        SpeakerPosition::RightFrontCenter => 7,
        SpeakerPosition::BackCenter => 8,
        SpeakerPosition::SideLeft => 9,
        SpeakerPosition::SideRight => 10,
        SpeakerPosition::TopCenter => 11,
        SpeakerPosition::TopFrontLeft => 12,
        SpeakerPosition::TopFrontCenter => 13,
        SpeakerPosition::TopFrontRight => 14,
        SpeakerPosition::TopRearLeft => 15,
        SpeakerPosition::TopRearCenter => 16,
        SpeakerPosition::TopRearRight => 17,
        SpeakerPosition::Lfe2 => 18,
        SpeakerPosition::Mono => 19,
        SpeakerPosition::LeftWide => 21,
        SpeakerPosition::RightWide => 22,
        SpeakerPosition::TopSideLeft => 26,
        SpeakerPosition::TopSideRight => 27,
        SpeakerPosition::BottomFrontLeft => 28,
        SpeakerPosition::BottomFrontCenter => 29,
        SpeakerPosition::BottomFrontRight => 30,
    };
    Some(1_u64 << shift)
}

fn au_bit(pos: SpeakerPosition) -> Option<u64> {
    let shift = match pos {
        SpeakerPosition::Left => 0,
        SpeakerPosition::Right => 1,
        SpeakerPosition::Center => 2,
        SpeakerPosition::Lfe => 3,
        SpeakerPosition::LeftSurround => 4,
        SpeakerPosition::RightSurround => 5,
        SpeakerPosition::LeftFrontCenter => 6,
        SpeakerPosition::RightFrontCenter => 7,
        SpeakerPosition::BackCenter => 8,
        SpeakerPosition::SideLeft => 9,
        SpeakerPosition::SideRight => 10,
        SpeakerPosition::TopCenter => 11,
        SpeakerPosition::TopFrontLeft => 12,
        SpeakerPosition::TopFrontCenter => 13,
        SpeakerPosition::TopFrontRight => 14,
        SpeakerPosition::TopRearLeft => 15,
        SpeakerPosition::TopRearCenter => 16,
        SpeakerPosition::TopRearRight => 17,
        SpeakerPosition::Mono => 18,
        SpeakerPosition::Lfe2
        | SpeakerPosition::LeftWide
        | SpeakerPosition::RightWide
        | SpeakerPosition::TopSideLeft
        | SpeakerPosition::TopSideRight
        | SpeakerPosition::BottomFrontLeft
        | SpeakerPosition::BottomFrontCenter
        | SpeakerPosition::BottomFrontRight => return None,
    };
    Some(1_u64 << shift)
}

fn clap_bit(pos: SpeakerPosition) -> Option<u64> {
    let shift = match pos {
        SpeakerPosition::Left => 0,
        SpeakerPosition::Right => 1,
        SpeakerPosition::Center => 2,
        SpeakerPosition::Lfe => 3,
        SpeakerPosition::LeftSurround => 4,
        SpeakerPosition::RightSurround => 5,
        SpeakerPosition::LeftFrontCenter => 6,
        SpeakerPosition::RightFrontCenter => 7,
        SpeakerPosition::BackCenter => 8,
        SpeakerPosition::SideLeft => 9,
        SpeakerPosition::SideRight => 10,
        SpeakerPosition::TopCenter => 11,
        SpeakerPosition::TopFrontLeft => 12,
        SpeakerPosition::TopFrontCenter => 13,
        SpeakerPosition::TopFrontRight => 14,
        SpeakerPosition::TopRearLeft => 15,
        SpeakerPosition::TopRearCenter => 16,
        SpeakerPosition::TopRearRight => 17,
        SpeakerPosition::TopSideLeft => 18,
        SpeakerPosition::TopSideRight => 19,
        SpeakerPosition::LeftWide => 20,
        SpeakerPosition::RightWide => 21,
        SpeakerPosition::Mono
        | SpeakerPosition::Lfe2
        | SpeakerPosition::BottomFrontLeft
        | SpeakerPosition::BottomFrontCenter
        | SpeakerPosition::BottomFrontRight => return None,
    };
    Some(1_u64 << shift)
}

fn vst3_from_bit(single_bit: u64) -> Option<SpeakerPosition> {
    let mut i = 0_usize;
    while i < VST3_SUPPORTED_ORDER.len() {
        let pos = VST3_SUPPORTED_ORDER[i];
        if vst3_bit(pos) == Some(single_bit) {
            return Some(pos);
        }
        i += 1;
    }
    None
}

fn au_from_bit(single_bit: u64) -> Option<SpeakerPosition> {
    let mut i = 0_usize;
    while i < AU_SUPPORTED_ORDER.len() {
        let pos = AU_SUPPORTED_ORDER[i];
        if au_bit(pos) == Some(single_bit) {
            return Some(pos);
        }
        i += 1;
    }
    None
}

fn clap_from_bit(single_bit: u64) -> Option<SpeakerPosition> {
    let mut i = 0_usize;
    while i < CLAP_SUPPORTED_ORDER.len() {
        let pos = CLAP_SUPPORTED_ORDER[i];
        if clap_bit(pos) == Some(single_bit) {
            return Some(pos);
        }
        i += 1;
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LayoutPreset {
    Mono,
    Stereo,
    Lcr,
    Quad,
    Surround50,
    Surround51,
    Surround61,
    Surround70,
    Surround71,
    Atmos512,
    Atmos514,
    Atmos712,
    Atmos714,
}

const PRESET_MONO: [SpeakerPosition; 1] = [SpeakerPosition::Mono];
const PRESET_STEREO: [SpeakerPosition; 2] = [SpeakerPosition::Left, SpeakerPosition::Right];
const PRESET_LCR_SMPTE: [SpeakerPosition; 3] = [
    SpeakerPosition::Left,
    SpeakerPosition::Right,
    SpeakerPosition::Center,
];
const PRESET_LCR_FILM: [SpeakerPosition; 3] = [
    SpeakerPosition::Left,
    SpeakerPosition::Center,
    SpeakerPosition::Right,
];
const PRESET_LCR_DTS: [SpeakerPosition; 3] = [
    SpeakerPosition::Center,
    SpeakerPosition::Left,
    SpeakerPosition::Right,
];
const PRESET_QUAD: [SpeakerPosition; 4] = [
    SpeakerPosition::Left,
    SpeakerPosition::Right,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
];
const PRESET_50_SMPTE: [SpeakerPosition; 5] = [
    SpeakerPosition::Left,
    SpeakerPosition::Right,
    SpeakerPosition::Center,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
];
const PRESET_50_FILM: [SpeakerPosition; 5] = [
    SpeakerPosition::Left,
    SpeakerPosition::Center,
    SpeakerPosition::Right,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
];
const PRESET_50_DTS: [SpeakerPosition; 5] = [
    SpeakerPosition::Center,
    SpeakerPosition::Left,
    SpeakerPosition::Right,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
];
const PRESET_51_SMPTE: [SpeakerPosition; 6] = [
    SpeakerPosition::Left,
    SpeakerPosition::Right,
    SpeakerPosition::Center,
    SpeakerPosition::Lfe,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
];
const PRESET_51_FILM: [SpeakerPosition; 6] = [
    SpeakerPosition::Left,
    SpeakerPosition::Center,
    SpeakerPosition::Right,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
    SpeakerPosition::Lfe,
];
const PRESET_51_DTS: [SpeakerPosition; 6] = [
    SpeakerPosition::Center,
    SpeakerPosition::Left,
    SpeakerPosition::Right,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
    SpeakerPosition::Lfe,
];
const PRESET_61_SMPTE: [SpeakerPosition; 7] = [
    SpeakerPosition::Left,
    SpeakerPosition::Right,
    SpeakerPosition::Center,
    SpeakerPosition::Lfe,
    SpeakerPosition::BackCenter,
    SpeakerPosition::SideLeft,
    SpeakerPosition::SideRight,
];
const PRESET_61_FILM: [SpeakerPosition; 7] = [
    SpeakerPosition::Left,
    SpeakerPosition::Center,
    SpeakerPosition::Right,
    SpeakerPosition::SideLeft,
    SpeakerPosition::SideRight,
    SpeakerPosition::BackCenter,
    SpeakerPosition::Lfe,
];
const PRESET_61_DTS: [SpeakerPosition; 7] = [
    SpeakerPosition::Center,
    SpeakerPosition::Left,
    SpeakerPosition::Right,
    SpeakerPosition::SideLeft,
    SpeakerPosition::SideRight,
    SpeakerPosition::BackCenter,
    SpeakerPosition::Lfe,
];
const PRESET_70_SMPTE: [SpeakerPosition; 7] = [
    SpeakerPosition::Left,
    SpeakerPosition::Right,
    SpeakerPosition::Center,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
    SpeakerPosition::SideLeft,
    SpeakerPosition::SideRight,
];
const PRESET_70_FILM: [SpeakerPosition; 7] = [
    SpeakerPosition::Left,
    SpeakerPosition::Center,
    SpeakerPosition::Right,
    SpeakerPosition::SideLeft,
    SpeakerPosition::SideRight,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
];
const PRESET_70_DTS: [SpeakerPosition; 7] = [
    SpeakerPosition::Center,
    SpeakerPosition::Left,
    SpeakerPosition::Right,
    SpeakerPosition::SideLeft,
    SpeakerPosition::SideRight,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
];
const PRESET_71_SMPTE: [SpeakerPosition; 8] = [
    SpeakerPosition::Left,
    SpeakerPosition::Right,
    SpeakerPosition::Center,
    SpeakerPosition::Lfe,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
    SpeakerPosition::SideLeft,
    SpeakerPosition::SideRight,
];
const PRESET_71_FILM: [SpeakerPosition; 8] = [
    SpeakerPosition::Left,
    SpeakerPosition::Center,
    SpeakerPosition::Right,
    SpeakerPosition::SideLeft,
    SpeakerPosition::SideRight,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
    SpeakerPosition::Lfe,
];
const PRESET_71_DTS: [SpeakerPosition; 8] = [
    SpeakerPosition::Center,
    SpeakerPosition::Left,
    SpeakerPosition::Right,
    SpeakerPosition::SideLeft,
    SpeakerPosition::SideRight,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
    SpeakerPosition::Lfe,
];
const PRESET_512_SMPTE: [SpeakerPosition; 8] = [
    SpeakerPosition::Left,
    SpeakerPosition::Right,
    SpeakerPosition::Center,
    SpeakerPosition::Lfe,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
    SpeakerPosition::TopSideLeft,
    SpeakerPosition::TopSideRight,
];
const PRESET_512_FILM: [SpeakerPosition; 8] = [
    SpeakerPosition::Left,
    SpeakerPosition::Center,
    SpeakerPosition::Right,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
    SpeakerPosition::TopSideLeft,
    SpeakerPosition::TopSideRight,
    SpeakerPosition::Lfe,
];
const PRESET_512_DTS: [SpeakerPosition; 8] = [
    SpeakerPosition::Center,
    SpeakerPosition::Left,
    SpeakerPosition::Right,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
    SpeakerPosition::TopSideLeft,
    SpeakerPosition::TopSideRight,
    SpeakerPosition::Lfe,
];
const PRESET_514_SMPTE: [SpeakerPosition; 10] = [
    SpeakerPosition::Left,
    SpeakerPosition::Right,
    SpeakerPosition::Center,
    SpeakerPosition::Lfe,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
    SpeakerPosition::TopFrontLeft,
    SpeakerPosition::TopFrontRight,
    SpeakerPosition::TopRearLeft,
    SpeakerPosition::TopRearRight,
];
const PRESET_514_FILM: [SpeakerPosition; 10] = [
    SpeakerPosition::Left,
    SpeakerPosition::Center,
    SpeakerPosition::Right,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
    SpeakerPosition::TopFrontLeft,
    SpeakerPosition::TopFrontRight,
    SpeakerPosition::TopRearLeft,
    SpeakerPosition::TopRearRight,
    SpeakerPosition::Lfe,
];
const PRESET_514_DTS: [SpeakerPosition; 10] = [
    SpeakerPosition::Center,
    SpeakerPosition::Left,
    SpeakerPosition::Right,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
    SpeakerPosition::TopFrontLeft,
    SpeakerPosition::TopFrontRight,
    SpeakerPosition::TopRearLeft,
    SpeakerPosition::TopRearRight,
    SpeakerPosition::Lfe,
];
const PRESET_712_SMPTE: [SpeakerPosition; 10] = [
    SpeakerPosition::Left,
    SpeakerPosition::Right,
    SpeakerPosition::Center,
    SpeakerPosition::Lfe,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
    SpeakerPosition::SideLeft,
    SpeakerPosition::SideRight,
    SpeakerPosition::TopSideLeft,
    SpeakerPosition::TopSideRight,
];
const PRESET_712_FILM: [SpeakerPosition; 10] = [
    SpeakerPosition::Left,
    SpeakerPosition::Center,
    SpeakerPosition::Right,
    SpeakerPosition::SideLeft,
    SpeakerPosition::SideRight,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
    SpeakerPosition::TopSideLeft,
    SpeakerPosition::TopSideRight,
    SpeakerPosition::Lfe,
];
const PRESET_712_DTS: [SpeakerPosition; 10] = [
    SpeakerPosition::Center,
    SpeakerPosition::Left,
    SpeakerPosition::Right,
    SpeakerPosition::SideLeft,
    SpeakerPosition::SideRight,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
    SpeakerPosition::TopSideLeft,
    SpeakerPosition::TopSideRight,
    SpeakerPosition::Lfe,
];
const PRESET_714_SMPTE: [SpeakerPosition; 12] = [
    SpeakerPosition::Left,
    SpeakerPosition::Right,
    SpeakerPosition::Center,
    SpeakerPosition::Lfe,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
    SpeakerPosition::SideLeft,
    SpeakerPosition::SideRight,
    SpeakerPosition::TopFrontLeft,
    SpeakerPosition::TopFrontRight,
    SpeakerPosition::TopRearLeft,
    SpeakerPosition::TopRearRight,
];
const PRESET_714_FILM: [SpeakerPosition; 12] = [
    SpeakerPosition::Left,
    SpeakerPosition::Center,
    SpeakerPosition::Right,
    SpeakerPosition::SideLeft,
    SpeakerPosition::SideRight,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
    SpeakerPosition::TopFrontLeft,
    SpeakerPosition::TopFrontRight,
    SpeakerPosition::TopRearLeft,
    SpeakerPosition::TopRearRight,
    SpeakerPosition::Lfe,
];
const PRESET_714_DTS: [SpeakerPosition; 12] = [
    SpeakerPosition::Center,
    SpeakerPosition::Left,
    SpeakerPosition::Right,
    SpeakerPosition::SideLeft,
    SpeakerPosition::SideRight,
    SpeakerPosition::LeftSurround,
    SpeakerPosition::RightSurround,
    SpeakerPosition::TopFrontLeft,
    SpeakerPosition::TopFrontRight,
    SpeakerPosition::TopRearLeft,
    SpeakerPosition::TopRearRight,
    SpeakerPosition::Lfe,
];

impl LayoutPreset {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道 1.0",
            Self::Stereo => "立体声 2.0",
            Self::Lcr => "左中右 3.0",
            Self::Quad => "四声道 4.0",
            Self::Surround50 => "环绕 5.0",
            Self::Surround51 => "环绕 5.1",
            Self::Surround61 => "环绕 6.1",
            Self::Surround70 => "环绕 7.0",
            Self::Surround71 => "环绕 7.1",
            Self::Atmos512 => "全景声 5.1.2",
            Self::Atmos514 => "全景声 5.1.4",
            Self::Atmos712 => "全景声 7.1.2",
            Self::Atmos714 => "全景声 7.1.4",
        }
    }

    pub fn channel_order(self, order: ChannelOrderStandard) -> &'static [SpeakerPosition] {
        match (self, order) {
            (Self::Mono, _) => &PRESET_MONO,
            (Self::Stereo, _) => &PRESET_STEREO,
            (Self::Lcr, ChannelOrderStandard::Smpte) => &PRESET_LCR_SMPTE,
            (Self::Lcr, ChannelOrderStandard::Film) => &PRESET_LCR_FILM,
            (Self::Lcr, ChannelOrderStandard::Dts) => &PRESET_LCR_DTS,
            (Self::Quad, _) => &PRESET_QUAD,
            (Self::Surround50, ChannelOrderStandard::Smpte) => &PRESET_50_SMPTE,
            (Self::Surround50, ChannelOrderStandard::Film) => &PRESET_50_FILM,
            (Self::Surround50, ChannelOrderStandard::Dts) => &PRESET_50_DTS,
            (Self::Surround51, ChannelOrderStandard::Smpte) => &PRESET_51_SMPTE,
            (Self::Surround51, ChannelOrderStandard::Film) => &PRESET_51_FILM,
            (Self::Surround51, ChannelOrderStandard::Dts) => &PRESET_51_DTS,
            (Self::Surround61, ChannelOrderStandard::Smpte) => &PRESET_61_SMPTE,
            (Self::Surround61, ChannelOrderStandard::Film) => &PRESET_61_FILM,
            (Self::Surround61, ChannelOrderStandard::Dts) => &PRESET_61_DTS,
            (Self::Surround70, ChannelOrderStandard::Smpte) => &PRESET_70_SMPTE,
            (Self::Surround70, ChannelOrderStandard::Film) => &PRESET_70_FILM,
            (Self::Surround70, ChannelOrderStandard::Dts) => &PRESET_70_DTS,
            (Self::Surround71, ChannelOrderStandard::Smpte) => &PRESET_71_SMPTE,
            (Self::Surround71, ChannelOrderStandard::Film) => &PRESET_71_FILM,
            (Self::Surround71, ChannelOrderStandard::Dts) => &PRESET_71_DTS,
            (Self::Atmos512, ChannelOrderStandard::Smpte) => &PRESET_512_SMPTE,
            (Self::Atmos512, ChannelOrderStandard::Film) => &PRESET_512_FILM,
            (Self::Atmos512, ChannelOrderStandard::Dts) => &PRESET_512_DTS,
            (Self::Atmos514, ChannelOrderStandard::Smpte) => &PRESET_514_SMPTE,
            (Self::Atmos514, ChannelOrderStandard::Film) => &PRESET_514_FILM,
            (Self::Atmos514, ChannelOrderStandard::Dts) => &PRESET_514_DTS,
            (Self::Atmos712, ChannelOrderStandard::Smpte) => &PRESET_712_SMPTE,
            (Self::Atmos712, ChannelOrderStandard::Film) => &PRESET_712_FILM,
            (Self::Atmos712, ChannelOrderStandard::Dts) => &PRESET_712_DTS,
            (Self::Atmos714, ChannelOrderStandard::Smpte) => &PRESET_714_SMPTE,
            (Self::Atmos714, ChannelOrderStandard::Film) => &PRESET_714_FILM,
            (Self::Atmos714, ChannelOrderStandard::Dts) => &PRESET_714_DTS,
        }
    }

    pub fn channel_count(self) -> usize {
        self.channel_order(ChannelOrderStandard::Smpte).len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MapperError {
    EmptyLayoutName,
    DuplicateLayoutName {
        name: String,
    },
    LayoutNotFound {
        name: String,
    },
    EmptySpeakerList,
    DuplicateSpeaker {
        position: SpeakerPosition,
    },
    TooManyChannels {
        count: usize,
        limit: usize,
    },
    BufferLengthMismatch {
        required: usize,
        actual: usize,
    },
    ChannelSliceCountMismatch {
        required: usize,
        actual: usize,
    },
    InterleavedFrameRemainder {
        total_samples: usize,
        channels: usize,
    },
    InvalidChannelCount {
        channels: usize,
    },
    StrictUnmappableChannel {
        warning: MappingWarning,
    },
}

impl fmt::Display for MapperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLayoutName => write!(f, "扬声器布局名称不能为空"),
            Self::DuplicateLayoutName { name } => write!(f, "扬声器布局名称重复：{}", name),
            Self::LayoutNotFound { name } => write!(f, "未找到扬声器布局：{}", name),
            Self::EmptySpeakerList => write!(f, "扬声器声道列表不能为空"),
            Self::DuplicateSpeaker { position } => {
                write!(
                    f,
                    "扬声器布局中存在重复声道：{}",
                    position.display_name_zh()
                )
            }
            Self::TooManyChannels { count, limit } => {
                write!(f, "声道数超过零拷贝映射表上限：{} > {}", count, limit)
            }
            Self::BufferLengthMismatch { required, actual } => {
                write!(
                    f,
                    "音频缓冲区长度不一致：期望 {}，实际 {}",
                    required, actual
                )
            }
            Self::ChannelSliceCountMismatch { required, actual } => {
                write!(
                    f,
                    "声道切片数量不足：期望至少 {}，实际 {}",
                    required, actual
                )
            }
            Self::InterleavedFrameRemainder {
                total_samples,
                channels,
            } => write!(
                f,
                "交错音频采样总数 {} 不能被声道数 {} 整除",
                total_samples, channels
            ),
            Self::InvalidChannelCount { channels } => {
                write!(f, "无效的声道数量：{}", channels)
            }
            Self::StrictUnmappableChannel { warning } => {
                write!(f, "严格模式下检测到不可映射声道：{}", warning.message_zh)
            }
        }
    }
}

impl std::error::Error for MapperError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WarningKind {
    UnknownSourceBit,
    UnsupportedInTargetFormat,
    MonoCollapsedToCenter,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappingWarning {
    pub kind: WarningKind,
    pub source_format: PluginBusFormat,
    pub target_format: PluginBusFormat,
    pub bit_index: Option<u32>,
    pub position: Option<SpeakerPosition>,
    pub raw_bit_mask: u64,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaskTranslationReport {
    pub source_format: PluginBusFormat,
    pub target_format: PluginBusFormat,
    pub source_mask: u64,
    pub target_mask: u64,
    pub mapped_positions: BTreeSet<SpeakerPosition>,
    pub warnings: Vec<MappingWarning>,
}

impl MaskTranslationReport {
    pub fn is_lossless(&self) -> bool {
        self.warnings.is_empty()
    }

    pub fn source_bit_count(&self) -> usize {
        self.source_mask.count_ones() as usize
    }

    pub fn target_bit_count(&self) -> usize {
        self.target_mask.count_ones() as usize
    }

    pub fn coverage_bps(&self) -> u16 {
        let total = self.source_bit_count();
        if total == 0 {
            return 10_000;
        }
        let mapped = self.mapped_positions.len();
        let bps = (mapped.saturating_mul(10_000)) / total;
        if bps > 10_000 { 10_000 } else { bps as u16 }
    }

    pub fn summary_zh(&self) -> String {
        if self.warnings.is_empty() {
            format!(
                "{} 到 {} 映射无损完成，共 {} 个声道",
                self.source_format.display_name_zh(),
                self.target_format.display_name_zh(),
                self.mapped_positions.len()
            )
        } else {
            format!(
                "{} 到 {} 映射已映射 {} 个声道，存在 {} 条告警",
                self.source_format.display_name_zh(),
                self.target_format.display_name_zh(),
                self.mapped_positions.len(),
                self.warnings.len()
            )
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TranslationPolicy {
    pub allow_mono_to_center_fallback: bool,
    pub strict_reject_unmappable: bool,
}

impl Default for TranslationPolicy {
    fn default() -> Self {
        Self {
            allow_mono_to_center_fallback: false,
            strict_reject_unmappable: false,
        }
    }
}

pub fn encode_bitmask(
    format: PluginBusFormat,
    positions: &[SpeakerPosition],
) -> Result<(u64, Vec<MappingWarning>), MapperError> {
    if positions.is_empty() {
        return Err(MapperError::EmptySpeakerList);
    }
    let mut seen = BTreeSet::new();
    let mut mask = 0_u64;
    let mut warnings = Vec::new();
    for &pos in positions {
        if !seen.insert(pos) {
            return Err(MapperError::DuplicateSpeaker { position: pos });
        }
        if let Some(bit) = pos.bit_in_format(format) {
            mask |= bit;
        } else {
            warnings.push(MappingWarning {
                kind: WarningKind::UnsupportedInTargetFormat,
                source_format: format,
                target_format: format,
                bit_index: None,
                position: Some(pos),
                raw_bit_mask: 0,
                message_zh: format!(
                    "声道 {} 在 {} 格式位掩码中无对应定义",
                    pos.display_name_zh(),
                    format.display_name_zh()
                ),
            });
        }
    }
    Ok((mask, warnings))
}

pub fn decode_bitmask(
    format: PluginBusFormat,
    mask: u64,
) -> (Vec<SpeakerPosition>, Vec<MappingWarning>) {
    let mut positions = Vec::new();
    let mut warnings = Vec::new();
    let mut remaining = mask;
    while remaining != 0 {
        let bit_index = remaining.trailing_zeros();
        let single_bit = 1_u64 << bit_index;
        remaining &= !single_bit;
        if let Some(pos) = SpeakerPosition::from_bit_in_format(format, bit_index) {
            positions.push(pos);
        } else {
            warnings.push(MappingWarning {
                kind: WarningKind::UnknownSourceBit,
                source_format: format,
                target_format: format,
                bit_index: Some(bit_index),
                position: None,
                raw_bit_mask: single_bit,
                message_zh: format!(
                    "{} 格式存在未知扬声器位索引 {}（掩码 {:#x}）",
                    format.display_name_zh(),
                    bit_index,
                    single_bit
                ),
            });
        }
    }
    (positions, warnings)
}

pub fn translate_bitmask(
    source_format: PluginBusFormat,
    target_format: PluginBusFormat,
    source_mask: u64,
    policy: TranslationPolicy,
) -> Result<MaskTranslationReport, MapperError> {
    let mut target_mask = 0_u64;
    let mut mapped_positions = BTreeSet::new();
    let mut warnings = Vec::new();
    let mut remaining = source_mask;
    while remaining != 0 {
        let bit_index = remaining.trailing_zeros();
        let single_bit = 1_u64 << bit_index;
        remaining &= !single_bit;
        let maybe_pos = SpeakerPosition::from_bit_in_format(source_format, bit_index);
        match maybe_pos {
            None => {
                let warning = MappingWarning {
                    kind: WarningKind::UnknownSourceBit,
                    source_format,
                    target_format,
                    bit_index: Some(bit_index),
                    position: None,
                    raw_bit_mask: single_bit,
                    message_zh: format!(
                        "{} 源掩码包含未知位索引 {}，无法映射到 {}",
                        source_format.display_name_zh(),
                        bit_index,
                        target_format.display_name_zh()
                    ),
                };
                if policy.strict_reject_unmappable {
                    return Err(MapperError::StrictUnmappableChannel { warning });
                }
                warnings.push(warning);
            }
            Some(pos) => {
                if let Some(target_bit) = pos.bit_in_format(target_format) {
                    target_mask |= target_bit;
                    mapped_positions.insert(pos);
                } else if pos == SpeakerPosition::Mono
                    && policy.allow_mono_to_center_fallback
                    && let Some(center_bit) = SpeakerPosition::Center.bit_in_format(target_format)
                {
                    target_mask |= center_bit;
                    mapped_positions.insert(SpeakerPosition::Center);
                    warnings.push(MappingWarning {
                        kind: WarningKind::MonoCollapsedToCenter,
                        source_format,
                        target_format,
                        bit_index: Some(bit_index),
                        position: Some(pos),
                        raw_bit_mask: single_bit,
                        message_zh: format!(
                            "{} 单声道位已回退映射为 {} 中置声道",
                            source_format.display_name_zh(),
                            target_format.display_name_zh()
                        ),
                    });
                } else {
                    let warning = MappingWarning {
                        kind: WarningKind::UnsupportedInTargetFormat,
                        source_format,
                        target_format,
                        bit_index: Some(bit_index),
                        position: Some(pos),
                        raw_bit_mask: single_bit,
                        message_zh: format!(
                            "声道 {}（位 {}）无法从 {} 映射到 {}",
                            pos.display_name_zh(),
                            bit_index,
                            source_format.display_name_zh(),
                            target_format.display_name_zh()
                        ),
                    };
                    if policy.strict_reject_unmappable {
                        return Err(MapperError::StrictUnmappableChannel { warning });
                    }
                    warnings.push(warning);
                }
            }
        }
    }
    Ok(MaskTranslationReport {
        source_format,
        target_format,
        source_mask,
        target_mask,
        mapped_positions,
        warnings,
    })
}

pub fn translate_preset_bitmask(
    preset: LayoutPreset,
    source_format: PluginBusFormat,
    target_format: PluginBusFormat,
    policy: TranslationPolicy,
) -> Result<MaskTranslationReport, MapperError> {
    let speakers = preset.channel_order(ChannelOrderStandard::Smpte);
    let (source_mask, _) = encode_bitmask(source_format, speakers)?;
    translate_bitmask(source_format, target_format, source_mask, policy)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZeroCopyChannelMap {
    src_count: usize,
    dst_count: usize,
    src_to_dst: [Option<usize>; MAX_MAPPED_CHANNELS],
    dst_to_src: [Option<usize>; MAX_MAPPED_CHANNELS],
}

impl ZeroCopyChannelMap {
    pub fn from_orders(
        src: &[SpeakerPosition],
        dst: &[SpeakerPosition],
    ) -> Result<Self, MapperError> {
        if src.is_empty() || dst.is_empty() {
            return Err(MapperError::EmptySpeakerList);
        }
        if src.len() > MAX_MAPPED_CHANNELS {
            return Err(MapperError::TooManyChannels {
                count: src.len(),
                limit: MAX_MAPPED_CHANNELS,
            });
        }
        if dst.len() > MAX_MAPPED_CHANNELS {
            return Err(MapperError::TooManyChannels {
                count: dst.len(),
                limit: MAX_MAPPED_CHANNELS,
            });
        }
        let mut src_seen = BTreeSet::new();
        for &pos in src {
            if !src_seen.insert(pos) {
                return Err(MapperError::DuplicateSpeaker { position: pos });
            }
        }
        let mut dst_index_map = BTreeMap::new();
        for (idx, &pos) in dst.iter().enumerate() {
            if dst_index_map.insert(pos, idx).is_some() {
                return Err(MapperError::DuplicateSpeaker { position: pos });
            }
        }
        let mut src_to_dst = [None; MAX_MAPPED_CHANNELS];
        let mut dst_to_src = [None; MAX_MAPPED_CHANNELS];
        for (s_idx, &pos) in src.iter().enumerate() {
            if let Some(&d_idx) = dst_index_map.get(&pos) {
                src_to_dst[s_idx] = Some(d_idx);
                dst_to_src[d_idx] = Some(s_idx);
            }
        }
        Ok(Self {
            src_count: src.len(),
            dst_count: dst.len(),
            src_to_dst,
            dst_to_src,
        })
    }

    pub fn from_preset_standards(
        preset: LayoutPreset,
        src_order: ChannelOrderStandard,
        dst_order: ChannelOrderStandard,
    ) -> Result<Self, MapperError> {
        Self::from_orders(
            preset.channel_order(src_order),
            preset.channel_order(dst_order),
        )
    }

    pub fn src_count(&self) -> usize {
        self.src_count
    }

    pub fn dst_count(&self) -> usize {
        self.dst_count
    }

    pub fn src_to_dst_slice(&self) -> &[Option<usize>] {
        &self.src_to_dst[..self.src_count]
    }

    pub fn dst_to_src_slice(&self) -> &[Option<usize>] {
        &self.dst_to_src[..self.dst_count]
    }

    pub fn map_src_index(&self, src_index: usize) -> Option<usize> {
        if src_index < self.src_count {
            self.src_to_dst[src_index]
        } else {
            None
        }
    }

    pub fn map_dst_index(&self, dst_index: usize) -> Option<usize> {
        if dst_index < self.dst_count {
            self.dst_to_src[dst_index]
        } else {
            None
        }
    }

    pub fn unmapped_src_count(&self) -> usize {
        self.src_to_dst_slice()
            .iter()
            .filter(|item| item.is_none())
            .count()
    }

    pub fn unmapped_dst_count(&self) -> usize {
        self.dst_to_src_slice()
            .iter()
            .filter(|item| item.is_none())
            .count()
    }

    pub fn is_identity(&self) -> bool {
        if self.src_count != self.dst_count {
            return false;
        }
        let mut i = 0_usize;
        while i < self.src_count {
            if self.src_to_dst[i] != Some(i) {
                return false;
            }
            i += 1;
        }
        true
    }

    pub fn is_bijection(&self) -> bool {
        self.src_count == self.dst_count
            && self.unmapped_src_count() == 0
            && self.unmapped_dst_count() == 0
    }

    pub fn inverse(&self) -> Self {
        Self {
            src_count: self.dst_count,
            dst_count: self.src_count,
            src_to_dst: self.dst_to_src,
            dst_to_src: self.src_to_dst,
        }
    }

    pub fn route_planar<T: Copy>(
        &self,
        src: &[&[T]],
        dst: &mut [&mut [T]],
        silence: T,
    ) -> Result<usize, MapperError> {
        if src.len() < self.src_count {
            return Err(MapperError::ChannelSliceCountMismatch {
                required: self.src_count,
                actual: src.len(),
            });
        }
        if dst.len() < self.dst_count {
            return Err(MapperError::ChannelSliceCountMismatch {
                required: self.dst_count,
                actual: dst.len(),
            });
        }
        let frames = dst[0].len();
        for ch in src.iter().take(self.src_count) {
            if ch.len() != frames {
                return Err(MapperError::BufferLengthMismatch {
                    required: frames,
                    actual: ch.len(),
                });
            }
        }
        for ch in dst.iter().take(self.dst_count) {
            if ch.len() != frames {
                return Err(MapperError::BufferLengthMismatch {
                    required: frames,
                    actual: ch.len(),
                });
            }
        }
        let mut copied_channels = 0_usize;
        let mut d_idx = 0_usize;
        while d_idx < self.dst_count {
            if let Some(s_idx) = self.dst_to_src[d_idx] {
                dst[d_idx].copy_from_slice(src[s_idx]);
                copied_channels += 1;
            } else {
                dst[d_idx].fill(silence);
            }
            d_idx += 1;
        }
        Ok(copied_channels)
    }

    pub fn route_interleaved<T: Copy>(
        &self,
        src: &[T],
        dst: &mut [T],
        silence: T,
    ) -> Result<usize, MapperError> {
        if self.src_count == 0 {
            return Err(MapperError::InvalidChannelCount { channels: 0 });
        }
        if self.dst_count == 0 {
            return Err(MapperError::InvalidChannelCount { channels: 0 });
        }
        if !src.len().is_multiple_of(self.src_count) {
            return Err(MapperError::InterleavedFrameRemainder {
                total_samples: src.len(),
                channels: self.src_count,
            });
        }
        if !dst.len().is_multiple_of(self.dst_count) {
            return Err(MapperError::InterleavedFrameRemainder {
                total_samples: dst.len(),
                channels: self.dst_count,
            });
        }
        let src_frames = src.len() / self.src_count;
        let dst_frames = dst.len() / self.dst_count;
        if src_frames != dst_frames {
            return Err(MapperError::BufferLengthMismatch {
                required: src_frames,
                actual: dst_frames,
            });
        }
        let mut frame = 0_usize;
        while frame < src_frames {
            let src_base = frame * self.src_count;
            let dst_base = frame * self.dst_count;
            let mut d_idx = 0_usize;
            while d_idx < self.dst_count {
                dst[dst_base + d_idx] = match self.dst_to_src[d_idx] {
                    Some(s_idx) => src[src_base + s_idx],
                    None => silence,
                };
                d_idx += 1;
            }
            frame += 1;
        }
        Ok(src_frames)
    }

    pub fn checksum_fnv1a64(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv_update_u64(hash, self.src_count as u64);
        hash = fnv_update_u64(hash, self.dst_count as u64);
        let mut i = 0_usize;
        while i < self.src_count {
            let encoded = match self.src_to_dst[i] {
                Some(idx) => idx as u64 + 1,
                None => 0,
            };
            hash = fnv_update_u64(hash, encoded);
            i += 1;
        }
        hash
    }
}

fn fnv_update_u64(mut hash: u64, value: u64) -> u64 {
    let bytes = value.to_le_bytes();
    let mut i = 0_usize;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
        i += 1;
    }
    hash
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangementRecord {
    pub name: String,
    pub order: ChannelOrderStandard,
    pub speakers: Vec<SpeakerPosition>,
    pub format_masks: BTreeMap<PluginBusFormat, u64>,
    pub format_warnings: BTreeMap<PluginBusFormat, Vec<MappingWarning>>,
}

impl ArrangementRecord {
    pub fn mask_for(&self, format: PluginBusFormat) -> Option<u64> {
        self.format_masks.get(&format).copied()
    }

    pub fn warnings_for(&self, format: PluginBusFormat) -> &[MappingWarning] {
        match self.format_warnings.get(&format) {
            Some(list) => list.as_slice(),
            None => &[],
        }
    }

    pub fn is_fully_portable(&self) -> bool {
        self.format_warnings.values().all(|list| list.is_empty())
    }
}

#[derive(Debug, Clone, Default)]
pub struct ArrangementRegistry {
    entries: BTreeMap<String, ArrangementRecord>,
}

impl ArrangementRegistry {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn register_layout(
        &mut self,
        name: &str,
        order: ChannelOrderStandard,
        speakers: &[SpeakerPosition],
    ) -> Result<(), MapperError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(MapperError::EmptyLayoutName);
        }
        if self.entries.contains_key(trimmed) {
            return Err(MapperError::DuplicateLayoutName {
                name: trimmed.to_string(),
            });
        }
        if speakers.is_empty() {
            return Err(MapperError::EmptySpeakerList);
        }
        if speakers.len() > MAX_MAPPED_CHANNELS {
            return Err(MapperError::TooManyChannels {
                count: speakers.len(),
                limit: MAX_MAPPED_CHANNELS,
            });
        }
        let formats = [
            PluginBusFormat::Vst3,
            PluginBusFormat::Au,
            PluginBusFormat::Clap,
        ];
        let mut format_masks = BTreeMap::new();
        let mut format_warnings = BTreeMap::new();
        for format in formats {
            let (mask, warnings) = encode_bitmask(format, speakers)?;
            format_masks.insert(format, mask);
            if !warnings.is_empty() {
                format_warnings.insert(format, warnings);
            }
        }
        let record = ArrangementRecord {
            name: trimmed.to_string(),
            order,
            speakers: speakers.to_vec(),
            format_masks,
            format_warnings,
        };
        self.entries.insert(trimmed.to_string(), record);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Option<&ArrangementRecord> {
        self.entries.get(name.trim())
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn build_zero_copy_map(
        &self,
        src_name: &str,
        dst_name: &str,
    ) -> Result<ZeroCopyChannelMap, MapperError> {
        let src = self
            .get(src_name)
            .ok_or_else(|| MapperError::LayoutNotFound {
                name: src_name.trim().to_string(),
            })?;
        let dst = self
            .get(dst_name)
            .ok_or_else(|| MapperError::LayoutNotFound {
                name: dst_name.trim().to_string(),
            })?;
        ZeroCopyChannelMap::from_orders(&src.speakers, &dst.speakers)
    }

    pub fn audit_roundtrip(
        &self,
        name: &str,
        source_format: PluginBusFormat,
        intermediate_format: PluginBusFormat,
        policy: TranslationPolicy,
    ) -> Result<bool, MapperError> {
        let record = self.get(name).ok_or_else(|| MapperError::LayoutNotFound {
            name: name.trim().to_string(),
        })?;
        let original_mask = match record.mask_for(source_format) {
            Some(mask) => mask,
            None => 0,
        };
        let forward = translate_bitmask(source_format, intermediate_format, original_mask, policy)?;
        let backward = translate_bitmask(
            intermediate_format,
            source_format,
            forward.target_mask,
            policy,
        )?;
        Ok(
            backward.target_mask == original_mask
                && forward.is_lossless()
                && backward.is_lossless(),
        )
    }

    pub fn portable_layout_names(&self) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        for (key, record) in &self.entries {
            if record.is_fully_portable() {
                names.insert(key.clone());
            }
        }
        names
    }
}

#[cfg(test)]
mod tests;
