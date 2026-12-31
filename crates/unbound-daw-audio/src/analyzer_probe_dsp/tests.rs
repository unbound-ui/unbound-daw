use core::f32::consts::PI;

use super::{
    AnalyzerProbeConfig, AnalyzerProbeDsp, AnalyzerProbeSnapshot, BandEnergyProbe, Biquad,
    DEFAULT_BAND_CUTOFFS_HZ, DENORMAL_THRESHOLD, PROBE_BAND_COUNT, PeakHoldState, SILENCE_DB,
    SILENCE_LUFS, SlidingWindow, energy_to_db, linear_to_db, mean_square_to_lufs, sanitize_sample,
};

fn assert_copy_static<T: Copy>() {}

fn sine_block(freq_hz: f32, sample_rate_hz: f32, amplitude: f32, frames: usize) -> [f32; 512] {
    let mut out = [0.0_f32; 512];
    let n = frames.min(out.len());
    for (i, slot) in out.iter_mut().take(n).enumerate() {
        let phase = 2.0 * PI * freq_hz * (i as f32) / sample_rate_hz;
        *slot = amplitude * phase.sin();
    }
    out
}

#[test]
fn dsp_types_are_copy_and_stack_only() {
    assert_copy_static::<AnalyzerProbeConfig>();
    assert_copy_static::<AnalyzerProbeSnapshot>();
    assert_copy_static::<PeakHoldState>();
    assert_copy_static::<SlidingWindow<64>>();
    assert_copy_static::<Biquad>();
    assert_copy_static::<BandEnergyProbe<64>>();
    assert_copy_static::<AnalyzerProbeDsp<64>>();
    assert!(core::mem::size_of::<AnalyzerProbeDsp<64>>() > 0);
}

#[test]
fn sanitize_filters_nan_inf_and_denormals() {
    assert_eq!(sanitize_sample(f32::NAN), 0.0);
    assert_eq!(sanitize_sample(f32::INFINITY), 0.0);
    assert_eq!(sanitize_sample(f32::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_sample(DENORMAL_THRESHOLD * 0.1), 0.0);
    assert_eq!(sanitize_sample(-DENORMAL_THRESHOLD * 0.1), 0.0);
    assert_eq!(sanitize_sample(0.5), 0.5);
    assert_eq!(sanitize_sample(-0.25), -0.25);
}

#[test]
fn db_and_lufs_conversions_handle_boundaries() {
    assert_eq!(linear_to_db(0.0), SILENCE_DB);
    assert_eq!(linear_to_db(f32::NAN), SILENCE_DB);
    assert!((linear_to_db(1.0) - 0.0).abs() < 1.0e-4);
    assert!((linear_to_db(0.5) - (-6.0206)).abs() < 1.0e-2);
    assert_eq!(energy_to_db(0.0), SILENCE_DB);
    assert_eq!(energy_to_db(f64::NAN), SILENCE_DB);
    assert!((energy_to_db(1.0) - 0.0).abs() < 1.0e-4);
    assert_eq!(mean_square_to_lufs(0.0), SILENCE_LUFS);
    assert_eq!(mean_square_to_lufs(f64::INFINITY), SILENCE_LUFS);
    assert!((mean_square_to_lufs(1.0) - (-0.691)).abs() < 1.0e-3);
}

#[test]
fn sliding_window_tracks_fixed_length_and_wraps_cleanly() {
    let mut win: SlidingWindow<4> = SlidingWindow::new();
    assert!(win.is_empty());
    assert!(!win.is_full());
    assert_eq!(win.rms(), 0.0);

    win.push(1.0);
    win.push(1.0);
    assert_eq!(win.len(), 2);
    assert!((win.rms() - 1.0).abs() < 1.0e-5);

    win.push(0.0);
    win.push(0.0);
    assert!(win.is_full());
    assert!((win.rms() - 0.707_106_77).abs() < 1.0e-4);

    win.push(0.0);
    win.push(0.0);
    win.push(0.0);
    win.push(0.0);
    assert_eq!(win.len(), 4);
    assert!(win.rms() < 1.0e-6);

    win.push(0.5);
    win.push(0.5);
    win.push(0.5);
    win.push(0.5);
    assert!((win.rms() - 0.5).abs() < 1.0e-5);

    win.reset();
    assert!(win.is_empty());
    assert_eq!(win.rms(), 0.0);
}

#[test]
fn peak_hold_holds_then_decays_smoothly() {
    let mut hold = PeakHoldState::new(48_000.0, 10.0, 40.0);
    let peak = hold.push(0.8);
    assert!((peak - 0.8).abs() < 1.0e-6);
    assert_eq!(hold.hold_counter(), 480);

    for _ in 0..480 {
        let current = hold.push(0.0);
        assert!((current - 0.8).abs() < 1.0e-6);
    }

    let mut last = hold.held_peak();
    for _ in 0..2_000 {
        let current = hold.push(0.0);
        assert!(current <= last + 1.0e-7);
        assert!(current.is_finite());
        last = current;
    }
    assert!(last < 0.8);
    assert!(last > 0.0);

    hold.reset();
    assert_eq!(hold.held_peak(), 0.0);
    assert_eq!(hold.hold_counter(), 0);
}

#[test]
fn silence_produces_floor_snapshot() {
    let mut dsp: AnalyzerProbeDsp<64> = AnalyzerProbeDsp::from_sample_rate(48_000.0);
    let input = [0.0_f32; 128];
    let mut out_l = [1.0_f32; 128];
    let mut out_r = [1.0_f32; 128];
    let snap = dsp.process_stereo_block(&input, &input, &mut out_l, &mut out_r);

    assert_eq!(snap.peak_linear, 0.0);
    assert_eq!(snap.peak_db, SILENCE_DB);
    assert_eq!(snap.rms_linear, 0.0);
    assert_eq!(snap.rms_db, SILENCE_DB);
    assert_eq!(snap.lufs_momentary, SILENCE_LUFS);
    assert_eq!(snap.lufs_short_term, SILENCE_LUFS);
    assert_eq!(snap.crest_factor_db, 0.0);
    assert_eq!(snap.frames_processed, 128);
    assert!(!snap.bypassed);
    for &sample in &out_l {
        assert_eq!(sample, 0.0);
    }
}

#[test]
fn probe_sanitizes_corrupted_audio_without_poisoning_state() {
    let mut dsp: AnalyzerProbeDsp<32> = AnalyzerProbeDsp::from_sample_rate(48_000.0);
    let bad_l = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0e-30, 0.25];
    let bad_r = [0.5, f32::NAN, -1.0e-32, f32::INFINITY, -0.25];
    let mut out_l = [0.0_f32; 5];
    let mut out_r = [0.0_f32; 5];

    let snap = dsp.process_stereo_block(&bad_l, &bad_r, &mut out_l, &mut out_r);
    assert_eq!(snap.nan_inf_sanitized_count, 5);
    assert!(snap.peak_linear.is_finite());
    assert!(snap.peak_db.is_finite());
    assert!(snap.rms_linear.is_finite());
    assert!(snap.lufs_momentary.is_finite());
    assert!(snap.lufs_short_term.is_finite());
    for i in 0..5 {
        assert!(out_l[i].is_finite());
        assert!(out_r[i].is_finite());
    }
    assert_eq!(out_l[0], 0.0);
    assert_eq!(out_l[1], 0.0);
    assert_eq!(out_l[2], 0.0);
    assert_eq!(out_l[3], 0.0);
    assert_eq!(out_l[4], 0.25);
    assert_eq!(out_r[4], -0.25);
}

