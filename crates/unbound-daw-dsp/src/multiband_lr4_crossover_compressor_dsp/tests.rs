use super::*;
use core::fmt::Write;

const TEST_SR: f64 = 48000.0;

struct FixedStringBuf {
    data: [u8; 256],
    len: usize,
}

impl FixedStringBuf {
    fn new() -> Self {
        Self {
            data: [0; 256],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        match core::str::from_utf8(&self.data[..self.len]) {
            Ok(s) => s,
            Err(_) => "",
        }
    }
}

impl Write for FixedStringBuf {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        let avail = self.data.len().saturating_sub(self.len);
        let copy_len = if bytes.len() < avail {
            bytes.len()
        } else {
            avail
        };
        self.data[self.len..self.len + copy_len].copy_from_slice(&bytes[..copy_len]);
        self.len += copy_len;
        Ok(())
    }
}

fn sine_sample(freq_hz: f64, sample_idx: usize, sr: f64) -> f64 {
    let phase = TWO_PI * freq_hz * (sample_idx as f64) / sr;
    sin_cos_f64(phase).0
}

fn measure_sine_rms_db(
    proc: &mut MultibandLr4CrossoverCompressor,
    freq_hz: f64,
    amp: f64,
    warmup: usize,
    measure: usize,
) -> (f64, f64) {
    let mut sum_in_sq = 0.0;
    let mut sum_out_sq = 0.0;
    let total = warmup + measure;
    for n in 0..total {
        let x = amp * sine_sample(freq_hz, n, TEST_SR);
        let (yl, _) = proc.process_frame(x, x);
        if n >= warmup {
            sum_in_sq += x * x;
            sum_out_sq += yl * yl;
        }
    }
    let rms_in = sqrt_f64(sum_in_sq / (measure as f64));
    let rms_out = sqrt_f64(sum_out_sq / (measure as f64));
    (linear_to_db(rms_in), linear_to_db(rms_out))
}

#[test]
fn test_core_math_accuracy() {
    assert!((sqrt_f64(2.0) - SQRT_2).abs() < 1.0e-12);
    assert!((sqrt_f64(9.0) - 3.0).abs() < 1.0e-12);
    assert_eq!(sqrt_f64(0.0), 0.0);
    assert_eq!(sqrt_f64(-4.0), 0.0);

    let (s0, c0) = sin_cos_f64(0.0);
    assert!(s0.abs() < 1.0e-12);
    assert!((c0 - 1.0).abs() < 1.0e-12);

    let (s_half, c_half) = sin_cos_f64(HALF_PI);
    assert!((s_half - 1.0).abs() < 1.0e-12);
    assert!(c_half.abs() < 1.0e-12);

    let (s_q, c_q) = sin_cos_f64(QUARTER_PI);
    assert!((s_q - INV_SQRT_2).abs() < 1.0e-12);
    assert!((c_q - INV_SQRT_2).abs() < 1.0e-12);

    assert!((ln_f64(1.0)).abs() < 1.0e-12);
    assert!((ln_f64(2.0) - LN_2).abs() < 1.0e-12);
    assert!((exp_f64(0.0) - 1.0).abs() < 1.0e-12);
    assert!((exp_f64(LN_2) - 2.0).abs() < 1.0e-12);
    assert!((exp_f64(-LN_10) - 0.1).abs() < 1.0e-12);

    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-12);
    assert!((db_to_linear(-6.020599913279624) - 0.5).abs() < 1.0e-9);
    assert!((linear_to_db(0.5) - (-6.020599913279624)).abs() < 1.0e-9);
}

