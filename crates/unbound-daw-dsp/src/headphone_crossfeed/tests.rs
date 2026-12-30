use std::collections::BTreeMap;
use std::f64::consts::PI;

use assert_no_alloc::assert_no_alloc;

use super::{
    AllpassCompConfig, BauerMeierCrossfeed, CrossfeedConfig, CrossfeedPreset, FreqResponsePoint,
    HeadphoneCrossfeedError, HeadphoneCrossfeedProcessor, HeadphoneSuiteConfig, MonitorSimMode,
    ResponseCurveTarget, SAFETY_CEILING_LINEAR, SpeakerSimConfig, SpeakerSimulator,
    evaluate_crossfeed_contralateral, evaluate_crossfeed_mono_sum, evaluate_log_grid,
    evaluate_log_grid_into, evaluate_speaker_sim_response, evaluate_suite_mono_response,
    generate_log_frequencies_into, linear_to_db_f64,
};

fn measure_steady_state_sine_gain_db<F>(
    sample_rate_hz: f64,
    freq_hz: f64,
    warmup_frames: usize,
    measure_frames: usize,
    mut process_mono: F,
) -> f64
where
    F: FnMut(f32) -> f32,
{
    let omega = 2.0 * PI * freq_hz / sample_rate_hz;
    for n in 0..warmup_frames {
        let x = (omega * (n as f64)).sin() as f32;
        let _ = process_mono(x);
    }
    let mut cos_acc = 0.0_f64;
    let mut sin_acc = 0.0_f64;
    for k in 0..measure_frames {
        let n = warmup_frames + k;
        let phase = omega * (n as f64);
        let x = phase.sin() as f32;
        let y = f64::from(process_mono(x));
        cos_acc += y * phase.cos();
        sin_acc += y * phase.sin();
    }
    let norm = 2.0 / (measure_frames as f64);
    let mag = (cos_acc * norm).hypot(sin_acc * norm);
    linear_to_db_f64(mag)
}

fn measure_contralateral_sine_gain_db(
    sample_rate_hz: f64,
    config: CrossfeedConfig,
    freq_hz: f64,
) -> f64 {
    let mut cf = match BauerMeierCrossfeed::new(sample_rate_hz, config) {
        Ok(instance) => instance,
        Err(err) => panic!("crossfeed init failed: {err}"),
    };
    let warmup = (sample_rate_hz * 0.25) as usize;
    let measure = (sample_rate_hz * 0.25) as usize;
    measure_steady_state_sine_gain_db(sample_rate_hz, freq_hz, warmup, measure, |x| {
        let (_, r) = cf.process_sample(x, 0.0);
        r
    })
}

