use super::*;

fn energy_f64(frame: &[f64]) -> f64 {
    let mut sum = 0.0_f64;
    let mut i = 0;
    while i < frame.len() {
        sum += frame[i] * frame[i];
        i += 1;
    }
    sum
}

fn energy_f32(frame: &[f32]) -> f64 {
    let mut sum = 0.0_f64;
    let mut i = 0;
    while i < frame.len() {
        let v = f64::from(frame[i]);
        sum += v * v;
        i += 1;
    }
    sum
}

fn assert_near(actual: f64, expected: f64, tol: f64) {
    assert!(
        (actual - expected).abs() <= tol,
        "expected {expected}, got {actual} (diff {})",
        (actual - expected).abs()
    );
}

#[test]
fn identity_matrix_is_orthogonal_and_preserves_signal() {
    let mat = HoaRotationMatrix::identity();
    assert!(mat.verify_default_orthogonal().is_ok());
    let input = [0.75_f32, -0.25, 0.5, -0.1, 0.3, -0.4, 0.2, 0.6, -0.35];
    let out = mat.apply_second_order(input);
    let mut i = 0;
    while i < input.len() {
        assert_near(f64::from(out[i]), f64::from(input[i]), 1e-6);
        i += 1;
    }
}

#[test]
fn euler_matrices_are_orthogonal_and_energy_conserving() {
    let cases = [
        (35.0, 20.0, -15.0),
        (-125.0, 45.0, 70.0),
        (180.0, -60.0, 12.5),
        (0.0, 90.0, 0.0),
        (270.0, -89.5, -179.0),
    ];
    let frame = [0.4, -0.5, 0.3, 0.2, -0.15, 0.65, -0.25, 0.1, 0.55];
    let e_in = energy_f64(&frame);
    let mut idx = 0;
    while idx < cases.len() {
        let (yaw, pitch, roll) = cases[idx];
        let mat = HoaRotationMatrix::from_euler_deg(EulerAnglesDeg::new(yaw, pitch, roll));
        assert!(mat.is_ok());
        if let Ok(m) = mat {
            assert!(m.verify_orthogonal(1e-11).is_ok());
            assert_near(m.determinant_order1(), 1.0, 1e-11);
            let out = m.apply_second_order_f64(frame);
            assert_near(out[0], frame[0], 1e-12);
            assert_near(energy_f64(&out), e_in, 1e-11);
        }
        idx += 1;
    }
}

#[test]
fn second_order_rotation_matches_rotated_direction_encoding() {
    let yaw_cases = [0.0, 30.0, 90.0, -45.0, 137.5];
    let pitch_cases = [0.0, 25.0, -35.0];
    let roll_cases = [0.0, 40.0, -60.0];
    let src_dirs = [
        (0.0, 0.0),
        (30.0, 15.0),
        (-110.0, 40.0),
        (145.0, -25.0),
        (0.0, 80.0),
    ];

    for &yaw in &yaw_cases {
        for &pitch in &pitch_cases {
            for &roll in &roll_cases {
                let Ok(m) =
                    HoaRotationMatrix::from_euler_deg(EulerAnglesDeg::new(yaw, pitch, roll))
                else {
                    assert!(false);
                    return;
                };
                for &(az, el) in &src_dirs {
                    let encoded = encode_sn3d_second_order(az, el);
                    let rotated = m.apply_second_order_f64(encoded);
                    let v1 = [encoded[1], encoded[2], encoded[3]];
                    let rv = [
                        m.order1[0][0] * v1[0] + m.order1[0][1] * v1[1] + m.order1[0][2] * v1[2],
                        m.order1[1][0] * v1[0] + m.order1[1][1] * v1[1] + m.order1[1][2] * v1[2],
                        m.order1[2][0] * v1[0] + m.order1[2][1] * v1[1] + m.order1[2][2] * v1[2],
                    ];
                    let y = rv[0];
                    let z = rv[1];
                    let x = rv[2];
                    let expected = [
                        1.0,
                        y,
                        z,
                        x,
                        SQRT_3 * x * y,
                        SQRT_3 * y * z,
                        0.5 * (3.0 * z * z - 1.0),
                        SQRT_3 * x * z,
                        0.5 * SQRT_3 * (x * x - y * y),
                    ];
                    let mut c = 0;
                    while c < HOA_SOA_CHANNELS {
                        assert_near(rotated[c], expected[c], 1e-11);
                        c += 1;
                    }
                }
            }
        }
    }
}

