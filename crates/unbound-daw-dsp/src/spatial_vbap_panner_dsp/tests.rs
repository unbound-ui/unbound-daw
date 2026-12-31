use super::{
    SanitizeStats, SpeakerPreset, VbapError, VbapMode, VbapPanner, Vec3, cos_f32, exp_f32,
    sanitize_f32, sin_f32, sqrt_f32,
};

fn approx_eq(a: f32, b: f32, tol: f32) -> bool {
    let diff = a - b;
    let abs_diff = if diff < 0.0 { -diff } else { diff };
    abs_diff <= tol
}

fn power_sum(gains: &[f32]) -> f32 {
    let mut sum = 0.0_f32;
    let mut i = 0;
    while i < gains.len() {
        sum += gains[i] * gains[i];
        i += 1;
    }
    sum
}

#[test]
fn stereo_preset_center_and_hard_pan() -> Result<(), VbapError> {
    let mut panner = VbapPanner::from_preset(SpeakerPreset::Stereo, 48_000.0, 0.0)?;
    assert_eq!(panner.mode(), VbapMode::Mode2D);
    assert_eq!(panner.channel_count(), 2);
    assert_eq!(panner.speaker_count(), 2);

    let mut gains = [0.0_f32; 2];
    panner.set_direction_angles_deg(0.0, 0.0)?;
    panner.target_gains_by_channel(&mut gains)?;
    assert!(approx_eq(gains[0], gains[1], 1.0e-4));
    assert!(approx_eq(power_sum(&gains), 1.0, 1.0e-4));

    panner.set_direction_angles_deg(-30.0, 0.0)?;
    panner.target_gains_by_channel(&mut gains)?;
    assert!(approx_eq(gains[0], 1.0, 1.0e-4));
    assert!(approx_eq(gains[1], 0.0, 1.0e-4));

    panner.set_direction_angles_deg(30.0, 0.0)?;
    panner.target_gains_by_channel(&mut gains)?;
    assert!(approx_eq(gains[0], 0.0, 1.0e-4));
    assert!(approx_eq(gains[1], 1.0, 1.0e-4));
    Ok(())
}

#[test]
fn surround_51_and_71_presets_equal_power_sweep() -> Result<(), VbapError> {
    let mut p51 = VbapPanner::from_preset(SpeakerPreset::Surround51, 48_000.0, 0.0)?;
    assert_eq!(p51.channel_count(), 6);
    assert_eq!(p51.lfe_channel(), Some(3));
    let mut g51 = [0.0_f32; 6];
    let mut deg = -180;
    while deg <= 180 {
        p51.set_direction_angles_deg(deg as f32, 0.0)?;
        p51.target_gains_by_channel(&mut g51)?;
        assert!(approx_eq(power_sum(&g51), 1.0, 1.0e-4));
        assert!(approx_eq(g51[3], 0.0, 1.0e-6));
        deg += 15;
    }

    let mut p71 = VbapPanner::from_preset(SpeakerPreset::Surround71, 48_000.0, 0.0)?;
    assert_eq!(p71.channel_count(), 8);
    assert_eq!(p71.lfe_channel(), Some(3));
    let mut g71 = [0.0_f32; 8];
    let mut deg7 = -180;
    while deg7 <= 180 {
        p71.set_direction_angles_deg(deg7 as f32, 0.0)?;
        p71.target_gains_by_channel(&mut g71)?;
        assert!(approx_eq(power_sum(&g71), 1.0, 1.0e-4));
        assert!(approx_eq(g71[3], 0.0, 1.0e-6));
        deg7 += 15;
    }
    Ok(())
}

#[test]
fn surround_51_lfe_send_passthrough() -> Result<(), VbapError> {
    let mut panner = VbapPanner::from_preset(SpeakerPreset::Surround51, 48_000.0, 0.0)?;
    panner.set_lfe_send(0.25);
    let mut out = [0.0_f32; 6];
    panner.process_sample(0.8, &mut out)?;
    assert!(approx_eq(out[3], 0.2, 1.0e-5));
    Ok(())
}

#[test]
fn vbap_3d_tetrahedron_and_triangle_inverse() -> Result<(), VbapError> {
    let speakers = [
        Vec3::from_angles_deg(-45.0, 0.0),
        Vec3::from_angles_deg(45.0, 0.0),
        Vec3::from_angles_deg(0.0, 45.0),
        Vec3::from_angles_deg(180.0, 0.0),
    ];
    let triangles = [[0, 1, 2], [1, 3, 2], [3, 0, 2]];
    let mut panner = VbapPanner::from_speakers_3d(&speakers, &triangles, 48_000.0, 0.0)?;
    assert_eq!(panner.mode(), VbapMode::Mode3D);

    let mut gains = [0.0_f32; 4];
    panner.set_direction_angles_deg(0.0, 15.0)?;
    panner.target_gains_by_channel(&mut gains)?;
    assert!(gains[0] > 0.0 && gains[1] > 0.0 && gains[2] > 0.0);
    assert!(approx_eq(gains[3], 0.0, 1.0e-5));
    assert!(approx_eq(power_sum(&gains), 1.0, 1.0e-4));

    panner.set_direction(speakers[2])?;
    panner.target_gains_by_channel(&mut gains)?;
    assert!(approx_eq(gains[2], 1.0, 1.0e-4));
    Ok(())
}

