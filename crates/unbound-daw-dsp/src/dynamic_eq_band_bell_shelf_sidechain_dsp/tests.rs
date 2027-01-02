use super::{
    BandFilterShape, DynamicDirection, DynamicEqBand, DynamicEqBandConfig, DynamicEqError,
    SidechainFilterMode, SidechainSource, StereoDynamicEqBand, compute_target_dynamic_gain_db,
    db_to_linear, linear_to_db,
};

const TEST_PI: f64 = core::f64::consts::PI;

fn sine_sample(freq_hz: f64, sample_rate_hz: f64, index: usize, amplitude: f64) -> f64 {
    let phase = 2.0 * TEST_PI * freq_hz * (index as f64) / sample_rate_hz;
    amplitude * phase.sin()
}

fn measure_rms(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum_sq = 0.0;
    for &s in samples {
        sum_sq += s * s;
    }
    (sum_sq / (samples.len() as f64)).sqrt()
}

fn must_new_band(config: DynamicEqBandConfig) -> DynamicEqBand {
    match DynamicEqBand::new(config) {
        Ok(band) => band,
        Err(err) => {
            assert!(false, "创建动态均衡频段失败：{}", err.message());
            loop {}
        }
    }
}

fn must_new_stereo(config: DynamicEqBandConfig) -> StereoDynamicEqBand {
    match StereoDynamicEqBand::new(config) {
        Ok(band) => band,
        Err(err) => {
            assert!(false, "创建立体声动态均衡频段失败：{}", err.message());
            loop {}
        }
    }
}

#[test]
fn default_config_is_valid_and_initializes_cleanly() {
    let cfg = DynamicEqBandConfig::default();
    assert_eq!(cfg.validate(), Ok(()));
    let band = must_new_band(cfg);
    assert_eq!(band.config().shape, BandFilterShape::Bell);
    assert_eq!(band.telemetry().dynamic_gain_db, 0.0);
    assert_eq!(band.telemetry().active_samples, 0);
}

#[test]
fn invalid_parameters_return_chinese_errors() {
    let cases: [(&str, fn(&mut DynamicEqBandConfig), DynamicEqError); 15] = [
        (
            "sr",
            |c| c.sample_rate_hz = 4_000.0,
            DynamicEqError::InvalidSampleRate,
        ),
        (
            "freq",
            |c| c.freq_hz = 30_000.0,
            DynamicEqError::InvalidFrequency,
        ),
        (
            "sc_freq",
            |c| c.sidechain_freq_hz = 5.0,
            DynamicEqError::InvalidSidechainFrequency,
        ),
        ("q", |c| c.q = 0.05, DynamicEqError::InvalidQFactor),
        (
            "sc_q",
            |c| c.sidechain_q = 0.1,
            DynamicEqError::InvalidSidechainQFactor,
        ),
        (
            "static_gain",
            |c| c.static_gain_db = 30.0,
            DynamicEqError::InvalidStaticGainDb,
        ),
        (
            "threshold",
            |c| c.threshold_db = -95.0,
            DynamicEqError::InvalidThresholdDb,
        ),
        (
            "range",
            |c| c.dynamic_range_db = 40.0,
            DynamicEqError::InvalidDynamicRangeDb,
        ),
        ("ratio", |c| c.ratio = 0.5, DynamicEqError::InvalidRatio),
        ("knee", |c| c.knee_db = -1.0, DynamicEqError::InvalidKneeDb),
        (
            "attack",
            |c| c.attack_ms = 0.01,
            DynamicEqError::InvalidAttackMs,
        ),
        (
            "release",
            |c| c.release_ms = 9_000.0,
            DynamicEqError::InvalidReleaseMs,
        ),
        (
            "rms",
            |c| c.rms_window_ms = 0.1,
            DynamicEqError::InvalidRmsWindowMs,
        ),
        (
            "mix",
            |c| c.peak_rms_mix = 1.5,
            DynamicEqError::InvalidDetectorMix,
        ),
        (
            "smooth",
            |c| c.param_smoothing_ms = 0.0,
            DynamicEqError::InvalidSmoothingMs,
        ),
    ];
    for (label, mutate, expected) in cases {
        let mut cfg = DynamicEqBandConfig::default();
        mutate(&mut cfg);
        assert_eq!(
            DynamicEqBand::new(cfg).err(),
            Some(expected),
            "参数校验失败: {label}"
        );
        assert!(
            !expected.message().is_ascii(),
            "错误信息必须为简体中文: {label}"
        );
    }
}

