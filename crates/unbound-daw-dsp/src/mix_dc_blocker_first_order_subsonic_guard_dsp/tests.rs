use super::*;

#[test]
fn rejects_invalid_configurations_with_zh_messages() {
    let mut cfg = DcBlockerConfig::default();
    cfg.sample_rate_hz = 1_000.0;
    let err = FirstOrderDcBlockerDsp::new(cfg).err();
    assert_eq!(err, Some(DcBlockerError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(!e.message_zh().is_empty());
        assert_eq!(e.message_zh(), format!("{e}"));
    }

    let mut cfg = DcBlockerConfig::default();
    cfg.channels = 0;
    assert_eq!(
        FirstOrderDcBlockerDsp::new(cfg).err(),
        Some(DcBlockerError::InvalidChannelCount)
    );

    let mut cfg = DcBlockerConfig::default();
    cfg.cutoff_hz = 20_000.0;
    assert_eq!(
        FirstOrderDcBlockerDsp::new(cfg).err(),
        Some(DcBlockerError::InvalidCutoffHz)
    );

    let mut cfg = DcBlockerPreset::VinylRumbleGuard.config(48_000.0, 2);
    cfg.subsonic_hz = 1.0;
    assert_eq!(
        FirstOrderDcBlockerDsp::new(cfg).err(),
        Some(DcBlockerError::InvalidSubsonicHz)
    );

    let mut cfg = DcBlockerConfig::default();
    cfg.smoothing_ms = 500.0;
    assert_eq!(
        FirstOrderDcBlockerDsp::new(cfg).err(),
        Some(DcBlockerError::InvalidSmoothingMs)
    );
}

#[test]
fn labels_are_non_empty_simplified_chinese() {
    assert!(!DcBlockerGainMode::UnityAtNyquist.label_zh().is_empty());
    assert!(!DcBlockerGainMode::UnityDirect.label_zh().is_empty());
    assert!(!SubsonicGuardMode::Off.label_zh().is_empty());
    assert!(!SubsonicGuardMode::GentleFirstOrder.label_zh().is_empty());
    assert!(!SubsonicGuardMode::TightSubsonic.label_zh().is_empty());
    assert!(!BypassMode::Active.label_zh().is_empty());
    assert!(!BypassMode::SoftBypass.label_zh().is_empty());
    assert!(!BypassMode::HardBypass.label_zh().is_empty());
    assert!(!DcBlockerPreset::MasteringTransparent.label_zh().is_empty());
    assert!(!DcBlockerPreset::MixBusStandard.label_zh().is_empty());
    assert!(!DcBlockerPreset::VinylRumbleGuard.label_zh().is_empty());
    assert!(!DcBlockerPreset::LiveStageGuard.label_zh().is_empty());
    assert!(
        !DcBlockerError::InvalidPoleCoefficient
            .message_zh()
            .is_empty()
    );
    assert!(!DcBlockerError::BufferLengthMismatch.message_zh().is_empty());
    assert!(
        !DcBlockerError::ChannelIndexOutOfRange
            .message_zh()
            .is_empty()
    );
}

#[test]
fn removes_constant_dc_offset_completely() {
    let mut dsp =
        match FirstOrderDcBlockerDsp::from_preset(DcBlockerPreset::MixBusStandard, 48_000.0, 1) {
            Ok(d) => d,
            Err(_) => return assert!(false),
        };
    let mut last = 0.0;
    let mut i = 0;
    while i < 24_000 {
        last = match dsp.process_sample(0, 0.35) {
            Ok(v) => v,
            Err(_) => return assert!(false),
        };
        i += 1;
    }
    assert!(last.abs() < 1.0e-5, "last={last}");
    let est = match dsp.channel_dc_estimate(0) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert!((est - 0.35).abs() < 0.02, "est={est}");
    let tel = dsp.telemetry();
    assert_eq!(tel.processed_frames, 24_000);
    assert_eq!(tel.non_finite_input_count, 0);
    assert!(tel.peak_input_abs >= 0.35);
    assert!(tel.peak_removed_dc_abs > 0.30);
    assert!(tel.active_pole_r > 0.99 && tel.active_pole_r < 1.0);
    assert!(tel.subsonic_pole_r > 0.99 && tel.subsonic_pole_r < 1.0);
}

#[test]
fn preserves_midband_and_attenuates_subsonic() {
    let dsp =
        match FirstOrderDcBlockerDsp::from_preset(DcBlockerPreset::VinylRumbleGuard, 48_000.0, 2) {
            Ok(d) => d,
            Err(_) => return assert!(false),
        };
    let db_dc = dsp.magnitude_db_at(0.0);
    let db_5hz = dsp.magnitude_db_at(5.0);
    let db_1khz = dsp.magnitude_db_at(1_000.0);
    let db_nyq = dsp.magnitude_db_at(24_000.0);
    assert!(db_dc <= -179.0, "db_dc={db_dc}");
    assert!(db_5hz < -20.0, "db_5hz={db_5hz}");
    assert!(db_1khz.abs() < 0.05, "db_1khz={db_1khz}");
    assert!(db_nyq.abs() < 0.01, "db_nyq={db_nyq}");
    let phase_low = dsp.phase_shift_rad_at(10.0);
    let phase_high = dsp.phase_shift_rad_at(10_000.0);
    assert!(phase_low > phase_high);
}

#[test]
fn single_stage_mastering_preset_passes_1khz_flat() {
    let dsp = match FirstOrderDcBlockerDsp::from_preset(
        DcBlockerPreset::MasteringTransparent,
        96_000.0,
        2,
    ) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    assert_eq!(dsp.config().subsonic_mode, SubsonicGuardMode::Off);
    assert!(dsp.magnitude_db_at(1_000.0).abs() < 0.01);
    assert!(dsp.magnitude_db_at(20.0).abs() < 0.5);
    assert!(dsp.phase_shift_rad_at(1_000.0).abs() < 0.05);
}

#[test]
fn interleaved_block_and_frame_processing_match_channel_count() {
    let mut dsp =
        match FirstOrderDcBlockerDsp::from_preset(DcBlockerPreset::LiveStageGuard, 48_000.0, 2) {
            Ok(d) => d,
            Err(_) => return assert!(false),
        };
    let input = [0.5, -0.5, 0.5, -0.5, 0.5, -0.5, 0.5, -0.5];
    let mut output = [0.0; 8];
    let frames = match dsp.process_interleaved_block(&input, &mut output) {
        Ok(n) => n,
        Err(_) => return assert!(false),
    };
    assert_eq!(frames, 4);
    assert!(output[0] > 0.0 && output[1] < 0.0);
    assert!((output[0] + output[1]).abs() < 1.0e-12);

    let mut frame = [0.25, -0.25];
    assert!(dsp.process_frame(&mut frame).is_ok());
    assert_eq!(dsp.telemetry().processed_frames, 5);

    let bad = [0.0; 3];
    let mut bad_out = [0.0; 3];
    assert_eq!(
        dsp.process_interleaved_block(&bad, &mut bad_out).err(),
        Some(DcBlockerError::BufferLengthMismatch)
    );
    let mut bad_frame = [0.0; 1];
    assert_eq!(
        dsp.process_frame(&mut bad_frame).err(),
        Some(DcBlockerError::BufferLengthMismatch)
    );
    assert_eq!(
        dsp.process_sample(2, 0.0).err(),
        Some(DcBlockerError::ChannelIndexOutOfRange)
    );
    assert_eq!(
        dsp.channel_dc_estimate(2).err(),
        Some(DcBlockerError::ChannelIndexOutOfRange)
    );
}

#[test]
fn non_finite_inputs_are_sanitized_without_poisoning_state() {
    let mut dsp = match FirstOrderDcBlockerDsp::new(DcBlockerConfig::default()) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    let s1 = match dsp.process_sample(0, f64::NAN) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let s2 = match dsp.process_sample(0, f64::INFINITY) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let s3 = match dsp.process_sample(0, 0.25) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert!(s1.is_finite() && s2.is_finite() && s3.is_finite());
    assert_eq!(dsp.telemetry().non_finite_input_count, 2);
}

#[test]
fn bypass_modes_override_and_reset_work() {
    let mut dsp = match FirstOrderDcBlockerDsp::new(DcBlockerConfig {
        gain_mode: DcBlockerGainMode::UnityDirect,
        ..DcBlockerConfig::default()
    }) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    assert!(dsp.set_pole_override(0.0).is_err());
    assert!(dsp.set_pole_override(1.0).is_err());
    assert!(dsp.set_pole_override(0.995).is_ok());

    dsp.set_bypass_mode(BypassMode::HardBypass);
    let out = match dsp.process_sample(0, 0.42) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert!((out - 0.42).abs() < 1.0e-12);
    assert_eq!(dsp.telemetry().mix_gain, 0.0);

    dsp.set_bypass_mode(BypassMode::SoftBypass);
    let mut frame = [0.2, 0.2];
    assert!(dsp.process_frame(&mut frame).is_ok());

    dsp.reset();
    let tel = dsp.telemetry();
    assert_eq!(tel.processed_frames, 0);
    assert_eq!(tel.non_finite_input_count, 0);
    assert_eq!(tel.peak_input_abs, 0.0);
    assert_eq!(tel.peak_output_abs, 0.0);
    assert_eq!(tel.last_dc_estimate, 0.0);

    let mut new_cfg = DcBlockerPreset::MasteringTransparent.config(48_000.0, 2);
    new_cfg.bypass_mode = BypassMode::Active;
    assert!(dsp.set_config(new_cfg).is_ok());
    assert_eq!(dsp.config().cutoff_hz, 5.0);
}