#[test]
fn yaw_rotation_is_group_homomorphism_and_matches_azimuth_shift() {
    let Ok(m1) = HoaRotationMatrix::from_euler_deg(EulerAnglesDeg::new(37.0, 0.0, 0.0)) else {
        assert!(false);
        return;
    };
    let Ok(m2) = HoaRotationMatrix::from_euler_deg(EulerAnglesDeg::new(53.0, 0.0, 0.0)) else {
        assert!(false);
        return;
    };
    let Ok(m90) = HoaRotationMatrix::from_euler_deg(EulerAnglesDeg::new(90.0, 0.0, 0.0)) else {
        assert!(false);
        return;
    };
    let encoded = encode_sn3d_second_order(15.0, 22.0);
    let step = m2.apply_second_order_f64(m1.apply_second_order_f64(encoded));
    let combined = m90.apply_second_order_f64(encoded);
    let shifted = encode_sn3d_second_order(105.0, 22.0);
    let mut c = 0;
    while c < HOA_SOA_CHANNELS {
        assert_near(step[c], combined[c], 1e-11);
        assert_near(combined[c], shifted[c], 1e-11);
        c += 1;
    }
}

#[test]
fn rotator_smoothing_prevents_clicks_and_uses_shortest_arc() {
    let Ok(mut rot) = HoaRotator::new(AmbisonicOrder::Second, 48_000.0, 10.0) else {
        assert!(false);
        return;
    };
    assert!(
        rot.set_target_deg(EulerAnglesDeg::new(170.0, 0.0, 0.0))
            .is_ok()
    );
    rot.snap_to_target();
    assert!(
        rot.set_target_deg(EulerAnglesDeg::new(-170.0, 0.0, 0.0))
            .is_ok()
    );

    let input = [1.0_f32, 0.0, 0.0, 1.0, 0.0, 0.0, -0.5, 0.0, 0.866_025_4];
    let mut prev = rot.process_frame_soa(input);
    let mut max_step = 0.0_f32;
    let mut i = 0;
    while i < 5_000 {
        let cur = rot.process_frame_soa(input);
        assert_near(energy_f32(&cur), energy_f32(&input), 1e-4);
        let mut c = 0;
        while c < HOA_SOA_CHANNELS {
            let diff = (cur[c] - prev[c]).abs();
            if diff > max_step {
                max_step = diff;
            }
            c += 1;
        }
        prev = cur;
        i += 1;
    }
    assert!(max_step < 0.01);
    let final_yaw = rot.current_angles_deg().yaw_deg;
    assert_near(final_yaw, -170.0, 0.05);
}

#[test]
fn nan_inf_and_denormals_are_sanitized() {
    let mat = HoaRotationMatrix::identity();
    let dirty = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-42_f32,
        -1.0e-42_f32,
        0.25_f32,
        f32::NAN,
        f32::INFINITY,
        -0.5_f32,
    ];
    let out = mat.apply_second_order(dirty);
    let mut i = 0;
    while i < out.len() {
        assert!(out[i].is_finite());
        assert!(!out[i].is_subnormal());
        i += 1;
    }
    assert_near(f64::from(out[0]), 0.0, 0.0);
    assert_near(f64::from(out[1]), 0.0, 0.0);
    assert_near(f64::from(out[2]), 0.0, 0.0);
    assert_near(f64::from(out[3]), 0.0, 0.0);
    assert_near(f64::from(out[4]), 0.0, 0.0);
    assert_near(f64::from(out[5]), 0.25, 1e-6);
    assert_near(f64::from(out[8]), -0.5, 1e-6);
}

