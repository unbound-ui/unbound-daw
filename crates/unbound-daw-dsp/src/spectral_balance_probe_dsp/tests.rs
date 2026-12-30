use core::f32::consts::TAU;

use super::{
    DEFAULT_BALANCE_TOLERANCE_DB, DEFAULT_LOW_CROSSOVER_HZ, DEFAULT_MASKING_WARN_DB,
    DEFAULT_SIBILANCE_HIGH_HZ, DEFAULT_SIBILANCE_LOW_HZ, DEFAULT_SMOOTHING_COEFF, PROBE_BAND_COUNT,
    SpectralBalanceProbe, SpectralBalanceProbeConfig, compute_linear_crest_db,
    compute_phase_correlation, sanitize_audio_sample,
};

fn fill_sine(buf: &mut [f32], freq_hz: f32, sample_rate_hz: f32, amp: f32, phase_offset: f32) {
    let mut i = 0;
    while i < buf.len() {
        let t = (i as f32) / sample_rate_hz;
        buf[i] = amp * (TAU * freq_hz * t + phase_offset).sin();
        i += 1;
    }
}

#[test]
fn sanitize_handles_nan_inf_and_denormals() {
    let (v_nan, bad_nan) = sanitize_audio_sample(f32::NAN);
    assert_eq!(v_nan, 0.0);
    assert!(bad_nan);

    let (v_inf, bad_inf) = sanitize_audio_sample(f32::INFINITY);
    assert_eq!(v_inf, 0.0);
    assert!(bad_inf);

    let (v_ninf, bad_ninf) = sanitize_audio_sample(f32::NEG_INFINITY);
    assert_eq!(v_ninf, 0.0);
    assert!(bad_ninf);

    let (v_den, bad_den) = sanitize_audio_sample(1.0e-35_f32);
    assert_eq!(v_den, 0.0);
    assert!(bad_den);

    let (v_ok, bad_ok) = sanitize_audio_sample(0.25_f32);
    assert_eq!(v_ok, 0.25_f32);
    assert!(!bad_ok);

    let (v_zero, bad_zero) = sanitize_audio_sample(0.0_f32);
    assert_eq!(v_zero, 0.0);
    assert!(!bad_zero);
}

#[test]
fn crest_factor_matches_sine_wave_theory() {
    let mut probe = SpectralBalanceProbe::new(SpectralBalanceProbeConfig::default());
    let mut buf = [0.0_f32; 4096];
    fill_sine(&mut buf, 1000.0, 48_000.0, 0.5, 0.0);
    probe.process_stereo_block(&buf, &buf);
    let m = probe.snapshot();
    let expected_db = 20.0 * core::f32::consts::SQRT_2.log10();
    assert!((m.crest_factor_db - expected_db).abs() <= 0.1);
    assert!((compute_linear_crest_db(0.0, 0.0) - 0.0).abs() <= 1.0e-6);
}

#[test]
fn phase_correlation_helpers_and_clamp() {
    assert!((compute_phase_correlation(1.0, 1.0, 1.0) - 1.0).abs() <= 1.0e-6);
    assert!((compute_phase_correlation(1.0, 1.0, -1.0) + 1.0).abs() <= 1.0e-6);
    assert!((compute_phase_correlation(1.0, 1.0, 0.0)).abs() <= 1.0e-6);
    assert!((compute_phase_correlation(0.0, 0.0, 0.0)).abs() <= 1.0e-6);
    assert!((compute_phase_correlation(f32::NAN, 1.0, 1.0)).abs() <= 1.0e-6);
}

#[test]
fn low_end_in_phase_and_inverted_stereo_sine() {
    let cfg = SpectralBalanceProbeConfig {
        sample_rate_hz: 48_000,
        smoothing_coeff: 0.02,
        ..SpectralBalanceProbeConfig::default()
    };
    let mut probe = SpectralBalanceProbe::new(cfg);
    let mut l = [0.0_f32; 4096];
    let mut r = [0.0_f32; 4096];
    fill_sine(&mut l, 60.0, 48_000.0, 0.5, 0.0);
    fill_sine(&mut r, 60.0, 48_000.0, 0.5, 0.0);
    probe.process_stereo_block(&l, &r);
    assert!(probe.snapshot().low_band_correlation >= 0.99);

    probe.reset();
    let mut i = 0;
    while i < r.len() {
        r[i] = -l[i];
        i += 1;
    }
    probe.process_stereo_block(&l, &r);
    assert!(probe.snapshot().low_band_correlation <= -0.99);
}