#[test]
fn bauer_meier_itd_impulse_peak_delay_accuracy_across_presets_and_rates() {
    let sample_rates = [44_100.0, 48_000.0, 96_000.0, 192_000.0];
    let presets = [
        (CrossfeedPreset::LightNearfield, 200.0_f64),
        (CrossfeedPreset::StandardStudio, 280.0_f64),
        (CrossfeedPreset::WideNatural, 360.0_f64),
    ];

    for sr in sample_rates {
        for (preset, expected_itd_us) in presets {
            let cfg = CrossfeedConfig::from_preset(preset);
            let mut cf = match BauerMeierCrossfeed::new(sr, cfg) {
                Ok(instance) => instance,
                Err(err) => panic!("crossfeed init failed: {err}"),
            };
            let len = 512;
            let mut contra = vec![0.0_f64; len];
            for (n, slot) in contra.iter_mut().enumerate() {
                let impulse = if n == 0 { 1.0_f32 } else { 0.0_f32 };
                let (_, r) = cf.process_sample(impulse, 0.0);
                *slot = f64::from(r);
            }
            let alpha = super::crossfeed::shadow_one_pole_alpha(f64::from(cfg.shadow_hz), sr);
            let mut shadow_ref = vec![0.0_f64; len];
            let mut lp = 0.0_f64;
            for (n, slot) in shadow_ref.iter_mut().enumerate() {
                let x = if n == 0 { 1.0_f64 } else { 0.0_f64 };
                lp += alpha * (x - lp);
                *slot = lp;
            }
            let max_lag = 128usize;
            let mut xcorr = vec![0.0_f64; max_lag];
            for (lag, slot) in xcorr.iter_mut().enumerate() {
                let mut acc = 0.0_f64;
                for n in lag..len {
                    acc += contra[n] * shadow_ref[n - lag];
                }
                *slot = acc;
            }
            let mut peak_idx = 0usize;
            let mut peak_val = 0.0_f64;
            for (idx, val) in xcorr.iter().enumerate() {
                if *val > peak_val {
                    peak_val = *val;
                    peak_idx = idx;
                }
            }
            assert!(
                peak_val > 1e-6,
                "contralateral cross-correlation should be nonzero"
            );
            let refined_idx = if peak_idx > 0 && peak_idx + 1 < max_lag {
                let y0 = xcorr[peak_idx - 1];
                let y1 = xcorr[peak_idx];
                let y2 = xcorr[peak_idx + 1];
                let denom = y0 - 2.0 * y1 + y2;
                if denom.abs() > 1e-12 {
                    let delta = (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5);
                    (peak_idx as f64) + delta
                } else {
                    peak_idx as f64
                }
            } else {
                peak_idx as f64
            };
            let measured_itd_us = refined_idx / sr * 1_000_000.0;
            let err_us = (measured_itd_us - expected_itd_us).abs();
            assert!(
                err_us <= 15.0,
                "sr={sr} preset={preset:?}: measured={measured_itd_us:.2}us expected={expected_itd_us:.2}us err={err_us:.2}us"
            );
        }
    }
}

#[test]
fn bauer_meier_ild_head_shadow_low_vs_high_frequency_attenuation() {
    let presets = [
        CrossfeedPreset::LightNearfield,
        CrossfeedPreset::StandardStudio,
        CrossfeedPreset::WideNatural,
    ];
    for preset in presets {
        let cfg = CrossfeedConfig::from_preset(preset);
        let gain_100hz_db = measure_contralateral_sine_gain_db(48_000.0, cfg, 100.0);
        let gain_8khz_db = measure_contralateral_sine_gain_db(48_000.0, cfg, 8_000.0);
        let diff_db = gain_100hz_db - gain_8khz_db;
        assert!(
            diff_db >= 8.0,
            "preset={preset:?}: 100Hz={gain_100hz_db:.2}dB 8kHz={gain_8khz_db:.2}dB diff={diff_db:.2}dB"
        );
    }
}

#[test]
fn bauer_meier_equal_loudness_mono_energy_and_allpass_comb_ripple() {
    let sr = 48_000.0;
    let presets = [
        CrossfeedPreset::LightNearfield,
        CrossfeedPreset::StandardStudio,
        CrossfeedPreset::WideNatural,
    ];
    let mut freqs = [0.0_f64; 64];
    let freq_res = generate_log_frequencies_into(200.0, 8_000.0, &mut freqs);
    assert!(freq_res.is_ok());

    for preset in presets {
        let cfg = CrossfeedConfig::from_preset(preset);
        let mut max_comb_dev_db = 0.0_f64;
        for f in freqs {
            let mag_db = evaluate_crossfeed_mono_sum(cfg, f, sr).magnitude_db();
            max_comb_dev_db = max_comb_dev_db.max(mag_db.abs());
        }
        assert!(
            max_comb_dev_db <= 1.5,
            "preset={preset:?} mono comb ripple {max_comb_dev_db:.3}dB exceeded 1.5dB"
        );

        let mut cf_on = match BauerMeierCrossfeed::new(sr, cfg) {
            Ok(instance) => instance,
            Err(err) => panic!("crossfeed init failed: {err}"),
        };
        let mut cf_off = match BauerMeierCrossfeed::new(
            sr,
            CrossfeedConfig::from_preset(CrossfeedPreset::Off),
        ) {
            Ok(instance) => instance,
            Err(err) => panic!("crossfeed init failed: {err}"),
        };

        let tone_freqs = [
            80.0, 160.0, 320.0, 640.0, 1_250.0, 2_500.0, 5_000.0, 10_000.0,
        ];
        let total_frames = 48_000usize;
        let skip_frames = 8_000usize;
        let mut energy_on = 0.0_f64;
        let mut energy_off = 0.0_f64;

        for n in 0..total_frames {
            let t = (n as f64) / sr;
            let mut sample = 0.0_f64;
            for (k, f) in tone_freqs.iter().enumerate() {
                sample += (2.0 * PI * f * t + (k as f64) * 0.7).sin();
            }
            let x = (sample / (tone_freqs.len() as f64)) as f32;
            let (on_l, on_r) = cf_on.process_sample(x, x);
            let (off_l, off_r) = cf_off.process_sample(x, x);
            if n >= skip_frames {
                energy_on += f64::from(on_l) * f64::from(on_l) + f64::from(on_r) * f64::from(on_r);
                energy_off +=
                    f64::from(off_l) * f64::from(off_l) + f64::from(off_r) * f64::from(off_r);
            }
        }
        let rms_ratio_db = 10.0 * (energy_on / energy_off).log10();
        assert!(
            rms_ratio_db.abs() <= 0.2,
            "preset={preset:?}: mono energy deviation {rms_ratio_db:.4}dB exceeded +-0.2dB"
        );
    }
}

