use super::{
    ChannelRole, ClippingProtection, DownmixConfig, DownmixMatrix, DownmixSpecError, LfePolicy,
    MonoFoldLaw, SpeakerLayout, SurroundFoldLevel,
};
use std::collections::{BTreeMap, BTreeSet};

const EPS: f64 = 1e-6;

fn approx_eq(a: f64, b: f64) -> bool {
    (a - b).abs() < EPS
}

#[test]
fn bs775_51_to_stereo_default_coefficients() {
    let cfg = DownmixConfig::itu_bs775_default(SpeakerLayout::Surround51, SpeakerLayout::Stereo);
    let mat = match DownmixMatrix::from_itu_bs775(&cfg) {
        Ok(m) => m,
        Err(err) => return assert!(false, "unexpected error: {err}"),
    };
    assert!(approx_eq(
        mat.weight(ChannelRole::Left, ChannelRole::Left),
        1.0
    ));
    assert!(approx_eq(
        mat.weight(ChannelRole::Right, ChannelRole::Right),
        1.0
    ));
    assert!(approx_eq(
        mat.weight(ChannelRole::Center, ChannelRole::Left),
        core::f64::consts::FRAC_1_SQRT_2
    ));
    assert!(approx_eq(
        mat.weight(ChannelRole::Center, ChannelRole::Right),
        core::f64::consts::FRAC_1_SQRT_2
    ));
    assert!(approx_eq(
        mat.weight(ChannelRole::LeftSurround, ChannelRole::Left),
        core::f64::consts::FRAC_1_SQRT_2
    ));
    assert!(approx_eq(
        mat.weight(ChannelRole::RightSurround, ChannelRole::Right),
        core::f64::consts::FRAC_1_SQRT_2
    ));
    assert!(approx_eq(
        mat.weight(ChannelRole::Lfe, ChannelRole::Left),
        0.0
    ));
    assert!(approx_eq(
        mat.weight(ChannelRole::Lfe, ChannelRole::Right),
        0.0
    ));
    let expected_sum = 1.0 + 2.0 * core::f64::consts::FRAC_1_SQRT_2;
    assert!(approx_eq(mat.row_sum(ChannelRole::Left), expected_sum));
    assert!(approx_eq(mat.row_sum(ChannelRole::Right), expected_sum));
    assert!(approx_eq(mat.row_power_sum(ChannelRole::Left), 2.0));
}

#[test]
fn bs775_51_to_stereo_with_lfe_and_minus_6db_surround() {
    let mut cfg =
        DownmixConfig::itu_bs775_default(SpeakerLayout::Surround51, SpeakerLayout::Stereo);
    cfg.surround_level = SurroundFoldLevel::Minus6Db;
    cfg.lfe_policy = LfePolicy::IncludeAtMinus6Db;
    let mat = match DownmixMatrix::from_itu_bs775(&cfg) {
        Ok(m) => m,
        Err(err) => return assert!(false, "unexpected error: {err}"),
    };
    assert!(approx_eq(
        mat.weight(ChannelRole::LeftSurround, ChannelRole::Left),
        0.5
    ));
    let expected_lfe = 0.5 * core::f64::consts::FRAC_1_SQRT_2;
    assert!(approx_eq(
        mat.weight(ChannelRole::Lfe, ChannelRole::Left),
        expected_lfe
    ));
    assert!(approx_eq(
        mat.weight(ChannelRole::Lfe, ChannelRole::Right),
        expected_lfe
    ));
    assert!(mat.active_source_roles().contains(&ChannelRole::Lfe));
}

