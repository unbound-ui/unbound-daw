use super::*;

fn assert_approx(actual: f64, target: f64, tol: f64) {
    assert!(
        (actual - target).abs() <= tol,
        "actual={} target={} tol={}",
        actual,
        target,
        tol
    );
}

fn default_pll_config() -> PllLoopConfig {
    PllLoopConfig {
        natural_freq_hz: 2.0,
        damping_ratio: 0.707,
        update_rate_hz: 100.0,
        lock_phase_threshold_us: 10.0,
        unlock_phase_threshold_us: 25.0,
        lock_freq_threshold_ppm: 50.0,
        unlock_freq_threshold_ppm: 120.0,
        lock_confirm_ticks: 3,
        unlock_confirm_ticks: 2,
        max_ratio_adjust_ppm: 500.0,
        holdover_timeout_ticks: 3,
    }
}

#[test]
fn wordclock_nominal_rates_and_pull_ratios() {
    let rates = [
        (44_100u32, WordClockNominalRate::Hz44100, 44_100u32, 1u8),
        (48_000, WordClockNominalRate::Hz48000, 48_000, 1),
        (88_200, WordClockNominalRate::Hz88200, 44_100, 2),
        (96_000, WordClockNominalRate::Hz96000, 48_000, 2),
        (176_400, WordClockNominalRate::Hz176400, 44_100, 4),
        (192_000, WordClockNominalRate::Hz192000, 48_000, 4),
    ];

    for (hz, variant, family, mult) in rates {
        let parsed = match WordClockNominalRate::from_hz(hz) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "{}", e);
                return;
            }
        };
        assert_eq!(parsed, variant);
        assert_eq!(parsed.hz(), hz);
        assert_eq!(parsed.base_family_hz(), family);
        assert_eq!(parsed.multiplier(), mult);
        assert_approx(parsed.period_ns(), 1_000_000_000.0 / f64::from(hz), 1e-6);
    }

    assert!(WordClockNominalRate::from_hz(32_000).is_err());

    assert_approx(PullRateMode::None.offset_ppm(), 0.0, 1e-9);
    assert_approx(
        PullRateMode::PullDown01Percent.effective_sample_rate_hz(WordClockNominalRate::Hz48000),
        47_952.047_952_047_95,
        1e-6,
    );
    assert_approx(PullRateMode::PullUp01Percent.offset_ppm(), 1000.0, 1e-6);
    assert_approx(
        PullRateMode::PullDown4Percent.effective_sample_rate_hz(WordClockNominalRate::Hz48000),
        46_080.0,
        1e-6,
    );
    assert_approx(
        PullRateMode::PullUp4Percent.effective_sample_rate_hz(WordClockNominalRate::Hz48000),
        50_000.0,
        1e-6,
    );
    assert_approx(
        PullRateMode::PullDown4And01Percent.ratio(),
        (24.0 / 25.0) * (1000.0 / 1001.0),
        1e-12,
    );
    assert_approx(
        PullRateMode::PullUp4AndDown01Percent.ratio(),
        (25.0 / 24.0) * (1000.0 / 1001.0),
        1e-12,
    );
}

#[test]
fn wordclock_config_validation_rejects_bad_values() {
    let valid = WordClockConfig {
        nominal_rate: WordClockNominalRate::Hz96000,
        pull_mode: PullRateMode::PullDown01Percent,
        termination_ohm: 75,
        max_allowed_drift_ppm: 50.0,
        max_allowed_jitter_rms_ps: 200.0,
        max_allowed_jitter_pp_ps: 1000.0,
    };
    assert!(valid.validate().is_ok());

    let mut bad_term = valid.clone();
    bad_term.termination_ohm = 110;
    assert!(bad_term.validate().is_err());

    let mut bad_drift = valid.clone();
    bad_drift.max_allowed_drift_ppm = 0.0;
    assert!(bad_drift.validate().is_err());

    let mut bad_rms = valid.clone();
    bad_rms.max_allowed_jitter_rms_ps = -1.0;
    assert!(bad_rms.validate().is_err());

    let mut bad_pp = valid;
    bad_pp.max_allowed_jitter_pp_ps = 100.0;
    assert!(bad_pp.validate().is_err());
}

