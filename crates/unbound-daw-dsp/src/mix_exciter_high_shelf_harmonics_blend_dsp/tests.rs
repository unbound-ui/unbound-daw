use super::{
    ExciterError, ExciterMode, HighShelfExciterConfig, OversamplingFactor, ShelfSlopeMode,
    StereoHighShelfExciter, db_to_linear, linear_to_db, sin_cos_f64,
};

fn build_sine(buf: &mut [f64], freq_hz: f64, sample_rate: f64, amp: f64) {
    let step = 6.28318530717958647692 * freq_hz / sample_rate;
    for (i, sample) in buf.iter_mut().enumerate() {
        let (s, _) = sin_cos_f64(step * (i as f64));
        *sample = s * amp;
    }
}

fn measure_rms(buf: &[f64]) -> f64 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0;
    for &s in buf {
        sum += s * s;
    }
    (sum / (buf.len() as f64)).sqrt()
}

#[test]
fn config_validation_and_chinese_errors() {
    let ok = HighShelfExciterConfig::default();
    assert!(ok.validate().is_ok());

    let bad_sr = HighShelfExciterConfig {
        sample_rate: 4000.0,
        ..ok
    };
    assert_eq!(bad_sr.validate(), Err(ExciterError::InvalidSampleRate));
    assert_eq!(
        format!("{}", ExciterError::InvalidSampleRate),
        "采样率必须在 8000 Hz 至 384000 Hz 之间"
    );

    let bad_cutoff = HighShelfExciterConfig {
        cutoff_hz: 25000.0,
        ..ok
    };
    assert_eq!(bad_cutoff.validate(), Err(ExciterError::InvalidCutoffHz));

    let bad_gain = HighShelfExciterConfig {
        shelf_gain_db: 24.0,
        ..ok
    };
    assert_eq!(bad_gain.validate(), Err(ExciterError::InvalidShelfGainDb));

    let bad_q = HighShelfExciterConfig { shelf_q: 0.1, ..ok };
    assert_eq!(bad_q.validate(), Err(ExciterError::InvalidShelfQ));

    let bad_drive = HighShelfExciterConfig { drive: 1.5, ..ok };
    assert_eq!(bad_drive.validate(), Err(ExciterError::InvalidDrive));

    let bad_bal = HighShelfExciterConfig {
        even_odd_balance: -0.2,
        ..ok
    };
    assert_eq!(
        bad_bal.validate(),
        Err(ExciterError::InvalidHarmonicBalance)
    );

    let bad_mix = HighShelfExciterConfig {
        harmonic_blend: 1.2,
        ..ok
    };
    assert_eq!(bad_mix.validate(), Err(ExciterError::InvalidMix));

    let bad_trim = HighShelfExciterConfig {
        output_trim_db: -30.0,
        ..ok
    };
    assert_eq!(bad_trim.validate(), Err(ExciterError::InvalidOutputTrimDb));

    let bad_tilt = HighShelfExciterConfig {
        tilt_bias: 2.0,
        ..ok
    };
    assert_eq!(bad_tilt.validate(), Err(ExciterError::InvalidTiltBias));

    let bad_nan = HighShelfExciterConfig {
        drive: f64::NAN,
        ..ok
    };
    assert_eq!(bad_nan.validate(), Err(ExciterError::NonFiniteParameter));
}

#[test]
fn presets_and_bypass_behave_correctly() {
    let presets = [
        HighShelfExciterConfig::vocal_air(48000.0),
        HighShelfExciterConfig::master_sparkle(96000.0),
        HighShelfExciterConfig::drum_bus_sheen(44100.0),
        HighShelfExciterConfig::tube_brightness(48000.0),
    ];
    for p in presets {
        assert!(p.validate().is_ok());
        assert!(StereoHighShelfExciter::new(p).is_ok());
    }

    let cfg = HighShelfExciterConfig {
        bypass: true,
        ..HighShelfExciterConfig::default()
    };
    if let Ok(mut exc) = StereoHighShelfExciter::new(cfg) {
        let (l, r) = exc.process_frame(0.25, -0.5);
        assert_eq!(l, 0.25);
        assert_eq!(r, -0.5);
        assert_eq!(exc.metrics().processed_frames, 1);
    } else {
        assert!(false);
    }
}

#[test]
fn dry_mix_zero_preserves_input_closely() {
    let cfg = HighShelfExciterConfig {
        harmonic_blend: 0.0,
        output_trim_db: 0.0,
        oversampling: OversamplingFactor::X1,
        ..HighShelfExciterConfig::default()
    };
    if let Ok(mut exc) = StereoHighShelfExciter::new(cfg) {
        exc.snap_parameters();
        let mut buf = [0.0f64; 256];
        build_sine(&mut buf, 1000.0, 48000.0, 0.4);
        let input = buf;
        exc.process_block_mono(&mut buf);
        for (a, b) in input.iter().zip(buf.iter()) {
            assert!((a - b).abs() < 1e-6);
        }
    } else {
        assert!(false);
    }
}

