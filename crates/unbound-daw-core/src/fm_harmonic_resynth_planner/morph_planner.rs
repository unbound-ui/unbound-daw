use crate::fm_harmonic_resynth_planner::patch_dto::{
    ADDITIVE_HARMONIC_COUNT, FM_OPERATOR_COUNT, MSEG_CHANNEL_COUNT, MSEG_MAX_POINTS,
    PlannerAdditiveHarmonicTemplate, PlannerFmOperatorSpec, PlannerFmPatch, PlannerFmRoutingMatrix,
    PlannerMsegChannelSpec, PlannerMsegPoint, clamp_finite, wrap_unit_finite,
};

#[derive(Clone, Debug, PartialEq)]
pub struct MorphTrajectory {
    pub source_patch_id: String,
    pub target_patch_id: String,
    pub curve_tension: f32,
    pub align_harmonic_phases: bool,
}

pub fn apply_tension_curve(t: f32, curve_tension: f32) -> f32 {
    let clamped_t = clamp_finite(t, 0.0, 1.0, 0.0);
    if clamped_t <= 0.0 {
        return 0.0;
    }
    if clamped_t >= 1.0 {
        return 1.0;
    }
    let tension = clamp_finite(curve_tension, -1.0, 1.0, 0.0);
    let exponent = 2.0_f32.powf(-tension * 2.0);
    let shaped = clamped_t.powf(exponent);
    clamp_finite(shaped, 0.0, 1.0, clamped_t)
}

pub fn interpolate_patches(
    a: &PlannerFmPatch,
    b: &PlannerFmPatch,
    t: f32,
    trajectory: &MorphTrajectory,
) -> PlannerFmPatch {
    let clamped_t = clamp_finite(t, 0.0, 1.0, 0.0);
    if clamped_t <= 0.0 {
        return a.clone();
    }
    if clamped_t >= 1.0 {
        return b.clone();
    }

    let w = apply_tension_curve(clamped_t, trajectory.curve_tension);
    let pick_b = w >= 0.5;

    let operators = std::array::from_fn(|idx| {
        interpolate_operator(&a.operators[idx], &b.operators[idx], w, pick_b)
    });

    let mut mod_depths = [[0.0_f32; FM_OPERATOR_COUNT]; FM_OPERATOR_COUNT];
    for r in 0..FM_OPERATOR_COUNT {
        for c in 0..FM_OPERATOR_COUNT {
            mod_depths[r][c] = lerp_finite(
                a.matrix.mod_depths[r][c],
                b.matrix.mod_depths[r][c],
                w,
                -4.0,
                4.0,
            );
        }
    }
    let mut carrier_mix = [0.0_f32; FM_OPERATOR_COUNT];
    for idx in 0..FM_OPERATOR_COUNT {
        carrier_mix[idx] = lerp_finite(
            a.matrix.carrier_mix[idx],
            b.matrix.carrier_mix[idx],
            w,
            0.0,
            2.0,
        );
    }

    let additive = interpolate_additive(
        &a.additive,
        &b.additive,
        w,
        trajectory.align_harmonic_phases,
    );

    let mseg_channels = std::array::from_fn(|idx| {
        interpolate_mseg(&a.mseg_channels[idx], &b.mseg_channels[idx], w, pick_b)
    });

    let poly_f = lerp_finite(
        a.polyphony_limit as f32,
        b.polyphony_limit as f32,
        w,
        1.0,
        32.0,
    );

    PlannerFmPatch {
        schema_version: if pick_b {
            b.schema_version
        } else {
            a.schema_version
        },
        patch_id: if pick_b {
            b.patch_id.clone()
        } else {
            a.patch_id.clone()
        },
        patch_name: if pick_b {
            b.patch_name.clone()
        } else {
            a.patch_name.clone()
        },
        category: if pick_b {
            b.category.clone()
        } else {
            a.category.clone()
        },
        oversample: if pick_b { b.oversample } else { a.oversample },
        polyphony_limit: poly_f.round().clamp(1.0, 32.0) as u8,
        master_gain_db: lerp_finite(a.master_gain_db, b.master_gain_db, w, -60.0, 12.0),
        operators,
        matrix: PlannerFmRoutingMatrix {
            mod_depths,
            carrier_mix,
        },
        additive,
        mseg_channels,
        morph_position: w,
    }
}

fn interpolate_operator(
    a: &PlannerFmOperatorSpec,
    b: &PlannerFmOperatorSpec,
    w: f32,
    pick_b: bool,
) -> PlannerFmOperatorSpec {
    PlannerFmOperatorSpec {
        enabled: a.enabled || b.enabled,
        waveform: if pick_b { b.waveform } else { a.waveform },
        mod_mode: if pick_b { b.mod_mode } else { a.mod_mode },
        freq_mode: if pick_b { b.freq_mode } else { a.freq_mode },
        ratio: lerp_finite(a.ratio, b.ratio, w, 0.0625, 32.0),
        fixed_hz: lerp_finite(a.fixed_hz, b.fixed_hz, w, 1.0, 20_000.0),
        detune_cents: lerp_finite(a.detune_cents, b.detune_cents, w, -1200.0, 1200.0),
        phase_offset_norm: lerp_phase_shortest(a.phase_offset_norm, b.phase_offset_norm, w),
        output_level: lerp_finite(a.output_level, b.output_level, w, 0.0, 2.0),
        pan: lerp_finite(a.pan, b.pan, w, -1.0, 1.0),
        self_feedback: lerp_finite(a.self_feedback, b.self_feedback, w, -4.0, 4.0),
        feedback_damping: lerp_finite(a.feedback_damping, b.feedback_damping, w, 0.0, 1.0),
        velocity_sensitivity: lerp_finite(
            a.velocity_sensitivity,
            b.velocity_sensitivity,
            w,
            0.0,
            1.0,
        ),
        key_tracking: lerp_finite(a.key_tracking, b.key_tracking, w, 0.0, 2.0),
    }
}