#[test]
fn ltc_frame_rates_and_80bit_roundtrip_all_modes() {
    let modes = [
        (LtcFrameRate::Fps23976, 24u8, false),
        (LtcFrameRate::Fps24, 24, false),
        (LtcFrameRate::Fps25, 25, false),
        (LtcFrameRate::Fps2997Df, 30, true),
        (LtcFrameRate::Fps2997Ndf, 30, false),
        (LtcFrameRate::Fps30, 30, false),
    ];

    for (rate, nominal, drop_flag) in modes {
        assert_eq!(rate.nominal_fps(), nominal);
        assert_eq!(rate.is_drop_frame(), drop_flag);
        assert!(rate.frame_duration_us() > 30_000.0);
        assert_approx(rate.bit_rate_hz(), rate.exact_fps() * 80.0, 1e-6);

        let tc = LtcTimecode {
            hours: 12,
            minutes: 34,
            seconds: 56,
            frames: nominal - 1,
            frame_rate: rate,
            color_frame: true,
            binary_group_flags: 0b101,
            user_bits: [1, 2, 3, 4, 5, 6, 7, 15],
        };
        let encoded = match encode_ltc_frame80(&tc) {
            Ok(f) => f,
            Err(e) => {
                assert!(false, "{}", e);
                return;
            }
        };
        assert_eq!(detect_ltc_sync_word(&encoded), LtcSyncDirection::Forward);
        assert!(encoded.has_even_parity());
        let decoded = match decode_ltc_frame80(&encoded, rate) {
            Ok(d) => d,
            Err(e) => {
                assert!(false, "{}", e);
                return;
            }
        };
        assert_eq!(decoded, tc);
    }
}

#[test]
fn ltc_drop_frame_validation_and_total_frames_roundtrip() {
    let invalid_df = LtcTimecode {
        hours: 0,
        minutes: 1,
        seconds: 0,
        frames: 0,
        frame_rate: LtcFrameRate::Fps2997Df,
        color_frame: false,
        binary_group_flags: 0,
        user_bits: [0; 8],
    };
    assert!(matches!(
        invalid_df.validate(),
        Err(WordClockLtcError::InvalidDropFrameTimecode {
            minutes: 1,
            frames: 0
        })
    ));

    let valid_ten_min = LtcTimecode {
        hours: 0,
        minutes: 10,
        seconds: 0,
        frames: 0,
        frame_rate: LtcFrameRate::Fps2997Df,
        color_frame: false,
        binary_group_flags: 0,
        user_bits: [0; 8],
    };
    let total_10m = match valid_ten_min.to_total_frames() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(total_10m, 17_982);

    let restored = match LtcTimecode::from_total_frames(total_10m, LtcFrameRate::Fps2997Df) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(restored, valid_ten_min);

    let frame_after_drop = match LtcTimecode::from_total_frames(1800, LtcFrameRate::Fps2997Df) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(frame_after_drop.minutes, 1);
    assert_eq!(frame_after_drop.seconds, 0);
    assert_eq!(frame_after_drop.frames, 2);

    let ndf = match LtcTimecode::from_total_frames(1800, LtcFrameRate::Fps30) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(ndf.minutes, 1);
    assert_eq!(ndf.seconds, 0);
    assert_eq!(ndf.frames, 0);
    assert_eq!(ndf.to_total_frames(), Ok(1800));
    assert!(LtcTimecode::from_total_frames(10_000_000, LtcFrameRate::Fps30).is_err());
}

#[test]
fn ltc_sync_word_reverse_parity_and_corruption_checks() {
    let tc = LtcTimecode {
        hours: 1,
        minutes: 2,
        seconds: 3,
        frames: 4,
        frame_rate: LtcFrameRate::Fps25,
        color_frame: false,
        binary_group_flags: 3,
        user_bits: [0, 1, 2, 3, 4, 5, 6, 7],
    };
    let mut frame = match encode_ltc_frame80(&tc) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };

    assert!(decode_ltc_frame80(&frame, LtcFrameRate::Fps2997Df).is_err());

    let mut parity_broken = frame;
    let bit0 = parity_broken.get_bit(0);
    parity_broken.set_bit(0, !bit0);
    assert_eq!(
        decode_ltc_frame80(&parity_broken, LtcFrameRate::Fps25),
        Err(WordClockLtcError::LtcParityMismatch)
    );

    let rev_bytes = 0x3FFDu16.to_le_bytes();
    frame.bytes[8] = rev_bytes[0];
    frame.bytes[9] = rev_bytes[1];
    assert_eq!(detect_ltc_sync_word(&frame), LtcSyncDirection::Reverse);
    assert!(matches!(
        decode_ltc_frame80(&frame, LtcFrameRate::Fps25),
        Err(WordClockLtcError::InvalidLtcSyncWord(0x3FFD))
    ));

    frame.bytes[8] = 0xAA;
    frame.bytes[9] = 0x55;
    assert_eq!(detect_ltc_sync_word(&frame), LtcSyncDirection::Invalid);
}

