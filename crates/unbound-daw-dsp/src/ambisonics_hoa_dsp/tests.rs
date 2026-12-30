use std::collections::BTreeSet;
use std::f64::consts::{PI, TAU};
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use super::{
    AmbisonicsHoaEngine, AmbisonicsHoaError, HOA3_CHANNEL_COUNT, HoaDecodeMode, HoaEngineConfig,
    HoaOrder, HoaRotationAngles, HoaRotationMatrix, HoaSourceParams, MAX_SPEAKERS,
    SphericalDirection, VbapSpeakerDecoder, apply_hoa_rotation_block, atmos_704_speakers,
    encode_hoa_gains, evaluate_sn3d_from_unit_vec, render_hoa_offline, spread_order_weight,
    stereo_20_speakers, surround_50_speakers,
};

fn fibonacci_sphere_directions(count: usize) -> Vec<SphericalDirection> {
    let golden_angle = PI * (3.0 - 5.0_f64.sqrt());
    let mut dirs = Vec::with_capacity(count);
    for i in 0..count {
        let z = 1.0 - 2.0 * ((i as f64) + 0.5) / (count as f64);
        let el_deg = z.clamp(-1.0, 1.0).asin().to_degrees();
        let az_deg = ((golden_angle * (i as f64)).rem_euclid(TAU) - PI).to_degrees();
        dirs.push(SphericalDirection::new(az_deg, el_deg));
    }
    dirs
}

#[test]
fn sn3d_energy_conservation_across_1000_spherical_points() {
    let dirs = fibonacci_sphere_directions(1_000);
    let mut max_err = 0.0_f64;

    for dir in dirs {
        let g = encode_hoa_gains(dir, 0.0, HoaOrder::Third);
        let e0 = g[0] * g[0];
        let e1: f64 = g[1..4].iter().map(|v| v * v).sum();
        let e2: f64 = g[4..9].iter().map(|v| v * v).sum();
        let e3: f64 = g[9..16].iter().map(|v| v * v).sum();
        for e in [e0, e1, e2, e3] {
            let err = (e - 1.0).abs();
            if err > max_err {
                max_err = err;
            }
        }
    }

    assert!(
        max_err <= 1e-12,
        "SN3D energy conservation max error {max_err:e} exceeded 1e-12"
    );
}

#[test]
fn spread_order_weighting_and_foa_zero_tail() {
    let dir = SphericalDirection::new(37.5, 22.0);
    let g_point = encode_hoa_gains(dir, 0.0, HoaOrder::Third);
    let g_mid = encode_hoa_gains(dir, 0.5, HoaOrder::Third);
    let g_full = encode_hoa_gains(dir, 1.0, HoaOrder::Third);

    assert!((g_mid[0] - 1.0).abs() <= 1e-15);
    assert!((g_full[0] - 1.0).abs() <= 1e-15);

    let w1 = spread_order_weight(0.5, 1);
    let w2 = spread_order_weight(0.5, 2);
    let w3 = spread_order_weight(0.5, 3);
    assert!((w1 - 0.5_f64.powf(1.35)).abs() <= 1e-15);
    assert!((w2 - 0.5_f64.powf(2.70)).abs() <= 1e-15);
    assert!((w3 - 0.5_f64.powf(4.05)).abs() <= 1e-15);

    for i in 1..4 {
        assert!((g_mid[i] - g_point[i] * w1).abs() <= 1e-14);
        assert_eq!(g_full[i], 0.0);
    }
    for i in 4..9 {
        assert!((g_mid[i] - g_point[i] * w2).abs() <= 1e-14);
        assert_eq!(g_full[i], 0.0);
    }
    for i in 9..16 {
        assert!((g_mid[i] - g_point[i] * w3).abs() <= 1e-14);
        assert_eq!(g_full[i], 0.0);
    }

    let g_foa = encode_hoa_gains(dir, 0.25, HoaOrder::First);
    for &v in &g_foa[4..16] {
        assert_eq!(v, 0.0);
    }
}

