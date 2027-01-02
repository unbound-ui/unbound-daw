use super::*;

#[test]
fn default_config_is_valid() {
    let cfg = BrickwallClipperConfig::default();
    assert_eq!(cfg.validate(), Ok(()));
    let dsp = HardKneePeakBrickwallLookaheadClipperDsp::default_48k();
    assert_eq!(dsp.latency_samples(), 64);
    assert_eq!(dsp.telemetry().total_frames, 0);
}

#[test]
fn rejects_invalid_parameters_with_zh_messages() {
    let mut cfg = BrickwallClipperConfig::default();
    cfg.sample_rate_hz = 100.0;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidSampleRate));
    assert!(
        ClipperError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    cfg = BrickwallClipperConfig::default();
    cfg.drive_db = 30.0;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidDriveDb));

    cfg = BrickwallClipperConfig::default();
    cfg.ceiling_db = 1.0;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidCeilingDb));

    cfg = BrickwallClipperConfig::default();
    cfg.lookahead_samples = 600;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidLookaheadSamples));

    cfg = BrickwallClipperConfig::default();
    cfg.release_ms = 0.1;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidReleaseMs));

    cfg = BrickwallClipperConfig::default();
    cfg.stereo_link = 1.5;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidStereoLink));

    cfg = BrickwallClipperConfig::default();
    cfg.mix = -0.2;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidMix));

    cfg = BrickwallClipperConfig::default();
    cfg.output_trim_db = 20.0;
    assert_eq!(cfg.validate(), Err(ClipperError::InvalidOutputTrimDb));
}

#[test]
fn db_linear_roundtrip_is_accurate() {
    let values = [-24.0, -12.0, -6.0, -3.0, -0.1, 0.0, 6.0, 12.0, 24.0];
    for &db in &values {
        let lin = HardKneePeakBrickwallLookaheadClipperDsp::db_to_linear(db);
        let back = HardKneePeakBrickwallLookaheadClipperDsp::linear_to_db(lin);
        let diff = abs_f64(back - db);
        assert!(diff < 1.0e-6);
    }
    assert_eq!(
        HardKneePeakBrickwallLookaheadClipperDsp::db_to_linear(-240.0),
        0.0
    );
    assert_eq!(
        HardKneePeakBrickwallLookaheadClipperDsp::linear_to_db(0.0),
        -240.0
    );
}

#[test]
fn hard_clip_mode_strictly_caps_output() {
    let cfg = BrickwallClipperConfig {
        mode: ClipperMode::HardClip,
        ceiling_db: -6.0,
        drive_db: 6.0,
        lookahead_samples: 0,
        ..BrickwallClipperConfig::default()
    };
    let ceiling = db_to_linear(-6.0);
    let mut dsp = match HardKneePeakBrickwallLookaheadClipperDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut buf = [0.0, 0.25, 0.75, 1.5, -2.0, 0.9, -0.95];
    assert_eq!(dsp.process_mono_block(&mut buf), Ok(()));
    for &s in &buf {
        assert!(abs_f64(s) <= ceiling + 1.0e-12);
    }
    let tel = dsp.telemetry();
    assert!(tel.clipped_samples > 0);
    assert_eq!(tel.total_frames, buf.len() as u64);
}

#[test]
fn lookahead_brickwall_never_exceeds_ceiling_and_reports_gr() {
    let cfg = BrickwallClipperConfig {
        mode: ClipperMode::LookaheadBrickwall,
        ceiling_db: -3.0,
        drive_db: 6.0,
        lookahead_samples: 16,
        release_ms: 20.0,
        ..BrickwallClipperConfig::default()
    };
    let ceiling = db_to_linear(-3.0);
    let mut dsp = match HardKneePeakBrickwallLookaheadClipperDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut left = [0.0; 128];
    let mut right = [0.0; 128];
    left[40] = 1.2;
    right[40] = -1.1;
    assert_eq!(dsp.process_stereo_block(&mut left, &mut right), Ok(()));
    for i in 0..128 {
        assert!(abs_f64(left[i]) <= ceiling + 1.0e-12);
        assert!(abs_f64(right[i]) <= ceiling + 1.0e-12);
    }
    let tel = dsp.telemetry();
    assert!(tel.max_gain_reduction_db < -3.0);
    assert!(tel.output_peak_linear <= ceiling + 1.0e-12);
}

#[test]
fn hybrid_mode_caps_peaks_and_preserves_delay() {
    let cfg = BrickwallClipperConfig {
        mode: ClipperMode::HybridLookaheadClip,
        ceiling_db: -1.0,
        drive_db: 0.0,
        lookahead_samples: 8,
        ..BrickwallClipperConfig::default()
    };
    let ceiling = db_to_linear(-1.0);
    let mut dsp = match HardKneePeakBrickwallLookaheadClipperDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut input = [0.0; 32];
    let mut output = [0.0; 32];
    input[0] = 2.0;
    assert_eq!(dsp.process_mono_copy(&input, &mut output), Ok(()));
    for i in 0..8 {
        assert_eq!(output[i], 0.0);
    }
    assert!(abs_f64(output[8]) <= ceiling + 1.0e-12);
    assert!(output[8] > 0.0);
}

