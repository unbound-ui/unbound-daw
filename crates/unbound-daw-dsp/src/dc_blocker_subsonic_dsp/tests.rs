use core::f64::consts::PI;

use super::{
    DcBlockerSubsonicProcessor, DcBlockerTopology, DcSubsonicConfig, DcSubsonicError, MAX_CHANNELS,
    SubsonicSlope,
};

#[test]
fn config_validation_and_chinese_errors() {
    assert_eq!(
        DcSubsonicConfig::default_for_sample_rate(4_000.0, 2),
        Err(DcSubsonicError::InvalidSampleRate)
    );
    assert_eq!(
        DcSubsonicConfig::default_for_sample_rate(f64::NAN, 2),
        Err(DcSubsonicError::InvalidSampleRate)
    );
    assert_eq!(
        DcSubsonicConfig::default_for_sample_rate(48_000.0, 0),
        Err(DcSubsonicError::InvalidChannelCount)
    );
    assert_eq!(
        DcSubsonicConfig::default_for_sample_rate(48_000.0, MAX_CHANNELS + 1),
        Err(DcSubsonicError::InvalidChannelCount)
    );
    let mut cfg = match DcSubsonicConfig::default_for_sample_rate(48_000.0, 2) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    cfg.dc_cutoff_hz = 0.2;
    assert_eq!(cfg.validate(), Err(DcSubsonicError::InvalidDcCutoff));
    cfg.dc_cutoff_hz = 5.0;
    cfg.subsonic_cutoff_hz = 200.0;
    assert_eq!(cfg.validate(), Err(DcSubsonicError::InvalidSubsonicCutoff));
    cfg.subsonic_cutoff_hz = 20.0;
    cfg.subsonic_q_scale = 3.0;
    assert_eq!(cfg.validate(), Err(DcSubsonicError::InvalidSubsonicQScale));
    cfg.subsonic_q_scale = 1.0;
    cfg.smoothing_ms = -1.0;
    assert_eq!(cfg.validate(), Err(DcSubsonicError::InvalidSmoothingMs));
    cfg.smoothing_ms = 10.0;
    cfg.dc_alert_threshold = 1.5;
    assert_eq!(
        cfg.validate(),
        Err(DcSubsonicError::InvalidDcAlertThreshold)
    );
    cfg.dc_alert_threshold = 0.02;
    cfg.output_ceiling = 0.0;
    assert_eq!(cfg.validate(), Err(DcSubsonicError::InvalidOutputCeiling));

    let msg = DcSubsonicError::InvalidSampleRate.to_string();
    assert!(msg.contains("采样率"));
    assert!(msg.contains("8000"));
}

#[test]
fn dc_offset_removed_and_alert_triggered() -> Result<(), DcSubsonicError> {
    let cfg = DcSubsonicConfig::input_console_default(48_000.0, 2)?;
    let mut proc = DcBlockerSubsonicProcessor::new(cfg)?;
    let mut last_l = 1.0;
    let mut last_r = -1.0;
    let mut frame = [0.25_f64, -0.18_f64];
    for _ in 0..96_000 {
        frame[0] = 0.25;
        frame[1] = -0.18;
        proc.process_frame_in_place(&mut frame)?;
        last_l = frame[0];
        last_r = frame[1];
    }
    assert!(last_l.abs() < 1.0e-5);
    assert!(last_r.abs() < 1.0e-5);
    let tel = proc.telemetry();
    assert!(tel.any_dc_alert);
    assert!(tel.channels[0].dc_alert);
    assert!(tel.channels[1].dc_alert);
    assert!((tel.channels[0].input_dc_estimate - 0.25).abs() < 0.02);
    assert!((tel.channels[1].input_dc_estimate + 0.18).abs() < 0.02);
    assert!(tel.max_output_dc_abs < 0.01);
    assert_eq!(tel.frames_processed, 96_000);
    Ok(())
}