#[test]
fn spectral_tilt_distinguishes_bass_from_treble() {
    let cfg = SpectralBalanceProbeConfig {
        smoothing_coeff: 0.02,
        ..SpectralBalanceProbeConfig::default()
    };
    let mut bass_probe = SpectralBalanceProbe::new(cfg);
    let mut treble_probe = SpectralBalanceProbe::new(cfg);
    let mut bass = [0.0_f32; 4096];
    let mut treble = [0.0_f32; 4096];
    fill_sine(&mut bass, 80.0, 48_000.0, 0.5, 0.0);
    fill_sine(&mut treble, 8000.0, 48_000.0, 0.5, 0.0);
    bass_probe.process_stereo_block(&bass, &bass);
    treble_probe.process_stereo_block(&treble, &treble);
    assert!(bass_probe.snapshot().spectral_tilt_db_per_oct < 0.0);
    assert!(treble_probe.snapshot().spectral_tilt_db_per_oct > 0.0);
}

#[test]
fn sibilance_ratio_detects_high_frequency_energy() {
    let cfg = SpectralBalanceProbeConfig {
        smoothing_coeff: 0.02,
        ..SpectralBalanceProbeConfig::default()
    };
    let mut sib_probe = SpectralBalanceProbe::new(cfg);
    let mut low_probe = SpectralBalanceProbe::new(cfg);
    let mut sib = [0.0_f32; 4096];
    let mut low = [0.0_f32; 4096];
    fill_sine(&mut sib, 7000.0, 48_000.0, 0.5, 0.0);
    fill_sine(&mut low, 250.0, 48_000.0, 0.5, 0.0);
    sib_probe.process_stereo_block(&sib, &sib);
    low_probe.process_stereo_block(&low, &low);
    assert!(
        sib_probe.snapshot().sibilance_ratio_db > low_probe.snapshot().sibilance_ratio_db + 15.0
    );
}

#[test]
fn masking_probe_detects_overlapping_frequency_bands() {
    let cfg = SpectralBalanceProbeConfig {
        smoothing_coeff: 0.03,
        ..SpectralBalanceProbeConfig::default()
    };
    let mut probe = SpectralBalanceProbe::new(cfg);
    let mut primary = [0.0_f32; 4096];
    let mut masker = [0.0_f32; 4096];
    fill_sine(&mut primary, 350.0, 48_000.0, 0.3, 0.0);
    fill_sine(&mut masker, 360.0, 48_000.0, 0.6, 0.2);
    probe.process_with_masker_block(&primary, &primary, &masker, &masker);
    let report = probe.masking_report();
    assert!(report.global_masking_index > 0.5);
    assert!(report.band_overlap_scores[3] > 0.5);
}

#[test]
fn masking_probe_stays_low_when_bands_are_separated() {
    let cfg = SpectralBalanceProbeConfig {
        smoothing_coeff: 0.03,
        ..SpectralBalanceProbeConfig::default()
    };
    let mut probe = SpectralBalanceProbe::new(cfg);
    let mut primary = [0.0_f32; 4096];
    let mut masker = [0.0_f32; 4096];
    fill_sine(&mut primary, 80.0, 48_000.0, 0.5, 0.0);
    fill_sine(&mut masker, 8000.0, 48_000.0, 0.5, 0.0);
    probe.process_with_masker_block(&primary, &primary, &masker, &masker);
    let report = probe.masking_report();
    assert!(report.global_masking_index < 0.25);
}