#[test]
fn four_monitor_modes_frequency_shaping_distinctness_and_mono_cube_collapse() {
    let sr = 48_000.0;
    let anchors = [60.0, 250.0, 1_800.0, 10_000.0];
    let modes = [
        MonitorSimMode::Nearfield,
        MonitorSimMode::MainStudio,
        MonitorSimMode::MonoCube,
        MonitorSimMode::Consumer,
    ];

    let mut profiles: BTreeMap<MonitorSimMode, [f64; 4]> = BTreeMap::new();
    for mode in modes {
        let cfg = SpeakerSimConfig {
            mode,
            room_reflection_mix: 0.0,
        };
        let mut vals = [0.0_f64; 4];
        for (idx, f) in anchors.iter().enumerate() {
            vals[idx] = evaluate_speaker_sim_response(cfg, *f, sr).magnitude_db();
        }
        profiles.insert(mode, vals);
    }

    let nearfield = profiles[&MonitorSimMode::Nearfield];
    let main_studio = profiles[&MonitorSimMode::MainStudio];
    let mono_cube = profiles[&MonitorSimMode::MonoCube];
    let consumer = profiles[&MonitorSimMode::Consumer];

    assert!(main_studio[0] > nearfield[0] + 2.5);
    assert!(mono_cube[0] < nearfield[0] - 12.0);
    assert!(mono_cube[2] > nearfield[2] + 2.0);
    assert!(consumer[0] > nearfield[0] + 2.5);
    assert!(consumer[1] < nearfield[1] - 1.5);
    assert!(mono_cube[3] < nearfield[3] - 3.0);

    let mut cube_sim = match SpeakerSimulator::new(
        sr,
        SpeakerSimConfig {
            mode: MonitorSimMode::MonoCube,
            room_reflection_mix: 0.25,
        },
    ) {
        Ok(instance) => instance,
        Err(err) => panic!("speaker sim init failed: {err}"),
    };
    let mut max_lr_diff = 0.0_f32;
    for n in 0..4096 {
        let l_in = ((2.0 * PI * 440.0 * (n as f64) / sr).sin() * 0.8) as f32;
        let (l_out, r_out) = cube_sim.process_sample(l_in, 0.0);
        max_lr_diff = max_lr_diff.max((l_out - r_out).abs());
    }
    assert!(max_lr_diff <= 1e-6);

    let mut er_sim = match SpeakerSimulator::new(
        sr,
        SpeakerSimConfig {
            mode: MonitorSimMode::MainStudio,
            room_reflection_mix: 0.5,
        },
    ) {
        Ok(instance) => instance,
        Err(err) => panic!("speaker sim init failed: {err}"),
    };
    let mut dry_sim = match SpeakerSimulator::new(
        sr,
        SpeakerSimConfig {
            mode: MonitorSimMode::MainStudio,
            room_reflection_mix: 0.0,
        },
    ) {
        Ok(instance) => instance,
        Err(err) => panic!("speaker sim init failed: {err}"),
    };
    let mut max_er_delta = 0.0_f32;
    for n in 0..1024 {
        let x = if n == 0 { 1.0_f32 } else { 0.0_f32 };
        let (l_er, _) = er_sim.process_sample(x, 0.0);
        let (l_dry, _) = dry_sim.process_sample(x, 0.0);
        if n > 100 {
            max_er_delta = max_er_delta.max((l_er - l_dry).abs());
        }
    }
    assert!(max_er_delta > 1e-3);
}

