use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NodeRegistry, NodeSpec, NonEmptyString, ParamKey, ParamSpec, ParamValue,
    PortDirection, PortKind, PortName, PortSpec, StaticNodeRegistry,
};

pub const NODE_KIND_OUTPUT: &str = "output";
pub const NODE_KIND_SYNTH_POLY: &str = "synth.poly";
pub const NODE_KIND_SYNTH_BASS: &str = "synth.bass";
pub const NODE_KIND_DRUM_KIT: &str = "drum.kit";
pub const NODE_KIND_SYNTH_LEAD: &str = "synth.lead";
pub const NODE_KIND_SYNTH_PAD: &str = "synth.pad";
pub const NODE_KIND_SYNTH_PLUCK: &str = "synth.pluck";
pub const NODE_KIND_SYNTH_WIND: &str = "synth.wind";
pub const NODE_KIND_FX_PARAMETRIC_EQ: &str = "fx.parametric_eq";
pub const NODE_KIND_FX_SVF_FILTER: &str = "fx.svf_filter";
pub const NODE_KIND_FX_COMPRESSOR: &str = "fx.compressor";
pub const NODE_KIND_FX_SOFT_LIMITER: &str = "fx.soft_limiter";
pub const NODE_KIND_FX_STEREO_DELAY: &str = "fx.stereo_delay";
pub const NODE_KIND_FX_STEREO_CHORUS: &str = "fx.stereo_chorus";
pub const NODE_KIND_FX_STEREO_IMAGER: &str = "fx.stereo_imager";
pub const NODE_KIND_FX_REVERB: &str = "fx.reverb";

pub const PORT_AUDIO_IN: &str = "audio_in";
pub const PORT_AUDIO_OUT: &str = "audio_out";
pub const PORT_MIDI_IN: &str = "midi_in";

