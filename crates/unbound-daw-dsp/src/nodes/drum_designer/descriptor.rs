use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamSpec, ParamValue, PortDirection,
    PortKind, PortName, PortSpec,
};

use crate::nodes::drum_designer::config::{
    DRUM_DESIGNER_PAD_COUNT, MAX_DRUM_CHOKE_FADE_MS, MAX_PAD_FILTER_CUTOFF_HZ, MAX_PAD_FILTER_Q,
    MAX_PITCH_ENV_DECAY_MS, MAX_PITCH_ENV_ST, MIN_DRUM_CHOKE_FADE_MS, MIN_PAD_FILTER_CUTOFF_HZ,
    MIN_PAD_FILTER_Q, MIN_PITCH_ENV_DECAY_MS, MIN_PITCH_ENV_ST, NODE_KIND_DRUM_DESIGNER,
};
use crate::registry::{
    DspNodeDescriptor, DspParamMeta, NodeCategory, PORT_AUDIO_OUT, PORT_MIDI_IN, ParamCurve,
    ParamUnit,
};
use crate::smoother::param_key_hash;

pub const HASH_MASTER_GAIN: u64 = param_key_hash("gain");
pub const HASH_MASTER_DRIVE: u64 = param_key_hash("master_drive");
pub const HASH_MASTER_PUNCH: u64 = param_key_hash("master_punch");
pub const HASH_CHOKE_FADE_MS: u64 = param_key_hash("choke_fade_ms");
pub const HASH_ROUND_ROBIN_MODE: u64 = param_key_hash("round_robin_mode");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadParamKind {
    Gain,
    Pan,
    PitchEnvSt,
    PitchEnvDecayMs,
    FineTuneCents,
    AttackPunch,
    ClickBlend,
    BodySustain,
    Drive,
    FilterMode,
    FilterCutoffHz,
    FilterQ,
    SendA,
    SendB,
    ChokeFadeMs,
}

#[derive(Debug, Clone, Copy)]
pub struct PadParamHashEntry {
    pub hash: u64,
    pub pad_index: u8,
    pub kind: PadParamKind,
}

pub const PAD_PARAM_FIELDS_PER_PAD: usize = 15;
pub const PAD_PARAM_HASH_TABLE_LEN: usize = DRUM_DESIGNER_PAD_COUNT * PAD_PARAM_FIELDS_PER_PAD;

pub fn build_pad_param_hash_table() -> [PadParamHashEntry; PAD_PARAM_HASH_TABLE_LEN] {
    let mut table = [PadParamHashEntry {
        hash: 0,
        pad_index: 0,
        kind: PadParamKind::Gain,
    }; PAD_PARAM_HASH_TABLE_LEN];
    let suffixes: [(&str, PadParamKind); PAD_PARAM_FIELDS_PER_PAD] = [
        ("gain", PadParamKind::Gain),
        ("pan", PadParamKind::Pan),
        ("pitch_env_st", PadParamKind::PitchEnvSt),
        ("pitch_env_decay_ms", PadParamKind::PitchEnvDecayMs),
        ("fine_tune_cents", PadParamKind::FineTuneCents),
        ("attack_punch", PadParamKind::AttackPunch),
        ("click_blend", PadParamKind::ClickBlend),
        ("body_sustain", PadParamKind::BodySustain),
        ("drive", PadParamKind::Drive),
        ("filter_mode", PadParamKind::FilterMode),
        ("filter_cutoff_hz", PadParamKind::FilterCutoffHz),
        ("filter_q", PadParamKind::FilterQ),
        ("send_a", PadParamKind::SendA),
        ("send_b", PadParamKind::SendB),
        ("choke_fade_ms", PadParamKind::ChokeFadeMs),
    ];

    let mut cursor = 0;
    let mut pad_index = 0;
    while pad_index < DRUM_DESIGNER_PAD_COUNT {
        let mut field_index = 0;
        while field_index < PAD_PARAM_FIELDS_PER_PAD {
            let (suffix, kind) = suffixes[field_index];
            let hash = pad_param_key_hash(pad_index, suffix);
            table[cursor] = PadParamHashEntry {
                hash,
                pad_index: pad_index as u8,
                kind,
            };
            cursor += 1;
            field_index += 1;
        }
        pad_index += 1;
    }
    table
}

pub fn pad_param_key(pad_index: usize, suffix: &str) -> String {
    format!("pad_{pad_index:02}_{suffix}")
}

pub fn pad_param_key_hash(pad_index: usize, suffix: &str) -> u64 {
    let key = pad_param_key(pad_index, suffix);
    param_key_hash(&key)
}

