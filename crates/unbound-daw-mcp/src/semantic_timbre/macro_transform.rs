use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use unbound_daw_core::bus::Command;
use unbound_daw_core::id::{PatchNodeId, TrackId};
use unbound_daw_core::model::{Project, Track};
use unbound_daw_core::patch::{FiniteF64, ParamKey, ParamSpec, ParamValue, PatchNode};
use unbound_daw_dsp::registry::{
    DspNodeRegistry, NODE_KIND_DRUM_KIT, NODE_KIND_FX_COMPRESSOR, NODE_KIND_FX_PARAMETRIC_EQ,
    NODE_KIND_FX_REVERB, NODE_KIND_FX_SOFT_LIMITER, NODE_KIND_FX_STEREO_CHORUS,
    NODE_KIND_FX_STEREO_DELAY, NODE_KIND_FX_STEREO_IMAGER, NODE_KIND_FX_SVF_FILTER,
    NODE_KIND_OUTPUT, NODE_KIND_SYNTH_BASS, NODE_KIND_SYNTH_LEAD, NODE_KIND_SYNTH_PAD,
    NODE_KIND_SYNTH_PLUCK, NODE_KIND_SYNTH_POLY, NODE_KIND_SYNTH_WIND,
};

use crate::error::McpError;
use crate::semantic_timbre::descriptors::round4;
use crate::semantic_timbre::lexicon::{
    ResolvedStyleInstruction, StyleMacroId, supported_semantic_node_kinds,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParamChangeDetail {
    pub node_id: u64,
    pub node_kind: String,
    pub param_id: String,
    pub before: f64,
    pub after: f64,
    pub delta: f64,
    pub rationale_tag: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeDiagnostic {
    pub node_id: u64,
    pub node_kind: String,
    pub status: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MacroTransformPlan {
    pub changes: Vec<ParamChangeDetail>,
    pub node_diagnostics: Vec<NodeDiagnostic>,
}

#[derive(Debug, Clone, Copy)]
enum DeltaOp {
    Add(f64),
    MulPow2(f64),
}

#[derive(Debug, Clone, Copy)]
struct ParamRule {
    param_id: &'static str,
    op: DeltaOp,
    rationale: &'static str,
}

fn rules_for_node(kind: &str, macro_id: StyleMacroId) -> &'static [ParamRule] {
    match (kind, macro_id) {
        (NODE_KIND_FX_PARAMETRIC_EQ, StyleMacroId::Warmer) => &[
            ParamRule {
                param_id: "low_gain_db",
                op: DeltaOp::Add(4.5),
                rationale: "warmer:low_shelf_boost",
            },
            ParamRule {
                param_id: "high_gain_db",
                op: DeltaOp::Add(-2.0),
                rationale: "warmer:high_shelf_tame",
            },
        ],
        (NODE_KIND_FX_PARAMETRIC_EQ, StyleMacroId::Cooler) => &[
            ParamRule {
                param_id: "low_gain_db",
                op: DeltaOp::Add(-4.0),
                rationale: "cooler:low_shelf_cut",
            },
            ParamRule {
                param_id: "high_gain_db",
                op: DeltaOp::Add(2.0),
                rationale: "cooler:high_shelf_lift",
            },
        ],
        (NODE_KIND_FX_PARAMETRIC_EQ, StyleMacroId::Brighter) => &[
            ParamRule {
                param_id: "high_gain_db",
                op: DeltaOp::Add(5.0),
                rationale: "brighter:high_shelf_boost",
            },
            ParamRule {
                param_id: "mid_gain_db",
                op: DeltaOp::Add(1.5),
                rationale: "brighter:presence_lift",
            },
            ParamRule {
                param_id: "high_freq_hz",
                op: DeltaOp::Add(1200.0),
                rationale: "brighter:high_band_extend",
            },
        ],
        (NODE_KIND_FX_PARAMETRIC_EQ, StyleMacroId::Darker) => &[
            ParamRule {
                param_id: "high_gain_db",
                op: DeltaOp::Add(-5.5),
                rationale: "darker:high_shelf_cut",
            },
            ParamRule {
                param_id: "mid_gain_db",
                op: DeltaOp::Add(-1.5),
                rationale: "darker:presence_tame",
            },
        ],
        (NODE_KIND_FX_PARAMETRIC_EQ, StyleMacroId::Punchier) => &[
            ParamRule {
                param_id: "low_gain_db",
                op: DeltaOp::Add(2.5),
                rationale: "punchier:low_weight_boost",
            },
            ParamRule {
                param_id: "mid_gain_db",
                op: DeltaOp::Add(1.5),
                rationale: "punchier:attack_mid_boost",
            },
        ],
        (NODE_KIND_FX_PARAMETRIC_EQ, StyleMacroId::Softer) => &[
            ParamRule {
                param_id: "high_gain_db",
                op: DeltaOp::Add(-2.5),
                rationale: "softer:high_edge_tame",
            },
            ParamRule {
                param_id: "mid_gain_db",
                op: DeltaOp::Add(-1.5),
                rationale: "softer:mid_hardness_tame",
            },
        ],
        (NODE_KIND_FX_PARAMETRIC_EQ, StyleMacroId::Tighter) => &[
            ParamRule {
                param_id: "low_gain_db",
                op: DeltaOp::Add(-2.5),
                rationale: "tighter:low_mud_trim",
            },
            ParamRule {
                param_id: "mid_q",
                op: DeltaOp::Add(0.8),
                rationale: "tighter:mid_focus_q",
            },
        ],
        (NODE_KIND_FX_PARAMETRIC_EQ, StyleMacroId::Denser) => &[
            ParamRule {
                param_id: "low_gain_db",
                op: DeltaOp::Add(3.0),
                rationale: "denser:low_body_boost",
            },
            ParamRule {
                param_id: "mid_gain_db",
                op: DeltaOp::Add(2.0),
                rationale: "denser:mid_fill_boost",
            },
        ],
        (NODE_KIND_FX_PARAMETRIC_EQ, StyleMacroId::Airier) => &[
            ParamRule {
                param_id: "high_gain_db",
                op: DeltaOp::Add(4.5),
                rationale: "airier:air_band_boost",
            },
            ParamRule {
                param_id: "high_freq_hz",
                op: DeltaOp::Add(2500.0),
                rationale: "airier:air_shelf_shift_up",
            },
            ParamRule {
                param_id: "low_gain_db",
                op: DeltaOp::Add(-1.5),
                rationale: "airier:low_weight_lighten",
            },
        ],
        (NODE_KIND_FX_PARAMETRIC_EQ, StyleMacroId::Cleaner) => &[
            ParamRule {
                param_id: "low_gain_db",
                op: DeltaOp::Add(-2.0),
                rationale: "cleaner:low_mud_clean",
            },
            ParamRule {
                param_id: "mid_gain_db",
                op: DeltaOp::Add(-1.0),
                rationale: "cleaner:boxiness_trim",
            },
            ParamRule {
                param_id: "high_gain_db",
                op: DeltaOp::Add(1.5),
                rationale: "cleaner:clarity_lift",
            },
        ],

        (NODE_KIND_FX_SVF_FILTER, StyleMacroId::Warmer) => &[ParamRule {
            param_id: "cutoff_hz",
            op: DeltaOp::MulPow2(-0.7),
            rationale: "warmer:filter_cutoff_tame",
        }],
        (NODE_KIND_FX_SVF_FILTER, StyleMacroId::Cooler) => &[ParamRule {
            param_id: "cutoff_hz",
            op: DeltaOp::MulPow2(0.6),
            rationale: "cooler:filter_cutoff_open",
        }],
        (NODE_KIND_FX_SVF_FILTER, StyleMacroId::Brighter) => &[ParamRule {
            param_id: "cutoff_hz",
            op: DeltaOp::MulPow2(1.2),
            rationale: "brighter:filter_cutoff_open",
        }],
        (NODE_KIND_FX_SVF_FILTER, StyleMacroId::Darker) => &[ParamRule {
            param_id: "cutoff_hz",
            op: DeltaOp::MulPow2(-1.2),
            rationale: "darker:filter_cutoff_close",
        }],
        (NODE_KIND_FX_SVF_FILTER, StyleMacroId::Punchier) => &[
            ParamRule {
                param_id: "q",
                op: DeltaOp::Add(0.9),
                rationale: "punchier:filter_resonance_bite",
            },
            ParamRule {
                param_id: "cutoff_hz",
                op: DeltaOp::MulPow2(0.35),
                rationale: "punchier:filter_transient_open",
            },
        ],
        (NODE_KIND_FX_SVF_FILTER, StyleMacroId::Softer) => &[
            ParamRule {
                param_id: "cutoff_hz",
                op: DeltaOp::MulPow2(-0.75),
                rationale: "softer:filter_edge_round",
            },
            ParamRule {
                param_id: "q",
                op: DeltaOp::Add(-0.4),
                rationale: "softer:filter_resonance_relax",
            },
        ],
        (NODE_KIND_FX_SVF_FILTER, StyleMacroId::Airier | StyleMacroId::Cleaner) => &[ParamRule {
            param_id: "cutoff_hz",
            op: DeltaOp::MulPow2(0.85),
            rationale: "airier:filter_air_open",
        }],

        (NODE_KIND_FX_COMPRESSOR, StyleMacroId::Punchier) => &[
            ParamRule {
                param_id: "ratio",
                op: DeltaOp::Add(2.5),
                rationale: "punchier:comp_ratio_snap",
            },
            ParamRule {
                param_id: "threshold_db",
                op: DeltaOp::Add(-5.0),
                rationale: "punchier:comp_threshold_engage",
            },
            ParamRule {
                param_id: "attack_ms",
                op: DeltaOp::Add(10.0),
                rationale: "punchier:comp_attack_let_transient",
            },
            ParamRule {
                param_id: "release_ms",
                op: DeltaOp::Add(-35.0),
                rationale: "punchier:comp_release_fast",
            },
        ],
        (NODE_KIND_FX_COMPRESSOR, StyleMacroId::Softer) => &[
            ParamRule {
                param_id: "ratio",
                op: DeltaOp::Add(-1.5),
                rationale: "softer:comp_ratio_gentle",
            },
            ParamRule {
                param_id: "knee_db",
                op: DeltaOp::Add(3.0),
                rationale: "softer:comp_soft_knee",
            },
            ParamRule {
                param_id: "attack_ms",
                op: DeltaOp::Add(-4.0),
                rationale: "softer:comp_tame_transient",
            },
        ],
        (NODE_KIND_FX_COMPRESSOR, StyleMacroId::Tighter) => &[
            ParamRule {
                param_id: "ratio",
                op: DeltaOp::Add(2.0),
                rationale: "tighter:comp_control_ratio",
            },
            ParamRule {
                param_id: "threshold_db",
                op: DeltaOp::Add(-4.0),
                rationale: "tighter:comp_threshold_tighten",
            },
            ParamRule {
                param_id: "attack_ms",
                op: DeltaOp::Add(-5.0),
                rationale: "tighter:comp_attack_clamp",
            },
            ParamRule {
                param_id: "release_ms",
                op: DeltaOp::Add(-45.0),
                rationale: "tighter:comp_release_tight",
            },
        ],
        (NODE_KIND_FX_COMPRESSOR, StyleMacroId::Denser) => &[
            ParamRule {
                param_id: "threshold_db",
                op: DeltaOp::Add(-6.0),
                rationale: "denser:comp_threshold_glue",
            },
            ParamRule {
                param_id: "ratio",
                op: DeltaOp::Add(2.5),
                rationale: "denser:comp_ratio_glue",
            },
            ParamRule {
                param_id: "makeup_gain_db",
                op: DeltaOp::Add(2.5),
                rationale: "denser:comp_makeup_lift",
            },
        ],
        (NODE_KIND_FX_COMPRESSOR, StyleMacroId::Cleaner) => &[
            ParamRule {
                param_id: "ratio",
                op: DeltaOp::Add(-1.5),
                rationale: "cleaner:comp_ratio_relax",
            },
            ParamRule {
                param_id: "threshold_db",
                op: DeltaOp::Add(4.5),
                rationale: "cleaner:comp_threshold_open",
            },
        ],

        (NODE_KIND_FX_SOFT_LIMITER, StyleMacroId::Warmer) => &[ParamRule {
            param_id: "drive_db",
            op: DeltaOp::Add(3.0),
            rationale: "warmer:harmonic_drive_add",
        }],
        (NODE_KIND_FX_SOFT_LIMITER, StyleMacroId::Denser) => &[
            ParamRule {
                param_id: "drive_db",
                op: DeltaOp::Add(4.5),
                rationale: "denser:limiter_drive_saturate",
            },
            ParamRule {
                param_id: "threshold_db",
                op: DeltaOp::Add(-2.0),
                rationale: "denser:limiter_threshold_press",
            },
        ],
        (NODE_KIND_FX_SOFT_LIMITER, StyleMacroId::Cleaner | StyleMacroId::Softer) => &[
            ParamRule {
                param_id: "drive_db",
                op: DeltaOp::Add(-4.0),
                rationale: "cleaner:limiter_drive_reduce",
            },
            ParamRule {
                param_id: "threshold_db",
                op: DeltaOp::Add(1.5),
                rationale: "cleaner:limiter_headroom_open",
            },
        ],

        (NODE_KIND_FX_STEREO_IMAGER, StyleMacroId::Wider) => &[ParamRule {
            param_id: "width",
            op: DeltaOp::Add(0.55),
            rationale: "wider:stereo_imager_expand",
        }],
        (NODE_KIND_FX_STEREO_IMAGER, StyleMacroId::Airier) => &[ParamRule {
            param_id: "width",
            op: DeltaOp::Add(0.25),
            rationale: "airier:stereo_imager_open",
        }],
        (NODE_KIND_FX_STEREO_IMAGER, StyleMacroId::Narrower) => &[ParamRule {
            param_id: "width",
            op: DeltaOp::Add(-0.55),
            rationale: "narrower:stereo_imager_focus",
        }],
        (NODE_KIND_FX_STEREO_IMAGER, StyleMacroId::Tighter) => &[ParamRule {
            param_id: "width",
            op: DeltaOp::Add(-0.25),
            rationale: "tighter:stereo_imager_center",
        }],
        (NODE_KIND_FX_STEREO_IMAGER, StyleMacroId::Punchier) => &[ParamRule {
            param_id: "width",
            op: DeltaOp::Add(-0.15),
            rationale: "punchier:stereo_center_weight",
        }],

        (NODE_KIND_FX_STEREO_CHORUS, StyleMacroId::Wider) => &[
            ParamRule {
                param_id: "stereo_width",
                op: DeltaOp::Add(0.5),
                rationale: "wider:chorus_width_expand",
            },
            ParamRule {
                param_id: "mix",
                op: DeltaOp::Add(0.18),
                rationale: "wider:chorus_mix_lift",
            },
            ParamRule {
                param_id: "depth_ms",
                op: DeltaOp::Add(2.0),
                rationale: "wider:chorus_depth_increase",
            },
        ],
        (
            NODE_KIND_FX_STEREO_CHORUS,
            StyleMacroId::Narrower | StyleMacroId::Tighter | StyleMacroId::Cleaner,
        ) => &[
            ParamRule {
                param_id: "stereo_width",
                op: DeltaOp::Add(-0.45),
                rationale: "narrower:chorus_width_reduce",
            },
            ParamRule {
                param_id: "mix",
                op: DeltaOp::Add(-0.2),
                rationale: "narrower:chorus_mix_dry",
            },
        ],
        (NODE_KIND_FX_STEREO_CHORUS, StyleMacroId::Warmer | StyleMacroId::Denser) => &[
            ParamRule {
                param_id: "mix",
                op: DeltaOp::Add(0.12),
                rationale: "denser:chorus_layer_blend",
            },
            ParamRule {
                param_id: "depth_ms",
                op: DeltaOp::Add(1.2),
                rationale: "denser:chorus_motion_thick",
            },
        ],

        (NODE_KIND_FX_REVERB, StyleMacroId::Wider) => &[
            ParamRule {
                param_id: "width",
                op: DeltaOp::Add(0.25),
                rationale: "wider:reverb_width_expand",
            },
            ParamRule {
                param_id: "mix",
                op: DeltaOp::Add(0.12),
                rationale: "wider:reverb_space_add",
            },
        ],
        (NODE_KIND_FX_REVERB, StyleMacroId::Airier) => &[
            ParamRule {
                param_id: "mix",
                op: DeltaOp::Add(0.18),
                rationale: "airier:reverb_tail_lift",
            },
            ParamRule {
                param_id: "room_size",
                op: DeltaOp::Add(0.14),
                rationale: "airier:reverb_room_open",
            },
            ParamRule {
                param_id: "damping",
                op: DeltaOp::Add(-0.22),
                rationale: "airier:reverb_high_open",
            },
            ParamRule {
                param_id: "width",
                op: DeltaOp::Add(0.15),
                rationale: "airier:reverb_width_open",
            },
        ],
        (NODE_KIND_FX_REVERB, StyleMacroId::Warmer) => &[
            ParamRule {
                param_id: "damping",
                op: DeltaOp::Add(0.2),
                rationale: "warmer:reverb_high_damp",
            },
            ParamRule {
                param_id: "mix",
                op: DeltaOp::Add(0.08),
                rationale: "warmer:reverb_warm_tail",
            },
        ],
        (
            NODE_KIND_FX_REVERB,
            StyleMacroId::Tighter
            | StyleMacroId::Punchier
            | StyleMacroId::Cleaner
            | StyleMacroId::Narrower,
        ) => &[
            ParamRule {
                param_id: "mix",
                op: DeltaOp::Add(-0.18),
                rationale: "tighter:reverb_mix_dry",
            },
            ParamRule {
                param_id: "room_size",
                op: DeltaOp::Add(-0.15),
                rationale: "tighter:reverb_room_shorten",
            },
        ],

        (NODE_KIND_FX_STEREO_DELAY, StyleMacroId::Wider) => &[ParamRule {
            param_id: "mix",
            op: DeltaOp::Add(0.12),
            rationale: "wider:delay_space_add",
        }],
        (NODE_KIND_FX_STEREO_DELAY, StyleMacroId::Airier) => &[
            ParamRule {
                param_id: "mix",
                op: DeltaOp::Add(0.12),
                rationale: "airier:delay_tail_lift",
            },
            ParamRule {
                param_id: "damping_hz",
                op: DeltaOp::Add(1800.0),
                rationale: "airier:delay_high_open",
            },
        ],
        (NODE_KIND_FX_STEREO_DELAY, StyleMacroId::Warmer | StyleMacroId::Darker) => &[ParamRule {
            param_id: "damping_hz",
            op: DeltaOp::Add(-2000.0),
            rationale: "warmer:delay_high_damp",
        }],
        (NODE_KIND_FX_STEREO_DELAY, StyleMacroId::Tighter | StyleMacroId::Cleaner) => &[
            ParamRule {
                param_id: "mix",
                op: DeltaOp::Add(-0.15),
                rationale: "tighter:delay_mix_dry",
            },
            ParamRule {
                param_id: "feedback",
                op: DeltaOp::Add(-0.15),
                rationale: "tighter:delay_feedback_trim",
            },
        ],

        (NODE_KIND_SYNTH_BASS, StyleMacroId::Warmer) => &[
            ParamRule {
                param_id: "cutoff_hz",
                op: DeltaOp::MulPow2(-0.6),
                rationale: "warmer:bass_cutoff_warm",
            },
            ParamRule {
                param_id: "sub_mix",
                op: DeltaOp::Add(0.2),
                rationale: "warmer:bass_sub_weight",
            },
            ParamRule {
                param_id: "drive",
                op: DeltaOp::Add(1.4),
                rationale: "warmer:bass_harmonic_drive",
            },
        ],
        (NODE_KIND_SYNTH_BASS, StyleMacroId::Cooler) => &[
            ParamRule {
                param_id: "cutoff_hz",
                op: DeltaOp::MulPow2(0.5),
                rationale: "cooler:bass_cutoff_lift",
            },
            ParamRule {
                param_id: "sub_mix",
                op: DeltaOp::Add(-0.2),
                rationale: "cooler:bass_sub_lighten",
            },
        ],
        (NODE_KIND_SYNTH_BASS, StyleMacroId::Brighter) => &[ParamRule {
            param_id: "cutoff_hz",
            op: DeltaOp::MulPow2(1.2),
            rationale: "brighter:bass_cutoff_open",
        }],
        (NODE_KIND_SYNTH_BASS, StyleMacroId::Darker) => &[ParamRule {
            param_id: "cutoff_hz",
            op: DeltaOp::MulPow2(-1.1),
            rationale: "darker:bass_cutoff_close",
        }],
        (NODE_KIND_SYNTH_BASS, StyleMacroId::Punchier) => &[
            ParamRule {
                param_id: "env_amount_hz",
                op: DeltaOp::Add(1800.0),
                rationale: "punchier:bass_filter_env_snap",
            },
            ParamRule {
                param_id: "drive",
                op: DeltaOp::Add(1.2),
                rationale: "punchier:bass_drive_bite",
            },
        ],
        (NODE_KIND_SYNTH_BASS, StyleMacroId::Softer) => &[
            ParamRule {
                param_id: "env_amount_hz",
                op: DeltaOp::Add(-1200.0),
                rationale: "softer:bass_filter_env_gentle",
            },
            ParamRule {
                param_id: "drive",
                op: DeltaOp::Add(-1.2),
                rationale: "softer:bass_drive_smooth",
            },
        ],
        (NODE_KIND_SYNTH_BASS, StyleMacroId::Tighter) => &[
            ParamRule {
                param_id: "decay_ms",
                op: DeltaOp::MulPow2(-0.65),
                rationale: "tighter:bass_decay_shorten",
            },
            ParamRule {
                param_id: "sub_mix",
                op: DeltaOp::Add(-0.15),
                rationale: "tighter:bass_sub_trim",
            },
        ],
        (NODE_KIND_SYNTH_BASS, StyleMacroId::Denser) => &[
            ParamRule {
                param_id: "sub_mix",
                op: DeltaOp::Add(0.22),
                rationale: "denser:bass_sub_fill",
            },
            ParamRule {
                param_id: "drive",
                op: DeltaOp::Add(1.8),
                rationale: "denser:bass_drive_thicken",
            },
        ],
        (NODE_KIND_SYNTH_BASS, StyleMacroId::Cleaner) => &[ParamRule {
            param_id: "drive",
            op: DeltaOp::Add(-1.8),
            rationale: "cleaner:bass_drive_clean",
        }],

        (NODE_KIND_SYNTH_LEAD, StyleMacroId::Warmer) => &[
            ParamRule {
                param_id: "cutoff_hz",
                op: DeltaOp::MulPow2(-0.65),
                rationale: "warmer:lead_cutoff_warm",
            },
            ParamRule {
                param_id: "drive",
                op: DeltaOp::Add(1.4),
                rationale: "warmer:lead_harmonic_drive",
            },
        ],
        (NODE_KIND_SYNTH_LEAD, StyleMacroId::Cooler) => &[
            ParamRule {
                param_id: "cutoff_hz",
                op: DeltaOp::MulPow2(0.55),
                rationale: "cooler:lead_cutoff_cool",
            },
            ParamRule {
                param_id: "drive",
                op: DeltaOp::Add(-1.0),
                rationale: "cooler:lead_drive_clean",
            },
        ],
        (NODE_KIND_SYNTH_LEAD, StyleMacroId::Brighter | StyleMacroId::Airier) => &[ParamRule {
            param_id: "cutoff_hz",
            op: DeltaOp::MulPow2(1.1),
            rationale: "brighter:lead_cutoff_open",
        }],
        (NODE_KIND_SYNTH_LEAD, StyleMacroId::Darker) => &[ParamRule {
            param_id: "cutoff_hz",
            op: DeltaOp::MulPow2(-1.1),
            rationale: "darker:lead_cutoff_close",
        }],
        (NODE_KIND_SYNTH_LEAD, StyleMacroId::Punchier) => &[
            ParamRule {
                param_id: "attack_ms",
                op: DeltaOp::MulPow2(-0.8),
                rationale: "punchier:lead_attack_fast",
            },
            ParamRule {
                param_id: "filter_env_hz",
                op: DeltaOp::Add(2200.0),
                rationale: "punchier:lead_filter_env_snap",
            },
        ],
        (NODE_KIND_SYNTH_LEAD, StyleMacroId::Softer) => &[
            ParamRule {
                param_id: "attack_ms",
                op: DeltaOp::Add(35.0),
                rationale: "softer:lead_attack_smooth",
            },
            ParamRule {
                param_id: "cutoff_hz",
                op: DeltaOp::MulPow2(-0.55),
                rationale: "softer:lead_cutoff_gentle",
            },
        ],
        (NODE_KIND_SYNTH_LEAD, StyleMacroId::Wider) => &[ParamRule {
            param_id: "detune_cents",
            op: DeltaOp::Add(14.0),
            rationale: "wider:lead_detune_spread",
        }],
        (NODE_KIND_SYNTH_LEAD, StyleMacroId::Narrower | StyleMacroId::Cleaner) => &[
            ParamRule {
                param_id: "detune_cents",
                op: DeltaOp::Add(-10.0),
                rationale: "cleaner:lead_detune_focus",
            },
            ParamRule {
                param_id: "drive",
                op: DeltaOp::Add(-1.2),
                rationale: "cleaner:lead_drive_reduce",
            },
        ],
        (NODE_KIND_SYNTH_LEAD, StyleMacroId::Denser) => &[
            ParamRule {
                param_id: "drive",
                op: DeltaOp::Add(1.6),
                rationale: "denser:lead_drive_thick",
            },
            ParamRule {
                param_id: "sustain",
                op: DeltaOp::Add(0.18),
                rationale: "denser:lead_sustain_fill",
            },
        ],
        (NODE_KIND_SYNTH_LEAD, StyleMacroId::Tighter) => &[
            ParamRule {
                param_id: "decay_ms",
                op: DeltaOp::MulPow2(-0.6),
                rationale: "tighter:lead_decay_tight",
            },
            ParamRule {
                param_id: "release_ms",
                op: DeltaOp::MulPow2(-0.6),
                rationale: "tighter:lead_release_tight",
            },
        ],

        (NODE_KIND_SYNTH_PAD, StyleMacroId::Warmer) => &[ParamRule {
            param_id: "cutoff_hz",
            op: DeltaOp::MulPow2(-0.7),
            rationale: "warmer:pad_cutoff_warm",
        }],
        (NODE_KIND_SYNTH_PAD, StyleMacroId::Cooler) => &[ParamRule {
            param_id: "cutoff_hz",
            op: DeltaOp::MulPow2(0.6),
            rationale: "cooler:pad_cutoff_cool",
        }],
        (NODE_KIND_SYNTH_PAD, StyleMacroId::Brighter) => &[ParamRule {
            param_id: "cutoff_hz",
            op: DeltaOp::MulPow2(1.1),
            rationale: "brighter:pad_cutoff_open",
        }],
        (NODE_KIND_SYNTH_PAD, StyleMacroId::Darker) => &[ParamRule {
            param_id: "cutoff_hz",
            op: DeltaOp::MulPow2(-1.1),
            rationale: "darker:pad_cutoff_close",
        }],
        (NODE_KIND_SYNTH_PAD, StyleMacroId::Wider) => &[
            ParamRule {
                param_id: "stereo_width",
                op: DeltaOp::Add(0.35),
                rationale: "wider:pad_stereo_expand",
            },
            ParamRule {
                param_id: "unison_spread_cents",
                op: DeltaOp::Add(12.0),
                rationale: "wider:pad_unison_spread",
            },
        ],
        (NODE_KIND_SYNTH_PAD, StyleMacroId::Narrower) => &[
            ParamRule {
                param_id: "stereo_width",
                op: DeltaOp::Add(-0.4),
                rationale: "narrower:pad_stereo_focus",
            },
            ParamRule {
                param_id: "unison_spread_cents",
                op: DeltaOp::Add(-10.0),
                rationale: "narrower:pad_unison_tight",
            },
        ],
        (NODE_KIND_SYNTH_PAD, StyleMacroId::Airier) => &[
            ParamRule {
                param_id: "cutoff_hz",
                op: DeltaOp::MulPow2(0.8),
                rationale: "airier:pad_cutoff_air",
            },
            ParamRule {
                param_id: "stereo_width",
                op: DeltaOp::Add(0.2),
                rationale: "airier:pad_stereo_open",
            },
        ],
        (NODE_KIND_SYNTH_PAD, StyleMacroId::Punchier | StyleMacroId::Tighter) => &[ParamRule {
            param_id: "attack_ms",
            op: DeltaOp::MulPow2(-1.2),
            rationale: "punchier:pad_attack_fast",
        }],
        (NODE_KIND_SYNTH_PAD, StyleMacroId::Softer) => &[ParamRule {
            param_id: "attack_ms",
            op: DeltaOp::MulPow2(0.8),
            rationale: "softer:pad_attack_slow",
        }],
        (NODE_KIND_SYNTH_PAD, StyleMacroId::Denser) => &[
            ParamRule {
                param_id: "unison_spread_cents",
                op: DeltaOp::Add(10.0),
                rationale: "denser:pad_unison_thick",
            },
            ParamRule {
                param_id: "sustain",
                op: DeltaOp::Add(0.18),
                rationale: "denser:pad_sustain_fill",
            },
        ],
        (NODE_KIND_SYNTH_PAD, StyleMacroId::Cleaner) => &[ParamRule {
            param_id: "unison_spread_cents",
            op: DeltaOp::Add(-10.0),
            rationale: "cleaner:pad_unison_clean",
        }],

        (NODE_KIND_SYNTH_POLY, StyleMacroId::Punchier) => &[ParamRule {
            param_id: "attack_ms",
            op: DeltaOp::MulPow2(-0.8),
            rationale: "punchier:poly_attack_fast",
        }],
        (NODE_KIND_SYNTH_POLY, StyleMacroId::Softer) => &[ParamRule {
            param_id: "attack_ms",
            op: DeltaOp::Add(40.0),
            rationale: "softer:poly_attack_gentle",
        }],
        (NODE_KIND_SYNTH_POLY, StyleMacroId::Wider | StyleMacroId::Denser) => &[
            ParamRule {
                param_id: "detune_cents",
                op: DeltaOp::Add(14.0),
                rationale: "wider:poly_detune_spread",
            },
            ParamRule {
                param_id: "sustain",
                op: DeltaOp::Add(0.16),
                rationale: "denser:poly_sustain_fill",
            },
        ],
        (NODE_KIND_SYNTH_POLY, StyleMacroId::Narrower | StyleMacroId::Cleaner) => &[ParamRule {
            param_id: "detune_cents",
            op: DeltaOp::Add(-10.0),
            rationale: "cleaner:poly_detune_focus",
        }],
        (NODE_KIND_SYNTH_POLY, StyleMacroId::Tighter) => &[
            ParamRule {
                param_id: "decay_ms",
                op: DeltaOp::MulPow2(-0.65),
                rationale: "tighter:poly_decay_tight",
            },
            ParamRule {
                param_id: "release_ms",
                op: DeltaOp::MulPow2(-0.65),
                rationale: "tighter:poly_release_tight",
            },
        ],

        (NODE_KIND_SYNTH_PLUCK, StyleMacroId::Brighter | StyleMacroId::Airier) => &[
            ParamRule {
                param_id: "brightness",
                op: DeltaOp::Add(0.28),
                rationale: "brighter:pluck_brightness_lift",
            },
            ParamRule {
                param_id: "damping",
                op: DeltaOp::Add(-0.2),
                rationale: "brighter:pluck_damping_open",
            },
        ],
        (
            NODE_KIND_SYNTH_PLUCK,
            StyleMacroId::Warmer | StyleMacroId::Darker | StyleMacroId::Softer,
        ) => &[
            ParamRule {
                param_id: "brightness",
                op: DeltaOp::Add(-0.25),
                rationale: "warmer:pluck_brightness_tame",
            },
            ParamRule {
                param_id: "damping",
                op: DeltaOp::Add(0.2),
                rationale: "warmer:pluck_damping_warm",
            },
            ParamRule {
                param_id: "body_resonance",
                op: DeltaOp::Add(0.25),
                rationale: "warmer:pluck_body_resonance",
            },
        ],
        (NODE_KIND_SYNTH_PLUCK, StyleMacroId::Wider) => &[ParamRule {
            param_id: "stereo_spread",
            op: DeltaOp::Add(0.35),
            rationale: "wider:pluck_stereo_spread",
        }],
        (NODE_KIND_SYNTH_PLUCK, StyleMacroId::Narrower | StyleMacroId::Tighter) => &[
            ParamRule {
                param_id: "stereo_spread",
                op: DeltaOp::Add(-0.35),
                rationale: "narrower:pluck_stereo_focus",
            },
            ParamRule {
                param_id: "damping",
                op: DeltaOp::Add(0.18),
                rationale: "tighter:pluck_damping_tight",
            },
        ],

        (
            NODE_KIND_SYNTH_WIND,
            StyleMacroId::Warmer | StyleMacroId::Darker | StyleMacroId::Softer,
        ) => &[
            ParamRule {
                param_id: "bore_damping",
                op: DeltaOp::Add(0.22),
                rationale: "warmer:wind_bore_damp",
            },
            ParamRule {
                param_id: "attack_ms",
                op: DeltaOp::Add(25.0),
                rationale: "softer:wind_attack_smooth",
            },
        ],
        (NODE_KIND_SYNTH_WIND, StyleMacroId::Brighter | StyleMacroId::Airier) => &[
            ParamRule {
                param_id: "bore_damping",
                op: DeltaOp::Add(-0.2),
                rationale: "airier:wind_bore_open",
            },
            ParamRule {
                param_id: "blow_noise",
                op: DeltaOp::Add(0.14),
                rationale: "airier:wind_breath_air",
            },
        ],
        (NODE_KIND_SYNTH_WIND, StyleMacroId::Punchier | StyleMacroId::Denser) => &[ParamRule {
            param_id: "breath_pressure",
            op: DeltaOp::Add(0.2),
            rationale: "punchier:wind_breath_pressure",
        }],

        (NODE_KIND_DRUM_KIT, StyleMacroId::Brighter | StyleMacroId::Airier) => &[
            ParamRule {
                param_id: "snare_tone",
                op: DeltaOp::Add(0.25),
                rationale: "brighter:drum_snare_tone",
            },
            ParamRule {
                param_id: "hat_decay_ms",
                op: DeltaOp::Add(120.0),
                rationale: "airier:drum_hat_open",
            },
        ],
        (NODE_KIND_DRUM_KIT, StyleMacroId::Warmer | StyleMacroId::Darker) => &[
            ParamRule {
                param_id: "snare_tone",
                op: DeltaOp::Add(-0.25),
                rationale: "warmer:drum_snare_warm",
            },
            ParamRule {
                param_id: "kick_decay_ms",
                op: DeltaOp::Add(120.0),
                rationale: "warmer:drum_kick_body",
            },
        ],
        (NODE_KIND_DRUM_KIT, StyleMacroId::Punchier) => &[
            ParamRule {
                param_id: "kick_pitch_hz",
                op: DeltaOp::Add(12.0),
                rationale: "punchier:drum_kick_punch",
            },
            ParamRule {
                param_id: "kick_decay_ms",
                op: DeltaOp::Add(-60.0),
                rationale: "punchier:drum_kick_tight",
            },
        ],
        (NODE_KIND_DRUM_KIT, StyleMacroId::Tighter) => &[
            ParamRule {
                param_id: "kick_decay_ms",
                op: DeltaOp::Add(-90.0),
                rationale: "tighter:drum_kick_shorten",
            },
            ParamRule {
                param_id: "snare_decay_ms",
                op: DeltaOp::Add(-50.0),
                rationale: "tighter:drum_snare_shorten",
            },
            ParamRule {
                param_id: "hat_decay_ms",
                op: DeltaOp::Add(-80.0),
                rationale: "tighter:drum_hat_shorten",
            },
        ],

        _ => &[],
    }
}

fn current_and_bounds(
    node: &PatchNode,
    param_id: &str,
    registry: &DspNodeRegistry,
) -> Option<(f64, f64, f64)> {
    let desc = registry.descriptor(&node.kind)?;
    let meta = desc.param(param_id)?;
    let (min, max) = match meta.value_spec {
        ParamSpec::Float { min, max, .. } => (min.get(), max.get()),
        _ => return None,
    };
    let default_val = match meta.default_value {
        ParamValue::Float(v) => v.get(),
        _ => return None,
    };
    let current = ParamKey::new(param_id)
        .ok()
        .and_then(|k| node.params.get(&k))
        .and_then(|v| match v {
            ParamValue::Float(f) => Some(f.get()),
            _ => None,
        })
        .unwrap_or(default_val);
    Some((current, min, max))
}

pub fn plan_style_macro_transform(
    track: &Track,
    instructions: &[ResolvedStyleInstruction],
    registry: &DspNodeRegistry,
    scale_factor: f64,
) -> MacroTransformPlan {
    let supported_kinds = supported_semantic_node_kinds();
    let clamped_scale = if scale_factor.is_finite() {
        scale_factor.clamp(0.0, 1.0)
    } else {
        1.0
    };

    let mut changes = Vec::new();
    let mut node_diagnostics = Vec::new();

    for (&node_id, node) in &track.patch.nodes {
        let kind_str = node.kind.as_str();
        if node.bypass {
            node_diagnostics.push(NodeDiagnostic {
                node_id: node_id.get(),
                node_kind: kind_str.to_string(),
                status: "bypassed".to_string(),
                message: format!(
                    "node {} ({kind_str}) is bypassed and skipped",
                    node_id.get()
                ),
            });
            continue;
        }
        if kind_str == NODE_KIND_OUTPUT {
            continue;
        }
        if registry.descriptor(&node.kind).is_none() || !supported_kinds.contains(&kind_str) {
            node_diagnostics.push(NodeDiagnostic {
                node_id: node_id.get(),
                node_kind: kind_str.to_string(),
                status: "unsupported_for_macro".to_string(),
                message: format!(
                    "node {} ({kind_str}) has no white-box semantic macro mapping",
                    node_id.get()
                ),
            });
            continue;
        }

        let mut param_states: BTreeMap<&'static str, (f64, f64, f64, f64, Vec<&'static str>)> =
            BTreeMap::new();
        let mut matched_any_rule = false;

        for inst in instructions {
            let eff_intensity = (inst.intensity * clamped_scale).clamp(0.0, 1.0);
            if eff_intensity <= 0.0 {
                continue;
            }
            for rule in rules_for_node(kind_str, inst.macro_id) {
                matched_any_rule = true;
                let Some((before, min, max)) = current_and_bounds(node, rule.param_id, registry)
                else {
                    continue;
                };
                let entry = param_states
                    .entry(rule.param_id)
                    .or_insert_with(|| (before, before, min, max, Vec::new()));
                let next_val = match rule.op {
                    DeltaOp::Add(delta) => entry.1 + delta * eff_intensity,
                    DeltaOp::MulPow2(octaves) => entry.1 * (2.0_f64).powf(octaves * eff_intensity),
                };
                entry.1 = next_val.clamp(entry.2, entry.3);
                if !entry.4.contains(&rule.rationale) {
                    entry.4.push(rule.rationale);
                }
            }
        }

        if !matched_any_rule {
            node_diagnostics.push(NodeDiagnostic {
                node_id: node_id.get(),
                node_kind: kind_str.to_string(),
                status: "no_applicable_params".to_string(),
                message: format!(
                    "node {} ({kind_str}) has no parameter rules for the requested style macros",
                    node_id.get()
                ),
            });
            continue;
        }

        for (param_id, (before, after, min, max, tags)) in param_states {
            let final_after = round4(after.clamp(min, max)).clamp(min, max);
            if (final_after - before).abs() < 1e-6 {
                continue;
            }
            changes.push(ParamChangeDetail {
                node_id: node_id.get(),
                node_kind: kind_str.to_string(),
                param_id: param_id.to_string(),
                before: round4(before),
                after: final_after,
                delta: round4(final_after - before),
                rationale_tag: tags.join("+"),
            });
        }
    }

    MacroTransformPlan {
        changes,
        node_diagnostics,
    }
}

pub fn build_commands_from_plan(
    track_id: TrackId,
    plan: &MacroTransformPlan,
) -> Result<Vec<Command>, McpError> {
    let mut commands = Vec::with_capacity(plan.changes.len());
    for change in &plan.changes {
        let node_id = PatchNodeId::new(change.node_id)
            .map_err(|err| McpError::Internal(format!("invalid patch node id: {err}")))?;
        let key = ParamKey::new(&change.param_id)
            .map_err(|err| McpError::Internal(format!("invalid param key: {err}")))?;
        let finite = FiniteF64::new(change.after)
            .map_err(|err| McpError::Internal(format!("non-finite param value: {err}")))?;
        commands.push(Command::SetPatchNodeParam {
            track_id,
            node_id,
            key,
            value: ParamValue::Float(finite),
        });
    }
    Ok(commands)
}

pub fn apply_plan_to_project_clone(
    project: &Project,
    track_id: TrackId,
    plan: &MacroTransformPlan,
) -> Result<Project, McpError> {
    let mut cloned = project.clone();
    let track = cloned
        .tracks
        .get_mut(&track_id)
        .ok_or_else(|| McpError::EntityNotFound(format!("track {} not found", track_id.get())))?;
    for change in &plan.changes {
        let node_id = PatchNodeId::new(change.node_id)
            .map_err(|err| McpError::Internal(format!("invalid patch node id: {err}")))?;
        let key = ParamKey::new(&change.param_id)
            .map_err(|err| McpError::Internal(format!("invalid param key: {err}")))?;
        let finite = FiniteF64::new(change.after)
            .map_err(|err| McpError::Internal(format!("non-finite param value: {err}")))?;
        if let Some(node) = track.patch.nodes.get_mut(&node_id) {
            node.params.insert(key, ParamValue::Float(finite));
        }
    }
    Ok(cloned)
}
