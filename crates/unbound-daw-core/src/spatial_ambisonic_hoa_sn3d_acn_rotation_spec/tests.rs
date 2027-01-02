use super::*;

#[test]
fn acn_index_and_inverse_roundtrip() {
    let order = AmbisonicOrder::new(7)
        .ok()
        .unwrap_or_else(|| unreachable_fallback());
    let total = order.channel_count();
    assert_eq!(total, 64);

    let mut seen = BTreeSet::new();
    for l in 0..=7 {
        let li = l as isize;
        for m in -li..=li {
            let acn = AmbisonicOrder::acn_index(l, m);
            assert!(acn.is_ok());
            if let Ok(idx) = acn {
                assert!(seen.insert(idx));
                let decoded = order.acn_to_lm(idx);
                assert_eq!(decoded, Ok((l, m)));
            }
        }
    }
    assert_eq!(seen.len(), total);
    assert!(AmbisonicOrder::new(8).is_err());
    assert!(order.acn_to_lm(64).is_err());
    assert!(AmbisonicOrder::acn_index(2, 3).is_err());
    let labels = order.channel_label_map();
    assert_eq!(labels.len(), 64);
    assert_eq!(labels.get(&0).map(String::as_str), Some("ACN0_W(0,0)"));
    assert_eq!(labels.get(&1).map(String::as_str), Some("ACN1_Y(1,-1)"));
    assert_eq!(labels.get(&2).map(String::as_str), Some("ACN2_Z(1,0)"));
    assert_eq!(labels.get(&3).map(String::as_str), Some("ACN3_X(1,1)"));
}

fn unreachable_fallback() -> AmbisonicOrder {
    match AmbisonicOrder::new(0) {
        Ok(o) => o,
        Err(_) => loop {},
    }
}

#[test]
fn block_rotation_orthogonality_and_group_homomorphism_up_to_5oa() {
    let order = match AmbisonicOrder::new(5) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let e1 = match EulerAnglesDeg::zyx(37.5, -22.25, 14.75) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let e2 = match EulerAnglesDeg::zyx(-118.0, 41.0, -63.5) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let q1 = match e1.to_quaternion() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let q2 = match e2.to_quaternion() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let d1 = match BlockRotationMatrix::from_quaternion(order, q1) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let d2 = match BlockRotationMatrix::from_quaternion(order, q2) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let d_composed = match d2.compose(&d1) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let d_direct = match BlockRotationMatrix::from_quaternion(order, q2.mul(q1)) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };

    let audit = d1.audit(1.0e-10);
    assert!(
        audit.is_valid,
        "max_ortho={}, max_det={}",
        audit.max_ortho_error, audit.max_det_deviation
    );
    assert!(audit.failed_degrees.is_empty());

    let audit2 = d2.audit(1.0e-10);
    assert!(audit2.is_valid);

    for l in 0..=5 {
        let bc = d_composed.block(l);
        let bd = d_direct.block(l);
        assert!(bc.is_some() && bd.is_some());
        if let (Some(a), Some(b)) = (bc, bd) {
            let diff = a.max_abs_diff(b);
            assert!(diff < 1.0e-10, "degree {} homomorphism diff {}", l, diff);
        }
    }
}

#[test]
fn encoding_rotation_equivariance_7oa() {
    let order = match AmbisonicOrder::new(7) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let dir = match SphericalDirection::new(42.0, -18.5) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let euler = match EulerAnglesDeg::zyx(65.0, 29.0, -47.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let rot = match BlockRotationMatrix::from_euler(order, euler) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };

    let enc = encode_sn3d_direction(order, dir);
    let mut rotated = vec![0.0; order.channel_count()];
    assert!(rot.rotate_frame(&enc, &mut rotated).is_ok());

    let vec_rot = rot.cartesian().apply(dir.to_unit_vec3());
    let expected = encode_sn3d_unit_vec3(order, vec_rot);

    let mut max_err = 0.0_f64;
    for (a, b) in rotated.iter().zip(expected.iter()) {
        let err = (a - b).abs();
        if err > max_err {
            max_err = err;
        }
    }
    assert!(max_err < 1.0e-9, "7OA equivariance max_err={}", max_err);

    let e_in = frame_energy(&enc);
    let e_out = frame_energy(&rotated);
    assert!((e_in - e_out).abs() < 1.0e-10);
}

