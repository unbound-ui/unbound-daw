use super::*;
use crate::BLOCK_FRAMES;
use assert_no_alloc::assert_no_alloc;
use std::collections::BTreeSet;
use std::f64::consts::PI;
use std::fs;
use std::path::Path;

fn synth_kick_sample(
    sample_rate_hz: f64,
    len: usize,
    fractional_shift: f64,
    polarity: f64,
) -> Vec<f32> {
    let mut out = Vec::with_capacity(len);
    for n in 0..len {
        let t_samples = (n as f64) - fractional_shift;
        if t_samples < 0.0 {
            out.push(0.0);
            continue;
        }
        let t = t_samples / sample_rate_hz;
        let body_env = (-t * 18.0).exp();
        let body = (2.0 * PI * 75.0 * t).sin() * body_env * 0.85;
        let click_env = (-t * 420.0).exp();
        let click = (2.0 * PI * 2_200.0 * t).sin() * click_env * 0.35;
        let attack_ramp = (t_samples / 6.0).min(1.0);
        out.push(((body + click) * attack_ramp * polarity) as f32);
    }
    out
}

fn synth_snare_burst(sample_rate_hz: f64, len: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(len);
    let mut lcg: u64 = 0x1234_5678_9ABC_DEF0;
    for n in 0..len {
        let t = (n as f64) / sample_rate_hz;
        lcg = lcg.wrapping_mul(6364136223846793005).wrapping_add(1);
        let noise = ((lcg >> 33) as f64 / (u32::MAX as f64)) * 2.0 - 1.0;
        let tone = (2.0 * PI * 195.0 * t).sin() * (-t * 28.0).exp() * 0.55;
        let wires = noise * (-t * 35.0).exp() * 0.45;
        out.push((tone + wires) as f32);
    }
    out
}

fn low_band_energy_40_to_120_hz(signal: &[f32], sample_rate_hz: f64) -> f64 {
    let n = signal.len();
    if n == 0 {
        return 0.0;
    }
    let mut total_energy = 0.0;
    let freqs = [45.0, 60.0, 75.0, 90.0, 105.0, 118.0];
    for &freq in &freqs {
        let mut re = 0.0;
        let mut im = 0.0;
        let w = 2.0 * PI * freq / sample_rate_hz;
        for (i, &s) in signal.iter().enumerate() {
            let phase = w * (i as f64);
            re += f64::from(s) * phase.cos();
            im -= f64::from(s) * phase.sin();
        }
        total_energy += re * re + im * im;
    }
    total_energy / (n as f64)
}

fn build_populated_engine(sample_rate_hz: f64) -> DrumTriggerEngine {
    let mut config = DrumTriggerEngineConfig {
        sample_rate_hz,
        dry_wet_mix: 0.5,
        dynamics_preserve: 0.8,
        ..DrumTriggerEngineConfig::default()
    };
    config.detector.retrigger_holdoff_ms = 8.0;
    config.bleed_gate.open_db = -30.0;
    config.bleed_gate.close_db = -36.0;

    let mut engine = DrumTriggerEngine::new(config).ok().unwrap();
    let kick = synth_kick_sample(sample_rate_hz, 2400, 0.0, 1.0);
    let snare = synth_snare_burst(sample_rate_hz, 2000);

    for slot in 0..MAX_TRIGGER_SLOTS {
        let slot_cfg = TriggerSlotConfig {
            enabled: slot < 4,
            gain_db: -3.0 * (slot as f64),
            pan: if slot % 2 == 0 { -0.15 } else { 0.15 },
            polarity_inverted: false,
            fine_delay_samples: 0.0,
            tune_semitones: if slot == 1 { 2.0 } else { 0.0 },
            attack_ms: 0.0,
            decay_ms: 180.0,
            sustain_level: 0.6,
            release_ms: 60.0,
            mute: false,
            solo: false,
            rr_mode: TriggerRoundRobinMode::Sequential,
        };
        engine.set_slot_config(slot, slot_cfg).ok().unwrap();
        engine
            .configure_velocity_layer(slot, 0, 1, 63)
            .ok()
            .unwrap();
        engine
            .configure_velocity_layer(slot, 1, 64, 127)
            .ok()
            .unwrap();
        for rr in 0..4 {
            let buf = if slot % 2 == 0 {
                SampleBuffer::from_mono(kick.clone())
            } else {
                SampleBuffer::from_mono(snare.clone())
            };
            engine
                .load_slot_sample(slot, 0, rr, buf.clone())
                .ok()
                .unwrap();
            engine.load_slot_sample(slot, 1, rr, buf).ok().unwrap();
        }
    }
    engine
}

