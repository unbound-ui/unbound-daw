use std::f64::consts::TAU;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::fx_delay_mod::{
    ChorusVoiceCount, DelayModError, DelayRoutingMode, DelaySyncMode, FeedbackPolarity,
    FlangerMode, InterpolationMode, MultiStagePhaser, MultiStagePhaserConfig, NoteDivision,
    PhaserStages, PingPongTapeDelay, PingPongTapeDelayConfig, StereoChorusConfig,
    StereoChorusEnsemble, StereoFlanger, StereoFlangerConfig,
};
use unbound_daw_dsp::{analyze_stereo_slices_detailed, compute_acoustic_delta};

fn default_delay_config() -> PingPongTapeDelayConfig {
    PingPongTapeDelayConfig {
        delay_time_ms: 120.0,
        sync_mode: DelaySyncMode::FreeMs,
        bpm: 120.0,
        routing_mode: DelayRoutingMode::PingPong,
        interpolation: InterpolationMode::Hermite,
        feedback: 0.55,
        tape_drive: 0.45,
        tape_bias: 0.15,
        wow_rate_hz: 0.6,
        wow_depth_ms: 1.2,
        flutter_rate_hz: 6.5,
        flutter_depth_ms: 0.35,
        low_cut_hz: 120.0,
        high_cut_hz: 7_500.0,
        dry_wet: 0.5,
        smoothing_tau_ms: 12.0,
    }
}

fn default_chorus_config() -> StereoChorusConfig {
    StereoChorusConfig {
        voices: ChorusVoiceCount::Four,
        rate_hz: 0.85,
        depth_ms: 4.5,
        base_delay_ms: 12.0,
        stereo_spread: 0.9,
        feedback: 0.25,
        high_pass_hz: 160.0,
        dry_wet: 0.6,
        smoothing_tau_ms: 10.0,
    }
}

fn default_flanger_config() -> StereoFlangerConfig {
    StereoFlangerConfig {
        mode: FlangerMode::Classic,
        polarity: FeedbackPolarity::Positive,
        rate_hz: 0.5,
        depth_ms: 2.5,
        manual_delay_ms: 3.0,
        feedback: 0.65,
        stereo_phase_deg: 90.0,
        dry_wet: 0.55,
        smoothing_tau_ms: 8.0,
    }
}

fn default_phaser_config() -> MultiStagePhaserConfig {
    MultiStagePhaserConfig {
        stages: PhaserStages::Six,
        center_freq_hz: 900.0,
        rate_hz: 0.6,
        depth: 0.8,
        feedback: 0.6,
        stereo_phase_deg: 90.0,
        dry_wet: 0.85,
        smoothing_tau_ms: 8.0,
    }
}

fn synth_broadband_mono_f32(sample_rate_hz: f64, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|i| {
            let t = (i as f64) / sample_rate_hz;
            let s = 0.22 * (TAU * 110.0 * t).sin()
                + 0.20 * (TAU * 330.0 * t).sin()
                + 0.18 * (TAU * 880.0 * t).sin()
                + 0.14 * (TAU * 2_200.0 * t).sin()
                + 0.10 * (TAU * 5_500.0 * t).sin();
            s as f32
        })
        .collect()
}

fn stereo_correlation(left: &[f32], right: &[f32]) -> f64 {
    let mut sum_lr = 0.0_f64;
    let mut sum_ll = 0.0_f64;
    let mut sum_rr = 0.0_f64;
    for (&l, &r) in left.iter().zip(right.iter()) {
        let lf = f64::from(l);
        let rf = f64::from(r);
        sum_lr += lf * rf;
        sum_ll += lf * lf;
        sum_rr += rf * rf;
    }
    let denom = (sum_ll * sum_rr).sqrt();
    if denom <= 1e-12 {
        1.0
    } else {
        (sum_lr / denom).clamp(-1.0, 1.0)
    }
}

fn slice_rms_f32(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    (sum_sq / (samples.len() as f64)).sqrt()
}

