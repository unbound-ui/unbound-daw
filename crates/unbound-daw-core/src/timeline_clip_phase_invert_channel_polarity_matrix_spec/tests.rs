use super::*;

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn unity_stereo_compiles_to_identity() {
    let spec = ChannelPolaritySpec::unity_stereo(1);
    assert!(spec.is_identity_intent());
    let m = compile_matrix(&spec).ok();
    assert!(matches!(m, Some(mat) if mat.is_identity(1e-12)));
}

#[test]
fn polarity_state_toggle_and_multiplier() {
    assert_eq!(PolarityState::Normal.multiplier(), 1.0);
    assert_eq!(PolarityState::Inverted.multiplier(), -1.0);
    assert_eq!(PolarityState::Normal.toggle(), PolarityState::Inverted);
    assert_eq!(PolarityState::Inverted.toggle(), PolarityState::Normal);
    assert!(PolarityState::Inverted.is_inverted());
    assert!(!PolarityState::Normal.is_inverted());
}

#[test]
fn stereo_both_inverted_cancels_original() {
    let mut spec = ChannelPolaritySpec::unity_stereo(2);
    spec.left_polarity = PolarityState::Inverted;
    spec.right_polarity = PolarityState::Inverted;
    let left = [0.25, -0.5, 0.75, -0.125];
    let right = [-0.2, 0.4, -0.6, 0.8];
    let processed = process_stereo_buffer(&spec, &left, &right);
    assert!(processed.is_ok());
    if let Ok((ol, or)) = processed {
        let rep_l = verify_phase_cancellation(&left, &ol, 1e-12);
        let rep_r = verify_phase_cancellation(&right, &or, 1e-12);
        assert!(matches!(rep_l, Ok(r) if r.fully_cancelled && r.max_abs_residual <= 1e-12));
        assert!(matches!(rep_r, Ok(r) if r.fully_cancelled && r.max_abs_residual <= 1e-12));
    }
}

#[test]
fn stereo_lr_swap_with_asymmetric_polarity() {
    let mut spec = ChannelPolaritySpec::unity_stereo(3);
    spec.left_polarity = PolarityState::Inverted;
    spec.right_polarity = PolarityState::Normal;
    spec.swap_mode = ChannelSwapMode::SwapLeftRight;
    let out = process_stereo_frame(&spec, 0.4, -0.7);
    assert!(matches!(
        out,
        Ok((l, r)) if close(l, 0.7, 1e-12) && close(r, 0.4, 1e-12)
    ));
}

#[test]
fn mono_sum_mid_half_and_side_half() {
    let mut mid_spec = ChannelPolaritySpec::unity_stereo(4);
    mid_spec.mono_sum = MonoSumMode::MidHalf;
    let mid_out = process_stereo_frame(&mid_spec, 0.8, 0.2);
    assert!(matches!(
        mid_out,
        Ok((l, r)) if close(l, 0.5, 1e-12) && close(r, 0.5, 1e-12)
    ));

    let mut side_spec = ChannelPolaritySpec::unity_stereo(5);
    side_spec.mono_sum = MonoSumMode::SideHalf;
    let side_out = process_stereo_frame(&side_spec, 0.8, 0.2);
    assert!(matches!(
        side_out,
        Ok((l, r)) if close(l, 0.3, 1e-12) && close(r, 0.3, 1e-12)
    ));
}

#[test]
fn mono_sum_equal_power_matches_inv_sqrt_2() {
    let mut spec = ChannelPolaritySpec::unity_stereo(6);
    spec.mono_sum = MonoSumMode::EqualPower;
    let out = process_stereo_frame(&spec, 1.0, 0.0);
    let expected = core::f64::consts::FRAC_1_SQRT_2;
    assert!(matches!(
        out,
        Ok((l, r)) if close(l, expected, 1e-12) && close(r, expected, 1e-12)
    ));
}

#[test]
fn mono_clip_dual_and_single_output() {
    let mut spec = ChannelPolaritySpec::unity_mono(7);
    spec.left_polarity = PolarityState::Inverted;
    let dual = process_mono_frame(&spec, 0.6);
    assert!(matches!(
        dual,
        Ok((l, r)) if close(l, -0.6, 1e-12) && close(r, -0.6, 1e-12)
    ));

    spec.output_mono_dual = false;
    let single = process_mono_frame(&spec, 0.6);
    assert!(matches!(
        single,
        Ok((l, r)) if close(l, -0.6, 1e-12) && close(r, 0.0, 1e-12)
    ));
}

#[test]
fn mid_side_decode_matrix() {
    let mut spec = ChannelPolaritySpec::unity_stereo(8);
    spec.layout = ClipChannelLayout::MidSide;
    let out = process_stereo_frame(&spec, 0.5, 0.2);
    assert!(matches!(
        out,
        Ok((l, r)) if close(l, 0.7, 1e-12) && close(r, 0.3, 1e-12)
    ));
}

#[test]
fn validation_rejects_illegal_configs_with_chinese_errors() {
    let zero_id = ChannelPolaritySpec::unity_stereo(0);
    assert!(matches!(
        validate_spec(&zero_id),
        Err(PhaseMatrixError::EmptyClipId)
    ));
    let msg = PhaseMatrixError::EmptyClipId.to_string();
    assert!(msg.contains("片段标识"));

    let mut mono_swap = ChannelPolaritySpec::unity_mono(10);
    mono_swap.swap_mode = ChannelSwapMode::SwapLeftRight;
    assert!(matches!(
        validate_spec(&mono_swap),
        Err(PhaseMatrixError::MonoSwapNotAllowed)
    ));

    let mut mono_sum = ChannelPolaritySpec::unity_mono(11);
    mono_sum.mono_sum = MonoSumMode::MidHalf;
    assert!(matches!(
        validate_spec(&mono_sum),
        Err(PhaseMatrixError::MonoSumOnMonoClip)
    ));

    let mut bad_trim = ChannelPolaritySpec::unity_stereo(12);
    bad_trim.trim_db = 30.0;
    assert!(matches!(
        validate_spec(&bad_trim),
        Err(PhaseMatrixError::TrimDbOutOfRange { .. })
    ));

    let mut nan_trim = ChannelPolaritySpec::unity_stereo(13);
    nan_trim.trim_db = f64::NAN;
    assert!(matches!(
        validate_spec(&nan_trim),
        Err(PhaseMatrixError::InvalidTrimDb(_))
    ));
}

