use unbound_daw_core::patch::{NodeKindId, PortDirection, PortKind, PortSpec};

use super::{
    DspNodeDescriptor, NODE_KIND_FX_SESSION_LAUNCH_STUDIO, NodeCategory, PORT_AUDIO_IN,
    PORT_AUDIO_OUT, ParamCurve, ParamUnit, enum_meta, float_meta, port,
};

fn fx_ports() -> Option<Vec<PortSpec>> {
    Some(vec![
        port(PORT_AUDIO_IN, PortKind::Audio, PortDirection::Input)?,
        port(PORT_AUDIO_OUT, PortKind::Audio, PortDirection::Output)?,
    ])
}

pub(super) fn build_session_launch_studio_descriptor() -> Option<DspNodeDescriptor> {
    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_FX_SESSION_LAUNCH_STUDIO).ok()?,
        display_name: "现场片段发射工作室".to_owned(),
        category: NodeCategory::Fx,
        ports: fx_ports()?,
        params: vec![
            enum_meta(
                "global_quantize",
                "全局发射量化",
                "量化控制",
                &[
                    "none",
                    "sixteenth",
                    "eighth",
                    "quarter",
                    "half",
                    "bar1",
                    "bar2",
                    "bar4",
                    "bar8",
                ],
                "bar1",
            )?,
            float_meta(
                "target_bpm",
                "目标演播速度",
                "速度与相位",
                20.0,
                400.0,
                120.0,
                0.5,
                ParamUnit::Ratio,
                ParamCurve::Linear,
            )?,
            float_meta(
                "crossfade_samples",
                "连奏等功率淡变采样",
                "切换控制",
                64.0,
                2_400.0,
                240.0,
                1.0,
                ParamUnit::Ratio,
                ParamCurve::Linear,
            )?,
            float_meta(
                "phase_lock_gain",
                "节拍相位锁相增益",
                "速度与相位",
                0.0,
                1.0,
                0.25,
                0.01,
                ParamUnit::Ratio,
                ParamCurve::Linear,
            )?,
            float_meta(
                "dry_wet_mix",
                "干湿混合比例",
                "输出控制",
                0.0,
                1.0,
                1.0,
                0.01,
                ParamUnit::Ratio,
                ParamCurve::Linear,
            )?,
            float_meta(
                "output_gain_db",
                "发射总输出增益",
                "输出控制",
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