const ALL_NODE_KINDS: [&str; 16] = [
    NODE_KIND_OUTPUT,
    NODE_KIND_SYNTH_POLY,
    NODE_KIND_SYNTH_BASS,
    NODE_KIND_DRUM_KIT,
    NODE_KIND_SYNTH_LEAD,
    NODE_KIND_SYNTH_PAD,
    NODE_KIND_SYNTH_PLUCK,
    NODE_KIND_SYNTH_WIND,
    NODE_KIND_FX_PARAMETRIC_EQ,
    NODE_KIND_FX_SVF_FILTER,
    NODE_KIND_FX_COMPRESSOR,
    NODE_KIND_FX_SOFT_LIMITER,
    NODE_KIND_FX_STEREO_DELAY,
    NODE_KIND_FX_STEREO_CHORUS,
    NODE_KIND_FX_STEREO_IMAGER,
    NODE_KIND_FX_REVERB,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeCategory {
    Instrument,
    Fx,
    Utility,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParamUnit {
    Hz,
    Db,
    Ms,
    Percent,
    Cents,
    Ratio,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParamCurve {
    Linear,
    Logarithmic,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DspParamMeta {
    pub key: ParamKey,
    pub display_name: String,
    pub group: String,
    pub value_spec: ParamSpec,
    pub default_value: ParamValue,
    pub step: Option<f64>,
    pub unit: ParamUnit,
    pub curve: ParamCurve,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DspNodeDescriptor {
    pub kind: NodeKindId,
    pub display_name: String,
    pub category: NodeCategory,
    pub ports: Vec<PortSpec>,
    pub params: Vec<DspParamMeta>,
}

impl DspNodeDescriptor {
    pub fn to_node_spec(&self) -> NodeSpec {
        let mut params = BTreeMap::new();
        for meta in &self.params {
            params.insert(meta.key.clone(), meta.value_spec.clone());
        }
        NodeSpec {
            kind: self.kind.clone(),
            ports: self.ports.clone(),
            params,
        }
    }

    pub fn param(&self, key: &str) -> Option<&DspParamMeta> {
        self.params.iter().find(|p| p.key.as_str() == key)
    }
}

#[derive(Debug, Clone)]
pub struct DspNodeRegistry {
    inner: StaticNodeRegistry,
    descriptors: BTreeMap<NodeKindId, DspNodeDescriptor>,
}

impl DspNodeRegistry {
    pub fn new() -> Self {
        let mut inner = StaticNodeRegistry::new();
        let mut descriptors = BTreeMap::new();
        for desc in [
            build_output_descriptor(),
            build_synth_poly_descriptor(),
            build_synth_bass_descriptor(),
            build_drum_kit_descriptor(),
            build_synth_lead_descriptor(),
            build_synth_pad_descriptor(),
            build_synth_pluck_descriptor(),
            build_synth_wind_descriptor(),
            build_parametric_eq_descriptor(),
            build_svf_filter_descriptor(),
            build_compressor_descriptor(),
            build_soft_limiter_descriptor(),
            build_stereo_delay_descriptor(),
            build_stereo_chorus_descriptor(),
            build_stereo_imager_descriptor(),
            build_reverb_descriptor(),
        ]
        .into_iter()
        .flatten()
        {
            inner.register(desc.to_node_spec());
            descriptors.insert(desc.kind.clone(), desc);
        }
        Self { inner, descriptors }
    }

    pub const fn node_kinds() -> &'static [&'static str] {
        &ALL_NODE_KINDS
    }

    pub fn contains(&self, kind: &NodeKindId) -> bool {
        self.inner.lookup(kind).is_some()
    }

    pub fn iter_specs(&self) -> impl Iterator<Item = &NodeSpec> {
        self.inner.iter_specs()
    }

    pub fn descriptor(&self, kind: &NodeKindId) -> Option<&DspNodeDescriptor> {
        self.descriptors.get(kind)
    }

    pub fn descriptor_by_str(&self, kind: &str) -> Option<&DspNodeDescriptor> {
        let id = NodeKindId::new(kind).ok()?;
        self.descriptors.get(&id)
    }

    pub fn all_descriptors(&self) -> impl Iterator<Item = &DspNodeDescriptor> {
        self.descriptors.values()
    }
}

impl Default for DspNodeRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl NodeRegistry for DspNodeRegistry {
    fn lookup(&self, kind: &NodeKindId) -> Option<&NodeSpec> {
        self.inner.lookup(kind)
    }
}

fn port(name: &str, kind: PortKind, direction: PortDirection) -> Option<PortSpec> {
    Some(PortSpec {
        name: PortName::new(name).ok()?,
        kind,
        direction,
    })
}

#[expect(clippy::too_many_arguments)]
fn float_meta(
    key: &str,
    display_name: &str,
    group: &str,
    min: f64,
    max: f64,
    default: f64,
    step: f64,
    unit: ParamUnit,
    curve: ParamCurve,
) -> Option<DspParamMeta> {
    Some(DspParamMeta {
        key: ParamKey::new(key).ok()?,
        display_name: display_name.to_owned(),
        group: group.to_owned(),
        value_spec: ParamSpec::Float {
            min: FiniteF64::new(min).ok()?,
            max: FiniteF64::new(max).ok()?,
            required: false,
        },
        default_value: ParamValue::Float(FiniteF64::new(default).ok()?),
        step: Some(step),
        unit,
        curve,
    })
}

fn bool_meta(key: &str, display_name: &str, group: &str, default: bool) -> Option<DspParamMeta> {
    Some(DspParamMeta {
        key: ParamKey::new(key).ok()?,
        display_name: display_name.to_owned(),
        group: group.to_owned(),
        value_spec: ParamSpec::Bool { required: false },
        default_value: ParamValue::Bool(default),
        step: None,
        unit: ParamUnit::None,
        curve: ParamCurve::Linear,
    })
}

fn enum_meta(
    key: &str,
    display_name: &str,
    group: &str,
    variants: &[&str],
    default: &str,
) -> Option<DspParamMeta> {
    let mut list = Vec::with_capacity(variants.len());
    for &item in variants {
        list.push(NonEmptyString::new(item).ok()?);
    }
    Some(DspParamMeta {
        key: ParamKey::new(key).ok()?,
        display_name: display_name.to_owned(),
        group: group.to_owned(),
        value_spec: ParamSpec::Enum {
            variants: list,
            required: false,
        },
        default_value: ParamValue::Enum(NonEmptyString::new(default).ok()?),
        step: None,
        unit: ParamUnit::None,
        curve: ParamCurve::Linear,
    })
}

fn instrument_ports() -> Option<Vec<PortSpec>> {
    Some(vec![
        port(PORT_MIDI_IN, PortKind::Midi, PortDirection::Input)?,
        port(PORT_AUDIO_OUT, PortKind::Audio, PortDirection::Output)?,
    ])
}

fn fx_ports() -> Option<Vec<PortSpec>> {
    Some(vec![
        port(PORT_AUDIO_IN, PortKind::Audio, PortDirection::Input)?,
        port(PORT_AUDIO_OUT, PortKind::Audio, PortDirection::Output)?,
    ])
}

fn build_output_descriptor() -> Option<DspNodeDescriptor> {
    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_OUTPUT).ok()?,
        display_name: "轨道输出".to_owned(),
        category: NodeCategory::Utility,
        ports: vec![port(PORT_AUDIO_IN, PortKind::Audio, PortDirection::Input)?],
        params: vec![float_meta(
            "gain_db",
            "输出增益",
            "输出",
            -96.0,
            12.0,
            0.0,
            0.5,
            ParamUnit::Db,
            ParamCurve::Linear,
        )?],
    })
}

fn build_synth_poly_descriptor() -> Option<DspNodeDescriptor> {
    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_SYNTH_POLY).ok()?,
        display_name: "复音合成器".to_owned(),
        category: NodeCategory::Instrument,
        ports: instrument_ports()?,
        params: vec![
            enum_meta(
                "waveform",
                "波形",
                "振荡器",
                &["sine", "saw", "square", "triangle"],
                "saw",
            )?,
            float_meta(
                "attack_ms",
                "起音时间",
                "包络",
                0.5,
                5000.0,
                8.0,
                1.0,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "decay_ms",
                "衰减时间",
                "包络",
                1.0,
                5000.0,
                180.0,
                1.0,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "sustain",
                "延音电平",
                "包络",
                0.0,
                1.0,
                0.65,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "release_ms",
                "释音时间",
                "包络",
                1.0,
                10000.0,
                160.0,
                1.0,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "detune_cents",
                "失谐微调",
                "振荡器",
                -100.0,
                100.0,
                8.0,
                0.5,
                ParamUnit::Cents,
                ParamCurve::Linear,
            )?,
            float_meta(
                "gain",
                "输出音量",
                "输出",
                0.0,
                2.0,
                1.0,
                0.01,
                ParamUnit::None,
                ParamCurve::Linear,
            )?,
        ],
    })
}