#[test]
fn spread_diffuses_energy_and_keeps_equal_power() -> Result<(), VbapError> {
    let mut panner = VbapPanner::from_preset(SpeakerPreset::Surround51, 48_000.0, 0.0)?;
    let mut narrow = [0.0_f32; 6];
    let mut wide = [0.0_f32; 6];

    panner.set_spread(0.0)?;
    panner.set_direction_angles_deg(0.0, 0.0)?;
    panner.target_gains_by_channel(&mut narrow)?;

    panner.set_spread(0.8)?;
    panner.set_direction_angles_deg(0.0, 0.0)?;
    panner.target_gains_by_channel(&mut wide)?;

    assert!(approx_eq(power_sum(&wide), 1.0, 1.0e-4));
    assert!(wide[2] < narrow[2]);
    assert!(wide[0] > narrow[0]);
    assert!(wide[1] > narrow[1]);
    Ok(())
}

#[test]
fn exponential_smoothing_converges_without_step_jump() -> Result<(), VbapError> {
    let mut panner = VbapPanner::from_preset(SpeakerPreset::Stereo, 48_000.0, 10.0)?;
    panner.set_direction_angles_deg(-30.0, 0.0)?;
    panner.snap_gains();

    panner.set_direction_angles_deg(30.0, 0.0)?;
    let mut out = [0.0_f32; 2];
    panner.process_sample(1.0, &mut out)?;
    assert!(out[0] > 0.99);
    assert!(out[1] > 0.0 && out[1] < 0.01);

    let mut i = 0;
    while i < 4000 {
        panner.process_sample(1.0, &mut out)?;
        i += 1;
    }
    assert!(out[0] < 0.01);
    assert!(out[1] > 0.99);
    Ok(())
}

#[test]
fn sanitize_counters_track_nan_inf_and_subnormal() -> Result<(), VbapError> {
    let mut stats = SanitizeStats::default();
    assert_eq!(sanitize_f32(f32::NAN, &mut stats), 0.0);
    assert_eq!(sanitize_f32(f32::INFINITY, &mut stats), 0.0);
    assert_eq!(sanitize_f32(f32::NEG_INFINITY, &mut stats), 0.0);
    assert_eq!(sanitize_f32(1.0e-40_f32, &mut stats), 0.0);
    assert_eq!(stats.nan_replaced, 1);
    assert_eq!(stats.inf_replaced, 2);
    assert_eq!(stats.subnormal_flushed, 1);
    assert_eq!(stats.total_events(), 4);

    let mut panner = VbapPanner::from_preset(SpeakerPreset::Stereo, 48_000.0, 0.0)?;
    let mut out = [0.0_f32; 2];
    panner.process_sample(f32::NAN, &mut out)?;
    panner.process_sample(f32::INFINITY, &mut out)?;
    panner.process_sample(1.0e-42_f32, &mut out)?;
    let p_stats = panner.stats();
    assert_eq!(p_stats.nan_replaced, 1);
    assert_eq!(p_stats.inf_replaced, 1);
    assert_eq!(p_stats.subnormal_flushed, 1);
    assert!(out[0].is_finite() && out[1].is_finite());
    panner.reset_stats();
    assert_eq!(panner.stats().total_events(), 0);
    Ok(())
}

#[test]
fn error_messages_are_chinese_static_and_validated() {
    let errs = [
        VbapError::InvalidSampleRate,
        VbapError::InvalidSmoothingTime,
        VbapError::InvalidSpeakerCount,
        VbapError::InvalidSpeakerVector,
        VbapError::InvalidTriangleIndex,
        VbapError::InvalidTriangleCount,
        VbapError::DegenerateBasis,
        VbapError::InvalidDirection,
        VbapError::InvalidSpread,
        VbapError::OutputBufferTooSmall,
    ];
    let mut i = 0;
    while i < errs.len() {
        let msg = errs[i].message();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
        i += 1;
    }

    assert_eq!(
        VbapPanner::from_preset(SpeakerPreset::Stereo, 0.0, 0.0).err(),
        Some(VbapError::InvalidSampleRate)
    );
    assert_eq!(
        VbapPanner::from_speakers_2d(&[0.0, 180.0], 48_000.0, 0.0).err(),
        Some(VbapError::DegenerateBasis)
    );
}

#[test]
fn process_block_writes_all_channels() -> Result<(), VbapError> {
    let mut panner = VbapPanner::from_preset(SpeakerPreset::Stereo, 48_000.0, 0.0)?;
    panner.set_direction_angles_deg(0.0, 0.0)?;
    panner.snap_gains();
    let input = [1.0_f32, 0.5, -0.5, 0.0];
    let mut left = [0.0_f32; 4];
    let mut right = [0.0_f32; 4];
    let mut outputs: [&mut [f32]; 2] = [&mut left, &mut right];
    panner.process_block(&input, &mut outputs)?;
    let mut i = 0;
    while i < 4 {
        assert!(approx_eq(left[i], right[i], 1.0e-5));
        i += 1;
    }
    Ok(())
}

#[test]
fn core_math_helpers_accuracy() {
    assert!(approx_eq(sin_f32(0.0), 0.0, 1.0e-5));
    assert!(approx_eq(cos_f32(0.0), 1.0, 1.0e-5));
    assert!(approx_eq(sqrt_f32(4.0), 2.0, 1.0e-5));
    assert!(approx_eq(exp_f32(0.0), 1.0, 1.0e-5));
    assert!(approx_eq(exp_f32(-1.0), 0.367_879_45, 1.0e-5));
    assert!(approx_eq(exp_f32(1.0), 2.718_281_7, 1.0e-5));
}
