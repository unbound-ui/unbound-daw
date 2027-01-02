use super::{
    BridgeRectMode, BridgeTopology, DiodeBridgeClipperDsp, DiodeBridgeConfig, DiodeBridgeError,
    DiodeBridgePreset, OversampleFactor, PI_F64,
};

fn test_sin(phase: f64) -> f64 {
    let mut x = phase;
    while x > PI_F64 {
        x -= 2.0 * PI_F64;
    }
    while x < -PI_F64 {
        x += 2.0 * PI_F64;
    }
    if x > 0.5 * PI_F64 {
        x = PI_F64 - x;
    } else if x < -0.5 * PI_F64 {
        x = -PI_F64 - x;
    }
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut k = 1;
    while k <= 7 {
        term *= -x2 / (((2 * k) * (2 * k + 1)) as f64);
        sum += term;
        k += 1;
    }
    sum
}

fn build_dsp(cfg: DiodeBridgeConfig) -> DiodeBridgeClipperDsp {
    match DiodeBridgeClipperDsp::new(48_000.0, cfg) {
        Ok(dsp) => dsp,
        Err(err) => {
            assert!(false, "初始化失败: {}", err);
            loop {}
        }
    }
}

#[test]
fn test_default_config_and_validation() {
    let cfg = DiodeBridgeConfig::default();
    assert_eq!(cfg.validate(), Ok(()));
    assert_eq!(cfg.topology, BridgeTopology::FullWaveSilicon);
    assert_eq!(cfg.oversample, OversampleFactor::X2);
    assert!(cfg.asymmetry_ratio() > 1.0);

    let mut bad_drive = cfg;
    bad_drive.drive_db = 99.0;
    assert_eq!(bad_drive.validate(), Err(DiodeBridgeError::InvalidDriveDb));

    let mut bad_pos = cfg;
    bad_pos.pos_threshold_v = 0.01;
    assert_eq!(
        bad_pos.validate(),
        Err(DiodeBridgeError::InvalidPositiveThreshold)
    );

    let mut bad_neg = cfg;
    bad_neg.neg_threshold_v = f64::NAN;
    assert_eq!(
        bad_neg.validate(),
        Err(DiodeBridgeError::InvalidNegativeThreshold)
    );

    let mut bad_mix = cfg;
    bad_mix.mix = 1.5;
    assert_eq!(bad_mix.validate(), Err(DiodeBridgeError::InvalidMix));

    let mut bad_dc = cfg;
    bad_dc.dc_block_hz = 2.0;
    assert_eq!(bad_dc.validate(), Err(DiodeBridgeError::InvalidDcBlockHz));

    let err_rate = DiodeBridgeClipperDsp::new(1000.0, cfg);
    assert_eq!(err_rate.err(), Some(DiodeBridgeError::InvalidSampleRate));
}

#[test]
fn test_chinese_labels_and_error_messages() {
    let topologies = [
        BridgeTopology::FullWaveSilicon,
        BridgeTopology::GermaniumSoft,
        BridgeTopology::SchottkyFast,
        BridgeTopology::LedHard,
        BridgeTopology::AsymmetricHybrid,
    ];
    for t in topologies {
        assert!(!t.label_zh().is_empty());
        let (vp, vn) = t.default_thresholds();
        assert!(vp > vn);
        assert!(t.default_knee_hardness() >= 0.25);
    }

    let modes = [
        BridgeRectMode::AsymmetricClip,
        BridgeRectMode::HalfWaveBlend,
        BridgeRectMode::FullWaveDoubler,
    ];
    for m in modes {
        assert!(!m.label_zh().is_empty());
    }

    let os_list = [
        OversampleFactor::X1,
        OversampleFactor::X2,
        OversampleFactor::X4,
    ];
    for os in os_list {
        assert!(!os.label_zh().is_empty());
        assert!(os.as_usize() >= 1);
    }

    let presets = [
        DiodeBridgePreset::WarmSiliconBus,
        DiodeBridgePreset::GermaniumMojo,
        DiodeBridgePreset::SchottkyTransient,
        DiodeBridgePreset::LedHardClip,
        DiodeBridgePreset::AsymmetricRectifier,
    ];
    for p in presets {
        assert!(!p.label_zh().is_empty());
        assert_eq!(p.config().validate(), Ok(()));
    }

    let msg = DiodeBridgeError::InvalidDriveDb.message_zh();
    assert!(msg.contains("输入驱动增益无效"));
}

#[test]
fn test_asymmetric_transfer_curve_properties() {
    let mut cfg = DiodeBridgeConfig::default();
    cfg.topology = BridgeTopology::AsymmetricHybrid;
    cfg.pos_threshold_v = 0.80;
    cfg.neg_threshold_v = 0.30;
    cfg.knee_hardness = 1.5;
    cfg.drive_db = 0.0;
    cfg.output_db = 0.0;
    cfg.asymmetry_bias = 0.0;
    cfg.rect_blend = 0.0;
    cfg.mix = 1.0;
    let dsp = build_dsp(cfg);

    let y_zero = dsp.static_transfer(0.0);
    assert!(y_zero.abs() < 1.0e-12);

    let y_pos = dsp.static_transfer(2.0);
    let y_neg = dsp.static_transfer(-2.0);
    assert!(y_pos > 0.0 && y_pos <= 0.801);
    assert!(y_neg < 0.0 && y_neg >= -0.301);
    assert!(y_pos.abs() > y_neg.abs() * 2.0);
}

