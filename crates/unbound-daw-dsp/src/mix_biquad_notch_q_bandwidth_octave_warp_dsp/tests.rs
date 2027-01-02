use super::*;

fn sine_at_freq(freq_hz: f64, sample_rate_hz: f64, idx: usize) -> f64 {
    sin_f64(TWO_PI * freq_hz * (idx as f64) / sample_rate_hz)
}

fn measure_steady_rms(
    filter: &mut NotchBiquad,
    freq_hz: f64,
    sr: f64,
    warmup: usize,
    measure: usize,
) -> f64 {
    filter.reset();
    let mut i = 0;
    while i < warmup {
        let _ = filter.process_sample(sine_at_freq(freq_hz, sr, i));
        i += 1;
    }
    let mut acc = 0.0;
    let mut j = 0;
    while j < measure {
        let x = sine_at_freq(freq_hz, sr, warmup + j);
        let y = match filter.process_sample(x) {
            Ok(v) => v,
            Err(_) => return f64::NAN,
        };
        acc += y * y;
        j += 1;
    }
    sqrt_f64(acc / (measure as f64))
}

#[test]
fn q_and_octave_bandwidth_roundtrip() {
    let qs = [0.5, 0.70710678, 1.41421356, 4.0, 12.0, 40.0];
    for q in qs {
        let bw_val = match q_to_octave_bandwidth(q) {
            Ok(v) => v,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let q_back = match octave_bandwidth_to_q(bw_val) {
            Ok(v) => v,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let err = abs_f64(q_back - q) / q;
        assert!(err < 1.0e-9);
    }
}

#[test]
fn notch_attenuates_center_and_preserves_dc_and_nyquist() {
    let p = match NotchParams::new(
        48_000.0,
        1_000.0,
        0.5,
        -120.0,
        WarpMode::BilinearPrewarped,
        DepthControlMode::AnalogPrototypeDepth,
    ) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let c = match design_notch_biquad(&p) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(c.is_stable());
    assert!(abs_f64(c.dc_gain() - 1.0) < 1.0e-12);
    assert!(abs_f64(c.nyquist_gain() - 1.0) < 1.0e-12);
    let center_db = match c.magnitude_db(1_000.0, 48_000.0) {
        Ok(v) => v,
        Err(_) => 0.0,
    };
    assert!(center_db < -100.0);
}

#[test]
fn analog_depth_control_matches_target_db() {
    let depths = [-3.0, -6.0, -12.0, -24.0, -36.0, 0.0];
    for depth in depths {
        let p = NotchParams {
            sample_rate_hz: 48_000.0,
            center_freq_hz: 2_500.0,
            octave_bandwidth: 0.75,
            depth_db: depth,
            warp_mode: WarpMode::BilinearPrewarped,
            depth_mode: DepthControlMode::AnalogPrototypeDepth,
        };
        let c = match design_notch_biquad(&p) {
            Ok(v) => v,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let measured = match c.magnitude_db(2_500.0, 48_000.0) {
            Ok(v) => v,
            Err(_) => 0.0,
        };
        assert!(abs_f64(measured - depth) < 1.0e-4);
    }
}

#[test]
fn all_depth_and_warp_modes_remain_stable_at_high_frequency() {
    let warps = [
        WarpMode::UnwarpedAnalog,
        WarpMode::BilinearPrewarped,
        WarpMode::HighFreqCompensated,
    ];
    let depths = [
        DepthControlMode::AnalogPrototypeDepth,
        DepthControlMode::CoefficientMix,
        DepthControlMode::ParallelWetDry,
    ];
    for warp in warps {
        for depth_mode in depths {
            let p = NotchParams {
                sample_rate_hz: 44_100.0,
                center_freq_hz: 16_000.0,
                octave_bandwidth: 1.0,
                depth_db: -18.0,
                warp_mode: warp,
                depth_mode,
            };
            let c = match design_notch_biquad(&p) {
                Ok(v) => v,
                Err(_) => {
                    assert!(false);
                    return;
                }
            };
            assert!(c.is_stable());
        }
    }
}

#[test]
fn prewarped_edges_match_half_power_band_width() {
    let p = NotchParams {
        sample_rate_hz: 48_000.0,
        center_freq_hz: 4_000.0,
        octave_bandwidth: 1.0,
        depth_db: -120.0,
        warp_mode: WarpMode::BilinearPrewarped,
        depth_mode: DepthControlMode::AnalogPrototypeDepth,
    };
    let m = match measure_response(&p) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(abs_f64(m.lower_edge_gain_db - (-3.0103)) < 0.25);
    assert!(abs_f64(m.upper_edge_gain_db - (-3.0103)) < 0.25);
    assert!(abs_f64(m.warped_bw_octaves - 1.0) < 1.0e-6);
}

#[test]
fn time_domain_biquad_rejects_center_tone_and_passes_far_tone() {
    let p = NotchParams {
        sample_rate_hz: 48_000.0,
        center_freq_hz: 1_000.0,
        octave_bandwidth: 0.5,
        depth_db: -120.0,
        warp_mode: WarpMode::BilinearPrewarped,
        depth_mode: DepthControlMode::AnalogPrototypeDepth,
    };
    let mut filter = match NotchBiquad::new(&p) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let rms_center = measure_steady_rms(&mut filter, 1_000.0, 48_000.0, 4_000, 2_000);
    let rms_far = measure_steady_rms(&mut filter, 100.0, 48_000.0, 4_000, 2_000);
    assert!(rms_center < 0.01);
    assert!(abs_f64(rms_far - core::f64::consts::FRAC_1_SQRT_2) < 0.05);
}

#[test]
fn stereo_smoothing_transitions_without_nan_and_checks_lengths() {
    let p1 = NotchParams {
        sample_rate_hz: 48_000.0,
        center_freq_hz: 800.0,
        octave_bandwidth: 0.5,
        depth_db: -12.0,
        warp_mode: WarpMode::BilinearPrewarped,
        depth_mode: DepthControlMode::AnalogPrototypeDepth,
    };
    let p2 = NotchParams {
        sample_rate_hz: 48_000.0,
        center_freq_hz: 3_200.0,
        octave_bandwidth: 0.5,
        depth_db: -24.0,
        warp_mode: WarpMode::BilinearPrewarped,
        depth_mode: DepthControlMode::AnalogPrototypeDepth,
    };
    let mut stereo = match StereoNotchProcessor::new(&p1, 10.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(stereo.set_target_params(&p2).is_ok());
    let mut left = [0.25; 64];
    let mut right = [-0.25; 64];
    assert!(
        stereo
            .process_stereo_in_place(&mut left, &mut right)
            .is_ok()
    );
    for s in left.iter().chain(right.iter()) {
        assert!(s.is_finite());
    }
    let mut short_right = [0.0; 16];
    let err = stereo.process_stereo_in_place(&mut left, &mut short_right);
    assert!(matches!(
        err,
        Err(NotchDspError::BufferLengthMismatch {
            left: 64,
            right: 16
        })
    ));
}

#[test]
fn cascaded_notch_multiplies_depth_in_db() {
    let p = NotchParams {
        sample_rate_hz: 48_000.0,
        center_freq_hz: 2_000.0,
        octave_bandwidth: 0.5,
        depth_db: -12.0,
        warp_mode: WarpMode::BilinearPrewarped,
        depth_mode: DepthControlMode::AnalogPrototypeDepth,
    };
    let cascade = match CascadedNotch::new(&p, 3) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let total_db = match cascade.magnitude_db(2_000.0, 48_000.0) {
        Ok(v) => v,
        Err(_) => 0.0,
    };
    assert!(abs_f64(total_db - (-36.0)) < 1.0e-3);
    assert!(CascadedNotch::new(&p, 0).is_err());
    assert!(CascadedNotch::new(&p, 5).is_err());
}

#[test]
fn error_messages_are_simplified_chinese_and_inputs_validated() {
    let err_sr = validate_sample_rate(100.0);
    assert!(matches!(err_sr, Err(NotchDspError::InvalidSampleRate(_))));
    if let Err(e) = err_sr {
        let msg = format!("{e}");
        assert!(msg.contains("采样率无效"));
    }
    let err_q = q_to_octave_bandwidth(0.0);
    assert!(matches!(err_q, Err(NotchDspError::InvalidQFactor(_))));
    if let Err(e) = err_q {
        let msg = format!("{e}");
        assert!(msg.contains("品质因数"));
    }
    let err_bw = octave_bandwidth_to_q(20.0);
    assert!(matches!(
        err_bw,
        Err(NotchDspError::InvalidOctaveBandwidth(_))
    ));
    let err_depth = NotchParams::new(
        48_000.0,
        1_000.0,
        0.5,
        6.0,
        WarpMode::BilinearPrewarped,
        DepthControlMode::AnalogPrototypeDepth,
    );
    assert!(matches!(err_depth, Err(NotchDspError::InvalidDepthDb(_))));
}