#[test]
fn rt_process_block_zero_allocations_under_assert_no_alloc() {
    let sr = 48_000.0;
    let mut engine = build_populated_engine(sr);
    let long_kick = synth_kick_sample(sr, 24_000, 0.0, 1.0);
    for slot in 0..MAX_TRIGGER_SLOTS {
        let mut cfg = engine.voice_pool().slot_config(slot).unwrap();
        cfg.enabled = true;
        engine.set_slot_config(slot, cfg).ok().unwrap();
        for rr in 0..4 {
            engine
                .load_slot_sample(slot, 0, rr, SampleBuffer::from_mono(long_kick.clone()))
                .ok()
                .unwrap();
            engine
                .load_slot_sample(slot, 1, rr, SampleBuffer::from_mono(long_kick.clone()))
                .ok()
                .unwrap();
        }
    }

    let total_blocks = 1_000;
    let mut input_block = [0.0_f32; BLOCK_FRAMES];
    let mut aux0 = [0.0_f32; BLOCK_FRAMES];
    let mut aux1 = [0.0_f32; BLOCK_FRAMES];
    let mut aux2 = [0.0_f32; BLOCK_FRAMES];
    let mut aux3 = [0.0_f32; BLOCK_FRAMES];
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    let kick_burst = synth_kick_sample(sr, BLOCK_FRAMES, 0.0, 1.0);

    assert_no_alloc(|| {
        for block_idx in 0..total_blocks {
            if block_idx % 10 == 0 {
                input_block.copy_from_slice(&kick_burst);
            } else if block_idx % 25 == 12 {
                input_block.copy_from_slice(&kick_burst);
                for s in &mut input_block {
                    *s *= 0.25;
                }
            } else {
                input_block.fill(0.0);
            }
            if block_idx % 25 == 12 {
                aux0.fill(0.65);
                aux1.fill(0.35);
            } else {
                aux0.fill(0.005);
                aux1.fill(0.005);
            }
            aux2.fill(0.002);
            aux3.fill(0.002);

            let aux_refs: [&[f32]; 4] = [&aux0, &aux1, &aux2, &aux3];
            let res = engine.process_block(&input_block, &aux_refs, &mut out_l, &mut out_r);
            assert!(res.is_ok());
        }
    });

    let tele = engine.telemetry();
    assert!(tele.hit_total_count > 10);
    assert!(engine.voice_pool().total_steals() > 0);
    assert!(out_l.iter().all(|v| v.is_finite()));
    assert!(out_r.iter().all(|v| v.is_finite()));
}