#[test]
fn all_four_processors_zero_heap_alloc_and_bounded_under_extreme_feedback() {
    let sr_hz = 48_000.0;
    let mut delay = PingPongTapeDelay::new(default_delay_config(), sr_hz).unwrap();
    let mut chorus = StereoChorusEnsemble::new(default_chorus_config(), sr_hz).unwrap();
    let mut flanger = StereoFlanger::new(default_flanger_config(), sr_hz).unwrap();
    let mut phaser = MultiStagePhaser::new(default_phaser_config(), sr_hz).unwrap();

    let mut in_l = [0.45_f64; BLOCK_FRAMES];
    let mut in_r = [-0.35_f64; BLOCK_FRAMES];
    in_l[7] = f64::NAN;
    in_r[19] = f64::INFINITY;
    in_l[63] = f64::NEG_INFINITY;

    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];

    assert_no_alloc(|| {
        for block in 0..16 {
            let bpm = 90.0 + (block as f64) * 5.0;
            delay.set_bpm(bpm).unwrap();
            delay
                .set_delay_time_ms(40.0 + (block as f64) * 15.0)
                .unwrap();
            delay.set_feedback(0.98).unwrap();
            delay.set_sync_mode(if block % 2 == 0 {
                DelaySyncMode::TempoSync(NoteDivision::DottedEighth)
            } else {
                DelaySyncMode::FreeMs
            });
            delay.set_routing_mode(if block % 3 == 0 {
                DelayRoutingMode::Stereo
            } else {
                DelayRoutingMode::PingPong
            });
            delay.set_interpolation(if block % 2 == 0 {
                InterpolationMode::Hermite
            } else {
                InterpolationMode::Lagrange
            });
            delay
                .process_block(&in_l, &in_r, &mut out_l, &mut out_r)
                .unwrap();

            chorus.set_voices(match block % 3 {
                0 => ChorusVoiceCount::Two,
                1 => ChorusVoiceCount::Three,
                _ => ChorusVoiceCount::Four,
            });
            chorus.set_feedback(0.85).unwrap();
            chorus.set_depth_ms(2.0 + (block as f64) * 0.5).unwrap();
            chorus
                .process_block(&in_l, &in_r, &mut out_l, &mut out_r)
                .unwrap();

            flanger.set_mode(if block % 2 == 0 {
                FlangerMode::Classic
            } else {
                FlangerMode::ThroughZero
            });
            flanger.set_polarity(if block % 2 == 0 {
                FeedbackPolarity::Positive
            } else {
                FeedbackPolarity::Negative
            });
            flanger.set_feedback(0.95).unwrap();
            flanger
                .process_block(&in_l, &in_r, &mut out_l, &mut out_r)
                .unwrap();

            phaser.set_stages(match block % 3 {
                0 => PhaserStages::Four,
                1 => PhaserStages::Six,
                _ => PhaserStages::Eight,
            });
            phaser.set_feedback(0.95).unwrap();
            phaser
                .set_center_freq_hz(300.0 + (block as f64) * 120.0)
                .unwrap();
            phaser
                .process_block(&in_l, &in_r, &mut out_l, &mut out_r)
                .unwrap();
        }
    });

    assert!(out_l.iter().all(|s| s.is_finite() && s.abs() < 4.0));
    assert!(out_r.iter().all(|s| s.is_finite() && s.abs() < 4.0));
}

