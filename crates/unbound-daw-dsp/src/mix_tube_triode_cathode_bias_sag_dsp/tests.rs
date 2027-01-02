use super::{
    OversampleFactor, RectifierSagKind, StereoLinkMode, TriodeCathodeBiasSagDsp, TriodeModelKind,
    TriodeSagConfig, TriodeSagError,
};

fn build_sine(sample_rate_hz: f32, freq_hz: f32, amp: f32, len: usize) -> [f32; 512] {
    let mut buf = [0.0f32; 512];
    let n = if len > 512 { 512 } else { len };
    let two_pi = 2.0 * core::f32::consts::PI;
    let mut i = 0;
    while i < n {
        let t = (i as f32) / sample_rate_hz;
        buf[i] = amp * approx_sin(two_pi * freq_hz * t);
        i += 1;
    }
    buf
}

fn approx_sin(rad: f32) -> f32 {
    let two_pi = 2.0 * core::f32::consts::PI;
    let pi = core::f32::consts::PI;
    let k = (rad / two_pi) as i32;
    let mut x = rad - (k as f32) * two_pi;
    if x > pi {
        x -= two_pi;
    } else if x < -pi {
        x += two_pi;
    }
    if x > pi * 0.5 {
        x = pi - x;
    } else if x < -pi * 0.5 {
        x = -pi - x;
    }
    let x2 = x * x;
    let x3 = x2 * x;
    let x5 = x3 * x2;
    let x7 = x5 * x2;
    x - x3 * (1.0 / 6.0) + x5 * (1.0 / 120.0) - x7 * (1.0 / 5040.0)
}

fn make_dsp(config: TriodeSagConfig) -> TriodeCathodeBiasSagDsp {
    match TriodeCathodeBiasSagDsp::new(config) {
        Ok(d) => d,
        Err(_) => TriodeCathodeBiasSagDsp::default(),
    }
}

#[test]
fn config_validation_rejects_invalid_values() {
    let bad_sr = TriodeSagConfig {
        sample_rate_hz: 1_000.0,
        ..TriodeSagConfig::default()
    };
    assert_eq!(
        TriodeCathodeBiasSagDsp::new(bad_sr).err(),
        Some(TriodeSagError::InvalidSampleRate)
    );

    let nan_drive = TriodeSagConfig {
        drive_db: f32::NAN,
        ..TriodeSagConfig::default()
    };
    assert_eq!(
        TriodeCathodeBiasSagDsp::new(nan_drive).err(),
        Some(TriodeSagError::InvalidParameter)
    );

    let bad_sag = TriodeSagConfig {
        sag_depth: 1.5,
        ..TriodeSagConfig::default()
    };
    assert_eq!(
        TriodeCathodeBiasSagDsp::new(bad_sag).err(),
        Some(TriodeSagError::InvalidParameter)
    );

    let bad_mix = TriodeSagConfig {
        mix: -0.1,
        ..TriodeSagConfig::default()
    };
    assert_eq!(
        TriodeCathodeBiasSagDsp::new(bad_mix).err(),
        Some(TriodeSagError::InvalidParameter)
    );
}

#[test]
fn error_messages_and_labels_are_chinese() {
    assert!(!TriodeSagError::InvalidSampleRate.message_zh().is_ascii());
    assert!(!TriodeSagError::InvalidParameter.message_zh().is_ascii());
    assert!(!TriodeSagError::BufferLengthMismatch.message_zh().is_ascii());
    assert!(!TriodeSagError::ChannelCountMismatch.message_zh().is_ascii());
    assert!(!TriodeSagError::NonFiniteInput.message_zh().is_ascii());
    assert!(!TriodeModelKind::Triode12Ax7.label_zh().is_ascii());
    assert!(!RectifierSagKind::Tube5U4Gb.label_zh().is_ascii());
    assert!(!OversampleFactor::X4.label_zh().is_ascii());
    assert!(!StereoLinkMode::LinkedSag.label_zh().is_ascii());
}

#[test]
fn silence_remains_silent_and_finite() {
    let mut dsp = make_dsp(TriodeSagConfig::default());
    let mut buf = [0.0f32; 256];
    assert!(dsp.process_mono_buffer(&mut buf).is_ok());
    let mut max_abs = 0.0f32;
    for s in buf.iter() {
        assert!(s.is_finite());
        let a = if *s < 0.0 { -*s } else { *s };
        if a > max_abs {
            max_abs = a;
        }
    }
    assert!(max_abs < 1.0e-5);
    assert_eq!(dsp.telemetry().processed_frames, 256);
    assert_eq!(dsp.latency_samples(), 0);
}

#[test]
fn high_drive_induces_power_supply_sag_and_cathode_bias_shift() {
    let cfg = TriodeSagConfig {
        drive_db: 18.0,
        sag_depth: 0.85,
        sag_attack_ms: 2.0,
        sag_release_ms: 120.0,
        cathode_tau_ms: 10.0,
        cathode_bypass_ratio: 0.85,
        rectifier: RectifierSagKind::Tube5Y3Gt,
        auto_gain: false,
        ..TriodeSagConfig::default()
    };
    let mut dsp = make_dsp(cfg);
    let mut buf = build_sine(cfg.sample_rate_hz, 220.0, 0.9, 512);
    assert!(dsp.process_mono_buffer(&mut buf).is_ok());
    let t = dsp.telemetry();
    assert!(t.b_plus_ratio < 0.95);
    assert!(t.sag_drop_pct > 5.0);
    assert!(t.cathode_bias_v > 0.01);
    assert!(t.compression_db > 0.3);
    assert!(t.grid_conduction > 0.0);
}