#[test]
fn analytic_response_matches_swept_sine_within_0_1_db_for_all_modes_and_crossfeed() {
    let sr = 48_000.0;
    let anchors = [60.0, 250.0, 1_800.0, 10_000.0];
    let modes = [
        MonitorSimMode::Nearfield,
        MonitorSimMode::MainStudio,
        MonitorSimMode::MonoCube,
        MonitorSimMode::Consumer,
    ];
    let reflection_mixes = [0.0_f32, 0.25_f32];

    for mode in modes {
        for mix in reflection_mixes {
            let cfg = SpeakerSimConfig {
                mode,
                room_reflection_mix: mix,
            };
            for freq_hz in anchors {
                let mut sim = match SpeakerSimulator::new(sr, cfg) {
                    Ok(instance) => instance,
                    Err(err) => panic!("speaker sim init failed: {err}"),
                };
                let measured_db =
                    measure_steady_state_sine_gain_db(sr, freq_hz, 16_000, 16_000, |x| {
                        let (l, _) = sim.process_sample(x, x);
                        l
                    });
                let analytic_db = evaluate_speaker_sim_response(cfg, freq_hz, sr).magnitude_db();
                let err_db = (measured_db - analytic_db).abs();
                assert!(
                    err_db <= 0.1,
                    "mode={mode:?} mix={mix} freq={freq_hz}Hz: measured={measured_db:.4}dB analytic={analytic_db:.4}dB err={err_db:.4}dB"
                );
            }
        }
    }

    let cf_cfg = CrossfeedConfig::from_preset(CrossfeedPreset::StandardStudio);
    for freq_hz in anchors {
        let mut cf = match BauerMeierCrossfeed::new(sr, cf_cfg) {
            Ok(instance) => instance,
            Err(err) => panic!("crossfeed init failed: {err}"),
        };
        let measured_mono_db =
            measure_steady_state_sine_gain_db(sr, freq_hz, 16_000, 16_000, |x| {
                let (l, _) = cf.process_sample(x, x);
                l
            });
        let analytic_mono_db = evaluate_crossfeed_mono_sum(cf_cfg, freq_hz, sr).magnitude_db();
        let err_mono = (measured_mono_db - analytic_mono_db).abs();
        assert!(
            err_mono <= 0.1,
            "crossfeed mono freq={freq_hz}Hz: measured={measured_mono_db:.4}dB analytic={analytic_mono_db:.4}dB err={err_mono:.4}dB"
        );

        let measured_contra_db = measure_contralateral_sine_gain_db(sr, cf_cfg, freq_hz);
        let analytic_contra_db =
            evaluate_crossfeed_contralateral(cf_cfg, freq_hz, sr).magnitude_db();
        let err_contra = (measured_contra_db - analytic_contra_db).abs();
        assert!(
            err_contra <= 0.1,
            "crossfeed contra freq={freq_hz}Hz: measured={measured_contra_db:.4}dB analytic={analytic_contra_db:.4}dB err={err_contra:.4}dB"
        );
    }

    let suite_cfg = HeadphoneSuiteConfig {
        crossfeed: cf_cfg,
        speaker_sim: SpeakerSimConfig {
            mode: MonitorSimMode::Consumer,
            room_reflection_mix: 0.2,
        },
    };
    for freq_hz in anchors {
        let mut proc_unit = match HeadphoneCrossfeedProcessor::new(sr, suite_cfg) {
            Ok(instance) => instance,
            Err(err) => panic!("processor init failed: {err}"),
        };
        let measured_db = measure_steady_state_sine_gain_db(sr, freq_hz, 16_000, 16_000, |x| {
            let (l, _) = proc_unit.process_sample(x, x);
            l
        });
        let analytic_db = evaluate_suite_mono_response(suite_cfg, freq_hz, sr).magnitude_db();
        let err_db = (measured_db - analytic_db).abs();
        assert!(
            err_db <= 0.1,
            "suite freq={freq_hz}Hz: measured={measured_db:.4}dB analytic={analytic_db:.4}dB err={err_db:.4}dB"
        );
    }
}