#[test]
fn offline_and_realtime_chunked_paths_match_sample_for_sample_for_all_four_processors() {
    let sr_hz = 48_000.0;
    let frames = 4_096;
    let in_l = synth_broadband_mono_f32(sr_hz, frames);
    let in_r: Vec<f32> = in_l
        .iter()
        .enumerate()
        .map(|(i, &s)| s * (0.85 - 0.1 * ((i % 7) as f32 / 7.0)))
        .collect();
    let unaligned_chunks = [BLOCK_FRAMES, 37, 91, BLOCK_FRAMES, 64, 193, 17];

    let mut delay_off = PingPongTapeDelay::new(default_delay_config(), sr_hz).unwrap();
    delay_off.set_sync_mode(DelaySyncMode::TempoSync(NoteDivision::Eighth));
    delay_off.set_bpm(132.0).unwrap();
    let mut off_l = vec![0.0_f32; frames];
    let mut off_r = vec![0.0_f32; frames];
    delay_off
        .process_block_f32(&in_l, &in_r, &mut off_l, &mut off_r)
        .unwrap();

    let mut delay_rt = PingPongTapeDelay::new(default_delay_config(), sr_hz).unwrap();
    delay_rt.set_sync_mode(DelaySyncMode::TempoSync(NoteDivision::Eighth));
    delay_rt.set_bpm(132.0).unwrap();
    let mut rt_l = vec![0.0_f32; frames];
    let mut rt_r = vec![0.0_f32; frames];
    let mut offset = 0usize;
    let mut chunk_idx = 0usize;
    while offset < frames {
        let len = unaligned_chunks[chunk_idx % unaligned_chunks.len()].min(frames - offset);
        let end = offset + len;
        delay_rt
            .process_block_f32(
                &in_l[offset..end],
                &in_r[offset..end],
                &mut rt_l[offset..end],
                &mut rt_r[offset..end],
            )
            .unwrap();
        offset = end;
        chunk_idx += 1;
    }
    let max_delay_diff = off_l
        .iter()
        .zip(rt_l.iter())
        .chain(off_r.iter().zip(rt_r.iter()))
        .fold(0.0_f64, |acc, (&a, &b)| {
            acc.max((f64::from(a) - f64::from(b)).abs())
        });
    assert!(
        max_delay_diff <= 1e-6,
        "delay offline/realtime mismatch: {max_delay_diff}"
    );

    delay_rt.reset();
    let mut reset_l = vec![0.0_f32; frames];
    let mut reset_r = vec![0.0_f32; frames];
    delay_rt
        .process_block_f32(&in_l, &in_r, &mut reset_l, &mut reset_r)
        .unwrap();
    assert_eq!(off_l, reset_l);
    assert_eq!(off_r, reset_r);

    let mut chorus_off = StereoChorusEnsemble::new(default_chorus_config(), sr_hz).unwrap();
    let mut chorus_rt = StereoChorusEnsemble::new(default_chorus_config(), sr_hz).unwrap();
    chorus_off
        .process_block_f32(&in_l, &in_r, &mut off_l, &mut off_r)
        .unwrap();
    offset = 0;
    chunk_idx = 0;
    while offset < frames {
        let len = unaligned_chunks[chunk_idx % unaligned_chunks.len()].min(frames - offset);
        let end = offset + len;
        chorus_rt
            .process_block_f32(
                &in_l[offset..end],
                &in_r[offset..end],
                &mut rt_l[offset..end],
                &mut rt_r[offset..end],
            )
            .unwrap();
        offset = end;
        chunk_idx += 1;
    }
    let max_chorus_diff = off_l
        .iter()
        .zip(rt_l.iter())
        .chain(off_r.iter().zip(rt_r.iter()))
        .fold(0.0_f64, |acc, (&a, &b)| {
            acc.max((f64::from(a) - f64::from(b)).abs())
        });
    assert!(
        max_chorus_diff <= 1e-6,
        "chorus offline/realtime mismatch: {max_chorus_diff}"
    );

    let mut flanger_off = StereoFlanger::new(default_flanger_config(), sr_hz).unwrap();
    let mut flanger_rt = StereoFlanger::new(default_flanger_config(), sr_hz).unwrap();
    flanger_off.set_mode(FlangerMode::ThroughZero);
    flanger_rt.set_mode(FlangerMode::ThroughZero);
    flanger_off
        .process_block_f32(&in_l, &in_r, &mut off_l, &mut off_r)
        .unwrap();
    offset = 0;
    chunk_idx = 0;
    while offset < frames {
        let len = unaligned_chunks[chunk_idx % unaligned_chunks.len()].min(frames - offset);
        let end = offset + len;
        flanger_rt
            .process_block_f32(
                &in_l[offset..end],
                &in_r[offset..end],
                &mut rt_l[offset..end],
                &mut rt_r[offset..end],
            )
            .unwrap();
        offset = end;
        chunk_idx += 1;
    }
    let max_flanger_diff = off_l
        .iter()
        .zip(rt_l.iter())
        .chain(off_r.iter().zip(rt_r.iter()))
        .fold(0.0_f64, |acc, (&a, &b)| {
            acc.max((f64::from(a) - f64::from(b)).abs())
        });
    assert!(
        max_flanger_diff <= 1e-6,
        "flanger offline/realtime mismatch: {max_flanger_diff}"
    );

    let mut phaser_off = MultiStagePhaser::new(default_phaser_config(), sr_hz).unwrap();
    let mut phaser_rt = MultiStagePhaser::new(default_phaser_config(), sr_hz).unwrap();
    phaser_off
        .process_block_f32(&in_l, &in_r, &mut off_l, &mut off_r)
        .unwrap();
    offset = 0;
    chunk_idx = 0;
    while offset < frames {
        let len = unaligned_chunks[chunk_idx % unaligned_chunks.len()].min(frames - offset);
        let end = offset + len;
        phaser_rt
            .process_block_f32(
                &in_l[offset..end],
                &in_r[offset..end],
                &mut rt_l[offset..end],
                &mut rt_r[offset..end],
            )
            .unwrap();
        offset = end;
        chunk_idx += 1;
    }
    let max_phaser_diff = off_l
        .iter()
        .zip(rt_l.iter())
        .chain(off_r.iter().zip(rt_r.iter()))
        .fold(0.0_f64, |acc, (&a, &b)| {
            acc.max((f64::from(a) - f64::from(b)).abs())
        });
    assert!(
        max_phaser_diff <= 1e-6,
        "phaser offline/realtime mismatch: {max_phaser_diff}"
    );
}