#[test]
fn db_linear_roundtrip_accuracy() {
    for db in [-60.0, -24.0, -12.0, -6.0, 0.0, 6.0, 12.0, 24.0] {
        let back = linear_to_db(db_to_linear(db));
        assert!(
            (back - db).abs() < 1.0e-5,
            "分贝线性往返误差过大: db={db}, back={back}"
        );
    }
    assert_eq!(db_to_linear(-250.0), 0.0);
    assert_eq!(db_to_linear(f64::NAN), 0.0);
    assert_eq!(linear_to_db(0.0), -240.0);
    assert_eq!(linear_to_db(-1.0), -240.0);
}

#[test]
fn bell_low_shelf_and_high_shelf_static_responses_match_design() {
    let mut bell_cfg = DynamicEqBandConfig::default();
    bell_cfg.shape = BandFilterShape::Bell;
    bell_cfg.freq_hz = 1_000.0;
    bell_cfg.q = 2.0;
    bell_cfg.static_gain_db = 6.0;
    bell_cfg.dynamic_range_db = 0.0;
    let bell = must_new_band(bell_cfg);
    assert!((bell.magnitude_response_db(1_000.0) - 6.0).abs() < 0.05);
    assert!(bell.magnitude_response_db(40.0).abs() < 0.1);
    assert!(bell.magnitude_response_db(18_000.0).abs() < 0.1);

    let mut low_cfg = bell_cfg;
    low_cfg.shape = BandFilterShape::LowShelf;
    low_cfg.freq_hz = 250.0;
    low_cfg.q = 0.707_106_781_186_547_6;
    low_cfg.static_gain_db = -9.0;
    let low_band = must_new_band(low_cfg);
    assert!((low_band.magnitude_response_db(20.0) - (-9.0)).abs() < 0.15);
    assert!(low_band.magnitude_response_db(12_000.0).abs() < 0.1);

    let mut high_cfg = low_cfg;
    high_cfg.shape = BandFilterShape::HighShelf;
    high_cfg.freq_hz = 4_000.0;
    high_cfg.static_gain_db = 8.0;
    let high_band = must_new_band(high_cfg);
    assert!(high_band.magnitude_response_db(40.0).abs() < 0.1);
    assert!((high_band.magnitude_response_db(18_000.0) - 8.0).abs() < 0.3);
}

#[test]
fn sidechain_bandpass_rejects_out_of_band_energy() {
    let mut cfg = DynamicEqBandConfig::default();
    cfg.freq_hz = 2_000.0;
    cfg.sidechain_filter = SidechainFilterMode::BandPass;
    cfg.sidechain_freq_hz = 2_000.0;
    cfg.sidechain_q = 4.0;
    cfg.threshold_db = -18.0;
    cfg.dynamic_range_db = 12.0;
    cfg.ratio = 6.0;
    cfg.attack_ms = 2.0;
    cfg.release_ms = 30.0;
    let mut band_in = must_new_band(cfg);
    let mut band_out = must_new_band(cfg);

    for i in 0..4_800 {
        let _ = band_in.process_sample(sine_sample(2_000.0, 48_000.0, i, 0.5), None);
        let _ = band_out.process_sample(sine_sample(150.0, 48_000.0, i, 0.5), None);
    }
    assert!(band_in.telemetry().dynamic_gain_db < -4.0);
    assert!(band_out.telemetry().dynamic_gain_db > -0.25);
    assert!(band_in.sidechain_magnitude_response_db(2_000.0).abs() < 0.1);
    assert!(band_in.sidechain_magnitude_response_db(150.0) < -20.0);
}

