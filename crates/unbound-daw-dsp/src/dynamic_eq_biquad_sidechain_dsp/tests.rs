use super::{
    BandFilterShape, BandRouting, ChannelTopology, DetectorMode, DynamicBandConfig,
    DynamicDirection, DynamicEqConfig, DynamicEqError, DynamicEqProcessor, SidechainSource,
    db_to_linear_f64, exp_f64, linear_to_db_f64, ln_f64, log10_f64, max_bands, pow10_f64,
    sin_cos_f64, sqrt_f64,
};

fn build_sine(len: usize, sample_rate_hz: f32, freq_hz: f32, amplitude: f32) -> Vec<f32> {
    let mut out = Vec::with_capacity(len);
    let mut idx = 0;
    while idx < len {
        let phase =
            2.0 * core::f64::consts::PI * (freq_hz as f64) * (idx as f64) / (sample_rate_hz as f64);
        let (s, _) = sin_cos_f64(phase);
        out.push((s * amplitude as f64) as f32);
        idx += 1;
    }
    out
}

fn measure_rms(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0;
    for &v in samples {
        let x = v as f64;
        sum += x * x;
    }
    sqrt_f64(sum / (samples.len() as f64))
}

fn assert_chinese_error_message(err: DynamicEqError) {
    let text = format!("{err}");
    assert!(!text.is_empty());
    assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
}

#[test]
fn core_math_approximations_are_accurate() {
    assert!((sqrt_f64(2.0) - core::f64::consts::SQRT_2).abs() < 1.0e-12);
    assert!((sqrt_f64(144.0) - 12.0).abs() < 1.0e-12);
    assert_eq!(sqrt_f64(-1.0), 0.0);

    assert!((exp_f64(0.0) - 1.0).abs() < 1.0e-12);
    assert!((exp_f64(1.0) - core::f64::consts::E).abs() < 1.0e-12);
    assert!((exp_f64(-2.5) - (-2.5_f64).exp()).abs() < 1.0e-12);

    assert!((ln_f64(1.0)).abs() < 1.0e-12);
    assert!((ln_f64(core::f64::consts::E) - 1.0).abs() < 1.0e-12);
    assert!((ln_f64(10.0) - core::f64::consts::LN_10).abs() < 1.0e-12);

    assert!((pow10_f64(2.0) - 100.0).abs() < 1.0e-10);
    assert!((log10_f64(1_000.0) - 3.0).abs() < 1.0e-12);
    assert!((db_to_linear_f64(-6.0) - 0.501_187_233_627).abs() < 1.0e-6);
    assert!((linear_to_db_f64(0.5) - (-6.020_599_9)).abs() < 1.0e-4);

    let angles = [-3.0_f64, -1.2, -0.4, 0.0, 0.5, 1.3, 2.7, 5.1];
    for angle in angles {
        let (s, c) = sin_cos_f64(angle);
        assert!((s - angle.sin()).abs() < 1.0e-10);
        assert!((c - angle.cos()).abs() < 1.0e-10);
    }
}