#[test]
fn resonance_prominence_identifies_midband_peak() {
    let cfg = SpectralBalanceProbeConfig {
        smoothing_coeff: 0.03,
        ..SpectralBalanceProbeConfig::default()
    };
    let mut probe = SpectralBalanceProbe::new(cfg);
    let mut sig = [0.0_f32; 4096];
    fill_sine(&mut sig, 1580.0, 48_000.0, 0.6, 0.0);
    probe.process_stereo_block(&sig, &sig);
    let m = probe.snapshot();
    assert!(m.max_resonance_prominence_db > 3.0);
    assert!((m.resonance_freq_hz - 1580.0).abs() <= 1.0);
}

#[test]
fn target_curve_and_balance_score_respond_to_deviation() {
    let mut probe = SpectralBalanceProbe::new(SpectralBalanceProbeConfig::default());
    let mut sig = [0.0_f32; 2048];
    fill_sine(&mut sig, 350.0, 48_000.0, 0.4, 0.0);
    probe.process_stereo_block(&sig, &sig);
    let m1 = probe.snapshot();
    probe.set_target_curve_db(m1.band_energies_db);
    let m2 = probe.snapshot();
    assert!(m2.balance_score >= 0.99);
    let mut i = 0;
    while i < PROBE_BAND_COUNT {
        assert!(m2.band_balance_deltas_db[i].abs() <= 1.0e-4);
        i += 1;
    }
}

#[test]
fn non_finite_injection_sanitizes_and_counts_exact() {
    let mut probe = SpectralBalanceProbe::new(SpectralBalanceProbeConfig::default());
    let left = [0.1_f32, f32::NAN, f32::INFINITY, 1.0e-34_f32, 0.2_f32];
    let right = [0.1_f32, 0.2_f32, f32::NEG_INFINITY, 0.0_f32, f32::NAN];
    probe.process_stereo_block(&left, &right);
    let m = probe.snapshot();
    assert_eq!(m.non_finite_sanitized_count, 5);
    assert!(m.spectral_tilt_db_per_oct.is_finite());
    assert!(m.low_mid_ratio_db.is_finite());
    assert!(m.masking_index.is_finite());
    assert!(m.crest_factor_db.is_finite());
    assert!(m.low_band_correlation.is_finite());
    assert!(m.sibilance_ratio_db.is_finite());
    assert!(m.max_resonance_prominence_db.is_finite());
    assert!(m.true_peak_dbfs.is_finite());
    assert!(m.rms_dbfs.is_finite());
    assert!(m.balance_score.is_finite());
}

#[test]
fn reset_restores_bit_identical_initial_state() {
    let cfg = SpectralBalanceProbeConfig::default();
    let fresh = SpectralBalanceProbe::new(cfg);
    let mut probe = SpectralBalanceProbe::new(cfg);
    let mut sig = [0.0_f32; 1024];
    fill_sine(&mut sig, 440.0, 48_000.0, 0.5, 0.0);
    probe.process_stereo_block(&sig, &sig);
    probe.reset();
    assert_eq!(probe.snapshot(), fresh.snapshot());
    assert_eq!(probe.masking_report(), fresh.masking_report());
}

#[test]
fn empty_and_mismatched_slice_lengths_are_safe() {
    let mut probe = SpectralBalanceProbe::new(SpectralBalanceProbeConfig::default());
    probe.process_stereo_block(&[], &[]);
    assert_eq!(probe.snapshot().processed_frames, 0);

    let l = [0.25_f32, 0.5_f32, 0.25_f32, 0.0_f32];
    let r = [0.25_f32, 0.5_f32];
    probe.process_stereo_block(&l, &r);
    assert_eq!(probe.snapshot().processed_frames, 2);

    probe.process_with_masker_block(&l, &r, &l, &[0.1_f32]);
    assert_eq!(probe.snapshot().processed_frames, 3);
}

