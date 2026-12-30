use std::collections::{BTreeMap, BTreeSet};

use crate::freeze::TrackFreezeState;
use crate::group_bus::{GroupBusMetadata, validate_group_bus_routing};
use crate::id::{BusId, PatchNodeId, TrackId};
use crate::midi_record::TrackRecordArm;
use crate::model::{BusKind, BusSend, BusTarget, GainDb, MixerBus, Pan, Project, SendTap, Track};
use crate::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchEdge, PatchGraph, PatchNode,
    PortName, PortRef,
};
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::types::{
    CommercialTemplateId, LoudnessScenario, MusicalKey, MusicalScale, NODE_KIND_DRUM_KIT,
    NODE_KIND_FX_COMPRESSOR, NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_FX_REVERB,
    NODE_KIND_FX_SOFT_LIMITER, NODE_KIND_FX_STEREO_CHORUS, NODE_KIND_FX_STEREO_DELAY,
    NODE_KIND_FX_STEREO_IMAGER, NODE_KIND_OUTPUT, NODE_KIND_SYNTH_BASS, NODE_KIND_SYNTH_LEAD,
    NODE_KIND_SYNTH_PAD, NODE_KIND_SYNTH_PLUCK, NODE_KIND_SYNTH_POLY, NODE_KIND_SYNTH_WIND,
    PORT_AUDIO_IN, PORT_AUDIO_OUT, TEMPLATE_STUDIO_META_KEY, TemplateCategory, TemplateStudioError,
    TopologySummary,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommercialTrackSpec {
    pub name: &'static str,
    pub instrument_kind: &'static str,
    pub group_bus_index: usize,
    pub color_index: u8,
    pub gain_db_tenths: i16,
    pub pan_hundredths: i16,
    pub send_reverb_db_tenths: Option<i16>,
    pub send_delay_db_tenths: Option<i16>,
    pub add_track_eq: bool,
    pub add_track_comp: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommercialGroupBusSpec {
    pub name: &'static str,
    pub color_index: u8,
    pub gain_db_tenths: i16,
    pub comp_threshold_db_tenths: i16,
    pub comp_ratio_tenths: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommercialReturnBusSpec {
    pub name: &'static str,
    pub is_delay: bool,
    pub gain_db_tenths: i16,
    pub room_size_hundredths: u16,
    pub pre_delay_ms: u16,
    pub delay_l_ms: u16,
    pub delay_r_ms: u16,
    pub ping_pong: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommercialTemplateDescriptor {
    pub id: CommercialTemplateId,
    pub name: &'static str,
    pub category: TemplateCategory,
    pub summary: &'static str,
    pub default_bpm_milli: u32,
    pub time_sig_numerator: u8,
    pub time_sig_denominator: u8,
    pub musical_key: MusicalKey,
    pub musical_scale: MusicalScale,
    pub loudness_scenario: LoudnessScenario,
    pub tags: &'static [&'static str],
    pub group_buses: &'static [CommercialGroupBusSpec],
    pub return_buses: &'static [CommercialReturnBusSpec],
    pub tracks: &'static [CommercialTrackSpec],
}

const EDM_GROUP_BUSES: &[CommercialGroupBusSpec] = &[
    CommercialGroupBusSpec {
        name: "鼓组编组总线",
        color_index: 0,
        gain_db_tenths: 0,
        comp_threshold_db_tenths: -140,
        comp_ratio_tenths: 35,
    },
    CommercialGroupBusSpec {
        name: "低频贝斯总线",
        color_index: 2,
        gain_db_tenths: -10,
        comp_threshold_db_tenths: -160,
        comp_ratio_tenths: 40,
    },
    CommercialGroupBusSpec {
        name: "合成器主干总线",
        color_index: 4,
        gain_db_tenths: -15,
        comp_threshold_db_tenths: -180,
        comp_ratio_tenths: 25,
    },
];

const EDM_RETURN_BUSES: &[CommercialReturnBusSpec] = &[
    CommercialReturnBusSpec {
        name: "短空间混响发送",
        is_delay: false,
        gain_db_tenths: -60,
        room_size_hundredths: 58,
        pre_delay_ms: 18,
        delay_l_ms: 0,
        delay_r_ms: 0,
        ping_pong: false,
    },
    CommercialReturnBusSpec {
        name: "乒乓节奏延迟发送",
        is_delay: true,
        gain_db_tenths: -75,
        room_size_hundredths: 0,
        pre_delay_ms: 0,
        delay_l_ms: 234,
        delay_r_ms: 351,
        ping_pong: true,
    },
];

const EDM_TRACKS: &[CommercialTrackSpec] = &[
    CommercialTrackSpec {
        name: "四拍核心鼓组",
        instrument_kind: NODE_KIND_DRUM_KIT,
        group_bus_index: 0,
        color_index: 0,
        gain_db_tenths: 0,
        pan_hundredths: 0,
        send_reverb_db_tenths: Some(-180),
        send_delay_db_tenths: None,
        add_track_eq: true,
        add_track_comp: true,
    },
    CommercialTrackSpec {
        name: "击打高频律动",
        instrument_kind: NODE_KIND_SYNTH_PLUCK,
        group_bus_index: 0,
        color_index: 1,
        gain_db_tenths: -35,
        pan_hundredths: 18,
        send_reverb_db_tenths: Some(-140),
        send_delay_db_tenths: Some(-160),
        add_track_eq: true,
        add_track_comp: false,
    },
    CommercialTrackSpec {
        name: "次低频贝斯线",
        instrument_kind: NODE_KIND_SYNTH_BASS,
        group_bus_index: 1,
        color_index: 2,
        gain_db_tenths: -15,
        pan_hundredths: 0,
        send_reverb_db_tenths: None,
        send_delay_db_tenths: None,
        add_track_eq: true,
        add_track_comp: true,
    },
    CommercialTrackSpec {
        name: "副歌主音合成",
        instrument_kind: NODE_KIND_SYNTH_LEAD,
        group_bus_index: 2,
        color_index: 4,
        gain_db_tenths: -25,
        pan_hundredths: 8,
        send_reverb_db_tenths: Some(-110),
        send_delay_db_tenths: Some(-120),
        add_track_eq: true,
        add_track_comp: true,
    },
    CommercialTrackSpec {
        name: "宽广氛围铺底",
        instrument_kind: NODE_KIND_SYNTH_PAD,
        group_bus_index: 2,
        color_index: 7,
        gain_db_tenths: -45,
        pan_hundredths: -12,
        send_reverb_db_tenths: Some(-95),
        send_delay_db_tenths: Some(-150),
        add_track_eq: true,
        add_track_comp: false,
    },
];

const POP_GROUP_BUSES: &[CommercialGroupBusSpec] = &[
    CommercialGroupBusSpec {
        name: "流行鼓组总线",
        color_index: 0,
        gain_db_tenths: 0,
        comp_threshold_db_tenths: -160,
        comp_ratio_tenths: 30,
    },
    CommercialGroupBusSpec {
        name: "电贝斯低频总线",
        color_index: 2,
        gain_db_tenths: -15,
        comp_threshold_db_tenths: -170,
        comp_ratio_tenths: 35,
    },
    CommercialGroupBusSpec {
        name: "和声乐器总线",
        color_index: 5,
        gain_db_tenths: -20,
        comp_threshold_db_tenths: -200,
        comp_ratio_tenths: 20,
    },
    CommercialGroupBusSpec {
        name: "人声主唱总线",
        color_index: 9,
        gain_db_tenths: 0,
        comp_threshold_db_tenths: -180,
        comp_ratio_tenths: 30,
    },
];

const POP_RETURN_BUSES: &[CommercialReturnBusSpec] = &[
    CommercialReturnBusSpec {
        name: "板式人声混响发送",
        is_delay: false,
        gain_db_tenths: -70,
        room_size_hundredths: 64,
        pre_delay_ms: 24,
        delay_l_ms: 0,
        delay_r_ms: 0,
        ping_pong: false,
    },
    CommercialReturnBusSpec {
        name: "大厅空间混响发送",
        is_delay: false,
        gain_db_tenths: -90,
        room_size_hundredths: 82,
        pre_delay_ms: 36,
        delay_l_ms: 0,
        delay_r_ms: 0,
        ping_pong: false,
    },
    CommercialReturnBusSpec {
        name: "立体声节拍延迟发送",
        is_delay: true,
        gain_db_tenths: -85,
        room_size_hundredths: 0,
        pre_delay_ms: 0,
        delay_l_ms: 268,
        delay_r_ms: 402,
        ping_pong: true,
    },
];

const POP_TRACKS: &[CommercialTrackSpec] = &[
    CommercialTrackSpec {
        name: "现代流行鼓组",
        instrument_kind: NODE_KIND_DRUM_KIT,
        group_bus_index: 0,
        color_index: 0,
        gain_db_tenths: 0,
        pan_hundredths: 0,
        send_reverb_db_tenths: Some(-170),
        send_delay_db_tenths: None,
        add_track_eq: true,
        add_track_comp: true,
    },
    CommercialTrackSpec {
        name: "电贝斯律动",
        instrument_kind: NODE_KIND_SYNTH_BASS,
        group_bus_index: 1,
        color_index: 2,
        gain_db_tenths: -15,
        pan_hundredths: 0,
        send_reverb_db_tenths: None,
        send_delay_db_tenths: None,
        add_track_eq: true,
        add_track_comp: true,
    },
    CommercialTrackSpec {
        name: "分解拨弦吉他",
        instrument_kind: NODE_KIND_SYNTH_PLUCK,
        group_bus_index: 2,
        color_index: 5,
        gain_db_tenths: -30,
        pan_hundredths: -24,
        send_reverb_db_tenths: Some(-120),
        send_delay_db_tenths: Some(-150),
        add_track_eq: true,
        add_track_comp: false,
    },
    CommercialTrackSpec {
        name: "温暖钢琴铺底",
        instrument_kind: NODE_KIND_SYNTH_PAD,
        group_bus_index: 2,
        color_index: 6,
        gain_db_tenths: -40,
        pan_hundredths: 20,
        send_reverb_db_tenths: Some(-105),
        send_delay_db_tenths: None,
        add_track_eq: true,
        add_track_comp: false,
    },
    CommercialTrackSpec {
        name: "主唱人声参考轨",
        instrument_kind: NODE_KIND_SYNTH_LEAD,
        group_bus_index: 3,
        color_index: 9,
        gain_db_tenths: -10,
        pan_hundredths: 0,
        send_reverb_db_tenths: Some(-100),
        send_delay_db_tenths: Some(-135),
        add_track_eq: true,
        add_track_comp: true,
    },
    CommercialTrackSpec {
        name: "副歌和声叠录",
        instrument_kind: NODE_KIND_SYNTH_POLY,
        group_bus_index: 3,
        color_index: 10,
        gain_db_tenths: -45,
        pan_hundredths: -16,
        send_reverb_db_tenths: Some(-95),
        send_delay_db_tenths: Some(-145),
        add_track_eq: true,
        add_track_comp: false,
    },
];

const CINEMATIC_GROUP_BUSES: &[CommercialGroupBusSpec] = &[
    CommercialGroupBusSpec {
        name: "弦乐分轨总线",
        color_index: 7,
        gain_db_tenths: -10,
        comp_threshold_db_tenths: -220,
        comp_ratio_tenths: 18,
    },
    CommercialGroupBusSpec {
        name: "管乐主奏分轨总线",
        color_index: 9,
        gain_db_tenths: -10,
        comp_threshold_db_tenths: -200,
        comp_ratio_tenths: 22,
    },
    CommercialGroupBusSpec {
        name: "低频打击分轨总线",
        color_index: 2,
        gain_db_tenths: -5,
        comp_threshold_db_tenths: -160,
        comp_ratio_tenths: 30,
    },
];

const CINEMATIC_RETURN_BUSES: &[CommercialReturnBusSpec] = &[
    CommercialReturnBusSpec {
        name: "音乐厅长混响发送",
        is_delay: false,
        gain_db_tenths: -55,
        room_size_hundredths: 92,
        pre_delay_ms: 45,
        delay_l_ms: 0,
        delay_r_ms: 0,
        ping_pong: false,
    },
    CommercialReturnBusSpec {
        name: "银幕早反射延迟发送",
        is_delay: true,
        gain_db_tenths: -110,
        room_size_hundredths: 0,
        pre_delay_ms: 0,
        delay_l_ms: 190,
        delay_r_ms: 285,
        ping_pong: false,
    },
];

const CINEMATIC_TRACKS: &[CommercialTrackSpec] = &[
    CommercialTrackSpec {
        name: "广角弦乐群组",
        instrument_kind: NODE_KIND_SYNTH_PAD,
        group_bus_index: 0,
        color_index: 7,
        gain_db_tenths: -20,
        pan_hundredths: -15,
        send_reverb_db_tenths: Some(-75),
        send_delay_db_tenths: Some(-160),
        add_track_eq: true,
        add_track_comp: false,
    },
    CommercialTrackSpec {
        name: "竖琴钟琴点缀",
        instrument_kind: NODE_KIND_SYNTH_PLUCK,
        group_bus_index: 0,
        color_index: 11,
        gain_db_tenths: -35,
        pan_hundredths: 28,
        send_reverb_db_tenths: Some(-85),
        send_delay_db_tenths: Some(-135),
        add_track_eq: true,
        add_track_comp: false,
    },
    CommercialTrackSpec {
        name: "木管铜管主题",
        instrument_kind: NODE_KIND_SYNTH_WIND,
        group_bus_index: 1,
        color_index: 9,
        gain_db_tenths: -15,
        pan_hundredths: 6,
        send_reverb_db_tenths: Some(-80),
        send_delay_db_tenths: Some(-155),
        add_track_eq: true,
        add_track_comp: true,
    },
    CommercialTrackSpec {
        name: "次低频大提琴铺垫",
        instrument_kind: NODE_KIND_SYNTH_BASS,
        group_bus_index: 2,
        color_index: 2,
        gain_db_tenths: -15,
        pan_hundredths: 0,
        send_reverb_db_tenths: Some(-130),
        send_delay_db_tenths: None,
        add_track_eq: true,
        add_track_comp: true,
    },
    CommercialTrackSpec {
        name: "史诗定音鼓冲击",
        instrument_kind: NODE_KIND_DRUM_KIT,
        group_bus_index: 2,
        color_index: 1,
        gain_db_tenths: -10,
        pan_hundredths: 0,
        send_reverb_db_tenths: Some(-100),
        send_delay_db_tenths: None,
        add_track_eq: true,
        add_track_comp: true,
    },
];

const PODCAST_GROUP_BUSES: &[CommercialGroupBusSpec] = &[
    CommercialGroupBusSpec {
        name: "人声对话总线",
        color_index: 8,
        gain_db_tenths: 0,
        comp_threshold_db_tenths: -190,
        comp_ratio_tenths: 32,
    },
    CommercialGroupBusSpec {
        name: "伴奏音乐总线",
        color_index: 4,
        gain_db_tenths: -45,
        comp_threshold_db_tenths: -220,
        comp_ratio_tenths: 22,
    },
];

const PODCAST_RETURN_BUSES: &[CommercialReturnBusSpec] = &[
    CommercialReturnBusSpec {
        name: "人声贴唱短混响发送",
        is_delay: false,
        gain_db_tenths: -95,
        room_size_hundredths: 48,
        pre_delay_ms: 20,
        delay_l_ms: 0,
        delay_r_ms: 0,
        ping_pong: false,
    },
    CommercialReturnBusSpec {
        name: "氛围回声延迟发送",
        is_delay: true,
        gain_db_tenths: -120,
        room_size_hundredths: 0,
        pre_delay_ms: 0,
        delay_l_ms: 310,
        delay_r_ms: 310,
        ping_pong: false,
    },
];

const PODCAST_TRACKS: &[CommercialTrackSpec] = &[
    CommercialTrackSpec {
        name: "主播人声轨",
        instrument_kind: NODE_KIND_SYNTH_WIND,
        group_bus_index: 0,
        color_index: 8,
        gain_db_tenths: 0,
        pan_hundredths: 0,
        send_reverb_db_tenths: Some(-160),
        send_delay_db_tenths: None,
        add_track_eq: true,
        add_track_comp: true,
    },
    CommercialTrackSpec {
        name: "嘉宾贴唱人声轨",
        instrument_kind: NODE_KIND_SYNTH_LEAD,
        group_bus_index: 0,
        color_index: 9,
        gain_db_tenths: -5,
        pan_hundredths: 0,
        send_reverb_db_tenths: Some(-140),
        send_delay_db_tenths: Some(-180),
        add_track_eq: true,
        add_track_comp: true,
    },
    CommercialTrackSpec {
        name: "片头音乐伴奏",
        instrument_kind: NODE_KIND_SYNTH_POLY,
        group_bus_index: 1,
        color_index: 4,
        gain_db_tenths: -40,
        pan_hundredths: 0,
        send_reverb_db_tenths: Some(-120),
        send_delay_db_tenths: Some(-165),
        add_track_eq: true,
        add_track_comp: false,
    },
    CommercialTrackSpec {
        name: "舒缓垫乐铺底",
        instrument_kind: NODE_KIND_SYNTH_PAD,
        group_bus_index: 1,
        color_index: 6,
        gain_db_tenths: -55,
        pan_hundredths: 0,
        send_reverb_db_tenths: Some(-110),
        send_delay_db_tenths: None,
        add_track_eq: true,
        add_track_comp: false,
    },
];

const COMMERCIAL_CATALOG: [CommercialTemplateDescriptor; 4] = [
    CommercialTemplateDescriptor {
        id: CommercialTemplateId::EdmFullBus,
        name: "电子舞曲全总线",
        category: TemplateCategory::Electronic,
        summary: "预置鼓组、低频贝斯与合成器三大编组总线、短混响与乒乓延迟发送总线，以及舞池动态母带保护链。",
        default_bpm_milli: 128_000,
        time_sig_numerator: 4,
        time_sig_denominator: 4,
        musical_key: MusicalKey::F,
        musical_scale: MusicalScale::Minor,
        loudness_scenario: LoudnessScenario::Club,
        tags: &["电子舞曲", "全总线", "舞池", "编混一体"],
        group_buses: EDM_GROUP_BUSES,
        return_buses: EDM_RETURN_BUSES,
        tracks: EDM_TRACKS,
    },
    CommercialTemplateDescriptor {
        id: CommercialTemplateId::ModernPopHybrid,
        name: "现代流行编混一体",
        category: TemplateCategory::Pop,
        summary: "覆盖鼓组、贝斯、和声乐器与人声主唱四组编组总线，搭配板式/大厅双混响与立体声延迟返送架构。",
        default_bpm_milli: 112_000,
        time_sig_numerator: 4,
        time_sig_denominator: 4,
        musical_key: MusicalKey::G,
        musical_scale: MusicalScale::Major,
        loudness_scenario: LoudnessScenario::Streaming,
        tags: &["现代流行", "人声", "编混一体", "流媒体"],
        group_buses: POP_GROUP_BUSES,
        return_buses: POP_RETURN_BUSES,
        tracks: POP_TRACKS,
    },
    CommercialTemplateDescriptor {
        id: CommercialTemplateId::CinematicOrchestralStems,
        name: "影视管弦分轨总线",
        category: TemplateCategory::Cinematic,
        summary: "按弦乐、管乐与低频打击拆分影视分轨编组，搭配音乐厅长混响与早反射延迟，保留宽广动态余量。",
        default_bpm_milli: 78_000,
        time_sig_numerator: 3,
        time_sig_denominator: 4,
        musical_key: MusicalKey::D,
        musical_scale: MusicalScale::Minor,
        loudness_scenario: LoudnessScenario::Cinematic,
        tags: &["影视配乐", "管弦分轨", "三拍", "大动态"],
        group_buses: CINEMATIC_GROUP_BUSES,
        return_buses: CINEMATIC_RETURN_BUSES,
        tracks: CINEMATIC_TRACKS,
    },
    CommercialTemplateDescriptor {
        id: CommercialTemplateId::PodcastVocalProduction,
        name: "播客/人声贴唱工程",
        category: TemplateCategory::PodcastVocal,
        summary: "分离人声对话与伴奏音乐双编组总线，预置人声清晰度均衡压缩、润色短混响与广播响度母带保护链。",
        default_bpm_milli: 96_000,
        time_sig_numerator: 4,
        time_sig_denominator: 4,
        musical_key: MusicalKey::C,
        musical_scale: MusicalScale::Major,
        loudness_scenario: LoudnessScenario::Broadcast,
        tags: &["播客", "人声贴唱", "广播响度", "清晰度"],
        group_buses: PODCAST_GROUP_BUSES,
        return_buses: PODCAST_RETURN_BUSES,
        tracks: PODCAST_TRACKS,
    },
];

pub fn commercial_template_catalog() -> &'static [CommercialTemplateDescriptor] {
    &COMMERCIAL_CATALOG
}

pub fn commercial_template_descriptor(
    id: CommercialTemplateId,
) -> &'static CommercialTemplateDescriptor {
    COMMERCIAL_CATALOG
        .iter()
        .find(|item| item.id == id)
        .unwrap_or(&COMMERCIAL_CATALOG[0])
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct CommercialBuildOptions<'a> {
    pub project_name: &'a str,
    pub bpm_milli: u32,
    pub time_sig_numerator: u8,
    pub time_sig_denominator: u8,
    pub musical_key: MusicalKey,
    pub musical_scale: MusicalScale,
    pub loudness_scenario: LoudnessScenario,
    pub enable_group_buses: bool,
    pub enable_reverb_send: bool,
    pub enable_delay_send: bool,
    pub enable_master_protection_chain: bool,
}

pub fn build_commercial_template_project(
    id: CommercialTemplateId,
) -> Result<Project, TemplateStudioError> {
    let desc = commercial_template_descriptor(id);
    build_commercial_project_with_options(
        desc,
        CommercialBuildOptions {
            project_name: desc.name,
            bpm_milli: desc.default_bpm_milli,
            time_sig_numerator: desc.time_sig_numerator,
            time_sig_denominator: desc.time_sig_denominator,
            musical_key: desc.musical_key,
            musical_scale: desc.musical_scale,
            loudness_scenario: desc.loudness_scenario,
            enable_group_buses: true,
            enable_reverb_send: true,
            enable_delay_send: true,
            enable_master_protection_chain: true,
        },
    )
}

pub(crate) fn build_commercial_project_with_options(
    desc: &CommercialTemplateDescriptor,
    opts: CommercialBuildOptions<'_>,
) -> Result<Project, TemplateStudioError> {
    let trimmed = opts.project_name.trim();
    if trimmed.is_empty() {
        return Err(TemplateStudioError::EmptyTemplateName);
    }

    let beat_unit = match opts.time_sig_denominator {
        2 => BeatUnit::Half,
        4 => BeatUnit::Quarter,
        8 => BeatUnit::Eighth,
        16 => BeatUnit::Sixteenth,
        _ => {
            return Err(TemplateStudioError::InvalidTimeSignature {
                numerator: opts.time_sig_numerator,
                denominator: opts.time_sig_denominator,
            });
        }
    };
    if opts.time_sig_numerator == 0 || opts.time_sig_numerator > 16 {
        return Err(TemplateStudioError::InvalidTimeSignature {
            numerator: opts.time_sig_numerator,
            denominator: opts.time_sig_denominator,
        });
    }

    let bpm = BpmMilli::new(opts.bpm_milli)
        .map_err(|_| TemplateStudioError::InvalidBpmMilli(opts.bpm_milli))?;
    let sig = TimeSignature::new(opts.time_sig_numerator, beat_unit).map_err(|_| {
        TemplateStudioError::InvalidTimeSignature {
            numerator: opts.time_sig_numerator,
            denominator: opts.time_sig_denominator,
        }
    })?;
    let mut project = Project::new(
        NonEmptyString::new(trimmed).map_err(build_err)?,
        Timebase::new(bpm, sig),
    );

    let mut group_bus_ids = Vec::new();
    if opts.enable_group_buses {
        for gspec in desc.group_buses {
            let stages = vec![
                (
                    NODE_KIND_FX_PARAMETRIC_EQ,
                    float_params(&[
                        ("low_freq_hz", 80.0),
                        ("low_gain_db", 0.0),
                        ("mid_freq_hz", 1200.0),
                        ("mid_gain_db", 0.0),
                        ("mid_q", 1.0),
                        ("high_freq_hz", 8000.0),
                        ("high_gain_db", 0.5),
                        ("output_gain_db", 0.0),
                        ("mix", 1.0),
                    ])?,
                ),
                (
                    NODE_KIND_FX_COMPRESSOR,
                    float_params(&[
                        (
                            "threshold_db",
                            f64::from(gspec.comp_threshold_db_tenths) / 10.0,
                        ),
                        ("ratio", f64::from(gspec.comp_ratio_tenths) / 10.0),
                        ("knee_db", 4.0),
                        ("attack_ms", 12.0),
                        ("release_ms", 140.0),
                        ("makeup_gain_db", 0.5),
                        ("mix", 1.0),
                    ])?,
                ),
            ];
            let bus_id = add_bus(
                &mut project,
                gspec.name,
                BusKind::Group,
                f64::from(gspec.gain_db_tenths) / 10.0,
                0.0,
                stages,
            )?;
            let meta = GroupBusMetadata::new(false, gspec.color_index).map_err(build_err)?;
            project.group_bus_meta.insert(bus_id, meta);
            group_bus_ids.push(bus_id);
        }
    }

    let mut reverb_bus_ids = Vec::new();
    let mut delay_bus_ids = Vec::new();
    for rspec in desc.return_buses {
        if rspec.is_delay && !opts.enable_delay_send {
            continue;
        }
        if !rspec.is_delay && !opts.enable_reverb_send {
            continue;
        }
        let stages = if rspec.is_delay {
            let mut delay_params = float_params(&[
                ("delay_l_ms", f64::from(rspec.delay_l_ms.max(1))),
                ("delay_r_ms", f64::from(rspec.delay_r_ms.max(1))),
                ("feedback", 0.34),
                ("damping_hz", 5800.0),
                ("mix", 1.0),
            ])?;
            delay_params.insert(
                ParamKey::new("ping_pong").map_err(build_err)?,
                ParamValue::Bool(rspec.ping_pong),
            );
            vec![(NODE_KIND_FX_STEREO_DELAY, delay_params)]
        } else {
            let reverb_params = float_params(&[
                ("room_size", f64::from(rspec.room_size_hundredths) / 100.0),
                ("damping", 0.42),
                ("pre_delay_ms", f64::from(rspec.pre_delay_ms)),
                ("width", 0.9),
                ("low_cut_hz", 110.0),
                ("mix", 1.0),
            ])?;
            vec![(NODE_KIND_FX_REVERB, reverb_params)]
        };

        let bus_id = add_bus(
            &mut project,
            rspec.name,
            BusKind::Return,
            f64::from(rspec.gain_db_tenths) / 10.0,
            0.0,
            stages,
        )?;
        if rspec.is_delay {
            delay_bus_ids.push(bus_id);
        } else {
            reverb_bus_ids.push(bus_id);
        }
    }

    for (idx, tspec) in desc.tracks.iter().enumerate() {
        let mut stages = vec![(tspec.instrument_kind, BTreeMap::new())];
        if tspec.add_track_eq {
            stages.push((
                NODE_KIND_FX_PARAMETRIC_EQ,
                float_params(&[
                    ("low_freq_hz", 90.0),
                    ("low_gain_db", 0.0),
                    ("mid_freq_hz", 1000.0),
                    ("mid_gain_db", 0.0),
                    ("mid_q", 1.0),
                    ("high_freq_hz", 7500.0),
                    ("high_gain_db", 0.0),
                    ("output_gain_db", 0.0),
                    ("mix", 1.0),
                ])?,
            ));
        }
        if tspec.add_track_comp {
            stages.push((
                NODE_KIND_FX_COMPRESSOR,
                float_params(&[
                    ("threshold_db", -18.0),
                    ("ratio", 2.8),
                    ("knee_db", 4.0),
                    ("attack_ms", 10.0),
                    ("release_ms", 120.0),
                    ("makeup_gain_db", 0.0),
                    ("mix", 1.0),
                ])?,
            ));
        }
        if tspec.instrument_kind == NODE_KIND_SYNTH_PAD {
            stages.push((
                NODE_KIND_FX_STEREO_CHORUS,
                float_params(&[
                    ("rate_hz", 0.65),
                    ("depth_ms", 3.2),
                    ("delay_ms", 9.5),
                    ("feedback", 0.12),
                    ("stereo_width", 1.15),
                    ("mix", 0.25),
                ])?,
            ));
        }

        let patch = build_linear_chain(&mut project, stages)?;
        let output_target = if opts.enable_group_buses {
            group_bus_ids
                .get(tspec.group_bus_index)
                .copied()
                .map_or(BusTarget::Master, BusTarget::Bus)
        } else {
            BusTarget::Master
        };

        let mut sends = BTreeMap::new();
        if let Some(reverb_db) = tspec.send_reverb_db_tenths
            && !reverb_bus_ids.is_empty()
        {
            let target_bus = reverb_bus_ids[idx % reverb_bus_ids.len()];
            let send_id = project.id_allocator.allocate_send().map_err(build_err)?;
            sends.insert(
                send_id,
                BusSend {
                    id: send_id,
                    target_bus,
                    gain_db: GainDb::new(f64::from(reverb_db) / 10.0).map_err(build_err)?,
                    tap: SendTap::PostFader,
                    enabled: true,
                    extra_fields: BTreeMap::new(),
                },
            );
        }
        if let Some(delay_db) = tspec.send_delay_db_tenths
            && !delay_bus_ids.is_empty()
        {
            let target_bus = delay_bus_ids[idx % delay_bus_ids.len()];
            let send_id = project.id_allocator.allocate_send().map_err(build_err)?;
            sends.insert(
                send_id,
                BusSend {
                    id: send_id,
                    target_bus,
                    gain_db: GainDb::new(f64::from(delay_db) / 10.0).map_err(build_err)?,
                    tap: SendTap::PostFader,
                    enabled: true,
                    extra_fields: BTreeMap::new(),
                },
            );
        }

        let track_id: TrackId = project.id_allocator.allocate_track().map_err(build_err)?;
        project.tracks.insert(
            track_id,
            Track {
                id: track_id,
                name: NonEmptyString::new(tspec.name).map_err(build_err)?,
                mute: false,
                solo: false,
                gain_db: GainDb::new(f64::from(tspec.gain_db_tenths) / 10.0).map_err(build_err)?,
                pan: Pan::new(f64::from(tspec.pan_hundredths) / 100.0).map_err(build_err)?,
                color_index: tspec.color_index,
                output_target,
                sends,
                record_arm: TrackRecordArm::default(),
                patch,
                clips: BTreeMap::new(),
                audio_clips: BTreeMap::new(),
                freeze_state: TrackFreezeState::Unfrozen,
                extra_fields: BTreeMap::new(),
            },
        );
    }

    if opts.enable_master_protection_chain {
        project.master_fx = Some(build_master_protection_chain(
            &mut project,
            opts.loudness_scenario,
        )?);
    }

    project.extra_fields.insert(
        TEMPLATE_STUDIO_META_KEY.to_owned(),
        serde_json::json!({
            "source_template_id": desc.id.as_str(),
            "musical_key": opts.musical_key,
            "musical_scale": opts.musical_scale,
            "loudness_scenario": opts.loudness_scenario,
            "target_lufs_tenths": opts.loudness_scenario.target_lufs_tenths(),
            "ceiling_dbtp_tenths": opts.loudness_scenario.ceiling_dbtp_tenths(),
        }),
    );

    verify_bus_topology_integrity(&project)?;
    Ok(project)
}

pub fn verify_bus_topology_integrity(
    project: &Project,
) -> Result<TopologySummary, TemplateStudioError> {
    validate_group_bus_routing(project)
        .map_err(|err| TemplateStudioError::InvalidBusTopology(err.to_string()))?;

    let mut group_inbound = BTreeSet::<BusId>::new();
    let mut return_inbound = BTreeSet::<BusId>::new();
    let mut send_route_count = 0usize;

    for track in project.tracks.values() {
        if let BusTarget::Bus(bus_id) = track.output_target {
            let bus = project.buses.get(&bus_id).ok_or_else(|| {
                TemplateStudioError::InvalidBusTopology(format!(
                    "轨道“{}”指向不存在的输出总线 {}",
                    track.name.as_str(),
                    bus_id.get()
                ))
            })?;
            if bus.kind != BusKind::Group {
                return Err(TemplateStudioError::InvalidBusTopology(format!(
                    "轨道“{}”的主输出不能直连返送总线 {}",
                    track.name.as_str(),
                    bus_id.get()
                )));
            }
            group_inbound.insert(bus_id);
        }

        for send in track.sends.values() {
            let bus = project.buses.get(&send.target_bus).ok_or_else(|| {
                TemplateStudioError::InvalidBusTopology(format!(
                    "轨道“{}”的发送路由指向不存在的总线 {}",
                    track.name.as_str(),
                    send.target_bus.get()
                ))
            })?;
            if bus.kind == BusKind::Return {
                return_inbound.insert(send.target_bus);
            } else {
                group_inbound.insert(send.target_bus);
            }
            send_route_count += 1;
        }
    }

    for bus in project.buses.values() {
        if let BusTarget::Bus(target_id) = bus.output_target {
            let target = project.buses.get(&target_id).ok_or_else(|| {
                TemplateStudioError::InvalidBusTopology(format!(
                    "总线“{}”指向不存在的上级总线 {}",
                    bus.name.as_str(),
                    target_id.get()
                ))
            })?;
            if target.kind != BusKind::Group {
                return Err(TemplateStudioError::InvalidBusTopology(format!(
                    "总线“{}”不能路由至非编组总线 {}",
                    bus.name.as_str(),
                    target_id.get()
                )));
            }
            group_inbound.insert(target_id);
        }
    }

    let mut group_bus_count = 0usize;
    let mut return_bus_count = 0usize;
    for (&bus_id, bus) in &project.buses {
        match bus.kind {
            BusKind::Group => {
                group_bus_count += 1;
                if !group_inbound.contains(&bus_id) {
                    return Err(TemplateStudioError::InvalidBusTopology(format!(
                        "发现孤立编组总线“{}”，无任何上游轨道路由输入",
                        bus.name.as_str()
                    )));
                }
            }
            BusKind::Return => {
                return_bus_count += 1;
                if !return_inbound.contains(&bus_id) {
                    return Err(TemplateStudioError::InvalidBusTopology(format!(
                        "发现孤立发送总线“{}”，无任何轨道发送信号输入",
                        bus.name.as_str()
                    )));
                }
            }
        }
    }

    Ok(TopologySummary {
        track_count: project.tracks.len(),
        group_bus_count,
        return_bus_count,
        send_route_count,
        has_master_fx: project.master_fx.is_some(),
    })
}

fn build_master_protection_chain(
    project: &mut Project,
    scenario: LoudnessScenario,
) -> Result<PatchGraph, TemplateStudioError> {
    let (comp_thresh, comp_ratio, lim_thresh, lim_drive, width) = match scenario {
        LoudnessScenario::Streaming => (-16.0, 2.0, -1.2, 1.0, 1.04),
        LoudnessScenario::Club => (-12.0, 3.0, -0.8, 2.5, 1.08),
        LoudnessScenario::Cinematic => (-22.0, 1.6, -2.0, 0.0, 1.12),
        LoudnessScenario::Broadcast => (-18.0, 2.4, -1.2, 0.8, 1.0),
    };

    let eq_params = float_params(&[
        ("low_freq_hz", 36.0),
        ("low_gain_db", 0.0),
        ("mid_freq_hz", 1000.0),
        ("mid_gain_db", 0.0),
        ("mid_q", 1.0),
        ("high_freq_hz", 10000.0),
        ("high_gain_db", 0.4),
        ("output_gain_db", 0.0),
        ("mix", 1.0),
    ])?;
    let comp_params = float_params(&[
        ("threshold_db", comp_thresh),
        ("ratio", comp_ratio),
        ("knee_db", 4.5),
        ("attack_ms", 20.0),
        ("release_ms", 180.0),
        ("makeup_gain_db", 0.5),
        ("mix", 1.0),
    ])?;
    let imager_params = float_params(&[
        ("mono_bass_hz", 110.0),
        ("width", width),
        ("balance", 0.0),
        ("output_gain_db", 0.0),
    ])?;
    let limiter_params = float_params(&[
        ("threshold_db", lim_thresh),
        ("drive_db", lim_drive),
        ("output_gain_db", 0.0),
    ])?;

    build_linear_chain(
        project,
        vec![
            (NODE_KIND_FX_PARAMETRIC_EQ, eq_params),
            (NODE_KIND_FX_COMPRESSOR, comp_params),
            (NODE_KIND_FX_STEREO_IMAGER, imager_params),
            (NODE_KIND_FX_SOFT_LIMITER, limiter_params),
        ],
    )
}

fn add_bus(
    project: &mut Project,
    name: &str,
    kind: BusKind,
    gain_db: f64,
    pan: f64,
    stages: Vec<(&str, BTreeMap<ParamKey, ParamValue>)>,
) -> Result<BusId, TemplateStudioError> {
    let bus_id = project.id_allocator.allocate_bus().map_err(build_err)?;
    let fx_chain = build_linear_chain(project, stages)?;
    project.buses.insert(
        bus_id,
        MixerBus {
            id: bus_id,
            name: NonEmptyString::new(name).map_err(build_err)?,
            kind,
            mute: false,
            solo: false,
            gain_db: GainDb::new(gain_db).map_err(build_err)?,
            pan: Pan::new(pan).map_err(build_err)?,
            output_target: BusTarget::Master,
            fx_chain,
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(bus_id)
}

fn build_linear_chain(
    project: &mut Project,
    stages: Vec<(&str, BTreeMap<ParamKey, ParamValue>)>,
) -> Result<PatchGraph, TemplateStudioError> {
    let out_id = project
        .id_allocator
        .allocate_patch_node()
        .map_err(build_err)?;
    let mut graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    let mut node_ids: Vec<PatchNodeId> = Vec::with_capacity(stages.len());

    for (kind, params) in stages {
        let node_id = project
            .id_allocator
            .allocate_patch_node()
            .map_err(build_err)?;
        graph
            .nodes
            .insert(node_id, make_node(node_id, kind, params)?);
        node_ids.push(node_id);
    }

    for pair in node_ids.windows(2) {
        let edge_id = project
            .id_allocator
            .allocate_patch_edge()
            .map_err(build_err)?;
        graph.edges.insert(
            edge_id,
            PatchEdge {
                id: edge_id,
                from: PortRef {
                    node_id: pair[0],
                    port: PortName::new(PORT_AUDIO_OUT).map_err(build_err)?,
                },
                to: PortRef {
                    node_id: pair[1],
                    port: PortName::new(PORT_AUDIO_IN).map_err(build_err)?,
                },
                extra_fields: BTreeMap::new(),
            },
        );
    }

    if let Some(&last_id) = node_ids.last() {
        let edge_id = project
            .id_allocator
            .allocate_patch_edge()
            .map_err(build_err)?;
        graph.edges.insert(
            edge_id,
            PatchEdge {
                id: edge_id,
                from: PortRef {
                    node_id: last_id,
                    port: PortName::new(PORT_AUDIO_OUT).map_err(build_err)?,
                },
                to: PortRef {
                    node_id: out_id,
                    port: PortName::new(PORT_AUDIO_IN).map_err(build_err)?,
                },
                extra_fields: BTreeMap::new(),
            },
        );
    }

    Ok(graph)
}

fn make_node(
    id: PatchNodeId,
    kind: &str,
    params: BTreeMap<ParamKey, ParamValue>,
) -> Result<PatchNode, TemplateStudioError> {
    Ok(PatchNode {
        id,
        kind: NodeKindId::new(kind).map_err(build_err)?,
        bypass: false,
        params,
        extra_fields: BTreeMap::new(),
    })
}

fn float_params(
    entries: &[(&str, f64)],
) -> Result<BTreeMap<ParamKey, ParamValue>, TemplateStudioError> {
    let mut map = BTreeMap::new();
    for &(key, val) in entries {
        map.insert(
            ParamKey::new(key).map_err(build_err)?,
            ParamValue::Float(FiniteF64::new(val).map_err(build_err)?),
        );
    }
    Ok(map)
}

fn build_err(err: impl std::fmt::Display) -> TemplateStudioError {
    TemplateStudioError::ProjectBuild(err.to_string())
}
