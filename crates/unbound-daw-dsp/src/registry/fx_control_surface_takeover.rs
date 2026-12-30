use unbound_daw_core::patch::{NodeKindId, PortDirection, PortKind, PortSpec};

use super::{
    DspNodeDescriptor, NODE_KIND_FX_CONTROL_SURFACE_TAKEOVER, NodeCategory, PORT_AUDIO_IN,
    PORT_AUDIO_OUT, ParamCurve, ParamUnit, bool_meta, enum_meta, float_meta, port,
};

fn fx_ports() -> Option<Vec<PortSpec>> {
    Some(vec![
        port(PORT_AUDIO_IN, PortKind::Audio, PortDirection::Input)?,
        port(PORT_AUDIO_OUT, PortKind::Audio, PortDirection::Output)?,
    ])
}

pub(super) fn build_control_surface_takeover_descriptor() -> Option<DspNodeDescriptor> {
    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_FX_CONTROL_SURFACE_TAKEOVER).ok()?,
        display_name: "硬件控台电动推子接管".to_owned(),
        category: NodeCategory::Fx,
        ports: fx_ports()?,
        params: vec![
            enum_meta(
                "takeover_mode",
                "软接管模式",
                "接管控制",
                &[
                    "jump",
                    "pick_up",
                    "value_scaling",
                    "relative_twos_comp",
                    "relative_binary_offset",
                    "relative_sign_mag",
                ],
                "pick_up",
            )?,
            enum_meta(
                "smoother_mode",
                "平滑器类型",
                "平滑滤波",
                &["one_pole", "critically_damped"],
                "critically_damped",
            )?,
            float_meta(
                "smooth_tau_ms",
                "平滑时间常数",
                "平滑滤波",
                1.0,
                200.0,
                12.0,
                0.5,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "feedback_interval_ms",
                "反馈限频间隔",
                "反馈保护",
                2.0,
                50.0,
                8.0,
                0.5,
                ParamUnit::Ms,
                ParamCurve::Linear,
            )?,
            float_meta(
                "hysteresis_deadband",
                "防回环死区",
                "反馈保护",
                0.0,
                0.05,
                0.000_153,
                0.0001,
                ParamUnit::Ratio,
                ParamCurve::Linear,
            )?,
            float_meta(
                "master_trim_db",
                "主控增益微调",
                "输出增益",
                -24.0,
                12.0,
                0.0,
                0.1,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
            float_meta(
                "active_channel",
                "当前焦点通道",
                "接管控制",
                0.0,
                15.0,
                0.0,
                1.0,
                ParamUnit::Ratio,
                ParamCurve::Linear,
            )?,
            float_meta(
                "hardware_target",
                "硬件推子目标值",
                "接管控制",
                0.0,
                1.0,
                0.75,
                0.001,
                ParamUnit::Ratio,
                ParamCurve::Linear,
            )?,
            float_meta(
                "host_target",
                "宿主参数目标值",
                "接管控制",
                0.0,
                1.0,
                0.75,
                0.001,
                ParamUnit::Ratio,
                ParamCurve::Linear,
            )?,
            bool_meta("fader_touched", "推子触摸锁定", "反馈保护", false)?,
        ],
    })
}