#[test]
fn all_four_dynamic_directions_and_soft_knee_work_correctly() {
    let dc = compute_target_dynamic_gain_db(
        -6.0,
        DynamicDirection::DownwardCompress,
        -18.0,
        12.0,
        4.0,
        0.0,
    );
    let ue =
        compute_target_dynamic_gain_db(-6.0, DynamicDirection::UpwardExpand, -18.0, 12.0, 4.0, 0.0);
    let de = compute_target_dynamic_gain_db(
        -30.0,
        DynamicDirection::DownwardExpand,
        -18.0,
        12.0,
        4.0,
        0.0,
    );
    let uc = compute_target_dynamic_gain_db(
        -30.0,
        DynamicDirection::UpwardCompress,
        -18.0,
        12.0,
        4.0,
        0.0,
    );
    assert!((dc - (-9.0)).abs() < 1.0e-6);
    assert!((ue - 9.0).abs() < 1.0e-6);
    assert!((de - (-9.0)).abs() < 1.0e-6);
    assert!((uc - 9.0).abs() < 1.0e-6);

    let clamped = compute_target_dynamic_gain_db(
        6.0,
        DynamicDirection::DownwardCompress,
        -30.0,
        6.0,
        10.0,
        0.0,
    );
    assert!((clamped - (-6.0)).abs() < 1.0e-6);

    let mut prev = 0.0;
    for step in -30..=10 {
        let g = compute_target_dynamic_gain_db(
            step as f64,
            DynamicDirection::DownwardCompress,
            -18.0,
            12.0,
            4.0,
            8.0,
        );
        assert!(g <= prev + 1.0e-9);
        prev = g;
    }
    let at_thresh = compute_target_dynamic_gain_db(
        -18.0,
        DynamicDirection::DownwardCompress,
        -18.0,
        12.0,
        4.0,
        8.0,
    );
    assert!(at_thresh < -0.5 && at_thresh > -2.5);
}

#[test]
fn downward_compression_and_upward_expansion_modulate_audio_energy() {
    let mut comp_cfg = DynamicEqBandConfig::default();
    comp_cfg.freq_hz = 1_000.0;
    comp_cfg.sidechain_freq_hz = 1_000.0;
    comp_cfg.direction = DynamicDirection::DownwardCompress;
    comp_cfg.threshold_db = -20.0;
    comp_cfg.dynamic_range_db = 12.0;
    comp_cfg.ratio = 4.0;
    comp_cfg.knee_db = 0.0;
    comp_cfg.attack_ms = 2.0;
    comp_cfg.release_ms = 40.0;
    let mut comp_band = must_new_band(comp_cfg);

    let mut input = [0.0_f64; 2_048];
    let mut output = [0.0_f64; 2_048];
    for i in 0..input.len() {
        input[i] = sine_sample(1_000.0, 48_000.0, i, 0.5);
    }
    let comp_tel = match comp_band.process_block(&input, &mut output, None) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "逐块处理失败：{}", e.message());
            return;
        }
    };
    assert!(measure_rms(&output[1_024..]) < measure_rms(&input[1_024..]) * 0.55);
    assert!(comp_tel.dynamic_gain_db < -5.0);
    assert!(comp_tel.active_samples > 1_000);

    let mut exp_cfg = comp_cfg;
    exp_cfg.freq_hz = 1_500.0;
    exp_cfg.sidechain_freq_hz = 1_500.0;
    exp_cfg.direction = DynamicDirection::UpwardExpand;
    exp_cfg.threshold_db = -24.0;
    exp_cfg.dynamic_range_db = 9.0;
    let mut exp_band = must_new_band(exp_cfg);

    let mut buf = [0.0_f64; 2_048];
    let mut dry = [0.0_f64; 2_048];
    for i in 0..buf.len() {
        let s = sine_sample(1_500.0, 48_000.0, i, 0.25);
        buf[i] = s;
        dry[i] = s;
    }
    let exp_tel = match exp_band.process_block_in_place(&mut buf, None) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "原位处理失败：{}", e.message());
            return;
        }
    };
    assert!(measure_rms(&buf[1_024..]) > measure_rms(&dry[1_024..]) * 1.45);
    assert!(exp_tel.dynamic_gain_db > 3.5);
}

