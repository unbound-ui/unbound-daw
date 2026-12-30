use std::collections::BTreeSet;
use std::f64::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use crate::numeric_stability::count_subnormals_f32;
use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};

use super::{
    AnalogColorMode, DelayInterpolationMode, FeedbackTopology, LfoWaveform, MODFX_DSP_MAX_TAPS,
    MODFX_FREQ_RESPONSE_BINS, ModEffectKind, ModFxCompiledRuntimePlan, ModFxDspError,
    ModFxDspPatchSnapshot, ModInsertionPoint, MultiTapBbdModDspEngine, PlannedTapRuntime,
};

fn goertzel_power(samples: &[f32], sample_rate: f64, target_hz: f64) -> f64 {
    let n = samples.len();
    if n == 0 {
        return 0.0;
    }
    let omega = TAU * target_hz / sample_rate;
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    for (idx, &s) in samples.iter().enumerate() {
        let x = f64::from(s);
        let angle = omega * (idx as f64);
        re += x * angle.cos();
        im -= x * angle.sin();
    }
    let scale = 2.0 / (n as f64);
    (re * scale).powi(2) + (im * scale).powi(2)
}

fn dft_bin(samples: &[f32], k: usize) -> (f64, f64) {
    let n = samples.len() as f64;
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    for (i, &s) in samples.iter().enumerate() {
        let angle = TAU * (k as f64) * (i as f64) / n;
        let x = f64::from(s);
        re += x * angle.cos();
        im -= x * angle.sin();
    }
    (re, im)
}

fn generate_white_noise(len: usize, seed: u64, amp: f64) -> Vec<f32> {
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(seed));
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        out.push((rng.next_f64_bipolar() * amp) as f32);
    }
    out
}

fn full_load_patch_and_plan(sample_rate: u32) -> (ModFxDspPatchSnapshot, ModFxCompiledRuntimePlan) {
    let sr = f64::from(sample_rate);
    let mut patch = ModFxDspPatchSnapshot {
        interp_mode: DelayInterpolationMode::LagrangeCubic,
        ..Default::default()
    };
    patch.feedback.topology = FeedbackTopology::CrossMatrix;
    patch.feedback.matrix_ll = 0.35;
    patch.feedback.matrix_lr = 0.25;
    patch.feedback.matrix_rl = -0.25;
    patch.feedback.matrix_rr = 0.35;
    patch.feedback.feedback_high_cut_hz = 7500.0;
    patch.feedback.feedback_low_cut_hz = 120.0;
    patch.feedback.feedback_resonance_q = 1.4;
    patch.feedback.diffusion_amount = 0.65;
    patch.feedback.diffusion_size_ms = 10.0;

    patch.color.mode = AnalogColorMode::AnalogTape;
    patch.color.drive_db = 4.5;
    patch.color.bbd_stages = 2048;
    patch.color.tape_wow_depth = 0.4;
    patch.color.tape_flutter_depth = 0.35;
    patch.color.tape_age_damping = 0.4;
    patch.color.noise_floor_db = -84.0;

    patch.mod_stages[0].enabled = true;
    patch.mod_stages[0].kind = ModEffectKind::PhaserAllpass;
    patch.mod_stages[0].insertion = ModInsertionPoint::InFeedback;
    patch.mod_stages[0].lfo_waveform = LfoWaveform::Sine;
    patch.mod_stages[0].rate_hz = 0.6;
    patch.mod_stages[0].depth = 0.7;
    patch.mod_stages[0].feedback = 0.45;
    patch.mod_stages[0].phaser_stages = 8;
    patch.mod_stages[0].mix = 0.5;

    patch.mod_stages[1].enabled = true;
    patch.mod_stages[1].kind = ModEffectKind::BbdChorusDimension;
    patch.mod_stages[1].insertion = ModInsertionPoint::PostDelay;
    patch.mod_stages[1].lfo_waveform = LfoWaveform::Triangle;
    patch.mod_stages[1].rate_hz = 0.45;
    patch.mod_stages[1].depth = 0.6;
    patch.mod_stages[1].dimension_cross_mix = 0.7;
    patch.mod_stages[1].mix = 0.55;

    patch.ducking.enabled = true;
    patch.ducking.use_external_sidechain = true;
    patch.ducking.threshold_db = -20.0;
    patch.ducking.ratio = 4.0;
    patch.ducking.max_depth_db = 18.0;
    patch.ducking.attack_ms = 5.0;
    patch.ducking.release_ms = 120.0;
    patch.ducking.sidechain_hpf_hz = 90.0;

    patch.stereo_width = 1.25;
    patch.dry_wet_mix = 0.65;
    patch.output_trim_db = -0.5;

    let mut plan = ModFxCompiledRuntimePlan {
        sample_rate,
        bpm: 124.0,
        ..Default::default()
    };
    for (i, tap) in plan.taps.iter_mut().enumerate() {
        let pan_norm = (i as f64) / ((MODFX_DSP_MAX_TAPS - 1) as f64);
        let angle = pan_norm * std::f64::consts::FRAC_PI_2;
        *tap = PlannedTapRuntime {
            enabled: true,
            delay_samples: ((25.0 + (i as f64) * 37.5) * 0.001 * sr),
            gain_linear: (0.75 / (1.0 + (i as f32) * 0.15)),
            pan_l: angle.cos() as f32,
            pan_r: angle.sin() as f32,
            polarity_sign: if i % 4 == 3 { -1.0 } else { 1.0 },
            feedback_send: 0.25,
            high_cut_hz: 12_000.0 - (i as f32) * 300.0,
            low_cut_hz: 60.0 + (i as f32) * 10.0,
        };
    }
    plan.lfo_plans[0].rate_hz = 0.6;
    plan.lfo_plans[0].phase_inc_per_sample = 0.6 / sr;
    plan.lfo_plans[0].initial_phase_l_norm = 0.0;
    plan.lfo_plans[0].initial_phase_r_norm = 0.25;
    plan.lfo_plans[1].rate_hz = 0.45;
    plan.lfo_plans[1].phase_inc_per_sample = 0.45 / sr;
    plan.lfo_plans[1].initial_phase_l_norm = 0.1;
    plan.lfo_plans[1].initial_phase_r_norm = 0.35;

    (patch, plan)
}

