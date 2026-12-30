#[path = "../src/analyzer_probe_dsp/mod.rs"]
mod analyzer_probe_dsp;

use core::f32::consts::{FRAC_1_SQRT_2, PI};

use analyzer_probe_dsp::{
    AnalyzerProbeConfig, AnalyzerProbeDsp, AnalyzerProbeSnapshot, BandEnergyProbe, Biquad,
    DEFAULT_BAND_CUTOFFS_HZ, DEFAULT_PEAK_DECAY_DB_PER_SEC, DEFAULT_PEAK_HOLD_MS,
    DEFAULT_SAMPLE_RATE_HZ, DENORMAL_THRESHOLD, DENORMAL_THRESHOLD_F64, KWeightingStage,
    LUFS_BLOCK_COUNT, LUFS_OFFSET_DB, MAX_DB, MAX_SAMPLE_RATE_HZ, MIN_SAMPLE_RATE_HZ,
    PROBE_BAND_COUNT, PeakHoldState, SILENCE_DB, SILENCE_LUFS, SlidingWindow, energy_to_db,
    linear_to_db, mean_square_to_lufs, sanitize_sample, sanitize_sample_f64,
};

fn assert_copy_types<T: Copy>() {}

fn fill_sine(buf: &mut [f32], freq_hz: f32, sample_rate_hz: f32, amplitude: f32) {
    for (idx, sample) in buf.iter_mut().enumerate() {
        let phase = 2.0 * PI * freq_hz * (idx as f32) / sample_rate_hz;
        *sample = amplitude * phase.sin();
    }
}

fn assert_snapshot_all_finite(snap: &AnalyzerProbeSnapshot) {
    assert!(snap.peak_linear.is_finite());
    assert!(snap.peak_db.is_finite());
    assert!(snap.peak_hold_linear.is_finite());
    assert!(snap.peak_hold_db.is_finite());
    assert!(snap.rms_linear.is_finite());
    assert!(snap.rms_db.is_finite());
    assert!(snap.lufs_momentary.is_finite());
    assert!(snap.lufs_short_term.is_finite());
    assert!(snap.crest_factor_db.is_finite());
    for idx in 0..PROBE_BAND_COUNT {
        assert!(snap.band_rms[idx].is_finite());
        assert!(snap.band_db[idx].is_finite());
    }
}

#[test]
fn integration_public_types_are_copy_and_stack_resident() {
    assert_copy_types::<AnalyzerProbeConfig>();
    assert_copy_types::<AnalyzerProbeSnapshot>();
    assert_copy_types::<PeakHoldState>();
    assert_copy_types::<SlidingWindow<64>>();
    assert_copy_types::<Biquad>();
    assert_copy_types::<KWeightingStage>();
    assert_copy_types::<BandEnergyProbe<64>>();
    assert_copy_types::<AnalyzerProbeDsp<64>>();
    assert!(core::mem::size_of::<AnalyzerProbeDsp<64>>() > 0);
}

