pub const SPEED_OF_SOUND_M_S: f32 = 343.0;

const MIN_NEAR_FIELD_M: f32 = 0.15;
const MIN_LPF_HZ: f32 = 1800.0;
const MAX_LPF_HZ: f32 = 18000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3Meters {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MicPropagationLink {
    pub distance_m: f32,
    pub delay_ms: f32,
    pub delay_samples: f32,
    pub attenuation_linear: f32,
    pub off_axis_lpf_hz: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StudioPropagationPlan {
    pub sample_rate_hz: f32,
    pub links: [[MicPropagationLink; 8]; 8],
    pub normalized_bleed_matrix: [[f32; 8]; 8],
}

const PIECE_POSITIONS: [Vec3Meters; 8] = [
    Vec3Meters {
        x: 0.0,
        y: 0.32,
        z: 0.65,
    },
    Vec3Meters {
        x: -0.18,
        y: 0.68,
        z: 0.38,
    },
    Vec3Meters {
        x: -0.56,
        y: 0.92,
        z: 0.35,
    },
    Vec3Meters {
        x: -0.16,
        y: 0.98,
        z: 0.72,
    },
    Vec3Meters {
        x: 0.22,
        y: 0.95,
        z: 0.72,
    },
    Vec3Meters {
        x: 0.58,
        y: 0.62,
        z: 0.30,
    },
    Vec3Meters {
        x: -0.72,
        y: 1.48,
        z: 0.82,
    },
    Vec3Meters {
        x: 0.76,
        y: 1.24,
        z: 0.68,
    },
];

const ROOM_PROFILE_REFLECTION: [f32; 4] = [0.72, 1.00, 1.24, 1.45];
const OVERHEAD_PROFILE_REFLECTION: [f32; 4] = [0.90, 1.00, 1.10, 1.18];
const ROOM_PROFILE_BLEED: [f32; 4] = [0.38, 0.58, 0.78, 0.94];

const DIRECT_WEIGHTS: [[f32; 8]; 8] = [
    [1.00, 0.00, 0.00, 0.00, 0.00, 0.00, 0.62, 0.50],
    [0.00, 1.00, 0.85, 0.00, 0.00, 0.00, 0.74, 0.62],
    [0.00, 0.00, 0.00, 1.00, 0.00, 0.00, 0.66, 0.52],
    [0.00, 0.00, 0.00, 0.00, 1.00, 0.00, 0.70, 0.56],
    [0.00, 0.00, 0.00, 0.00, 1.00, 0.00, 0.70, 0.56],
    [0.00, 0.00, 0.00, 0.00, 0.96, 0.00, 0.68, 0.55],
    [0.00, 0.00, 0.00, 0.00, 0.00, 1.00, 0.88, 0.72],
    [0.00, 0.00, 0.00, 0.00, 0.00, 1.00, 0.84, 0.70],
];

fn sanitize_f32(value: f32, default: f32, min: f32, max: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        default
    }
}

fn vec_sub(a: Vec3Meters, b: Vec3Meters) -> Vec3Meters {
    Vec3Meters {
        x: a.x - b.x,
        y: a.y - b.y,
        z: a.z - b.z,
    }
}

fn vec_dot(a: Vec3Meters, b: Vec3Meters) -> f32 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

fn vec_len(v: Vec3Meters) -> f32 {
    vec_dot(v, v).sqrt()
}

fn vec_normalize(v: Vec3Meters) -> Vec3Meters {
    let len = vec_len(v);
    if len > 1.0e-6 {
        let inv = 1.0 / len;
        Vec3Meters {
            x: v.x * inv,
            y: v.y * inv,
            z: v.z * inv,
        }
    } else {
        Vec3Meters {
            x: 0.0,
            y: 0.0,
            z: -1.0,
        }
    }
}

fn mic_pose(pos: Vec3Meters, target: Vec3Meters) -> (Vec3Meters, Vec3Meters) {
    (pos, vec_normalize(vec_sub(target, pos)))
}

pub fn solve_studio_mic_propagation(
    overhead_height_m: f32,
    overhead_spread_m: f32,
    room_distance_m: f32,
    room_width_m: f32,
    room_profile_index: u8,
    global_bleed_scale: f32,
    sample_rate_hz: f32,
) -> StudioPropagationPlan {
    let clean_oh_height = sanitize_f32(overhead_height_m, 2.1, 1.0, 5.0);
    let clean_oh_spread = sanitize_f32(overhead_spread_m, 1.0, 0.2, 3.5);
    let clean_room_dist = sanitize_f32(room_distance_m, 3.5, 1.0, 12.0);
    let clean_room_width = sanitize_f32(room_width_m, 2.4, 0.5, 8.0);
    let clean_bleed_scale = sanitize_f32(global_bleed_scale, 0.5, 0.0, 1.0);
    let clean_sr = sanitize_f32(sample_rate_hz, 48000.0, 8000.0, 384000.0);
    let profile_idx = usize::from(room_profile_index.min(3));

    let kit_center = Vec3Meters {
        x: 0.0,
        y: 0.78,
        z: 0.54,
    };
    let oh_pos = Vec3Meters {
        x: 0.0,
        y: clean_oh_height,
        z: 0.52 + 0.12 * clean_oh_spread,
    };
    let room_pos = Vec3Meters {
        x: 0.08 * clean_room_width,
        y: 1.65,
        z: 0.85 + clean_room_dist,
    };

    let mics: [(Vec3Meters, Vec3Meters); 8] = [
        mic_pose(
            Vec3Meters {
                x: 0.0,
                y: 0.30,
                z: 0.92,
            },
            PIECE_POSITIONS[0],
        ),
        mic_pose(
            Vec3Meters {
                x: -0.28,
                y: 0.84,
                z: 0.56,
            },
            PIECE_POSITIONS[1],
        ),
        mic_pose(
            Vec3Meters {
                x: -0.24,
                y: 0.46,
                z: 0.50,
            },
            PIECE_POSITIONS[1],
        ),
        mic_pose(
            Vec3Meters {
                x: -0.62,
                y: 1.12,
                z: 0.42,
            },
            PIECE_POSITIONS[2],
        ),
        mic_pose(
            Vec3Meters {
                x: 0.12,
                y: 1.16,
                z: 0.58,
            },
            Vec3Meters {
                x: 0.06,
                y: 0.88,
                z: 0.62,
            },
        ),
        mic_pose(
            Vec3Meters {
                x: 0.04,
                y: 1.62,
                z: 0.94,
            },
            Vec3Meters {
                x: 0.02,
                y: 1.36,
                z: 0.74,
            },
        ),
        mic_pose(oh_pos, kit_center),
        mic_pose(room_pos, kit_center),
    ];

    let empty_link = MicPropagationLink {
        distance_m: MIN_NEAR_FIELD_M,
        delay_ms: 0.0,
        delay_samples: 0.0,
        attenuation_linear: 1.0,
        off_axis_lpf_hz: MAX_LPF_HZ,
    };
    let mut links = [[empty_link; 8]; 8];
    let mut bleed = [[0.0_f32; 8]; 8];

    let room_gain = ROOM_PROFILE_REFLECTION[profile_idx];
    let oh_gain = OVERHEAD_PROFILE_REFLECTION[profile_idx];
    let room_bleed_base = ROOM_PROFILE_BLEED[profile_idx];

    for (piece_idx, &piece_pos) in PIECE_POSITIONS.iter().enumerate() {
        for (mic_idx, &(mic_pos, mic_axis)) in mics.iter().enumerate() {
            let delta = vec_sub(piece_pos, mic_pos);
            let raw_dist = vec_len(delta);
            let effective_dist = raw_dist.max(MIN_NEAR_FIELD_M);
            let delay_ms = effective_dist / SPEED_OF_SOUND_M_S * 1000.0;
            let delay_samples = delay_ms * 0.001 * clean_sr;

            let base_atten = (MIN_NEAR_FIELD_M / effective_dist).powi(2);
            let profile_gain = match mic_idx {
                6 => oh_gain,
                7 => room_gain,
                _ => 1.0,
            };
            let attenuation_linear = (base_atten * profile_gain).clamp(1.0e-6, 1.0);

            let dir_to_piece = vec_normalize(delta);
            let cos_theta = vec_dot(dir_to_piece, mic_axis).clamp(-1.0, 1.0);
            let on_axis_norm = (0.5 * (cos_theta + 1.0)).clamp(0.0, 1.0);
            let off_axis_lpf_hz = (MIN_LPF_HZ
                + (MAX_LPF_HZ - MIN_LPF_HZ) * on_axis_norm.powf(1.25))
            .clamp(MIN_LPF_HZ, MAX_LPF_HZ);

            links[piece_idx][mic_idx] = MicPropagationLink {
                distance_m: effective_dist,
                delay_ms,
                delay_samples,
                attenuation_linear,
                off_axis_lpf_hz,
            };

            let direct_weight = DIRECT_WEIGHTS[piece_idx][mic_idx];
            let entry = match mic_idx {
                6 => {
                    let oh_dist_scale = (2.1 / effective_dist).clamp(0.35, 1.0);
                    direct_weight * (0.55 + 0.45 * oh_dist_scale)
                }
                7 => {
                    let room_dist_scale = (3.5 / effective_dist).clamp(0.20, 1.0);
                    direct_weight * room_bleed_base * (0.45 + 0.55 * room_dist_scale)
                }
                _ => {
                    if direct_weight > 0.0 {
                        direct_weight
                    } else {
                        let atten_rel = (MIN_NEAR_FIELD_M / effective_dist).clamp(0.0, 1.0);
                        let polar_factor = 0.25 + 0.75 * on_axis_norm;
                        atten_rel * polar_factor * clean_bleed_scale * 0.85
                    }
                }
            };
            bleed[piece_idx][mic_idx] = if entry.is_finite() {
                entry.clamp(0.0, 1.0)
            } else {
                0.0
            };
        }
    }

    StudioPropagationPlan {
        sample_rate_hz: clean_sr,
        links,
        normalized_bleed_matrix: bleed,
    }
}