#[test]
fn rt_zero_alloc_1000_blocks_full_load() {
    let sr = 48_000_u32;
    let mut engine = MultiTapBbdModDspEngine::new(sr, RenderSeed::new(0x8580_0001))
        .ok()
        .unwrap();
    let (mut patch, plan) = full_load_patch_and_plan(sr);
    engine.apply_plan_and_params(&patch, &plan);

    let mut in_l = [0.0_f32; BLOCK_FRAMES];
    let mut in_r = [0.0_f32; BLOCK_FRAMES];
    let mut sc_l = [0.0_f32; BLOCK_FRAMES];
    let mut sc_r = [0.0_f32; BLOCK_FRAMES];
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    let snap = assert_no_alloc(|| {
        let mut last = engine.telemetry_snapshot();
        for blk in 0..1000_usize {
            if blk == 333 {
                patch.color.mode = AnalogColorMode::VintageBbd;
                patch.mod_stages[1].kind = ModEffectKind::StereoFlanger;
                patch.mod_stages[1].thru_zero_flange = true;
                engine.apply_plan_and_params(&patch, &plan);
            } else if blk == 666 {
                patch.color.mode = AnalogColorMode::AnalogTape;
                patch.mod_stages[1].kind = ModEffectKind::BbdChorusDimension;
                engine.apply_plan_and_params(&patch, &plan);
            }
            for i in 0..BLOCK_FRAMES {
                let t = ((blk * BLOCK_FRAMES + i) as f64) / f64::from(sr);
                in_l[i] = (0.35 * (TAU * 330.0 * t).sin()) as f32;
                in_r[i] = (0.35 * (TAU * 440.0 * t).sin()) as f32;
                sc_l[i] = (0.4 * (TAU * 180.0 * t).sin()) as f32;
                sc_r[i] = (0.4 * (TAU * 180.0 * t).sin()) as f32;
            }
            if let Ok(s) = engine.process_block(
                &in_l,
                &in_r,
                Some(&sc_l),
                Some(&sc_r),
                &mut out_l,
                &mut out_r,
            ) {
                last = s;
            }
        }
        last
    });

    assert!(snap.input_peak_l.is_finite());
    assert!(snap.wet_peak_l.is_finite());
    assert!(snap.ducking_gain_reduction_db <= 0.0);
    assert!(snap.stereo_correlation.is_finite());
}

#[test]
fn rt_chunked_vs_offline_max_abs_diff_le_1e6() {
    let sr = 48_000_u32;
    let seed = RenderSeed::new(0x8580_0002);
    let total_len = 4096_usize;
    let in_l = generate_white_noise(total_len, 0x1001, 0.45);
    let in_r = generate_white_noise(total_len, 0x1002, 0.45);
    let sc_l = generate_white_noise(total_len, 0x1003, 0.5);
    let sc_r = generate_white_noise(total_len, 0x1004, 0.5);

    let (patch, plan) = full_load_patch_and_plan(sr);

    let mut off_engine = MultiTapBbdModDspEngine::new(sr, seed).ok().unwrap();
    off_engine.apply_plan_and_params(&patch, &plan);
    let (off_l, off_r, _) = off_engine
        .process_offline_stereo(&in_l, &in_r, Some(&sc_l), Some(&sc_r))
        .ok()
        .unwrap();

    for chunk_size in [32_usize, 64, 128, 256] {
        let mut rt_engine = MultiTapBbdModDspEngine::new(sr, seed).ok().unwrap();
        rt_engine.apply_plan_and_params(&patch, &plan);
        let mut rt_l = vec![0.0_f32; total_len];
        let mut rt_r = vec![0.0_f32; total_len];

        let mut pos = 0_usize;
        while pos < total_len {
            let end = (pos + chunk_size).min(total_len);
            rt_engine
                .process_block(
                    &in_l[pos..end],
                    &in_r[pos..end],
                    Some(&sc_l[pos..end]),
                    Some(&sc_r[pos..end]),
                    &mut rt_l[pos..end],
                    &mut rt_r[pos..end],
                )
                .ok()
                .unwrap();
            pos = end;
        }

        let mut max_diff = 0.0_f32;
        for i in 0..total_len {
            max_diff = max_diff
                .max((rt_l[i] - off_l[i]).abs())
                .max((rt_r[i] - off_r[i]).abs());
        }
        assert!(
            max_diff <= 1e-6,
            "chunk_size={chunk_size} max_abs_diff={max_diff}"
        );
    }
}