#[test]
fn validation_rejects_invalid_parameters_with_simplified_chinese_messages() {
    let mut cfg = DynamicEqConfig::default();
    cfg.sample_rate_hz = 1_000.0;
    let err = DynamicEqProcessor::new(cfg).err();
    assert_eq!(err, Some(DynamicEqError::InvalidSampleRate));
    if let Some(e) = err {
        assert_chinese_error_message(e);
    }

    let mut cfg = DynamicEqConfig::default();
    cfg.band_count = 0;
    assert_eq!(
        DynamicEqProcessor::new(cfg).err(),
        Some(DynamicEqError::InvalidBandCount)
    );

    let mut cfg = DynamicEqConfig::default();
    cfg.band_count = max_bands() + 1;
    assert_eq!(
        DynamicEqProcessor::new(cfg).err(),
        Some(DynamicEqError::InvalidBandCount)
    );

    let mut cfg = DynamicEqConfig::default();
    cfg.bands[0].frequency_hz = 24_000.0;
    assert_eq!(
        DynamicEqProcessor::new(cfg).err(),
        Some(DynamicEqError::InvalidFrequency)
    );

    let mut cfg = DynamicEqConfig::default();
    cfg.bands[0].q_factor = 0.01;
    assert_eq!(
        DynamicEqProcessor::new(cfg).err(),
        Some(DynamicEqError::InvalidQFactor)
    );

    let mut cfg = DynamicEqConfig::default();
    cfg.bands[0].static_gain_db = 30.0;
    assert_eq!(
        DynamicEqProcessor::new(cfg).err(),
        Some(DynamicEqError::InvalidStaticGain)
    );

    let mut cfg = DynamicEqConfig::default();
    cfg.bands[0].max_dynamic_range_db = -30.0;
    assert_eq!(
        DynamicEqProcessor::new(cfg).err(),
        Some(DynamicEqError::InvalidDynamicRange)
    );

    let mut cfg = DynamicEqConfig::default();
    cfg.bands[0].threshold_db = 6.0;
    assert_eq!(
        DynamicEqProcessor::new(cfg).err(),
        Some(DynamicEqError::InvalidThreshold)
    );

    let mut cfg = DynamicEqConfig::default();
    cfg.bands[0].ratio = 0.5;
    assert_eq!(
        DynamicEqProcessor::new(cfg).err(),
        Some(DynamicEqError::InvalidRatio)
    );

    let mut cfg = DynamicEqConfig::default();
    cfg.bands[0].knee_width_db = -2.0;
    assert_eq!(
        DynamicEqProcessor::new(cfg).err(),
        Some(DynamicEqError::InvalidKneeWidth)
    );

    let mut cfg = DynamicEqConfig::default();
    cfg.bands[0].attack_ms = 0.01;
    assert_eq!(
        DynamicEqProcessor::new(cfg).err(),
        Some(DynamicEqError::InvalidAttackMs)
    );

    let mut cfg = DynamicEqConfig::default();
    cfg.bands[0].release_ms = 1.0;
    assert_eq!(
        DynamicEqProcessor::new(cfg).err(),
        Some(DynamicEqError::InvalidReleaseMs)
    );

    let mut cfg = DynamicEqConfig::default();
    cfg.bands[0].sidechain_freq_hz = 25_000.0;
    assert_eq!(
        DynamicEqProcessor::new(cfg).err(),
        Some(DynamicEqError::InvalidSidechainFrequency)
    );

    let mut cfg = DynamicEqConfig::default();
    cfg.bands[0].sidechain_q = 0.05;
    assert_eq!(
        DynamicEqProcessor::new(cfg).err(),
        Some(DynamicEqError::InvalidSidechainQ)
    );

    let mut cfg = DynamicEqConfig::default();
    cfg.bands[0].coeff_smoothing_ms = -1.0;
    assert_eq!(
        DynamicEqProcessor::new(cfg).err(),
        Some(DynamicEqError::InvalidSmoothingMs)
    );

    let mut cfg = DynamicEqConfig::default();
    cfg.stereo_link = 1.5;
    assert_eq!(
        DynamicEqProcessor::new(cfg).err(),
        Some(DynamicEqError::InvalidStereoLink)
    );

    let mut cfg = DynamicEqConfig::default();
    cfg.output_trim_db = -30.0;
    assert_eq!(
        DynamicEqProcessor::new(cfg).err(),
        Some(DynamicEqError::InvalidOutputTrim)
    );

    let mut cfg = DynamicEqConfig::default();
    cfg.dry_wet_mix = -0.1;
    assert_eq!(
        DynamicEqProcessor::new(cfg).err(),
        Some(DynamicEqError::InvalidDryWetMix)
    );

    let all_errors = [
        DynamicEqError::InvalidSampleRate,
        DynamicEqError::InvalidBandCount,
        DynamicEqError::BandIndexOutOfRange,
        DynamicEqError::InvalidFrequency,
        DynamicEqError::InvalidQFactor,
        DynamicEqError::InvalidStaticGain,
        DynamicEqError::InvalidDynamicRange,
        DynamicEqError::InvalidThreshold,
        DynamicEqError::InvalidRatio,
        DynamicEqError::InvalidKneeWidth,
        DynamicEqError::InvalidAttackMs,
        DynamicEqError::InvalidReleaseMs,
        DynamicEqError::InvalidSidechainFrequency,
        DynamicEqError::InvalidSidechainQ,
        DynamicEqError::InvalidSmoothingMs,
        DynamicEqError::InvalidStereoLink,
        DynamicEqError::InvalidOutputTrim,
        DynamicEqError::InvalidDryWetMix,
        DynamicEqError::BufferLengthMismatch,
        DynamicEqError::SidechainLengthMismatch,
    ];
    for e in all_errors {
        assert_chinese_error_message(e);
    }
}