#[test]
fn test_dc_blocker_removes_rectification_offset() {
    let mut cfg = DiodeBridgePreset::AsymmetricRectifier.config();
    cfg.dc_block_enabled = true;
    cfg.dc_block_hz = 25.0;
    cfg.mix = 1.0;
    let mut dsp = build_dsp(cfg);
    dsp.snap_parameters();

    let total = 48_000usize;
    let mut sum_tail = 0.0;
    let mut tail_count = 0usize;
    let freq = 220.0;
    for n in 0..total {
        let phase = 2.0 * PI_F64 * freq * (n as f64) / 48_000.0;
        let x = 0.65 * test_sin(phase);
        let y = dsp.process_mono_sample(x);
        assert!(y.is_finite());
        if n >= total / 2 {
            sum_tail += y;
            tail_count += 1;
        }
    }
    let dc_mean = sum_tail / tail_count as f64;
    assert!(dc_mean.abs() < 0.015, "残留直流偏移过大: {}", dc_mean);
    let tel = dsp.telemetry();
    assert_eq!(tel.processed_frames, total as u64);
    assert!(tel.pos_conduction_ratio > 0.0);
    assert!(tel.neg_conduction_ratio > 0.0);
}

#[test]
fn test_bypass_and_nan_sanitization() {
    let mut cfg = DiodeBridgeConfig::default();
    cfg.bypassed = true;
    let mut dsp = build_dsp(cfg);
    dsp.snap_parameters();

    let y = dsp.process_mono_sample(0.42);
    assert!((y - 0.42).abs() < 1.0e-12);

    let y_nan = dsp.process_mono_sample(f64::NAN);
    assert_eq!(y_nan, 0.0);
    let y_inf = dsp.process_mono_sample(f64::INFINITY);
    assert_eq!(y_inf, 0.0);
    assert_eq!(dsp.telemetry().sanitized_samples, 2);
}

#[test]
fn test_stereo_block_and_mismatch_error() {
    let mut dsp = build_dsp(DiodeBridgePreset::GermaniumMojo.config());
    dsp.snap_parameters();

    let mut left = [0.1f32, 0.4, -0.3, -0.8, 0.5, 0.0, -0.2, 0.7];
    let mut right = [0.1f32, 0.4, -0.3, -0.8, 0.5, 0.0, -0.2, 0.7];
    assert_eq!(dsp.process_stereo_block(&mut left, &mut right), Ok(()));
    for (l, r) in left.iter().zip(right.iter()) {
        assert!(l.is_finite());
        assert!(r.is_finite());
        assert!((*l - *r).abs() < 1.0e-6);
    }

    let mut short_r = [0.0f32; 4];
    assert_eq!(
        dsp.process_stereo_block(&mut left, &mut short_r),
        Err(DiodeBridgeError::BufferLengthMismatch)
    );
}

#[test]
fn test_oversampling_modes_and_reset() {
    let os_modes = [
        OversampleFactor::X1,
        OversampleFactor::X2,
        OversampleFactor::X4,
    ];
    for os in os_modes {
        let mut cfg = DiodeBridgePreset::SchottkyTransient.config();
        cfg.oversample = os;
        cfg.drive_db = 14.0;
        let mut dsp = build_dsp(cfg);
        dsp.snap_parameters();

        let mut peak = 0.0f64;
        for n in 0..1024 {
            let x = 0.8 * test_sin(2.0 * PI_F64 * 1000.0 * (n as f64) / 48_000.0);
            let y = dsp.process_mono_sample(x);
            assert!(y.is_finite());
            if y.abs() > peak {
                peak = y.abs();
            }
        }
        assert!(peak > 0.05 && peak < 1.5);
        dsp.reset();
        assert_eq!(dsp.telemetry().processed_frames, 0);
        assert_eq!(dsp.telemetry().input_peak, 0.0);
    }
}

#[test]
fn test_rect_mode_full_wave_doubler_increases_positive_energy() {
    let mut cfg = DiodeBridgeConfig::default();
    cfg.rect_mode = BridgeRectMode::FullWaveDoubler;
    cfg.rect_blend = 1.0;
    cfg.dc_block_enabled = false;
    cfg.drive_db = 6.0;
    cfg.mix = 1.0;
    let mut dsp = build_dsp(cfg);
    dsp.snap_parameters();

    let mut min_out = 1.0f64;
    for n in 0..512 {
        let x = 0.6 * test_sin(2.0 * PI_F64 * 440.0 * (n as f64) / 48_000.0);
        let y = dsp.process_mono_sample(x);
        if y < min_out {
            min_out = y;
        }
    }
    assert!(
        min_out >= -1.0e-3,
        "全波倍频模式不应产生明显负值: {}",
        min_out
    );
}
