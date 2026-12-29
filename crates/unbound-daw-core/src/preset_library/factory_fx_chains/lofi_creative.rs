use crate::preset_library::factory_fx_chains::{
    FxChainBlueprint, MacroBindingBlueprint, MacroSlotBlueprint, NodeBlueprint, ParamSpecVal,
    build_fx_batch,
};
use crate::preset_library::types::{PresetEnvelopeV1, PresetLibraryError};
use crate::sampler_mastering::{MACRO_SLOT_COUNT, MacroCurve};

fn standard_lofi_macros(
    defaults: [f64; MACRO_SLOT_COUNT],
) -> [MacroSlotBlueprint<'static>; MACRO_SLOT_COUNT] {
    [
        MacroSlotBlueprint {
            name: "Cutoff",
            value: defaults[0],
            bindings: &[MacroBindingBlueprint {
                target_param: "filter.cutoff_hz",
                min_value: 600.0,
                max_value: 14000.0,
                curve: MacroCurve::Logarithmic,
            }],
        },
        MacroSlotBlueprint {
            name: "Resonance",
            value: defaults[1],
            bindings: &[MacroBindingBlueprint {
                target_param: "filter.q",
                min_value: 0.4,
                max_value: 8.0,
                curve: MacroCurve::Linear,
            }],
        },
        MacroSlotBlueprint {
            name: "Wobble Rate",
            value: defaults[2],
            bindings: &[MacroBindingBlueprint {
                target_param: "chorus.rate_hz",
                min_value: 0.15,
                max_value: 4.5,
                curve: MacroCurve::Logarithmic,
            }],
        },
        MacroSlotBlueprint {
            name: "Wobble Depth",
            value: defaults[3],
            bindings: &[MacroBindingBlueprint {
                target_param: "chorus.depth_ms",
                min_value: 0.5,
                max_value: 11.0,
                curve: MacroCurve::Linear,
            }],
        },
        MacroSlotBlueprint {
            name: "Drive",
            value: defaults[4],
            bindings: &[MacroBindingBlueprint {
                target_param: "limiter.drive_db",
                min_value: 0.0,
                max_value: 18.0,
                curve: MacroCurve::Linear,
            }],
        },
        MacroSlotBlueprint {
            name: "Echo Mix",
            value: defaults[5],
            bindings: &[MacroBindingBlueprint {
                target_param: "delay.mix",
                min_value: 0.0,
                max_value: 0.75,
                curve: MacroCurve::Linear,
            }],
        },
        MacroSlotBlueprint {
            name: "Width",
            value: defaults[6],
            bindings: &[MacroBindingBlueprint {
                target_param: "imager.width",
                min_value: 0.0,
                max_value: 1.6,
                curve: MacroCurve::Linear,
            }],
        },
        MacroSlotBlueprint {
            name: "Output",
            value: defaults[7],
            bindings: &[MacroBindingBlueprint {
                target_param: "limiter.output_gain_db",
                min_value: -12.0,
                max_value: 2.0,
                curve: MacroCurve::Linear,
            }],
        },
    ]
}