#[test]
fn mode_switching_and_crossfeed_transitions_are_click_free() {
    let sr = 48_000.0;
    let freq_hz = 1_000.0;
    let mut proc_unit = match HeadphoneCrossfeedProcessor::new(
        sr,
        HeadphoneSuiteConfig {
            crossfeed: CrossfeedConfig::from_preset(CrossfeedPreset::StandardStudio),
            speaker_sim: SpeakerSimConfig {
                mode: MonitorSimMode::Nearfield,
                room_reflection_mix: 0.25,
            },
        },
    ) {
        Ok(instance) => instance,
        Err(err) => panic!("processor init failed: {err}"),
    };

    let sequence = [
        MonitorSimMode::MainStudio,
        MonitorSimMode::MonoCube,
        MonitorSimMode::Consumer,
        MonitorSimMode::Bypass,
        MonitorSimMode::Nearfield,
    ];
    let max_step_per_sample_sine = 2.0 * PI * freq_hz / sr;
    let mut prev_l = 0.0_f32;
    let mut prev_r = 0.0_f32;
    let mut sample_idx = 0usize;

    for mode in sequence {
        for k in 0..2048 {
            if k == 512 {
                proc_unit.set_monitor_mode(mode);
            }
            let x = (2.0 * PI * freq_hz * (sample_idx as f64) / sr).sin() as f32 * 0.5;
            let (out_l, out_r) = proc_unit.process_sample(x, x * 0.7);
            if sample_idx > 256 {
                let dl = (out_l - prev_l).abs();
                let dr = (out_r - prev_r).abs();
                assert!(
                    f64::from(dl) <= max_step_per_sample_sine * 2.5,
                    "click detected on L at sample {sample_idx} mode={mode:?}: delta={dl}"
                );
                assert!(
                    f64::from(dr) <= max_step_per_sample_sine * 2.5,
                    "click detected on R at sample {sample_idx} mode={mode:?}: delta={dr}"
                );
            }
            prev_l = out_l;
            prev_r = out_r;
            sample_idx += 1;
        }
    }
}