#[test]
fn bypass_passes_clean_audio_and_freezes_meter_state() {
    let mut dsp: AnalyzerProbeDsp<64> = AnalyzerProbeDsp::from_sample_rate(48_000.0);
    let sig = [0.5_f32; 64];
    let mut out_l = [0.0_f32; 64];
    let mut out_r = [0.0_f32; 64];

    let active_snap = dsp.process_stereo_block(&sig, &sig, &mut out_l, &mut out_r);
    assert_eq!(active_snap.frames_processed, 64);
    assert!((active_snap.rms_linear - 0.5).abs() < 1.0e-4);

    dsp.set_bypass(true);
    assert!(dsp.is_bypassed());
    let bypass_in = [0.9_f32, f32::NAN, -0.3, 0.1];
    let mut bypass_out_l = [0.0_f32; 4];
    let mut bypass_out_r = [0.0_f32; 4];
    let bypass_snap =
        dsp.process_stereo_block(&bypass_in, &bypass_in, &mut bypass_out_l, &mut bypass_out_r);

    assert!(bypass_snap.bypassed);
    assert_eq!(bypass_snap.frames_processed, 64);
    assert!((bypass_snap.rms_linear - active_snap.rms_linear).abs() < 1.0e-6);
    assert_eq!(bypass_out_l[0], 0.9);
    assert_eq!(bypass_out_l[1], 0.0);
    assert_eq!(bypass_out_l[2], -0.3);
    assert_eq!(bypass_out_l[3], 0.1);
    assert_eq!(bypass_snap.nan_inf_sanitized_count, 2);
}

#[test]
fn sine_wave_measures_expected_peak_rms_crest_and_lufs() {
    let sr = 48_000.0_f32;
    let mut dsp: AnalyzerProbeDsp<256> = AnalyzerProbeDsp::from_sample_rate(sr);
    let sig = sine_block(1_000.0, sr, 0.5, 512);
    let mut out_l = [0.0_f32; 512];
    let mut out_r = [0.0_f32; 512];
    let snap = dsp.process_stereo_block(&sig, &sig, &mut out_l, &mut out_r);

    assert!((snap.peak_linear - 0.5).abs() < 1.0e-2);
    let expected_rms = 0.5 * core::f32::consts::FRAC_1_SQRT_2;
    assert!((snap.rms_linear - expected_rms).abs() < 2.0e-2);
    assert!(snap.crest_factor_db > 2.5 && snap.crest_factor_db < 3.6);
    assert!(snap.lufs_momentary > -20.0 && snap.lufs_momentary < -2.0);
    assert!(snap.lufs_short_term > -20.0 && snap.lufs_short_term < -2.0);
}