#[test]
fn dc_topologies_remove_dc_and_preserve_midband() -> Result<(), DcSubsonicError> {
    let topologies = [
        DcBlockerTopology::OnePoleStandard,
        DcBlockerTopology::OnePoleMatched,
        DcBlockerTopology::BiquadHighPass,
    ];
    for topo in topologies {
        let mut cfg = DcSubsonicConfig::default_for_sample_rate(48_000.0, 1)?;
        cfg.dc_topology = topo;
        cfg.subsonic_slope = SubsonicSlope::Bypass;
        let mut proc = DcBlockerSubsonicProcessor::new(cfg)?;
        let mut dc_out = 1.0;
        for _ in 0..48_000 {
            dc_out = proc.process_sample(0, 0.5)?;
        }
        assert!(dc_out.abs() < 1.0e-4);
        assert!(proc.magnitude_response_db(1_000.0).abs() < 0.05);
    }
    Ok(())
}

#[test]
fn subsonic_slopes_attenuate_rumble_and_keep_passband() -> Result<(), DcSubsonicError> {
    let slopes = [
        SubsonicSlope::Db6PerOct,
        SubsonicSlope::Db12PerOct,
        SubsonicSlope::Db18PerOct,
        SubsonicSlope::Db24PerOct,
        SubsonicSlope::Db36PerOct,
        SubsonicSlope::Db48PerOct,
    ];
    let mut prev_db_at_5hz = 0.0_f64;
    for slope in slopes {
        let mut cfg = DcSubsonicConfig::default_for_sample_rate(48_000.0, 1)?;
        cfg.dc_topology = DcBlockerTopology::Bypass;
        cfg.subsonic_cutoff_hz = 30.0;
        cfg.subsonic_slope = slope;
        let proc = DcBlockerSubsonicProcessor::new(cfg)?;
        let db_at_5hz = proc.magnitude_response_db(5.0);
        let db_at_1khz = proc.magnitude_response_db(1_000.0);
        assert!(db_at_5hz < prev_db_at_5hz);
        assert!(db_at_1khz.abs() < 0.05);
        prev_db_at_5hz = db_at_5hz;
    }
    Ok(())
}

#[test]
fn presets_pass_validation_and_sine_passband_stays_unity() -> Result<(), DcSubsonicError> {
    let presets = [
        DcSubsonicConfig::input_console_default(48_000.0, 2)?,
        DcSubsonicConfig::vinyl_rumble_guard(44_100.0, 2)?,
        DcSubsonicConfig::subwoofer_protection(96_000.0, 6)?,
        DcSubsonicConfig::mastering_transparent(192_000.0, 2)?,
    ];
    for preset in presets {
        let proc = DcBlockerSubsonicProcessor::new(preset)?;
        assert!(proc.magnitude_response_db(1_000.0).abs() < 0.1);
    }

    let cfg = DcSubsonicConfig::mastering_transparent(48_000.0, 1)?;
    let mut proc = DcBlockerSubsonicProcessor::new(cfg)?;
    let freq = 1_000.0;
    let sr = 48_000.0;
    let mut in_sq = 0.0_f64;
    let mut out_sq = 0.0_f64;
    for i in 0..9_600 {
        let x = 0.5 * (2.0 * PI * freq * (i as f64) / sr).sin();
        let y = proc.process_sample(0, x)?;
        if i >= 4_800 {
            in_sq += x * x;
            out_sq += y * y;
        }
    }
    let ratio = (out_sq / in_sq).sqrt();
    assert!((ratio - 1.0).abs() < 0.005);
    Ok(())
}