#[test]
fn pure_yaw_rotation_matches_analytical_azimuth_shift() {
    let order = match AmbisonicOrder::new(3) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let yaw_deg = 90.0;
    let euler = match EulerAnglesDeg::zyx(yaw_deg, 0.0, 0.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let rot = match BlockRotationMatrix::from_euler(order, euler) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };

    let front = match SphericalDirection::new(0.0, 0.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let left = match SphericalDirection::new(90.0, 0.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let in_frame = encode_sn3d_direction(order, front);
    let expected = encode_sn3d_direction(order, left);
    let mut out_frame = vec![0.0; order.channel_count()];
    assert!(rot.rotate_frame(&in_frame, &mut out_frame).is_ok());

    for (a, b) in out_frame.iter().zip(expected.iter()) {
        assert!((a - b).abs() < 1.0e-11);
    }
}

#[test]
fn inverse_rotation_and_energy_conservation_per_degree() {
    let order = match AmbisonicOrder::new(4) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let euler = match EulerAnglesDeg::new(131.0, -54.0, 22.0, RotationOrder::YxzPitchYawRoll) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let rot = match BlockRotationMatrix::from_euler(order, euler) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let inv = rot.transpose();

    let mut frame = vec![0.0; order.channel_count()];
    for (i, slot) in frame.iter_mut().enumerate() {
        *slot = ((i as f64) * 0.37).sin();
    }
    let mut tmp = vec![0.0; order.channel_count()];
    let mut restored = vec![0.0; order.channel_count()];
    assert!(rot.rotate_frame(&frame, &mut tmp).is_ok());
    assert!(inv.rotate_frame(&tmp, &mut restored).is_ok());

    for (a, b) in frame.iter().zip(restored.iter()) {
        assert!((a - b).abs() < 1.0e-11);
    }

    let p_in = degree_energy_profile(order, &frame);
    let p_out = degree_energy_profile(order, &tmp);
    assert!(p_in.is_ok() && p_out.is_ok());
    if let (Ok(pin), Ok(pout)) = (p_in, p_out) {
        for l in 0..=4 {
            let e0 = pin.get(&l).copied().unwrap_or(0.0);
            let e1 = pout.get(&l).copied().unwrap_or(0.0);
            assert!((e0 - e1).abs() < 1.0e-10);
        }
    }
}

#[test]
fn normalization_conversions_roundtrip() {
    let order1 = match AmbisonicOrder::new(1) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let sn3d = [0.7, -0.2, 0.4, 0.5];
    let mut n3d = [0.0; 4];
    let mut back_sn3d = [0.0; 4];
    let mut fuma = [0.0; 4];
    let mut back_from_fuma = [0.0; 4];

    assert!(
        convert_normalization(
            order1,
            NormalizationScheme::Sn3d,
            NormalizationScheme::N3d,
            &sn3d,
            &mut n3d
        )
        .is_ok()
    );
    assert!(
        convert_normalization(
            order1,
            NormalizationScheme::N3d,
            NormalizationScheme::Sn3d,
            &n3d,
            &mut back_sn3d
        )
        .is_ok()
    );
    for (a, b) in sn3d.iter().zip(back_sn3d.iter()) {
        assert!((a - b).abs() < 1.0e-12);
    }

    assert!(
        convert_normalization(
            order1,
            NormalizationScheme::Sn3d,
            NormalizationScheme::Fuma,
            &sn3d,
            &mut fuma
        )
        .is_ok()
    );
    assert!(
        convert_normalization(
            order1,
            NormalizationScheme::Fuma,
            NormalizationScheme::Sn3d,
            &fuma,
            &mut back_from_fuma
        )
        .is_ok()
    );
    for (a, b) in sn3d.iter().zip(back_from_fuma.iter()) {
        assert!((a - b).abs() < 1.0e-12);
    }

    let order2 = match AmbisonicOrder::new(2) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let s2 = [0.0; 9];
    let mut o2 = [0.0; 9];
    assert!(
        convert_normalization(
            order2,
            NormalizationScheme::Sn3d,
            NormalizationScheme::Fuma,
            &s2,
            &mut o2
        )
        .is_err()
    );
}

#[test]
fn head_tracker_smoother_tare_deadzone_and_slerp() {
    let cfg = match spatial_mix_3oa_default() {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let mut smoother = match HeadTrackerSmoother::new(cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let fp1 = smoother.config().fingerprint_fnv1a64();
    let cfg2 = match spatial_mix_3oa_default() {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(fp1, cfg2.fingerprint_fnv1a64());

    let raw_tare = match EulerAnglesDeg::zyx(30.0, 0.0, 0.0) {
        Ok(e) => match e.to_quaternion() {
            Ok(q) => q,
            Err(err) => {
                assert!(false, "{}", err);
                return;
            }
        },
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(smoother.tare(raw_tare).is_ok());

    let target = match EulerAnglesDeg::zyx(120.0, 0.0, 0.0) {
        Ok(e) => match e.to_quaternion() {
            Ok(q) => q,
            Err(err) => {
                assert!(false, "{}", err);
                return;
            }
        },
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let q_step = match smoother.update(target, 0.01) {
        Ok(q) => q,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let euler_step = match q_step.to_zyx_euler_deg() {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(euler_step.yaw_deg > 0.0 && euler_step.yaw_deg < 90.0);
    assert_eq!(smoother.sample_count(), 1);

    let rot_mat = smoother.current_rotation_matrix();
    assert!(rot_mat.is_ok());

    let presets_ok = head_tracking_foa_default().is_ok() && broadcast_5oa_precision().is_ok();
    assert!(presets_ok);
}

#[test]
fn planar_block_slerp_and_error_messages_zh() {
    let order = match AmbisonicOrder::new(2) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let ch = order.channel_count();
    let frames = 16usize;
    let mut input = vec![0.0; ch * frames];
    let mut output = vec![0.0; ch * frames];
    let dir = match SphericalDirection::new(0.0, 0.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let frame = encode_sn3d_direction(order, dir);
    for c in 0..ch {
        for s in 0..frames {
            input[c * frames + s] = frame[c];
        }
    }
    let end_q = match EulerAnglesDeg::zyx(90.0, 15.0, -10.0) {
        Ok(e) => match e.to_quaternion() {
            Ok(q) => q,
            Err(err) => {
                assert!(false, "{}", err);
                return;
            }
        },
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(
        rotate_block_with_slerp_planar(
            order,
            Quaternion::identity(),
            end_q,
            &input,
            &mut output,
            frames,
            4
        )
        .is_ok()
    );

    let e0: f64 = (0..ch).map(|c| input[c * frames] * input[c * frames]).sum();
    let e_last: f64 = (0..ch)
        .map(|c| {
            let v = output[c * frames + (frames - 1)];
            v * v
        })
        .sum();
    assert!((e0 - e_last).abs() < 1.0e-10);

    let err_zero = Quaternion::new(0.0, 0.0, 0.0, 0.0);
    assert!(err_zero.is_err());
    if let Err(err) = err_zero {
        assert!(err.message_zh().contains("四元数"));
    }

    let bad_f32_in = [0.0_f32; 3];
    let mut bad_f32_out = [0.0_f32; 3];
    let rot_id = BlockRotationMatrix::identity(order);
    let err_ch = rot_id.rotate_frame_f32(&bad_f32_in, &mut bad_f32_out);
    assert!(err_ch.is_err());
    if let Err(err) = err_ch {
        assert!(err.message_zh().contains("通道数"));
    }
}