#[test]
fn rt_block_vs_offline_sample_determinism_across_four_sample_rates() {
    let sample_rates = [44_100.0, 48_000.0, 96_000.0, 192_000.0];
    let block_sizes = [32usize, 64, 128, 256, 512];
    let total_frames = 4_096usize;

    let cfg = HeadphoneSuiteConfig {
        crossfeed: CrossfeedConfig::from_preset(CrossfeedPreset::WideNatural),
        speaker_sim: SpeakerSimConfig {
            mode: MonitorSimMode::Consumer,
            room_reflection_mix: 0.3,
        },
    };

    for sr in sample_rates {
        let mut src_l = vec![0.0_f32; total_frames];
        let mut src_r = vec![0.0_f32; total_frames];
        for n in 0..total_frames {
            let t = (n as f64) / sr;
            src_l[n] =
                (0.5 * (2.0 * PI * 220.0 * t).sin() + 0.3 * (2.0 * PI * 1_760.0 * t).sin()) as f32;
            src_r[n] =
                (0.4 * (2.0 * PI * 330.0 * t).sin() + 0.3 * (2.0 * PI * 3_100.0 * t).cos()) as f32;
        }

        let mut offline_proc = match HeadphoneCrossfeedProcessor::new(sr, cfg) {
            Ok(instance) => instance,
            Err(err) => panic!("offline init failed: {err}"),
        };
        let mut ref_l = vec![0.0_f32; total_frames];
        let mut ref_r = vec![0.0_f32; total_frames];
        for n in 0..total_frames {
            let (ol, or) = offline_proc.process_sample(src_l[n], src_r[n]);
            ref_l[n] = ol;
            ref_r[n] = or;
        }

        for block_size in block_sizes {
            let mut rt_proc = match HeadphoneCrossfeedProcessor::new(sr, cfg) {
                Ok(instance) => instance,
                Err(err) => panic!("rt init failed: {err}"),
            };
            let mut blk_l = src_l.clone();
            let mut blk_r = src_r.clone();
            let mut offset = 0usize;
            while offset < total_frames {
                let end = (offset + block_size).min(total_frames);
                let res = rt_proc.process_block(&mut blk_l[offset..end], &mut blk_r[offset..end]);
                assert!(res.is_ok());
                offset = end;
            }

            let mut max_abs_diff = 0.0_f32;
            for n in 0..total_frames {
                max_abs_diff = max_abs_diff
                    .max((blk_l[n] - ref_l[n]).abs())
                    .max((blk_r[n] - ref_r[n]).abs());
            }
            assert!(
                max_abs_diff <= 1e-6,
                "sr={sr} block_size={block_size}: max_abs_diff={max_abs_diff}"
            );
        }

        let mut interleaved = vec![0.0_f32; total_frames * 2];
        for n in 0..total_frames {
            interleaved[n * 2] = src_l[n];
            interleaved[n * 2 + 1] = src_r[n];
        }
        let mut interleaved_proc = match HeadphoneCrossfeedProcessor::new(sr, cfg) {
            Ok(instance) => instance,
            Err(err) => panic!("interleaved init failed: {err}"),
        };
        assert!(
            interleaved_proc
                .process_interleaved(&mut interleaved)
                .is_ok()
        );
        let mut max_interleaved_diff = 0.0_f32;
        for n in 0..total_frames {
            max_interleaved_diff = max_interleaved_diff
                .max((interleaved[n * 2] - ref_l[n]).abs())
                .max((interleaved[n * 2 + 1] - ref_r[n]).abs());
        }
        assert!(max_interleaved_diff <= 1e-6);
    }
}

#[test]
fn rt_hot_paths_are_zero_alloc_under_assert_no_alloc() {
    let sr = 48_000.0;
    let cfg = HeadphoneSuiteConfig {
        crossfeed: CrossfeedConfig::from_preset(CrossfeedPreset::StandardStudio),
        speaker_sim: SpeakerSimConfig {
            mode: MonitorSimMode::MainStudio,
            room_reflection_mix: 0.25,
        },
    };
    let mut proc_unit = match HeadphoneCrossfeedProcessor::new(sr, cfg) {
        Ok(instance) => instance,
        Err(err) => panic!("processor init failed: {err}"),
    };
    let mut left = [0.25_f32; 256];
    let mut right = [-0.25_f32; 256];
    let mut interleaved = [0.15_f32; 256];
    let mut curve_points = [FreqResponsePoint {
        freq_hz: 0.0,
        magnitude_db: 0.0,
        phase_rad: 0.0,
    }; 96];

    assert_no_alloc(|| {
        let _ = proc_unit.process_sample(0.5, -0.5);
        let block_res = proc_unit.process_block(&mut left, &mut right);
        assert!(block_res.is_ok());
        proc_unit.set_monitor_mode(MonitorSimMode::MonoCube);
        proc_unit.set_crossfeed_preset(CrossfeedPreset::WideNatural);
        let interleaved_res = proc_unit.process_interleaved(&mut interleaved);
        assert!(interleaved_res.is_ok());
        let eval_res = evaluate_log_grid_into(
            ResponseCurveTarget::FullSuiteMono(cfg),
            sr,
            20.0,
            20_000.0,
            &mut curve_points,
        );
        assert!(eval_res.is_ok());
    });

    assert!(curve_points[0].freq_hz > 19.9 && curve_points[0].freq_hz < 20.1);
    assert!(curve_points[95].freq_hz > 19_999.0 && curve_points[95].freq_hz < 20_001.0);
}