#[test]
fn fractional_delay_lagrange_and_thiran_accuracy() {
    let sr = 48_000_u32;
    let target_delay = 10.35_f64;
    let len = 512_usize;
    let mut impulse = vec![0.0_f32; len];
    impulse[0] = 1.0;

    for mode in [
        DelayInterpolationMode::LagrangeCubic,
        DelayInterpolationMode::ThiranAllpass,
    ] {
        let mut patch = ModFxDspPatchSnapshot {
            interp_mode: mode,
            dry_wet_mix: 1.0,
            ..Default::default()
        };
        patch.feedback.matrix_ll = 0.0;
        patch.feedback.matrix_rr = 0.0;
        patch.feedback.feedback_high_cut_hz = 20_000.0;
        patch.feedback.feedback_low_cut_hz = 20.0;

        let mut plan = ModFxCompiledRuntimePlan {
            sample_rate: sr,
            ..Default::default()
        };
        for t in &mut plan.taps {
            t.enabled = false;
        }
        plan.taps[0] = PlannedTapRuntime {
            enabled: true,
            delay_samples: target_delay,
            gain_linear: 1.0,
            pan_l: 1.0,
            pan_r: 1.0,
            polarity_sign: 1.0,
            feedback_send: 0.0,
            high_cut_hz: 23_000.0,
            low_cut_hz: 15.0,
        };

        let mut engine = MultiTapBbdModDspEngine::new(sr, RenderSeed::new(0x8580_0003))
            .ok()
            .unwrap();
        engine.apply_plan_and_params(&patch, &plan);
        let (out_l, _, _) = engine
            .process_offline_stereo(&impulse, &impulse, None, None)
            .ok()
            .unwrap();

        let (re1, im1) = dft_bin(&out_l, 2);
        let (re2, im2) = dft_bin(&out_l, 3);
        let p1 = im1.atan2(re1);
        let p2 = im2.atan2(re2);
        let mut dp = p2 - p1;
        while dp > std::f64::consts::PI {
            dp -= TAU;
        }
        while dp < -std::f64::consts::PI {
            dp += TAU;
        }
        let d_omega = TAU / (len as f64);
        let group_delay = -dp / d_omega;
        let gd_err = (group_delay - target_delay).abs();
        assert!(
            gd_err <= 0.05,
            "mode={mode:?} group_delay={group_delay:.4} err={gd_err:.4}"
        );

        if matches!(mode, DelayInterpolationMode::ThiranAllpass) {
            let mut max_mag_err_db = 0.0_f64;
            for k in 1..(len / 2) {
                let (re, im) = dft_bin(&out_l, k);
                let mag = (re * re + im * im).sqrt();
                let mag_db = (20.0 * mag.max(1e-12).log10()).abs();
                max_mag_err_db = max_mag_err_db.max(mag_db);
            }
            assert!(
                max_mag_err_db <= 0.1,
                "Thiran flatness error exceeded 0.1 dB: {max_mag_err_db:.4} dB"
            );
        }
    }
}

#[test]
fn feedback_matrix_pingpong_and_self_oscillation_bounded() {
    let sr = 48_000_u32;
    let delay_samples = 400_usize;
    let len = 2400_usize;
    let mut in_l = vec![0.0_f32; len];
    let mut in_r = vec![0.0_f32; len];
    in_l[0] = 0.8;
    in_r[0] = 0.8;

    let mut patch = ModFxDspPatchSnapshot {
        dry_wet_mix: 1.0,
        ..Default::default()
    };
    patch.feedback.topology = FeedbackTopology::PingPong;
    patch.feedback.matrix_ll = 0.65;
    patch.feedback.matrix_rr = 0.65;
    patch.feedback.matrix_lr = 0.65;
    patch.feedback.matrix_rl = 0.65;
    patch.feedback.feedback_high_cut_hz = 20_000.0;
    patch.feedback.feedback_low_cut_hz = 20.0;

    let mut plan = ModFxCompiledRuntimePlan {
        sample_rate: sr,
        ..Default::default()
    };
    for t in &mut plan.taps {
        t.enabled = false;
    }
    plan.taps[0] = PlannedTapRuntime {
        enabled: true,
        delay_samples: delay_samples as f64,
        gain_linear: 1.0,
        pan_l: 1.0,
        pan_r: 1.0,
        polarity_sign: 1.0,
        feedback_send: 1.0,
        high_cut_hz: 23_000.0,
        low_cut_hz: 15.0,
    };

    let mut engine = MultiTapBbdModDspEngine::new(sr, RenderSeed::new(0x8580_0004))
        .ok()
        .unwrap();
    engine.apply_plan_and_params(&patch, &plan);
    let (out_l, out_r, _) = engine
        .process_offline_stereo(&in_l, &in_r, None, None)
        .ok()
        .unwrap();

    let peak_around = |buf: &[f32], center: usize| -> f32 {
        buf[(center - 8)..=(center + 8)]
            .iter()
            .fold(0.0_f32, |acc, &x| acc.max(x.abs()))
    };

    assert!(peak_around(&out_l, delay_samples) > 0.5);
    assert!(peak_around(&out_r, delay_samples) < 0.05);
    assert!(peak_around(&out_r, delay_samples * 2) > 0.3);
    assert!(peak_around(&out_l, delay_samples * 2) < 0.05);
    assert!(peak_around(&out_l, delay_samples * 3) > 0.15);
    assert!(peak_around(&out_r, delay_samples * 3) < 0.05);

    patch.feedback.matrix_lr = 1.10;
    patch.feedback.matrix_rl = 1.10;
    let mut osc_engine = MultiTapBbdModDspEngine::new(sr, RenderSeed::new(0x8580_0005))
        .ok()
        .unwrap();
    osc_engine.apply_plan_and_params(&patch, &plan);
    let long_len = 24_000_usize;
    let mut pulse = vec![0.0_f32; long_len];
    pulse[0] = 0.9;
    let (osc_l, osc_r, _) = osc_engine
        .process_offline_stereo(&pulse, &pulse, None, None)
        .ok()
        .unwrap();

    for (&sl, &sr_v) in osc_l.iter().zip(osc_r.iter()) {
        assert!(sl.is_finite() && sr_v.is_finite());
        assert!(sl.abs() <= 2.0 && sr_v.abs() <= 2.0);
    }
}

