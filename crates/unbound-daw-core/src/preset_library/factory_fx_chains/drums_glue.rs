use crate::preset_library::types::{PresetEnvelopeV1, PresetLibraryError};
use crate::sampler_mastering::MacroCurve;

use super::{
    FxChainBlueprint, MacroBindingBlueprint, MacroSlotBlueprint, NodeBlueprint, ParamSpecVal,
    build_fx_batch,
};

fn standard_drum_macros(defaults: [f64; 8]) -> [MacroSlotBlueprint<'static>; 8] {
    [
        MacroSlotBlueprint {
            name: "Glue Threshold",
            value: defaults[0],
            bindings: &[MacroBindingBlueprint {
                target_param: "comp.threshold_db",
                min_value: -32.0,
                max_value: -4.0,
                curve: MacroCurve::Linear,
            }],
        },
        MacroSlotBlueprint {
            name: "Parallel Blend",
            value: defaults[1],
            bindings: &[MacroBindingBlueprint {
                target_param: "comp.mix",
                min_value: 0.0,
                max_value: 1.0,
                curve: MacroCurve::Linear,
            }],
        },
        MacroSlotBlueprint {
            name: "Punch Drive",
            value: defaults[2],
            bindings: &[MacroBindingBlueprint {
                target_param: "limiter.drive_db",
                min_value: 0.0,
                max_value: 12.0,
                curve: MacroCurve::Linear,
            }],
        },
        MacroSlotBlueprint {
            name: "Sub Weight",
            value: defaults[3],
            bindings: &[MacroBindingBlueprint {
                target_param: "eq.low_gain_db",
                min_value: -6.0,
                max_value: 6.0,
                curve: MacroCurve::Bipolar,
            }],
        },
        MacroSlotBlueprint {
            name: "Snap & Air",
            value: defaults[4],
            bindings: &[MacroBindingBlueprint {
                target_param: "eq.high_gain_db",
                min_value: -6.0,
                max_value: 6.0,
                curve: MacroCurve::Bipolar,
            }],
        },
        MacroSlotBlueprint {
            name: "Room Blend",
            value: defaults[5],
            bindings: &[MacroBindingBlueprint {
                target_param: "reverb.mix",
                min_value: 0.0,
                max_value: 0.65,
                curve: MacroCurve::Linear,
            }],
        },
        MacroSlotBlueprint {
            name: "Stereo Focus",
            value: defaults[6],
            bindings: &[MacroBindingBlueprint {
                target_param: "imager.width",
                min_value: 0.5,
                max_value: 1.5,
                curve: MacroCurve::Bipolar,
            }],
        },
        MacroSlotBlueprint {
            name: "Bus Output",
            value: defaults[7],
            bindings: &[MacroBindingBlueprint {
                target_param: "eq.output_gain_db",
                min_value: -6.0,
                max_value: 6.0,
                curve: MacroCurve::Bipolar,
            }],
        },
    ]
}

