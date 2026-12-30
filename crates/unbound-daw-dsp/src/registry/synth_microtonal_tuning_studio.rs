use unbound_daw_core::patch::{NodeKindId, PortDirection, PortKind, PortSpec};

use super::{
    DspNodeDescriptor, NODE_KIND_SYNTH_MICROTONAL_TUNING_STUDIO, NodeCategory, PORT_AUDIO_OUT,
    PORT_MIDI_IN, ParamCurve, ParamUnit, bool_meta, enum_meta, float_meta, port,
};

fn tuning_studio_ports() -> Option<Vec<PortSpec>> {
    Some(vec![
        port(PORT_MIDI_IN, PortKind::Midi, PortDirection::Input)?,
        port(PORT_AUDIO_OUT, PortKind::Audio, PortDirection::Output)?,
    ])
}

pub(super) fn build_microtonal_tuning_studio_descriptor() -> Option<DspNodeDescriptor> {
    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_SYNTH_MICROTONAL_TUNING_STUDIO).ok()?,
        display_name: "微分音调律与动态纯律合成器".to_owned(),
        category: NodeCategory::Instrument,
        ports: tuning_studio_ports()?,
        params: vec![
            enum_meta(
                "timbre",
                "试听音色",
                "参考合成器",
                &["pure_sine", "harmonic_organ", "plucked_harp", "warm_epiano"],
                "harmonic_organ",
            )?,
            enum_meta(
                "adaptive_mode",
                "动态纯律模式",
                "动态纯律牵引",
                &[
                    "off",
                    "classic_triads",
                    "full_five_limit",
                    "seven_limit_natural",
                ],
                "classic_triads",
            )?,
            float_meta(
                "adaptive_depth",
                "纯律牵引深度",
                "动态纯律牵引",
                0.0,
                1.0,
                0.75,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            float_meta(
                "adaptive_smooth_ms",
                "牵引平滑时间",
                "动态纯律牵引",
                1.0,
                250.0,
                25.0,
                1.0,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "drift_limit_cents",
                "抗漂移锚定上限",
                "动态纯律牵引",
                0.0,
                100.0,
                20.0,
                0.5,
                ParamUnit::Cents,
                ParamCurve::Linear,
            )?,
            float_meta(
                "reference_a4_hz",
                "参考音高 A4",
                "律制基频",
                380.0,
                480.0,
                440.0,
                0.1,
                ParamUnit::Hz,
                ParamCurve::Linear,
            )?,
            float_meta(
                "master_gain",
                "主输出增益",
                "参考合成器",
                0.0,
                1.0,
                0.75,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            bool_meta("bypass", "旁通", "全局", false)?,
        ],
    })
}
