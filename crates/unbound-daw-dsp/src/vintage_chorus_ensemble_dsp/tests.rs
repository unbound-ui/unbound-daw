use super::*;

fn build_default_dsp() -> Result<VintageChorusEnsembleDsp, ChorusError> {
    let cfg = ChorusConfig::default_with_rate(48000.0)?;
    VintageChorusEnsembleDsp::new(cfg)
}

#[test]
fn validates_config_and_chinese_errors() {
    let mut cfg = match ChorusConfig::default_with_rate(48000.0) {
        Ok(c) => c,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    cfg.sample_rate_hz = 1000.0;
    assert_eq!(cfg.validate(), Err(ChorusError::InvalidSampleRate));
    assert!(
        ChorusError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    cfg.sample_rate_hz = 48000.0;
    cfg.feedback = 0.99;
    assert_eq!(cfg.validate(), Err(ChorusError::InvalidFeedback));
    assert!(ChorusError::InvalidFeedback.message_zh().contains("反馈"));

    cfg.feedback = 0.2;
    cfg.depth_ms = f32::NAN;
    assert_eq!(cfg.validate(), Err(ChorusError::NonFiniteParameter));
    assert!(
        ChorusError::NonFiniteParameter
            .message_zh()
            .contains("非有限")
    );

    cfg.depth_ms = 8.0;
    cfg.base_delay_ms = 2.0;
    assert_eq!(cfg.validate(), Err(ChorusError::DelayExceedsBuffer));
}

#[test]
fn bypass_passes_through_and_sanitizes_non_finite() {
    let mut cfg = match ChorusConfig::default_with_rate(48000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.bypassed = true;
    let mut dsp = match VintageChorusEnsembleDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let (l, r) = dsp.process_frame(0.25, -0.5);
    assert!((l - 0.25).abs() < 1.0e-6);
    assert!((r + 0.5).abs() < 1.0e-6);

    let (sl, sr) = dsp.process_frame(f32::NAN, f32::INFINITY);
    assert_eq!(sl, 0.0);
    assert_eq!(sr, 0.0);
    let tel = dsp.telemetry();
    assert_eq!(tel.frames_processed, 2);
    assert_eq!(tel.sanitized_samples, 2);
}

#[test]
fn tri_ensemble_maintains_120_degree_phase_spacing() {
    let offsets = theoretical_phase_offsets_deg();
    assert_eq!(offsets, [0.0, 120.0, 240.0]);

    let mut dsp = match build_default_dsp() {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut idx = 0;
    while idx < 512 {
        let phase = (idx as f32) * 0.05;
        let x = sin_approx(phase) * 0.4;
        let (out_l, out_r) = dsp.process_frame(x, x);
        assert!(out_l.is_finite());
        assert!(out_r.is_finite());
        idx += 1;
    }
    let tel = dsp.telemetry();
    let d01 = wrap_phase(tel.slow_lfo_phases_rad[1] - tel.slow_lfo_phases_rad[0]);
    let d12 = wrap_phase(tel.slow_lfo_phases_rad[2] - tel.slow_lfo_phases_rad[1]);
    let expected = TAU / 3.0;
    assert!((d01 - expected).abs() < 1.0e-4);
    assert!((d12 - expected).abs() < 1.0e-4);
    assert!(tel.peak_wet_left > 0.01);
    assert!(tel.peak_wet_right > 0.01);
}

#[test]
fn block_processing_matches_all_modes_and_reset() {
    let modes = [
        EnsembleMode::TriEnsemble,
        EnsembleMode::WideDimension,
        EnsembleMode::DualVintage,
        EnsembleMode::VibratoOnly,
    ];
    let mut mode_idx = 0;
    while mode_idx < modes.len() {
        let mut cfg = match ChorusConfig::default_with_rate(48000.0) {
            Ok(c) => c,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        cfg.mode = modes[mode_idx];
        cfg.mix = 0.75;
        cfg.stereo_width = 1.0;
        let mut dsp = match VintageChorusEnsembleDsp::new(cfg) {
            Ok(d) => d,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert!(!cfg.mode.label_zh().is_empty());
        let mut left = [0.0f32; 600];
        let mut right = [0.0f32; 600];
        let mut i = 0;
        while i < left.len() {
            let s = sin_approx((i as f32) * 0.08) * 0.35;
            left[i] = s;
            right[i] = -s * 0.8;
            i += 1;
        }
        dsp.process_block(&mut left, &mut right);
        let mut j = 0;
        while j < left.len() {
            assert!(left[j].is_finite());
            assert!(right[j].is_finite());
            j += 1;
        }
        dsp.reset();
        let tel = dsp.telemetry();
        assert_eq!(tel.frames_processed, 0);
        assert_eq!(tel.peak_wet_left, 0.0);
        assert_eq!(tel.peak_wet_right, 0.0);
        mode_idx += 1;
    }
}

#[test]
fn stereo_width_zero_collapses_wet_image_to_mono() {
    let mut cfg = match ChorusConfig::default_with_rate(48000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.stereo_width = 0.0;
    cfg.mix = 1.0;
    cfg.smoothing_ms = 0.0;
    let mut dsp = match VintageChorusEnsembleDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut idx = 0;
    while idx < 500 {
        let s = sin_approx((idx as f32) * 0.06) * 0.5;
        let (out_l, out_r) = dsp.process_frame(s, s);
        assert!((out_l - out_r).abs() < 1.0e-5);
        idx += 1;
    }
}

#[test]
fn update_config_and_polarity_inversion_behave_deterministically() {
    let mut dsp = match build_default_dsp() {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut cfg = dsp.config();
    cfg.mix = 1.0;
    cfg.smoothing_ms = 0.0;
    cfg.invert_wet_polarity = false;
    assert_eq!(dsp.update_config(cfg), Ok(()));
    dsp.snap_smoothing();

    let mut pos_l = [0.0f32; 400];
    let mut pos_r = [0.0f32; 400];
    let mut i = 0;
    while i < 400 {
        pos_l[i] = 0.4;
        pos_r[i] = 0.4;
        i += 1;
    }
    dsp.process_block(&mut pos_l, &mut pos_r);

    dsp.reset();
    cfg.invert_wet_polarity = true;
    assert_eq!(dsp.update_config(cfg), Ok(()));
    dsp.snap_smoothing();
    let mut neg_l = [0.0f32; 400];
    let mut neg_r = [0.0f32; 400];
    let mut j = 0;
    while j < 400 {
        neg_l[j] = 0.4;
        neg_r[j] = 0.4;
        j += 1;
    }
    dsp.process_block(&mut neg_l, &mut neg_r);

    assert!((pos_l[399] + neg_l[399]).abs() < 1.0e-5);
    assert!((pos_r[399] + neg_r[399]).abs() < 1.0e-5);
}