#[test]
fn ping_pong_delay_alternates_left_right_echoes_and_syncs_to_bpm() {
    let sr = SampleRate::new(48_000).unwrap();
    let sr_hz = f64::from(sr.get());
    let mut cfg = default_delay_config();
    cfg.sync_mode = DelaySyncMode::TempoSync(NoteDivision::Sixteenth);
    cfg.bpm = 120.0;
    cfg.routing_mode = DelayRoutingMode::PingPong;
    cfg.feedback = 0.7;
    cfg.tape_drive = 0.0;
    cfg.wow_depth_ms = 0.0;
    cfg.flutter_depth_ms = 0.0;
    cfg.low_cut_hz = 20.0;
    cfg.high_cut_hz = 18_000.0;
    cfg.dry_wet = 1.0;

    let expected_delay_ms = NoteDivision::Sixteenth.to_delay_ms(120.0);
    assert!((expected_delay_ms - 125.0).abs() < 1e-9);
    let delay_samples = (expected_delay_ms * 0.001 * sr_hz).round() as usize;
    let total_frames = delay_samples * 5;

    let mut in_l = vec![0.0_f32; total_frames];
    let mut in_r = vec![0.0_f32; total_frames];
    for i in 0..64 {
        let env = (std::f64::consts::PI * (i as f64) / 64.0).sin() as f32;
        in_l[i] = 0.8 * env;
        in_r[i] = 0.8 * env;
    }

    let mut out_l = vec![0.0_f32; total_frames];
    let mut out_r = vec![0.0_f32; total_frames];
    let mut delay = PingPongTapeDelay::new(cfg, sr_hz).unwrap();
    delay
        .process_block_f32(&in_l, &in_r, &mut out_l, &mut out_r)
        .unwrap();

    let window = 256;
    let tap1_l = slice_rms_f32(&out_l[delay_samples..delay_samples + window]);
    let tap1_r = slice_rms_f32(&out_r[delay_samples..delay_samples + window]);
    let tap2_l = slice_rms_f32(&out_l[delay_samples * 2..delay_samples * 2 + window]);
    let tap2_r = slice_rms_f32(&out_r[delay_samples * 2..delay_samples * 2 + window]);
    let tap3_l = slice_rms_f32(&out_l[delay_samples * 3..delay_samples * 3 + window]);
    let tap3_r = slice_rms_f32(&out_r[delay_samples * 3..delay_samples * 3 + window]);

    assert!(
        tap1_l > tap1_r * 5.0,
        "tap1 should be predominantly left: L={tap1_l}, R={tap1_r}"
    );
    assert!(
        tap2_r > tap2_l * 5.0,
        "tap2 should be predominantly right: L={tap2_l}, R={tap2_r}"
    );
    assert!(
        tap3_l > tap3_r * 5.0,
        "tap3 should return to left: L={tap3_l}, R={tap3_r}"
    );

    let dry_report = analyze_stereo_slices_detailed(&in_l, &in_r, sr);
    let wet_report = analyze_stereo_slices_detailed(&out_l, &out_r, sr);
    let delta = compute_acoustic_delta(&dry_report, &wet_report);
    assert_eq!(wet_report.core.nan_inf_count, 0);
    assert!(delta.delta_rms_dbfs.abs() > 0.2);
}