#[test]
fn stereo_link_attenuates_quiet_channel_when_linked() {
    let cfg_linked = BrickwallClipperConfig {
        mode: ClipperMode::LookaheadBrickwall,
        ceiling_db: -6.0,
        drive_db: 0.0,
        lookahead_samples: 4,
        stereo_link: 1.0,
        ..BrickwallClipperConfig::default()
    };
    let cfg_unlinked = BrickwallClipperConfig {
        stereo_link: 0.0,
        ..cfg_linked
    };
    let mut linked = match HardKneePeakBrickwallLookaheadClipperDsp::new(cfg_linked) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut unlinked = match HardKneePeakBrickwallLookaheadClipperDsp::new(cfg_unlinked) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut out_l_linked = 0.0;
    let mut out_r_linked = 0.0;
    let mut out_l_unlinked = 0.0;
    let mut out_r_unlinked = 0.0;
    for i in 0..10 {
        let l = if i == 2 { 1.0 } else { 0.0 };
        let r = if i == 2 { 0.2 } else { 0.0 };
        let (ll, rl) = linked.process_stereo_sample(l, r);
        let (lu, ru) = unlinked.process_stereo_sample(l, r);
        if i == 6 {
            out_l_linked = ll;
            out_r_linked = rl;
            out_l_unlinked = lu;
            out_r_unlinked = ru;
        }
    }
    assert!(abs_f64(out_r_linked) < abs_f64(out_r_unlinked));
    assert!(abs_f64(out_l_linked - out_l_unlinked) < 1.0e-12);
}

#[test]
fn non_finite_input_sanitized_or_rejected() {
    let mut dsp_sanitize = HardKneePeakBrickwallLookaheadClipperDsp::default_48k();
    let out = dsp_sanitize.process_mono_sample(f64::NAN);
    assert!(out.is_finite());
    assert_eq!(out, 0.0);

    let cfg_reject = BrickwallClipperConfig {
        reject_non_finite: true,
        ..BrickwallClipperConfig::default()
    };
    let mut dsp_reject = match HardKneePeakBrickwallLookaheadClipperDsp::new(cfg_reject) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut buf = [0.1, f64::INFINITY, 0.2];
    assert_eq!(
        dsp_reject.process_mono_block(&mut buf),
        Err(ClipperError::NonFiniteInput)
    );
}

#[test]
fn buffer_mismatch_returns_error() {
    let mut dsp = HardKneePeakBrickwallLookaheadClipperDsp::default_48k();
    let mut l = [0.0; 4];
    let mut r = [0.0; 3];
    assert_eq!(
        dsp.process_stereo_block(&mut l, &mut r),
        Err(ClipperError::BufferLengthMismatch)
    );
    let in_l = [0.0; 4];
    let in_r = [0.0; 4];
    let mut out_l = [0.0; 4];
    let mut out_r = [0.0; 2];
    assert_eq!(
        dsp.process_stereo_copy(&in_l, &in_r, &mut out_l, &mut out_r),
        Err(ClipperError::BufferLengthMismatch)
    );
    assert_eq!(
        dsp.flush_tail_stereo(&mut out_l, &mut out_r),
        Err(ClipperError::BufferLengthMismatch)
    );
}

#[test]
fn bypass_and_flush_tail_and_reset_work() {
    let cfg = BrickwallClipperConfig {
        lookahead_samples: 4,
        bypass: true,
        ..BrickwallClipperConfig::default()
    };
    let mut dsp = match HardKneePeakBrickwallLookaheadClipperDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let (y0, _) = dsp.process_stereo_sample(0.8, 0.8);
    assert_eq!(y0, 0.0);
    let mut tail_l = [0.0; 4];
    let mut tail_r = [0.0; 4];
    assert_eq!(dsp.flush_tail_stereo(&mut tail_l, &mut tail_r), Ok(4));
    assert_eq!(tail_l[3], 0.8);
    assert_eq!(tail_r[3], 0.8);

    dsp.reset();
    assert_eq!(dsp.telemetry().total_frames, 0);
    assert_eq!(dsp.telemetry().input_peak_linear, 0.0);
}

#[test]
fn with_lookahead_ms_clamps_to_max() {
    let cfg = BrickwallClipperConfig::default().with_lookahead_ms(50.0);
    assert_eq!(
        cfg.lookahead_samples,
        HardKneePeakBrickwallLookaheadClipperDsp::max_lookahead_samples()
    );
    let cfg2 = BrickwallClipperConfig::default().with_lookahead_ms(1.0);
    assert_eq!(cfg2.lookahead_samples, 48);
}

#[test]
fn display_and_mode_labels_are_chinese() {
    let err = ClipperError::BufferLengthMismatch;
    let text = format!("{err}");
    assert!(text.contains("缓冲区"));
    assert!(ClipperMode::HardClip.label_zh().contains("硬拐点"));
    assert!(
        ClipperMode::LookaheadBrickwall
            .label_zh()
            .contains("前瞻砖墙")
    );
    assert!(ClipperMode::HybridLookaheadClip.label_zh().contains("混合"));
}