#[test]
fn external_sidechain_triggers_ducking_on_main_band() {
    let mut cfg = DynamicEqBandConfig::default();
    cfg.shape = BandFilterShape::LowShelf;
    cfg.freq_hz = 200.0;
    cfg.sidechain_source = SidechainSource::External;
    cfg.sidechain_filter = SidechainFilterMode::LowPass;
    cfg.sidechain_freq_hz = 250.0;
    cfg.direction = DynamicDirection::DownwardCompress;
    cfg.threshold_db = -24.0;
    cfg.dynamic_range_db = 12.0;
    cfg.ratio = 6.0;
    cfg.attack_ms = 1.5;
    cfg.release_ms = 50.0;
    let mut band = must_new_band(cfg);

    let mut main_in = [0.0_f64; 2_048];
    let mut main_out = [0.0_f64; 2_048];
    let mut ext_sc = [0.0_f64; 2_048];
    for i in 0..main_in.len() {
        main_in[i] = sine_sample(80.0, 48_000.0, i, 0.2);
        ext_sc[i] = sine_sample(90.0, 48_000.0, i, 0.6);
    }
    let tel = match band.process_block(&main_in, &mut main_out, Some(&ext_sc)) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "外部侧链处理失败：{}", e.message());
            return;
        }
    };
    assert!(tel.dynamic_gain_db < -6.0);
    assert!(measure_rms(&main_out[1_024..]) < measure_rms(&main_in[1_024..]) * 0.55);
}

#[test]
fn rms_and_peak_detector_mix_differ_on_impulsive_transients() {
    let mut rms_cfg = DynamicEqBandConfig::default();
    rms_cfg.sidechain_filter = SidechainFilterMode::Bypass;
    rms_cfg.peak_rms_mix = 0.0;
    rms_cfg.rms_window_ms = 30.0;
    rms_cfg.attack_ms = 0.5;
    rms_cfg.release_ms = 60.0;
    rms_cfg.threshold_db = -20.0;
    rms_cfg.dynamic_range_db = 12.0;
    rms_cfg.ratio = 6.0;

    let mut peak_cfg = rms_cfg;
    peak_cfg.peak_rms_mix = 1.0;

    let mut rms_band = must_new_band(rms_cfg);
    let mut peak_band = must_new_band(peak_cfg);
    for i in 0..64 {
        let s = if i < 6 { 0.9 } else { 0.0 };
        let _ = rms_band.process_sample(s, None);
        let _ = peak_band.process_sample(s, None);
    }
    assert!(peak_band.telemetry().detector_level_db > rms_band.telemetry().detector_level_db + 3.0);
}

#[test]
fn attack_and_release_ballistics_behave_smoothly() {
    let mut cfg = DynamicEqBandConfig::default();
    cfg.sidechain_filter = SidechainFilterMode::Bypass;
    cfg.peak_rms_mix = 1.0;
    cfg.threshold_db = -20.0;
    cfg.dynamic_range_db = 12.0;
    cfg.ratio = 4.0;
    cfg.knee_db = 0.0;
    cfg.attack_ms = 10.0;
    cfg.release_ms = 40.0;
    let mut band = must_new_band(cfg);

    for i in 0..240 {
        let _ = band.process_sample(sine_sample(1_000.0, 48_000.0, i, 0.35), None);
    }
    let mid_attack = band.telemetry().dynamic_gain_db;
    for i in 240..2_400 {
        let _ = band.process_sample(sine_sample(1_000.0, 48_000.0, i, 0.35), None);
    }
    let steady_attack = band.telemetry().dynamic_gain_db;
    assert!(steady_attack < mid_attack - 1.0);

    for _ in 0..2_400 {
        let _ = band.process_sample(0.0, None);
    }
    let mid_release = band.telemetry().dynamic_gain_db;
    for _ in 0..16_000 {
        let _ = band.process_sample(0.0, None);
    }
    let end_release = band.telemetry().dynamic_gain_db;
    assert!(mid_release > steady_attack + 0.5);
    assert!(end_release > mid_release);
    assert!(end_release.abs() < 0.15);
}

#[test]
fn zero_pop_smoothing_prevents_discontinuity_on_abrupt_parameter_jump() {
    let mut cfg = DynamicEqBandConfig::default();
    cfg.freq_hz = 400.0;
    cfg.static_gain_db = -6.0;
    cfg.dynamic_range_db = 0.0;
    cfg.param_smoothing_ms = 15.0;
    let mut band = must_new_band(cfg);

    let mut prev = 0.0;
    for i in 0..512 {
        prev = band.process_sample(sine_sample(1_000.0, 48_000.0, i, 0.3), None);
    }
    let mut next_cfg = cfg;
    next_cfg.freq_hz = 3_200.0;
    next_cfg.q = 3.5;
    next_cfg.static_gain_db = 9.0;
    assert_eq!(band.update_config(next_cfg), Ok(()));

    let mut max_step = 0.0_f64;
    for i in 512..1_024 {
        let y = band.process_sample(sine_sample(1_000.0, 48_000.0, i, 0.3), None);
        let diff = (y - prev).abs();
        if diff > max_step {
            max_step = diff;
        }
        prev = y;
    }
    assert!(
        max_step < 0.15,
        "参数突变时应保持零爆音平滑过渡: {max_step}"
    );
}

