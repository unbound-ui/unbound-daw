use crate::preset_library::factory_fx_chains::{
    FxChainBlueprint, MacroBindingBlueprint, MacroSlotBlueprint, NodeBlueprint, ParamSpecVal,
    build_fx_batch,
};
use crate::preset_library::types::{PresetEnvelopeV1, PresetLibraryError};
use crate::sampler_mastering::{MACRO_SLOT_COUNT, MacroCurve};

fn standard_spatial_macros(
    defaults: [f64; MACRO_SLOT_COUNT],
) -> [MacroSlotBlueprint<'static>; MACRO_SLOT_COUNT] {
    [
        MacroSlotBlueprint {
            name: "Room Size",
            value: defaults[0],
            bindings: &[MacroBindingBlueprint {
                target_param: "reverb.room_size",
                min_value: 0.2,
                max_value: 0.96,
                curve: MacroCurve::Linear,
            }],
        },
        MacroSlotBlueprint {
            name: "Damping",
            value: defaults[1],
            bindings: &[MacroBindingBlueprint {
                target_param: "reverb.damping",
                min_value: 0.1,
                max_value: 0.9,
                curve: MacroCurve::Linear,
            }],
        },
        MacroSlotBlueprint {
            name: "Pre-Delay",
            value: defaults[2],
            bindings: &[MacroBindingBlueprint {
                target_param: "reverb.pre_delay_ms",
                min_value: 0.0,
                max_value: 100.0,
                curve: MacroCurve::Linear,
            }],
        },
        MacroSlotBlueprint {
            name: "Delay Mix",
            value: defaults[3],
            bindings: &[MacroBindingBlueprint {
                target_param: "delay.mix",
                min_value: 0.0,
                max_value: 0.8,
                curve: MacroCurve::Linear,
            }],
        },
        MacroSlotBlueprint {
            name: "Feedback",
            value: defaults[4],
            bindings: &[MacroBindingBlueprint {
                target_param: "delay.feedback",
                min_value: 0.05,
                max_value: 0.82,
                curve: MacroCurve::Linear,
            }],
        },
        MacroSlotBlueprint {
            name: "Modulation",
            value: defaults[5],
            bindings: &[MacroBindingBlueprint {
                target_param: "chorus.depth_ms",
                min_value: 0.5,
                max_value: 12.0,
                curve: MacroCurve::Linear,
            }],
        },
        MacroSlotBlueprint {
            name: "Stereo Width",
            value: defaults[6],
            bindings: &[MacroBindingBlueprint {
                target_param: "imager.width",
                min_value: 0.4,
                max_value: 1.9,
                curve: MacroCurve::Linear,
            }],
        },
        MacroSlotBlueprint {
            name: "Reverb Mix",
            value: defaults[7],
            bindings: &[MacroBindingBlueprint {
                target_param: "reverb.mix",
                min_value: 0.05,
                max_value: 0.95,
                curve: MacroCurve::Linear,
            }],
        },
    ]
}

