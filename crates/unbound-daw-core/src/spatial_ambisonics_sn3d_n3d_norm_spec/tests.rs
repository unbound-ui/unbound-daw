use super::*;

fn assert_close(actual: f64, expected: f64, tol: f64) {
    assert!(
        (actual - expected).abs() <= tol,
        "actual={actual} expected={expected} tol={tol}"
    );
}

#[test]
fn acn_round_trip_all_supported_orders() {
    let max_order = max_supported_hoa_order();
    let total = match channel_count_for_order(max_order) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    assert_eq!(total, 64);
    for acn in 0..total {
        let (order, degree) = match acn_to_order_degree(acn) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "{}", e.message_zh());
                return;
            }
        };
        let back = match order_degree_to_acn(order, degree) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "{}", e.message_zh());
                return;
            }
        };
        assert_eq!(back, acn);
    }
}

#[test]
fn acn_and_fuma_index_bijection_through_order_3() {
    let fuma_total = match channel_count_for_order(max_fuma_order()) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    assert_eq!(fuma_total, 16);
    for fuma_idx in 0..fuma_total {
        let acn = match fuma_index_to_acn(fuma_idx) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "{}", e.message_zh());
                return;
            }
        };
        let back = match acn_to_fuma_index(acn) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "{}", e.message_zh());
                return;
            }
        };
        assert_eq!(back, fuma_idx);
        let desc = match describe_acn_component(acn) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "{}", e.message_zh());
                return;
            }
        };
        assert_eq!(desc.fuma_index, Some(fuma_idx));
        assert!(desc.fuma_label.is_some());
    }
    assert!(describe_acn_component(16).is_ok());
    if let Ok(desc) = describe_acn_component(16) {
        assert_eq!(desc.order, 4);
        assert_eq!(desc.fuma_index, None);
        assert_eq!(desc.fuma_label, None);
    }
}

#[test]
fn normalization_gain_exact_reference_values() {
    let tol = 1e-12;
    assert_close(sn3d_to_n3d_gain(0).unwrap_or(-1.0), 1.0, tol);
    assert_close(sn3d_to_n3d_gain(1).unwrap_or(-1.0), 3.0_f64.sqrt(), tol);
    assert_close(sn3d_to_n3d_gain(2).unwrap_or(-1.0), 5.0_f64.sqrt(), tol);
    assert_close(sn3d_to_n3d_gain(3).unwrap_or(-1.0), 7.0_f64.sqrt(), tol);
    assert_close(fuma_to_sn3d_gain(0, 0).unwrap_or(-1.0), 2.0_f64.sqrt(), tol);
    assert_close(fuma_to_sn3d_gain(1, -1).unwrap_or(-1.0), 1.0, tol);
    assert_close(fuma_to_sn3d_gain(1, 0).unwrap_or(-1.0), 1.0, tol);
    assert_close(fuma_to_sn3d_gain(1, 1).unwrap_or(-1.0), 1.0, tol);
    assert_close(fuma_to_sn3d_gain(2, 0).unwrap_or(-1.0), 1.0, tol);
    assert_close(
        fuma_to_sn3d_gain(2, 1).unwrap_or(-1.0),
        3.0_f64.sqrt() / 2.0,
        tol,
    );
    assert_close(
        fuma_to_sn3d_gain(2, -2).unwrap_or(-1.0),
        3.0_f64.sqrt() / 2.0,
        tol,
    );
    assert_close(fuma_to_sn3d_gain(3, 0).unwrap_or(-1.0), 1.0, tol);
    assert_close(
        fuma_to_sn3d_gain(3, 1).unwrap_or(-1.0),
        (32.0_f64 / 45.0_f64).sqrt(),
        tol,
    );
    assert_close(
        fuma_to_sn3d_gain(3, -2).unwrap_or(-1.0),
        5.0_f64.sqrt() / 3.0,
        tol,
    );
    assert_close(
        fuma_to_sn3d_gain(3, 3).unwrap_or(-1.0),
        (5.0_f64 / 8.0_f64).sqrt(),
        tol,
    );
}

#[test]
fn round_trip_fuma_sn3d_n3d_conversion_plan() {
    let fuma = match AmbiFormatSpec::new(3, AmbiChannelOrder::FuMa, AmbiNormalization::FuMa) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let sn3d = match AmbiFormatSpec::new(3, AmbiChannelOrder::Acn, AmbiNormalization::Sn3d) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let n3d = match AmbiFormatSpec::new(3, AmbiChannelOrder::Acn, AmbiNormalization::N3d) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let p1 = match build_conversion_plan(fuma, sn3d) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let p2 = match build_conversion_plan(sn3d, n3d) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let p3 = match build_conversion_plan(n3d, fuma) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let input: [f64; 16] = [
        0.7, -0.4, 0.25, 0.8, 0.15, -0.3, 0.5, -0.2, 0.6, 0.1, -0.15, 0.35, -0.45, 0.2, -0.6, 0.9,
    ];
    let mut mid1 = [0.0_f64; 16];
    let mut mid2 = [0.0_f64; 16];
    let mut back = [0.0_f64; 16];
    assert!(convert_frame(&p1, &input, &mut mid1).is_ok());
    assert!(convert_frame(&p2, &mid1, &mut mid2).is_ok());
    assert!(convert_frame(&p3, &mid2, &mut back).is_ok());
    for i in 0..16 {
        assert_close(back[i], input[i], 1e-12);
    }
    let orders = list_orders_in_plan(&p1);
    assert_eq!(orders.len(), 4);
    assert_eq!(
        fnv1a_64_plan_fingerprint(&p1),
        fnv1a_64_plan_fingerprint(&p1)
    );
    assert_ne!(
        fnv1a_64_plan_fingerprint(&p1),
        fnv1a_64_plan_fingerprint(&p2)
    );
}

#[test]
fn order_mismatch_truncates_and_zero_pads() {
    let hoa1 = match AmbiFormatSpec::new(1, AmbiChannelOrder::Acn, AmbiNormalization::Sn3d) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let hoa2 = match AmbiFormatSpec::new(2, AmbiChannelOrder::Acn, AmbiNormalization::N3d) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let up = match build_conversion_plan(hoa1, hoa2) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let input = [1.0, 0.5, -0.5, 0.25];
    let mut output = [9.0_f64; 9];
    assert!(convert_frame(&up, &input, &mut output).is_ok());
    assert_close(output[0], 1.0, 1e-12);
    assert_close(output[1], 0.5 * 3.0_f64.sqrt(), 1e-12);
    for val in &output[4..9] {
        assert_close(*val, 0.0, 1e-12);
    }
}

#[test]
fn validation_and_error_messages_are_chinese() {
    let err_order = channel_count_for_order(8).err();
    assert!(err_order.is_some());
    if let Some(err) = err_order {
        assert!(err.message_zh().contains("阶数"));
    }
    let err_fuma = AmbiFormatSpec::new(4, AmbiChannelOrder::FuMa, AmbiNormalization::Sn3d).err();
    assert!(err_fuma.is_some());
    if let Some(err) = err_fuma {
        assert!(err.message_zh().contains("FuMa"));
    }
    let err_deg = order_degree_to_acn(1, 2).err();
    assert!(err_deg.is_some());
    if let Some(err) = err_deg {
        assert!(err.message_zh().contains("次数"));
    }
    let energy = compute_channel_energy_map(1, &[1.0, f64::NAN, 0.0, 0.0]).err();
    assert!(energy.is_some());
    if let Some(err) = energy {
        assert!(err.message_zh().contains("浮点"));
    }
}
