use super::{DynamicDeboomShelfConfig, DynamicDeboomShelfDsp, DynamicDeboomShelfError};

fn build_sine(sample_rate: f32, freq_hz: f32, amp: f32, phase: f32) -> f32 {
    let w = 2.0 * core::f32::consts::PI * freq_hz * phase / sample_rate;
    w.sin() * amp
}

fn compute_rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0_f64;
    for s in samples {
        let v = *s as f64;
        sum += v * v;
    }
    let mean = sum / (samples.len() as f64);
    mean.sqrt() as f32
}

#[test]
fn validates_config_and_reports_chinese_errors() {
    let mut cfg = DynamicDeboomShelfConfig::default();
    assert_eq!(cfg.validate(), Ok(()));

    cfg.sample_rate = 1_000.0;
    let err = cfg.validate().err();
    assert_eq!(err, Some(DynamicDeboomShelfError::InvalidSampleRate));
    if let Some(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("采样率"));
    }

    let mut cfg_freq = DynamicDeboomShelfConfig::default();
    cfg_freq.frequency_hz = 30_000.0;
    assert_eq!(
        cfg_freq.validate(),
        Err(DynamicDeboomShelfError::InvalidFrequency)
    );

    let mut cfg_ratio = DynamicDeboomShelfConfig::default();
    cfg_ratio.ratio = 0.5;
    assert_eq!(
        cfg_ratio.validate(),
        Err(DynamicDeboomShelfError::InvalidRatio)
    );

    let mut cfg_link = DynamicDeboomShelfConfig::default();
    cfg_link.stereo_link = 1.5;
    assert_eq!(
        cfg_link.validate(),
        Err(DynamicDeboomShelfError::InvalidStereoLink)
    );

    let mut cfg_mix = DynamicDeboomShelfConfig::default();
    cfg_mix.mix = -0.1;
    assert_eq!(cfg_mix.validate(), Err(DynamicDeboomShelfError::InvalidMix));
}

#[test]
fn suppresses_low_mid_boom_energy() {
    let sr = 48_000.0_f32;
    let cfg = DynamicDeboomShelfConfig {
        sample_rate: sr,
        frequency_hz: 160.0,
        q: 1.0,
        threshold_db: -24.0,
        ratio: 6.0,
        max_cut_db: 12.0,
        attack_ms: 3.0,
        release_ms: 80.0,
        stereo_link: 1.0,
        gain_smooth_ms: 2.0,
        mix: 1.0,
        output_trim_db: 0.0,
        bypass: false,
    };
    let mut dsp = match DynamicDeboomShelfDsp::new(cfg) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let len = 4_800_usize;
    let mut left = vec![0.0_f32; len];
    let mut right = vec![0.0_f32; len];
    let mut dry_tail = vec![0.0_f32; 1_200];

    for i in 0..len {
        let s = build_sine(sr, 160.0, 0.8, i as f32);
        left[i] = s;
        right[i] = s;
        if i >= len - 1_200 {
            dry_tail[i - (len - 1_200)] = s;
        }
    }

    let res = dsp.process_stereo(&mut left, &mut right);
    assert_eq!(res, Ok(()));

    let dry_rms = compute_rms(&dry_tail);
    let wet_rms = compute_rms(&left[len - 1_200..]);
    assert!(wet_rms < dry_rms * 0.7);
    assert!(dsp.telemetry().reduction_db_left > 1.0);
    assert!((dsp.telemetry().reduction_db_left - dsp.telemetry().reduction_db_right).abs() < 1e-4);
}

#[test]
fn stereo_link_controls_channel_coupling() {
    let sr = 48_000.0_f32;
    let mut cfg = DynamicDeboomShelfConfig {
        sample_rate: sr,
        frequency_hz: 150.0,
        q: 1.0,
        threshold_db: -24.0,
        ratio: 4.0,
        max_cut_db: 12.0,
        attack_ms: 2.0,
        release_ms: 60.0,
        stereo_link: 0.0,
        gain_smooth_ms: 2.0,
        mix: 1.0,
        output_trim_db: 0.0,
        bypass: false,
    };
    let mut unlinked = match DynamicDeboomShelfDsp::new(cfg) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    cfg.stereo_link = 1.0;
    let mut linked = match DynamicDeboomShelfDsp::new(cfg) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    for i in 0..3_000_usize {
        let loud = build_sine(sr, 150.0, 0.9, i as f32);
        let _ = unlinked.process_sample(loud, 0.0);
        let _ = linked.process_sample(loud, 0.0);
    }

    assert!(unlinked.telemetry().reduction_db_left > 1.0);
    assert!(unlinked.telemetry().reduction_db_right < 0.01);
    assert!(
        (linked.telemetry().reduction_db_left - linked.telemetry().reduction_db_right).abs() < 1e-4
    );
}

#[test]
fn flushes_denormals_and_trips_nan_breaker() {
    let mut dsp = match DynamicDeboomShelfDsp::default_for_sample_rate(48_000.0) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let (dl, dr) = dsp.process_sample(1.0e-35, -1.0e-35);
    assert_eq!(dl, 0.0);
    assert_eq!(dr, 0.0);
    assert_eq!(dsp.telemetry().fault_count, 0);

    let (nl, nr) = dsp.process_sample(f32::NAN, 0.25);
    assert_eq!(nl, 0.0);
    assert_eq!(nr, 0.0);
    assert_eq!(dsp.telemetry().fault_count, 1);
    assert!(dsp.telemetry().last_fault_tripped);

    let (il, ir) = dsp.process_sample(0.25, f32::INFINITY);
    assert_eq!(il, 0.0);
    assert_eq!(ir, 0.0);
    assert_eq!(dsp.telemetry().fault_count, 2);

    let (rl, rr) = dsp.process_sample(0.1, 0.1);
    assert!(rl.is_finite());
    assert!(rr.is_finite());
    assert!(!dsp.telemetry().last_fault_tripped);
}

#[test]
fn bypass_and_buffer_mismatch_behave_correctly() {
    let cfg = DynamicDeboomShelfConfig {
        bypass: true,
        ..DynamicDeboomShelfConfig::default()
    };
    let mut dsp = match DynamicDeboomShelfDsp::new(cfg) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let (out_l, out_r) = dsp.process_sample(0.42, -0.37);
    assert!((out_l - 0.42).abs() < 1e-6);
    assert!((out_r + 0.37).abs() < 1e-6);

    let mut left = [0.1_f32, 0.2, 0.3];
    let mut right = [0.1_f32, 0.2];
    assert_eq!(
        dsp.process_stereo(&mut left, &mut right),
        Err(DynamicDeboomShelfError::BufferLengthMismatch)
    );
}