#[test]
fn unity_transparency_in_stereo_and_mid_side() {
    for topology in [ChannelTopology::Stereo, ChannelTopology::MidSide] {
        let mut cfg = DynamicEqConfig::default();
        cfg.band_count = 2;
        cfg.topology = topology;
        cfg.bands[0].shape = BandFilterShape::Peak;
        cfg.bands[0].static_gain_db = 0.0;
        cfg.bands[0].max_dynamic_range_db = 0.0;
        cfg.bands[1].shape = BandFilterShape::HighShelf;
        cfg.bands[1].static_gain_db = 0.0;
        cfg.bands[1].max_dynamic_range_db = 0.0;

        let Ok(mut proc) = DynamicEqProcessor::new(cfg) else {
            assert!(false);
            return;
        };
        let left_in = build_sine(1_024, 48_000.0, 440.0, 0.5);
        let right_in = build_sine(1_024, 48_000.0, 1_320.0, 0.4);
        let mut left_out = vec![0.0_f32; 1_024];
        let mut right_out = vec![0.0_f32; 1_024];
        assert_eq!(
            proc.process_stereo_block(&left_in, &right_in, &mut left_out, &mut right_out),
            Ok(())
        );
        for idx in 0..1_024 {
            assert!((left_in[idx] - left_out[idx]).abs() < 1.0e-5);
            assert!((right_in[idx] - right_out[idx]).abs() < 1.0e-5);
        }
    }
}

#[test]
fn downward_compression_attenuates_above_threshold_and_clamps_to_range() {
    let mut cfg = DynamicEqConfig::default();
    cfg.band_count = 1;
    cfg.bands[0] = DynamicBandConfig {
        enabled: true,
        shape: BandFilterShape::Peak,
        frequency_hz: 1_000.0,
        q_factor: 1.5,
        static_gain_db: 0.0,
        dynamic_direction: DynamicDirection::DownwardCompress,
        max_dynamic_range_db: 6.0,
        threshold_db: -24.0,
        ratio: 8.0,
        knee_width_db: 0.0,
        attack_ms: 2.0,
        release_ms: 80.0,
        detector_mode: DetectorMode::Rms,
        sidechain_source: SidechainSource::Internal,
        sidechain_freq_hz: 1_000.0,
        sidechain_q: 1.5,
        routing: BandRouting::Both,
        coeff_smoothing_ms: 1.0,
    };

    let Ok(mut proc) = DynamicEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };

    let loud = build_sine(4_800, 48_000.0, 1_000.0, 0.8);
    let mut out_l = vec![0.0_f32; 4_800];
    let mut out_r = vec![0.0_f32; 4_800];
    assert_eq!(
        proc.process_stereo_block(&loud, &loud, &mut out_l, &mut out_r),
        Ok(())
    );

    let in_rms = measure_rms(&loud[2_400..]);
    let out_rms = measure_rms(&out_l[2_400..]);
    let gain_change_db = linear_to_db_f64(out_rms / in_rms);
    assert!(gain_change_db < -4.5);
    assert!(gain_change_db >= -6.3);

    let tele = proc.telemetry();
    assert!(tele.bands[0].current_dynamic_gain_db[0] < -5.0);
    assert!(tele.bands[0].current_dynamic_gain_db[0] >= -6.05);
    assert!(tele.bands[0].max_reduction_db <= 6.05);
    assert_eq!(tele.processed_frames, 4_800);

    proc.reset();
    let quiet = build_sine(4_800, 48_000.0, 1_000.0, 0.01);
    assert_eq!(
        proc.process_stereo_block(&quiet, &quiet, &mut out_l, &mut out_r),
        Ok(())
    );
    let quiet_in_rms = measure_rms(&quiet[2_400..]);
    let quiet_out_rms = measure_rms(&out_l[2_400..]);
    assert!((linear_to_db_f64(quiet_out_rms / quiet_in_rms)).abs() < 0.15);
}

