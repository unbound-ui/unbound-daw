#[path = "../../unbound-daw-dsp/src/spectral_balance_probe_dsp"]
mod spectral_balance_probe_dsp {
    pub mod bands;
    pub mod probe;
    pub mod sanitize;
}

use core::f32::consts::{SQRT_2, TAU};

use spectral_balance_probe_dsp::bands::{
    BiquadFilter, DEFAULT_PINK_TARGET_DB, EightBandFilterbank, LinkwitzRiley4,
    PROBE_BAND_CENTERS_HZ, PROBE_BAND_COUNT, compute_band_masking_ratios, compute_low_mid_ratio_db,
    compute_resonance_prominence, compute_spectral_tilt_db_per_oct,
};
use spectral_balance_probe_dsp::probe::{
    DEFAULT_BALANCE_TOLERANCE_DB, DEFAULT_MASKING_WARN_DB, MaskingProbeReport,
    PROBE_MAX_BLOCK_SIZE, SpectralBalanceMetrics, SpectralBalanceProbe, SpectralBalanceProbeConfig,
};
use spectral_balance_probe_dsp::sanitize::{
    DENORMAL_THRESHOLD, MAX_DB_CEILING, MIN_DB_FLOOR, amp_to_db, compute_linear_crest_db,
    compute_phase_correlation, energy_to_db, sanitize_audio_sample, sanitize_stereo_pair,
};

struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    fn new(seed: u64) -> Self {
        Self { state: seed.max(1) }
    }

    fn next_f32(&mut self) -> f32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        let unit = ((x >> 40) as f32) / ((1_u32 << 24) as f32);
        unit * 2.0 - 1.0
    }
}

struct PinkNoiseGen {
    rng: XorShift64,
    b0: f64,
    b1: f64,
    b2: f64,
    b3: f64,
    b4: f64,
    b5: f64,
    b6: f64,
}

impl PinkNoiseGen {
    fn new(seed: u64) -> Self {
        Self {
            rng: XorShift64::new(seed),
            b0: 0.0,
            b1: 0.0,
            b2: 0.0,
            b3: 0.0,
            b4: 0.0,
            b5: 0.0,
            b6: 0.0,
        }
    }

    fn fill(&mut self, buf: &mut [f32], gain: f32) {
        let mut i = 0;
        while i < buf.len() {
            let white = f64::from(self.rng.next_f32());
            self.b0 = 0.99886 * self.b0 + white * 0.0555179;
            self.b1 = 0.99332 * self.b1 + white * 0.0750759;
            self.b2 = 0.96900 * self.b2 + white * 0.1538520;
            self.b3 = 0.86650 * self.b3 + white * 0.3104856;
            self.b4 = 0.55000 * self.b4 + white * 0.5329522;
            self.b5 = -0.7616 * self.b5 - white * 0.0168980;
            let pink = (self.b0
                + self.b1
                + self.b2
                + self.b3
                + self.b4
                + self.b5
                + self.b6
                + white * 0.5362)
                * 0.11;
            self.b6 = white * 0.115926;
            buf[i] = (pink as f32) * gain;
            i += 1;
        }
    }
}

fn fill_sine(buf: &mut [f32], freq_hz: f32, sample_rate_hz: f32, amp: f32, phase: f32) {
    let mut i = 0;
    while i < buf.len() {
        let t = (i as f32) / sample_rate_hz;
        buf[i] = amp * (TAU * freq_hz * t + phase).sin();
        i += 1;
    }
}