pub fn build_drums_glue_presets() -> Result<Vec<PresetEnvelopeV1>, PresetLibraryError> {
    let blueprints = [
        FxChainBlueprint {
            id: "factory.fx.drums_glue.bus_glue_4_to_1",
            name: "Drum Bus Glue 4:1",
            category: "fx/drums_glue",
            tags: &["group_bus", "drums", "glue", "punchy", "analog"],
            description: "Classic 4:1 bus glue compression with subtle low-end weight and soft peak rounding.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.parametric_eq",
                    params: &[
                        ("low_freq_hz", ParamSpecVal::Float(85.0)),
                        ("low_gain_db", ParamSpecVal::Float(2.2)),
                        ("mid_freq_hz", ParamSpecVal::Float(380.0)),
                        ("mid_gain_db", ParamSpecVal::Float(-1.8)),
                        ("mid_q", ParamSpecVal::Float(1.6)),
                        ("high_freq_hz", ParamSpecVal::Float(9500.0)),
                        ("high_gain_db", ParamSpecVal::Float(1.6)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.compressor",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-16.0)),
                        ("ratio", ParamSpecVal::Float(4.0)),
                        ("knee_db", ParamSpecVal::Float(4.0)),
                        ("attack_ms", ParamSpecVal::Float(22.0)),
                        ("release_ms", ParamSpecVal::Float(95.0)),
                        ("makeup_gain_db", ParamSpecVal::Float(2.5)),
                        ("mix", ParamSpecVal::Float(0.85)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.soft_limiter",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-2.5)),
                        ("drive_db", ParamSpecVal::Float(2.0)),
                        ("output_gain_db", ParamSpecVal::Float(-0.5)),
                    ],
                },
            ],
            macros: standard_drum_macros([0.55, 0.85, 0.18, 0.68, 0.63, 0.0, 0.5, 0.5]),
            default_params: &[("comp.threshold_db", -16.0), ("comp.mix", 0.85)],
        },
        FxChainBlueprint {
            id: "factory.fx.drums_glue.parallel_punch_crush",
            name: "Parallel Punch Crush",
            category: "fx/drums_glue",
            tags: &["group_bus", "drums", "glue", "punchy", "parallel"],
            description: "Heavy parallel drum smash blended underneath dry transients for dense studio impact.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.parametric_eq",
                    params: &[
                        ("low_freq_hz", ParamSpecVal::Float(100.0)),
                        ("low_gain_db", ParamSpecVal::Float(2.8)),
                        ("mid_freq_hz", ParamSpecVal::Float(500.0)),
                        ("mid_gain_db", ParamSpecVal::Float(-2.4)),
                        ("mid_q", ParamSpecVal::Float(1.4)),
                        ("high_freq_hz", ParamSpecVal::Float(7500.0)),
                        ("high_gain_db", ParamSpecVal::Float(2.5)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.compressor",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-26.0)),
                        ("ratio", ParamSpecVal::Float(10.0)),
                        ("knee_db", ParamSpecVal::Float(2.0)),
                        ("attack_ms", ParamSpecVal::Float(4.0)),
                        ("release_ms", ParamSpecVal::Float(75.0)),
                        ("makeup_gain_db", ParamSpecVal::Float(6.0)),
                        ("mix", ParamSpecVal::Float(0.42)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.soft_limiter",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-2.0)),
                        ("drive_db", ParamSpecVal::Float(3.5)),
                        ("output_gain_db", ParamSpecVal::Float(-1.0)),
                    ],
                },
            ],
            macros: standard_drum_macros([0.22, 0.42, 0.30, 0.72, 0.70, 0.0, 0.5, 0.5]),
            default_params: &[("comp.threshold_db", -26.0), ("comp.mix", 0.42)],
        },
        FxChainBlueprint {
            id: "factory.fx.drums_glue.tight_sub_kick_focus",
            name: "Tight Sub & Kick Focus",
            category: "fx/drums_glue",
            tags: &["track_insert", "group_bus", "drums", "punchy", "tight"],
            description: "Mono-anchored sub contour with resonant low-end tightening and fast peak control.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.svf_filter",
                    params: &[
                        ("mode", ParamSpecVal::Enum("highpass")),
                        ("cutoff_hz", ParamSpecVal::Float(32.0)),
                        ("q", ParamSpecVal::Float(0.75)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.parametric_eq",
                    params: &[
                        ("low_freq_hz", ParamSpecVal::Float(65.0)),
                        ("low_gain_db", ParamSpecVal::Float(3.5)),
                        ("mid_freq_hz", ParamSpecVal::Float(300.0)),
                        ("mid_gain_db", ParamSpecVal::Float(-3.2)),
                        ("mid_q", ParamSpecVal::Float(2.0)),
                        ("high_freq_hz", ParamSpecVal::Float(4200.0)),
                        ("high_gain_db", ParamSpecVal::Float(2.0)),
                        ("output_gain_db", ParamSpecVal::Float(-0.5)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.compressor",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-18.0)),
                        ("ratio", ParamSpecVal::Float(5.0)),
                        ("knee_db", ParamSpecVal::Float(3.0)),
                        ("attack_ms", ParamSpecVal::Float(14.0)),
                        ("release_ms", ParamSpecVal::Float(65.0)),
                        ("makeup_gain_db", ParamSpecVal::Float(2.0)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.stereo_imager",
                    params: &[
                        ("mono_bass_hz", ParamSpecVal::Float(140.0)),
                        ("width", ParamSpecVal::Float(0.85)),
                        ("balance", ParamSpecVal::Float(0.0)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                    ],
                },
            ],
            macros: standard_drum_macros([0.50, 1.0, 0.10, 0.78, 0.65, 0.0, 0.35, 0.45]),
            default_params: &[("eq.low_gain_db", 3.5), ("imager.mono_bass_hz", 140.0)],
        },
        FxChainBlueprint {
            id: "factory.fx.drums_glue.crisp_snare_snap",
            name: "Crisp Snare Snap",
            category: "fx/drums_glue",
            tags: &["track_insert", "drums", "punchy", "crisp"],
            description: "Slow-attack transient shaping with 200 Hz body punch and 6.5 kHz wire crack.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.parametric_eq",
                    params: &[
                        ("low_freq_hz", ParamSpecVal::Float(200.0)),
                        ("low_gain_db", ParamSpecVal::Float(2.6)),
                        ("mid_freq_hz", ParamSpecVal::Float(750.0)),
                        ("mid_gain_db", ParamSpecVal::Float(-2.5)),
                        ("mid_q", ParamSpecVal::Float(2.2)),
                        ("high_freq_hz", ParamSpecVal::Float(6500.0)),
                        ("high_gain_db", ParamSpecVal::Float(3.4)),
                        ("output_gain_db", ParamSpecVal::Float(-0.5)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.compressor",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-17.0)),
                        ("ratio", ParamSpecVal::Float(4.5)),
                        ("knee_db", ParamSpecVal::Float(2.5)),
                        ("attack_ms", ParamSpecVal::Float(28.0)),
                        ("release_ms", ParamSpecVal::Float(80.0)),
                        ("makeup_gain_db", ParamSpecVal::Float(2.8)),
                        ("mix", ParamSpecVal::Float(0.9)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.soft_limiter",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-3.0)),
                        ("drive_db", ParamSpecVal::Float(3.0)),
                        ("output_gain_db", ParamSpecVal::Float(-0.5)),
                    ],
                },
            ],
            macros: standard_drum_macros([0.52, 0.90, 0.25, 0.72, 0.78, 0.0, 0.5, 0.48]),
            default_params: &[("eq.high_gain_db", 3.4), ("comp.attack_ms", 28.0)],
        },
        FxChainBlueprint {
            id: "factory.fx.drums_glue.natural_drum_room",
            name: "Natural Drum Room Glue",
            category: "fx/drums_glue",
            tags: &["group_bus", "drums", "glue", "warm", "room"],
            description: "Cohesive studio live-room ambience paired with gentle bus compression.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.parametric_eq",
                    params: &[
                        ("low_freq_hz", ParamSpecVal::Float(95.0)),
                        ("low_gain_db", ParamSpecVal::Float(1.4)),
                        ("mid_freq_hz", ParamSpecVal::Float(420.0)),
                        ("mid_gain_db", ParamSpecVal::Float(-1.2)),
                        ("mid_q", ParamSpecVal::Float(1.5)),
                        ("high_freq_hz", ParamSpecVal::Float(8000.0)),
                        ("high_gain_db", ParamSpecVal::Float(1.2)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.compressor",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-15.0)),
                        ("ratio", ParamSpecVal::Float(3.0)),
                        ("knee_db", ParamSpecVal::Float(6.0)),
                        ("attack_ms", ParamSpecVal::Float(18.0)),
                        ("release_ms", ParamSpecVal::Float(110.0)),
                        ("makeup_gain_db", ParamSpecVal::Float(1.8)),
                        ("mix", ParamSpecVal::Float(0.8)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.reverb",
                    params: &[
                        ("room_size", ParamSpecVal::Float(0.42)),
                        ("damping", ParamSpecVal::Float(0.58)),
                        ("pre_delay_ms", ParamSpecVal::Float(12.0)),
                        ("width", ParamSpecVal::Float(0.82)),
                        ("low_cut_hz", ParamSpecVal::Float(140.0)),
                        ("mix", ParamSpecVal::Float(0.22)),
                    ],
                },
            ],
            macros: standard_drum_macros([0.60, 0.80, 0.10, 0.62, 0.60, 0.34, 0.5, 0.5]),
            default_params: &[("reverb.room_size", 0.42), ("reverb.mix", 0.22)],
        },
        FxChainBlueprint {
            id: "factory.fx.drums_glue.overhead_air_polish",
            name: "Overhead Air & Width",
            category: "fx/drums_glue",
            tags: &["track_insert", "group_bus", "drums", "wide", "bright"],
            description: "High-passed cymbal sheen with smooth leveling and widened stereo imaging.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.svf_filter",
                    params: &[
                        ("mode", ParamSpecVal::Enum("highpass")),
                        ("cutoff_hz", ParamSpecVal::Float(240.0)),
                        ("q", ParamSpecVal::Float(0.707)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.parametric_eq",
                    params: &[
                        ("low_freq_hz", ParamSpecVal::Float(260.0)),
                        ("low_gain_db", ParamSpecVal::Float(-1.5)),
                        ("mid_freq_hz", ParamSpecVal::Float(3200.0)),
                        ("mid_gain_db", ParamSpecVal::Float(-1.2)),
                        ("mid_q", ParamSpecVal::Float(2.4)),
                        ("high_freq_hz", ParamSpecVal::Float(11500.0)),
                        ("high_gain_db", ParamSpecVal::Float(3.0)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.compressor",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-18.0)),
                        ("ratio", ParamSpecVal::Float(2.5)),
                        ("knee_db", ParamSpecVal::Float(6.0)),
                        ("attack_ms", ParamSpecVal::Float(12.0)),
                        ("release_ms", ParamSpecVal::Float(140.0)),
                        ("makeup_gain_db", ParamSpecVal::Float(1.2)),
                        ("mix", ParamSpecVal::Float(0.75)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.stereo_imager",
                    params: &[
                        ("mono_bass_hz", ParamSpecVal::Float(180.0)),
                        ("width", ParamSpecVal::Float(1.32)),
                        ("balance", ParamSpecVal::Float(0.0)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                    ],
                },
            ],
            macros: standard_drum_macros([0.50, 0.75, 0.08, 0.38, 0.75, 0.0, 0.82, 0.5]),
            default_params: &[("eq.high_gain_db", 3.0), ("imager.width", 1.32)],
        },
        FxChainBlueprint {
            id: "factory.fx.drums_glue.percussion_groove_shaper",
            name: "Percussion Groove Shaper",
            category: "fx/drums_glue",
            tags: &["track_insert", "group_bus", "drums", "punchy", "groove"],
            description: "Crisp rhythmic percussion chain with fast snap compression and tight micro-slap echo.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.parametric_eq",
                    params: &[
                        ("low_freq_hz", ParamSpecVal::Float(150.0)),
                        ("low_gain_db", ParamSpecVal::Float(-2.0)),
                        ("mid_freq_hz", ParamSpecVal::Float(2400.0)),
                        ("mid_gain_db", ParamSpecVal::Float(2.4)),
                        ("mid_q", ParamSpecVal::Float(1.5)),
                        ("high_freq_hz", ParamSpecVal::Float(9000.0)),
                        ("high_gain_db", ParamSpecVal::Float(2.2)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.compressor",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-19.0)),
                        ("ratio", ParamSpecVal::Float(4.0)),
                        ("knee_db", ParamSpecVal::Float(3.0)),
                        ("attack_ms", ParamSpecVal::Float(8.0)),
                        ("release_ms", ParamSpecVal::Float(60.0)),
                        ("makeup_gain_db", ParamSpecVal::Float(2.0)),
                        ("mix", ParamSpecVal::Float(0.85)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.stereo_delay",
                    params: &[
                        ("delay_l_ms", ParamSpecVal::Float(42.0)),
                        ("delay_r_ms", ParamSpecVal::Float(68.0)),
                        ("feedback", ParamSpecVal::Float(0.18)),
                        ("ping_pong", ParamSpecVal::Bool(true)),
                        ("damping_hz", ParamSpecVal::Float(5200.0)),
                        ("mix", ParamSpecVal::Float(0.16)),
                    ],
                },
            ],
            macros: standard_drum_macros([0.46, 0.85, 0.12, 0.34, 0.68, 0.16, 0.62, 0.5]),
            default_params: &[("eq.mid_gain_db", 2.4), ("delay.mix", 0.16)],
        },
        FxChainBlueprint {
            id: "factory.fx.drums_glue.vintage_breakbeat_grit",
            name: "Vintage Breakbeat Grit",
            category: "fx/drums_glue",
            tags: &["group_bus", "drums", "glue", "warm", "vintage"],
            description: "Warm low-pass rolloff, pumping breakbeat compressor, and harmonic soft saturation.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.svf_filter",
                    params: &[
                        ("mode", ParamSpecVal::Enum("lowpass")),
                        ("cutoff_hz", ParamSpecVal::Float(10500.0)),
                        ("q", ParamSpecVal::Float(0.85)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.compressor",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-22.0)),
                        ("ratio", ParamSpecVal::Float(6.0)),
                        ("knee_db", ParamSpecVal::Float(4.0)),
                        ("attack_ms", ParamSpecVal::Float(10.0)),
                        ("release_ms", ParamSpecVal::Float(160.0)),
                        ("makeup_gain_db", ParamSpecVal::Float(4.0)),
                        ("mix", ParamSpecVal::Float(0.75)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.soft_limiter",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-4.0)),
                        ("drive_db", ParamSpecVal::Float(5.5)),
                        ("output_gain_db", ParamSpecVal::Float(-1.5)),
                    ],
                },
            ],
            macros: standard_drum_macros([0.36, 0.75, 0.46, 0.55, 0.40, 0.0, 0.5, 0.42]),
            default_params: &[("limiter.drive_db", 5.5), ("comp.ratio", 6.0)],
        },
    ];
    build_fx_batch(&blueprints)
}