#[test]
fn error_messages_are_simplified_chinese_and_validation_works() {
    let err_sr = HoaRotator::new(AmbisonicOrder::First, 0.0, 5.0);
    assert_eq!(err_sr.err(), Some(RotationError::InvalidSampleRate));
    if let Err(e) = err_sr {
        assert!(!e.to_string().is_ascii());
    }

    let err_sm = HoaRotator::new(AmbisonicOrder::Second, 48_000.0, -1.0);
    assert_eq!(err_sm.err(), Some(RotationError::InvalidSmoothingTime));

    let err_ang = HoaRotationMatrix::from_euler_deg(EulerAnglesDeg::new(f64::NAN, 0.0, 0.0));
    assert_eq!(err_ang.err(), Some(RotationError::InvalidAngle));

    let mut bad = HoaRotationMatrix::identity();
    bad.order1[0][0] = 1.5;
    assert_eq!(
        bad.verify_default_orthogonal().err(),
        Some(RotationError::MatrixNotOrthogonal)
    );

    let mut flipped = HoaRotationMatrix::identity();
    flipped.order1[0][0] = -1.0;
    assert_eq!(
        flipped.verify_default_orthogonal().err(),
        Some(RotationError::MatrixDeterminantInvalid)
    );

    let Ok(mut rot) = HoaRotator::new(AmbisonicOrder::First, 48_000.0, 0.0) else {
        assert!(false);
        return;
    };
    let mut c0 = [1.0_f32, 0.5];
    let mut c1 = [0.2_f32, 0.3];
    let mut c2 = [0.1_f32, -0.4];
    let mut bad_slices: [&mut [f32]; 3] = [&mut c0, &mut c1, &mut c2];
    assert_eq!(
        rot.process_planar_in_place(&mut bad_slices).err(),
        Some(RotationError::ChannelCountMismatch)
    );

    let mut c3_short = [0.0_f32];
    let mut mismatch: [&mut [f32]; 4] = [&mut c0, &mut c1, &mut c2, &mut c3_short];
    assert_eq!(
        rot.process_planar_in_place(&mut mismatch).err(),
        Some(RotationError::BufferLengthMismatch)
    );
}

#[test]
fn planar_in_place_matches_interleaved_block_processing() {
    let Ok(mut rot_planar) = HoaRotator::new(AmbisonicOrder::First, 48_000.0, 2.0) else {
        assert!(false);
        return;
    };
    let Ok(mut rot_block) = HoaRotator::new(AmbisonicOrder::First, 48_000.0, 2.0) else {
        assert!(false);
        return;
    };
    assert!(
        rot_planar
            .set_target_deg(EulerAnglesDeg::new(45.0, -15.0, 10.0))
            .is_ok()
    );
    assert!(
        rot_block
            .set_target_deg(EulerAnglesDeg::new(45.0, -15.0, 10.0))
            .is_ok()
    );

    let input_frames = [
        [0.5_f32, 0.3, -0.1, 0.8],
        [0.6_f32, -0.2, 0.4, 0.1],
        [-0.3_f32, 0.7, 0.2, -0.5],
        [0.1_f32, -0.4, 0.6, 0.2],
    ];
    let mut block_out = [[0.0_f32; 4]; 4];
    assert!(
        rot_block
            .process_block_foa(&input_frames, &mut block_out)
            .is_ok()
    );

    let mut ch0 = [0.5_f32, 0.6, -0.3, 0.1];
    let mut ch1 = [0.3_f32, -0.2, 0.7, -0.4];
    let mut ch2 = [-0.1_f32, 0.4, 0.2, 0.6];
    let mut ch3 = [0.8_f32, 0.1, -0.5, 0.2];
    let mut planar: [&mut [f32]; 4] = [&mut ch0, &mut ch1, &mut ch2, &mut ch3];
    assert!(rot_planar.process_planar_in_place(&mut planar).is_ok());

    let mut f = 0;
    while f < 4 {
        assert_near(f64::from(ch0[f]), f64::from(block_out[f][0]), 1e-6);
        assert_near(f64::from(ch1[f]), f64::from(block_out[f][1]), 1e-6);
        assert_near(f64::from(ch2[f]), f64::from(block_out[f][2]), 1e-6);
        assert_near(f64::from(ch3[f]), f64::from(block_out[f][3]), 1e-6);
        f += 1;
    }
}