fn assert_all_metrics_finite(m: &SpectralBalanceMetrics) {
    assert!(m.spectral_tilt_db_per_oct.is_finite());
    assert!(m.low_mid_ratio_db.is_finite());
    assert!(m.masking_index.is_finite());
    assert!(m.masking_index >= 0.0 && m.masking_index <= 1.0);
    assert!(m.dominant_masking_band < PROBE_BAND_COUNT);
    assert!(m.crest_factor_db.is_finite());
    assert!(m.crest_factor_db >= 0.0 && m.crest_factor_db <= 60.0);
    assert!(m.low_band_correlation.is_finite());
    assert!(m.low_band_correlation >= -1.0 && m.low_band_correlation <= 1.0);
    assert!(m.sibilance_ratio_db.is_finite());
    assert!(m.sibilance_ratio_db >= MIN_DB_FLOOR && m.sibilance_ratio_db <= MAX_DB_CEILING);
    assert!(m.max_resonance_prominence_db.is_finite());
    assert!(m.max_resonance_prominence_db >= 0.0 && m.max_resonance_prominence_db <= 60.0);
    assert!(m.resonance_freq_hz.is_finite());
    assert!(m.true_peak_dbfs.is_finite());
    assert!(m.rms_dbfs.is_finite());
    assert!(m.balance_score.is_finite());
    assert!(m.balance_score >= 0.0 && m.balance_score <= 1.0);
    let mut b = 0;
    while b < PROBE_BAND_COUNT {
        assert!(m.band_masking_scores[b].is_finite());
        assert!(m.band_masking_scores[b] >= 0.0 && m.band_masking_scores[b] <= 1.0);
        assert!(m.band_energies_db[b].is_finite());
        assert!(m.band_energies_db[b] >= MIN_DB_FLOOR && m.band_energies_db[b] <= MAX_DB_CEILING);
        assert!(m.band_balance_deltas_db[b].is_finite());
        b += 1;
    }
}

fn assert_all_masking_finite(r: &MaskingProbeReport) {
    assert!(r.global_masking_index.is_finite());
    assert!(r.global_masking_index >= 0.0 && r.global_masking_index <= 1.0);
    assert!(r.worst_band_index < PROBE_BAND_COUNT);
    assert!(r.worst_band_center_hz.is_finite());
    assert_eq!(
        r.worst_band_center_hz,
        PROBE_BAND_CENTERS_HZ[r.worst_band_index]
    );
    let mut b = 0;
    while b < PROBE_BAND_COUNT {
        assert!(r.band_overlap_scores[b].is_finite());
        assert!(r.band_overlap_scores[b] >= 0.0 && r.band_overlap_scores[b] <= 1.0);
        assert!(r.primary_band_energies_db[b].is_finite());
        assert!(r.masker_band_energies_db[b].is_finite());
        b += 1;
    }
}

fn assert_metrics_bit_identical(a: &SpectralBalanceMetrics, b: &SpectralBalanceMetrics) {
    assert_eq!(
        a.spectral_tilt_db_per_oct.to_bits(),
        b.spectral_tilt_db_per_oct.to_bits()
    );
    assert_eq!(a.low_mid_ratio_db.to_bits(), b.low_mid_ratio_db.to_bits());
    assert_eq!(a.masking_index.to_bits(), b.masking_index.to_bits());
    assert_eq!(a.dominant_masking_band, b.dominant_masking_band);
    assert_eq!(a.crest_factor_db.to_bits(), b.crest_factor_db.to_bits());
    assert_eq!(
        a.low_band_correlation.to_bits(),
        b.low_band_correlation.to_bits()
    );
    assert_eq!(
        a.sibilance_ratio_db.to_bits(),
        b.sibilance_ratio_db.to_bits()
    );
    assert_eq!(
        a.max_resonance_prominence_db.to_bits(),
        b.max_resonance_prominence_db.to_bits()
    );
    assert_eq!(a.resonance_freq_hz.to_bits(), b.resonance_freq_hz.to_bits());
    assert_eq!(a.true_peak_dbfs.to_bits(), b.true_peak_dbfs.to_bits());
    assert_eq!(a.rms_dbfs.to_bits(), b.rms_dbfs.to_bits());
    assert_eq!(a.balance_score.to_bits(), b.balance_score.to_bits());
    assert_eq!(a.non_finite_sanitized_count, b.non_finite_sanitized_count);
    assert_eq!(a.processed_frames, b.processed_frames);
    let mut i = 0;
    while i < PROBE_BAND_COUNT {
        assert_eq!(
            a.band_masking_scores[i].to_bits(),
            b.band_masking_scores[i].to_bits()
        );
        assert_eq!(
            a.band_energies_db[i].to_bits(),
            b.band_energies_db[i].to_bits()
        );
        assert_eq!(
            a.band_balance_deltas_db[i].to_bits(),
            b.band_balance_deltas_db[i].to_bits()
        );
        i += 1;
    }
}

fn assert_copy_and_send_sync<T: Copy + Send + Sync>() {}