#[test]
fn wigner_d_rotation_orthogonality_and_equivariance() {
    let angle_sets = [
        HoaRotationAngles::new(0.0, 0.0, 0.0),
        HoaRotationAngles::new(45.0, 0.0, 0.0),
        HoaRotationAngles::new(0.0, 35.0, 0.0),
        HoaRotationAngles::new(0.0, 0.0, -60.0),
        HoaRotationAngles::new(123.4, -27.8, 51.2),
        HoaRotationAngles::new(-165.0, 72.5, -110.0),
    ];
    let dirs = fibonacci_sphere_directions(100);
    let mut max_ortho_err = 0.0_f64;
    let mut max_equiv_err = 0.0_f64;

    for angles in angle_sets {
        let rot = HoaRotationMatrix::from_zyx_euler(angles);
        let ortho_err = rot.orthogonality_error();
        if ortho_err > max_ortho_err {
            max_ortho_err = ortho_err;
        }

        let yaw = angles.yaw_deg.to_radians();
        let pitch = angles.pitch_deg.to_radians();
        let roll = angles.roll_deg.to_radians();
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let (sr, cr) = roll.sin_cos();
        let m = [
            [cy * cp, cy * sp * sr - sy * cr, cy * sp * cr + sy * sr],
            [sy * cp, sy * sp * sr + cy * cr, sy * sp * cr - cy * sr],
            [-sp, cp * sr, cp * cr],
        ];

        for &dir in &dirs {
            let u = dir.to_ambisonic_unit_vec();
            let u_rot = [
                m[0][0] * u[0] + m[0][1] * u[1] + m[0][2] * u[2],
                m[1][0] * u[0] + m[1][1] * u[1] + m[1][2] * u[2],
                m[2][0] * u[0] + m[2][1] * u[1] + m[2][2] * u[2],
            ];
            let y_u = evaluate_sn3d_from_unit_vec(u, HoaOrder::Third);
            let y_rot_expected = evaluate_sn3d_from_unit_vec(u_rot, HoaOrder::Third);
            let y_rot_actual = rot.rotate_frame_f64(HoaOrder::Third, &y_u);

            for c in 0..HOA3_CHANNEL_COUNT {
                let err = (y_rot_actual[c] - y_rot_expected[c]).abs();
                if err > max_equiv_err {
                    max_equiv_err = err;
                }
            }
        }
    }

    assert!(
        max_ortho_err <= 1e-11,
        "Wigner-D orthogonality error {max_ortho_err:e} exceeded 1e-11"
    );
    assert!(
        max_equiv_err <= 1e-11,
        "Wigner-D spherical equivariance error {max_equiv_err:e} exceeded 1e-11"
    );
}

#[test]
fn vbap_2d_and_3d_constant_power_normalization() {
    let dec_2d = VbapSpeakerDecoder::new(
        &surround_50_speakers(),
        HoaOrder::Third,
        HoaDecodeMode::AllRad,
    )
    .ok()
    .unwrap();
    let dec_3d = VbapSpeakerDecoder::new(
        &atmos_704_speakers(),
        HoaOrder::Third,
        HoaDecodeMode::AllRad,
    )
    .ok()
    .unwrap();
    assert!(!dec_2d.is_3d());
    assert!(dec_3d.is_3d());
    assert!(dec_3d.triangle_count() >= 10);

    let dirs = fibonacci_sphere_directions(1_000);
    let mut max_err_2d = 0.0_f64;
    let mut max_err_3d = 0.0_f64;

    for dir in dirs {
        let g2 = dec_2d.compute_vbap_gains(dir);
        let p2: f64 = g2.iter().map(|v| v * v).sum();
        max_err_2d = max_err_2d.max((p2 - 1.0).abs());
        assert!(g2.iter().all(|&v| v >= 0.0 && v.is_finite()));

        let g3 = dec_3d.compute_vbap_gains(dir);
        let p3: f64 = g3.iter().map(|v| v * v).sum();
        max_err_3d = max_err_3d.max((p3 - 1.0).abs());
        assert!(g3.iter().all(|&v| v >= 0.0 && v.is_finite()));
    }

    assert!(
        max_err_2d <= 1e-9,
        "2D VBAP constant power error {max_err_2d:e} exceeded 1e-9"
    );
    assert!(
        max_err_3d <= 1e-9,
        "3D VBAP constant power error {max_err_3d:e} exceeded 1e-9"
    );
}

#[test]
fn all_decode_modes_produce_finite_non_zero_output() {
    let speakers = atmos_704_speakers();
    let hoa = encode_hoa_gains(SphericalDirection::new(45.0, 20.0), 0.1, HoaOrder::Third);
    let hoa_f32: [f32; HOA3_CHANNEL_COUNT] = std::array::from_fn(|i| hoa[i] as f32);

    for mode in [
        HoaDecodeMode::Basic,
        HoaDecodeMode::MaxRe,
        HoaDecodeMode::AllRad,
    ] {
        let dec = VbapSpeakerDecoder::new(&speakers, HoaOrder::Third, mode)
            .ok()
            .unwrap();
        let mut out = [[0.0_f32; MAX_SPEAKERS]; 1];
        dec.decode_hoa_block(&[hoa_f32], &mut out);
        let energy: f64 = out[0][..speakers.len()]
            .iter()
            .map(|&v| f64::from(v) * f64::from(v))
            .sum();
        assert!(energy > 1e-4, "mode {mode:?} produced near-zero energy");
        assert!(out[0].iter().all(|v| v.is_finite()));
    }
}