#[test]
fn planar_and_interleaved_match_and_f32_path_works() -> Result<(), DcSubsonicError> {
    let cfg = DcSubsonicConfig::vinyl_rumble_guard(48_000.0, 2)?;
    let mut proc_planar = DcBlockerSubsonicProcessor::new(cfg)?;
    let mut proc_interleaved = DcBlockerSubsonicProcessor::new(cfg)?;
    let mut proc_f32 = DcBlockerSubsonicProcessor::new(cfg)?;

    let frames = 131_usize;
    let mut left = [0.0_f64; 131];
    let mut right = [0.0_f64; 131];
    let mut interleaved = [0.0_f64; 262];
    let mut interleaved_f32 = [0.0_f32; 262];
    let mut i = 0;
    while i < frames {
        let t = i as f64 / 48_000.0;
        let l = 0.12 + 0.4 * (2.0 * PI * 220.0 * t).sin();
        let r = -0.08 + 0.35 * (2.0 * PI * 440.0 * t).cos();
        left[i] = l;
        right[i] = r;
        interleaved[i * 2] = l;
        interleaved[i * 2 + 1] = r;
        interleaved_f32[i * 2] = l as f32;
        interleaved_f32[i * 2 + 1] = r as f32;
        i += 1;
    }

    let mut planes: [&mut [f64]; 2] = [&mut left, &mut right];
    proc_planar.process_planar_in_place(&mut planes)?;
    proc_interleaved.process_interleaved_in_place(&mut interleaved)?;
    proc_f32.process_interleaved_f32_in_place(&mut interleaved_f32)?;

    let mut max_diff_f64 = 0.0_f64;
    let mut max_diff_f32 = 0.0_f64;
    let mut idx = 0;
    while idx < frames {
        let dl = (left[idx] - interleaved[idx * 2]).abs();
        let dr = (right[idx] - interleaved[idx * 2 + 1]).abs();
        let dl32 = (left[idx] - interleaved_f32[idx * 2] as f64).abs();
        let dr32 = (right[idx] - interleaved_f32[idx * 2 + 1] as f64).abs();
        max_diff_f64 = max_diff_f64.max(dl).max(dr);
        max_diff_f32 = max_diff_f32.max(dl32).max(dr32);
        idx += 1;
    }
    assert!(max_diff_f64 < 1.0e-12);
    assert!(max_diff_f32 < 1.0e-5);
    Ok(())
}

#[test]
fn non_finite_denormal_and_ceiling_sanitized() -> Result<(), DcSubsonicError> {
    let mut cfg = DcSubsonicConfig::default_for_sample_rate(48_000.0, 1)?;
    cfg.output_ceiling = 4.0;
    let mut proc = DcBlockerSubsonicProcessor::new(cfg)?;
    let inputs = [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        1.0e-32,
        100.0,
        -50.0,
        0.0,
    ];
    for x in inputs {
        let y = proc.process_sample(0, x)?;
        assert!(y.is_finite());
        assert!(y.abs() <= 4.0);
    }
    let tel = proc.telemetry();
    assert!(tel.non_finite_sanitized >= 3);
    assert!(tel.denormal_flushed >= 1);
    assert!(tel.ceiling_clamped >= 2);
    Ok(())
}

#[test]
fn smooth_bypass_ramp_and_buffer_errors() -> Result<(), DcSubsonicError> {
    let mut cfg = DcSubsonicConfig::default_for_sample_rate(48_000.0, 2)?;
    cfg.smoothing_ms = 5.0;
    let mut proc = DcBlockerSubsonicProcessor::new(cfg)?;
    assert!(proc.is_settled());
    proc.set_bypass(true);
    assert!(!proc.is_settled());
    let mut buf = [0.5_f64; 480];
    proc.process_interleaved_in_place(&mut buf)?;
    assert!(proc.is_settled());
    let out = proc.process_sample(0, 0.25)?;
    assert!((out - 0.25).abs() < 1.0e-12);

    let mut bad_buf = [0.0_f64; 3];
    assert_eq!(
        proc.process_interleaved_in_place(&mut bad_buf),
        Err(DcSubsonicError::BufferLengthMismatch)
    );
    let mut bad_out = [0.0_f64; 2];
    let good_in = [0.0_f64; 4];
    assert_eq!(
        proc.process_interleaved(&good_in, &mut bad_out),
        Err(DcSubsonicError::BufferLengthMismatch)
    );
    assert_eq!(
        proc.channel_telemetry(2),
        Err(DcSubsonicError::InvalidChannelIndex)
    );
    assert_eq!(
        proc.process_sample(2, 0.0),
        Err(DcSubsonicError::InvalidChannelIndex)
    );
    Ok(())
}