#[test]
fn silence_response_stays_at_floor_with_zero_masking() {
    let mut probe = SpectralBalanceProbe::new(SpectralBalanceProbeConfig::default());
    let zeros = [0.0_f32; PROBE_MAX_BLOCK_SIZE];
    let mut block = 0;
    while block < 4 {
        probe.process_with_masker_block(&zeros, &zeros, &zeros, &zeros);
        block += 1;
    }
    let m = probe.snapshot();
    assert_all_metrics_finite(&m);
    assert_eq!(m.processed_frames, (4 * PROBE_MAX_BLOCK_SIZE) as u64);
    assert_eq!(m.non_finite_sanitized_count, 0);
    assert_eq!(m.true_peak_dbfs, MIN_DB_FLOOR);
    assert_eq!(m.rms_dbfs, MIN_DB_FLOOR);
    assert_eq!(m.crest_factor_db, 0.0);
    assert_eq!(m.low_band_correlation, 0.0);
    assert_eq!(m.masking_index, 0.0);
    assert_eq!(m.spectral_tilt_db_per_oct, 0.0);
    assert_eq!(m.max_resonance_prominence_db, 0.0);
    let mut b = 0;
    while b < PROBE_BAND_COUNT {
        assert_eq!(m.band_energies_db[b], MIN_DB_FLOOR);
        assert_eq!(m.band_masking_scores[b], 0.0);
        b += 1;
    }

    let report = probe.masking_report();
    assert_all_masking_finite(&report);
    assert_eq!(report.global_masking_index, 0.0);
    assert_eq!(report.worst_band_index, 0);
    assert_eq!(report.worst_band_center_hz, PROBE_BAND_CENTERS_HZ[0]);
}

#[test]
fn impulse_response_matches_peak_rms_and_phase_polarity() {
    let cfg = SpectralBalanceProbeConfig {
        smoothing_coeff: 0.05,
        ..SpectralBalanceProbeConfig::default()
    };
    let mut probe = SpectralBalanceProbe::new(cfg);
    let mut left = [0.0_f32; PROBE_MAX_BLOCK_SIZE];
    let mut right = [0.0_f32; PROBE_MAX_BLOCK_SIZE];
    left[0] = 1.0;
    right[0] = 1.0;
    probe.process_stereo_block(&left, &right);
    let m = probe.snapshot();
    assert_all_metrics_finite(&m);

    let expected_rms_db = 20.0 * (1.0_f32 / (PROBE_MAX_BLOCK_SIZE as f32).sqrt()).log10();
    assert!((m.true_peak_dbfs - 0.0).abs() <= 1.0e-4);
    assert!((m.rms_dbfs - expected_rms_db).abs() <= 0.05);
    assert!((m.crest_factor_db - (0.0 - expected_rms_db)).abs() <= 0.05);

    let mut tail = [0.0_f32; PROBE_MAX_BLOCK_SIZE];
    tail[0] = 0.0;
    probe.process_stereo_block(&tail, &tail);
    let m_tail = probe.snapshot();
    assert_all_metrics_finite(&m_tail);
    assert_eq!(m_tail.non_finite_sanitized_count, 0);
    assert!(m_tail.rms_dbfs < m.rms_dbfs);

    let phase_cfg = SpectralBalanceProbeConfig {
        smoothing_coeff: 0.02,
        ..SpectralBalanceProbeConfig::default()
    };
    let mut phase_probe = SpectralBalanceProbe::new(phase_cfg);
    phase_probe.process_stereo_block(&left[..256], &right[..256]);
    let m_in = phase_probe.snapshot();
    assert_all_metrics_finite(&m_in);
    assert!(m_in.low_band_correlation >= 0.99);

    phase_probe.reset();
    right[0] = -1.0;
    phase_probe.process_stereo_block(&left[..256], &right[..256]);
    let m_inv = phase_probe.snapshot();
    assert_all_metrics_finite(&m_inv);
    assert!(m_inv.low_band_correlation <= -0.99);
}