#[test]
fn rt_block_vs_offline_consistency() {
    let sr = 48_000.0;
    let total_frames = BLOCK_FRAMES * 64;
    let mut target = vec![0.0_f32; total_frames];
    let mut aux = vec![0.0_f32; total_frames];
    let kick = synth_kick_sample(sr, 1200, 0.0, 1.0);

    for hit_idx in 0..8 {
        let start = hit_idx * 960 + 64;
        for (k, &s) in kick.iter().enumerate() {
            if start + k < total_frames {
                target[start + k] += s * 0.9;
            }
        }
    }
    for (i, a) in aux.iter_mut().enumerate() {
        if (2000..2600).contains(&i) {
            *a = 0.5;
        }
    }

    let mut rt_engine = build_populated_engine(sr);
    let mut offline_engine = build_populated_engine(sr);

    let mut rt_l = vec![0.0_f32; total_frames];
    let mut rt_r = vec![0.0_f32; total_frames];
    for start in (0..total_frames).step_by(BLOCK_FRAMES) {
        let end = (start + BLOCK_FRAMES).min(total_frames);
        let aux_slice = [&aux[start..end]];
        rt_engine
            .process_block(
                &target[start..end],
                &aux_slice,
                &mut rt_l[start..end],
                &mut rt_r[start..end],
            )
            .ok()
            .unwrap();
    }

    let (off_l, off_r) = offline_engine
        .process_offline(&target, &[&aux])
        .ok()
        .unwrap();

    let mut max_abs_diff = 0.0_f64;
    for i in 0..total_frames {
        let dl = (f64::from(rt_l[i]) - f64::from(off_l[i])).abs();
        let dr = (f64::from(rt_r[i]) - f64::from(off_r[i])).abs();
        max_abs_diff = max_abs_diff.max(dl).max(dr);
    }
    assert!(
        max_abs_diff <= 1e-6,
        "RT vs offline max_abs_diff={max_abs_diff} exceeded 1e-6"
    );
}

#[test]
fn denormal_and_nan_inf_chaos_recovery() {
    let sr = 48_000.0;
    let mut engine = build_populated_engine(sr);

    let mut chaos_in = [0.0_f32; BLOCK_FRAMES];
    let mut chaos_aux = [0.0_f32; BLOCK_FRAMES];
    chaos_in[0] = f32::NAN;
    chaos_in[1] = f32::INFINITY;
    chaos_in[2] = f32::NEG_INFINITY;
    chaos_in[3] = 1e-30_f32;
    chaos_in[4] = -1e-38_f32;
    chaos_aux[0] = f32::NAN;
    chaos_aux[1] = f32::INFINITY;
    chaos_aux[2] = f32::NEG_INFINITY;
    chaos_aux[3] = 1e-35_f32;

    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    engine
        .process_block(&chaos_in, &[&chaos_aux], &mut out_l, &mut out_r)
        .ok()
        .unwrap();

    assert!(out_l.iter().all(|v| v.is_finite()));
    assert!(out_r.iter().all(|v| v.is_finite()));

    let silence = [0.0_f32; BLOCK_FRAMES];
    for _ in 0..8 {
        engine
            .process_block(&silence, &[&silence], &mut out_l, &mut out_r)
            .ok()
            .unwrap();
        assert!(out_l.iter().all(|v| v.is_finite()));
        assert!(out_r.iter().all(|v| v.is_finite()));
    }

    let kick = synth_kick_sample(sr, BLOCK_FRAMES * 4, 0.0, 1.0);
    let mut recovered_energy = 0.0_f64;
    for chunk in kick.as_chunks::<BLOCK_FRAMES>().0 {
        engine
            .process_block(chunk, &[&silence], &mut out_l, &mut out_r)
            .ok()
            .unwrap();
        assert!(out_l.iter().all(|v| v.is_finite()));
        assert!(out_r.iter().all(|v| v.is_finite()));
        for &s in &out_l {
            recovered_energy += f64::from(s) * f64::from(s);
        }
    }
    assert!(recovered_energy > 1.0);
    assert!(engine.telemetry().hit_total_count >= 1);
}

#[test]
fn phase_aligner_integer_and_fractional_lag_accuracy() {
    let sr = 48_000.0;
    let len = 1024;
    let base_sample = synth_kick_sample(sr, len, 40.0, 1.0);

    for &(true_lag, polarity) in &[
        (17.0_f64, 1.0_f64),
        (-11.0_f64, 1.0_f64),
        (17.35_f64, 1.0_f64),
        (17.35_f64, -1.0_f64),
        (-8.65_f64, 1.0_f64),
    ] {
        let dry_shifted = synth_kick_sample(sr, len, 40.0 + true_lag, polarity);
        let est = PhaseAligner::estimate_sub_sample_lag(&dry_shifted, &base_sample, 64, true);
        let err = (est.lag_samples - true_lag).abs();
        assert!(
            err <= 0.15,
            "true_lag={true_lag}, polarity={polarity}, est={}, err={err}",
            est.lag_samples
        );
        assert_eq!(est.invert_polarity, polarity < 0.0);
    }
}