#[test]
fn denormal_nan_inf_and_overload_safety_immunity() {
    let sr = 48_000.0;
    let cfg = HeadphoneSuiteConfig {
        crossfeed: CrossfeedConfig::from_preset(CrossfeedPreset::WideNatural),
        speaker_sim: SpeakerSimConfig {
            mode: MonitorSimMode::MainStudio,
            room_reflection_mix: 0.35,
        },
    };
    let mut proc_unit = match HeadphoneCrossfeedProcessor::new(sr, cfg) {
        Ok(instance) => instance,
        Err(err) => panic!("processor init failed: {err}"),
    };

    let hazards = [
        (1e-35_f32, -1e-38_f32),
        (f32::NAN, 0.5_f32),
        (f32::INFINITY, f32::NEG_INFINITY),
        (100.0_f32, -100.0_f32),
        (f32::MIN_POSITIVE * 0.1, -f32::MIN_POSITIVE * 0.1),
    ];

    for (hl, hr) in hazards {
        let (ol, or) = proc_unit.process_sample(hl, hr);
        assert!(ol.is_finite() && ol.abs() <= SAFETY_CEILING_LINEAR);
        assert!(or.is_finite() && or.abs() <= SAFETY_CEILING_LINEAR);
    }
    assert!(proc_unit.telemetry().safety_clamped_samples >= 1);

    let mut last_l = 1.0_f32;
    let mut last_r = 1.0_f32;
    for _ in 0..96_000 {
        let (ol, or) = proc_unit.process_sample(0.0, 0.0);
        assert!(ol.is_finite() && or.is_finite());
        last_l = ol;
        last_r = or;
    }
    assert_eq!(last_l, 0.0);
    assert_eq!(last_r, 0.0);
}

#[test]
fn log_grid_batch_evaluation_and_error_validation() {
    let cfg = SpeakerSimConfig {
        mode: MonitorSimMode::Nearfield,
        room_reflection_mix: 0.0,
    };
    let grid = match evaluate_log_grid(
        ResponseCurveTarget::SpeakerSim(cfg),
        48_000.0,
        20.0,
        20_000.0,
        64,
    ) {
        Ok(points) => points,
        Err(err) => panic!("grid eval failed: {err}"),
    };
    assert_eq!(grid.len(), 64);
    for pair in grid.windows(2) {
        assert!(pair[1].freq_hz > pair[0].freq_hz);
        assert!(pair[0].magnitude_db.is_finite());
        assert!(pair[0].phase_rad.is_finite());
    }

    assert_eq!(
        HeadphoneCrossfeedProcessor::new(0.0, HeadphoneSuiteConfig::default()).unwrap_err(),
        HeadphoneCrossfeedError::InvalidSampleRate(0.0)
    );
    assert!(matches!(
        HeadphoneCrossfeedProcessor::new(f64::NAN, HeadphoneSuiteConfig::default()),
        Err(HeadphoneCrossfeedError::InvalidSampleRate(v)) if v.is_nan()
    ));
    let mut proc_unit =
        match HeadphoneCrossfeedProcessor::new(48_000.0, HeadphoneSuiteConfig::default()) {
            Ok(instance) => instance,
            Err(err) => panic!("init failed: {err}"),
        };
    let mut l = [0.0_f32; 4];
    let mut r = [0.0_f32; 3];
    assert_eq!(
        proc_unit.process_block(&mut l, &mut r).unwrap_err(),
        HeadphoneCrossfeedError::StereoLengthMismatch { left: 4, right: 3 }
    );
    let mut odd = [0.0_f32; 5];
    assert_eq!(
        proc_unit.process_interleaved(&mut odd).unwrap_err(),
        HeadphoneCrossfeedError::OddInterleavedLength(5)
    );
    let mut empty = [0.0_f64; 4];
    assert_eq!(
        generate_log_frequencies_into(1_000.0, 100.0, &mut empty).unwrap_err(),
        HeadphoneCrossfeedError::InvalidFrequencyRange {
            min_hz: 1_000.0,
            max_hz: 100.0,
        }
    );

    let custom_ap = AllpassCompConfig {
        enabled: true,
        center_hz: f64::NAN,
        q: -5.0,
    };
    let safe_ap = custom_ap.sanitized(48_000.0);
    assert!(safe_ap.center_hz.is_finite());
    assert!(safe_ap.q >= 0.25);
}
