use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamSpec, ParamValue, PortDirection,
    PortKind, PortName, PortSpec,
};

use crate::registry::{
    DspNodeDescriptor, DspParamMeta, NodeCategory, PORT_AUDIO_OUT, PORT_MIDI_IN, ParamCurve,
    ParamUnit,
};

use super::NODE_KIND_SYNTH_FM4;
use super::params::{
    FM4_OPERATOR_COUNT, MAX_OP_ATTACK_MS, MAX_OP_DECAY_MS, MAX_OP_DETUNE_CENTS, MAX_OP_FIXED_HZ,
    MAX_OP_RATIO, MAX_OP_RELEASE_MS, MIN_OP_ATTACK_MS, MIN_OP_DECAY_MS, MIN_OP_DETUNE_CENTS,
    MIN_OP_FIXED_HZ, MIN_OP_RATIO, MIN_OP_RELEASE_MS, SynthFm4Params,
};

pub fn build_synth_fm4_descriptor() -> Option<DspNodeDescriptor> {
    let defaults = SynthFm4Params::default();
    let mut params = Vec::with_capacity(5 + FM4_OPERATOR_COUNT * 11);

    params.push(enum_param(
        "algorithm",
        "算法拓扑",
        "拓扑与调制",
        &[
            "alg1_serial",
            "alg2_dual_mod",
            "alg3_branch_merge",
            "alg4_split_merge",
            "alg5_dual_pairs",
            "alg6_one_to_three",
            "alg7_pair_plus_two",
            "alg8_all_parallel",
        ],
        defaults.algorithm.topology().id,
    )?);
    params.push(float_param(
        "feedback",
        "OP4 自反馈",
        "拓扑与调制",
        0.0,
        1.0,
        defaults.feedback,
        0.01,
        ParamUnit::Percent,
        ParamCurve::Linear,
    )?);
    params.push(float_param(
        "master_mod_depth",
        "全局调制深度",
        "拓扑与调制",
        0.0,
        2.0,
        defaults.master_mod_depth,
        0.01,
        ParamUnit::Ratio,
        ParamCurve::Linear,
    )?);
    params.push(float_param(
        "stereo_spread",
        "立体声展宽",
        "输出",
        0.0,
        1.0,
        defaults.stereo_spread,
        0.01,
        ParamUnit::Percent,
        ParamCurve::Linear,
    )?);
    params.push(float_param(
        "gain",
        "输出音量",
        "输出",
        0.0,
        2.0,
        defaults.gain,
        0.01,
        ParamUnit::None,
        ParamCurve::Linear,
    )?);

    let op_groups = ["算子 1", "算子 2", "算子 3", "算子 4"];
    for (idx, group) in op_groups.iter().enumerate() {
        let op_num = idx + 1;
        let op = defaults.operators[idx];
        params.push(float_param(
            &format!("op{op_num}_fixed_mode"),
            &format!("算子 {op_num} 定频模式"),
            group,
            0.0,
            1.0,
            0.0,
            1.0,
            ParamUnit::None,
            ParamCurve::Linear,
        )?);
        params.push(float_param(
            &format!("op{op_num}_ratio"),
            &format!("算子 {op_num} 倍率"),
            group,
            MIN_OP_RATIO,
            MAX_OP_RATIO,
            op.ratio,
            0.01,
            ParamUnit::Ratio,
            ParamCurve::Logarithmic,
        )?);
        params.push(float_param(
            &format!("op{op_num}_fixed_hz"),
            &format!("算子 {op_num} 定频"),
            group,
            MIN_OP_FIXED_HZ,
            MAX_OP_FIXED_HZ,
            op.fixed_hz,
            1.0,
            ParamUnit::Hz,
            ParamCurve::Logarithmic,
        )?);
        params.push(float_param(
            &format!("op{op_num}_detune_cents"),
            &format!("算子 {op_num} 音分微调"),
            group,
            MIN_OP_DETUNE_CENTS,
            MAX_OP_DETUNE_CENTS,
            op.detune_cents,
            0.5,
            ParamUnit::Cents,
            ParamCurve::Linear,
        )?);
        params.push(float_param(
            &format!("op{op_num}_level"),
            &format!("算子 {op_num} 电平"),
            group,
            0.0,
            1.0,
            op.level,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?);
        params.push(float_param(
            &format!("op{op_num}_attack_ms"),
            &format!("算子 {op_num} 起音时间"),
            group,
            MIN_OP_ATTACK_MS,
            MAX_OP_ATTACK_MS,
            op.attack_ms,
            0.5,
            ParamUnit::Ms,
            ParamCurve::Logarithmic,
        )?);
        params.push(float_param(
            &format!("op{op_num}_decay_ms"),
            &format!("算子 {op_num} 衰减时间"),
            group,
            MIN_OP_DECAY_MS,
            MAX_OP_DECAY_MS,
            op.decay_ms,
            1.0,
            ParamUnit::Ms,
            ParamCurve::Logarithmic,
        )?);
        params.push(float_param(
            &format!("op{op_num}_sustain"),
            &format!("算子 {op_num} 延音电平"),
            group,
            0.0,
            1.0,
            op.sustain,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?);
        params.push(float_param(
            &format!("op{op_num}_release_ms"),
            &format!("算子 {op_num} 释音时间"),
            group,
            MIN_OP_RELEASE_MS,
            MAX_OP_RELEASE_MS,
            op.release_ms,
            1.0,
            ParamUnit::Ms,
            ParamCurve::Logarithmic,
        )?);
        params.push(float_param(
            &format!("op{op_num}_vel_sens"),
            &format!("算子 {op_num} 力度灵敏度"),
            group,
            0.0,
            1.0,
            op.vel_sens,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?);
        params.push(float_param(
            &format!("op{op_num}_key_follow"),
            &format!("算子 {op_num} 键位跟随"),
            group,
            0.0,
            1.0,
            op.key_follow,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?);
    }

    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_SYNTH_FM4).ok()?,
        display_name: "4 算子 FM 合成器".to_owned(),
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
fn float_param(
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

fn enum_param(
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