#[test]
fn phase_aligner_kick_low_end_coherence_under_half_db_loss() {
    let sr = 48_000.0;
    let len = 2048;
    let offset_samples = 17.35_f64;

    let sample_kick = synth_kick_sample(sr, len, 32.0, 1.0);
    let dry_kick = synth_kick_sample(sr, len, 32.0 + offset_samples, -1.0);

    let mut unaligned_mix = vec![0.0_f32; len];
    let mut ideal_sum_ref = vec![0.0_f32; len];
    for i in 0..len {
        unaligned_mix[i] = 0.5 * dry_kick[i] + 0.5 * sample_kick[i];
        ideal_sum_ref[i] = dry_kick[i];
    }

    let ref_low_e = low_band_energy_40_to_120_hz(&ideal_sum_ref, sr);
    let unaligned_low_e = low_band_energy_40_to_120_hz(&unaligned_mix, sr);
    let unaligned_loss_db = 10.0 * (ref_low_e / unaligned_low_e.max(1e-12)).log10();
    assert!(
        unaligned_loss_db > 12.0,
        "expected unaligned cancellation > 12 dB, got {unaligned_loss_db:.2} dB"
    );

    let est = PhaseAligner::estimate_sub_sample_lag(&dry_kick, &sample_kick, 64, true);
    assert!((est.lag_samples - offset_samples).abs() <= 0.15);
    assert!(est.invert_polarity);

    let mut aligner = PhaseAligner::new(
        sr,
        PhaseAlignConfig {
            mode: PhaseAlignMode::ManualSamples,
            manual_offset_samples: est.lag_samples,
            auto_polarity_invert: true,
            ..PhaseAlignConfig::default()
        },
    );
    let pol = if est.invert_polarity { -1.0 } else { 1.0 };
    let mut aligned_mix = vec![0.0_f32; len];
    for i in 0..len {
        let (wl, _wr) = aligner.process_wet_stereo(
            f64::from(sample_kick[i]) * pol,
            f64::from(sample_kick[i]) * pol,
            f64::from(dry_kick[i]),
        );
        aligned_mix[i] = (0.5 * f64::from(dry_kick[i]) + 0.5 * wl) as f32;
    }

    let aligned_low_e = low_band_energy_40_to_120_hz(&aligned_mix, sr);
    let aligned_loss_db = 10.0 * (ref_low_e / aligned_low_e.max(1e-12)).log10();
    assert!(
        aligned_loss_db.abs() < 0.5,
        "expected aligned 40-120 Hz energy loss < 0.5 dB, got {aligned_loss_db:.3} dB"
    );
    assert!(
        aligner.phase_correlation() > 0.9,
        "expected phase_correlation > 0.9, got {}",
        aligner.phase_correlation()
    );
}