#[test]
fn bs775_71_to_stereo_includes_rear_channels() {
    let cfg = DownmixConfig::itu_bs775_default(SpeakerLayout::Surround71, SpeakerLayout::Stereo);
    let mat = match DownmixMatrix::from_itu_bs775(&cfg) {
        Ok(m) => m,
        Err(err) => return assert!(false, "unexpected error: {err}"),
    };
    assert!(approx_eq(
        mat.weight(ChannelRole::LeftRear, ChannelRole::Left),
        core::f64::consts::FRAC_1_SQRT_2
    ));
    assert!(approx_eq(
        mat.weight(ChannelRole::RightRear, ChannelRole::Right),
        core::f64::consts::FRAC_1_SQRT_2
    ));
    assert!(approx_eq(
        mat.weight(ChannelRole::LeftRear, ChannelRole::Right),
        0.0
    ));
    assert!(approx_eq(
        mat.weight(ChannelRole::RightRear, ChannelRole::Left),
        0.0
    ));
    let expected_active: BTreeSet<ChannelRole> = [
        ChannelRole::Left,
        ChannelRole::Right,
        ChannelRole::Center,
        ChannelRole::LeftSurround,
        ChannelRole::RightSurround,
        ChannelRole::LeftRear,
        ChannelRole::RightRear,
    ]
    .into_iter()
    .collect();
    assert_eq!(mat.active_source_roles(), expected_active);
    let expected_targets: BTreeSet<ChannelRole> = [ChannelRole::Left, ChannelRole::Right]
        .into_iter()
        .collect();
    assert_eq!(mat.active_target_roles(), expected_targets);
}

#[test]
fn mono_fold_laws_for_stereo_and_surround() {
    let mut stereo_cfg =
        DownmixConfig::itu_bs775_default(SpeakerLayout::Stereo, SpeakerLayout::Mono);
    stereo_cfg.mono_law = MonoFoldLaw::AmplitudeSum;
    let stereo_mat = match DownmixMatrix::from_itu_bs775(&stereo_cfg) {
        Ok(m) => m,
        Err(err) => return assert!(false, "unexpected error: {err}"),
    };
    assert!(approx_eq(stereo_mat.row_sum(ChannelRole::Center), 1.0));

    let mut cfg_71 =
        DownmixConfig::itu_bs775_default(SpeakerLayout::Surround71, SpeakerLayout::Mono);
    cfg_71.mono_law = MonoFoldLaw::PowerPreserving;
    let mat_71 = match DownmixMatrix::from_itu_bs775(&cfg_71) {
        Ok(m) => m,
        Err(err) => return assert!(false, "unexpected error: {err}"),
    };
    assert!(approx_eq(
        mat_71.weight(ChannelRole::Left, ChannelRole::Center),
        core::f64::consts::FRAC_1_SQRT_2
    ));
    assert!(approx_eq(
        mat_71.weight(ChannelRole::LeftRear, ChannelRole::Center),
        0.5
    ));
    assert!(mat_71.worst_case_headroom_db() < 0.0);
}

#[test]
fn normalized_matrix_clamps_worst_case_row_sum() {
    let cfg = DownmixConfig::itu_bs775_default(SpeakerLayout::Surround71, SpeakerLayout::Stereo);
    let mat = match DownmixMatrix::from_itu_bs775(&cfg) {
        Ok(m) => m,
        Err(err) => return assert!(false, "unexpected error: {err}"),
    };
    assert!(mat.worst_case_peak_gain() > 1.0);
    let norm = mat.normalized();
    assert!(approx_eq(norm.worst_case_peak_gain(), 1.0));
    assert!(approx_eq(norm.worst_case_headroom_db(), 0.0));
}