#[test]
fn test_three_band_lr4_crossover_minus_6db_and_flat_sum() {
    let mut cfg = MultibandLr4Config::three_band_default(TEST_SR);
    cfg.crossover_hz = [250.0, 2500.0, 8000.0];
    for idx in 0..3 {
        cfg.bands[idx].bypass = true;
    }

    let mut proc = match MultibandLr4CrossoverCompressor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let warmup = 8192;
    let measure = 24000;

    for &(freq, b_lo, b_hi) in &[(250.0, 0usize, 1usize), (2500.0, 1usize, 2usize)] {
        proc.reset();
        let mut sq_in = 0.0;
        let mut sq_lo = 0.0;
        let mut sq_hi = 0.0;
        let mut dot_lo_hi = 0.0;
        for n in 0..(warmup + measure) {
            let x = sine_sample(freq, n, TEST_SR);
            let (bands_l, _) = proc.split_frame(x, x);
            if n >= warmup {
                sq_in += x * x;
                sq_lo += bands_l[b_lo] * bands_l[b_lo];
                sq_hi += bands_l[b_hi] * bands_l[b_hi];
                dot_lo_hi += bands_l[b_lo] * bands_l[b_hi];
            }
        }
        let ratio_lo_db = linear_to_db(sqrt_f64(sq_lo / sq_in));
        let ratio_hi_db = linear_to_db(sqrt_f64(sq_hi / sq_in));
        let corr = dot_lo_hi / sqrt_f64(sq_lo * sq_hi);
        assert!((ratio_lo_db - (-6.02)).abs() < 0.2);
        assert!((ratio_hi_db - (-6.02)).abs() < 0.2);
        assert!(corr > 0.995);
    }

    for &freq in &[60.0, 150.0, 250.0, 900.0, 2500.0, 6000.0, 12000.0] {
        proc.reset();
        let (in_db, out_db) = measure_sine_rms_db(&mut proc, freq, 0.5, warmup, measure);
        assert!((out_db - in_db).abs() < 0.05);
    }
}

#[test]
fn test_four_band_lr4_crossover_minus_6db_and_flat_sum() {
    let mut cfg = MultibandLr4Config::four_band_default(TEST_SR);
    cfg.crossover_hz = [150.0, 800.0, 4000.0];
    for idx in 0..4 {
        cfg.bands[idx].bypass = true;
    }

    let mut proc = match MultibandLr4CrossoverCompressor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let warmup = 8192;
    let measure = 24000;

    for &(freq, b_lo, b_hi) in &[
        (150.0, 0usize, 1usize),
        (800.0, 1usize, 2usize),
        (4000.0, 2usize, 3usize),
    ] {
        proc.reset();
        let mut sq_in = 0.0;
        let mut sq_lo = 0.0;
        let mut sq_hi = 0.0;
        let mut dot_lo_hi = 0.0;
        for n in 0..(warmup + measure) {
            let x = sine_sample(freq, n, TEST_SR);
            let (bands_l, _) = proc.split_frame(x, x);
            if n >= warmup {
                sq_in += x * x;
                sq_lo += bands_l[b_lo] * bands_l[b_lo];
                sq_hi += bands_l[b_hi] * bands_l[b_hi];
                dot_lo_hi += bands_l[b_lo] * bands_l[b_hi];
            }
        }
        let ratio_lo_db = linear_to_db(sqrt_f64(sq_lo / sq_in));
        let ratio_hi_db = linear_to_db(sqrt_f64(sq_hi / sq_in));
        let corr = dot_lo_hi / sqrt_f64(sq_lo * sq_hi);
        assert!((ratio_lo_db - (-6.02)).abs() < 0.25);
        assert!((ratio_hi_db - (-6.02)).abs() < 0.25);
        assert!(corr > 0.99);
    }

    for &freq in &[50.0, 150.0, 400.0, 800.0, 2000.0, 4000.0, 10000.0] {
        proc.reset();
        let (in_db, out_db) = measure_sine_rms_db(&mut proc, freq, 0.5, warmup, measure);
        assert!((out_db - in_db).abs() < 0.05);
    }
}

