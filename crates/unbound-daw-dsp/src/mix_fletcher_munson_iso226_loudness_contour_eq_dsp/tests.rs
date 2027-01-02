use super::*;
use core::fmt::Write;

struct StackString<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> StackString<N> {
    fn new() -> Self {
        Self {
            buf: [0u8; N],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        match core::str::from_utf8(&self.buf[..self.len]) {
            Ok(s) => s,
            Err(_) => "",
        }
    }
}

impl<const N: usize> Write for StackString<N> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        if self.len + bytes.len() > N {
            return Err(core::fmt::Error);
        }
        let mut i = 0usize;
        while i < bytes.len() {
            self.buf[self.len + i] = bytes[i];
            i += 1;
        }
        self.len += bytes.len();
        Ok(())
    }
}

fn format_error_zh(err: LoudnessEqError) -> StackString<128> {
    let mut out = StackString::<128>::new();
    let _ = write!(&mut out, "{err}");
    out
}

#[test]
fn core_math_accuracy_matches_reference_identities() {
    assert!(abs_f64(sqrt_f64(2.0) - 1.4142135623730951) < 1.0e-12);
    assert!(abs_f64(sqrt_f64(0.0)) < 1.0e-15);
    assert!(abs_f64(ln_f64(1.0)) < 1.0e-14);
    assert!(abs_f64(ln_f64(2.718281828459045) - 1.0) < 1.0e-12);
    assert!(abs_f64(exp_f64(0.0) - 1.0) < 1.0e-14);
    assert!(abs_f64(exp_f64(1.0) - 2.718281828459045) < 1.0e-12);
    assert!(abs_f64(exp_f64(ln_f64(42.5)) - 42.5) < 1.0e-10);
    assert!(abs_f64(log10_f64(1000.0) - 3.0) < 1.0e-12);
    assert!(abs_f64(pow10_f64(2.5) - 316.22776601683796) < 1.0e-9);
    assert!(abs_f64(pow_f64(2.0, 10.0) - 1024.0) < 1.0e-9);
    assert!(abs_f64(sin_f64(0.0)) < 1.0e-14);
    assert!(abs_f64(cos_f64(0.0) - 1.0) < 1.0e-14);
    assert!(abs_f64(sin_f64(HALF_PI_F64) - 1.0) < 1.0e-12);
    assert!(abs_f64(cos_f64(HALF_PI_F64 * 2.0) + 1.0) < 1.0e-12);
    assert!(abs_f64(tan_f64(HALF_PI_F64 * 0.5) - 1.0) < 1.0e-12);
    assert!(abs_f64(db_to_linear(20.0) - 10.0) < 1.0e-10);
    assert!(abs_f64(linear_to_db(0.1) + 20.0) < 1.0e-10);
}

#[test]
fn iso226_curve_1khz_identity_and_monotonic_phon() {
    let phon_levels = [20.0, 40.0, 60.0, 80.0, 90.0];
    let mut prev_50hz = -100.0;
    let mut idx = 0usize;
    while idx < phon_levels.len() {
        let phon = phon_levels[idx];
        let spl_1k =
            match iso226_equal_loudness_spl_db(1000.0, phon, ContourStandard::Iso226FreeField) {
                Ok(v) => v,
                Err(_) => {
                    assert!(false);
                    return;
                }
            };
        assert!(abs_f64(spl_1k - phon) < 0.15);
        let spl_50 =
            match iso226_equal_loudness_spl_db(50.0, phon, ContourStandard::Iso226FreeField) {
                Ok(v) => v,
                Err(_) => {
                    assert!(false);
                    return;
                }
            };
        assert!(spl_50 > spl_1k);
        assert!(spl_50 > prev_50hz);
        prev_50hz = spl_50;
        idx += 1;
    }
}

