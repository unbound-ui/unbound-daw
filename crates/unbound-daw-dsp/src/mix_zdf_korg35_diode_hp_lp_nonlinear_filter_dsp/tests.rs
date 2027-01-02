use super::{
    FilterError, FilterMode, Korg35Config, Korg35Filter, Korg35StereoFilter, Oversampling, abs_f64,
    tan_positive_acute, tanh_f64,
};
use core::f64::consts::FRAC_PI_4;

fn make_filter(mode: FilterMode, cutoff_hz: f64, resonance: f64, drive: f64) -> Korg35Filter {
    let cfg = Korg35Config {
        sample_rate: 48_000.0,
        cutoff_hz,
        resonance,
        drive,
        mode,
        oversampling: Oversampling::Off,
        saturation_enabled: true,
    };
    match Korg35Filter::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            let fallback = Korg35Config {
                sample_rate: 48_000.0,
                cutoff_hz: 1_000.0,
                resonance: 0.0,
                drive: 0.0,
                mode,
                oversampling: Oversampling::Off,
                saturation_enabled: false,
            };
            match Korg35Filter::new(fallback) {
                Ok(f) => f,
                Err(_) => loop {},
            }
        }
    }
}

fn square_wave(idx: usize, half_period: usize) -> f64 {
    if (idx / half_period) % 2 == 0 {
        1.0
    } else {
        -1.0
    }
}

#[test]
fn config_validation_returns_chinese_errors() {
    assert_eq!(
        Korg35Config::new_default(100.0),
        Err(FilterError::InvalidSampleRate)
    );
    assert_eq!(
        FilterError::InvalidSampleRate.message_zh(),
        "采样率必须为有限数值且在 8000 Hz 至 384000 Hz 之间"
    );

    let bad_cutoff = Korg35Config {
        sample_rate: 48_000.0,
        cutoff_hz: 24_000.0,
        resonance: 0.5,
        drive: 1.0,
        mode: FilterMode::LowPass,
        oversampling: Oversampling::Off,
        saturation_enabled: true,
    };
    assert_eq!(bad_cutoff.validate(), Err(FilterError::InvalidCutoff));
    assert_eq!(
        FilterError::InvalidCutoff.message_zh(),
        "截止频率必须为有限数值且在 10 Hz 至奈奎斯特频率的 0.49 倍之间"
    );

    let bad_res = Korg35Config {
        cutoff_hz: 1_000.0,
        resonance: 2.5,
        ..bad_cutoff
    };
    assert_eq!(bad_res.validate(), Err(FilterError::InvalidResonance));

    let bad_drive = Korg35Config {
        resonance: 0.5,
        drive: -0.1,
        ..bad_res
    };
    assert_eq!(bad_drive.validate(), Err(FilterError::InvalidDrive));
}

#[test]
fn math_helpers_accuracy_and_symmetry() {
    let t45 = tan_positive_acute(FRAC_PI_4);
    assert!(abs_f64(t45 - 1.0) < 1.0e-12);
    assert!(abs_f64(tanh_f64(0.0)) < 1.0e-15);
    assert!(abs_f64(tanh_f64(1.25) + tanh_f64(-1.25)) < 1.0e-14);
    assert!(abs_f64(tanh_f64(25.0) - 1.0) < 1.0e-15);
    assert!(abs_f64(tanh_f64(-25.0) + 1.0) < 1.0e-15);
}

#[test]
fn lowpass_passes_dc_and_attenuates_nyquist() {
    let mut lp = make_filter(FilterMode::LowPass, 1_000.0, 0.0, 0.0);
    lp.set_saturation_enabled(false);
    let mut y = 0.0;
    for _ in 0..2_000 {
        y = lp.process_sample(1.0);
    }
    assert!(abs_f64(y - 1.0) < 1.0e-3);

    lp.reset();
    let mut max_hf = 0.0;
    for i in 0..512 {
        let x = if i % 2 == 0 { 1.0 } else { -1.0 };
        let o = lp.process_sample(x);
        if i > 256 {
            let ao = abs_f64(o);
            if ao > max_hf {
                max_hf = ao;
            }
        }
    }
    assert!(max_hf < 0.05);
}