fn build_synth_bass_descriptor() -> Option<DspNodeDescriptor> {
    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_SYNTH_BASS).ok()?,
        display_name: "贝斯合成器".to_owned(),
        category: NodeCategory::Instrument,
        ports: instrument_ports()?,
        params: vec![
            enum_meta(
                "waveform",
                "主波形",
                "振荡器",
                &["saw", "square", "triangle"],
                "saw",
            )?,
            float_meta(
                "sub_mix",
                "低八度混合",
                "振荡器",
                0.0,
                1.0,
                0.55,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "glide_ms",
                "滑音时间",
                "振荡器",
                0.0,
                500.0,
                0.0,
                1.0,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "cutoff_hz",
                "滤波截止",
                "滤波器",
                20.0,
                12000.0,
                320.0,
                1.0,
                ParamUnit::Hz,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "resonance",
                "滤波共鸣",
                "滤波器",
                0.1,
                12.0,
                2.0,
                0.1,
                ParamUnit::Ratio,
                ParamCurve::Linear,
            )?,
            float_meta(
                "env_amount_hz",
                "滤波包络深度",
                "滤波器",
                0.0,
                10000.0,
                1400.0,
                10.0,
                ParamUnit::Hz,
                ParamCurve::Linear,
            )?,
            float_meta(
                "decay_ms",
                "包络衰减",
                "包络",
                5.0,
                3000.0,
                220.0,
                1.0,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "drive",
                "饱和驱动",
                "染色",
                1.0,
                10.0,
                2.2,
                0.1,
                ParamUnit::Ratio,
                ParamCurve::Linear,
            )?,
            float_meta(
                "gain",
                "输出音量",
                "输出",
                0.0,
                2.0,
                1.0,
                0.01,
                ParamUnit::None,
                ParamCurve::Linear,
            )?,
        ],
    })
}

