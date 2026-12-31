use super::{BinauralCrossfeedProcessor, CrossfeedConfig, CrossfeedError, CrossfeedPreset};

fn assert_approx_eq(a: f32, b: f32, eps: f32) {
    let diff = if a > b { a - b } else { b - a };
    assert!(diff <= eps, "期望 {a} 接近 {b}，差值 {diff} 超过容差 {eps}");
}

#[test]
fn preset_configs_are_valid() {
    let presets = [
        CrossfeedPreset::ChuMoy,
        CrossfeedPreset::JanMeier,
        CrossfeedPreset::StudioReference,
        CrossfeedPreset::WideStage,
    ];
    let mut i = 0;
    while i < presets.len() {
        let cfg = CrossfeedConfig::from_preset(presets[i], 48_000.0).unwrap();
        assert!(cfg.validate().is_ok());
        i += 1;
    }
}

#[test]
fn validation_rejects_out_of_range_and_uses_chinese_errors() {
    let mut cfg = CrossfeedConfig::from_preset(CrossfeedPreset::ChuMoy, 48_000.0).unwrap();
    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(cfg.validate(), Err(CrossfeedError::InvalidSampleRate));
    assert!(
        CrossfeedError::InvalidSampleRate
            .as_str()
            .contains("采样率")
    );

    cfg = CrossfeedConfig::from_preset(CrossfeedPreset::ChuMoy, 48_000.0).unwrap();
    cfg.crossfeed_level = 1.5;
    assert_eq!(cfg.validate(), Err(CrossfeedError::InvalidCrossfeedLevel));
    assert!(
        CrossfeedError::InvalidCrossfeedLevel
            .as_str()
            .contains("串扰")
    );

    cfg = CrossfeedConfig::from_preset(CrossfeedPreset::ChuMoy, 48_000.0).unwrap();
    cfg.cutoff_hz = 25_000.0;
    assert_eq!(cfg.validate(), Err(CrossfeedError::InvalidCutoffFrequency));

    cfg = CrossfeedConfig::from_preset(CrossfeedPreset::ChuMoy, 48_000.0).unwrap();
    cfg.itd_us = 1_500.0;
    assert_eq!(cfg.validate(), Err(CrossfeedError::InvalidItd));

    cfg = CrossfeedConfig::from_preset(CrossfeedPreset::ChuMoy, 48_000.0).unwrap();
    cfg.speaker_angle_deg = 120.0;
    assert_eq!(cfg.validate(), Err(CrossfeedError::InvalidSpeakerAngle));

    cfg = CrossfeedConfig::from_preset(CrossfeedPreset::ChuMoy, 48_000.0).unwrap();
    cfg.high_shelf_boost_db = 9.0;
    assert_eq!(cfg.validate(), Err(CrossfeedError::InvalidShelfBoost));

    cfg = CrossfeedConfig::from_preset(CrossfeedPreset::ChuMoy, 48_000.0).unwrap();
    cfg.output_gain = -0.1;
    assert_eq!(cfg.validate(), Err(CrossfeedError::InvalidOutputGain));

    cfg = CrossfeedConfig::from_preset(CrossfeedPreset::ChuMoy, 48_000.0).unwrap();
    cfg.wet_mix = 2.0;
    assert_eq!(cfg.validate(), Err(CrossfeedError::InvalidWetMix));
}

#[test]
fn woodworth_itd_matches_expected_range() {
    let zero = CrossfeedConfig::woodworth_itd_us(
        0.0,
        CrossfeedConfig::default_head_radius_m(),
        CrossfeedConfig::default_speed_of_sound_mps(),
    )
    .unwrap();
    assert_approx_eq(zero, 0.0, 0.01);

    let deg30 = CrossfeedConfig::woodworth_itd_us(
        30.0,
        CrossfeedConfig::default_head_radius_m(),
        CrossfeedConfig::default_speed_of_sound_mps(),
    )
    .unwrap();
    assert!(deg30 > 240.0 && deg30 < 280.0);

    let deg90 = CrossfeedConfig::woodworth_itd_us(
        90.0,
        CrossfeedConfig::default_head_radius_m(),
        CrossfeedConfig::default_speed_of_sound_mps(),
    )
    .unwrap();
    assert!(deg90 > 630.0 && deg90 < 680.0);

    let bad = CrossfeedConfig::woodworth_itd_us(30.0, 0.0, 343.0);
    assert_eq!(bad, Err(CrossfeedError::InvalidHeadGeometry));
}