#[test]
fn highpass_rejects_dc_and_passes_nyquist() {
    let mut hp = make_filter(FilterMode::HighPass, 2_000.0, 0.0, 0.0);
    hp.set_saturation_enabled(false);
    let mut y = 0.0;
    for _ in 0..2_000 {
        y = hp.process_sample(1.0);
    }
    assert!(abs_f64(y) < 1.0e-3);

    hp.reset();
    let mut max_hf = 0.0;
    for i in 0..512 {
        let x = if i % 2 == 0 { 1.0 } else { -1.0 };
        let o = hp.process_sample(x);
        if i > 256 {
            let ao = abs_f64(o);
            if ao > max_hf {
                max_hf = ao;
            }
        }
    }
    assert!(max_hf > 0.7);
}

#[test]
fn saturation_limits_high_drive_and_resonance() {
    let mut lp = make_filter(FilterMode::LowPass, 1_500.0, 1.95, 8.0);
    let mut peak = 0.0;
    for i in 0..2_048 {
        let x = 2.0 * square_wave(i, 16);
        let y = lp.process_sample(x);
        assert!(y.is_finite());
        let ay = abs_f64(y);
        if ay > peak {
            peak = ay;
        }
    }
    assert!(peak <= 1.05);

    let mut hp = make_filter(FilterMode::HighPass, 1_500.0, 1.95, 8.0);
    for i in 0..2_048 {
        let x = 2.0 * square_wave(i, 16);
        let y = hp.process_sample(x);
        assert!(y.is_finite());
        assert!(abs_f64(y) <= 2.5);
    }
}

#[test]
fn oversampling_x2_reduces_warp_and_remains_stable() {
    let mut off = make_filter(FilterMode::LowPass, 8_000.0, 1.2, 2.0);
    let mut x2 = make_filter(FilterMode::LowPass, 8_000.0, 1.2, 2.0);
    let _ = x2.set_oversampling(Oversampling::X2);

    let (g_off, _) = off.coefficients();
    let (g_x2, _) = x2.coefficients();
    assert!(g_x2 < g_off);

    for i in 0..1_024 {
        let x = 0.8 * square_wave(i, 6);
        let yo = off.process_sample(x);
        let yx = x2.process_sample(x);
        assert!(yo.is_finite());
        assert!(yx.is_finite());
    }
}

#[test]
fn block_mismatch_and_non_finite_sanitization() {
    let mut f = make_filter(FilterMode::LowPass, 1_000.0, 0.5, 1.0);
    let input = [0.1, 0.2, 0.3];
    let mut output = [0.0; 2];
    assert_eq!(
        f.process_block(&input, &mut output),
        Err(FilterError::BufferLengthMismatch)
    );

    let y_nan = f.process_sample(f64::NAN);
    let y_inf = f.process_sample(f64::INFINITY);
    assert!(y_nan.is_finite());
    assert!(y_inf.is_finite());
    for s in f.states() {
        assert!(s.is_finite());
    }
}

#[test]
fn stereo_filter_processes_matched_channels() {
    let cfg = Korg35Config {
        sample_rate: 48_000.0,
        cutoff_hz: 1_200.0,
        resonance: 0.7,
        drive: 1.5,
        mode: FilterMode::LowPass,
        oversampling: Oversampling::X2,
        saturation_enabled: true,
    };
    let mut stereo = match Korg35StereoFilter::new(cfg) {
        Ok(s) => s,
        Err(_) => loop {},
    };
    let mut left = [0.5, -0.3, 0.8, 0.0, -0.6, 0.4];
    let mut right = left;
    assert_eq!(stereo.process_block(&mut left, &mut right), Ok(()));
    for (l, r) in left.iter().zip(right.iter()) {
        assert!(abs_f64(*l - *r) < 1.0e-15);
    }

    let mut short = [0.0; 2];
    assert_eq!(
        stereo.process_block(&mut left, &mut short),
        Err(FilterError::BufferLengthMismatch)
    );
}