#[test]
fn tape_saturation_adds_measurable_upper_band_harmonics_and_smooth_pitch_slewing() {
    let sr = SampleRate::new(48_000).unwrap();
    let sr_hz = f64::from(sr.get());
    let frames = 24_000;
    let in_l: Vec<f32> = (0..frames)
        .map(|i| (0.55 * (TAU * 220.0 * (i as f64) / sr_hz).sin()) as f32)
        .collect();
    let in_r = in_l.clone();

    let mut clean_cfg = default_delay_config();
    clean_cfg.delay_time_ms = 25.0;
    clean_cfg.routing_mode = DelayRoutingMode::Stereo;
    clean_cfg.feedback = 0.5;
    clean_cfg.tape_drive = 0.0;
    clean_cfg.wow_depth_ms = 0.0;
    clean_cfg.flutter_depth_ms = 0.0;
    clean_cfg.high_cut_hz = 16_000.0;
    clean_cfg.dry_wet = 1.0;

    let mut sat_cfg = clean_cfg;
    sat_cfg.tape_drive = 0.9;
    sat_cfg.tape_bias = 0.25;

    let mut clean_delay = PingPongTapeDelay::new(clean_cfg, sr_hz).unwrap();
    let mut sat_delay = PingPongTapeDelay::new(sat_cfg, sr_hz).unwrap();

    let mut clean_l = vec![0.0_f32; frames];
    let mut clean_r = vec![0.0_f32; frames];
    let mut sat_l = vec![0.0_f32; frames];
    let mut sat_r = vec![0.0_f32; frames];

    clean_delay
        .process_block_f32(&in_l, &in_r, &mut clean_l, &mut clean_r)
        .unwrap();
    sat_delay
        .process_block_f32(&in_l, &in_r, &mut sat_l, &mut sat_r)
        .unwrap();

    let clean_report = analyze_stereo_slices_detailed(&clean_l[4_000..], &clean_r[4_000..], sr);
    let sat_report = analyze_stereo_slices_detailed(&sat_l[4_000..], &sat_r[4_000..], sr);
    let delta = compute_acoustic_delta(&clean_report, &sat_report);

    assert!(
        delta.delta_band_energies.mid_dbfs > 3.0 || delta.delta_band_energies.high_dbfs > 3.0,
        "expected tape saturation harmonics to raise mid/high energy: mid={:.2} dB, high={:.2} dB",
        delta.delta_band_energies.mid_dbfs,
        delta.delta_band_energies.high_dbfs
    );

    let mut slew_delay = PingPongTapeDelay::new(clean_cfg, sr_hz).unwrap();
    let mut slew_l = vec![0.0_f32; BLOCK_FRAMES * 12];
    let mut slew_r = vec![0.0_f32; BLOCK_FRAMES * 12];
    for b in 0..12 {
        let start = b * BLOCK_FRAMES;
        let end = start + BLOCK_FRAMES;
        if b == 4 {
            slew_delay.set_delay_time_ms(80.0).unwrap();
        }
        slew_delay
            .process_block_f32(
                &in_l[start..end],
                &in_r[start..end],
                &mut slew_l[start..end],
                &mut slew_r[start..end],
            )
            .unwrap();
    }
    let max_step = slew_l
        .windows(2)
        .fold(0.0_f32, |acc, w| acc.max((w[1] - w[0]).abs()));
    assert!(
        max_step < 0.25,
        "expected smooth pitch slewing without zipper discontinuity, got max_step={max_step}"
    );
}