#[test]
fn upward_boost_and_bidirectional_modulation_behave_as_expected() {
    let mut cfg = DynamicEqConfig::default();
    cfg.band_count = 1;
    cfg.bands[0] = DynamicBandConfig {
        shape: BandFilterShape::Peak,
        frequency_hz: 1_000.0,
        q_factor: 1.4,
        static_gain_db: 0.0,
        dynamic_direction: DynamicDirection::UpwardBoost,
        max_dynamic_range_db: 8.0,
        threshold_db: -24.0,
        ratio: 6.0,
        knee_width_db: 2.0,
        attack_ms: 2.0,
        release_ms: 60.0,
        detector_mode: DetectorMode::Rms,
        sidechain_source: SidechainSource::Internal,
        sidechain_freq_hz: 1_000.0,
        sidechain_q: 1.4,
        routing: BandRouting::Both,
        coeff_smoothing_ms: 1.0,
        enabled: true,
    };

    let Ok(mut boost_proc) = DynamicEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let signal = build_sine(4_800, 48_000.0, 1_000.0, 0.4);
    let mut out_l = vec![0.0_f32; 4_800];
    let mut out_r = vec![0.0_f32; 4_800];
    assert_eq!(
        boost_proc.process_stereo_block(&signal, &signal, &mut out_l, &mut out_r),
        Ok(())
    );
    let boost_db = linear_to_db_f64(measure_rms(&out_l[2_400..]) / measure_rms(&signal[2_400..]));
    assert!(boost_db > 4.0);
    assert!(boost_db <= 8.3);
    assert!(boost_proc.telemetry().bands[0].max_boost_db > 4.0);

    cfg.bands[0].dynamic_direction = DynamicDirection::Bidirectional;
    cfg.bands[0].threshold_db = -20.0;
    cfg.bands[0].max_dynamic_range_db = 9.0;
    let Ok(mut bi_proc) = DynamicEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };

    let high_sig = build_sine(4_800, 48_000.0, 1_000.0, 0.7);
    assert_eq!(
        bi_proc.process_stereo_block(&high_sig, &high_sig, &mut out_l, &mut out_r),
        Ok(())
    );
    assert!(bi_proc.telemetry().bands[0].current_dynamic_gain_db[0] < -3.0);

    bi_proc.reset();
    let low_sig = build_sine(4_800, 48_000.0, 1_000.0, 0.015);
    assert_eq!(
        bi_proc.process_stereo_block(&low_sig, &low_sig, &mut out_l, &mut out_r),
        Ok(())
    );
    assert!(bi_proc.telemetry().bands[0].current_dynamic_gain_db[0] > 3.0);
}