#[test]
fn continuous_4096_blocks_remain_bounded_and_stable() {
    let mut probe = SpectralBalanceProbe::new(SpectralBalanceProbeConfig::default());
    let mut primary = [0.0_f32; 4096];
    let mut masker = [0.0_f32; 4096];
    fill_sine(&mut primary, 440.0, 48_000.0, 0.4, 0.0);
    fill_sine(&mut masker, 500.0, 48_000.0, 0.3, 0.5);
    let mut block = 0;
    while block < 16 {
        probe.process_with_masker_block(&primary, &primary, &masker, &masker);
        block += 1;
    }
    let m = probe.snapshot();
    assert_eq!(m.processed_frames, 16 * 4096);
    assert_eq!(m.non_finite_sanitized_count, 0);
    assert!(m.masking_index >= 0.0 && m.masking_index <= 1.0);
    assert!(m.balance_score >= 0.0 && m.balance_score <= 1.0);
    assert!(core::mem::size_of::<SpectralBalanceProbe>() < 8192);
}

#[test]
fn config_non_finite_parameters_fall_back_to_safe_defaults() {
    let values = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
    for v in values {
        let cfg = SpectralBalanceProbeConfig {
            sample_rate_hz: 48_000,
            low_crossover_hz: v,
            sibilance_low_hz: v,
            sibilance_high_hz: v,
            smoothing_coeff: v,
            masking_warn_db: v,
            balance_tolerance_db: v,
        };
        let mut probe = SpectralBalanceProbe::new(cfg);
        let safe = probe.config();
        assert_eq!(safe.low_crossover_hz, DEFAULT_LOW_CROSSOVER_HZ);
        assert_eq!(safe.sibilance_low_hz, DEFAULT_SIBILANCE_LOW_HZ);
        assert_eq!(safe.sibilance_high_hz, DEFAULT_SIBILANCE_HIGH_HZ);
        assert_eq!(safe.smoothing_coeff, DEFAULT_SMOOTHING_COEFF);
        assert_eq!(safe.masking_warn_db, DEFAULT_MASKING_WARN_DB);
        assert_eq!(safe.balance_tolerance_db, DEFAULT_BALANCE_TOLERANCE_DB);

        let mut buf = [0.0_f32; 512];
        fill_sine(&mut buf, 440.0, 48_000.0, 0.5, 0.0);
        probe.process_stereo_block(&buf, &buf);
        let m = probe.snapshot();
        assert!(m.low_band_correlation.is_finite());
        assert!(m.sibilance_ratio_db.is_finite());
        assert!(m.balance_score.is_finite());
    }

    let low_sr_cfg = SpectralBalanceProbeConfig {
        sample_rate_hz: 8_000,
        low_crossover_hz: f32::NAN,
        sibilance_low_hz: f32::NAN,
        sibilance_high_hz: f32::NAN,
        smoothing_coeff: f32::NAN,
        masking_warn_db: f32::NAN,
        balance_tolerance_db: f32::NAN,
    };
    let low_sr_safe = SpectralBalanceProbe::new(low_sr_cfg).config();
    assert!(low_sr_safe.low_crossover_hz.is_finite());
    assert!(low_sr_safe.sibilance_low_hz.is_finite());
    assert!(low_sr_safe.sibilance_high_hz.is_finite());
    assert!(low_sr_safe.sibilance_low_hz <= 8_000.0 * 0.42);
    assert!(low_sr_safe.sibilance_high_hz <= 8_000.0 * 0.46);
    assert!(low_sr_safe.sibilance_high_hz >= low_sr_safe.sibilance_low_hz + 200.0);
}

#[test]
fn config_finite_out_of_range_parameters_still_clamp() {
    let cfg = SpectralBalanceProbeConfig {
        sample_rate_hz: 48_000,
        low_crossover_hz: 1.0,
        sibilance_low_hz: 100.0,
        sibilance_high_hz: 100.0,
        smoothing_coeff: 0.0,
        ..SpectralBalanceProbeConfig::default()
    };
    let safe = SpectralBalanceProbe::new(cfg).config();
    assert_eq!(safe.low_crossover_hz, 20.0);
    assert_eq!(safe.sibilance_low_hz, 1000.0);
    assert_eq!(safe.sibilance_high_hz, 1200.0);
    assert_eq!(safe.smoothing_coeff, 1.0e-5);
}