fn build_drum_kit_descriptor() -> Option<DspNodeDescriptor> {
    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_DRUM_KIT).ok()?,
        display_name: "合成鼓组".to_owned(),
        category: NodeCategory::Instrument,
        ports: instrument_ports()?,
        params: vec![
            float_meta(
                "kick_decay_ms",
                "底鼓衰减",
                "底鼓",
                30.0,
                1000.0,
                240.0,
                1.0,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "kick_pitch_hz",
                "底鼓基频",
                "底鼓",
                28.0,
                120.0,
                46.0,
                0.5,
                ParamUnit::Hz,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "snare_tone",
                "军鼓音色",
                "军鼓",
                0.0,
                1.0,
                0.65,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "snare_decay_ms",
                "军鼓衰减",
                "军鼓",
                30.0,
                600.0,
                140.0,
                1.0,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "hat_decay_ms",
                "踩镲衰减",
                "镲片",
                10.0,
                800.0,
                180.0,
                1.0,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "tom_tune_hz",
                "桶鼓音高",
                "桶鼓",
                55.0,
                260.0,
                110.0,
                1.0,
                ParamUnit::Hz,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "gain",
                "输出音量",
                "输出",
                0.0,
                2.0,
                1.0,
                0.01,
                ParamUnit::None,
                ParamCurve::Linear,
            )?,
        ],
    })
}

fn build_synth_lead_descriptor() -> Option<DspNodeDescriptor> {
    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_SYNTH_LEAD).ok()?,
        display_name: "主奏合成器".to_owned(),
        category: NodeCategory::Instrument,
        ports: instrument_ports()?,
        params: vec![
            enum_meta(
                "waveform",
                "波形",
                "振荡器",
                &["saw", "square", "triangle", "sine"],
                "saw",
            )?,
            float_meta(
                "osc_mix",
                "双振荡器混合",
                "振荡器",
                0.0,
                1.0,
                0.5,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "detune_cents",
                "失谐微调",
                "振荡器",
                -100.0,
                100.0,
                12.0,
                0.5,
                ParamUnit::Cents,
                ParamCurve::Linear,
            )?,
            float_meta(
                "pulse_width",
                "脉宽比例",
                "振荡器",
                0.1,
                0.9,
                0.5,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "glide_ms",
                "滑音时间",
                "表现力",
                0.0,
                500.0,
                25.0,
                1.0,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "vibrato_rate_hz",
                "颤音速率",
                "表现力",
                0.1,
                15.0,
                5.5,
                0.1,
                ParamUnit::Hz,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "vibrato_depth_cents",
                "颤音深度",
                "表现力",
                0.0,
                100.0,
                8.0,
                0.5,
                ParamUnit::Cents,
                ParamCurve::Linear,
            )?,
            float_meta(
                "cutoff_hz",
                "滤波截止",
                "滤波器",
                20.0,
                18000.0,
                2800.0,
                1.0,
                ParamUnit::Hz,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "resonance",
                "滤波共鸣",
                "滤波器",
                0.1,
                12.0,
                1.6,
                0.1,
                ParamUnit::Ratio,
                ParamCurve::Linear,
            )?,
            float_meta(
                "filter_env_hz",
                "滤波包络深度",
                "滤波器",
                0.0,
                12000.0,
                2400.0,
                10.0,
                ParamUnit::Hz,
                ParamCurve::Linear,
            )?,
            float_meta(
                "attack_ms",
                "起音时间",
                "包络",
                0.5,
                2000.0,
                6.0,
                0.5,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "decay_ms",
                "衰减时间",
                "包络",
                5.0,
                3000.0,
                220.0,
                1.0,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "sustain",
                "延音电平",
                "包络",
                0.0,
                1.0,
                0.7,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "release_ms",
                "释音时间",
                "包络",
                5.0,
                5000.0,
                140.0,
                1.0,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "drive",
                "过载驱动",
                "染色",
                1.0,
                10.0,
                1.8,
                0.1,
                ParamUnit::Ratio,
                ParamCurve::Linear,
            )?,
            float_meta(
                "gain",
                "输出音量",
                "输出",
                0.0,
                2.0,
                0.9,
                0.01,
                ParamUnit::None,
                ParamCurve::Linear,
            )?,
        ],
    })
}