#[test]
fn pink_noise_tilt_stays_bounded_below_white_noise() {
    let cfg = SpectralBalanceProbeConfig {
        smoothing_coeff: 0.005,
        ..SpectralBalanceProbeConfig::default()
    };
    let mut probe = SpectralBalanceProbe::new(cfg);
    let mut pink_l = PinkNoiseGen::new(0x9E37_79B9_7F4A_7C15);
    let mut pink_r = PinkNoiseGen::new(0xBF58_476D_1CE4_E5B9);
    let mut left = [0.0_f32; PROBE_MAX_BLOCK_SIZE];
    let mut right = [0.0_f32; PROBE_MAX_BLOCK_SIZE];

    let mut block = 0;
    while block < 6 {
        pink_l.fill(&mut left, 0.5);
        pink_r.fill(&mut right, 0.5);
        probe.process_stereo_block(&left, &right);
        block += 1;
    }

    let m = probe.snapshot();
    assert_all_metrics_finite(&m);
    assert_eq!(m.processed_frames, (6 * PROBE_MAX_BLOCK_SIZE) as u64);
    assert_eq!(m.non_finite_sanitized_count, 0);
    assert!(m.spectral_tilt_db_per_oct.abs() <= 4.0);
    assert!(m.true_peak_dbfs >= m.rms_dbfs);
    assert!(m.crest_factor_db > 3.0);

    let mut white_probe = SpectralBalanceProbe::new(cfg);
    let mut white_rng = XorShift64::new(0x55AA_55AA_1234_5678);
    let mut w_left = [0.0_f32; PROBE_MAX_BLOCK_SIZE];
    let mut w_right = [0.0_f32; PROBE_MAX_BLOCK_SIZE];
    let mut wb = 0;
    while wb < 6 {
        let mut s = 0;
        while s < PROBE_MAX_BLOCK_SIZE {
            w_left[s] = white_rng.next_f32() * 0.25;
            w_right[s] = white_rng.next_f32() * 0.25;
            s += 1;
        }
        white_probe.process_stereo_block(&w_left, &w_right);
        wb += 1;
    }
    let w_metrics = white_probe.snapshot();
    assert_all_metrics_finite(&w_metrics);
    assert!(m.spectral_tilt_db_per_oct < w_metrics.spectral_tilt_db_per_oct);

    let mut b = 0;
    while b < PROBE_BAND_COUNT {
        assert!(m.band_energies_db[b] > MIN_DB_FLOOR + 20.0);
        b += 1;
    }

    let mut custom_matched = m.band_energies_db;
    custom_matched[0] = m.band_energies_db[0];
    probe.set_target_curve_db(custom_matched);
    let matched = probe.snapshot();
    assert!(matched.balance_score >= 0.99);

    let mut skewed_target = DEFAULT_PINK_TARGET_DB;
    skewed_target[0] = 24.0;
    skewed_target[7] = -120.0;
    probe.set_target_curve_db(skewed_target);
    let skewed = probe.snapshot();
    assert_all_metrics_finite(&skewed);
    assert!(skewed.balance_score < matched.balance_score);
}