#[test]
fn bbd_clock_bandwidth_darkens_with_longer_delay() {
    let sr = 48_000_u32;
    let len = 16_384_usize;
    let high_tone: Vec<f32> = (0..len)
        .map(|n| (0.4 * (TAU * 5500.0 * (n as f64) / f64::from(sr)).sin()) as f32)
        .collect();

    let mut energies = [0.0_f64; 3];
    for (idx, &delay_ms) in [20.0_f64, 65.0, 140.0].iter().enumerate() {
        let mut patch = ModFxDspPatchSnapshot {
            dry_wet_mix: 1.0,
            ..Default::default()
        };
        patch.feedback.matrix_ll = 0.0;
        patch.feedback.matrix_rr = 0.0;
        patch.color.mode = AnalogColorMode::VintageBbd;
        patch.color.bbd_stages = 2048;
        patch.color.drive_db = 2.0;
        patch.color.noise_floor_db = -120.0;

        let mut plan = ModFxCompiledRuntimePlan {
            sample_rate: sr,
            ..Default::default()
        };
        plan.bbd_cutoff_hz = 0.0;
        for t in &mut plan.taps {
            t.enabled = false;
        }
        plan.taps[0] = PlannedTapRuntime {
            enabled: true,
            delay_samples: delay_ms * 0.001 * f64::from(sr),
            gain_linear: 1.0,
            pan_l: 1.0,
            pan_r: 1.0,
            polarity_sign: 1.0,
            feedback_send: 0.0,
            high_cut_hz: 22_000.0,
            low_cut_hz: 20.0,
        };

        let mut engine = MultiTapBbdModDspEngine::new(sr, RenderSeed::new(0x8580_0006))
            .ok()
            .unwrap();
        engine.apply_plan_and_params(&patch, &plan);
        let (out_l, _, _) = engine
            .process_offline_stereo(&high_tone, &high_tone, None, None)
            .ok()
            .unwrap();

        energies[idx] = goertzel_power(&out_l[8000..15_000], f64::from(sr), 5500.0);
    }

    assert!(
        energies[0] > energies[1] * 1.5 && energies[1] > energies[2] * 1.5,
        "expected monotonic BBD HF darkening: {energies:?}"
    );
}

#[test]
fn tape_wow_flutter_fm_sidebands_and_age_damping() {
    let sr = 48_000_u32;
    let len = 24_000_usize;
    let carrier_hz = 1000.0_f64;
    let sine: Vec<f32> = (0..len)
        .map(|n| (0.45 * (TAU * carrier_hz * (n as f64) / f64::from(sr)).sin()) as f32)
        .collect();

    let mut patch = ModFxDspPatchSnapshot {
        dry_wet_mix: 1.0,
        ..Default::default()
    };
    patch.feedback.matrix_ll = 0.0;
    patch.feedback.matrix_rr = 0.0;
    patch.color.mode = AnalogColorMode::AnalogTape;
    patch.color.drive_db = 2.0;
    patch.color.tape_wow_depth = 0.6;
    patch.color.tape_flutter_depth = 0.7;
    patch.color.tape_age_damping = 0.0;

    let mut plan = ModFxCompiledRuntimePlan {
        sample_rate: sr,
        ..Default::default()
    };
    for t in &mut plan.taps {
        t.enabled = false;
    }
    plan.taps[0] = PlannedTapRuntime {
        enabled: true,
        delay_samples: 480.0,
        gain_linear: 1.0,
        pan_l: 1.0,
        pan_r: 1.0,
        polarity_sign: 1.0,
        feedback_send: 0.0,
        high_cut_hz: 22_000.0,
        low_cut_hz: 20.0,
    };

    let mut engine = MultiTapBbdModDspEngine::new(sr, RenderSeed::new(0x8580_0007))
        .ok()
        .unwrap();
    engine.apply_plan_and_params(&patch, &plan);
    let (out_l, _, _) = engine
        .process_offline_stereo(&sine, &sine, None, None)
        .ok()
        .unwrap();

    for &s in &out_l {
        assert!(s.is_finite() && s.abs() < 2.0);
    }
    let slice = &out_l[4000..22_000];
    let p_carrier = goertzel_power(slice, f64::from(sr), carrier_hz);
    let p_sideband = goertzel_power(slice, f64::from(sr), carrier_hz + 7.3)
        + goertzel_power(slice, f64::from(sr), carrier_hz - 7.3);
    assert!(
        p_sideband > 1e-4 && p_sideband > p_carrier * 0.02,
        "expected FM sidebands from tape flutter: carrier={p_carrier:.6} sideband={p_sideband:.6}"
    );

    let mut age_patch = ModFxDspPatchSnapshot {
        dry_wet_mix: 1.0,
        ..Default::default()
    };
    age_patch.feedback.matrix_ll = 0.75;
    age_patch.feedback.matrix_rr = 0.75;
    age_patch.feedback.feedback_high_cut_hz = 20_000.0;
    age_patch.feedback.feedback_low_cut_hz = 20.0;
    age_patch.color.mode = AnalogColorMode::AnalogTape;
    age_patch.color.drive_db = 0.0;
    age_patch.color.tape_wow_depth = 0.0;
    age_patch.color.tape_flutter_depth = 0.0;
    age_patch.color.tape_age_damping = 0.85;

    let tap_d = 1200_usize;
    let mut age_plan = plan;
    age_plan.taps[0].delay_samples = tap_d as f64;
    age_plan.taps[0].feedback_send = 1.0;

    let burst_len = 6000_usize;
    let mut burst = vec![0.0_f32; burst_len];
    for (n, sample) in burst.iter_mut().take(300).enumerate() {
        *sample = (0.3 * (TAU * 7000.0 * (n as f64) / f64::from(sr)).sin()
            + 0.3 * (TAU * 400.0 * (n as f64) / f64::from(sr)).sin()) as f32;
    }

    let mut age_engine = MultiTapBbdModDspEngine::new(sr, RenderSeed::new(0x8580_0008))
        .ok()
        .unwrap();
    age_engine.apply_plan_and_params(&age_patch, &age_plan);
    let (age_out, _, _) = age_engine
        .process_offline_stereo(&burst, &burst, None, None)
        .ok()
        .unwrap();

    let echo1_hf = goertzel_power(&age_out[tap_d..(tap_d + 300)], f64::from(sr), 7000.0);
    let echo1_lf = goertzel_power(&age_out[tap_d..(tap_d + 300)], f64::from(sr), 400.0);
    let echo3_hf = goertzel_power(
        &age_out[(tap_d * 3)..(tap_d * 3 + 300)],
        f64::from(sr),
        7000.0,
    );
    let echo3_lf = goertzel_power(
        &age_out[(tap_d * 3)..(tap_d * 3 + 300)],
        f64::from(sr),
        400.0,
    );

    let ratio1 = echo1_hf / echo1_lf.max(1e-12);
    let ratio3 = echo3_hf / echo3_lf.max(1e-12);
    assert!(
        ratio3 < ratio1 * 0.4,
        "expected tape age HF damping across echoes: ratio1={ratio1:.4} ratio3={ratio3:.4}"
    );
}