pub fn build_spatial_ambient_presets() -> Result<Vec<PresetEnvelopeV1>, PresetLibraryError> {
    let blueprints = [
        FxChainBlueprint {
            id: "factory.fx.spatial.cathedral_shimmer_hall",
            name: "Cathedral Shimmer Hall",
            category: "fx/spatial_ambient",
            tags: &["return_bus", "track_insert", "spatial", "reverb", "ambient"],
            description: "Expansive high-air cathedral hall with pre-chorus diffusion and wide stereo bloom.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.parametric_eq",
                    params: &[
                        ("low_freq_hz", ParamSpecVal::Float(160.0)),
                        ("low_gain_db", ParamSpecVal::Float(-4.5)),
                        ("mid_freq_hz", ParamSpecVal::Float(2400.0)),
                        ("mid_gain_db", ParamSpecVal::Float(1.5)),
                        ("mid_q", ParamSpecVal::Float(1.2)),
                        ("high_freq_hz", ParamSpecVal::Float(9500.0)),
                        ("high_gain_db", ParamSpecVal::Float(4.2)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.stereo_chorus",
                    params: &[
                        ("rate_hz", ParamSpecVal::Float(0.42)),
                        ("depth_ms", ParamSpecVal::Float(5.5)),
                        ("delay_ms", ParamSpecVal::Float(12.0)),
                        ("feedback", ParamSpecVal::Float(0.24)),
                        ("stereo_width", ParamSpecVal::Float(1.45)),
                        ("mix", ParamSpecVal::Float(0.42)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.reverb",
                    params: &[
                        ("room_size", ParamSpecVal::Float(0.92)),
                        ("damping", ParamSpecVal::Float(0.26)),
                        ("pre_delay_ms", ParamSpecVal::Float(38.0)),
                        ("width", ParamSpecVal::Float(1.0)),
                        ("low_cut_hz", ParamSpecVal::Float(210.0)),
                        ("mix", ParamSpecVal::Float(0.68)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.stereo_imager",
                    params: &[
                        ("mono_bass_hz", ParamSpecVal::Float(150.0)),
                        ("width", ParamSpecVal::Float(1.38)),
                        ("balance", ParamSpecVal::Float(0.0)),
                        ("output_gain_db", ParamSpecVal::Float(-0.8)),
                    ],
                },
            ],
            macros: standard_spatial_macros([0.92, 0.26, 0.38, 0.10, 0.15, 0.45, 0.72, 0.68]),
            default_params: &[("room_size", 0.92), ("reverb_mix", 0.68)],
        },
        FxChainBlueprint {
            id: "factory.fx.spatial.studio_plate_return",
            name: "Studio Plate Return",
            category: "fx/spatial_ambient",
            tags: &["return_bus", "spatial", "plate", "reverb", "mixing"],
            description: "Dense vintage EMT-style plate reverb return with clean low-cut and sparkling top end.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.svf_filter",
                    params: &[
                        ("mode", ParamSpecVal::Enum("highpass")),
                        ("cutoff_hz", ParamSpecVal::Float(260.0)),
                        ("q", ParamSpecVal::Float(0.75)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.reverb",
                    params: &[
                        ("room_size", ParamSpecVal::Float(0.74)),
                        ("damping", ParamSpecVal::Float(0.32)),
                        ("pre_delay_ms", ParamSpecVal::Float(22.0)),
                        ("width", ParamSpecVal::Float(0.92)),
                        ("low_cut_hz", ParamSpecVal::Float(260.0)),
                        ("mix", ParamSpecVal::Float(0.78)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.parametric_eq",
                    params: &[
                        ("low_freq_hz", ParamSpecVal::Float(220.0)),
                        ("low_gain_db", ParamSpecVal::Float(-2.5)),
                        ("mid_freq_hz", ParamSpecVal::Float(1200.0)),
                        ("mid_gain_db", ParamSpecVal::Float(1.2)),
                        ("mid_q", ParamSpecVal::Float(1.0)),
                        ("high_freq_hz", ParamSpecVal::Float(8000.0)),
                        ("high_gain_db", ParamSpecVal::Float(2.8)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
            ],
            macros: standard_spatial_macros([0.74, 0.32, 0.22, 0.05, 0.10, 0.15, 0.62, 0.78]),
            default_params: &[("room_size", 0.74), ("pre_delay_ms", 22.0)],
        },
        FxChainBlueprint {
            id: "factory.fx.spatial.ping_pong_cloud_delay",
            name: "Ping-Pong Cloud Delay",
            category: "fx/spatial_ambient",
            tags: &[
                "return_bus",
                "track_insert",
                "spatial",
                "delay",
                "ping_pong",
            ],
            description: "Asymmetric stereo ping-pong delay diffused into a soft cloud reverb tail.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.stereo_delay",
                    params: &[
                        ("delay_l_ms", ParamSpecVal::Float(250.0)),
                        ("delay_r_ms", ParamSpecVal::Float(375.0)),
                        ("feedback", ParamSpecVal::Float(0.56)),
                        ("ping_pong", ParamSpecVal::Bool(true)),
                        ("damping_hz", ParamSpecVal::Float(4800.0)),
                        ("mix", ParamSpecVal::Float(0.52)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.reverb",
                    params: &[
                        ("room_size", ParamSpecVal::Float(0.80)),
                        ("damping", ParamSpecVal::Float(0.45)),
                        ("pre_delay_ms", ParamSpecVal::Float(16.0)),
                        ("width", ParamSpecVal::Float(0.95)),
                        ("low_cut_hz", ParamSpecVal::Float(180.0)),
                        ("mix", ParamSpecVal::Float(0.40)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.stereo_imager",
                    params: &[
                        ("mono_bass_hz", ParamSpecVal::Float(140.0)),
                        ("width", ParamSpecVal::Float(1.30)),
                        ("balance", ParamSpecVal::Float(0.0)),
                        ("output_gain_db", ParamSpecVal::Float(-0.5)),
                    ],
                },
            ],
            macros: standard_spatial_macros([0.80, 0.45, 0.16, 0.65, 0.66, 0.20, 0.68, 0.42]),
            default_params: &[("delay_l_ms", 250.0), ("delay_r_ms", 375.0)],
        },
        FxChainBlueprint {
            id: "factory.fx.spatial.dimension_wide_chorus",
            name: "Dimension Wide Chorus",
            category: "fx/spatial_ambient",
            tags: &["track_insert", "group_bus", "spatial", "chorus", "widener"],
            description: "Lush 80s dimension ensemble widener that keeps sub-bass centered while expanding upper harmonics.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.stereo_chorus",
                    params: &[
                        ("rate_hz", ParamSpecVal::Float(0.65)),
                        ("depth_ms", ParamSpecVal::Float(6.2)),
                        ("delay_ms", ParamSpecVal::Float(10.5)),
                        ("feedback", ParamSpecVal::Float(0.22)),
                        ("stereo_width", ParamSpecVal::Float(1.65)),
                        ("mix", ParamSpecVal::Float(0.55)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.stereo_imager",
                    params: &[
                        ("mono_bass_hz", ParamSpecVal::Float(180.0)),
                        ("width", ParamSpecVal::Float(1.48)),
                        ("balance", ParamSpecVal::Float(0.0)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.parametric_eq",
                    params: &[
                        ("low_freq_hz", ParamSpecVal::Float(120.0)),
                        ("low_gain_db", ParamSpecVal::Float(-1.0)),
                        ("mid_freq_hz", ParamSpecVal::Float(2800.0)),
                        ("mid_gain_db", ParamSpecVal::Float(1.2)),
                        ("mid_q", ParamSpecVal::Float(1.1)),
                        ("high_freq_hz", ParamSpecVal::Float(11000.0)),
                        ("high_gain_db", ParamSpecVal::Float(2.2)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
            ],
            macros: standard_spatial_macros([0.35, 0.40, 0.12, 0.10, 0.15, 0.54, 0.78, 0.20]),
            default_params: &[("stereo_width", 1.65), ("imager_width", 1.48)],
        },
        FxChainBlueprint {
            id: "factory.fx.spatial.dark_cinematic_cavern",
            name: "Dark Cinematic Cavern",
            category: "fx/spatial_ambient",
            tags: &["return_bus", "track_insert", "spatial", "cinematic", "dark"],
            description: "Subterranean damped hall with long pre-delay and rolling low-pass tail for trailers and scores.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.svf_filter",
                    params: &[
                        ("mode", ParamSpecVal::Enum("lowpass")),
                        ("cutoff_hz", ParamSpecVal::Float(3600.0)),
                        ("q", ParamSpecVal::Float(0.85)),
                        ("mix", ParamSpecVal::Float(0.88)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.reverb",
                    params: &[
                        ("room_size", ParamSpecVal::Float(0.95)),
                        ("damping", ParamSpecVal::Float(0.72)),
                        ("pre_delay_ms", ParamSpecVal::Float(64.0)),
                        ("width", ParamSpecVal::Float(0.96)),
                        ("low_cut_hz", ParamSpecVal::Float(95.0)),
                        ("mix", ParamSpecVal::Float(0.62)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.compressor",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-20.0)),
                        ("ratio", ParamSpecVal::Float(2.8)),
                        ("knee_db", ParamSpecVal::Float(6.0)),
                        ("attack_ms", ParamSpecVal::Float(25.0)),
                        ("release_ms", ParamSpecVal::Float(260.0)),
                        ("makeup_gain_db", ParamSpecVal::Float(1.5)),
                        ("mix", ParamSpecVal::Float(0.70)),
                    ],
                },
            ],
            macros: standard_spatial_macros([0.95, 0.72, 0.64, 0.08, 0.12, 0.15, 0.64, 0.62]),
            default_params: &[("room_size", 0.95), ("damping", 0.72)],
        },
        FxChainBlueprint {
            id: "factory.fx.spatial.intimate_wood_room",
            name: "Intimate Wood Room",
            category: "fx/spatial_ambient",
            tags: &["return_bus", "group_bus", "spatial", "room", "acoustic"],
            description: "Natural small studio wood room ambiance for gluing acoustic instruments and close-miked drums.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.reverb",
                    params: &[
                        ("room_size", ParamSpecVal::Float(0.36)),
                        ("damping", ParamSpecVal::Float(0.55)),
                        ("pre_delay_ms", ParamSpecVal::Float(10.0)),
                        ("width", ParamSpecVal::Float(0.78)),
                        ("low_cut_hz", ParamSpecVal::Float(150.0)),
                        ("mix", ParamSpecVal::Float(0.34)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.parametric_eq",
                    params: &[
                        ("low_freq_hz", ParamSpecVal::Float(180.0)),
                        ("low_gain_db", ParamSpecVal::Float(-1.8)),
                        ("mid_freq_hz", ParamSpecVal::Float(680.0)),
                        ("mid_gain_db", ParamSpecVal::Float(1.4)),
                        ("mid_q", ParamSpecVal::Float(1.3)),
                        ("high_freq_hz", ParamSpecVal::Float(7500.0)),
                        ("high_gain_db", ParamSpecVal::Float(-1.5)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                        ("mix", ParamSpecVal::Float(1.0)),
                    ],
                },
            ],
            macros: standard_spatial_macros([0.36, 0.55, 0.10, 0.05, 0.08, 0.10, 0.52, 0.34]),
            default_params: &[("room_size", 0.36), ("reverb_mix", 0.34)],
        },
        FxChainBlueprint {
            id: "factory.fx.spatial.haas_stereo_spread",
            name: "Haas Stereo Spread",
            category: "fx/spatial_ambient",
            tags: &["track_insert", "group_bus", "spatial", "haas", "widener"],
            description: "Micro-delay Haas stereo widener paired with mono-bass anchoring for synths and guitars.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.stereo_delay",
                    params: &[
                        ("delay_l_ms", ParamSpecVal::Float(4.0)),
                        ("delay_r_ms", ParamSpecVal::Float(19.0)),
                        ("feedback", ParamSpecVal::Float(0.04)),
                        ("ping_pong", ParamSpecVal::Bool(false)),
                        ("damping_hz", ParamSpecVal::Float(14000.0)),
                        ("mix", ParamSpecVal::Float(0.46)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.stereo_imager",
                    params: &[
                        ("mono_bass_hz", ParamSpecVal::Float(200.0)),
                        ("width", ParamSpecVal::Float(1.42)),
                        ("balance", ParamSpecVal::Float(0.0)),
                        ("output_gain_db", ParamSpecVal::Float(0.0)),
                    ],
                },
            ],
            macros: standard_spatial_macros([0.20, 0.30, 0.05, 0.58, 0.05, 0.10, 0.74, 0.10]),
            default_params: &[("delay_r_ms", 19.0), ("imager_width", 1.42)],
        },
        FxChainBlueprint {
            id: "factory.fx.spatial.infinite_ambient_pad",
            name: "Infinite Ambient Pad",
            category: "fx/spatial_ambient",
            tags: &["return_bus", "track_insert", "spatial", "pad", "ambient"],
            description: "Self-evolving modulated delay into huge cathedral reverb that turns plucks into lush pads.",
            nodes: &[
                NodeBlueprint {
                    kind: "fx.stereo_chorus",
                    params: &[
                        ("rate_hz", ParamSpecVal::Float(0.28)),
                        ("depth_ms", ParamSpecVal::Float(9.0)),
                        ("delay_ms", ParamSpecVal::Float(16.0)),
                        ("feedback", ParamSpecVal::Float(0.32)),
                        ("stereo_width", ParamSpecVal::Float(1.55)),
                        ("mix", ParamSpecVal::Float(0.50)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.stereo_delay",
                    params: &[
                        ("delay_l_ms", ParamSpecVal::Float(420.0)),
                        ("delay_r_ms", ParamSpecVal::Float(630.0)),
                        ("feedback", ParamSpecVal::Float(0.68)),
                        ("ping_pong", ParamSpecVal::Bool(true)),
                        ("damping_hz", ParamSpecVal::Float(4200.0)),
                        ("mix", ParamSpecVal::Float(0.48)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.reverb",
                    params: &[
                        ("room_size", ParamSpecVal::Float(0.96)),
                        ("damping", ParamSpecVal::Float(0.38)),
                        ("pre_delay_ms", ParamSpecVal::Float(42.0)),
                        ("width", ParamSpecVal::Float(1.0)),
                        ("low_cut_hz", ParamSpecVal::Float(170.0)),
                        ("mix", ParamSpecVal::Float(0.72)),
                    ],
                },
                NodeBlueprint {
                    kind: "fx.soft_limiter",
                    params: &[
                        ("threshold_db", ParamSpecVal::Float(-6.0)),
                        ("drive_db", ParamSpecVal::Float(2.0)),
                        ("output_gain_db", ParamSpecVal::Float(-1.0)),
                    ],
                },
            ],
            macros: standard_spatial_macros([0.96, 0.38, 0.42, 0.60, 0.78, 0.74, 0.80, 0.72]),
            default_params: &[("room_size", 0.96), ("feedback", 0.68)],
        },
    ];

    build_fx_batch(&blueprints)
}