#[test]
fn clipping_protection_modes_behave_as_specified() {
    let coherent = vec![1.0, 1.0, 1.0, 0.0, 1.0, 1.0];

    let mut cfg_none =
        DownmixConfig::itu_bs775_default(SpeakerLayout::Surround51, SpeakerLayout::Stereo);
    cfg_none.clipping_protection = ClippingProtection::None;
    let mat = match DownmixMatrix::from_itu_bs775(&cfg_none) {
        Ok(m) => m,
        Err(err) => return assert!(false, "unexpected error: {err}"),
    };
    let rep_none = match mat.apply_frames(core::slice::from_ref(&coherent), &cfg_none) {
        Ok(r) => r,
        Err(err) => return assert!(false, "unexpected error: {err}"),
    };
    assert_eq!(rep_none.clipped_sample_count, 2);
    assert!(rep_none.peak_after_protection > 2.0);

    let mut cfg_norm = cfg_none.clone();
    cfg_norm.clipping_protection = ClippingProtection::HeadroomNormalize;
    cfg_norm.ceiling_db = -1.0;
    let rep_norm = match mat.apply_frames(core::slice::from_ref(&coherent), &cfg_norm) {
        Ok(r) => r,
        Err(err) => return assert!(false, "unexpected error: {err}"),
    };
    assert!(rep_norm.peak_after_protection <= cfg_norm.ceiling_linear() + EPS);
    assert_eq!(rep_norm.protected_sample_count, 2);

    let mut cfg_limit = cfg_none.clone();
    cfg_limit.clipping_protection = ClippingProtection::PeakLimit;
    cfg_limit.ceiling_db = -3.0;
    let rep_limit = match mat.apply_frames(core::slice::from_ref(&coherent), &cfg_limit) {
        Ok(r) => r,
        Err(err) => return assert!(false, "unexpected error: {err}"),
    };
    assert!(approx_eq(
        rep_limit.peak_after_protection,
        cfg_limit.ceiling_linear()
    ));

    let mut cfg_soft = cfg_none;
    cfg_soft.clipping_protection = ClippingProtection::SoftKneeLimit;
    cfg_soft.ceiling_db = -1.0;
    let rep_soft = match mat.apply_frames(&[coherent], &cfg_soft) {
        Ok(r) => r,
        Err(err) => return assert!(false, "unexpected error: {err}"),
    };
    assert!(rep_soft.peak_after_protection < cfg_soft.ceiling_linear());
    assert!(rep_soft.peak_after_protection > cfg_soft.ceiling_linear() * 0.8);
}

#[test]
fn validation_and_error_messages_are_chinese() {
    let bad_dir =
        DownmixConfig::itu_bs775_default(SpeakerLayout::Stereo, SpeakerLayout::Surround51);
    assert_eq!(
        DownmixMatrix::from_itu_bs775(&bad_dir),
        Err(DownmixSpecError::UnsupportedDirection {
            source: SpeakerLayout::Stereo,
            target: SpeakerLayout::Surround51,
        })
    );
    if let Err(err) = DownmixMatrix::from_itu_bs775(&bad_dir) {
        assert!(err.to_string().contains("不支持"));
    }

    let mut bad_lfe =
        DownmixConfig::itu_bs775_default(SpeakerLayout::Surround51, SpeakerLayout::Stereo);
    bad_lfe.lfe_policy = LfePolicy::CustomGain(1.5);
    assert!(matches!(
        DownmixMatrix::from_itu_bs775(&bad_lfe),
        Err(DownmixSpecError::InvalidCustomLfeGain { .. })
    ));

    let mut bad_ceiling =
        DownmixConfig::itu_bs775_default(SpeakerLayout::Surround51, SpeakerLayout::Stereo);
    bad_ceiling.ceiling_db = 2.0;
    assert!(matches!(
        DownmixMatrix::from_itu_bs775(&bad_ceiling),
        Err(DownmixSpecError::InvalidCeilingDb { .. })
    ));

    let mut bad_weights = BTreeMap::new();
    bad_weights.insert((ChannelRole::Left, ChannelRole::Left), -0.2);
    assert!(matches!(
        DownmixMatrix::from_custom(SpeakerLayout::Stereo, SpeakerLayout::Stereo, bad_weights),
        Err(DownmixSpecError::NegativeCoefficient { .. })
    ));

    let ok_cfg = DownmixConfig::itu_bs775_default(SpeakerLayout::Stereo, SpeakerLayout::Mono);
    let ok_mat = match DownmixMatrix::from_itu_bs775(&ok_cfg) {
        Ok(m) => m,
        Err(err) => return assert!(false, "unexpected error: {err}"),
    };
    assert!(matches!(
        ok_mat.apply_frame(&[0.5], &ok_cfg),
        Err(DownmixSpecError::InvalidChannelCount {
            expected: 2,
            actual: 1
        })
    ));
    assert!(matches!(
        ok_mat.apply_frame(&[f64::NAN, 0.0], &ok_cfg),
        Err(DownmixSpecError::NonFiniteSample { .. })
    ));
    assert!(matches!(
        ok_mat.apply_frames(&[], &ok_cfg),
        Err(DownmixSpecError::EmptyFrameBuffer)
    ));
}