#[test]
fn feedback_tpt_svf_progressive_highcut_and_freq_response() {
    let sr = 48_000_u32;
    let tap_d = 1200_usize;
    let len = 6400_usize;

    let mut patch = ModFxDspPatchSnapshot {
        dry_wet_mix: 1.0,
        ..Default::default()
    };
    patch.feedback.matrix_ll = 0.75;
    patch.feedback.matrix_rr = 0.75;
    patch.feedback.feedback_low_cut_hz = 100.0;
    patch.feedback.feedback_high_cut_hz = 2500.0;
    patch.feedback.feedback_resonance_q = 0.707;

    let mut plan = ModFxCompiledRuntimePlan {
        sample_rate: sr,
        ..Default::default()
    };
    for t in &mut plan.taps {
        t.enabled = false;
    }
    plan.taps[0] = PlannedTapRuntime {
        enabled: true,
        delay_samples: tap_d as f64,
        gain_linear: 1.0,
        pan_l: 1.0,
        pan_r: 1.0,
        polarity_sign: 1.0,
        feedback_send: 1.0,
        high_cut_hz: 23_000.0,
        low_cut_hz: 15.0,
    };

    let mut burst = vec![0.0_f32; len];
    for (n, sample) in burst.iter_mut().take(320).enumerate() {
        let t = (n as f64) / f64::from(sr);
        *sample = (0.35 * (TAU * 500.0 * t).sin() + 0.35 * (TAU * 8000.0 * t).sin()) as f32;
    }

    let mut engine = MultiTapBbdModDspEngine::new(sr, RenderSeed::new(0x8580_0009))
        .ok()
        .unwrap();
    engine.apply_plan_and_params(&patch, &plan);
    let (out_l, _, snap) = engine
        .process_offline_stereo(&burst, &burst, None, None)
        .ok()
        .unwrap();

    let e1_hf = goertzel_power(&out_l[tap_d..(tap_d + 320)], f64::from(sr), 8000.0);
    let e2_hf = goertzel_power(
        &out_l[(tap_d * 2)..(tap_d * 2 + 320)],
        f64::from(sr),
        8000.0,
    );
    let e3_hf = goertzel_power(
        &out_l[(tap_d * 3)..(tap_d * 3 + 320)],
        f64::from(sr),
        8000.0,
    );
    assert!(
        e1_hf > e2_hf * 3.0 && e2_hf > e3_hf * 3.0,
        "expected progressive SVF highcut attenuation: e1={e1_hf:.6} e2={e2_hf:.6} e3={e3_hf:.6}"
    );

    assert_eq!(snap.feedback_filter_mag_db.len(), MODFX_FREQ_RESPONSE_BINS);
    let mid_bin = snap.feedback_filter_mag_db[20];
    let hi_bin = snap.feedback_filter_mag_db[MODFX_FREQ_RESPONSE_BINS - 1];
    let lo_bin = snap.feedback_filter_mag_db[0];
    assert!(mid_bin > -2.0 && mid_bin < 2.0, "mid_bin={mid_bin}");
    assert!(
        hi_bin < -20.0,
        "expected strong HF rolloff bin, got {hi_bin}"
    );
    assert!(lo_bin < -10.0, "expected LF rolloff bin, got {lo_bin}");
}