#[test]
fn bypass_passes_input_unchanged() {
    let mut cfg = CrossfeedConfig::from_preset(CrossfeedPreset::JanMeier, 48_000.0).unwrap();
    cfg.bypass = true;
    let mut proc = BinauralCrossfeedProcessor::new(cfg).unwrap();
    let (ol, or) = proc.process_sample(0.25, -0.75);
    assert_approx_eq(ol, 0.25, 1.0e-6);
    assert_approx_eq(or, -0.75, 1.0e-6);
}

#[test]
fn mono_dc_preserves_unity_gain_without_shelf() {
    let cfg = CrossfeedConfig {
        sample_rate_hz: 48_000.0,
        crossfeed_level: 0.6,
        cutoff_hz: 700.0,
        itd_us: 260.0,
        speaker_angle_deg: 30.0,
        high_shelf_boost_db: 0.0,
        output_gain: 1.0,
        wet_mix: 1.0,
        bypass: false,
    };
    let mut proc = BinauralCrossfeedProcessor::new(cfg).unwrap();
    let mut ol = 0.0;
    let mut or = 0.0;
    let mut i = 0;
    while i < 4_000 {
        let pair = proc.process_sample(0.5, 0.5);
        ol = pair.0;
        or = pair.1;
        i += 1;
    }
    assert_approx_eq(ol, 0.5, 0.005);
    assert_approx_eq(or, 0.5, 0.005);
}

#[test]
fn impulse_produces_delayed_contralateral_crossfeed() {
    let cfg = CrossfeedConfig {
        sample_rate_hz: 48_000.0,
        crossfeed_level: 0.8,
        cutoff_hz: 1_200.0,
        itd_us: 250.0,
        speaker_angle_deg: 30.0,
        high_shelf_boost_db: 0.0,
        output_gain: 1.0,
        wet_mix: 1.0,
        bypass: false,
    };
    let mut proc = BinauralCrossfeedProcessor::new(cfg).unwrap();
    let mut right_peak = 0.0_f32;
    let mut right_peak_idx = 0_usize;
    let mut left_first = 0.0_f32;
    let mut i = 0;
    while i < 200 {
        let inp = if i == 0 { 1.0 } else { 0.0 };
        let (ol, or) = proc.process_sample(inp, 0.0);
        if i == 0 {
            left_first = ol;
        }
        let abs_r = if or < 0.0 { -or } else { or };
        if abs_r > right_peak {
            right_peak = abs_r;
            right_peak_idx = i;
        }
        i += 1;
    }
    assert!(left_first > 0.5);
    assert!(right_peak > 0.02);
    assert!(right_peak_idx >= 10 && right_peak_idx <= 20);
}

#[test]
fn non_finite_inputs_are_sanitized() {
    let mut proc =
        BinauralCrossfeedProcessor::from_preset(CrossfeedPreset::ChuMoy, 48_000.0).unwrap();
    let (ol, or) = proc.process_sample(f32::NAN, f32::INFINITY);
    assert!(ol.is_finite());
    assert!(or.is_finite());
    let tel = proc.telemetry();
    assert_eq!(tel.non_finite_sanitized, 2);
}

#[test]
fn stereo_slices_and_interleaved_validate_lengths() {
    let mut proc =
        BinauralCrossfeedProcessor::from_preset(CrossfeedPreset::StudioReference, 44_100.0)
            .unwrap();
    let mut l = [0.1, 0.2, 0.3];
    let mut r = [0.1, 0.2];
    assert_eq!(
        proc.process_stereo_slices(&mut l, &mut r),
        Err(CrossfeedError::InvalidBufferLength)
    );

    let mut odd = [0.1, 0.2, 0.3];
    assert_eq!(
        proc.process_interleaved(&mut odd),
        Err(CrossfeedError::InvalidBufferLength)
    );

    let mut even = [0.5, 0.0, 0.25, 0.0];
    assert!(proc.process_interleaved(&mut even).is_ok());
    assert_eq!(proc.telemetry().frames_processed, 2);
}

#[test]
fn set_preset_and_reset_update_state_cleanly() {
    let mut proc =
        BinauralCrossfeedProcessor::from_preset(CrossfeedPreset::ChuMoy, 48_000.0).unwrap();
    let _ = proc.process_sample(0.4, -0.4);
    assert!(proc.telemetry().frames_processed == 1);
    assert!(proc.set_preset(CrossfeedPreset::WideStage).is_ok());
    assert_eq!(proc.config().speaker_angle_deg, 45.0);
    proc.reset();
    proc.reset_telemetry();
    assert_eq!(proc.telemetry().frames_processed, 0);
}