fn build_synth_pad_descriptor() -> Option<DspNodeDescriptor> {
    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_SYNTH_PAD).ok()?,
        display_name: "铺底合成器".to_owned(),
        category: NodeCategory::Instrument,
        ports: instrument_ports()?,
        params: vec![
            enum_meta(
                "waveform",
                "波形",
                "振荡器",
                &["saw", "triangle", "sine", "square"],
                "saw",
            )?,
            float_meta(
                "unison_spread_cents",
                "合唱失谐宽度",
                "合唱",
                0.0,
                50.0,
                16.0,
                0.5,
                ParamUnit::Cents,
                ParamCurve::Linear,
            )?,
            float_meta(
                "stereo_width",
                "立体声宽度",
                "合唱",
                0.0,
                1.0,
                0.85,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "cutoff_hz",
                "滤波截止",
                "滤波器",
                80.0,
                16000.0,
                1800.0,
                1.0,
                ParamUnit::Hz,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "resonance",
                "滤波共鸣",
                "滤波器",
                0.1,
                8.0,
                0.9,
                0.05,
                ParamUnit::Ratio,
                ParamCurve::Linear,
            )?,
            float_meta(
                "filter_lfo_rate_hz",
                "滤波摆动速率",
                "调制",
                0.05,
                8.0,
                0.35,
                0.05,
                ParamUnit::Hz,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "filter_lfo_depth_hz",
                "滤波摆动深度",
                "调制",
                0.0,
                4000.0,
                600.0,
                10.0,
                ParamUnit::Hz,
                ParamCurve::Linear,
            )?,
            float_meta(
                "attack_ms",
                "起音时间",
                "包络",
                5.0,
                8000.0,
                320.0,
                5.0,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "decay_ms",
                "衰减时间",
                "包络",
                10.0,
                8000.0,
                600.0,
                5.0,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "sustain",
                "延音电平",
                "包络",
                0.0,
                1.0,
                0.78,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "release_ms",
                "释音时间",
                "包络",
                10.0,
                12000.0,
                900.0,
                5.0,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "gain",
                "输出音量",
                "输出",
                0.0,
                2.0,
                0.85,
                0.01,
                ParamUnit::None,
                ParamCurve::Linear,
            )?,
        ],
    })
}