#[test]
fn chorus_and_flanger_produce_measurable_stereo_decorrelation_and_polarity_inversion() {
    let sr = SampleRate::new(48_000).unwrap();
    let sr_hz = f64::from(sr.get());
    let frames = 48_000;
    let mono = synth_broadband_mono_f32(sr_hz, frames);

    let baseline = analyze_stereo_slices_detailed(&mono, &mono, sr);
    let base_corr = stereo_correlation(&mono, &mono);
    assert!((base_corr - 1.0).abs() < 1e-6);

    let mut chorus = StereoChorusEnsemble::new(default_chorus_config(), sr_hz).unwrap();
    let mut chorus_l = vec![0.0_f32; frames];
    let mut chorus_r = vec![0.0_f32; frames];
    chorus
        .process_block_f32(&mono, &mono, &mut chorus_l, &mut chorus_r)
        .unwrap();

    let chorus_corr = stereo_correlation(&chorus_l[4_000..], &chorus_r[4_000..]);
    let chorus_report = analyze_stereo_slices_detailed(&chorus_l, &chorus_r, sr);
    let chorus_delta = compute_acoustic_delta(&baseline, &chorus_report);
    assert!(
        chorus_corr < 0.92,
        "expected chorus stereo decorrelation < 0.92, got {chorus_corr:.4}"
    );
    assert!(
        chorus_delta.delta_rms_dbfs.abs() > 0.1
            || chorus_delta.delta_band_energies.high_dbfs.abs() > 0.1
    );

    let mut flanger_pos_cfg = default_flanger_config();
    flanger_pos_cfg.polarity = FeedbackPolarity::Positive;
    let mut flanger_neg_cfg = flanger_pos_cfg;
    flanger_neg_cfg.polarity = FeedbackPolarity::Negative;

    let mut flanger_pos = StereoFlanger::new(flanger_pos_cfg, sr_hz).unwrap();
    let mut flanger_neg = StereoFlanger::new(flanger_neg_cfg, sr_hz).unwrap();

    let mut pos_l = vec![0.0_f32; frames];
    let mut pos_r = vec![0.0_f32; frames];
    let mut neg_l = vec![0.0_f32; frames];
    let mut neg_r = vec![0.0_f32; frames];

    flanger_pos
        .process_block_f32(&mono, &mono, &mut pos_l, &mut pos_r)
        .unwrap();
    flanger_neg
        .process_block_f32(&mono, &mono, &mut neg_l, &mut neg_r)
        .unwrap();

    let flanger_corr = stereo_correlation(&pos_l[4_000..], &pos_r[4_000..]);
    assert!(
        flanger_corr < 0.95,
        "expected flanger stereo decorrelation < 0.95, got {flanger_corr:.4}"
    );

    let pos_report = analyze_stereo_slices_detailed(&pos_l, &pos_r, sr);
    let neg_report = analyze_stereo_slices_detailed(&neg_l, &neg_r, sr);
    let polarity_delta = compute_acoustic_delta(&pos_report, &neg_report);
    let total_band_shift = polarity_delta.delta_band_energies.low_dbfs.abs()
        + polarity_delta.delta_band_energies.mid_dbfs.abs()
        + polarity_delta.delta_band_energies.high_dbfs.abs();
    assert!(
        total_band_shift > 0.5,
        "expected positive vs negative flanger polarity shift, got {total_band_shift:.3} dB"
    );
}