#[test]
fn ledger_crud_and_index_sets() {
    let mut ledger = ClipPolarityLedger::new();
    assert!(ledger.is_empty());

    let s1 = ChannelPolaritySpec::unity_stereo(101);
    let mut s2 = ChannelPolaritySpec::unity_stereo(102);
    s2.left_polarity = PolarityState::Inverted;
    let mut s3 = ChannelPolaritySpec::unity_stereo(103);
    s3.swap_mode = ChannelSwapMode::SwapLeftRight;
    s3.mono_sum = MonoSumMode::LeftOnly;

    assert!(ledger.register(s1).is_ok());
    assert!(ledger.register(s2.clone()).is_ok());
    assert!(ledger.register(s3).is_ok());
    assert_eq!(ledger.len(), 3);
    assert!(matches!(
        ledger.register(s2),
        Err(PhaseMatrixError::DuplicateClipId(102))
    ));

    assert_eq!(ledger.inverted_clip_ids(), BTreeSet::from([102]));
    assert_eq!(ledger.swapped_clip_ids(), BTreeSet::from([103]));
    assert_eq!(ledger.mono_summed_clip_ids(), BTreeSet::from([103]));
    assert!(matches!(ledger.non_identity_count(1e-12), Ok(2)));

    let removed = ledger.remove(102);
    assert!(removed.is_ok());
    assert!(matches!(
        ledger.remove(102),
        Err(PhaseMatrixError::ClipNotFound(102))
    ));
}

#[test]
fn phase_correlation_detects_in_phase_and_inverted() {
    let left = [0.2, 0.5, -0.3, -0.8, 0.4];
    let right_same = left;
    let right_inv = [-0.2, -0.5, 0.3, 0.8, -0.4];

    let rep_in = analyze_phase_correlation(&left, &right_same, 0.0);
    assert!(matches!(
        rep_in,
        Ok(r) if close(r.correlation, 1.0, 1e-12) && r.is_mono_compatible && !r.is_phase_inverted_pair
    ));

    let rep_out = analyze_phase_correlation(&left, &right_inv, 0.0);
    assert!(matches!(
        rep_out,
        Ok(r) if close(r.correlation, -1.0, 1e-12) && !r.is_mono_compatible && r.is_phase_inverted_pair
    ));
}

#[test]
fn compose_chain_double_invert_and_double_swap_is_identity() {
    let mut s1 = ChannelPolaritySpec::unity_stereo(201);
    s1.left_polarity = PolarityState::Inverted;
    s1.right_polarity = PolarityState::Inverted;
    s1.swap_mode = ChannelSwapMode::SwapLeftRight;

    let mut s2 = ChannelPolaritySpec::unity_stereo(202);
    s2.left_polarity = PolarityState::Inverted;
    s2.right_polarity = PolarityState::Inverted;
    s2.swap_mode = ChannelSwapMode::SwapLeftRight;

    let chain = compose_clip_chain(&[s1, s2]);
    assert!(matches!(chain, Ok(mat) if mat.is_identity(1e-12)));
    assert!(matches!(chain, Ok(mat) if mat.is_orthogonal(1e-12)));
}

#[test]
fn recommend_mono_sum_thresholds() {
    assert_eq!(recommend_mono_sum_mode(-0.8), MonoSumMode::LeftOnly);
    assert_eq!(recommend_mono_sum_mode(0.0), MonoSumMode::EqualPower);
    assert_eq!(recommend_mono_sum_mode(0.7), MonoSumMode::MidHalf);
    assert_eq!(recommend_mono_sum_mode(f64::NAN), MonoSumMode::Disabled);
}

#[test]
fn db_to_linear_and_trim_matrix_scaling() {
    let g0 = db_to_linear(0.0);
    let g_neg6 = db_to_linear(-6.020599913279624);
    assert!(matches!(g0, Ok(v) if close(v, 1.0, 1e-12)));
    assert!(matches!(g_neg6, Ok(v) if close(v, 0.5, 1e-9)));

    let mut spec = ChannelPolaritySpec::unity_stereo(301);
    spec.trim_db = 6.020599913279624;
    let mat = compile_matrix(&spec);
    assert!(matches!(mat, Ok(m) if close(m.ll, 2.0, 1e-9) && close(m.rr, 2.0, 1e-9)));
}

#[test]
fn buffer_errors_on_empty_mismatch_and_non_finite() {
    let spec = ChannelPolaritySpec::unity_stereo(401);
    assert!(matches!(
        process_stereo_buffer(&spec, &[], &[]),
        Err(PhaseMatrixError::EmptyFrameBuffer)
    ));
    assert!(matches!(
        process_stereo_buffer(&spec, &[0.1], &[0.1, 0.2]),
        Err(PhaseMatrixError::ChannelLengthMismatch {
            left_len: 1,
            right_len: 2
        })
    ));
    assert!(matches!(
        process_stereo_buffer(&spec, &[f64::INFINITY], &[0.0]),
        Err(PhaseMatrixError::NonFiniteSample)
    ));
}