#[test]
fn multiband_detector_three_band_separation_and_retrigger_guard() {
    let sr = 48_000.0;
    let mut detector = MultibandTransientDetector::new(
        sr,
        MultibandDetectorConfig {
            retrigger_holdoff_ms: 18.0,
            retrigger_mask_slope_db_per_ms: 0.4,
            salience_threshold: 0.03,
            ..MultibandDetectorConfig::default()
        },
    );

    let mut low_band_peak = 0.0_f64;
    let mut high_band_on_low = 0.0_f64;
    for n in 0..480 {
        let s = (2.0 * PI * 70.0 * (n as f64) / sr).sin() as f32;
        let frame = detector.process_sample(s);
        low_band_peak = low_band_peak.max(frame.band_fast_env[0]);
        high_band_on_low = high_band_on_low.max(frame.band_fast_env[2]);
    }
    assert!(low_band_peak > high_band_on_low * 3.0);

    detector.reset();
    let mut triggers = Vec::new();
    let mut masked_count = 0usize;
    let hit_positions = [100usize, 500, 3500];
    let hit_gains = [0.95_f32, 0.45_f32, 0.85_f32];
    let mut signal = vec![0.0_f32; 5000];
    for (&pos, &gain) in hit_positions.iter().zip(hit_gains.iter()) {
        for k in 0..120 {
            let env = (-(k as f64) / 25.0).exp();
            let s = (2.0 * PI * 3_500.0 * (k as f64) / sr).sin() * env * f64::from(gain);
            signal[pos + k] += s as f32;
        }
    }

    for (i, &s) in signal.iter().enumerate() {
        let frame = detector.process_sample(s);
        if frame.candidate_trigger {
            detector.notify_trigger_accepted(frame.peak_db);
            triggers.push(i);
        }
        if frame.retrigger_masked {
            masked_count += 1;
        }
    }

    assert_eq!(
        triggers.len(),
        2,
        "expected 2 accepted hits, got {triggers:?}"
    );
    assert!(masked_count >= 1, "expected 8.3 ms bounce to be masked");
    assert!((triggers[0] as isize - 100).abs() < 40);
    assert!((triggers[1] as isize - 3500).abs() < 40);
}

#[test]
fn bleed_gate_suppresses_aux_bleed_and_passes_target_hits() {
    let sr = 48_000.0;
    let mut gate = SuppressedBleedGate::new(
        sr,
        BleedGateConfig {
            enabled: true,
            open_db: -30.0,
            close_db: -36.0,
            bleed_rejection_ratio_db: 6.0,
            ..BleedGateConfig::default()
        },
    );

    let mut aux_loud = [0.0_f32; MAX_AUX_BLEED_CHANNELS];
    aux_loud[0] = 0.8;
    for _ in 0..64 {
        let _ = gate.process_sample(-18.0, &[0.12, 0.12, 0.12], &aux_loud, 1, false);
    }
    let bleed_decision = gate.process_sample(-18.0, &[0.12, 0.12, 0.12], &aux_loud, 1, true);
    assert!(!bleed_decision.triggered);
    assert!(bleed_decision.suppressed);
    assert!(bleed_decision.bleed_confidence > 0.7);
    assert!(bleed_decision.bleed_floor_db > -10.0);

    let mut aux_quiet = [0.0_f32; MAX_AUX_BLEED_CHANNELS];
    aux_quiet[0] = 0.01;
    for _ in 0..6000 {
        let _ = gate.process_sample(-45.0, &[0.005, 0.005, 0.005], &aux_quiet, 1, false);
    }
    let true_hit = gate.process_sample(-6.0, &[0.5, 0.5, 0.5], &aux_quiet, 1, true);
    assert!(true_hit.triggered);
    assert!(!true_hit.suppressed);
    assert!(true_hit.bleed_confidence < 0.2);
}