fn interpolate_additive(
    a: &PlannerAdditiveHarmonicTemplate,
    b: &PlannerAdditiveHarmonicTemplate,
    w: f32,
    align_phases: bool,
) -> PlannerAdditiveHarmonicTemplate {
    let mut amplitudes = [0.0_f32; ADDITIVE_HARMONIC_COUNT];
    let mut phases_norm = [0.0_f32; ADDITIVE_HARMONIC_COUNT];

    for idx in 0..ADDITIVE_HARMONIC_COUNT {
        amplitudes[idx] = lerp_finite(a.amplitudes[idx], b.amplitudes[idx], w, 0.0, 1.0);
        phases_norm[idx] = if align_phases {
            lerp_phase_shortest(a.phases_norm[idx], b.phases_norm[idx], w)
        } else {
            let pa = wrap_unit_finite(a.phases_norm[idx]);
            let pb = wrap_unit_finite(b.phases_norm[idx]);
            wrap_unit_finite(pa + (pb - pa) * w)
        };
    }

    PlannerAdditiveHarmonicTemplate {
        enabled: a.enabled || b.enabled,
        mix_level: lerp_finite(a.mix_level, b.mix_level, w, 0.0, 2.0),
        amplitudes,
        phases_norm,
        prism_amount: lerp_finite(a.prism_amount, b.prism_amount, w, -1.0, 1.0),
        inharmonicity: lerp_finite(a.inharmonicity, b.inharmonicity, w, 0.0, 1.0),
        formant_shift_semitones: lerp_finite(
            a.formant_shift_semitones,
            b.formant_shift_semitones,
            w,
            -24.0,
            24.0,
        ),
        formant_q: lerp_finite(a.formant_q, b.formant_q, w, 0.25, 16.0),
        tilt_db_per_oct: lerp_finite(a.tilt_db_per_oct, b.tilt_db_per_oct, w, -18.0, 18.0),
        odd_even_balance: lerp_finite(a.odd_even_balance, b.odd_even_balance, w, -1.0, 1.0),
    }
}

fn interpolate_mseg(
    a: &PlannerMsegChannelSpec,
    b: &PlannerMsegChannelSpec,
    w: f32,
    pick_b: bool,
) -> PlannerMsegChannelSpec {
    let count = a
        .point_count
        .max(b.point_count)
        .clamp(2, MSEG_MAX_POINTS as u8);
    let max_idx = count - 1;
    let mut points = [PlannerMsegPoint::default(); MSEG_MAX_POINTS];
    let mut prev_t = 0.0_f32;

    for (idx, dst) in points.iter_mut().enumerate() {
        let pa = a.points[idx];
        let pb = b.points[idx];
        let t_val = if idx == 0 {
            0.0
        } else {
            lerp_finite(pa.time_sec, pb.time_sec, w, 0.0, 60.0).max(prev_t)
        };
        prev_t = t_val;
        *dst = PlannerMsegPoint {
            time_sec: t_val,
            level: lerp_finite(pa.level, pb.level, w, 0.0, 1.0),
            tension: lerp_finite(pa.tension, pb.tension, w, -1.0, 1.0),
        };
    }

    let loop_start_idx = (if pick_b {
        b.loop_start_idx
    } else {
        a.loop_start_idx
    })
    .min(max_idx);
    let loop_end_idx = (if pick_b {
        b.loop_end_idx
    } else {
        a.loop_end_idx
    })
    .max(loop_start_idx)
    .min(max_idx);
    let release_idx = (if pick_b { b.release_idx } else { a.release_idx }).min(max_idx);

    PlannerMsegChannelSpec {
        enabled: a.enabled || b.enabled,
        loop_mode: if pick_b { b.loop_mode } else { a.loop_mode },
        tempo_sync: if pick_b { b.tempo_sync } else { a.tempo_sync },
        point_count: count,
        loop_start_idx,
        loop_end_idx,
        release_idx,
        points,
        target: if pick_b { b.target } else { a.target },
        depth: lerp_finite(a.depth, b.depth, w, -2.0, 2.0),
    }
}

fn lerp_finite(a: f32, b: f32, w: f32, min: f32, max: f32) -> f32 {
    let ca = clamp_finite(a, min, max, min);
    let cb = clamp_finite(b, min, max, min);
    let val = ca + (cb - ca) * w;
    clamp_finite(val, min, max, ca)
}

pub(crate) fn lerp_phase_shortest(pa: f32, pb: f32, w: f32) -> f32 {
    let a = wrap_unit_finite(pa);
    let b = wrap_unit_finite(pb);
    let mut diff = b - a;
    if diff > 0.5 {
        diff -= 1.0;
    } else if diff < -0.5 {
        diff += 1.0;
    }
    wrap_unit_finite(a + diff * w)
}

pub const fn mseg_channel_count() -> usize {
    MSEG_CHANNEL_COUNT
}