#[test]
fn external_sidechain_bandpass_selectivity() {
    let mut cfg = DynamicEqConfig::default();
    cfg.band_count = 1;
    cfg.bands[0] = DynamicBandConfig {
        enabled: true,
        shape: BandFilterShape::Peak,
        frequency_hz: 2_000.0,
        q_factor: 1.5,
        static_gain_db: 0.0,
        dynamic_direction: DynamicDirection::DownwardCompress,
        max_dynamic_range_db: 12.0,
        threshold_db: -26.0,
        ratio: 8.0,
        knee_width_db: 0.0,
        attack_ms: 2.0,
        release_ms: 60.0,
        detector_mode: DetectorMode::Rms,
        sidechain_source: SidechainSource::External,
        sidechain_freq_hz: 2_000.0,
        sidechain_q: 4.0,
        routing: BandRouting::Both,
        coeff_smoothing_ms: 1.0,
    };

    let Ok(mut proc) = DynamicEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };

    let main_sig = build_sine(4_800, 48_000.0, 2_000.0, 0.25);
    let in_band_sc = build_sine(4_800, 48_000.0, 2_000.0, 0.8);
    let out_band_sc = build_sine(4_800, 48_000.0, 120.0, 0.8);
    let mut out_in_l = vec![0.0_f32; 4_800];
    let mut out_in_r = vec![0.0_f32; 4_800];
    let mut out_far_l = vec![0.0_f32; 4_800];
    let mut out_far_r = vec![0.0_f32; 4_800];

    assert_eq!(
        proc.process_stereo_block_with_sidechain(
            &main_sig,
            &main_sig,
            &in_band_sc,
            &in_band_sc,
            &mut out_in_l,
            &mut out_in_r
        ),
        Ok(())
    );
    let in_band_gain_db = proc.telemetry().bands[0].current_dynamic_gain_db[0];

    proc.reset();
    assert_eq!(
        proc.process_stereo_block_with_sidechain(
            &main_sig,
            &main_sig,
            &out_band_sc,
            &out_band_sc,
            &mut out_far_l,
            &mut out_far_r
        ),
        Ok(())
    );
    let out_band_gain_db = proc.telemetry().bands[0].current_dynamic_gain_db[0];

    assert!(in_band_gain_db < -8.0);
    assert!(out_band_gain_db > -1.0);
    assert!(measure_rms(&out_in_l[2_400..]) < measure_rms(&out_far_l[2_400..]) * 0.5);

    let short_sc = vec![0.0_f32; 16];
    assert_eq!(
        proc.process_stereo_block_with_sidechain(
            &main_sig,
            &main_sig,
            &short_sc,
            &short_sc,
            &mut out_in_l,
            &mut out_in_r
        ),
        Err(DynamicEqError::SidechainLengthMismatch)
    );
}

#[test]
fn stereo_link_and_mid_side_routing_behavior() {
    let mut cfg = DynamicEqConfig::default();
    cfg.band_count = 1;
    cfg.stereo_link = 0.0;
    cfg.bands[0] = DynamicBandConfig {
        enabled: true,
        shape: BandFilterShape::Peak,
        frequency_hz: 1_000.0,
        q_factor: 1.5,
        static_gain_db: 0.0,
        dynamic_direction: DynamicDirection::DownwardCompress,
        max_dynamic_range_db: 12.0,
        threshold_db: -24.0,
        ratio: 8.0,
        knee_width_db: 0.0,
        attack_ms: 2.0,
        release_ms: 60.0,
        detector_mode: DetectorMode::Rms,
        sidechain_source: SidechainSource::Internal,
        sidechain_freq_hz: 1_000.0,
        sidechain_q: 1.5,
        routing: BandRouting::Both,
        coeff_smoothing_ms: 0.0,
    };

    let Ok(mut unlinked) = DynamicEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let loud = build_sine(4_800, 48_000.0, 1_000.0, 0.8);
    let quiet = build_sine(4_800, 48_000.0, 1_000.0, 0.01);
    let mut out_l = vec![0.0_f32; 4_800];
    let mut out_r = vec![0.0_f32; 4_800];
    assert_eq!(
        unlinked.process_stereo_block(&loud, &quiet, &mut out_l, &mut out_r),
        Ok(())
    );
    let unlinked_tele = unlinked.telemetry().bands[0];
    assert!(unlinked_tele.current_dynamic_gain_db[0] < -8.0);
    assert!(unlinked_tele.current_dynamic_gain_db[1].abs() < 0.1);

    assert_eq!(unlinked.set_stereo_link(1.0), Ok(()));
    unlinked.reset();
    assert_eq!(
        unlinked.process_stereo_block(&loud, &quiet, &mut out_l, &mut out_r),
        Ok(())
    );
    let linked_tele = unlinked.telemetry().bands[0];
    assert!(
        (linked_tele.current_dynamic_gain_db[0] - linked_tele.current_dynamic_gain_db[1]).abs()
            < 0.05
    );
    assert!(linked_tele.current_dynamic_gain_db[1] < -8.0);

    cfg.topology = ChannelTopology::MidSide;
    cfg.stereo_link = 0.0;
    cfg.bands[0].routing = BandRouting::RightOrSide;
    let Ok(mut ms_proc) = DynamicEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    assert_eq!(
        ms_proc.process_stereo_block(&loud, &loud, &mut out_l, &mut out_r),
        Ok(())
    );
    assert!((measure_rms(&out_l[2_400..]) - measure_rms(&loud[2_400..])).abs() < 1.0e-3);

    ms_proc.reset();
    let inv_loud: Vec<f32> = loud.iter().map(|&v| -v).collect();
    assert_eq!(
        ms_proc.process_stereo_block(&loud, &inv_loud, &mut out_l, &mut out_r),
        Ok(())
    );
    assert!(measure_rms(&out_l[2_400..]) < measure_rms(&loud[2_400..]) * 0.45);
}