#[test]
fn band_energy_probe_distinguishes_low_and_high_tones() {
    let sr = 48_000.0_f32;
    let mut low_probe: BandEnergyProbe<256> = BandEnergyProbe::new(sr, DEFAULT_BAND_CUTOFFS_HZ);
    let mut high_probe: BandEnergyProbe<256> = BandEnergyProbe::new(sr, DEFAULT_BAND_CUTOFFS_HZ);

    let low_sig = sine_block(80.0, sr, 0.6, 512);
    let high_sig = sine_block(10_000.0, sr, 0.6, 512);

    for _ in 0..4 {
        for &s in &low_sig {
            low_probe.process_sample(s as f64);
        }
        for &s in &high_sig {
            high_probe.process_sample(s as f64);
        }
    }

    assert_eq!(low_probe.dominant_band(), 0);
    assert_eq!(high_probe.dominant_band(), PROBE_BAND_COUNT - 1);
    let low_db = low_probe.band_db();
    let high_db = high_probe.band_db();
    assert!(low_db[0] > low_db[PROBE_BAND_COUNT - 1] + 20.0);
    assert!(high_db[PROBE_BAND_COUNT - 1] > high_db[0] + 20.0);
}

#[test]
fn config_sanitization_clamps_invalid_values() {
    let cfg = AnalyzerProbeConfig {
        sample_rate_hz: f32::NAN,
        peak_hold_ms: -50.0,
        peak_decay_db_per_sec: f32::INFINITY,
        bypass: false,
        band_cutoffs_hz: [f32::NAN, 10.0, 999_999.0],
    }
    .sanitized();

    assert!(cfg.sample_rate_hz.is_finite() && cfg.sample_rate_hz >= 8_000.0);
    assert!(cfg.peak_hold_ms.is_finite() && cfg.peak_hold_ms >= 0.0);
    assert!(cfg.peak_decay_db_per_sec.is_finite() && cfg.peak_decay_db_per_sec >= 0.0);
    assert!(cfg.band_cutoffs_hz[0] < cfg.band_cutoffs_hz[1]);
    assert!(cfg.band_cutoffs_hz[1] < cfg.band_cutoffs_hz[2]);
    assert!(cfg.band_cutoffs_hz[2] <= cfg.sample_rate_hz * 0.45);
}

#[test]
fn short_term_lufs_rolls_over_100ms_blocks() {
    let sr = 8_000.0_f32;
    let mut dsp: AnalyzerProbeDsp<64> = AnalyzerProbeDsp::from_sample_rate(sr);
    let sig = sine_block(1_000.0, sr, 0.4, 512);
    let mut out = [0.0_f32; 512];

    for _ in 0..8 {
        dsp.process_mono_block(&sig, &mut out);
    }
    let loud_snap = dsp.snapshot();
    assert!(loud_snap.lufs_short_term.is_finite());
    assert!(loud_snap.lufs_short_term > -25.0);
    assert_eq!(dsp.frames_processed(), 4_096);

    dsp.reset();
    let reset_snap = dsp.snapshot();
    assert_eq!(reset_snap.frames_processed, 0);
    assert_eq!(reset_snap.peak_linear, 0.0);
    assert_eq!(reset_snap.lufs_short_term, SILENCE_LUFS);
}

#[test]
fn stereo_in_place_matches_block_processing() {
    let mut a: AnalyzerProbeDsp<16> = AnalyzerProbeDsp::from_sample_rate(48_000.0);
    let mut b: AnalyzerProbeDsp<16> = AnalyzerProbeDsp::from_sample_rate(48_000.0);
    let in_l = [0.1_f32, -0.2, 0.3, -0.4, 0.5, -0.6, 0.7, -0.8];
    let in_r = [0.2_f32, 0.1, -0.4, 0.3, -0.6, 0.5, -0.8, 0.7];
    let mut out_l = [0.0_f32; 8];
    let mut out_r = [0.0_f32; 8];
    let mut inplace_l = in_l;
    let mut inplace_r = in_r;

    let snap_a = a.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r);
    let snap_b = b.process_stereo_in_place(&mut inplace_l, &mut inplace_r);

    assert_eq!(out_l, inplace_l);
    assert_eq!(out_r, inplace_r);
    assert_eq!(snap_a.peak_linear, snap_b.peak_linear);
    assert_eq!(snap_a.rms_linear, snap_b.rms_linear);
    assert_eq!(snap_a.lufs_momentary, snap_b.lufs_momentary);
    assert_eq!(snap_a.frames_processed, snap_b.frames_processed);
}