#[test]
fn rt_hot_paths_strictly_zero_heap_allocations() {
    let speakers = atmos_704_speakers();
    let config = HoaEngineConfig {
        order: HoaOrder::Third,
        decode_mode: HoaDecodeMode::AllRad,
        sample_rate_hz: 48_000.0,
        smoothing_tau_ms: 8.0,
    };
    let mut engine = AmbisonicsHoaEngine::new(config, &speakers).ok().unwrap();
    let decoder = VbapSpeakerDecoder::new(&speakers, HoaOrder::Third, HoaDecodeMode::AllRad)
        .ok()
        .unwrap();
    let rotation = HoaRotationMatrix::from_zyx_euler(HoaRotationAngles::new(35.0, -15.0, 20.0));

    let mono_in = [0.25_f32; 128];
    let mut hoa_buf = [[0.0_f32; HOA3_CHANNEL_COUNT]; 128];
    let mut hoa_rot = [[0.0_f32; HOA3_CHANNEL_COUNT]; 128];
    let mut spk_buf = [[0.0_f32; MAX_SPEAKERS]; 128];

    assert_no_alloc(|| {
        for step in 0..64_usize {
            let az = -180.0 + (step as f64) * 5.0;
            let gains = encode_hoa_gains(SphericalDirection::new(az, 15.0), 0.15, HoaOrder::Third);
            for frame in &mut hoa_buf {
                for c in 0..HOA3_CHANNEL_COUNT {
                    frame[c] = (gains[c] * 0.25) as f32;
                }
            }
            apply_hoa_rotation_block(&rotation, HoaOrder::Third, &hoa_buf, &mut hoa_rot);
            decoder.decode_hoa_block(&hoa_rot, &mut spk_buf);

            engine.set_source_params(HoaSourceParams {
                direction: SphericalDirection::new(az, 10.0),
                spread: 0.2,
                gain: 0.8,
            });
            engine.set_rotation_angles(HoaRotationAngles::new(az * 0.25, 10.0, -5.0));
            let _ = engine.process_mono_block(&mono_in, &mut hoa_buf, &mut spk_buf);
        }
    });
}

#[test]
fn rt_chunking_matches_offline_render_within_1e6() {
    let speakers = atmos_704_speakers();
    let config = HoaEngineConfig {
        order: HoaOrder::Third,
        decode_mode: HoaDecodeMode::AllRad,
        sample_rate_hz: 48_000.0,
        smoothing_tau_ms: 12.0,
    };
    let source = HoaSourceParams {
        direction: SphericalDirection::new(55.0, 28.0),
        spread: 0.22,
        gain: 0.9,
    };
    let rotation = HoaRotationAngles::new(-42.0, 18.0, 11.5);

    let total_frames = 2_048_usize;
    let mono_in: Vec<f32> = (0..total_frames)
        .map(|i| {
            let t = (i as f64) / 48_000.0;
            ((TAU * 440.0 * t).sin() * 0.6 + (TAU * 1100.0 * t).cos() * 0.3) as f32
        })
        .collect();

    let offline = render_hoa_offline(config, &speakers, source, rotation, &mono_in)
        .ok()
        .unwrap();

    for block_size in [32_usize, 64, 128, 256, 512] {
        let mut engine = AmbisonicsHoaEngine::new(config, &speakers).ok().unwrap();
        engine.set_source_params(source);
        engine.set_rotation_angles(rotation);

        let mut hoa_rt = vec![[0.0_f32; HOA3_CHANNEL_COUNT]; total_frames];
        let mut spk_rt = vec![[0.0_f32; MAX_SPEAKERS]; total_frames];

        let mut offset = 0_usize;
        while offset < total_frames {
            let end = (offset + block_size).min(total_frames);
            let _ = engine.process_mono_block(
                &mono_in[offset..end],
                &mut hoa_rt[offset..end],
                &mut spk_rt[offset..end],
            );
            offset = end;
        }

        let mut max_hoa_diff = 0.0_f32;
        let mut max_spk_diff = 0.0_f32;
        for f in 0..total_frames {
            for c in 0..HOA3_CHANNEL_COUNT {
                max_hoa_diff = max_hoa_diff.max((hoa_rt[f][c] - offline.hoa_frames[f][c]).abs());
            }
            for s in 0..speakers.len() {
                max_spk_diff =
                    max_spk_diff.max((spk_rt[f][s] - offline.speaker_frames[f][s]).abs());
            }
        }

        assert!(
            max_hoa_diff <= 1e-6,
            "block size {block_size} HOA max_abs_diff {max_hoa_diff:e} > 1e-6"
        );
        assert!(
            max_spk_diff <= 1e-6,
            "block size {block_size} speaker max_abs_diff {max_spk_diff:e} > 1e-6"
        );
    }
}