fn build_synth_pluck_descriptor() -> Option<DspNodeDescriptor> {
    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_SYNTH_PLUCK).ok()?,
        display_name: "拨弦合成器".to_owned(),
        category: NodeCategory::Instrument,
        ports: instrument_ports()?,
        params: vec![
            float_meta(
                "damping",
                "琴弦阻尼",
                "琴弦",
                0.0,
                0.99,
                0.35,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "brightness",
                "拨弦明亮度",
                "琴弦",
                0.0,
                1.0,
                0.75,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "decay_factor",
                "余音保持",
                "琴弦",
                0.90,
                0.9995,
                0.992,
                0.0005,
                ParamUnit::Ratio,
                ParamCurve::Linear,
            )?,
            float_meta(
                "pick_position",
                "拨弦位置",
                "琴弦",
                0.05,
                0.5,
                0.22,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "body_resonance",
                "琴箱共鸣",
                "共鸣",
                0.0,
                1.0,
                0.0,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "inharmonicity",
                "弦刚度色散",
                "琴弦",
                0.0,
                1.0,
                0.0,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "mute_amount",
                "手掌制音",
                "琴弦",
                0.0,
                1.0,
                0.0,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "stereo_spread",
                "立体声展宽",
                "输出",
                0.0,
                1.0,
                0.5,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "gain",
                "输出音量",
                "输出",
                0.0,
                2.0,
                0.95,
                0.01,
                ParamUnit::None,
                ParamCurve::Linear,
            )?,
        ],
    })
}

fn build_synth_wind_descriptor() -> Option<DspNodeDescriptor> {
    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_SYNTH_WIND).ok()?,
        display_name: "波导吹管合成器".to_owned(),
        category: NodeCategory::Instrument,
        ports: instrument_ports()?,
        params: vec![
            float_meta(
                "breath_pressure",
                "气息压力",
                "激发",
                0.1,
                1.0,
                0.75,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "reed_stiffness",
                "簧片刚度",
                "激发",
                0.0,
                1.0,
                0.45,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "blow_noise",
                "气息噪声",
                "激发",
                0.0,
                0.5,
                0.12,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "bore_damping",
                "管腔阻尼",
                "管腔",
                0.0,
                0.95,
                0.35,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "attack_ms",
                "起音时间",
                "包络",
                5.0,
                1_000.0,
                45.0,
                1.0,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "release_ms",
                "释音时间",
                "包络",
                10.0,
                2_000.0,
                160.0,
                1.0,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "vibrato_rate_hz",
                "颤音速率",
                "调制",
                0.5,
                12.0,
                5.0,
                0.1,
                ParamUnit::Hz,
                ParamCurve::Linear,
            )?,
            float_meta(
                "vibrato_depth_cents",
                "颤音深度",
                "调制",
                0.0,
                80.0,
                10.0,
                0.5,
                ParamUnit::Cents,
                ParamCurve::Linear,
            )?,
            float_meta(
                "gain",
                "输出音量",
                "输出",
                0.0,
                2.0,
                0.85,
                0.01,
                ParamUnit::None,
                ParamCurve::Linear,
            )?,
        ],
    })
}