#[test]
fn high_frequency_boosts_more_than_low_frequency() {
    let cfg = HighShelfExciterConfig {
        sample_rate: 48000.0,
        cutoff_hz: 5000.0,
        shelf_gain_db: 6.0,
        drive: 0.45,
        harmonic_blend: 1.0,
        auto_gain_compensate: true,
        oversampling: OversamplingFactor::X2,
        ..HighShelfExciterConfig::default()
    };
    let mut low = [0.0f64; 512];
    let mut high = [0.0f64; 512];
    build_sine(&mut low, 250.0, 48000.0, 0.25);
    build_sine(&mut high, 12000.0, 48000.0, 0.25);

    if let (Ok(mut exc_low), Ok(mut exc_high)) = (
        StereoHighShelfExciter::new(cfg),
        StereoHighShelfExciter::new(cfg),
    ) {
        exc_low.snap_parameters();
        exc_high.snap_parameters();
        exc_low.process_block_mono(&mut low);
        exc_high.process_block_mono(&mut high);
        let rms_low = measure_rms(&low[128..]);
        let rms_high = measure_rms(&high[128..]);
        assert!(rms_high > rms_low * 1.3);
    } else {
        assert!(false);
    }
}

#[test]
fn all_exciter_modes_and_oversampling_stay_finite_and_bounded() {
    let modes = [
        ExciterMode::Air,
        ExciterMode::Tube,
        ExciterMode::Tape,
        ExciterMode::Transformer,
        ExciterMode::SoftClip,
    ];
    let os_list = [
        OversamplingFactor::X1,
        OversamplingFactor::X2,
        OversamplingFactor::X4,
    ];
    for mode in modes {
        assert!(!mode.as_str().is_empty());
        assert!(!mode.display_name().is_empty());
        for os in os_list {
            let cfg = HighShelfExciterConfig {
                mode,
                oversampling: os,
                slope_mode: ShelfSlopeMode::Steep,
                drive: 0.9,
                harmonic_blend: 0.8,
                tilt_bias: 0.3,
                ..HighShelfExciterConfig::default()
            };
            if let Ok(mut exc) = StereoHighShelfExciter::new(cfg) {
                exc.snap_parameters();
                assert_eq!(exc.latency_samples(), os.latency_samples());
                let mut left = [0.0f64; 256];
                let mut right = [0.0f64; 256];
                build_sine(&mut left, 8000.0, 48000.0, 0.8);
                build_sine(&mut right, 10000.0, 48000.0, 0.8);
                let res = exc.process_block_stereo(&mut left, &mut right);
                assert!(res.is_ok());
                for (&l, &r) in left.iter().zip(right.iter()) {
                    assert!(l.is_finite() && l.abs() <= 4.0);
                    assert!(r.is_finite() && r.abs() <= 4.0);
                }
                let m = exc.metrics();
                assert_eq!(m.processed_frames, 256);
                assert!(m.rms_out > 0.0);
                assert!(m.harmonic_rms_est >= 0.0);
            } else {
                assert!(false);
            }
        }
    }
}

#[test]
fn stereo_mismatch_and_nan_sanitization() {
    if let Ok(mut exc) = StereoHighShelfExciter::new(HighShelfExciterConfig::default()) {
        let mut l = [0.1f64; 8];
        let mut r = [0.1f64; 4];
        assert_eq!(
            exc.process_block_stereo(&mut l, &mut r),
            Err(ExciterError::BufferLengthMismatch)
        );
        let (lo, ro) = exc.process_frame(f64::NAN, f64::INFINITY);
        assert!(lo.is_finite());
        assert!(ro.is_finite());
        exc.reset();
        assert_eq!(exc.metrics().processed_frames, 0);
    } else {
        assert!(false);
    }
}

#[test]
fn db_linear_roundtrip_and_zero_dc_offset_with_blocker() {
    let vals = [-24.0, -6.0, 0.0, 3.5, 12.0];
    for db in vals {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!((back - db).abs() < 1e-4);
    }

    let cfg = HighShelfExciterConfig {
        mode: ExciterMode::Tube,
        drive: 0.75,
        even_odd_balance: 0.1,
        tilt_bias: 0.6,
        harmonic_blend: 1.0,
        dc_block_enabled: true,
        ..HighShelfExciterConfig::default()
    };
    if let Ok(mut exc) = StereoHighShelfExciter::new(cfg) {
        exc.snap_parameters();
        let mut buf = [0.0f64; 2048];
        build_sine(&mut buf, 7000.0, 48000.0, 0.5);
        exc.process_block_mono(&mut buf);
        let tail = &buf[1024..];
        let mean: f64 = tail.iter().sum::<f64>() / (tail.len() as f64);
        assert!(mean.abs() < 0.05);
    } else {
        assert!(false);
    }
}