#[test]
fn peak_vs_rms_detector_and_shelf_bandpass_shapes() {
    let mut cfg = DynamicEqConfig::default();
    cfg.band_count = 1;
    cfg.bands[0] = DynamicBandConfig {
        enabled: true,
        shape: BandFilterShape::Peak,
        frequency_hz: 1_000.0,
        q_factor: 1.0,
        static_gain_db: 0.0,
        dynamic_direction: DynamicDirection::DownwardCompress,
        max_dynamic_range_db: 12.0,
        threshold_db: -20.0,
        ratio: 6.0,
        knee_width_db: 0.0,
        attack_ms: 0.5,
        release_ms: 40.0,
        detector_mode: DetectorMode::Peak,
        sidechain_source: SidechainSource::Internal,
        sidechain_freq_hz: 1_000.0,
        sidechain_q: 1.0,
        routing: BandRouting::Both,
        coeff_smoothing_ms: 0.0,
    };

    let Ok(mut peak_proc) = DynamicEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    cfg.bands[0].detector_mode = DetectorMode::Rms;
    let Ok(mut rms_proc) = DynamicEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };

    let mut pulse = vec![0.0_f32; 2_400];
    let mut i = 0;
    while i < pulse.len() {
        if i % 120 < 8 {
            pulse[i] = 0.9;
        }
        i += 1;
    }
    let mut out_l = vec![0.0_f32; 2_400];
    let mut out_r = vec![0.0_f32; 2_400];
    assert_eq!(
        peak_proc.process_stereo_block(&pulse, &pulse, &mut out_l, &mut out_r),
        Ok(())
    );
    assert_eq!(
        rms_proc.process_stereo_block(&pulse, &pulse, &mut out_l, &mut out_r),
        Ok(())
    );
    assert!(
        peak_proc.telemetry().bands[0].max_reduction_db
            > rms_proc.telemetry().bands[0].max_reduction_db
    );

    let mut shelf_cfg = DynamicEqConfig::default();
    shelf_cfg.band_count = 2;
    shelf_cfg.bands[0].shape = BandFilterShape::LowShelf;
    shelf_cfg.bands[0].frequency_hz = 250.0;
    shelf_cfg.bands[0].static_gain_db = 6.0;
    shelf_cfg.bands[0].max_dynamic_range_db = 0.0;
    shelf_cfg.bands[1].shape = BandFilterShape::HighShelf;
    shelf_cfg.bands[1].frequency_hz = 4_000.0;
    shelf_cfg.bands[1].static_gain_db = -6.0;
    shelf_cfg.bands[1].max_dynamic_range_db = 0.0;

    let Ok(mut shelf_proc) = DynamicEqProcessor::new(shelf_cfg) else {
        assert!(false);
        return;
    };
    let low_tone = build_sine(4_800, 48_000.0, 80.0, 0.3);
    let high_tone = build_sine(4_800, 48_000.0, 10_000.0, 0.3);
    let mut low_out = vec![0.0_f32; 4_800];
    let mut high_out = vec![0.0_f32; 4_800];
    let mut dummy = vec![0.0_f32; 4_800];
    assert_eq!(
        shelf_proc.process_stereo_block(&low_tone, &low_tone, &mut low_out, &mut dummy),
        Ok(())
    );
    shelf_proc.reset();
    assert_eq!(
        shelf_proc.process_stereo_block(&high_tone, &high_tone, &mut high_out, &mut dummy),
        Ok(())
    );
    assert!(measure_rms(&low_out[2_400..]) > measure_rms(&low_tone[2_400..]) * 1.6);
    assert!(measure_rms(&high_out[2_400..]) < measure_rms(&high_tone[2_400..]) * 0.65);

    let mut bp_cfg = DynamicEqConfig::default();
    bp_cfg.band_count = 1;
    bp_cfg.bands[0].shape = BandFilterShape::BandPass;
    bp_cfg.bands[0].frequency_hz = 1_000.0;
    bp_cfg.bands[0].q_factor = 3.0;
    bp_cfg.bands[0].max_dynamic_range_db = 0.0;
    let Ok(mut bp_proc) = DynamicEqProcessor::new(bp_cfg) else {
        assert!(false);
        return;
    };
    let mid_tone = build_sine(4_800, 48_000.0, 1_000.0, 0.4);
    let mut mid_out = vec![0.0_f32; 4_800];
    assert_eq!(
        bp_proc.process_stereo_block(&mid_tone, &mid_tone, &mut mid_out, &mut dummy),
        Ok(())
    );
    let pass_rms = measure_rms(&mid_out[2_400..]);
    bp_proc.reset();
    assert_eq!(
        bp_proc.process_stereo_block(&low_tone, &low_tone, &mut low_out, &mut dummy),
        Ok(())
    );
    let stop_rms = measure_rms(&low_out[2_400..]);
    assert!(pass_rms > stop_rms * 5.0);
}