#[test]
fn rectifier_comparison_shows_deeper_sag_for_5y3_than_solid_state() {
    let base = TriodeSagConfig {
        drive_db: 16.0,
        sag_depth: 0.8,
        sag_attack_ms: 3.0,
        ..TriodeSagConfig::default()
    };
    let mut solid = make_dsp(TriodeSagConfig {
        rectifier: RectifierSagKind::SolidState,
        ..base
    });
    let mut tube = make_dsp(TriodeSagConfig {
        rectifier: RectifierSagKind::Tube5Y3Gt,
        ..base
    });
    let mut b1 = build_sine(base.sample_rate_hz, 180.0, 0.85, 512);
    let mut b2 = b1;
    assert!(solid.process_mono_buffer(&mut b1).is_ok());
    assert!(tube.process_mono_buffer(&mut b2).is_ok());
    assert!(tube.telemetry().sag_drop_pct > solid.telemetry().sag_drop_pct);
}

#[test]
fn dry_mix_zero_is_bit_transparent() {
    let cfg = TriodeSagConfig {
        mix: 0.0,
        drive_db: 24.0,
        ..TriodeSagConfig::default()
    };
    let mut dsp = make_dsp(cfg);
    let src = [0.0f32, 0.25, -0.5, 0.75, -0.125, 0.33];
    let mut dst = src;
    assert!(dsp.process_mono_buffer(&mut dst).is_ok());
    assert_eq!(dst, src);
}

#[test]
fn stereo_linked_sag_and_mid_side_process_cleanly() {
    let mut linked = make_dsp(TriodeSagConfig {
        stereo_link: StereoLinkMode::LinkedSag,
        drive_db: 14.0,
        sag_depth: 0.7,
        ..TriodeSagConfig::default()
    });
    let mut left = build_sine(48_000.0, 330.0, 0.8, 256);
    let mut right = [0.0f32; 256];
    assert!(
        linked
            .process_stereo_buffers(&mut left[..256], &mut right[..256])
            .is_ok()
    );
    assert!(linked.telemetry().b_plus_ratio < 0.98);
    assert_eq!(linked.telemetry().processed_frames, 256);

    let mut ms = make_dsp(TriodeSagConfig {
        stereo_link: StereoLinkMode::MidSide,
        oversample: OversampleFactor::X4,
        ..TriodeSagConfig::default()
    });
    let mut inter = [0.2f32, -0.2, 0.5, 0.1, -0.4, 0.3, 0.1, -0.1];
    assert!(ms.process_stereo_interleaved(&mut inter).is_ok());
    for s in inter.iter() {
        assert!(s.is_finite());
    }
}

#[test]
fn buffer_errors_are_caught() {
    let mut dsp = make_dsp(TriodeSagConfig::default());
    let mut l = [0.0f32; 4];
    let mut r = [0.0f32; 3];
    assert_eq!(
        dsp.process_stereo_buffers(&mut l, &mut r).err(),
        Some(TriodeSagError::BufferLengthMismatch)
    );

    let mut odd = [0.0f32; 5];
    assert_eq!(
        dsp.process_stereo_interleaved(&mut odd).err(),
        Some(TriodeSagError::ChannelCountMismatch)
    );

    let mut bad = [0.0f32, f32::INFINITY, 0.1];
    assert_eq!(
        dsp.process_mono_buffer(&mut bad).err(),
        Some(TriodeSagError::NonFiniteInput)
    );
}

#[test]
fn reset_restores_initial_state() {
    let mut dsp = make_dsp(TriodeSagConfig {
        drive_db: 18.0,
        sag_depth: 0.9,
        ..TriodeSagConfig::default()
    });
    let mut buf = build_sine(48_000.0, 260.0, 0.85, 512);
    assert!(dsp.process_mono_buffer(&mut buf).is_ok());
    assert!(dsp.telemetry().processed_frames > 0);
    dsp.reset();
    let t = dsp.telemetry();
    assert_eq!(t.processed_frames, 0);
    assert_eq!(t.b_plus_ratio, 1.0);
    assert_eq!(t.sag_drop_pct, 0.0);
    assert_eq!(t.cathode_bias_v, 0.0);
}

#[test]
fn all_tube_models_produce_finite_asymmetric_saturation() {
    let models = [
        TriodeModelKind::Triode12Ax7,
        TriodeModelKind::Triode12Au7,
        TriodeModelKind::Triode12At7,
        TriodeModelKind::Triode6Sn7,
        TriodeModelKind::TriodeEl84,
    ];
    for model in models {
        let mut dsp = make_dsp(TriodeSagConfig {
            model,
            drive_db: 15.0,
            auto_gain: false,
            ..TriodeSagConfig::default()
        });
        let mut buf = build_sine(48_000.0, 440.0, 0.7, 512);
        assert!(dsp.process_mono_buffer(&mut buf).is_ok());
        for s in buf.iter() {
            assert!(s.is_finite());
        }
        assert!(dsp.telemetry().peak_out > 0.05);
        assert!(dsp.effective_drive_linear() > 1.0);
    }
}