#[test]
fn pll_gains_lock_unlock_holdover_and_fault_transitions() {
    let cfg = default_pll_config();
    let gains = match cfg.compute_second_order_gains() {
        Ok(g) => g,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_approx(gains.dt_sec, 0.01, 1e-9);
    assert!(gains.proportional_gain > 0.0);
    assert!(gains.integral_gain > 0.0);
    assert!(gains.noise_bandwidth_hz > 0.0);

    let mut pll = match SecondOrderPll::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(pll.state(), PllLockState::Unlocked);

    for _ in 0..3 {
        let out = match pll.step(PllPhaseSample {
            measured_time_us: 1000.0,
            reference_time_us: 1001.0,
            signal_present: true,
        }) {
            Ok(o) => o,
            Err(e) => {
                assert!(false, "{}", e);
                return;
            }
        };
        assert_approx(out.phase_error_us, 1.0, 1e-9);
    }
    assert_eq!(pll.state(), PllLockState::Locked);

    let hold_out = match pll.step(PllPhaseSample {
        measured_time_us: 0.0,
        reference_time_us: 0.0,
        signal_present: false,
    }) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(hold_out.state, PllLockState::Holdover);

    for _ in 0..3 {
        let _ = pll.step(PllPhaseSample {
            measured_time_us: 0.0,
            reference_time_us: 0.0,
            signal_present: false,
        });
    }
    assert_eq!(pll.state(), PllLockState::Fault);
    assert!(pll.state_transitions().len() >= 4);

    pll.reset();
    assert_eq!(pll.state(), PllLockState::Unlocked);
    assert_eq!(pll.state_transitions().len(), 1);

    for _ in 0..3 {
        let _ = pll.step(PllPhaseSample {
            measured_time_us: 500.0,
            reference_time_us: 500.5,
            signal_present: true,
        });
    }
    assert_eq!(pll.state(), PllLockState::Locked);

    for _ in 0..2 {
        let _ = pll.step(PllPhaseSample {
            measured_time_us: 500.0,
            reference_time_us: 600.0,
            signal_present: true,
        });
    }
    assert_eq!(pll.state(), PllLockState::Unlocked);
}

#[test]
fn drift_jitter_resample_clamp_and_validation_report() {
    let drift = match compute_clock_drift_ppm(48_000.0, 48_002.4) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_approx(drift, 50.0, 1e-6);

    let drift_samples = match compute_clock_drift_from_samples_ppm(48_000.0, 479_952, 10.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_approx(drift_samples, -100.0, 1e-6);

    let jitter = match evaluate_jitter_metrics(&[-100.0, 0.0, 100.0, 0.0]) {
        Ok(j) => j,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(jitter.sample_count, 4);
    assert_approx(jitter.mean_offset_ps, 0.0, 1e-9);
    assert_approx(jitter.rms_ps, (5000.0f64).sqrt(), 1e-6);
    assert_approx(jitter.rms_ns, jitter.rms_ps * 0.001, 1e-9);
    assert_approx(jitter.peak_to_peak_ps, 200.0, 1e-9);
    assert_approx(jitter.peak_to_peak_ns, 0.2, 1e-9);
    assert_approx(jitter.max_abs_ps, 100.0, 1e-9);

    let clamped = match clamp_resample_ratio_from_ppm(1200.0, 500.0) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert!(clamped.was_clamped);
    assert_approx(clamped.applied_ppm, 500.0, 1e-9);
    assert_approx(clamped.clamped_ratio, 1.0005, 1e-9);

    let cfg = WordClockConfig {
        nominal_rate: WordClockNominalRate::Hz48000,
        pull_mode: PullRateMode::None,
        termination_ohm: 75,
        max_allowed_drift_ppm: 50.0,
        max_allowed_jitter_rms_ps: 150.0,
        max_allowed_jitter_pp_ps: 500.0,
    };
    let ok_report = match run_deterministic_validation(
        &cfg,
        48_000.48,
        &[-50.0, 50.0, -25.0, 25.0],
        PllLockState::Locked,
        500.0,
    ) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert!(ok_report.passed);
    assert_eq!(ok_report.checked_items.len(), 5);
    assert_eq!(ok_report.nominal_rate_hz, 48_000);

    let fail_report = match run_deterministic_validation(
        &cfg,
        48_050.0,
        &[-400.0, 400.0],
        PllLockState::Unlocked,
        500.0,
    ) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert!(!fail_report.passed);
    assert!(fail_report.resample_ratio.was_clamped);
}

#[test]
fn error_messages_are_simplified_chinese_and_non_empty() {
    let errors = [
        WordClockLtcError::UnsupportedSampleRate(11_025),
        WordClockLtcError::InvalidWordClockConfig("测试配置错误".to_string()),
        WordClockLtcError::InvalidTimecodeField {
            field: "小时".to_string(),
            value: 25,
            max: 23,
        },
        WordClockLtcError::InvalidDropFrameTimecode {
            minutes: 3,
            frames: 1,
        },
        WordClockLtcError::InvalidUserBitNibble {
            index: 0,
            value: 16,
        },
        WordClockLtcError::InvalidBinaryGroupFlags(9),
        WordClockLtcError::InvalidLtcSyncWord(0x1234),
        WordClockLtcError::LtcParityMismatch,
        WordClockLtcError::DropFrameFlagMismatch,
        WordClockLtcError::TimecodeOverflow(9_999_999),
        WordClockLtcError::InvalidPllConfig("阻尼比非法".to_string()),
        WordClockLtcError::NonFiniteMeasurement("相位误差".to_string()),
        WordClockLtcError::InvalidNominalFrequency(-1.0),
        WordClockLtcError::InvalidElapsedDuration(0.0),
        WordClockLtcError::EmptyJitterSamples,
        WordClockLtcError::InvalidClampLimit(-5.0),
    ];

    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