#[test]
fn test_downward_compression_hard_and_soft_knee() {
    let mut cfg = MultibandLr4Config::three_band_default(TEST_SR);
    cfg.crossover_hz = [200.0, 3000.0, 8000.0];
    cfg.bands[0].bypass = true;
    cfg.bands[2].bypass = true;
    cfg.bands[1] = BandDynamicsConfig {
        mode: BandDynamicsMode::DownwardCompression,
        detector: DetectorMode::Rms,
        threshold_db: -20.0,
        ratio: 4.0,
        knee_width_db: 0.0,
        attack_ms: 1.0,
        release_ms: 40.0,
        rms_window_ms: 5.0,
        makeup_gain_db: 0.0,
        max_expansion_db: 12.0,
        stereo_link: 1.0,
        solo: true,
        mute: false,
        bypass: false,
    };

    let mut proc = match MultibandLr4CrossoverCompressor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let amp = db_to_linear(-8.0) * SQRT_2;
    let (in_db, out_db) = measure_sine_rms_db(&mut proc, 1000.0, amp, 4800, 4800);
    let gr_measured = in_db - out_db;
    assert!((gr_measured - 9.0).abs() < 0.5);

    let tel = proc.telemetry();
    assert_eq!(tel.band_count, 3);
    assert!(tel.bands[1].is_active);
    assert!(!tel.bands[3].is_active);
    assert!((tel.bands[1].gain_reduction_db - 9.0).abs() < 0.6);
    assert!(tel.bands[1].gain_change_db < -8.4);

    let mut soft_cfg = cfg;
    soft_cfg.bands[1].knee_width_db = 12.0;
    let mut soft_proc = match MultibandLr4CrossoverCompressor::new(soft_cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let amp_at_thresh = db_to_linear(-20.0) * SQRT_2;
    let (in_t, out_t) = measure_sine_rms_db(&mut soft_proc, 1000.0, amp_at_thresh, 4800, 4800);
    let soft_gr_at_thresh = in_t - out_t;
    assert!(soft_gr_at_thresh > 0.8);
    assert!(soft_gr_at_thresh < 2.0);
}

#[test]
fn test_upward_expansion_and_ceiling() {
    let mut cfg = MultibandLr4Config::three_band_default(TEST_SR);
    cfg.crossover_hz = [200.0, 3000.0, 8000.0];
    cfg.bands[1] = BandDynamicsConfig {
        mode: BandDynamicsMode::UpwardExpansion,
        detector: DetectorMode::Rms,
        threshold_db: -24.0,
        ratio: 2.0,
        knee_width_db: 0.0,
        attack_ms: 1.0,
        release_ms: 40.0,
        rms_window_ms: 5.0,
        makeup_gain_db: 0.0,
        max_expansion_db: 6.0,
        stereo_link: 1.0,
        solo: true,
        mute: false,
        bypass: false,
    };

    let mut proc = match MultibandLr4CrossoverCompressor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let amp_mid = db_to_linear(-20.0) * SQRT_2;
    let (in_mid, out_mid) = measure_sine_rms_db(&mut proc, 1000.0, amp_mid, 4800, 4800);
    let boost_mid = out_mid - in_mid;
    assert!((boost_mid - 4.0).abs() < 0.5);

    proc.reset();
    let amp_loud = db_to_linear(-10.0) * SQRT_2;
    let (in_loud, out_loud) = measure_sine_rms_db(&mut proc, 1000.0, amp_loud, 4800, 4800);
    let boost_loud = out_loud - in_loud;
    assert!((boost_loud - 6.0).abs() < 0.5);

    let tel = proc.telemetry();
    assert_eq!(tel.bands[1].gain_reduction_db, 0.0);
    assert!(tel.bands[1].gain_change_db > 5.4);
}

#[test]
fn test_rms_vs_peak_detector() {
    let mut cfg_peak = MultibandLr4Config::three_band_default(TEST_SR);
    cfg_peak.crossover_hz = [200.0, 3000.0, 8000.0];
    cfg_peak.bands[1] = BandDynamicsConfig {
        mode: BandDynamicsMode::DownwardCompression,
        detector: DetectorMode::Peak,
        threshold_db: -18.0,
        ratio: 4.0,
        knee_width_db: 0.0,
        attack_ms: 0.5,
        release_ms: 80.0,
        rms_window_ms: 10.0,
        makeup_gain_db: 0.0,
        max_expansion_db: 12.0,
        stereo_link: 1.0,
        solo: true,
        mute: false,
        bypass: false,
    };

    let mut cfg_rms = cfg_peak;
    cfg_rms.bands[1].detector = DetectorMode::Rms;

    let mut proc_peak = match MultibandLr4CrossoverCompressor::new(cfg_peak) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut proc_rms = match MultibandLr4CrossoverCompressor::new(cfg_rms) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let amp = db_to_linear(-12.0) * SQRT_2;
    let (in_p, out_p) = measure_sine_rms_db(&mut proc_peak, 1000.0, amp, 4800, 4800);
    let (in_r, out_r) = measure_sine_rms_db(&mut proc_rms, 1000.0, amp, 4800, 4800);
    let gr_peak = in_p - out_p;
    let gr_rms = in_r - out_r;
    assert!(gr_peak > gr_rms + 1.5);
}

#[test]
fn test_attack_and_release_envelope_dynamics() {
    let mut cfg_fast = MultibandLr4Config::three_band_default(TEST_SR);
    cfg_fast.crossover_hz = [200.0, 3000.0, 8000.0];
    cfg_fast.bands[1] = BandDynamicsConfig {
        mode: BandDynamicsMode::DownwardCompression,
        detector: DetectorMode::Peak,
        threshold_db: -20.0,
        ratio: 6.0,
        knee_width_db: 0.0,
        attack_ms: 1.0,
        release_ms: 10.0,
        rms_window_ms: 5.0,
        makeup_gain_db: 0.0,
        max_expansion_db: 12.0,
        stereo_link: 1.0,
        solo: true,
        mute: false,
        bypass: false,
    };

    let mut cfg_slow = cfg_fast;
    cfg_slow.bands[1].attack_ms = 60.0;
    cfg_slow.bands[1].release_ms = 400.0;

    let mut fast = match MultibandLr4CrossoverCompressor::new(cfg_fast) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut slow = match MultibandLr4CrossoverCompressor::new(cfg_slow) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    for n in 0..480 {
        let x = 0.5 * sine_sample(1000.0, n, TEST_SR);
        fast.process_frame(x, x);
        slow.process_frame(x, x);
    }
    let fast_att_gr = fast.telemetry().bands[1].gain_reduction_db;
    let slow_att_gr = slow.telemetry().bands[1].gain_reduction_db;
    assert!(fast_att_gr > slow_att_gr + 3.0);

    for n in 480..4800 {
        let x = 0.5 * sine_sample(1000.0, n, TEST_SR);
        fast.process_frame(x, x);
        slow.process_frame(x, x);
    }
    for _ in 0..1200 {
        fast.process_frame(0.0, 0.0);
        slow.process_frame(0.0, 0.0);
    }
    let fast_rel_gr = fast.telemetry().bands[1].gain_reduction_db;
    let slow_rel_gr = slow.telemetry().bands[1].gain_reduction_db;
    assert!(fast_rel_gr < slow_rel_gr);
}

#[test]
fn test_band_solo_mute_bypass_and_makeup_gain() {
    let mut cfg = MultibandLr4Config::three_band_default(TEST_SR);
    cfg.crossover_hz = [250.0, 2500.0, 8000.0];
    for idx in 0..3 {
        cfg.bands[idx].bypass = true;
    }
    cfg.bands[0].solo = true;

    let mut proc = match MultibandLr4CrossoverCompressor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let (_, high_out_db) = measure_sine_rms_db(&mut proc, 6000.0, 0.5, 2048, 2048);
    assert!(high_out_db < -40.0);

    cfg.bands[0].solo = false;
    cfg.bands[1].mute = true;
    assert!(proc.update_config(cfg).is_ok());
    proc.reset();
    let (_, mid_muted_db) = measure_sine_rms_db(&mut proc, 1000.0, 0.5, 2048, 2048);
    assert!(mid_muted_db < -30.0);

    cfg.bands[1].mute = false;
    cfg.bands[1].bypass = false;
    cfg.bands[1].ratio = 1.0;
    cfg.bands[1].makeup_gain_db = 0.0;
    cfg.bands[1].solo = true;
    assert!(proc.update_band_config(1, cfg.bands[1]).is_ok());
    proc.reset();
    let (_, out_m0) = measure_sine_rms_db(&mut proc, 1000.0, 0.25, 4096, 4800);

    cfg.bands[1].makeup_gain_db = 6.0;
    assert!(proc.update_band_config(1, cfg.bands[1]).is_ok());
    proc.reset();
    let (_, out_m6) = measure_sine_rms_db(&mut proc, 1000.0, 0.25, 4096, 4800);
    assert!((out_m6 - out_m0 - 6.0).abs() < 0.05);
}

#[test]
fn test_stereo_link_independent_vs_linked() {
    let mut cfg_unlinked = MultibandLr4Config::three_band_default(TEST_SR);
    cfg_unlinked.crossover_hz = [200.0, 3000.0, 8000.0];
    cfg_unlinked.bands[1] = BandDynamicsConfig {
        mode: BandDynamicsMode::DownwardCompression,
        detector: DetectorMode::Rms,
        threshold_db: -20.0,
        ratio: 8.0,
        knee_width_db: 0.0,
        attack_ms: 1.0,
        release_ms: 50.0,
        rms_window_ms: 5.0,
        makeup_gain_db: 0.0,
        max_expansion_db: 12.0,
        stereo_link: 0.0,
        solo: true,
        mute: false,
        bypass: false,
    };
    let mut cfg_linked = cfg_unlinked;
    cfg_linked.bands[1].stereo_link = 1.0;

    let mut unlinked = match MultibandLr4CrossoverCompressor::new(cfg_unlinked) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut linked = match MultibandLr4CrossoverCompressor::new(cfg_linked) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let loud = db_to_linear(-6.0) * SQRT_2;
    let quiet = db_to_linear(-36.0) * SQRT_2;
    let mut sq_r_unlinked = 0.0;
    let mut sq_r_linked = 0.0;
    for n in 0..8000 {
        let s = sine_sample(1000.0, n, TEST_SR);
        let (_, r_u) = unlinked.process_frame(loud * s, quiet * s);
        let (_, r_l) = linked.process_frame(loud * s, quiet * s);
        if n >= 4000 {
            sq_r_unlinked += r_u * r_u;
            sq_r_linked += r_l * r_l;
        }
    }
    let db_r_unlinked = linear_to_db(sqrt_f64(sq_r_unlinked / 4000.0));
    let db_r_linked = linear_to_db(sqrt_f64(sq_r_linked / 4000.0));
    assert!(db_r_unlinked > db_r_linked + 8.0);
}

#[test]
fn test_parallel_dry_wet_mix_phase_alignment() {
    let mut cfg = MultibandLr4Config::three_band_default(TEST_SR);
    cfg.crossover_hz = [250.0, 2500.0, 8000.0];
    for idx in 0..3 {
        cfg.bands[idx].bypass = true;
    }
    cfg.dry_wet_mix = 0.0;

    let mut proc = match MultibandLr4CrossoverCompressor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let (ol, or) = proc.process_frame(0.42, -0.37);
    assert!((ol - 0.42).abs() < 1.0e-12);
    assert!((or - (-0.37)).abs() < 1.0e-12);

    assert!(proc.set_dry_wet_mix(0.5).is_ok());
    for &freq in &[100.0, 250.0, 1000.0, 2500.0, 8000.0] {
        proc.reset();
        let (in_db, out_db) = measure_sine_rms_db(&mut proc, freq, 0.5, 4096, 4096);
        assert!((out_db - in_db).abs() < 0.05);
    }

    assert!(proc.set_output_gain_db(-6.0).is_ok());
    proc.reset();
    let (in_db, out_db) = measure_sine_rms_db(&mut proc, 1000.0, 0.5, 4096, 4096);
    assert!((out_db - in_db - (-6.0)).abs() < 0.1);

    proc.set_bypass(true);
    let (bl, br) = proc.process_frame(0.25, -0.5);
    assert_eq!(bl, 0.25);
    assert_eq!(br, -0.5);
}

#[test]
fn test_nan_inf_and_denormal_protection() {
    let cfg = MultibandLr4Config::four_band_default(TEST_SR);
    let mut proc = match MultibandLr4CrossoverCompressor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let bad_inputs = [
        (f64::NAN, 0.2),
        (f64::INFINITY, f64::NEG_INFINITY),
        (1.0e-310, -1.0e-305),
    ];
    for &(l, r) in &bad_inputs {
        let (ol, or) = proc.process_frame(l, r);
        assert!(ol.is_finite());
        assert!(or.is_finite());
    }

    let tel = proc.telemetry();
    assert!(tel.sanitized_samples >= 5);
    assert_eq!(tel.processed_frames, 3);

    for n in 0..512 {
        let x = 0.25 * sine_sample(1000.0, n, TEST_SR);
        let (ol, or) = proc.process_frame(x, x);
        assert!(ol.is_finite());
        assert!(or.is_finite());
    }

    proc.reset_telemetry();
    assert_eq!(proc.telemetry().input_peak_db, LEVEL_FLOOR_DB);
    assert_eq!(proc.telemetry().output_peak_db, LEVEL_FLOOR_DB);
}

#[test]
fn test_block_and_interleaved_f32_processing() {
    let cfg = MultibandLr4Config::three_band_default(TEST_SR);
    let mut proc = match MultibandLr4CrossoverCompressor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut l64 = [0.2f64; 16];
    let mut r64 = [-0.2f64; 16];
    assert!(proc.process_stereo_block(&mut l64, &mut r64).is_ok());

    let mut short_r = [0.0f64; 8];
    assert_eq!(
        proc.process_stereo_block(&mut l64, &mut short_r),
        Err(MultibandLr4Error::BufferLengthMismatch)
    );

    let mut l32 = [0.3f32; 16];
    let mut r32 = [0.3f32; 16];
    assert!(proc.process_stereo_block_f32(&mut l32, &mut r32).is_ok());

    let mut short_r32 = [0.0f32; 4];
    assert_eq!(
        proc.process_stereo_block_f32(&mut l32, &mut short_r32),
        Err(MultibandLr4Error::BufferLengthMismatch)
    );

    let mut interleaved = [0.1f32; 16];
    assert!(proc.process_interleaved_f32(&mut interleaved).is_ok());

    let mut odd_buf = [0.1f32; 7];
    assert_eq!(
        proc.process_interleaved_f32(&mut odd_buf),
        Err(MultibandLr4Error::BufferLengthMismatch)
    );
}

#[test]
fn test_config_validation_and_chinese_errors() {
    let mut cfg = MultibandLr4Config::three_band_default(TEST_SR);
    cfg.sample_rate_hz = 1000.0;
    assert_eq!(
        MultibandLr4CrossoverCompressor::new(cfg).err(),
        Some(MultibandLr4Error::InvalidSampleRate)
    );

    cfg = MultibandLr4Config::three_band_default(TEST_SR);
    cfg.crossover_hz[0] = 24000.0;
    assert_eq!(
        MultibandLr4CrossoverCompressor::new(cfg).err(),
        Some(MultibandLr4Error::InvalidCrossoverFrequency)
    );

    cfg = MultibandLr4Config::three_band_default(TEST_SR);
    cfg.crossover_hz[0] = 1000.0;
    cfg.crossover_hz[1] = 1000.0;
    assert_eq!(
        MultibandLr4CrossoverCompressor::new(cfg).err(),
        Some(MultibandLr4Error::UnorderedCrossoverFrequencies)
    );

    cfg = MultibandLr4Config::three_band_default(TEST_SR);
    cfg.bands[0].threshold_db = 40.0;
    assert_eq!(
        MultibandLr4CrossoverCompressor::new(cfg).err(),
        Some(MultibandLr4Error::InvalidThresholdDb)
    );

    cfg = MultibandLr4Config::three_band_default(TEST_SR);
    cfg.bands[0].ratio = 0.5;
    assert_eq!(
        MultibandLr4CrossoverCompressor::new(cfg).err(),
        Some(MultibandLr4Error::InvalidRatio)
    );

    cfg = MultibandLr4Config::three_band_default(TEST_SR);
    cfg.bands[0].knee_width_db = -1.0;
    assert_eq!(
        MultibandLr4CrossoverCompressor::new(cfg).err(),
        Some(MultibandLr4Error::InvalidKneeWidthDb)
    );

    cfg = MultibandLr4Config::three_band_default(TEST_SR);
    cfg.bands[0].attack_ms = 0.0;
    assert_eq!(
        MultibandLr4CrossoverCompressor::new(cfg).err(),
        Some(MultibandLr4Error::InvalidAttackMs)
    );

    cfg = MultibandLr4Config::three_band_default(TEST_SR);
    cfg.bands[0].release_ms = 0.1;
    assert_eq!(
        MultibandLr4CrossoverCompressor::new(cfg).err(),
        Some(MultibandLr4Error::InvalidReleaseMs)
    );

    cfg = MultibandLr4Config::three_band_default(TEST_SR);
    cfg.bands[0].rms_window_ms = 0.1;
    assert_eq!(
        MultibandLr4CrossoverCompressor::new(cfg).err(),
        Some(MultibandLr4Error::InvalidRmsWindowMs)
    );

    cfg = MultibandLr4Config::three_band_default(TEST_SR);
    cfg.bands[0].makeup_gain_db = 30.0;
    assert_eq!(
        MultibandLr4CrossoverCompressor::new(cfg).err(),
        Some(MultibandLr4Error::InvalidMakeupGainDb)
    );

    cfg = MultibandLr4Config::three_band_default(TEST_SR);
    cfg.bands[0].max_expansion_db = 50.0;
    assert_eq!(
        MultibandLr4CrossoverCompressor::new(cfg).err(),
        Some(MultibandLr4Error::InvalidMaxExpansionDb)
    );

    cfg = MultibandLr4Config::three_band_default(TEST_SR);
    cfg.bands[0].stereo_link = 1.5;
    assert_eq!(
        MultibandLr4CrossoverCompressor::new(cfg).err(),
        Some(MultibandLr4Error::InvalidStereoLink)
    );

    cfg = MultibandLr4Config::three_band_default(TEST_SR);
    cfg.dry_wet_mix = -0.2;
    assert_eq!(
        MultibandLr4CrossoverCompressor::new(cfg).err(),
        Some(MultibandLr4Error::InvalidDryWetMix)
    );

    cfg = MultibandLr4Config::three_band_default(TEST_SR);
    cfg.output_gain_db = 48.0;
    assert_eq!(
        MultibandLr4CrossoverCompressor::new(cfg).err(),
        Some(MultibandLr4Error::InvalidOutputGainDb)
    );

    let mut valid_proc =
        match MultibandLr4CrossoverCompressor::new(MultibandLr4Config::three_band_default(TEST_SR))
        {
            Ok(p) => p,
            Err(_) => {
                assert!(false);
                return;
            }
        };
    assert_eq!(
        valid_proc.update_band_config(3, BandDynamicsConfig::default()),
        Err(MultibandLr4Error::InvalidBandIndex)
    );
    assert_eq!(
        valid_proc.set_dry_wet_mix(f64::NAN),
        Err(MultibandLr4Error::InvalidDryWetMix)
    );
    assert_eq!(
        valid_proc.set_output_gain_db(f64::INFINITY),
        Err(MultibandLr4Error::InvalidOutputGainDb)
    );
    assert!(valid_proc.config().dry_wet_mix == 1.0);

    let all_errors = [
        MultibandLr4Error::InvalidSampleRate,
        MultibandLr4Error::InvalidCrossoverFrequency,
        MultibandLr4Error::UnorderedCrossoverFrequencies,
        MultibandLr4Error::InvalidBandIndex,
        MultibandLr4Error::InvalidThresholdDb,
        MultibandLr4Error::InvalidRatio,
        MultibandLr4Error::InvalidKneeWidthDb,
        MultibandLr4Error::InvalidAttackMs,
        MultibandLr4Error::InvalidReleaseMs,
        MultibandLr4Error::InvalidRmsWindowMs,
        MultibandLr4Error::InvalidMakeupGainDb,
        MultibandLr4Error::InvalidMaxExpansionDb,
        MultibandLr4Error::InvalidStereoLink,
        MultibandLr4Error::InvalidDryWetMix,
        MultibandLr4Error::InvalidOutputGainDb,
        MultibandLr4Error::BufferLengthMismatch,
    ];
    for err in all_errors {
        let mut buf = FixedStringBuf::new();
        assert!(write!(&mut buf, "{err}").is_ok());
        assert_eq!(buf.as_str(), err.message());
        assert!(!buf.as_str().is_empty());
        assert!(!buf.as_str().is_ascii());
    }
}