pub fn build_drum_designer_descriptor() -> Option<DspNodeDescriptor> {
    let mut params = Vec::with_capacity(5 + PAD_PARAM_HASH_TABLE_LEN);
    params.push(float_meta(
        "gain",
        "总增益",
        "总控",
        0.0,
        2.0,
        1.0,
        0.01,
        ParamUnit::None,
        ParamCurve::Linear,
    )?);
    params.push(float_meta(
        "master_drive",
        "总线饱和",
        "总控",
        0.0,
        1.0,
        0.15,
        0.01,
        ParamUnit::Percent,
        ParamCurve::Linear,
    )?);
    params.push(float_meta(
        "master_punch",
        "总线冲击",
        "总控",
        0.0,
        1.0,
        0.35,
        0.01,
        ParamUnit::Percent,
        ParamCurve::Linear,
    )?);
    params.push(float_meta(
        "choke_fade_ms",
        "消音淡出",
        "消音组",
        MIN_DRUM_CHOKE_FADE_MS,
        MAX_DRUM_CHOKE_FADE_MS,
        8.0,
        0.5,
        ParamUnit::Ms,
        ParamCurve::Linear,
    )?);
    params.push(enum_meta(
        "round_robin_mode",
        "轮询策略",
        "多层引擎",
        &["sequential", "deterministic_random", "no_repeat"],
        "sequential",
    )?);

    for pad_index in 0..DRUM_DESIGNER_PAD_COUNT {
        let group = format!("鼓垫 {:02}", pad_index + 1);
        params.push(float_meta(
            &pad_param_key(pad_index, "gain"),
            "单垫增益",
            &group,
            0.0,
            2.0,
            0.9,
            0.01,
            ParamUnit::None,
            ParamCurve::Linear,
        )?);
        params.push(float_meta(
            &pad_param_key(pad_index, "pan"),
            "单垫声像",
            &group,
            -1.0,
            1.0,
            0.0,
            0.01,
            ParamUnit::None,
            ParamCurve::Linear,
        )?);
        params.push(float_meta(
            &pad_param_key(pad_index, "pitch_env_st"),
            "音高包络半音",
            &group,
            MIN_PITCH_ENV_ST,
            MAX_PITCH_ENV_ST,
            0.0,
            0.5,
            ParamUnit::None,
            ParamCurve::Linear,
        )?);
        params.push(float_meta(
            &pad_param_key(pad_index, "pitch_env_decay_ms"),
            "音高包络衰减",
            &group,
            MIN_PITCH_ENV_DECAY_MS,
            MAX_PITCH_ENV_DECAY_MS,
            35.0,
            1.0,
            ParamUnit::Ms,
            ParamCurve::Logarithmic,
        )?);
        params.push(float_meta(
            &pad_param_key(pad_index, "fine_tune_cents"),
            "基频微调",
            &group,
            -100.0,
            100.0,
            0.0,
            1.0,
            ParamUnit::Cents,
            ParamCurve::Linear,
        )?);
        params.push(float_meta(
            &pad_param_key(pad_index, "attack_punch"),
            "瞬态冲击",
            &group,
            0.0,
            1.0,
            0.35,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?);
        params.push(float_meta(
            &pad_param_key(pad_index, "click_blend"),
            "点击瞬态混合",
            &group,
            0.0,
            1.0,
            0.20,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?);
        params.push(float_meta(
            &pad_param_key(pad_index, "body_sustain"),
            "鼓体延音",
            &group,
            0.0,
            1.0,
            0.50,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?);
        params.push(float_meta(
            &pad_param_key(pad_index, "drive"),
            "软饱和染色",
            &group,
            0.0,
            1.0,
            0.15,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?);
        params.push(enum_meta(
            &pad_param_key(pad_index, "filter_mode"),
            "滤波模式",
            &group,
            &["lowpass", "highpass", "bandpass"],
            "lowpass",
        )?);
        params.push(float_meta(
            &pad_param_key(pad_index, "filter_cutoff_hz"),
            "滤波截止频率",
            &group,
            MIN_PAD_FILTER_CUTOFF_HZ,
            MAX_PAD_FILTER_CUTOFF_HZ,
            16_000.0,
            10.0,
            ParamUnit::Hz,
            ParamCurve::Logarithmic,
        )?);
        params.push(float_meta(
            &pad_param_key(pad_index, "filter_q"),
            "滤波共振 Q",
            &group,
            MIN_PAD_FILTER_Q,
            MAX_PAD_FILTER_Q,
            0.707,
            0.05,
            ParamUnit::Ratio,
            ParamCurve::Logarithmic,
        )?);
        params.push(float_meta(
            &pad_param_key(pad_index, "send_a"),
            "辅助发送 A",
            &group,
            0.0,
            1.0,
            0.20,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?);
        params.push(float_meta(
            &pad_param_key(pad_index, "send_b"),
            "辅助发送 B",
            &group,
            0.0,
            1.0,
            0.15,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?);
        params.push(float_meta(
            &pad_param_key(pad_index, "choke_fade_ms"),
            "单垫消音淡出",
            &group,
            MIN_DRUM_CHOKE_FADE_MS,
            MAX_DRUM_CHOKE_FADE_MS,
            8.0,
            0.5,
            ParamUnit::Ms,
            ParamCurve::Linear,
        )?);
    }

    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_DRUM_DESIGNER).ok()?,
        display_name: "多层鼓组设计器".to_owned(),
        category: NodeCategory::Instrument,
        ports: vec![
            PortSpec {
                name: PortName::new(PORT_MIDI_IN).ok()?,
                kind: PortKind::Midi,
                direction: PortDirection::Input,
            },
            PortSpec {
                name: PortName::new(PORT_AUDIO_OUT).ok()?,
                kind: PortKind::Audio,
                direction: PortDirection::Output,
            },
        ],
        params,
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
