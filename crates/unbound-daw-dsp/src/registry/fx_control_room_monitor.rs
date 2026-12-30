use unbound_daw_core::patch::NodeKindId;

use super::{
    DspNodeDescriptor, NODE_KIND_FX_CONTROL_ROOM_MONITOR, NodeCategory, ParamCurve, ParamUnit,
    bool_meta, enum_meta, float_meta, fx_ports,
};

pub(super) fn build_control_room_monitor_descriptor() -> Option<DspNodeDescriptor> {
    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_FX_CONTROL_ROOM_MONITOR).ok()?,
        display_name: "控制室监听与耳机声场".to_owned(),
        category: NodeCategory::Fx,
        ports: fx_ports()?,
        params: vec![
            enum_meta(
                "active_slot",
                "监听输出槽位",
                "控制室矩阵",
                &["speaker_a", "speaker_b", "speaker_c", "headphones"],
                "speaker_a",
            )?,
            float_meta(
                "master_level_db",
                "主监听音量",
                "控制室矩阵",
                -80.0,
                12.0,
                0.0,
                0.5,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
            bool_meta("dim_active", "监听压低", "控制室矩阵", false)?,
            float_meta(
                "dim_amount_db",
                "压低衰减量",
                "控制室矩阵",
                -30.0,
                -6.0,
                -20.0,
                0.5,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
            bool_meta("mute_active", "监听静音", "控制室矩阵", false)?,
            enum_meta(
                "channel_check",
                "声道检查模式",
                "诊断工具",
                &[
                    "stereo",
                    "mono_sum",
                    "left_only",
                    "right_only",
                    "side_diff",
                    "polarity_invert_left",
                    "polarity_invert_right",
                    "swap_lr",
                ],
                "stereo",
            )?,
            enum_meta(
                "band_solo",
                "频段独听模式",
                "诊断工具",
                &["full_range", "sub", "low_mid", "high_mid", "air"],
                "full_range",
            )?,
            enum_meta(
                "k_scale",
                "响度标尺模式",
                "标尺表",
                &["k12", "k14", "k20"],
                "k14",
            )?,
            bool_meta("talkback_active", "对讲激活", "对讲与返听", false)?,
            bool_meta("crossfeed_enabled", "声场交叠启用", "耳机虚拟声场", false)?,
            float_meta(
                "crossfeed_amount",
                "声场交叠强度",
                "耳机虚拟声场",
                0.0,
                1.0,
                0.65,
                0.01,
                ParamUnit::Ratio,
                ParamCurve::Linear,
            )?,
            enum_meta(
                "speaker_sim",
                "扬声器环境模拟",
                "耳机虚拟声场",
                &["bypass", "nearfield", "car_cabin", "smartphone", "club_pa"],
                "bypass",
            )?,
            bool_meta("offline_bypass", "离线导出旁路", "导出安全", true)?,
        ],
    })
}
