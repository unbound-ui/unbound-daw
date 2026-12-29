use crate::preset_library::types::{PresetEnvelopeV1, PresetLibraryError};
use crate::sampler_mastering::MacroCurve;

use super::{
    FxChainBlueprint, MacroBindingBlueprint, MacroSlotBlueprint, NodeBlueprint, ParamSpecVal,
    build_fx_batch,
};

fn standard_vocal_macros(defaults: [f64; 8]) -> [MacroSlotBlueprint<'static>; 8] {
    [
        MacroSlotBlueprint {
            name: "Vocal Air",
            value: defaults[0],
            bindings: &[MacroBindingBlueprint {
                target_param: "eq.high_gain_db",
                min_value: -4.0,
                max_value: 8.0,
                curve: MacroCurve::Linear,
            }],
        },
        MacroSlotBlueprint {
            name: "Presence Focus",
            value: defaults[1],
            bindings: &[MacroBindingBlueprint {
                target_param: "eq.mid_gain_db",
                min_value: -6.0,
                max_value: 6.0,
                curve: MacroCurve::Bipolar,
            }],
        },
        MacroSlotBlueprint {
            name: "Dynamics Control",
            value: defaults[2],
            bindings: &[MacroBindingBlueprint {
                target_param: "comp.threshold_db",
                min_value: -32.0,
                max_value: -6.0,
                curve: MacroCurve::Linear,
            }],
        },
        MacroSlotBlueprint {
            name: "Analog Warmth",
            value: defaults[3],
            bindings: &[MacroBindingBlueprint {
                target_param: "limiter.drive_db",
                min_value: 0.0,
                max_value: 10.0,
                curve: MacroCurve::Linear,
            }],
        },
        MacroSlotBlueprint {
            name: "Double Width",
            value: defaults[4],
            bindings: &[MacroBindingBlueprint {
                target_param: "chorus.mix",
                min_value: 0.0,
                max_value: 0.7,
                curve: MacroCurve::Linear,
            }],
        },
        MacroSlotBlueprint {
            name: "Throw Delay",
            value: defaults[5],
            bindings: &[MacroBindingBlueprint {
                target_param: "delay.mix",
                min_value: 0.0,
                max_value: 0.55,
                curve: MacroCurve::Linear,
            }],
        },
        MacroSlotBlueprint {
            name: "Space Sheen",
            value: defaults[6],
            bindings: &[MacroBindingBlueprint {
                target_param: "reverb.mix",
                min_value: 0.0,
                max_value: 0.6,
                curve: MacroCurve::Linear,
            }],
        },
        MacroSlotBlueprint {
            name: "Channel Trim",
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

pub fn build_vocal_lead_presets() -> Result<Vec<PresetEnvelopeV1>, PresetLibraryError> {
    let blueprints = [
        FxChainBlueprint {
            id: "factory.fx.vocal_lead.air_vocal_strip",
            name: "Air Vocal Channel Strip",
            category: "fx/vocal_lead",
            tags: &["track_insert", "vocal", "air", "warm", "clean"],
            description: "Clean high-pass, silky 11 kHz air lift, smooth optical leveling, and gentle peak catch.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.svf_filter",
                    params: &[
                        ("mode", ParamSpecVal::Enum("highpass")),
                        ("cutoff_hz", ParamSpecVal::Float(90.0)),
                        ("q", ParamSpecVal::Float(0.707)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.parametric_eq",
                    params: &[
                        ("low_freq_hz", ParamSpecVal::Float(160.0)),
                        ("low_gain_db", ParamSpecVal::Float(-1.5)),
                        ("mid_freq_hz", ParamSpecVal::Float(2800.0)),
                        ("mid_gain_db", ParamSpecVal::Float(2.2)),
                        ("mid_q", ParamSpecVal::Float(1.4)),
                        ("high_freq_hz", ParamSpecVal::Float(11000.0)),
                        ("high_gain_db", ParamSpecVal::Float(3.5)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.compressor",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-18.0)),
                        ("ratio", ParamSpecVal::Float(3.2)),
                        ("knee_db", ParamSpecVal::Float(6.0)),
                        ("attack_ms", ParamSpecVal::Float(9.0)),
                        ("release_ms", ParamSpecVal::Float(110.0)),
                        ("makeup_gain_db", ParamSpecVal::Float(2.5)),
                        ("mix", ParamSpecVal::Float(0.95)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.soft_limiter",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-2.5)),
                        ("drive_db", ParamSpecVal::Float(1.2)),
                        ("output_gain_db", ParamSpecVal::Float(-0.5)),
                    ],
                },
            ],
            macros: standard_vocal_macros([0.62, 0.68, 0.54, 0.12, 0.0, 0.0, 0.0, 0.5]),
            default_params: &[("eq.high_gain_db", 3.5), ("comp.threshold_db", -18.0)],
        },
        FxChainBlueprint {
            id: "factory.fx.vocal_lead.modern_pop_vocal",
            name: "Modern Pop Vocal",
            category: "fx/vocal_lead",
            tags: &["track_insert", "vocal", "punchy", "pop", "bright"],
            description: "Upfront pop vocal compression with crisp high shelf and tight studio plate tail.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.parametric_eq",
                    params: &[
                        ("low_freq_hz", ParamSpecVal::Float(130.0)),
                        ("low_gain_db", ParamSpecVal::Float(-2.8)),
                        ("mid_freq_hz", ParamSpecVal::Float(3400.0)),
                        ("mid_gain_db", ParamSpecVal::Float(2.8)),
                        ("mid_q", ParamSpecVal::Float(1.6)),
                        ("high_freq_hz", ParamSpecVal::Float(10000.0)),
                        ("high_gain_db", ParamSpecVal::Float(4.0)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.compressor",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-22.0)),
                        ("ratio", ParamSpecVal::Float(5.0)),
                        ("knee_db", ParamSpecVal::Float(4.0)),
                        ("attack_ms", ParamSpecVal::Float(5.0)),
                        ("release_ms", ParamSpecVal::Float(85.0)),
                        ("makeup_gain_db", ParamSpecVal::Float(4.2)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.reverb",
                    params: &[
                        ("room_size", ParamSpecVal::Float(0.55)),
                        ("damping", ParamSpecVal::Float(0.35)),
                        ("pre_delay_ms", ParamSpecVal::Float(24.0)),
                        ("width", ParamSpecVal::Float(0.85)),
                        ("low_cut_hz", ParamSpecVal::Float(240.0)),
                        ("mix", ParamSpecVal::Float(0.16)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.soft_limiter",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-2.0)),
                        ("drive_db", ParamSpecVal::Float(2.2)),
                        ("output_gain_db", ParamSpecVal::Float(-0.5)),
                    ],
                },
            ],
            macros: standard_vocal_macros([0.67, 0.73, 0.38, 0.22, 0.0, 0.0, 0.27, 0.5]),
            default_params: &[("comp.ratio", 5.0), ("reverb.mix", 0.16)],
        },
        FxChainBlueprint {
            id: "factory.fx.vocal_lead.analog_warm_lead",
            name: "Analog Warm Lead",
            category: "fx/vocal_lead",
            tags: &["track_insert", "vocal", "lead", "warm", "analog"],
            description: "Rich low-mid body and smooth harmonic saturation for synth leads and solo vocals.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.parametric_eq",
                    params: &[
                        ("low_freq_hz", ParamSpecVal::Float(240.0)),
                        ("low_gain_db", ParamSpecVal::Float(2.5)),
                        ("mid_freq_hz", ParamSpecVal::Float(1600.0)),
                        ("mid_gain_db", ParamSpecVal::Float(1.8)),
                        ("mid_q", ParamSpecVal::Float(1.1)),
                        ("high_freq_hz", ParamSpecVal::Float(9500.0)),
                        ("high_gain_db", ParamSpecVal::Float(-1.2)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.soft_limiter",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-4.5)),
                        ("drive_db", ParamSpecVal::Float(4.8)),
                        ("output_gain_db", ParamSpecVal::Float(-1.5)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.compressor",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-16.0)),
                        ("ratio", ParamSpecVal::Float(3.0)),
                        ("knee_db", ParamSpecVal::Float(7.0)),
                        ("attack_ms", ParamSpecVal::Float(14.0)),
                        ("release_ms", ParamSpecVal::Float(130.0)),
                        ("makeup_gain_db", ParamSpecVal::Float(1.8)),
                        ("mix", ParamSpecVal::Float(0.85)),
                    ],
                },
            ],
            macros: standard_vocal_macros([0.23, 0.65, 0.62, 0.48, 0.0, 0.0, 0.0, 0.5]),
            default_params: &[("limiter.drive_db", 4.8), ("eq.low_gain_db", 2.5)],
        },
        FxChainBlueprint {
            id: "factory.fx.vocal_lead.wide_double_chorus",
            name: "Wide Double Chorus",
            category: "fx/vocal_lead",
            tags: &["track_insert", "group_bus", "vocal", "lead", "wide"],
            description: "Lush stereo doubling chorus and imager spread for backing vocals and wide synth leads.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.parametric_eq",
                    params: &[
                        ("low_freq_hz", ParamSpecVal::Float(180.0)),
                        ("low_gain_db", ParamSpecVal::Float(-2.2)),
                        ("mid_freq_hz", ParamSpecVal::Float(2200.0)),
                        ("mid_gain_db", ParamSpecVal::Float(1.2)),
                        ("mid_q", ParamSpecVal::Float(1.2)),
                        ("high_freq_hz", ParamSpecVal::Float(10500.0)),
                        ("high_gain_db", ParamSpecVal::Float(2.4)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.stereo_chorus",
                    params: &[
                        ("rate_hz", ParamSpecVal::Float(0.65)),
                        ("depth_ms", ParamSpecVal::Float(4.8)),
                        ("delay_ms", ParamSpecVal::Float(12.5)),
                        ("feedback", ParamSpecVal::Float(0.14)),
                        ("stereo_width", ParamSpecVal::Float(1.55)),
                        ("mix", ParamSpecVal::Float(0.38)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.stereo_imager",
                    params: &[
                        ("mono_bass_hz", ParamSpecVal::Float(150.0)),
                        ("width", ParamSpecVal::Float(1.38)),
                        ("balance", ParamSpecVal::Float(0.0)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                    ],
                },
            ],
            macros: standard_vocal_macros([0.53, 0.60, 0.50, 0.0, 0.54, 0.0, 0.0, 0.5]),
            default_params: &[("chorus.mix", 0.38), ("imager.width", 1.38)],
        },
        FxChainBlueprint {
            id: "factory.fx.vocal_lead.ambient_throw_delay",
            name: "Ambient Vocal Throw Delay",
            category: "fx/vocal_lead",
            tags: &["track_insert", "return_bus", "vocal", "wide", "ambient"],
            description: "Filtered ping-pong throw delay feeding a soft hall wash for expressive vocal phrases.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.parametric_eq",
                    params: &[
                        ("low_freq_hz", ParamSpecVal::Float(220.0)),
                        ("low_gain_db", ParamSpecVal::Float(-3.0)),
                        ("mid_freq_hz", ParamSpecVal::Float(1800.0)),
                        ("mid_gain_db", ParamSpecVal::Float(1.6)),
                        ("mid_q", ParamSpecVal::Float(1.3)),
                        ("high_freq_hz", ParamSpecVal::Float(7500.0)),
                        ("high_gain_db", ParamSpecVal::Float(1.0)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.compressor",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-17.0)),
                        ("ratio", ParamSpecVal::Float(3.5)),
                        ("knee_db", ParamSpecVal::Float(5.0)),
                        ("attack_ms", ParamSpecVal::Float(10.0)),
                        ("release_ms", ParamSpecVal::Float(100.0)),
                        ("makeup_gain_db", ParamSpecVal::Float(2.0)),
                        ("mix", ParamSpecVal::Float(0.9)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.stereo_delay",
                    params: &[
                        ("delay_l_ms", ParamSpecVal::Float(250.0)),
                        ("delay_r_ms", ParamSpecVal::Float(375.0)),
                        ("feedback", ParamSpecVal::Float(0.36)),
                        ("ping_pong", ParamSpecVal::Bool(true)),
                        ("damping_hz", ParamSpecVal::Float(4200.0)),
                        ("mix", ParamSpecVal::Float(0.28)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.reverb",
                    params: &[
                        ("room_size", ParamSpecVal::Float(0.72)),
                        ("damping", ParamSpecVal::Float(0.48)),
                        ("pre_delay_ms", ParamSpecVal::Float(32.0)),
                        ("width", ParamSpecVal::Float(0.92)),
                        ("low_cut_hz", ParamSpecVal::Float(260.0)),
                        ("mix", ParamSpecVal::Float(0.22)),
                    ],
                },
            ],
            macros: standard_vocal_macros([0.42, 0.63, 0.58, 0.0, 0.0, 0.51, 0.37, 0.5]),
            default_params: &[("delay.mix", 0.28), ("reverb.mix", 0.22)],
        },
        FxChainBlueprint {
            id: "factory.fx.vocal_lead.intimate_broadcast_voice",
            name: "Intimate Broadcast Voice",
            category: "fx/vocal_lead",
            tags: &["track_insert", "vocal", "warm", "broadcast"],
            description: "Close-mic vocal contour with rumble cleanup, consistent voice leveling, and de-harshness.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.svf_filter",
                    params: &[
                        ("mode", ParamSpecVal::Enum("highpass")),
                        ("cutoff_hz", ParamSpecVal::Float(80.0)),
                        ("q", ParamSpecVal::Float(0.707)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.parametric_eq",
                    params: &[
                        ("low_freq_hz", ParamSpecVal::Float(170.0)),
                        ("low_gain_db", ParamSpecVal::Float(2.0)),
                        ("mid_freq_hz", ParamSpecVal::Float(3100.0)),
                        ("mid_gain_db", ParamSpecVal::Float(1.5)),
                        ("mid_q", ParamSpecVal::Float(1.8)),
                        ("high_freq_hz", ParamSpecVal::Float(12000.0)),
                        ("high_gain_db", ParamSpecVal::Float(1.8)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.compressor",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-20.0)),
                        ("ratio", ParamSpecVal::Float(4.2)),
                        ("knee_db", ParamSpecVal::Float(6.0)),
                        ("attack_ms", ParamSpecVal::Float(7.0)),
                        ("release_ms", ParamSpecVal::Float(95.0)),
                        ("makeup_gain_db", ParamSpecVal::Float(3.5)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.soft_limiter",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-2.0)),
                        ("drive_db", ParamSpecVal::Float(1.5)),
                        ("output_gain_db", ParamSpecVal::Float(-0.5)),
                    ],
                },
            ],
            macros: standard_vocal_macros([0.48, 0.62, 0.46, 0.15, 0.0, 0.0, 0.0, 0.5]),
            default_params: &[("comp.threshold_db", -20.0), ("eq.low_gain_db", 2.0)],
        },
        FxChainBlueprint {
            id: "factory.fx.vocal_lead.synth_lead_presence",
            name: "Synth Lead Presence",
            category: "fx/vocal_lead",
            tags: &["track_insert", "lead", "wide", "bright", "synth"],
            description: "Cuts through dense mixes with upper-mid focus, lush stereo chorus, and rhythmic echo.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.parametric_eq",
                    params: &[
                        ("low_freq_hz", ParamSpecVal::Float(210.0)),
                        ("low_gain_db", ParamSpecVal::Float(-2.5)),
                        ("mid_freq_hz", ParamSpecVal::Float(2600.0)),
                        ("mid_gain_db", ParamSpecVal::Float(3.2)),
                        ("mid_q", ParamSpecVal::Float(1.4)),
                        ("high_freq_hz", ParamSpecVal::Float(9000.0)),
                        ("high_gain_db", ParamSpecVal::Float(2.5)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.stereo_chorus",
                    params: &[
                        ("rate_hz", ParamSpecVal::Float(0.9)),
                        ("depth_ms", ParamSpecVal::Float(3.6)),
                        ("delay_ms", ParamSpecVal::Float(9.5)),
                        ("feedback", ParamSpecVal::Float(0.18)),
                        ("stereo_width", ParamSpecVal::Float(1.45)),
                        ("mix", ParamSpecVal::Float(0.28)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.stereo_delay",
                    params: &[
                        ("delay_l_ms", ParamSpecVal::Float(180.0)),
                        ("delay_r_ms", ParamSpecVal::Float(270.0)),
                        ("feedback", ParamSpecVal::Float(0.32)),
                        ("ping_pong", ParamSpecVal::Bool(true)),
                        ("damping_hz", ParamSpecVal::Float(6200.0)),
                        ("mix", ParamSpecVal::Float(0.22)),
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
            macros: standard_vocal_macros([0.54, 0.77, 0.50, 0.20, 0.40, 0.40, 0.0, 0.5]),
            default_params: &[("eq.mid_gain_db", 3.2), ("delay.mix", 0.22)],
        },
        FxChainBlueprint {
            id: "factory.fx.vocal_lead.rock_grit_vocal",
            name: "Rock Grit Vocal",
            category: "fx/vocal_lead",
            tags: &["track_insert", "vocal", "punchy", "warm", "grit"],
            description: "Aggressive midrange push, tight peak compression, driven warmth, and short slapback.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.parametric_eq",
                    params: &[
                        ("low_freq_hz", ParamSpecVal::Float(160.0)),
                        ("low_gain_db", ParamSpecVal::Float(-2.0)),
                        ("mid_freq_hz", ParamSpecVal::Float(2100.0)),
                        ("mid_gain_db", ParamSpecVal::Float(3.4)),
                        ("mid_q", ParamSpecVal::Float(1.3)),
                        ("high_freq_hz", ParamSpecVal::Float(8500.0)),
                        ("high_gain_db", ParamSpecVal::Float(1.8)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.compressor",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-23.0)),
                        ("ratio", ParamSpecVal::Float(6.5)),
                        ("knee_db", ParamSpecVal::Float(3.0)),
                        ("attack_ms", ParamSpecVal::Float(4.0)),
                        ("release_ms", ParamSpecVal::Float(70.0)),
                        ("makeup_gain_db", ParamSpecVal::Float(4.5)),
                        ("mix", ParamSpecVal::Float(0.95)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.soft_limiter",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-4.0)),
                        ("drive_db", ParamSpecVal::Float(5.2)),
                        ("output_gain_db", ParamSpecVal::Float(-1.5)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.stereo_delay",
                    params: &[
                        ("delay_l_ms", ParamSpecVal::Float(95.0)),
                        ("delay_r_ms", ParamSpecVal::Float(118.0)),
                        ("feedback", ParamSpecVal::Float(0.14)),
                        ("ping_pong", ParamSpecVal::Bool(false)),
                        ("damping_hz", ParamSpecVal::Float(3800.0)),
                        ("mix", ParamSpecVal::Float(0.18)),
                    ],
                },
            ],
            macros: standard_vocal_macros([0.48, 0.78, 0.35, 0.52, 0.0, 0.33, 0.0, 0.5]),
            default_params: &[("limiter.drive_db", 5.2), ("comp.ratio", 6.5)],
        },
    ];
    build_fx_batch(&blueprints)
}