#[test]
fn sample_voice_pool_8_slots_16_vel_8_rr_and_voice_stealing() {
    let sr = 48_000.0;
    let mut pool = SampleVoicePool::new(sr, RenderSeed::new(42));

    for slot in 0..MAX_TRIGGER_SLOTS {
        let mode = match slot % 4 {
            0 => TriggerRoundRobinMode::Sequential,
            1 => TriggerRoundRobinMode::NoRepeatDeterministic,
            2 => TriggerRoundRobinMode::AlternatingLeftRight,
            _ => TriggerRoundRobinMode::WeightedCycle,
        };
        assert!(pool.set_slot_config(
            slot,
            TriggerSlotConfig {
                enabled: true,
                gain_db: 0.0,
                pan: 0.0,
                polarity_inverted: slot == 7,
                fine_delay_samples: if slot == 6 { 4.0 } else { 0.0 },
                tune_semitones: if slot == 5 { 12.0 } else { 0.0 },
                attack_ms: 0.5,
                decay_ms: 120.0,
                sustain_level: 0.8,
                release_ms: 40.0,
                mute: false,
                solo: false,
                rr_mode: mode,
            },
        ));
        for layer in 0..MAX_VELOCITY_LAYERS {
            let min_v = (layer * 8 + 1).min(127) as u8;
            let max_v = if layer == MAX_VELOCITY_LAYERS - 1 {
                127
            } else {
                ((layer + 1) * 8).min(127) as u8
            };
            assert!(pool.configure_velocity_layer(slot, layer, min_v, max_v));
            for rr in 0..MAX_RR_VARIATIONS {
                let amp = 0.2 + 0.05 * (rr as f32);
                let buf = SampleBuffer::from_mono(vec![amp; 256]);
                assert!(pool.load_slot_sample(slot, layer, rr, buf).is_some());
            }
        }
    }

    for i in 0..12 {
        let vel = ((i * 10 + 5).min(127)) as u8;
        pool.trigger_hit(vel, 1.0, 0.0);
        let (l, r) = pool.process_sample();
        assert!(l.is_finite() && r.is_finite());
    }

    assert_eq!(pool.active_voice_count() as usize, MAX_ACTIVE_VOICES);
    assert!(pool.total_steals() > 0);

    let mut pol_pool = SampleVoicePool::new(sr, RenderSeed::new(7));
    pol_pool.set_slot_config(
        0,
        TriggerSlotConfig {
            enabled: true,
            polarity_inverted: false,
            ..TriggerSlotConfig::default()
        },
    );
    pol_pool.load_slot_sample(0, 0, 0, SampleBuffer::from_mono(vec![0.5; 64]));
    pol_pool.trigger_hit(127, 1.0, 0.0);
    let (pos_l, _) = pol_pool.process_sample();

    let mut inv_pool = SampleVoicePool::new(sr, RenderSeed::new(7));
    inv_pool.set_slot_config(
        0,
        TriggerSlotConfig {
            enabled: true,
            polarity_inverted: true,
            ..TriggerSlotConfig::default()
        },
    );
    inv_pool.load_slot_sample(0, 0, 0, SampleBuffer::from_mono(vec![0.5; 64]));
    inv_pool.trigger_hit(127, 1.0, 0.0);
    let (neg_l, _) = inv_pool.process_sample();

    assert!((pos_l + neg_l).abs() < 1e-6);
    assert!(pos_l > 0.1 && neg_l < -0.1);
}

#[test]
fn param_smoother_zipper_free_dry_wet_and_gain() {
    let sr = 48_000.0;
    let mut engine = build_populated_engine(sr);
    engine.set_dry_wet_mix(0.0);
    engine.set_output_gain_db(0.0);

    let dc = [0.5_f32; BLOCK_FRAMES];
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    for _ in 0..8 {
        engine
            .process_block(&dc, &[], &mut out_l, &mut out_r)
            .ok()
            .unwrap();
    }
    let before = out_l[BLOCK_FRAMES - 1];

    engine.set_dry_wet_mix(1.0);
    engine.set_output_gain_db(-12.0);
    engine
        .process_block(&dc, &[], &mut out_l, &mut out_r)
        .ok()
        .unwrap();
    let first_step = (f64::from(out_l[0]) - f64::from(before)).abs();
    assert!(
        first_step < 0.05,
        "expected smooth transition without zipper step, got delta={first_step}"
    );
}