#[test]
fn sidechain_ducking_attenuation_and_release_recovery() {
    let sr = 48_000_u32;
    let total = 24_000_usize;
    let mut main_sig = Vec::with_capacity(total);
    let mut sc_sig = Vec::with_capacity(total);
    for n in 0..total {
        let t = (n as f64) / f64::from(sr);
        main_sig.push((0.35 * (TAU * 500.0 * t).sin()) as f32);
        let sc_amp = if n < 10_000 { 0.85 } else { 0.0 };
        sc_sig.push((sc_amp * (TAU * 400.0 * t).sin()) as f32);
    }

    let mut patch = ModFxDspPatchSnapshot {
        dry_wet_mix: 1.0,
        ..Default::default()
    };
    patch.ducking.enabled = true;
    patch.ducking.use_external_sidechain = true;
    patch.ducking.threshold_db = -24.0;
    patch.ducking.ratio = 8.0;
    patch.ducking.max_depth_db = 24.0;
    patch.ducking.attack_ms = 2.0;
    patch.ducking.release_ms = 80.0;
    patch.ducking.sidechain_hpf_hz = 60.0;

    let mut plan = ModFxCompiledRuntimePlan {
        sample_rate: sr,
        ..Default::default()
    };
    for t in &mut plan.taps {
        t.enabled = false;
    }

    let mut engine = MultiTapBbdModDspEngine::new(sr, RenderSeed::new(0x8580_000A))
        .ok()
        .unwrap();
    engine.apply_plan_and_params(&patch, &plan);

    let mut out_l = vec![0.0_f32; total];
    let mut out_r = vec![0.0_f32; total];
    let snap_ducked = engine
        .process_block(
            &main_sig[..10_000],
            &main_sig[..10_000],
            Some(&sc_sig[..10_000]),
            Some(&sc_sig[..10_000]),
            &mut out_l[..10_000],
            &mut out_r[..10_000],
        )
        .ok()
        .unwrap();
    let snap_recovered = engine
        .process_block(
            &main_sig[10_000..],
            &main_sig[10_000..],
            Some(&sc_sig[10_000..]),
            Some(&sc_sig[10_000..]),
            &mut out_l[10_000..],
            &mut out_r[10_000..],
        )
        .ok()
        .unwrap();

    assert!(
        snap_ducked.ducking_gain_reduction_db < -12.0,
        "expected strong ducking GR, got {:.2} dB",
        snap_ducked.ducking_gain_reduction_db
    );
    assert!(
        snap_recovered.ducking_gain_reduction_db > -1.0,
        "expected release recovery near 0 dB, got {:.2} dB",
        snap_recovered.ducking_gain_reduction_db
    );

    let rms_ducked: f64 = out_l[4000..9000]
        .iter()
        .map(|&x| f64::from(x) * f64::from(x))
        .sum::<f64>()
        / 5000.0;
    let rms_recovered: f64 = out_l[19_000..23_500]
        .iter()
        .map(|&x| f64::from(x) * f64::from(x))
        .sum::<f64>()
        / 4500.0;
    assert!(
        rms_recovered > rms_ducked * 10.0,
        "expected wet signal recovery: ducked={rms_ducked:.6} recovered={rms_recovered:.6}"
    );
}

#[test]
fn phaser_4_to_12_stages_notch_count() {
    let sr = 48_000_u32;
    let len = 2048_usize;
    let mut impulse = vec![0.0_f32; len];
    impulse[0] = 1.0;

    for stages in [4_u8, 8, 12] {
        let mut patch = ModFxDspPatchSnapshot {
            dry_wet_mix: 1.0,
            ..Default::default()
        };
        patch.mod_stages[0].enabled = true;
        patch.mod_stages[0].kind = ModEffectKind::PhaserAllpass;
        patch.mod_stages[0].insertion = ModInsertionPoint::PostDelay;
        patch.mod_stages[0].rate_hz = 0.0;
        patch.mod_stages[0].depth = 0.0;
        patch.mod_stages[0].feedback = 0.0;
        patch.mod_stages[0].phaser_stages = stages;
        patch.mod_stages[0].mix = 0.5;

        let mut plan = ModFxCompiledRuntimePlan {
            sample_rate: sr,
            ..Default::default()
        };
        for t in &mut plan.taps {
            t.enabled = false;
        }
        plan.lfo_plans[0].rate_hz = 0.0;
        plan.lfo_plans[0].phase_inc_per_sample = 0.0;

        let mut engine = MultiTapBbdModDspEngine::new(sr, RenderSeed::new(0x8580_000B))
            .ok()
            .unwrap();
        engine.apply_plan_and_params(&patch, &plan);
        let (out_l, _, _) = engine
            .process_offline_stereo(&impulse, &impulse, None, None)
            .ok()
            .unwrap();

        let half = len / 2;
        let mut mags = Vec::with_capacity(half);
        for k in 0..half {
            let (re, im) = dft_bin(&out_l, k);
            mags.push((re * re + im * im).sqrt());
        }

        let mut notches = 0_usize;
        for k in 2..(half - 2) {
            if mags[k] < mags[k - 1] && mags[k] <= mags[k + 1] && mags[k] < 0.25 {
                notches += 1;
            }
        }
        assert_eq!(
            notches,
            usize::from(stages / 2),
            "stages={stages} expected {} notches, got {notches}",
            stages / 2
        );
    }
}

#[test]
fn dimension_d_bbd_chorus_stereo_decorrelation() {
    let sr = 48_000_u32;
    let len = 24_000_usize;
    let mono = generate_white_noise(len, 0x8580_000C, 0.35);

    let mut patch = ModFxDspPatchSnapshot {
        dry_wet_mix: 1.0,
        ..Default::default()
    };
    patch.mod_stages[0].enabled = true;
    patch.mod_stages[0].kind = ModEffectKind::BbdChorusDimension;
    patch.mod_stages[0].insertion = ModInsertionPoint::PostDelay;
    patch.mod_stages[0].lfo_waveform = LfoWaveform::Triangle;
    patch.mod_stages[0].rate_hz = 0.7;
    patch.mod_stages[0].depth = 0.8;
    patch.mod_stages[0].dimension_cross_mix = 0.8;
    patch.mod_stages[0].mix = 1.0;

    let mut plan = ModFxCompiledRuntimePlan {
        sample_rate: sr,
        ..Default::default()
    };
    for t in &mut plan.taps {
        t.enabled = false;
    }
    plan.lfo_plans[0].rate_hz = 0.7;
    plan.lfo_plans[0].phase_inc_per_sample = 0.7 / f64::from(sr);

    let mut engine = MultiTapBbdModDspEngine::new(sr, RenderSeed::new(0x8580_000C))
        .ok()
        .unwrap();
    engine.apply_plan_and_params(&patch, &plan);
    let (out_l, out_r, snap) = engine
        .process_offline_stereo(&mono, &mono, None, None)
        .ok()
        .unwrap();

    let mut sum_lr = 0.0_f64;
    let mut sum_ll = 0.0_f64;
    let mut sum_rr = 0.0_f64;
    for i in 4000..len {
        let l = f64::from(out_l[i]);
        let r = f64::from(out_r[i]);
        sum_lr += l * r;
        sum_ll += l * l;
        sum_rr += r * r;
    }
    let corr = sum_lr / (sum_ll * sum_rr).sqrt().max(1e-12);
    assert!(
        corr.abs() < 0.55,
        "expected wide stereo decorrelation from Dimension D chorus, got corr={corr:.3}"
    );
    assert!(snap.stereo_correlation.is_finite());
}