#[test]
fn bypass_and_sidechain_listen_modes_work_as_expected() {
    let mut cfg = DynamicEqBandConfig::default();
    cfg.static_gain_db = 12.0;
    cfg.dynamic_range_db = 0.0;
    cfg.bypass = true;
    let mut band = must_new_band(cfg);
    for i in 0..128 {
        let x = sine_sample(1_000.0, 48_000.0, i, 0.25);
        assert!((band.process_sample(x, None) - x).abs() < 1.0e-12);
    }

    let mut listen_cfg = cfg;
    listen_cfg.bypass = false;
    listen_cfg.sidechain_listen = true;
    listen_cfg.sidechain_filter = SidechainFilterMode::HighPass;
    listen_cfg.sidechain_freq_hz = 4_000.0;
    let mut listen_band = must_new_band(listen_cfg);
    let mut low_out = [0.0_f64; 512];
    let mut high_out = [0.0_f64; 512];
    for i in 0..512 {
        low_out[i] = listen_band.process_sample(sine_sample(120.0, 48_000.0, i, 0.5), None);
    }
    listen_band.reset();
    for i in 0..512 {
        high_out[i] = listen_band.process_sample(sine_sample(9_000.0, 48_000.0, i, 0.5), None);
    }
    assert!(measure_rms(&high_out[128..]) > measure_rms(&low_out[128..]) * 8.0);
}

#[test]
fn stereo_band_links_sidechain_and_preserves_channel_symmetry() {
    let mut cfg = DynamicEqBandConfig::default();
    cfg.freq_hz = 1_000.0;
    cfg.sidechain_freq_hz = 1_000.0;
    cfg.threshold_db = -20.0;
    cfg.dynamic_range_db = 10.0;
    cfg.ratio = 4.0;
    cfg.attack_ms = 2.0;
    cfg.release_ms = 40.0;
    let mut stereo = must_new_stereo(cfg);

    let mut left = [0.0_f64; 1_024];
    let mut right = [0.0_f64; 1_024];
    for i in 0..1_024 {
        let s = sine_sample(1_000.0, 48_000.0, i, 0.45);
        left[i] = s;
        right[i] = s;
    }
    let tel = match stereo.process_stereo_block_in_place(&mut left, &mut right, None, None) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "立体声块处理失败：{}", e.message());
            return;
        }
    };
    assert!(tel.dynamic_gain_db < -3.0);
    for i in 0..1_024 {
        assert!((left[i] - right[i]).abs() < 1.0e-12);
    }
}

#[test]
fn f32_block_processing_buffer_errors_and_non_finite_sanitization() {
    let mut cfg = DynamicEqBandConfig::default();
    cfg.static_gain_db = 3.0;
    let mut band = must_new_band(cfg);

    let input_f32 = [0.1_f32; 256];
    let mut output_f32 = [0.0_f32; 256];
    assert!(
        band.process_block_f32(&input_f32, &mut output_f32, None)
            .is_ok()
    );
    for &y in &output_f32 {
        assert!(y.is_finite());
    }
    let mut short_out = [0.0_f32; 128];
    assert_eq!(
        band.process_block_f32(&input_f32, &mut short_out, None),
        Err(DynamicEqError::BufferLengthMismatch)
    );
    let short_sc = [0.0_f32; 64];
    assert_eq!(
        band.process_block_f32(&input_f32, &mut output_f32, Some(&short_sc)),
        Err(DynamicEqError::SidechainLengthMismatch)
    );

    assert!(
        band.process_sample(f64::NAN, Some(f64::INFINITY))
            .is_finite()
    );
    assert!(
        band.process_sample(f64::NEG_INFINITY, Some(f64::NAN))
            .is_finite()
    );
    for i in 0..256 {
        assert!(
            band.process_sample(sine_sample(1_000.0, 48_000.0, i, 0.25), None)
                .is_finite()
        );
    }
}