#[test]
fn phaser_four_six_eight_stages_produce_distinct_notch_spectra() {
    let sr = SampleRate::new(48_000).unwrap();
    let sr_hz = f64::from(sr.get());
    let frames = 24_000;
    let mono = synth_broadband_mono_f32(sr_hz, frames);
    let baseline = analyze_stereo_slices_detailed(&mono, &mono, sr);

    let mut reports = Vec::with_capacity(3);
    for stages in [PhaserStages::Four, PhaserStages::Six, PhaserStages::Eight] {
        let mut cfg = default_phaser_config();
        cfg.stages = stages;
        cfg.center_freq_hz = 880.0;
        cfg.depth = 0.0;
        cfg.feedback = 0.7;
        cfg.dry_wet = 1.0;

        let mut phaser = MultiStagePhaser::new(cfg, sr_hz).unwrap();
        let mut out_l = vec![0.0_f32; frames];
        let mut out_r = vec![0.0_f32; frames];
        phaser
            .process_block_f32(&mono, &mono, &mut out_l, &mut out_r)
            .unwrap();
        reports.push(analyze_stereo_slices_detailed(&out_l, &out_r, sr));
    }

    for report in &reports {
        assert_eq!(report.core.nan_inf_count, 0);
        let delta = compute_acoustic_delta(&baseline, report);
        let shift = delta.delta_band_energies.low_dbfs.abs()
            + delta.delta_band_energies.mid_dbfs.abs()
            + delta.delta_band_energies.high_dbfs.abs();
        assert!(
            shift > 0.25,
            "expected measurable phaser spectral delta, got {shift:.3} dB"
        );
    }

    let delta_4_vs_6 = compute_acoustic_delta(&reports[0], &reports[1]);
    let delta_6_vs_8 = compute_acoustic_delta(&reports[1], &reports[2]);
    let diff_4_6 = delta_4_vs_6.delta_band_energies.low_dbfs.abs()
        + delta_4_vs_6.delta_band_energies.mid_dbfs.abs()
        + delta_4_vs_6.delta_band_energies.high_dbfs.abs()
        + delta_4_vs_6.delta_rms_dbfs.abs();
    let diff_6_8 = delta_6_vs_8.delta_band_energies.low_dbfs.abs()
        + delta_6_vs_8.delta_band_energies.mid_dbfs.abs()
        + delta_6_vs_8.delta_band_energies.high_dbfs.abs()
        + delta_6_vs_8.delta_rms_dbfs.abs();

    assert!(
        diff_4_6 > 0.05 && diff_6_8 > 0.05,
        "expected distinct 4/6/8-stage responses: 4v6={diff_4_6:.4}, 6v8={diff_6_8:.4}"
    );
}

#[test]
fn fail_fast_validation_rejects_invalid_configs_and_mismatched_buffers() {
    let bad_sr = PingPongTapeDelay::new(default_delay_config(), 1_000.0);
    assert!(matches!(
        bad_sr,
        Err(DelayModError::InvalidSampleRate { .. })
    ));

    let mut bad_delay = default_delay_config();
    bad_delay.feedback = 1.2;
    assert!(matches!(
        PingPongTapeDelay::new(bad_delay, 48_000.0),
        Err(DelayModError::OutOfRangeParam {
            field: "feedback",
            ..
        })
    ));

    let mut bad_filter = default_delay_config();
    bad_filter.low_cut_hz = 1_200.0;
    bad_filter.high_cut_hz = 800.0;
    assert!(matches!(
        PingPongTapeDelay::new(bad_filter, 48_000.0),
        Err(DelayModError::InvalidFilterRange { .. })
    ));

    let mut bad_phaser = default_phaser_config();
    bad_phaser.center_freq_hz = 7_900.0;
    assert!(matches!(
        MultiStagePhaser::new(bad_phaser, 12_000.0),
        Err(DelayModError::FrequencyExceedsNyquist {
            field: "center_freq_hz",
            ..
        })
    ));

    let mut chorus = StereoChorusEnsemble::new(default_chorus_config(), 48_000.0).unwrap();
    let mut out_l = [0.0_f64; 16];
    let mut out_r = [0.0_f64; 16];
    let err = chorus
        .process_block(&[0.0; 16], &[0.0; 8], &mut out_l, &mut out_r)
        .unwrap_err();
    assert!(matches!(err, DelayModError::BufferLengthMismatch { .. }));
}