fn build_parametric_eq_descriptor() -> Option<DspNodeDescriptor> {
    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_FX_PARAMETRIC_EQ).ok()?,
        display_name: "参数均衡器".to_owned(),
        category: NodeCategory::Fx,
        ports: fx_ports()?,
        params: vec![
            float_meta(
                "low_freq_hz",
                "低频转折频率",
                "低频段",
                20.0,
                1000.0,
                100.0,
                1.0,
                ParamUnit::Hz,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "low_gain_db",
                "低频增益",
                "低频段",
                -18.0,
                18.0,
                0.0,
                0.1,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
            float_meta(
                "mid_freq_hz",
                "中频中心频率",
                "中频段",
                100.0,
                8000.0,
                1000.0,
                1.0,
                ParamUnit::Hz,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "mid_gain_db",
                "中频增益",
                "中频段",
                -18.0,
                18.0,
                0.0,
                0.1,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
            float_meta(
                "mid_q",
                "中频带宽",
                "中频段",
                0.3,
                12.0,
                1.0,
                0.05,
                ParamUnit::Ratio,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "high_freq_hz",
                "高频转折频率",
                "高频段",
                1000.0,
                18000.0,
                8000.0,
                10.0,
                ParamUnit::Hz,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "high_gain_db",
                "高频增益",
                "高频段",
                -18.0,
                18.0,
                0.0,
                0.1,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
            float_meta(
                "output_gain_db",
                "输出增益",
                "输出",
                -24.0,
                24.0,
                0.0,
                0.1,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
            float_meta(
                "mix",
                "干湿混合",
                "输出",
                0.0,
                1.0,
                1.0,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
        ],
    })
}

fn build_svf_filter_descriptor() -> Option<DspNodeDescriptor> {
    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_FX_SVF_FILTER).ok()?,
        display_name: "多模滤波器".to_owned(),
        category: NodeCategory::Fx,
        ports: fx_ports()?,
        params: vec![
            enum_meta(
                "mode",
                "滤波模式",
                "滤波器",
                &["lowpass", "highpass", "bandpass", "notch"],
                "lowpass",
            )?,
            float_meta(
                "cutoff_hz",
                "截止频率",
                "滤波器",
                20.0,
                20000.0,
                4000.0,
                1.0,
                ParamUnit::Hz,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "q",
                "共鸣品质",
                "滤波器",
                0.1,
                18.0,
                0.707,
                0.05,
                ParamUnit::Ratio,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "mix",
                "干湿混合",
                "输出",
                0.0,
                1.0,
                1.0,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
        ],
    })
}

fn build_compressor_descriptor() -> Option<DspNodeDescriptor> {
    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_FX_COMPRESSOR).ok()?,
        display_name: "动态压缩器".to_owned(),
        category: NodeCategory::Fx,
        ports: fx_ports()?,
        params: vec![
            float_meta(
                "threshold_db",
                "压缩阈值",
                "动态",
                -48.0,
                0.0,
                -18.0,
                0.5,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
            float_meta(
                "ratio",
                "压缩比",
                "动态",
                1.0,
                20.0,
                4.0,
                0.1,
                ParamUnit::Ratio,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "knee_db",
                "软拐点宽度",
                "动态",
                0.0,
                12.0,
                6.0,
                0.5,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
            float_meta(
                "attack_ms",
                "启动时间",
                "时间",
                0.5,
                200.0,
                10.0,
                0.5,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "release_ms",
                "释放时间",
                "时间",
                10.0,
                1000.0,
                120.0,
                1.0,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "makeup_gain_db",
                "补偿增益",
                "输出",
                -12.0,
                24.0,
                0.0,
                0.1,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
            float_meta(
                "mix",
                "干湿混合",
                "输出",
                0.0,
                1.0,
                1.0,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
        ],
    })
}

fn build_soft_limiter_descriptor() -> Option<DspNodeDescriptor> {
    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_FX_SOFT_LIMITER).ok()?,
        display_name: "软限幅器".to_owned(),
        category: NodeCategory::Fx,
        ports: fx_ports()?,
        params: vec![
            float_meta(
                "threshold_db",
                "限幅阈值",
                "限幅",
                -36.0,
                0.0,
                -1.5,
                0.1,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
            float_meta(
                "drive_db",
                "输入驱动",
                "限幅",
                0.0,
                24.0,
                0.0,
                0.1,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
            float_meta(
                "output_gain_db",
                "输出增益",
                "输出",
                -24.0,
                6.0,
                0.0,
                0.1,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
        ],
    })
}

fn build_stereo_delay_descriptor() -> Option<DspNodeDescriptor> {
    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_FX_STEREO_DELAY).ok()?,
        display_name: "立体声延迟".to_owned(),
        category: NodeCategory::Fx,
        ports: fx_ports()?,
        params: vec![
            float_meta(
                "delay_l_ms",
                "左声道延迟",
                "时间",
                1.0,
                2000.0,
                250.0,
                1.0,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "delay_r_ms",
                "右声道延迟",
                "时间",
                1.0,
                2000.0,
                375.0,
                1.0,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "feedback",
                "反馈量",
                "反馈",
                0.0,
                0.92,
                0.35,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            bool_meta("ping_pong", "乒乓模式", "反馈", false)?,
            float_meta(
                "damping_hz",
                "高频阻尼",
                "反馈",
                200.0,
                18000.0,
                6000.0,
                10.0,
                ParamUnit::Hz,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "mix",
                "干湿混合",
                "输出",
                0.0,
                1.0,
                0.25,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
        ],
    })
}