pub fn build_lofi_creative_presets() -> Result<Vec<PresetEnvelopeV1>, PresetLibraryError> {
    let blueprints = [
        FxChainBlueprint {
            id: "factory.fx.lofi.dusty_vinyl_box",
            name: "Dusty Vinyl Box",
            category: "fx/lofi_vinyl",
            tags: &["track_insert", "group_bus", "lofi", "vinyl", "vintage"],
            description: "Band-limited vinyl turntable tone with gentle wow modulation and warm soft saturation.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.svf_filter",
                    params: &[
                        ("mode", ParamSpecVal::Enum("lowpass")),
                        ("cutoff_hz", ParamSpecVal::Float(3800.0)),
                        ("q", ParamSpecVal::Float(1.3)),
                        ("mix", ParamSpecVal::Float(0.92)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.parametric_eq",
                    params: &[
                        ("low_freq_hz", ParamSpecVal::Float(130.0)),
                        ("low_gain_db", ParamSpecVal::Float(-3.5)),
                        ("mid_freq_hz", ParamSpecVal::Float(1150.0)),
                        ("mid_gain_db", ParamSpecVal::Float(3.2)),
                        ("mid_q", ParamSpecVal::Float(1.4)),
                        ("high_freq_hz", ParamSpecVal::Float(6200.0)),
                        ("high_gain_db", ParamSpecVal::Float(-4.5)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.stereo_chorus",
                    params: &[
                        ("rate_hz", ParamSpecVal::Float(0.55)),
                        ("depth_ms", ParamSpecVal::Float(4.2)),
                        ("delay_ms", ParamSpecVal::Float(8.5)),
                        ("feedback", ParamSpecVal::Float(0.12)),
                        ("stereo_width", ParamSpecVal::Float(0.75)),
                        ("mix", ParamSpecVal::Float(0.38)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.soft_limiter",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-8.0)),
                        ("drive_db", ParamSpecVal::Float(7.5)),
                        ("output_gain_db", ParamSpecVal::Float(-1.2)),
                    ],
                },
            ],
            macros: standard_lofi_macros([0.42, 0.22, 0.28, 0.36, 0.42, 0.15, 0.48, 0.72]),
            default_params: &[("cutoff_hz", 3800.0), ("drive_db", 7.5)],
        },
        FxChainBlueprint {
            id: "factory.fx.lofi.cassette_wow_flutter",
            name: "Cassette Wow & Flutter",
            category: "fx/lofi_vinyl",
            tags: &["track_insert", "group_bus", "lofi", "cassette", "tape"],
            description: "Portastudio cassette coloration with pitch drift modulation, compressed mid-body, and rolled highs.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.stereo_chorus",
                    params: &[
                        ("rate_hz", ParamSpecVal::Float(1.35)),
                        ("depth_ms", ParamSpecVal::Float(6.8)),
                        ("delay_ms", ParamSpecVal::Float(6.0)),
                        ("feedback", ParamSpecVal::Float(0.18)),
                        ("stereo_width", ParamSpecVal::Float(0.65)),
                        ("mix", ParamSpecVal::Float(0.52)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.compressor",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-19.0)),
                        ("ratio", ParamSpecVal::Float(4.5)),
                        ("knee_db", ParamSpecVal::Float(5.0)),
                        ("attack_ms", ParamSpecVal::Float(12.0)),
                        ("release_ms", ParamSpecVal::Float(140.0)),
                        ("makeup_gain_db", ParamSpecVal::Float(3.5)),
                        ("mix", ParamSpecVal::Float(0.85)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.svf_filter",
                    params: &[
                        ("mode", ParamSpecVal::Enum("lowpass")),
                        ("cutoff_hz", ParamSpecVal::Float(5400.0)),
                        ("q", ParamSpecVal::Float(0.9)),
                        ("mix", ParamSpecVal::Float(0.88)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.soft_limiter",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-7.0)),
                        ("drive_db", ParamSpecVal::Float(8.5)),
                        ("output_gain_db", ParamSpecVal::Float(-1.5)),
                    ],
                },
            ],
            macros: standard_lofi_macros([0.55, 0.16, 0.48, 0.58, 0.48, 0.12, 0.44, 0.70]),
            default_params: &[("rate_hz", 1.35), ("cutoff_hz", 5400.0)],
        },
        FxChainBlueprint {
            id: "factory.fx.lofi.telephone_radio",
            name: "Telephone Radio Filter",
            category: "fx/lofi_vinyl",
            tags: &["track_insert", "lofi", "radio", "telephone", "creative"],
            description: "Narrow bandpass telephone and AM transistor radio voice-over texture with gritty saturation.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.svf_filter",
                    params: &[
                        ("mode", ParamSpecVal::Enum("bandpass")),
                        ("cutoff_hz", ParamSpecVal::Float(1450.0)),
                        ("q", ParamSpecVal::Float(2.4)),
                        ("mix", ParamSpecVal::Float(0.96)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.soft_limiter",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-10.0)),
                        ("drive_db", ParamSpecVal::Float(13.5)),
                        ("output_gain_db", ParamSpecVal::Float(-2.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.stereo_imager",
                    params: &[
                        ("mono_bass_hz", ParamSpecVal::Float(260.0)),
                        ("width", ParamSpecVal::Float(0.25)),
                        ("balance", ParamSpecVal::Float(0.0)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                    ],
                },
            ],
            macros: standard_lofi_macros([0.24, 0.42, 0.10, 0.08, 0.75, 0.05, 0.16, 0.65]),
            default_params: &[("cutoff_hz", 1450.0), ("drive_db", 13.5)],
        },
        FxChainBlueprint {
            id: "factory.fx.lofi.vhs_dream_wash",
            name: "VHS Dream Wash",
            category: "fx/lofi_vinyl",
            tags: &["track_insert", "return_bus", "lofi", "vhs", "vaporwave"],
            description: "Lush detuned VHS chorus into damped ping-pong tape echo and warm room wash.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.stereo_chorus",
                    params: &[
                        ("rate_hz", ParamSpecVal::Float(0.85)),
                        ("depth_ms", ParamSpecVal::Float(8.5)),
                        ("delay_ms", ParamSpecVal::Float(11.0)),
                        ("feedback", ParamSpecVal::Float(0.28)),
                        ("stereo_width", ParamSpecVal::Float(1.35)),
                        ("mix", ParamSpecVal::Float(0.58)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.stereo_delay",
                    params: &[
                        ("delay_l_ms", ParamSpecVal::Float(290.0)),
                        ("delay_r_ms", ParamSpecVal::Float(435.0)),
                        ("feedback", ParamSpecVal::Float(0.46)),
                        ("ping_pong", ParamSpecVal::Bool(true)),
                        ("damping_hz", ParamSpecVal::Float(2800.0)),
                        ("mix", ParamSpecVal::Float(0.36)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.reverb",
                    params: &[
                        ("room_size", ParamSpecVal::Float(0.66)),
                        ("damping", ParamSpecVal::Float(0.62)),
                        ("pre_delay_ms", ParamSpecVal::Float(24.0)),
                        ("width", ParamSpecVal::Float(0.85)),
                        ("low_cut_hz", ParamSpecVal::Float(180.0)),
                        ("mix", ParamSpecVal::Float(0.32)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.svf_filter",
                    params: &[
                        ("mode", ParamSpecVal::Enum("lowpass")),
                        ("cutoff_hz", ParamSpecVal::Float(4600.0)),
                        ("q", ParamSpecVal::Float(1.1)),
                        ("mix", ParamSpecVal::Float(0.80)),
                    ],
                },
            ],
            macros: standard_lofi_macros([0.48, 0.20, 0.36, 0.72, 0.22, 0.48, 0.82, 0.75]),
            default_params: &[("depth_ms", 8.5), ("delay_mix", 0.36)],
        },
        FxChainBlueprint {
            id: "factory.fx.lofi.sp_crunch_sampler",
            name: "SP Crunch Sampler",
            category: "fx/lofi_vinyl",
            tags: &["track_insert", "group_bus", "lofi", "hiphop", "crunch"],
            description: "Hardware beat-sampler saturation with pumping compression and smoky 12-bit style top roll-off.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.compressor",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-22.0)),
                        ("ratio", ParamSpecVal::Float(6.5)),
                        ("knee_db", ParamSpecVal::Float(3.0)),
                        ("attack_ms", ParamSpecVal::Float(6.0)),
                        ("release_ms", ParamSpecVal::Float(95.0)),
                        ("makeup_gain_db", ParamSpecVal::Float(5.0)),
                        ("mix", ParamSpecVal::Float(0.90)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.svf_filter",
                    params: &[
                        ("mode", ParamSpecVal::Enum("lowpass")),
                        ("cutoff_hz", ParamSpecVal::Float(6200.0)),
                        ("q", ParamSpecVal::Float(1.8)),
                        ("mix", ParamSpecVal::Float(0.90)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.soft_limiter",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-9.0)),
                        ("drive_db", ParamSpecVal::Float(12.0)),
                        ("output_gain_db", ParamSpecVal::Float(-1.8)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.parametric_eq",
                    params: &[
                        ("low_freq_hz", ParamSpecVal::Float(95.0)),
                        ("low_gain_db", ParamSpecVal::Float(3.2)),
                        ("mid_freq_hz", ParamSpecVal::Float(900.0)),
                        ("mid_gain_db", ParamSpecVal::Float(-1.8)),
                        ("mid_q", ParamSpecVal::Float(1.5)),
                        ("high_freq_hz", ParamSpecVal::Float(5800.0)),
                        ("high_gain_db", ParamSpecVal::Float(-3.5)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
            ],
            macros: standard_lofi_macros([0.60, 0.30, 0.14, 0.10, 0.68, 0.08, 0.50, 0.68]),
            default_params: &[("cutoff_hz", 6200.0), ("drive_db", 12.0)],
        },
        FxChainBlueprint {
            id: "factory.fx.lofi.dub_spring_echo",
            name: "Dub Spring Echo",
            category: "fx/lofi_vinyl",
            tags: &["track_insert", "return_bus", "lofi", "dub", "delay"],
            description: "High-passed reggae dub feedback echo into metallic resonant chamber and driven limiter.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.svf_filter",
                    params: &[
                        ("mode", ParamSpecVal::Enum("highpass")),
                        ("cutoff_hz", ParamSpecVal::Float(340.0)),
                        ("q", ParamSpecVal::Float(1.6)),
                        ("mix", ParamSpecVal::Float(0.85)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.stereo_delay",
                    params: &[
                        ("delay_l_ms", ParamSpecVal::Float(375.0)),
                        ("delay_r_ms", ParamSpecVal::Float(390.0)),
                        ("feedback", ParamSpecVal::Float(0.62)),
                        ("ping_pong", ParamSpecVal::Bool(true)),
                        ("damping_hz", ParamSpecVal::Float(2400.0)),
                        ("mix", ParamSpecVal::Float(0.48)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.reverb",
                    params: &[
                        ("room_size", ParamSpecVal::Float(0.54)),
                        ("damping", ParamSpecVal::Float(0.35)),
                        ("pre_delay_ms", ParamSpecVal::Float(12.0)),
                        ("width", ParamSpecVal::Float(0.72)),
                        ("low_cut_hz", ParamSpecVal::Float(240.0)),
                        ("mix", ParamSpecVal::Float(0.28)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.soft_limiter",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-7.5)),
                        ("drive_db", ParamSpecVal::Float(6.0)),
                        ("output_gain_db", ParamSpecVal::Float(-1.0)),
                    ],
                },
            ],
            macros: standard_lofi_macros([0.32, 0.28, 0.18, 0.12, 0.34, 0.64, 0.56, 0.76]),
            default_params: &[("delay_l_ms", 375.0), ("feedback", 0.62)],
        },
        FxChainBlueprint {
            id: "factory.fx.lofi.submerged_underwater",
            name: "Submerged Underwater",
            category: "fx/lofi_vinyl",
            tags: &["track_insert", "group_bus", "lofi", "filter", "intro"],
            description: "Deep resonant low-pass submersion with slow stereo drift for beat intros and transitions.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.svf_filter",
                    params: &[
                        ("mode", ParamSpecVal::Enum("lowpass")),
                        ("cutoff_hz", ParamSpecVal::Float(920.0)),
                        ("q", ParamSpecVal::Float(2.2)),
                        ("mix", ParamSpecVal::Float(0.95)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.stereo_chorus",
                    params: &[
                        ("rate_hz", ParamSpecVal::Float(0.35)),
                        ("depth_ms", ParamSpecVal::Float(7.5)),
                        ("delay_ms", ParamSpecVal::Float(14.0)),
                        ("feedback", ParamSpecVal::Float(0.22)),
                        ("stereo_width", ParamSpecVal::Float(1.25)),
                        ("mix", ParamSpecVal::Float(0.45)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.reverb",
                    params: &[
                        ("room_size", ParamSpecVal::Float(0.72)),
                        ("damping", ParamSpecVal::Float(0.75)),
                        ("pre_delay_ms", ParamSpecVal::Float(18.0)),
                        ("width", ParamSpecVal::Float(0.90)),
                        ("low_cut_hz", ParamSpecVal::Float(90.0)),
                        ("mix", ParamSpecVal::Float(0.34)),
                    ],
                },
            ],
            macros: standard_lofi_macros([0.16, 0.38, 0.20, 0.64, 0.12, 0.20, 0.78, 0.78]),
            default_params: &[("cutoff_hz", 920.0), ("q", 2.2)],
        },
    ];

    build_fx_batch(&blueprints)
}
