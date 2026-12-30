use unbound_daw_core::patch::{NodeKindId, PortDirection, PortKind, PortSpec};

use super::{
    DspNodeDescriptor, NODE_KIND_FX_ADAPTIVE_MUSIC_STUDIO, NodeCategory, PORT_AUDIO_IN,
    PORT_AUDIO_OUT, ParamCurve, ParamUnit, bool_meta, enum_meta, float_meta, port,
};

fn fx_ports() -> Option<Vec<PortSpec>> {
    Some(vec![
        port(PORT_AUDIO_IN, PortKind::Audio, PortDirection::Input)?,
        port(PORT_AUDIO_OUT, PortKind::Audio, PortDirection::Output)?,
    ])
}

pub(super) fn build_adaptive_music_studio_descriptor() -> Option<DspNodeDescriptor> {
    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_FX_ADAPTIVE_MUSIC_STUDIO).ok()?,
        display_name: "游戏交互音乐工作室".to_owned(),
        category: NodeCategory::Fx,
        ports: fx_ports()?,
        params: vec![
            float_meta(
                "rtpc_combat",
                "战斗烈度参数",
                "动态参数",
                0.0,
                1.0,
                0.35,
                0.01,
                ParamUnit::None,
                ParamCurve::Linear,
            )?,
            float_meta(
                "rtpc_danger",
                "环境危险度参数",
                "动态参数",
                0.0,
                1.0,
                0.20,
                0.01,
                ParamUnit::None,
                ParamCurve::Linear,
            )?,
            float_meta(
                "rtpc_health",
                "角色生命值参数",
                "动态参数",
                0.0,
                1.0,
                0.85,
                0.01,
                ParamUnit::None,
                ParamCurve::Linear,
            )?,
            float_meta(
                "rtpc_weather",
                "天气强度参数",
                "动态参数",
                0.0,
                1.0,
                0.40,
                0.01,
                ParamUnit::None,
                ParamCurve::Linear,
            )?,
            float_meta(
                "layer_smooth_ms",
                "分层增益平滑时间",
                "平滑滤波",
                5.0,
                250.0,
                24.0,
                1.0,
                ParamUnit::Ms,
                ParamCurve::Linear,
            )?,
            float_meta(
                "duck_smooth_ms",
                "提示音闪避平滑时间",
                "平滑滤波",
                5.0,
                250.0,
                18.0,
                1.0,
                ParamUnit::Ms,
                ParamCurve::Linear,
            )?,
            float_meta(
                "stinger_duck_db",
                "提示音闪避衰减量",
                "提示音叠加",
                -24.0,
                0.0,
                -6.0,
                0.5,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
            float_meta(
                "active_segment",
                "活跃乐段编号",
                "水平重编排",
                0.0,
                31.0,
                0.0,
                1.0,
                ParamUnit::None,
                ParamCurve::Linear,
            )?,
            enum_meta(
                "crossfade_curve",
                "交叉淡变曲线",
                "水平重编排",
                &["equal_power", "linear", "logarithmic", "s_curve"],
                "equal_power",
            )?,
            bool_meta("bypass", "旁通开关", "全局", false)?,
        ],
    })
}