fn build_reverb_descriptor() -> Option<DspNodeDescriptor> {
    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_FX_REVERB).ok()?,
        display_name: "空间混响".to_owned(),
        category: NodeCategory::Fx,
        ports: fx_ports()?,
        params: vec![
            float_meta(
                "room_size",
                "空间大小",
                "空间",
                0.1,
                0.98,
                0.72,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "damping",
                "高频阻尼",
                "空间",
                0.0,
                1.0,
                0.45,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "pre_delay_ms",
                "预延迟",
                "空间",
                0.0,
                120.0,
                15.0,
                0.5,
                ParamUnit::Ms,
                ParamCurve::Linear,
            )?,
            float_meta(
                "width",
                "立体声宽度",
                "输出",
                0.0,
                1.0,
                0.85,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "low_cut_hz",
                "湿声低切",
                "滤波",
                20.0,
                500.0,
                80.0,
                1.0,
                ParamUnit::Hz,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "mix",
                "干湿混合",
                "输出",
                0.0,
                1.0,
                0.25,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
        ],
    })
}

fn build_stereo_chorus_descriptor() -> Option<DspNodeDescriptor> {
    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_FX_STEREO_CHORUS).ok()?,
        display_name: "立体声合唱".to_owned(),
        category: NodeCategory::Fx,
        ports: fx_ports()?,
        params: vec![
            float_meta(
                "rate_hz",
                "调制速率",
                "调制",
                0.05,
                8.0,
                0.8,
                0.05,
                ParamUnit::Hz,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "depth_ms",
                "调制深度",
                "调制",
                0.0,
                15.0,
                4.0,
                0.1,
                ParamUnit::Ms,
                ParamCurve::Linear,
            )?,
            float_meta(
                "delay_ms",
                "基础延迟",
                "延迟",
                2.0,
                25.0,
                10.0,
                0.1,
                ParamUnit::Ms,
                ParamCurve::Linear,
            )?,
            float_meta(
                "feedback",
                "反馈量",
                "延迟",
                0.0,
                0.7,
                0.15,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "stereo_width",
                "立体声宽度",
                "输出",
                0.0,
                2.0,
                1.0,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "mix",
                "干湿混合",
                "输出",
                0.0,
                1.0,
                0.35,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
        ],
    })
}

fn build_stereo_imager_descriptor() -> Option<DspNodeDescriptor> {
    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_FX_STEREO_IMAGER).ok()?,
        display_name: "立体声成像器".to_owned(),
        category: NodeCategory::Fx,
        ports: fx_ports()?,
        params: vec![
            float_meta(
                "mono_bass_hz",
                "低频单声道分频",
                "分频",
                20.0,
                300.0,
                120.0,
                1.0,
                ParamUnit::Hz,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "width",
                "声场宽度",
                "成像",
                0.0,
                2.0,
                1.0,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "balance",
                "左右平衡",
                "成像",
                -1.0,
                1.0,
                0.0,
                0.01,
                ParamUnit::None,
                ParamCurve::Linear,
            )?,
            float_meta(
                "output_gain_db",
                "输出增益",
                "输出",
                -24.0,
                12.0,
                0.0,
                0.1,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
        ],
    })
}