#[test]
fn non_finite_and_denormal_inputs_are_sanitized_across_all_apis() {
    let bad_cfg = SpectralBalanceProbeConfig {
        sample_rate_hz: 0,
        low_crossover_hz: -50.0,
        sibilance_low_hz: -100.0,
        sibilance_high_hz: 100_000.0,
        smoothing_coeff: 0.0,
        masking_warn_db: f32::INFINITY,
        balance_tolerance_db: f32::NEG_INFINITY,
    };
    let mut probe = SpectralBalanceProbe::new(bad_cfg);
    let safe_cfg = probe.config();
    assert!(safe_cfg.sample_rate_hz >= 8_000);
    assert!(safe_cfg.low_crossover_hz.is_finite());
    assert!(safe_cfg.sibilance_low_hz.is_finite());
    assert!(safe_cfg.sibilance_high_hz > safe_cfg.sibilance_low_hz);
    assert!(safe_cfg.smoothing_coeff >= 1.0e-5 && safe_cfg.smoothing_coeff <= 1.0);
    assert_eq!(safe_cfg.masking_warn_db, DEFAULT_MASKING_WARN_DB);
    assert_eq!(safe_cfg.balance_tolerance_db, DEFAULT_BALANCE_TOLERANCE_DB);

    let bad_target = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        -500.0,
        500.0,
        -12.0,
        -15.0,
        -18.0,
    ];
    probe.set_target_curve_db(bad_target);

    let pl = [f32::NAN, f32::INFINITY, 1.0e-35_f32, -0.0_f32, 0.25_f32];
    let pr = [
        0.25_f32,
        f32::NEG_INFINITY,
        -1.0e-32_f32,
        f32::NAN,
        0.25_f32,
    ];
    let ml = [f32::INFINITY, 0.1_f32, f32::NAN, 1.0e-38_f32, 0.2_f32];
    let mr = [0.1_f32, f32::NEG_INFINITY, 0.2_f32, 0.3_f32, f32::NAN];
    probe.process_with_masker_block(&pl, &pr, &ml, &mr);

    let m = probe.snapshot();
    assert_all_metrics_finite(&m);
    assert_eq!(m.non_finite_sanitized_count, 11);
    assert_eq!(m.processed_frames, 5);

    let report = probe.masking_report();
    assert_all_masking_finite(&report);
    assert_eq!(report.non_finite_sanitized_count, 11);

    let mut clean = [0.0_f32; 512];
    fill_sine(&mut clean, 440.0, 48_000.0, 0.5, 0.0);
    probe.process_with_masker_block(&clean, &clean, &clean, &clean);
    let after = probe.snapshot();
    assert_all_metrics_finite(&after);
    assert_eq!(after.non_finite_sanitized_count, 11);
    assert_eq!(after.processed_frames, 517);

    let (sv_den, sbad_den) = sanitize_audio_sample(DENORMAL_THRESHOLD * 0.5);
    assert_eq!(sv_den, 0.0);
    assert!(sbad_den);
    let (sl, sr, scount) = sanitize_stereo_pair(f32::NAN, f32::NEG_INFINITY);
    assert_eq!(sl, 0.0);
    assert_eq!(sr, 0.0);
    assert_eq!(scount, 2);

    assert_eq!(energy_to_db(f32::NAN), MIN_DB_FLOOR);
    assert_eq!(energy_to_db(f32::INFINITY), MIN_DB_FLOOR);
    assert_eq!(energy_to_db(-1.0), MIN_DB_FLOOR);
    assert_eq!(energy_to_db(1.0e6), MAX_DB_CEILING);
    assert_eq!(amp_to_db(f32::NAN), MIN_DB_FLOOR);
    assert_eq!(amp_to_db(f32::NEG_INFINITY), MIN_DB_FLOOR);
    assert_eq!(amp_to_db(1.0e6), MAX_DB_CEILING);
    assert_eq!(compute_linear_crest_db(f32::NAN, 0.5), 0.0);
    assert_eq!(compute_linear_crest_db(0.5, f32::INFINITY), 0.0);
    assert_eq!(compute_phase_correlation(f32::INFINITY, 1.0, 1.0), 0.0);
    assert_eq!(compute_phase_correlation(1.0, 1.0, 5.0), 1.0);
    assert_eq!(compute_phase_correlation(1.0, 1.0, -5.0), -1.0);

    let mut bq_bypass = BiquadFilter::bypass();
    assert_eq!(bq_bypass.process(0.25), 0.25);
    assert_eq!(bq_bypass.process(-0.5), -0.5);
    assert!(bq_bypass.process(f64::NAN).is_finite());

    let mut bq_bp = BiquadFilter::bandpass(48_000.0, 1000.0, 2.0);
    assert!(bq_bp.process(f64::NAN).is_finite());
    assert!(bq_bp.process(0.5).is_finite());

    let mut bq = BiquadFilter::lowpass(48_000.0, 1000.0, 0.707);
    assert!(bq.process(f64::NAN).is_finite());
    assert!(bq.process(f64::INFINITY).is_finite());
    assert!(bq.process(0.5).is_finite());

    let mut lr4 = LinkwitzRiley4::highpass(48_000.0, 500.0);
    assert!(lr4.process(f64::NEG_INFINITY).is_finite());
    assert!(lr4.process(f64::NAN).is_finite());
    assert!(lr4.process(0.25).is_finite());
}