#[test]
fn thru_zero_flanger_cancellation_notch() {
    let sr = 48_000_u32;
    let len = 24_000_usize;
    let tone: Vec<f32> = (0..len)
        .map(|n| (0.5 * (TAU * 440.0 * (n as f64) / f64::from(sr)).sin()) as f32)
        .collect();

    let mut patch = ModFxDspPatchSnapshot {
        dry_wet_mix: 1.0,
        ..Default::default()
    };
    patch.mod_stages[0].enabled = true;
    patch.mod_stages[0].kind = ModEffectKind::StereoFlanger;
    patch.mod_stages[0].insertion = ModInsertionPoint::PostDelay;
    patch.mod_stages[0].lfo_waveform = LfoWaveform::Sine;
    patch.mod_stages[0].rate_hz = 2.0;
    patch.mod_stages[0].depth = 0.8;
    patch.mod_stages[0].feedback = 0.0;
    patch.mod_stages[0].stereo_phase_deg = 0.0;
    patch.mod_stages[0].thru_zero_flange = true;
    patch.mod_stages[0].mix = 1.0;

    let mut plan = ModFxCompiledRuntimePlan {
        sample_rate: sr,
        ..Default::default()
    };
    for t in &mut plan.taps {
        t.enabled = false;
    }
    plan.lfo_plans[0].rate_hz = 2.0;
    plan.lfo_plans[0].phase_inc_per_sample = 2.0 / f64::from(sr);
    plan.lfo_plans[0].initial_phase_l_norm = 0.0;
    plan.lfo_plans[0].initial_phase_r_norm = 0.0;

    let mut engine = MultiTapBbdModDspEngine::new(sr, RenderSeed::new(0x8580_000D))
        .ok()
        .unwrap();
    engine.apply_plan_and_params(&patch, &plan);
    let (out_l, _, _) = engine
        .process_offline_stereo(&tone, &tone, None, None)
        .ok()
        .unwrap();

    let win = 128_usize;
    let mut min_rms = f64::MAX;
    let mut max_rms = 0.0_f64;
    let mut dc_sum = 0.0_f64;
    let mut pos = 1024_usize;
    while pos + win <= len {
        let energy: f64 = out_l[pos..(pos + win)]
            .iter()
            .map(|&x| f64::from(x) * f64::from(x))
            .sum();
        let rms = (energy / (win as f64)).sqrt();
        min_rms = min_rms.min(rms);
        max_rms = max_rms.max(rms);
        pos += win;
    }
    for &x in &out_l[1024..] {
        dc_sum += f64::from(x);
    }
    let dc_mean = (dc_sum / ((len - 1024) as f64)).abs();

    assert!(
        max_rms > 0.1 && min_rms < max_rms * 0.15,
        "expected deep thru-zero cancellation notch: min_rms={min_rms:.5} max_rms={max_rms:.5}"
    );
    assert!(dc_mean < 1e-3, "expected zero DC drift, got {dc_mean:.6}");
}

#[test]
fn allpass_4_stage_diffuser_energy_conservation() {
    let sr = 48_000_u32;
    let len = 48_000_usize;
    let mut impulse = vec![0.0_f32; len];
    impulse[0] = 1.0;

    let mut patch = ModFxDspPatchSnapshot {
        dry_wet_mix: 1.0,
        ..Default::default()
    };
    patch.feedback.diffusion_amount = 0.85;
    patch.feedback.diffusion_size_ms = 10.0;

    let mut plan = ModFxCompiledRuntimePlan {
        sample_rate: sr,
        ..Default::default()
    };
    for t in &mut plan.taps {
        t.enabled = false;
    }

    let mut engine = MultiTapBbdModDspEngine::new(sr, RenderSeed::new(0x8580_000E))
        .ok()
        .unwrap();
    engine.apply_plan_and_params(&patch, &plan);
    let (out_l, out_r, _) = engine
        .process_offline_stereo(&impulse, &impulse, None, None)
        .ok()
        .unwrap();

    let energy_l: f64 = out_l.iter().map(|&x| f64::from(x) * f64::from(x)).sum();
    let energy_r: f64 = out_r.iter().map(|&x| f64::from(x) * f64::from(x)).sum();
    let nonzero_l = out_l.iter().filter(|&&x| x.abs() > 1e-4).count();

    assert!(
        (energy_l - 1.0).abs() < 0.02,
        "diffuser L energy conservation error: {energy_l:.5}"
    );
    assert!(
        (energy_r - 1.0).abs() < 0.02,
        "diffuser R energy conservation error: {energy_r:.5}"
    );
    assert!(
        nonzero_l > 50,
        "expected diffused impulse tail spreading, got {nonzero_l} active samples"
    );
}