#[test]
fn telemetry_frame_updates_waveform_hits_bands_phase_and_slots() {
    let sr = 48_000.0;
    let mut engine = build_populated_engine(sr);
    let kick = synth_kick_sample(sr, BLOCK_FRAMES * 8, 0.0, 1.0);
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    for chunk in kick.as_chunks::<BLOCK_FRAMES>().0 {
        engine
            .process_block(chunk, &[], &mut out_l, &mut out_r)
            .ok()
            .unwrap();
    }

    let tele = engine.telemetry();
    assert_eq!(tele.sample_cursor, (BLOCK_FRAMES * 8) as u64);
    assert!(tele.hit_total_count >= 1);
    assert!(tele.waveform_max.iter().any(|&v| v > 0.1));
    assert!(tele.band_energies_db[0] > DB_FLOOR as f32);
    assert!(tele.slot_levels_db[0] > DB_FLOOR as f32);
    assert!((-1.0..=1.0).contains(&tele.phase_correlation));
}

#[test]
fn config_validation_and_error_handling() {
    assert!(matches!(
        DrumTriggerEngine::new(DrumTriggerEngineConfig {
            sample_rate_hz: 0.0,
            ..DrumTriggerEngineConfig::default()
        }),
        Err(DrumTriggerError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        DrumTriggerEngine::new(DrumTriggerEngineConfig {
            sample_rate_hz: f64::NAN,
            ..DrumTriggerEngineConfig::default()
        }),
        Err(DrumTriggerError::InvalidSampleRate { .. })
    ));

    let mut engine = DrumTriggerEngine::new(DrumTriggerEngineConfig::default())
        .ok()
        .unwrap();
    assert!(matches!(
        engine.set_slot_config(MAX_TRIGGER_SLOTS, TriggerSlotConfig::default()),
        Err(DrumTriggerError::InvalidSlotIndex { .. })
    ));
    assert!(matches!(
        engine.configure_velocity_layer(0, MAX_VELOCITY_LAYERS, 1, 127),
        Err(DrumTriggerError::InvalidVelocityLayerIndex { .. })
    ));
    assert!(matches!(
        engine.configure_velocity_layer(0, 0, 0, 127),
        Err(DrumTriggerError::InvalidVelocityRange { .. })
    ));
    assert!(matches!(
        engine.load_slot_sample(0, 0, MAX_RR_VARIATIONS, SampleBuffer::from_mono(vec![0.1])),
        Err(DrumTriggerError::InvalidRoundRobinIndex { .. })
    ));
    assert!(matches!(
        engine.load_slot_sample(0, 0, 0, SampleBuffer::from_mono(Vec::new())),
        Err(DrumTriggerError::EmptySampleBuffer)
    ));

    let input = [0.0_f32; 16];
    let mut out_l = [0.0_f32; 8];
    let mut out_r = [0.0_f32; 16];
    assert!(matches!(
        engine.process_block(&input, &[], &mut out_l, &mut out_r),
        Err(DrumTriggerError::BufferLengthMismatch { .. })
    ));

    let bad_aux = [0.0_f32; 8];
    let mut good_l = [0.0_f32; 16];
    assert!(matches!(
        engine.process_block(&input, &[&bad_aux], &mut good_l, &mut out_r),
        Err(DrumTriggerError::AuxBufferLengthMismatch { .. })
    ));
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/drum_trigger_engine_dsp");
    let entries = fs::read_dir(&dir).ok().unwrap();
    let mut checked_files = BTreeSet::new();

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
        if name != "tests.rs" {
            for forbidden in [
                "unsafe",
                "extern ",
                "HashMap",
                "HashSet",
                ".unwrap(",
                ".expect(",
                "panic!(",
                "todo!(",
                "unimplemented!(",
            ] {
                assert!(
                    !content.contains(forbidden),
                    "forbidden token '{forbidden}' found in {name}"
                );
            }
        }
        checked_files.insert(name);
    }

    assert!(checked_files.len() >= 7);
    assert!(checked_files.contains("mod.rs"));
    assert!(checked_files.contains("multiband_detector.rs"));
    assert!(checked_files.contains("bleed_gate.rs"));
    assert!(checked_files.contains("phase_aligner.rs"));
    assert!(checked_files.contains("sample_voice_pool.rs"));
    assert!(checked_files.contains("telemetry.rs"));
    assert!(checked_files.contains("tests.rs"));
}