#[test]
fn differential_compensation_zero_at_reference_and_signs_match_psychoacoustics() {
    let freqs = sample_iso226_table_frequencies();
    let mut i = 0usize;
    while i < freqs.len() {
        let zero_diff = match compute_differential_compensation_db(
            freqs[i],
            83.0,
            83.0,
            ContourStandard::Iso226FreeField,
            1.0,
            18.0,
            12.0,
        ) {
            Ok(v) => v,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert!(abs_f64(zero_diff) < 1.0e-12);
        i += 1;
    }

    let low_vol_50hz = match compute_differential_compensation_db(
        50.0,
        83.0,
        55.0,
        ContourStandard::Iso226FreeField,
        1.0,
        24.0,
        24.0,
    ) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let low_vol_1k = match compute_differential_compensation_db(
        1000.0,
        83.0,
        55.0,
        ContourStandard::Iso226FreeField,
        1.0,
        24.0,
        24.0,
    ) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let low_vol_10k = match compute_differential_compensation_db(
        10000.0,
        83.0,
        55.0,
        ContourStandard::Iso226FreeField,
        1.0,
        24.0,
        24.0,
    ) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(low_vol_50hz > 6.0);
    assert!(abs_f64(low_vol_1k) < 1.0e-12);
    assert!(low_vol_10k > 1.0);

    let high_vol_50hz = match compute_differential_compensation_db(
        50.0,
        83.0,
        98.0,
        ContourStandard::Iso226FreeField,
        1.0,
        24.0,
        24.0,
    ) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(high_vol_50hz < -2.0);
}

#[test]
fn contour_standards_produce_distinct_curves_and_fingerprints() {
    let cfg_free = LoudnessContourConfig::from_preset(MonitorPreset::StudioNearfield83Spl, 48000.0);
    let mut cfg_fm = cfg_free;
    cfg_fm.standard = ContourStandard::FletcherMunsonClassic;
    let curve_free = match sample_compensation_curve(&cfg_free, 60.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let curve_fm = match sample_compensation_curve(&cfg_fm, 60.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let fp_free = compute_curve_fingerprint_fnv1a64(&curve_free);
    let fp_fm = compute_curve_fingerprint_fnv1a64(&curve_fm);
    assert_ne!(fp_free, fp_fm);

    let spl_ff = match iso226_equal_loudness_spl_db(4000.0, 65.0, ContourStandard::Iso226FreeField)
    {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let spl_df =
        match iso226_equal_loudness_spl_db(4000.0, 65.0, ContourStandard::Iso226DiffuseField) {
            Ok(v) => v,
            Err(_) => {
                assert!(false);
                return;
            }
        };
    assert!(spl_df < spl_ff);
}

#[test]
fn fitted_biquad_cascade_accurately_tracks_iso226_target() {
    let mut cfg = LoudnessContourConfig::from_preset(MonitorPreset::StudioNearfield83Spl, 48000.0);
    cfg.reference_spl_db = 83.0;
    cfg.current_monitor_spl_db = 60.0;
    cfg.compensation_amount = 1.0;
    let fitted = match fit_iso226_contour_eq(&cfg, 60.0) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(fitted.fit_rms_error_db < 1.35);
    assert!(fitted.fit_max_error_db < 3.0);
    assert!(fitted.low_band_net_db > 5.0);
    assert!(fitted.high_band_net_db > 0.5);
}

#[test]
fn sine_wave_steady_state_gain_matches_transfer_function() {
    let sr = 48000.0;
    let mut cfg = LoudnessContourConfig::from_preset(MonitorPreset::StudioNearfield83Spl, sr);
    cfg.reference_spl_db = 85.0;
    cfg.current_monitor_spl_db = 60.0;
    cfg.coeff_smoothing_ms = 0.0;
    cfg.headroom_mode = AutoHeadroomMode::LoudnessMatched1kHz;

    let test_freqs = [50.0, 1000.0, 10000.0];
    let mut f_idx = 0usize;
    while f_idx < test_freqs.len() {
        let freq = test_freqs[f_idx];
        let mut eq = match MonoLoudnessContourEq::new(cfg) {
            Ok(e) => e,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let expected_db = match eq.current_magnitude_response_db(freq) {
            Ok(v) => v,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let total_samples = 4800usize;
        let settle_samples = 2400usize;
        let mut in_sq = 0.0;
        let mut out_sq = 0.0;
        let mut n = 0usize;
        while n < total_samples {
            let phase = TWO_PI_F64 * freq * (n as f64) / sr;
            let x = 0.25 * sin_f64(phase);
            let y = eq.process_sample(x);
            if n >= settle_samples {
                in_sq += x * x;
                out_sq += y * y;
            }
            n += 1;
        }
        let measured_db = 10.0 * log10_f64(out_sq / in_sq);
        assert!(abs_f64(measured_db - expected_db) < 0.25);
        f_idx += 1;
    }
}

#[test]
fn dynamic_program_rms_mode_tracks_level_changes() {
    let sr = 48000.0;
    let mut cfg = LoudnessContourConfig::from_preset(MonitorPreset::BroadcastEbu79Spl, sr);
    cfg.monitoring_mode = MonitoringMode::DynamicProgramRms;
    cfg.reference_spl_db = 83.0;
    cfg.reference_dbfs_at_cal_spl = -20.0;
    cfg.detector_attack_ms = 10.0;
    cfg.detector_release_ms = 20.0;
    cfg.coeff_smoothing_ms = 5.0;
    cfg.compensation_amount = 1.0;

    let mut eq = match MonoLoudnessContourEq::new(cfg) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let quiet_amp = db_to_linear(-42.0);
    let mut i = 0usize;
    while i < 6000 {
        let s = quiet_amp * sin_f64(TWO_PI_F64 * 1000.0 * (i as f64) / sr);
        let _ = eq.process_sample(s);
        i += 1;
    }
    let quiet_tel = eq.telemetry();

    let loud_amp = db_to_linear(-10.0);
    let mut j = 0usize;
    while j < 6000 {
        let s = loud_amp * sin_f64(TWO_PI_F64 * 1000.0 * (j as f64) / sr);
        let _ = eq.process_sample(s);
        j += 1;
    }
    let loud_tel = eq.telemetry();

    assert!(quiet_tel.estimated_spl_db < 70.0);
    assert!(loud_tel.estimated_spl_db > 85.0);
    assert!(quiet_tel.low_band_net_db > loud_tel.low_band_net_db + 6.0);
}

#[test]
fn stereo_processor_bypass_dry_wet_and_peak_trim_behave_correctly() {
    let sr = 48000.0;
    let mut cfg = LoudnessContourConfig::from_preset(MonitorPreset::MasteringRoom85Spl, sr);
    cfg.headroom_mode = AutoHeadroomMode::PeakCurveTrim;
    cfg.coeff_smoothing_ms = 0.0;

    let mut stereo = match StereoLoudnessContourEq::new(cfg) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let tel = stereo.telemetry();
    assert!(tel.trim_gain_db <= 0.0);

    let mut left = [0.2; 64];
    let mut right = [-0.2; 64];
    let res = stereo.process_stereo_block_in_place(&mut left, &mut right);
    assert!(res.is_ok());
    assert_eq!(stereo.telemetry().processed_frames, 64);

    let mut short_right = [0.0; 32];
    let mismatch = stereo.process_stereo_block_in_place(&mut left, &mut short_right);
    assert_eq!(mismatch, Err(LoudnessEqError::MismatchedChannelLength));

    let mut mono_cfg = cfg;
    mono_cfg.bypass = true;
    let mut mono = match MonoLoudnessContourEq::new(mono_cfg) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let out = mono.process_sample(0.375);
    assert!(abs_f64(out - 0.375) < 1.0e-12);
    mono.set_bypass(false);
    let _ = mono.process_sample(0.375);
}

#[test]
fn non_finite_inputs_are_sanitized_and_strict_mode_rejects_them() {
    let cfg = LoudnessContourConfig::default();
    let mut eq = match MonoLoudnessContourEq::new(cfg) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut buf = [0.1, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.1];
    let strict_err = eq.process_block_strict(&mut buf);
    assert_eq!(strict_err, Err(LoudnessEqError::NonFiniteAudioInput));

    eq.process_block_in_place(&mut buf);
    let mut idx = 0usize;
    while idx < buf.len() {
        assert!(buf[idx].is_finite());
        idx += 1;
    }
    assert_eq!(eq.telemetry().sanitized_non_finite_count, 3);
    assert_eq!(eq.telemetry().processed_frames, 5);
}

#[test]
fn all_validation_errors_report_simplified_chinese_messages() {
    let base = LoudnessContourConfig::default();

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 4000.0;
    assert_eq!(bad_sr.validate(), Err(LoudnessEqError::InvalidSampleRate));
    assert!(
        format_error_zh(LoudnessEqError::InvalidSampleRate)
            .as_str()
            .contains("采样率")
    );

    let mut bad_ref = base;
    bad_ref.reference_spl_db = 125.0;
    assert_eq!(
        bad_ref.validate(),
        Err(LoudnessEqError::InvalidReferenceSpl)
    );
    assert!(
        format_error_zh(LoudnessEqError::InvalidReferenceSpl)
            .as_str()
            .contains("参考监听声压级")
    );

    let mut bad_cur = base;
    bad_cur.current_monitor_spl_db = 10.0;
    assert_eq!(bad_cur.validate(), Err(LoudnessEqError::InvalidCurrentSpl));
    assert!(
        format_error_zh(LoudnessEqError::InvalidCurrentSpl)
            .as_str()
            .contains("当前监听声压级")
    );

    let mut bad_amt = base;
    bad_amt.compensation_amount = 1.5;
    assert_eq!(
        bad_amt.validate(),
        Err(LoudnessEqError::InvalidCompensationAmount)
    );
    assert!(
        format_error_zh(LoudnessEqError::InvalidCompensationAmount)
            .as_str()
            .contains("补偿深度")
    );

    let mut bad_boost = base;
    bad_boost.max_boost_db = -1.0;
    assert_eq!(
        bad_boost.validate(),
        Err(LoudnessEqError::InvalidBoostLimit)
    );

    let mut bad_cut = base;
    bad_cut.max_cut_db = 30.0;
    assert_eq!(bad_cut.validate(), Err(LoudnessEqError::InvalidCutLimit));

    let mut bad_att = base;
    bad_att.detector_attack_ms = 0.1;
    assert_eq!(bad_att.validate(), Err(LoudnessEqError::InvalidAttackMs));

    let mut bad_rel = base;
    bad_rel.detector_release_ms = 1.0;
    assert_eq!(bad_rel.validate(), Err(LoudnessEqError::InvalidReleaseMs));

    let mut bad_sm = base;
    bad_sm.coeff_smoothing_ms = -5.0;
    assert_eq!(bad_sm.validate(), Err(LoudnessEqError::InvalidSmoothingMs));

    let mut bad_mix = base;
    bad_mix.dry_wet_mix = 2.0;
    assert_eq!(bad_mix.validate(), Err(LoudnessEqError::InvalidDryWetMix));

    let mut bad_cal = base;
    bad_cal.reference_dbfs_at_cal_spl = 3.0;
    assert_eq!(
        bad_cal.validate(),
        Err(LoudnessEqError::InvalidCalibrationDbfs)
    );

    let mut bad_w = base;
    bad_w.hybrid_program_weight = -0.1;
    assert_eq!(bad_w.validate(), Err(LoudnessEqError::InvalidHybridWeight));

    let mut bad_sub = base;
    bad_sub.subsonic_cutoff_hz = 120.0;
    assert_eq!(
        bad_sub.validate(),
        Err(LoudnessEqError::InvalidSubsonicCutoff)
    );

    assert_eq!(
        iso226_equal_loudness_spl_db(5.0, 60.0, ContourStandard::Iso226FreeField),
        Err(LoudnessEqError::InvalidFrequencyQuery)
    );
    assert_eq!(
        iso226_equal_loudness_spl_db(1000.0, 120.0, ContourStandard::Iso226FreeField),
        Err(LoudnessEqError::InvalidPhonLevel)
    );
}

#[test]
fn presets_and_sample_rate_reconfiguration_stay_stable() {
    let presets = [
        MonitorPreset::StudioNearfield83Spl,
        MonitorPreset::MasteringRoom85Spl,
        MonitorPreset::LateNightLowVolume60Spl,
        MonitorPreset::BroadcastEbu79Spl,
        MonitorPreset::HeadphoneDiffuseField,
        MonitorPreset::VintageWarmLoudness,
    ];
    let rates = [44100.0, 48000.0, 96000.0, 192000.0];
    let mut p_idx = 0usize;
    while p_idx < presets.len() {
        let mut eq = match MonoLoudnessContourEq::new(LoudnessContourConfig::from_preset(
            presets[p_idx],
            44100.0,
        )) {
            Ok(e) => e,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let mut r_idx = 0usize;
        while r_idx < rates.len() {
            let mut next = eq.config();
            next.sample_rate_hz = rates[r_idx];
            assert!(eq.update_config(next).is_ok());
            assert!(eq.set_current_monitor_spl(64.0).is_ok());
            assert!(eq.set_compensation_amount(0.85).is_ok());
            let mut n = 0usize;
            while n < 128 {
                let y =
                    eq.process_sample(0.1 * sin_f64(TWO_PI_F64 * 80.0 * (n as f64) / rates[r_idx]));
                assert!(y.is_finite());
                assert!(abs_f64(y) < 10.0);
                n += 1;
            }
            eq.reset();
            r_idx += 1;
        }
        p_idx += 1;
    }
}