#[test]
fn determinism_holds_across_instances_chunk_sizes_and_reset() {
    let cfg = SpectralBalanceProbeConfig {
        sample_rate_hz: 48_000,
        smoothing_coeff: 0.01,
        ..SpectralBalanceProbeConfig::default()
    };
    let mut pink_a = PinkNoiseGen::new(0x1234_5678_9ABC_DEF0);
    let mut pink_b = PinkNoiseGen::new(0xFEDC_BA98_7654_3210);
    let mut primary = [0.0_f32; PROBE_MAX_BLOCK_SIZE];
    let mut masker = [0.0_f32; PROBE_MAX_BLOCK_SIZE];
    pink_a.fill(&mut primary, 0.45);
    pink_b.fill(&mut masker, 0.35);

    let mut p_full = SpectralBalanceProbe::new(cfg);
    p_full.process_with_masker_block(&primary, &primary, &masker, &masker);
    let m_full = p_full.snapshot();
    let r_full = p_full.masking_report();

    let mut p_chunk64 = SpectralBalanceProbe::new(cfg);
    let mut offset = 0;
    while offset < PROBE_MAX_BLOCK_SIZE {
        let end = (offset + 64).min(PROBE_MAX_BLOCK_SIZE);
        p_chunk64.process_with_masker_block(
            &primary[offset..end],
            &primary[offset..end],
            &masker[offset..end],
            &masker[offset..end],
        );
        offset = end;
    }
    assert_metrics_bit_identical(&m_full, &p_chunk64.snapshot());
    assert_eq!(r_full, p_chunk64.masking_report());

    let mut p_single = SpectralBalanceProbe::new(cfg);
    let mut idx = 0;
    while idx < PROBE_MAX_BLOCK_SIZE {
        p_single.process_with_masker_block(
            &primary[idx..idx + 1],
            &primary[idx..idx + 1],
            &masker[idx..idx + 1],
            &masker[idx..idx + 1],
        );
        idx += 1;
    }
    assert_metrics_bit_identical(&m_full, &p_single.snapshot());
    assert_eq!(r_full, p_single.masking_report());

    let mut dirty = SpectralBalanceProbe::new(cfg);
    let poison = [f32::NAN, f32::INFINITY, 1.0, -1.0];
    dirty.process_with_masker_block(&poison, &poison, &poison, &poison);
    dirty.reset();
    let fresh = SpectralBalanceProbe::new(cfg);
    assert_metrics_bit_identical(&dirty.snapshot(), &fresh.snapshot());
    assert_eq!(dirty.masking_report(), fresh.masking_report());

    dirty.process_with_masker_block(&primary, &primary, &masker, &masker);
    assert_metrics_bit_identical(&m_full, &dirty.snapshot());
    assert_eq!(r_full, dirty.masking_report());

    let oversized = [0.1_f32; PROBE_MAX_BLOCK_SIZE + 128];
    let mut p_cap = SpectralBalanceProbe::new(cfg);
    p_cap.process_stereo_block(&oversized, &oversized);
    assert_eq!(
        p_cap.snapshot().processed_frames,
        PROBE_MAX_BLOCK_SIZE as u64
    );
}