#[test]
fn nan_inf_denormal_protection_and_full_eight_band_online_updates() {
    let mut cfg = DynamicEqConfig::default();
    cfg.band_count = max_bands();
    cfg.output_trim_db = -3.0;
    cfg.dry_wet_mix = 0.75;

    let Ok(mut proc) = DynamicEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };

    let mut left_in = build_sine(512, 48_000.0, 880.0, 0.5);
    let mut right_in = build_sine(512, 48_000.0, 1_760.0, 0.5);
    left_in[10] = f32::NAN;
    left_in[20] = f32::INFINITY;
    right_in[30] = f32::NEG_INFINITY;
    left_in[40] = 1.0e-38;

    let mut left_out = vec![0.0_f32; 512];
    let mut right_out = vec![0.0_f32; 512];
    assert_eq!(
        proc.process_stereo_block(&left_in, &right_in, &mut left_out, &mut right_out),
        Ok(())
    );

    for idx in 0..512 {
        assert!(left_out[idx].is_finite());
        assert!(right_out[idx].is_finite());
    }
    let tele = proc.telemetry();
    assert_eq!(tele.sanitized_input_samples, 3);
    assert_eq!(tele.band_count, max_bands());
    assert_eq!(tele.processed_frames, 512);

    assert_eq!(proc.set_band_enabled(0, false), Ok(()));
    assert_eq!(
        proc.set_band_enabled(max_bands(), true),
        Err(DynamicEqError::BandIndexOutOfRange)
    );
    let mut updated = cfg.bands[3];
    updated.frequency_hz = 1_500.0;
    updated.static_gain_db = 3.0;
    assert_eq!(proc.update_band_config(3, updated), Ok(()));
    assert_eq!(proc.config().bands[3].frequency_hz, 1_500.0);

    proc.reset_peak_meters();
    let cleared = proc.telemetry();
    assert_eq!(cleared.bands[0].max_reduction_db, 0.0);
    assert_eq!(cleared.bands[0].max_boost_db, 0.0);

    assert_eq!(proc.set_output_trim_db(0.0), Ok(()));
    assert_eq!(proc.set_dry_wet_mix(1.0), Ok(()));
    proc.set_topology(ChannelTopology::MidSide);
    assert_eq!(proc.config().topology, ChannelTopology::MidSide);

    let short_out = &mut left_out[..128];
    assert_eq!(
        proc.process_stereo_block(&left_in, &right_in, short_out, &mut right_out),
        Err(DynamicEqError::BufferLengthMismatch)
    );
}
