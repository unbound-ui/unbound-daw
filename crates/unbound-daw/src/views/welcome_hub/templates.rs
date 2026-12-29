use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use unbound_daw_core::freeze::TrackFreezeState;
use unbound_daw_core::midi_record::TrackRecordArm;
use unbound_daw_core::model::{BusTarget, GainDb, Pan, Project, Track};
use unbound_daw_core::patch::{
    NodeKindId, NonEmptyString, PatchEdge, PatchGraph, PatchNode, PortName, PortRef,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::{
    DspNodeRegistry, NODE_KIND_DRUM_KIT, NODE_KIND_OUTPUT, NODE_KIND_SYNTH_BASS,
    NODE_KIND_SYNTH_LEAD, NODE_KIND_SYNTH_PAD, NODE_KIND_SYNTH_PLUCK, NODE_KIND_SYNTH_POLY,
    NODE_KIND_SYNTH_WIND, PORT_AUDIO_IN, PORT_AUDIO_OUT,
};

use crate::views::welcome_hub::copy::{
    COPY_CATEGORY_CHILL, COPY_CATEGORY_CINEMATIC, COPY_CATEGORY_ELECTRONIC, COPY_CATEGORY_MINIMAL,
    COPY_CATEGORY_POP,
};
use crate::views::welcome_hub::types::WelcomeHubError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemplateCategory {
    Electronic,
    Pop,
    Chill,
    Cinematic,
    Minimal,
}

impl TemplateCategory {
    pub const ALL: [Self; 5] = [
        Self::Electronic,
        Self::Pop,
        Self::Chill,
        Self::Cinematic,
        Self::Minimal,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Electronic => COPY_CATEGORY_ELECTRONIC,
            Self::Pop => COPY_CATEGORY_POP,
            Self::Chill => COPY_CATEGORY_CHILL,
            Self::Cinematic => COPY_CATEGORY_CINEMATIC,
            Self::Minimal => COPY_CATEGORY_MINIMAL,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectTemplateId {
    EdmFourOnTheFloor,
    PopFullArrangement,
    LofiBeatSketch,
    AcousticSynthPad,
    CinematicAmbient,
    MinimalBlank,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TemplateTrackPreview {
    pub name: &'static str,
    pub node_kind: &'static str,
    pub color_index: u8,
    pub gain_db_tenths: i16,
    pub pan_hundredths: i16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectTemplateDescriptor {
    pub id: ProjectTemplateId,
    pub name: &'static str,
    pub category: TemplateCategory,
    pub bpm_milli: u32,
    pub time_sig_numerator: u8,
    pub time_sig_denominator: u8,
    pub summary: &'static str,
    pub tags: &'static [&'static str],
    pub accent_rgb: [u8; 3],
    pub tracks: &'static [TemplateTrackPreview],
}

const EDM_TRACKS: &[TemplateTrackPreview] = &[
    TemplateTrackPreview {
        name: "四拍底鼓鼓组",
        node_kind: NODE_KIND_DRUM_KIT,
        color_index: 0,
        gain_db_tenths: 0,
        pan_hundredths: 0,
    },
    TemplateTrackPreview {
        name: "脉动合成贝斯",
        node_kind: NODE_KIND_SYNTH_BASS,
        color_index: 2,
        gain_db_tenths: -20,
        pan_hundredths: 0,
    },
    TemplateTrackPreview {
        name: "副歌主旋律合成",
        node_kind: NODE_KIND_SYNTH_LEAD,
        color_index: 4,
        gain_db_tenths: -30,
        pan_hundredths: 10,
    },
    TemplateTrackPreview {
        name: "宽广空间铺底",
        node_kind: NODE_KIND_SYNTH_PAD,
        color_index: 7,
        gain_db_tenths: -50,
        pan_hundredths: -10,
    },
];

const POP_TRACKS: &[TemplateTrackPreview] = &[
    TemplateTrackPreview {
        name: "流行律动鼓组",
        node_kind: NODE_KIND_DRUM_KIT,
        color_index: 0,
        gain_db_tenths: 0,
        pan_hundredths: 0,
    },
    TemplateTrackPreview {
        name: "电贝斯低频线",
        node_kind: NODE_KIND_SYNTH_BASS,
        color_index: 2,
        gain_db_tenths: -15,
        pan_hundredths: 0,
    },
    TemplateTrackPreview {
        name: "分解拨弦伴奏",
        node_kind: NODE_KIND_SYNTH_PLUCK,
        color_index: 5,
        gain_db_tenths: -35,
        pan_hundredths: -20,
    },
    TemplateTrackPreview {
        name: "温暖和弦铺底",
        node_kind: NODE_KIND_SYNTH_PAD,
        color_index: 6,
        gain_db_tenths: -45,
        pan_hundredths: 18,
    },
    TemplateTrackPreview {
        name: "副歌主音旋律",
        node_kind: NODE_KIND_SYNTH_LEAD,
        color_index: 9,
        gain_db_tenths: -25,
        pan_hundredths: 0,
    },
];

const LOFI_TRACKS: &[TemplateTrackPreview] = &[
    TemplateTrackPreview {
        name: "复古轻柔鼓组",
        node_kind: NODE_KIND_DRUM_KIT,
        color_index: 1,
        gain_db_tenths: -10,
        pan_hundredths: 0,
    },
    TemplateTrackPreview {
        name: "柔和暖色低音",
        node_kind: NODE_KIND_SYNTH_BASS,
        color_index: 3,
        gain_db_tenths: -20,
        pan_hundredths: 0,
    },
    TemplateTrackPreview {
        name: "黑胶氛围铺底",
        node_kind: NODE_KIND_SYNTH_PAD,
        color_index: 8,
        gain_db_tenths: -40,
        pan_hundredths: -12,
    },
    TemplateTrackPreview {
        name: "颗粒弹拨织体",
        node_kind: NODE_KIND_SYNTH_PLUCK,
        color_index: 10,
        gain_db_tenths: -30,
        pan_hundredths: 15,
    },
];

const ACOUSTIC_PAD_TRACKS: &[TemplateTrackPreview] = &[
    TemplateTrackPreview {
        name: "极简打击点缀",
        node_kind: NODE_KIND_DRUM_KIT,
        color_index: 1,
        gain_db_tenths: -25,
        pan_hundredths: 0,
    },
    TemplateTrackPreview {
        name: "醇厚合成低音",
        node_kind: NODE_KIND_SYNTH_BASS,
        color_index: 3,
        gain_db_tenths: -20,
        pan_hundredths: 0,
    },
    TemplateTrackPreview {
        name: "空气感宽广铺底",
        node_kind: NODE_KIND_SYNTH_PAD,
        color_index: 6,
        gain_db_tenths: -30,
        pan_hundredths: -15,
    },
    TemplateTrackPreview {
        name: "木管风韵主声部",
        node_kind: NODE_KIND_SYNTH_WIND,
        color_index: 5,
        gain_db_tenths: -20,
        pan_hundredths: 12,
    },
];

const CINEMATIC_TRACKS: &[TemplateTrackPreview] = &[
    TemplateTrackPreview {
        name: "深沉次低频铺垫",
        node_kind: NODE_KIND_SYNTH_BASS,
        color_index: 2,
        gain_db_tenths: -15,
        pan_hundredths: 0,
    },
    TemplateTrackPreview {
        name: "宏大银幕铺底",
        node_kind: NODE_KIND_SYNTH_PAD,
        color_index: 7,
        gain_db_tenths: -25,
        pan_hundredths: 0,
    },
    TemplateTrackPreview {
        name: "管弦吹奏主旋律",
        node_kind: NODE_KIND_SYNTH_WIND,
        color_index: 9,
        gain_db_tenths: -20,
        pan_hundredths: -18,
    },
    TemplateTrackPreview {
        name: "清脆钟琴点缀",
        node_kind: NODE_KIND_SYNTH_PLUCK,
        color_index: 11,
        gain_db_tenths: -35,
        pan_hundredths: 22,
    },
];

const MINIMAL_TRACKS: &[TemplateTrackPreview] = &[TemplateTrackPreview {
    name: "主合成器",
    node_kind: NODE_KIND_SYNTH_POLY,
    color_index: 4,
    gain_db_tenths: 0,
    pan_hundredths: 0,
}];

const TEMPLATE_CATALOG: [ProjectTemplateDescriptor; 6] = [
    ProjectTemplateDescriptor {
        id: ProjectTemplateId::EdmFourOnTheFloor,
        name: "电子舞曲四拍架构",
        category: TemplateCategory::Electronic,
        bpm_milli: 128_000,
        time_sig_numerator: 4,
        time_sig_denominator: 4,
        summary: "标准舞曲四拍鼓组搭配脉动低音与高能主旋律，开箱即进入高动态电子制作",
        tags: &["电子舞曲", "四拍", "合成贝斯", "高能"],
        accent_rgb: [56, 189, 248],
        tracks: EDM_TRACKS,
    },
    ProjectTemplateDescriptor {
        id: ProjectTemplateId::PopFullArrangement,
        name: "流行编曲全轨",
        category: TemplateCategory::Pop,
        bpm_milli: 110_000,
        time_sig_numerator: 4,
        time_sig_denominator: 4,
        summary: "完整五轨流行编曲配置，覆盖鼓组、贝斯、分解和弦、铺底与副歌主音",
        tags: &["流行", "五轨", "编曲", "现代"],
        accent_rgb: [244, 114, 182],
        tracks: POP_TRACKS,
    },
    ProjectTemplateDescriptor {
        id: ProjectTemplateId::LofiBeatSketch,
        name: "低保真节拍小品",
        category: TemplateCategory::Chill,
        bpm_milli: 84_000,
        time_sig_numerator: 4,
        time_sig_denominator: 4,
        summary: "松弛慢拍复古律动与柔和铺底，适合快速记录灵感片段与氛围节拍",
        tags: &["舒缓", "节拍", "复古", "氛围"],
        accent_rgb: [251, 191, 36],
        tracks: LOFI_TRACKS,
    },
    ProjectTemplateDescriptor {
        id: ProjectTemplateId::AcousticSynthPad,
        name: "原声合成器铺底",
        category: TemplateCategory::Chill,
        bpm_milli: 96_000,
        time_sig_numerator: 4,
        time_sig_denominator: 4,
        summary: "融合空气感铺底与细腻木管音色，营造温润自然的器乐层次空间",
        tags: &["原声", "铺底", "器乐", "柔和"],
        accent_rgb: [52, 211, 153],
        tracks: ACOUSTIC_PAD_TRACKS,
    },
    ProjectTemplateDescriptor {
        id: ProjectTemplateId::CinematicAmbient,
        name: "电影配乐氛围",
        category: TemplateCategory::Cinematic,
        bpm_milli: 72_000,
        time_sig_numerator: 3,
        time_sig_denominator: 4,
        summary: "三拍子宽广银幕声场与管弦吹奏主声部，适合叙事配乐与情绪铺陈",
        tags: &["配乐", "三拍", "管弦", "宏大"],
        accent_rgb: [167, 139, 250],
        tracks: CINEMATIC_TRACKS,
    },
    ProjectTemplateDescriptor {
        id: ProjectTemplateId::MinimalBlank,
        name: "极简空白工程",
        category: TemplateCategory::Minimal,
        bpm_milli: 120_000,
        time_sig_numerator: 4,
        time_sig_denominator: 4,
        summary: "纯净单轨复音合成器起点，零多余路由干扰，适合从零自由搭建",
        tags: &["空白", "极简", "单轨", "自由"],
        accent_rgb: [148, 163, 184],
        tracks: MINIMAL_TRACKS,
    },
];

pub fn template_catalog() -> &'static [ProjectTemplateDescriptor] {
    &TEMPLATE_CATALOG
}

pub fn template_descriptor(id: ProjectTemplateId) -> &'static ProjectTemplateDescriptor {
    TEMPLATE_CATALOG
        .iter()
        .find(|item| item.id == id)
        .unwrap_or(&TEMPLATE_CATALOG[0])
}

pub fn filter_templates(
    category: Option<TemplateCategory>,
    keyword: &str,
) -> Vec<&'static ProjectTemplateDescriptor> {
    let trimmed = keyword.trim().to_lowercase();
    TEMPLATE_CATALOG
        .iter()
        .filter(|item| category.is_none_or(|cat| item.category == cat))
        .filter(|item| {
            if trimmed.is_empty() {
                return true;
            }
            item.name.to_lowercase().contains(&trimmed)
                || item.summary.to_lowercase().contains(&trimmed)
                || item.category.label().to_lowercase().contains(&trimmed)
                || item
                    .tags
                    .iter()
                    .any(|tag| tag.to_lowercase().contains(&trimmed))
                || item
                    .tracks
                    .iter()
                    .any(|track| track.name.to_lowercase().contains(&trimmed))
        })
        .collect()
}

pub fn build_template_project(id: ProjectTemplateId) -> Result<Project, WelcomeHubError> {
    let desc = template_descriptor(id);
    let beat_unit = match desc.time_sig_denominator {
        2 => BeatUnit::Half,
        8 => BeatUnit::Eighth,
        16 => BeatUnit::Sixteenth,
        _ => BeatUnit::Quarter,
    };
    let timebase = Timebase::new(
        BpmMilli::new(desc.bpm_milli).map_err(build_err)?,
        TimeSignature::new(desc.time_sig_numerator, beat_unit).map_err(build_err)?,
    );
    let mut project = Project::new(NonEmptyString::new(desc.name).map_err(build_err)?, timebase);

    for spec in desc.tracks {
        let track_id = project.id_allocator.allocate_track().map_err(build_err)?;
        let synth_id = project
            .id_allocator
            .allocate_patch_node()
            .map_err(build_err)?;
        let out_id = project
            .id_allocator
            .allocate_patch_node()
            .map_err(build_err)?;
        let edge_id = project
            .id_allocator
            .allocate_patch_edge()
            .map_err(build_err)?;

        let out_node = PatchNode {
            id: out_id,
            kind: NodeKindId::new(NODE_KIND_OUTPUT).map_err(build_err)?,
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        };
        let synth_node = PatchNode {
            id: synth_id,
            kind: NodeKindId::new(spec.node_kind).map_err(build_err)?,
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        };
        let edge = PatchEdge {
            id: edge_id,
            from: PortRef {
                node_id: synth_id,
                port: PortName::new(PORT_AUDIO_OUT).map_err(build_err)?,
            },
            to: PortRef {
                node_id: out_id,
                port: PortName::new(PORT_AUDIO_IN).map_err(build_err)?,
            },
            extra_fields: BTreeMap::new(),
        };

        let mut patch = PatchGraph::new(out_node);
        patch.nodes.insert(synth_id, synth_node);
        patch.edges.insert(edge_id, edge);

        let track = Track {
            id: track_id,
            name: NonEmptyString::new(spec.name).map_err(build_err)?,
            mute: false,
            solo: false,
            gain_db: GainDb::new(f64::from(spec.gain_db_tenths) / 10.0).map_err(build_err)?,
            pan: Pan::new(f64::from(spec.pan_hundredths) / 100.0).map_err(build_err)?,
            color_index: spec.color_index,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            patch,
            clips: BTreeMap::new(),
            audio_clips: BTreeMap::new(),
            freeze_state: TrackFreezeState::Unfrozen,
            extra_fields: BTreeMap::new(),
        };
        project.tracks.insert(track_id, track);
    }

    let registry = DspNodeRegistry::new();
    project.validate(&registry).map_err(build_err)?;
    Ok(project)
}

fn build_err(err: impl std::fmt::Display) -> WelcomeHubError {
    WelcomeHubError::ProjectBuild(err.to_string())
}