#[test]
fn masking_and_spectral_helpers_handle_boundaries_and_separation() {
    let cfg = SpectralBalanceProbeConfig {
        smoothing_coeff: 0.03,
        ..SpectralBalanceProbeConfig::default()
    };
    let mut overlap_probe = SpectralBalanceProbe::new(cfg);
    let mut sep_probe = SpectralBalanceProbe::new(cfg);
    let mut p_overlap = [0.0_f32; PROBE_MAX_BLOCK_SIZE];
    let mut m_overlap = [0.0_f32; PROBE_MAX_BLOCK_SIZE];
    let mut p_sep = [0.0_f32; PROBE_MAX_BLOCK_SIZE];
    let mut m_sep = [0.0_f32; PROBE_MAX_BLOCK_SIZE];

    fill_sine(&mut p_overlap, 350.0, 48_000.0, 0.3, 0.0);
    fill_sine(&mut m_overlap, 360.0, 48_000.0, 0.6, 0.25);
    fill_sine(&mut p_sep, 60.0, 48_000.0, 0.5, 0.0);
    fill_sine(&mut m_sep, 8_000.0, 48_000.0, 0.5, 0.0);

    overlap_probe.process_with_masker_block(&p_overlap, &p_overlap, &m_overlap, &m_overlap);
    sep_probe.process_with_masker_block(&p_sep, &p_sep, &m_sep, &m_sep);

    let r_ov = overlap_probe.masking_report();
    let r_sep = sep_probe.masking_report();
    assert_all_masking_finite(&r_ov);
    assert_all_masking_finite(&r_sep);
    assert!(r_ov.global_masking_index > 0.5);
    assert!(r_sep.global_masking_index < 0.25);
    assert!(r_ov.global_masking_index > r_sep.global_masking_index + 0.35);

    let m_ov = overlap_probe.snapshot();
    assert_eq!(m_ov.masking_index, r_ov.global_masking_index);
    assert_eq!(m_ov.dominant_masking_band, r_ov.worst_band_index);

    let floor_bands = [MIN_DB_FLOOR; PROBE_BAND_COUNT];
    assert_eq!(compute_spectral_tilt_db_per_oct(&floor_bands), 0.0);
    assert_eq!(compute_low_mid_ratio_db(&floor_bands), 0.0);
    let (prom, _) = compute_resonance_prominence(&floor_bands);
    assert_eq!(prom, 0.0);

    let mut single_band = [MIN_DB_FLOOR; PROBE_BAND_COUNT];
    single_band[4] = -12.0;
    assert_eq!(compute_spectral_tilt_db_per_oct(&single_band), 0.0);

    let nan_bands = [f32::NAN; PROBE_BAND_COUNT];
    assert_eq!(compute_spectral_tilt_db_per_oct(&nan_bands), 0.0);
    assert_eq!(compute_low_mid_ratio_db(&nan_bands), 0.0);
    let (nan_prom, nan_freq) = compute_resonance_prominence(&nan_bands);
    assert_eq!(nan_prom, 0.0);
    assert!(nan_freq.is_finite());
    let (nan_scores, nan_global, nan_worst) = compute_band_masking_ratios(&nan_bands, &nan_bands);
    assert_eq!(nan_global, 0.0);
    assert_eq!(nan_worst, 0);
    assert_eq!(nan_scores, [0.0; PROBE_BAND_COUNT]);
}

#[test]
fn zero_allocation_path_constraints_and_soak_stability() {
    assert_copy_and_send_sync::<BiquadFilter>();
    assert_copy_and_send_sync::<LinkwitzRiley4>();
    assert_copy_and_send_sync::<EightBandFilterbank>();
    assert_copy_and_send_sync::<SpectralBalanceProbeConfig>();
    assert_copy_and_send_sync::<SpectralBalanceMetrics>();
    assert_copy_and_send_sync::<MaskingProbeReport>();
    assert_copy_and_send_sync::<SpectralBalanceProbe>();

    let probe_bytes = core::mem::size_of::<SpectralBalanceProbe>();
    assert!(probe_bytes > 0 && probe_bytes < 8192);

    let mut probe = SpectralBalanceProbe::new(SpectralBalanceProbeConfig::default());
    let mut pink_l = PinkNoiseGen::new(0x0123_4567_89AB_CDEF);
    let mut pink_r = PinkNoiseGen::new(0x0F1E_2D3C_4B5A_6978);
    let mut left = [0.0_f32; PROBE_MAX_BLOCK_SIZE];
    let mut right = [0.0_f32; PROBE_MAX_BLOCK_SIZE];
    let mut masker = [0.0_f32; PROBE_MAX_BLOCK_SIZE];
    fill_sine(&mut masker, 1580.0, 48_000.0, 0.4, 0.0);

    let mut block = 0;
    while block < 32 {
        pink_l.fill(&mut left, 0.4);
        pink_r.fill(&mut right, 0.4);
        probe.process_with_masker_block(&left, &right, &masker, &masker);
        assert_eq!(core::mem::size_of_val(&probe), probe_bytes);
        block += 1;
    }

    let m = probe.snapshot();
    assert_all_metrics_finite(&m);
    assert_eq!(m.processed_frames, (32 * PROBE_MAX_BLOCK_SIZE) as u64);
    assert_eq!(m.non_finite_sanitized_count, 0);
    let expected_sine_crest = 20.0 * SQRT_2.log10();
    assert!(m.crest_factor_db >= expected_sine_crest - 0.5);
}