#[test]
fn integration_sanitize_f32_and_f64_boundaries() {
    assert_eq!(sanitize_sample(f32::NAN), 0.0);
    assert_eq!(sanitize_sample(f32::INFINITY), 0.0);
    assert_eq!(sanitize_sample(f32::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_sample(DENORMAL_THRESHOLD * 0.5), 0.0);
    assert_eq!(sanitize_sample(-DENORMAL_THRESHOLD * 0.5), 0.0);
    assert_eq!(sanitize_sample(DENORMAL_THRESHOLD), DENORMAL_THRESHOLD);
    assert_eq!(sanitize_sample(-DENORMAL_THRESHOLD), -DENORMAL_THRESHOLD);
    assert_eq!(sanitize_sample(0.75), 0.75);
    assert_eq!(sanitize_sample(-0.125), -0.125);

    assert_eq!(sanitize_sample_f64(f64::NAN), 0.0);
    assert_eq!(sanitize_sample_f64(f64::INFINITY), 0.0);
    assert_eq!(sanitize_sample_f64(f64::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_sample_f64(DENORMAL_THRESHOLD_F64 * 0.5), 0.0);
    assert_eq!(sanitize_sample_f64(-DENORMAL_THRESHOLD_F64 * 0.5), 0.0);
    assert_eq!(
        sanitize_sample_f64(DENORMAL_THRESHOLD_F64),
        DENORMAL_THRESHOLD_F64
    );
    assert_eq!(sanitize_sample_f64(-0.5), -0.5);
}

#[test]
fn integration_db_and_lufs_conversion_bounds() {
    assert_eq!(linear_to_db(0.0), SILENCE_DB);
    assert_eq!(linear_to_db(f32::NAN), SILENCE_DB);
    assert_eq!(linear_to_db(f32::INFINITY), SILENCE_DB);
    assert_eq!(linear_to_db(f32::NEG_INFINITY), SILENCE_DB);
    assert_eq!(linear_to_db(DENORMAL_THRESHOLD * 0.1), SILENCE_DB);
    assert!((linear_to_db(-1.0) - 0.0).abs() < 1.0e-4);
    assert!((linear_to_db(0.5) - (-6.0206)).abs() < 1.0e-2);
    assert_eq!(linear_to_db(1.0e6), MAX_DB);

    assert_eq!(energy_to_db(0.0), SILENCE_DB);
    assert_eq!(energy_to_db(-1.0), SILENCE_DB);
    assert_eq!(energy_to_db(f64::NAN), SILENCE_DB);
    assert_eq!(energy_to_db(f64::INFINITY), SILENCE_DB);
    assert!((energy_to_db(1.0) - 0.0).abs() < 1.0e-4);
    assert!((energy_to_db(0.25) - (-6.0206)).abs() < 1.0e-2);
    assert_eq!(energy_to_db(1.0e10), MAX_DB);

    assert_eq!(mean_square_to_lufs(0.0), SILENCE_LUFS);
    assert_eq!(mean_square_to_lufs(-0.5), SILENCE_LUFS);
    assert_eq!(mean_square_to_lufs(f64::NAN), SILENCE_LUFS);
    assert_eq!(mean_square_to_lufs(f64::INFINITY), SILENCE_LUFS);
    assert_eq!(mean_square_to_lufs(f64::NEG_INFINITY), SILENCE_LUFS);
    assert!((mean_square_to_lufs(1.0) - LUFS_OFFSET_DB).abs() < 1.0e-3);
    assert_eq!(mean_square_to_lufs(1.0e10), MAX_DB);
}

#[test]
fn integration_peak_hold_timing_retrigger_and_zero_decay() {
    let mut hold = PeakHoldState::new(48_000.0, 5.0, 20.0);
    assert_eq!(hold.push(f32::NAN), 0.0);
    assert_eq!(hold.push(f32::INFINITY), 0.0);
    assert_eq!(hold.push(DENORMAL_THRESHOLD * 0.1), 0.0);

    assert!((hold.push(0.5) - 0.5).abs() < 1.0e-6);
    assert_eq!(hold.hold_counter(), 240);

    for _ in 0..100 {
        let current = hold.push(0.1);
        assert!((current - 0.5).abs() < 1.0e-6);
    }
    assert_eq!(hold.hold_counter(), 140);

    assert!((hold.push(0.8) - 0.8).abs() < 1.0e-6);
    assert_eq!(hold.hold_counter(), 240);

    for _ in 0..240 {
        assert!((hold.push(0.0) - 0.8).abs() < 1.0e-6);
    }

    for _ in 0..24_000 {
        hold.push(0.0);
    }
    let after_half_sec_db = linear_to_db(hold.held_peak()) - linear_to_db(0.8);
    assert!(after_half_sec_db < -8.0 && after_half_sec_db > -12.0);

    hold.set_timing(48_000.0, 0.0, 0.0);
    assert!((hold.push(0.9) - 0.9).abs() < 1.0e-6);
    for _ in 0..500 {
        assert!((hold.push(0.0) - 0.9).abs() < 1.0e-6);
    }

    hold.set_timing(f32::NAN, -10.0, f32::INFINITY);
    hold.reset();
    assert_eq!(hold.held_peak(), 0.0);
    assert_eq!(hold.hold_counter(), 0);
}

#[test]
fn integration_sliding_window_zero_len_and_long_drift_stability() {
    let mut zero_win: SlidingWindow<0> = SlidingWindow::new();
    zero_win.push(1.0);
    zero_win.push(f64::NAN);
    assert_eq!(zero_win.len(), 0);
    assert!(zero_win.is_empty());
    assert!(zero_win.is_full());
    assert_eq!(zero_win.mean_square(), 0.0);
    assert_eq!(zero_win.rms(), 0.0);

    let mut win: SlidingWindow<32> = SlidingWindow::new();
    for cycle in 0..200 {
        let val = if cycle % 2 == 0 { 0.8 } else { 0.2 };
        for _ in 0..32 {
            win.push(val);
        }
        assert!((win.rms() - (val as f32)).abs() < 1.0e-5);
    }

    win.push(f64::NAN);
    win.push(f64::INFINITY);
    win.push(f64::NEG_INFINITY);
    win.push(DENORMAL_THRESHOLD_F64 * 0.1);
    assert!(win.mean_square().is_finite());
    assert!(win.rms().is_finite());
}

#[test]
fn integration_peak_rms_crest_and_stereo_cancellation() {
    let sr = 48_000.0_f32;
    let mut dsp: AnalyzerProbeDsp<256> = AnalyzerProbeDsp::from_sample_rate(sr);

    let dc = [0.5_f32; 512];
    let mut out_l = [0.0_f32; 512];
    let mut out_r = [0.0_f32; 512];
    let dc_snap = dsp.process_stereo_block(&dc, &dc, &mut out_l, &mut out_r);
    assert_snapshot_all_finite(&dc_snap);
    assert!((dc_snap.peak_linear - 0.5).abs() < 1.0e-5);
    assert!((dc_snap.rms_linear - 0.5).abs() < 1.0e-5);
    assert!(dc_snap.crest_factor_db < 0.1);

    let silent = [0.0_f32; 512];
    let after_dc = dsp.process_stereo_block(&silent, &silent, &mut out_l, &mut out_r);
    assert_eq!(after_dc.peak_linear, 0.0);
    assert_eq!(after_dc.peak_db, SILENCE_DB);
    assert!(after_dc.peak_hold_linear >= 0.49);

    dsp.reset();
    let mut sine = [0.0_f32; 512];
    fill_sine(&mut sine, 1_000.0, sr, 0.6);
    let sine_snap = dsp.process_stereo_block(&sine, &sine, &mut out_l, &mut out_r);
    assert_snapshot_all_finite(&sine_snap);
    assert!((sine_snap.peak_linear - 0.6).abs() < 1.0e-2);
    let expected_rms = 0.6 * FRAC_1_SQRT_2;
    assert!((sine_snap.rms_linear - expected_rms).abs() < 2.0e-2);
    assert!(sine_snap.crest_factor_db > 2.5 && sine_snap.crest_factor_db < 3.5);

    dsp.reset();
    let mut neg_sine = [0.0_f32; 512];
    for i in 0..512 {
        neg_sine[i] = -sine[i];
    }
    let cancel_snap = dsp.process_stereo_block(&sine, &neg_sine, &mut out_l, &mut out_r);
    assert_snapshot_all_finite(&cancel_snap);
    assert!((cancel_snap.peak_linear - 0.6).abs() < 1.0e-2);
    assert_eq!(cancel_snap.rms_linear, 0.0);
    assert_eq!(cancel_snap.rms_db, SILENCE_DB);
    assert!(cancel_snap.lufs_momentary > SILENCE_LUFS);
}

#[test]
fn integration_k_weighting_emphasizes_presence_and_attenuates_sub() {
    let sr = 48_000.0_f32;
    let mut sub_probe: AnalyzerProbeDsp<512> = AnalyzerProbeDsp::from_sample_rate(sr);
    let mut mid_probe: AnalyzerProbeDsp<512> = AnalyzerProbeDsp::from_sample_rate(sr);
    let mut high_probe: AnalyzerProbeDsp<512> = AnalyzerProbeDsp::from_sample_rate(sr);

    let mut sub_buf = [0.0_f32; 1024];
    let mut mid_buf = [0.0_f32; 1024];
    let mut high_buf = [0.0_f32; 1024];
    let mut out = [0.0_f32; 1024];

    fill_sine(&mut sub_buf, 20.0, sr, 0.5);
    fill_sine(&mut mid_buf, 1_000.0, sr, 0.5);
    fill_sine(&mut high_buf, 4_000.0, sr, 0.5);

    let mut sub_snap = AnalyzerProbeSnapshot::default();
    let mut mid_snap = AnalyzerProbeSnapshot::default();
    let mut high_snap = AnalyzerProbeSnapshot::default();
    for _ in 0..4 {
        sub_snap = sub_probe.process_mono_block(&sub_buf, &mut out);
        mid_snap = mid_probe.process_mono_block(&mid_buf, &mut out);
        high_snap = high_probe.process_mono_block(&high_buf, &mut out);
    }

    assert_snapshot_all_finite(&sub_snap);
    assert_snapshot_all_finite(&mid_snap);
    assert_snapshot_all_finite(&high_snap);
    assert!(sub_snap.lufs_momentary < mid_snap.lufs_momentary - 3.0);
    assert!(high_snap.lufs_momentary > mid_snap.lufs_momentary + 2.0);
}

#[test]
fn integration_short_term_lufs_rolls_through_full_ring() {
    let sr = 8_000.0_f32;
    let mut dsp: AnalyzerProbeDsp<64> = AnalyzerProbeDsp::from_sample_rate(sr);
    let mut tone = [0.0_f32; 800];
    let mut out = [0.0_f32; 800];
    fill_sine(&mut tone, 1_000.0, sr, 0.5);

    for _ in 0..LUFS_BLOCK_COUNT {
        dsp.process_mono_block(&tone, &mut out);
    }
    let loud_snap = dsp.snapshot();
    assert_snapshot_all_finite(&loud_snap);
    assert!(loud_snap.lufs_short_term > -15.0);
    assert_eq!(loud_snap.frames_processed, (LUFS_BLOCK_COUNT as u64) * 800);

    let silence = [0.0_f32; 800];
    for _ in 0..LUFS_BLOCK_COUNT {
        dsp.process_mono_block(&silence, &mut out);
    }
    let quiet_snap = dsp.snapshot();
    assert_snapshot_all_finite(&quiet_snap);
    assert_eq!(quiet_snap.lufs_short_term, SILENCE_LUFS);
    assert_eq!(quiet_snap.lufs_momentary, SILENCE_LUFS);
}

#[test]
fn integration_band_energy_probe_identifies_all_four_bands() {
    let sr = 48_000.0_f32;
    let freqs = [80.0_f32, 400.0, 2_500.0, 10_000.0];
    let mut buf = [0.0_f32; 512];

    for (expected_band, &freq) in freqs.iter().enumerate() {
        let mut probe: BandEnergyProbe<256> = BandEnergyProbe::new(sr, DEFAULT_BAND_CUTOFFS_HZ);
        fill_sine(&mut buf, freq, sr, 0.5);
        for _ in 0..8 {
            for &sample in &buf {
                probe.process_sample(sample as f64);
            }
        }
        assert_eq!(probe.dominant_band(), expected_band);
        let rms = probe.band_rms();
        let db = probe.band_db();
        assert!(rms[expected_band] > 0.05);
        assert!(db[expected_band] > SILENCE_DB + 20.0);

        probe.set_cutoffs(sr, [200.0, 1_500.0, 6_000.0]);
        probe.reset();
        for &value in &probe.band_rms() {
            assert_eq!(value, 0.0);
        }
        for &value in &probe.band_db() {
            assert_eq!(value, SILENCE_DB);
        }
    }
}

#[test]
fn integration_nan_inf_denormal_sanitization_and_recovery() {
    let mut biquad = Biquad::high_pass(48_000.0, 100.0, FRAC_1_SQRT_2 as f64);
    assert_eq!(biquad.process(f64::NAN), 0.0);
    assert_eq!(biquad.process(f64::INFINITY), 0.0);
    assert_eq!(biquad.process(f64::NEG_INFINITY), 0.0);
    assert_eq!(biquad.process(DENORMAL_THRESHOLD_F64 * 0.1), 0.0);
    let recovered = biquad.process(0.5);
    assert!(recovered.is_finite());

    let mut dsp: AnalyzerProbeDsp<64> = AnalyzerProbeDsp::from_sample_rate(48_000.0);
    let corrupted_l = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        DENORMAL_THRESHOLD * 0.1,
        -DENORMAL_THRESHOLD * 0.1,
        0.25,
    ];
    let corrupted_r = [
        -0.5,
        f32::NAN,
        DENORMAL_THRESHOLD * 0.25,
        f32::INFINITY,
        f32::NEG_INFINITY,
        -0.25,
    ];
    let mut out_l = [1.0_f32; 6];
    let mut out_r = [1.0_f32; 6];
    let snap = dsp.process_stereo_block(&corrupted_l, &corrupted_r, &mut out_l, &mut out_r);

    assert_eq!(snap.nan_inf_sanitized_count, 6);
    assert_eq!(dsp.nan_inf_sanitized_count(), 6);
    assert_snapshot_all_finite(&snap);
    assert_eq!(out_l, [0.0, 0.0, 0.0, 0.0, 0.0, 0.25]);
    assert_eq!(out_r, [-0.5, 0.0, 0.0, 0.0, 0.0, -0.25]);

    let mut clean = [0.0_f32; 512];
    let mut clean_out_l = [0.0_f32; 512];
    let mut clean_out_r = [0.0_f32; 512];
    fill_sine(&mut clean, 1_000.0, 48_000.0, 0.5);
    let recovery_snap =
        dsp.process_stereo_block(&clean, &clean, &mut clean_out_l, &mut clean_out_r);
    assert_snapshot_all_finite(&recovery_snap);
    assert_eq!(recovery_snap.nan_inf_sanitized_count, 6);
    assert!((recovery_snap.peak_linear - 0.5).abs() < 1.0e-2);
    assert!(recovery_snap.rms_linear > 0.3);
}

#[test]
fn integration_bypass_passthrough_across_all_processing_apis() {
    let start_bypassed_cfg = AnalyzerProbeConfig {
        sample_rate_hz: 48_000.0,
        peak_hold_ms: DEFAULT_PEAK_HOLD_MS,
        peak_decay_db_per_sec: DEFAULT_PEAK_DECAY_DB_PER_SEC,
        bypass: true,
        band_cutoffs_hz: DEFAULT_BAND_CUTOFFS_HZ,
    };
    let mut dsp: AnalyzerProbeDsp<64> = AnalyzerProbeDsp::new(start_bypassed_cfg);
    assert!(dsp.is_bypassed());
    assert!(dsp.snapshot().bypassed);

    let input_l = [0.4_f32, f32::NAN, DENORMAL_THRESHOLD * 0.1, -0.2];
    let input_r = [-0.3_f32, 0.7, f32::INFINITY, 0.1];
    let mut out_l = [0.0_f32; 4];
    let mut out_r = [0.0_f32; 4];
    let init_snap = dsp.process_stereo_block(&input_l, &input_r, &mut out_l, &mut out_r);
    assert!(init_snap.bypassed);
    assert_eq!(init_snap.frames_processed, 0);
    assert_eq!(init_snap.peak_linear, 0.0);
    assert_eq!(init_snap.rms_linear, 0.0);
    assert_eq!(init_snap.nan_inf_sanitized_count, 2);
    assert_eq!(out_l, [0.4, 0.0, 0.0, -0.2]);
    assert_eq!(out_r, [-0.3, 0.7, 0.0, 0.1]);

    dsp.set_bypass(false);
    assert!(!dsp.is_bypassed());
    let active_sig = [0.5_f32; 64];
    let mut act_l = [0.0_f32; 64];
    let mut act_r = [0.0_f32; 64];
    let active_snap = dsp.process_stereo_block(&active_sig, &active_sig, &mut act_l, &mut act_r);
    assert!(!active_snap.bypassed);
    assert_eq!(active_snap.frames_processed, 64);
    assert!((active_snap.rms_linear - 0.5).abs() < 1.0e-4);

    dsp.set_bypass(true);
    let mut inplace_l = [0.9_f32, f32::NEG_INFINITY, -0.5, 0.2];
    let mut inplace_r = [0.1_f32, 0.2, f32::NAN, -0.8];
    let inplace_snap = dsp.process_stereo_in_place(&mut inplace_l, &mut inplace_r);
    assert!(inplace_snap.bypassed);
    assert_eq!(inplace_snap.frames_processed, 64);
    assert_eq!(inplace_snap.rms_linear, active_snap.rms_linear);
    assert_eq!(inplace_snap.peak_linear, active_snap.peak_linear);
    assert_eq!(inplace_snap.peak_hold_linear, active_snap.peak_hold_linear);
    assert_eq!(inplace_snap.lufs_momentary, active_snap.lufs_momentary);
    assert_eq!(inplace_snap.lufs_short_term, active_snap.lufs_short_term);
    assert_eq!(inplace_snap.band_rms, active_snap.band_rms);
    assert_eq!(inplace_l, [0.9, 0.0, -0.5, 0.2]);
    assert_eq!(inplace_r, [0.1, 0.2, 0.0, -0.8]);
    assert_eq!(inplace_snap.nan_inf_sanitized_count, 4);

    let mono_in = [0.3_f32, f32::NAN, -0.6, DENORMAL_THRESHOLD * 0.2];
    let mut mono_out = [0.0_f32; 4];
    let mono_snap = dsp.process_mono_block(&mono_in, &mut mono_out);
    assert!(mono_snap.bypassed);
    assert_eq!(mono_snap.frames_processed, 64);
    assert_eq!(mono_out, [0.3, 0.0, -0.6, 0.0]);
    assert_eq!(mono_snap.nan_inf_sanitized_count, 6);

    let (fl, fr) = dsp.process_frame_stereo(0.25, f32::INFINITY);
    assert_eq!((fl, fr), (0.25, 0.0));
    assert_eq!(dsp.frames_processed(), 64);
    assert_eq!(dsp.nan_inf_sanitized_count(), 7);

    dsp.reset();
    assert!(dsp.is_bypassed());
    assert!(dsp.snapshot().bypassed);
    assert_eq!(dsp.frames_processed(), 0);
    assert_eq!(dsp.nan_inf_sanitized_count(), 0);
    assert_eq!(dsp.snapshot().lufs_short_term, SILENCE_LUFS);
}

#[test]
fn integration_block_size_invariance_and_mismatched_slices() {
    let mut whole: AnalyzerProbeDsp<64> = AnalyzerProbeDsp::from_sample_rate(48_000.0);
    let mut chunked: AnalyzerProbeDsp<64> = AnalyzerProbeDsp::from_sample_rate(48_000.0);

    let mut sig_l = [0.0_f32; 128];
    let mut sig_r = [0.0_f32; 128];
    fill_sine(&mut sig_l, 440.0, 48_000.0, 0.5);
    fill_sine(&mut sig_r, 880.0, 48_000.0, 0.4);

    let mut out_l_whole = [0.0_f32; 128];
    let mut out_r_whole = [0.0_f32; 128];
    let snap_whole = whole.process_stereo_block(&sig_l, &sig_r, &mut out_l_whole, &mut out_r_whole);

    let mut out_l_chunk = [0.0_f32; 128];
    let mut out_r_chunk = [0.0_f32; 128];
    let mut snap_chunk = AnalyzerProbeSnapshot::default();
    for start in (0..128).step_by(32) {
        let end = start + 32;
        snap_chunk = chunked.process_stereo_block(
            &sig_l[start..end],
            &sig_r[start..end],
            &mut out_l_chunk[start..end],
            &mut out_r_chunk[start..end],
        );
    }

    assert_eq!(out_l_whole, out_l_chunk);
    assert_eq!(out_r_whole, out_r_chunk);
    assert_eq!(snap_whole.frames_processed, snap_chunk.frames_processed);
    assert!((snap_whole.rms_linear - snap_chunk.rms_linear).abs() < 1.0e-6);
    assert!((snap_whole.peak_hold_linear - snap_chunk.peak_hold_linear).abs() < 1.0e-6);
    assert!((snap_whole.lufs_momentary - snap_chunk.lufs_momentary).abs() < 1.0e-5);
    assert!((snap_whole.lufs_short_term - snap_chunk.lufs_short_term).abs() < 1.0e-5);
    for idx in 0..PROBE_BAND_COUNT {
        assert!((snap_whole.band_rms[idx] - snap_chunk.band_rms[idx]).abs() < 1.0e-6);
    }

    let mut short_out_l = [0.0_f32; 3];
    let mut short_out_r = [0.0_f32; 5];
    let mismatch_snap =
        whole.process_stereo_block(&sig_l, &sig_r, &mut short_out_l, &mut short_out_r);
    assert_eq!(mismatch_snap.frames_processed, 128 + 3);

    let mut ip_l = [0.1_f32, 0.2, 0.3, 0.4];
    let mut ip_r = [0.5_f32, 0.6];
    let ip_snap = whole.process_stereo_in_place(&mut ip_l, &mut ip_r);
    assert_eq!(ip_snap.frames_processed, 128 + 5);

    let mut mono_out = [0.0_f32; 2];
    let mono_snap = whole.process_mono_block(&sig_l, &mut mono_out);
    assert_eq!(mono_snap.frames_processed, 128 + 7);
}

#[test]
fn integration_dynamic_config_updates_and_sanitization() {
    let mut dsp: AnalyzerProbeDsp<64> = AnalyzerProbeDsp::default();
    assert_eq!(dsp.config().sample_rate_hz, DEFAULT_SAMPLE_RATE_HZ);

    dsp.set_config(AnalyzerProbeConfig {
        sample_rate_hz: 1_000.0,
        peak_hold_ms: -20.0,
        peak_decay_db_per_sec: f32::NAN,
        bypass: false,
        band_cutoffs_hz: [f32::NEG_INFINITY, 10.0, 999_999.0],
    });
    let low_cfg = dsp.config();
    assert_eq!(low_cfg.sample_rate_hz, MIN_SAMPLE_RATE_HZ);
    assert_eq!(low_cfg.peak_hold_ms, DEFAULT_PEAK_HOLD_MS);
    assert_eq!(low_cfg.peak_decay_db_per_sec, DEFAULT_PEAK_DECAY_DB_PER_SEC);
    assert!(low_cfg.band_cutoffs_hz[0] < low_cfg.band_cutoffs_hz[1]);
    assert!(low_cfg.band_cutoffs_hz[1] < low_cfg.band_cutoffs_hz[2]);
    assert!(low_cfg.band_cutoffs_hz[2] <= MIN_SAMPLE_RATE_HZ * 0.45);

    dsp.set_config(AnalyzerProbeConfig {
        sample_rate_hz: 999_999.0,
        peak_hold_ms: 99_999.0,
        peak_decay_db_per_sec: 999.0,
        bypass: true,
        band_cutoffs_hz: [100.0, 500.0, 2_000.0],
    });
    let high_cfg = dsp.config();
    assert_eq!(high_cfg.sample_rate_hz, MAX_SAMPLE_RATE_HZ);
    assert_eq!(high_cfg.peak_hold_ms, 10_000.0);
    assert_eq!(high_cfg.peak_decay_db_per_sec, 120.0);
    assert!(high_cfg.bypass);
    assert!(dsp.snapshot().bypassed);
}