#[test]
fn nan_inf_and_denormal_immunity_across_pipeline() {
    let speakers = stereo_20_speakers();
    let config = HoaEngineConfig::default();
    let mut engine = AmbisonicsHoaEngine::new(config, &speakers).ok().unwrap();

    engine.set_source_params(HoaSourceParams {
        direction: SphericalDirection::new(f64::NAN, f64::INFINITY),
        spread: f64::NEG_INFINITY,
        gain: f64::NAN,
    });
    engine.set_rotation_angles(HoaRotationAngles::new(
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ));

    let dirty_in = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1e-40_f32,
        -1e-42_f32,
        0.5_f32,
        0.0_f32,
        -0.5_f32,
    ];
    let mut hoa_out = [[0.0_f32; HOA3_CHANNEL_COUNT]; 8];
    let mut spk_out = [[0.0_f32; MAX_SPEAKERS]; 8];

    let telemetry = engine.process_mono_block(&dirty_in, &mut hoa_out, &mut spk_out);
    assert!(telemetry.total_hoa_energy.is_finite());
    assert!(telemetry.total_speaker_energy.is_finite());

    for f in 0..dirty_in.len() {
        for &v in &hoa_out[f] {
            assert!(v.is_finite() && !v.is_subnormal());
        }
        for &v in &spk_out[f] {
            assert!(v.is_finite() && !v.is_subnormal());
        }
    }
}

#[test]
fn validation_rejects_invalid_configs() {
    assert!(matches!(
        VbapSpeakerDecoder::new(
            &[SphericalDirection::new(0.0, 0.0)],
            HoaOrder::First,
            HoaDecodeMode::Basic,
        ),
        Err(AmbisonicsHoaError::InvalidSpeakerCount { .. })
    ));
    assert!(matches!(
        VbapSpeakerDecoder::new(
            &[
                SphericalDirection::new(f64::NAN, 0.0),
                SphericalDirection::new(-30.0, 0.0),
            ],
            HoaOrder::First,
            HoaDecodeMode::Basic,
        ),
        Err(AmbisonicsHoaError::NonFiniteSpeakerDirection { index: 0 })
    ));
    assert!(matches!(
        AmbisonicsHoaEngine::new(
            HoaEngineConfig {
                sample_rate_hz: 0.0,
                ..HoaEngineConfig::default()
            },
            &stereo_20_speakers(),
        ),
        Err(AmbisonicsHoaError::InvalidSampleRate { .. })
    ));
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ambisonics_hoa_dsp");
    let entries = fs::read_dir(&dir).ok().unwrap();
    let mut checked_files = BTreeSet::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let content = fs::read_to_string(&path).ok().unwrap();
        assert!(
            !content.contains(concat!("/", "/")),
            "line comment found in {name}"
        );
        assert!(
            !content.contains(concat!("/", "*")),
            "block comment found in {name}"
        );
        if name != "tests.rs" {
            for forbidden in [
                "unsafe",
                "extern ",
                "HashMap",
                "HashSet",
                ".unwrap(",
                ".expect(",
                "panic!(",
                "todo!(",
                "unimplemented!(",
            ] {
                assert!(
                    !content.contains(forbidden),
                    "forbidden token '{forbidden}' found in {name}"
                );
            }
        }
        checked_files.insert(name);
    }

    assert!(checked_files.len() >= 7);
    assert!(checked_files.contains("mod.rs"));
    assert!(checked_files.contains("harmonics.rs"));
    assert!(checked_files.contains("rotation.rs"));
    assert!(checked_files.contains("vbap.rs"));
    assert!(checked_files.contains("engine.rs"));
    assert!(checked_files.contains("error.rs"));
    assert!(checked_files.contains("tests.rs"));
}