#[test]
fn nan_inf_denormal_immunity_and_10s_silence_flush() {
    let sr = 48_000_u32;
    let seed = RenderSeed::new(0x8580_000F);
    let mut engine = MultiTapBbdModDspEngine::new(sr, seed).ok().unwrap();
    let (mut patch, plan) = full_load_patch_and_plan(sr);
    patch.feedback.matrix_ll = 1.10;
    patch.feedback.matrix_rr = 1.10;
    patch.color.noise_floor_db = -120.0;
    engine.apply_plan_and_params(&patch, &plan);

    let mut bad_l = [0.0_f32; BLOCK_FRAMES];
    let mut bad_r = [0.0_f32; BLOCK_FRAMES];
    let mut bad_sc = [0.0_f32; BLOCK_FRAMES];
    bad_l[0] = f32::NAN;
    bad_l[1] = f32::INFINITY;
    bad_l[2] = f32::NEG_INFINITY;
    bad_l[3] = 1e-38_f32;
    bad_r[0] = f32::NEG_INFINITY;
    bad_r[1] = f32::NAN;
    bad_r[2] = 1e-38_f32;
    bad_sc[0] = f32::NAN;
    bad_sc[1] = f32::INFINITY;

    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    engine
        .process_block(
            &bad_l,
            &bad_r,
            Some(&bad_sc),
            Some(&bad_sc),
            &mut out_l,
            &mut out_r,
        )
        .ok()
        .unwrap();
    for i in 0..BLOCK_FRAMES {
        assert!(out_l[i].is_finite() && out_r[i].is_finite());
    }
    assert_eq!(count_subnormals_f32(&out_l), 0);
    assert_eq!(count_subnormals_f32(&out_r), 0);

    patch.feedback.matrix_ll = 0.25;
    patch.feedback.matrix_lr = 0.0;
    patch.feedback.matrix_rl = 0.0;
    patch.feedback.matrix_rr = 0.25;
    engine.apply_plan_and_params(&patch, &plan);

    let silence_blocks = (sr as usize * 10) / BLOCK_FRAMES;
    let zeros = [0.0_f32; BLOCK_FRAMES];
    for _ in 0..silence_blocks {
        engine
            .process_block(
                &zeros,
                &zeros,
                Some(&zeros),
                Some(&zeros),
                &mut out_l,
                &mut out_r,
            )
            .ok()
            .unwrap();
        for i in 0..BLOCK_FRAMES {
            assert!(out_l[i].is_finite() && out_r[i].is_finite());
        }
        assert_eq!(count_subnormals_f32(&out_l), 0);
        assert_eq!(count_subnormals_f32(&out_r), 0);
    }
    for i in 0..BLOCK_FRAMES {
        assert_eq!(out_l[i], 0.0);
        assert_eq!(out_r[i], 0.0);
    }

    engine.reset(seed);
    engine.apply_plan_and_params(&patch, &plan);
    let probe = generate_white_noise(512, 0x9999, 0.3);
    let (a_l, a_r, _) = engine
        .process_offline_stereo(&probe, &probe, None, None)
        .ok()
        .unwrap();

    let mut fresh = MultiTapBbdModDspEngine::new(sr, seed).ok().unwrap();
    fresh.apply_plan_and_params(&patch, &plan);
    let (b_l, b_r, _) = fresh
        .process_offline_stereo(&probe, &probe, None, None)
        .ok()
        .unwrap();
    assert_eq!(a_l, b_l);
    assert_eq!(a_r, b_r);
}

#[test]
fn validation_rejects_invalid_sample_rate_and_mismatched_buffers() {
    assert!(matches!(
        MultiTapBbdModDspEngine::new(0, RenderSeed::new(1)),
        Err(ModFxDspError::InvalidSampleRate(0))
    ));
    assert!(matches!(
        MultiTapBbdModDspEngine::new(1_000_000, RenderSeed::new(1)),
        Err(ModFxDspError::InvalidSampleRate(1_000_000))
    ));

    let mut engine = MultiTapBbdModDspEngine::new(48_000, RenderSeed::new(1))
        .ok()
        .unwrap();
    let in_l = [0.0_f32; 64];
    let in_r = [0.0_f32; 32];
    let mut out_l = [0.0_f32; 64];
    let mut out_r = [0.0_f32; 64];
    assert!(matches!(
        engine.process_block(&in_l, &in_r, None, None, &mut out_l, &mut out_r),
        Err(ModFxDspError::BufferLengthMismatch { .. })
    ));

    let bad_sc = [0.0_f32; 16];
    let in_r_ok = [0.0_f32; 64];
    assert!(matches!(
        engine.process_block(&in_l, &in_r_ok, Some(&bad_sc), None, &mut out_l, &mut out_r),
        Err(ModFxDspError::SidechainLengthMismatch { .. })
    ));
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/multitap_bbd_mod_dsp");
    let entries = fs::read_dir(&dir).ok().unwrap();
    let mut checked_files = BTreeSet::new();

    let universal_forbidden = [
        concat!("un", "safe"),
        concat!("ex", "tern "),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
    ];
    let prod_forbidden = [
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
    ];

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let content = fs::read_to_string(&path).ok().unwrap();
        assert!(
            !content.contains(concat!("/", "/")),
            "line comment found in {name}"
        );
        assert!(
            !content.contains(concat!("/", "*")),
            "block comment found in {name}"
        );
        for forbidden in universal_forbidden {
            assert!(
                !content.contains(forbidden),
                "forbidden token {forbidden} found in {name}"
            );
        }
        if name != "tests.rs" {
            for forbidden in prod_forbidden {
                assert!(
                    !content.contains(forbidden),
                    "forbidden token {forbidden} found in {name}"
                );
            }
        }
        checked_files.insert(name);
    }

    for expected in [
        "mod.rs",
        "plan_dto.rs",
        "ring_delay.rs",
        "analog_color.rs",
        "feedback_svf_duck.rs",
        "mod_chain.rs",
        "diffuser.rs",
        "telemetry.rs",
        "engine.rs",
        "tests.rs",
    ] {
        assert!(checked_files.contains(expected), "missing {expected}");
    }
}
