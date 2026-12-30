use std::collections::BTreeSet;
use std::f64::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use crate::numeric_stability::count_subnormals_f32;
use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};

use super::{
    AuditionListenMode, ChannelProcessingMode, DynamicEqNodeParams, EqFilterShape,
    Lr4TransientShaperDsp, ResonanceCharacterMode, SPECDYN_FFT_SIZE, SPECDYN_MAX_EQ_NODES,
    SpectralDynamicsDspError, SpectralDynamicsDspParams, SpectralDynamicsSlotParams,
    SpectralDynamicsStudioDsp,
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

fn generate_pink_noise(len: usize, seed: u64, amplitude: f64) -> Vec<f32> {
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(seed));
    let mut b0 = 0.0_f64;
    let mut b1 = 0.0_f64;
    let mut b2 = 0.0_f64;
    let mut b3 = 0.0_f64;
    let mut b4 = 0.0_f64;
    let mut b5 = 0.0_f64;
    let mut b6 = 0.0_f64;
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        let white = rng.next_f64_bipolar();
        b0 = 0.99886 * b0 + white * 0.055_517_9;
        b1 = 0.99332 * b1 + white * 0.075_075_9;
        b2 = 0.96900 * b2 + white * 0.153_852_0;
        b3 = 0.86650 * b3 + white * 0.310_485_6;
        b4 = 0.55000 * b4 + white * 0.532_952_2;
        b5 = -0.7616 * b5 - white * 0.016_898_0;
        let pink = b0 + b1 + b2 + b3 + b4 + b5 + b6 + white * 0.5362;
        b6 = white * 0.115_926;
        out.push((pink * 0.11 * amplitude) as f32);
    }
    out
}

fn full_load_params() -> SpectralDynamicsDspParams {
    let mut slot_a = SpectralDynamicsSlotParams::default();
    let freqs = [
        45.0, 90.0, 180.0, 350.0, 700.0, 1200.0, 2200.0, 3500.0, 5200.0, 8000.0, 11_500.0, 15_000.0,
    ];
    let shapes = [
        EqFilterShape::LowCut,
        EqFilterShape::LowShelf,
        EqFilterShape::Bell,
        EqFilterShape::Bell,
        EqFilterShape::Bell,
        EqFilterShape::Notch,
        EqFilterShape::Bell,
        EqFilterShape::Bell,
        EqFilterShape::TiltShelf,
        EqFilterShape::HighShelf,
        EqFilterShape::Bell,
        EqFilterShape::HighCut,
    ];
    let modes = [
        ChannelProcessingMode::Stereo,
        ChannelProcessingMode::Mid,
        ChannelProcessingMode::Side,
        ChannelProcessingMode::Left,
        ChannelProcessingMode::Right,
        ChannelProcessingMode::Stereo,
        ChannelProcessingMode::Mid,
        ChannelProcessingMode::Side,
        ChannelProcessingMode::Stereo,
        ChannelProcessingMode::Stereo,
        ChannelProcessingMode::Mid,
        ChannelProcessingMode::Stereo,
    ];
    for i in 0..SPECDYN_MAX_EQ_NODES {
        slot_a.eq_nodes[i] = DynamicEqNodeParams {
            enabled: true,
            solo: false,
            shape: shapes[i],
            channel_mode: modes[i],
            freq_hz: freqs[i],
            static_gain_db: if i % 2 == 0 { 1.5 } else { -1.5 },
            q: 1.4 + (i as f64) * 0.3,
            dynamic_enabled: true,
            dynamic_range_db: if i % 3 == 0 { -6.0 } else { 3.0 },
            threshold_db: -24.0,
            auto_threshold: i % 4 == 0,
            knee_db: 6.0,
            attack_ms: 8.0,
            release_ms: 90.0,
            use_external_sidechain: i % 2 == 1,
        };
    }
    slot_a.resonance.enabled = true;
    slot_a.resonance.depth = 5.0;
    slot_a.resonance.sharpness = 6.0;
    slot_a.resonance.selectivity = 3.0;
    slot_a.resonance.weight_nodes[0].enabled = true;
    slot_a.resonance.weight_nodes[0].freq_hz = 3500.0;
    slot_a.resonance.weight_nodes[0].weight_gain_db = 4.0;
    slot_a.transient.enabled = true;
    slot_a.transient.bands[0].transient_gain_db = 3.0;
    slot_a.transient.bands[1].sustain_gain_db = -3.0;
    slot_a.transient.bands[2].transient_gain_db = 2.0;
    slot_a.transient.bands[3].sustain_gain_db = 1.5;

    let mut slot_b = slot_a;
    slot_b.resonance.character = ResonanceCharacterMode::Hard;
    slot_b.output_trim_db = -1.0;

    SpectralDynamicsDspParams {
        slot_a,
        slot_b,
        use_slot_b: false,
        auto_gain_match: true,
        bypass: false,
        listen_mode: AuditionListenMode::Program,
    }
}

#[test]
fn rt_zero_alloc_full_load_512_blocks() {
    let mut dsp = SpectralDynamicsStudioDsp::new(48_000.0).ok().unwrap();
    let params = full_load_params();
    dsp.set_params(&params).ok().unwrap();

    let mut left = [0.0_f32; BLOCK_FRAMES];
    let mut right = [0.0_f32; BLOCK_FRAMES];
    let mut sc_l = [0.0_f32; BLOCK_FRAMES];
    let mut sc_r = [0.0_f32; BLOCK_FRAMES];

    let snapshot = assert_no_alloc(|| {
        let mut last = None;
        for blk in 0..512_usize {
            if blk == 128 {
                dsp.switch_ab_slot(true);
            } else if blk == 320 {
                dsp.switch_ab_slot(false);
            }
            for i in 0..BLOCK_FRAMES {
                let t = ((blk * BLOCK_FRAMES + i) as f64) / 48_000.0;
                left[i] = (0.3 * (TAU * 440.0 * t).sin() + 0.15 * (TAU * 3500.0 * t).sin()) as f32;
                right[i] =
                    (0.3 * (TAU * 554.37 * t).sin() + 0.15 * (TAU * 3500.0 * t).sin()) as f32;
                sc_l[i] = (0.25 * (TAU * 220.0 * t).sin()) as f32;
                sc_r[i] = (0.25 * (TAU * 220.0 * t).sin()) as f32;
            }
            let res = dsp.process_block(&mut left, &mut right, Some(&sc_l), Some(&sc_r));
            last = res.ok();
        }
        last
    });

    let snap = snapshot.unwrap();
    assert_eq!(snap.total_latency_samples, SPECDYN_FFT_SIZE);
    assert!(snap.peak_out_dbfs.is_finite());
    assert!(snap.auto_gain_comp_db.is_finite());
}

#[test]
fn rt_chunk_sizes_match_offline_within_1e6() {
    let sr = 48_000.0;
    let total_len = 8192_usize;
    let in_l = generate_pink_noise(total_len, 0x7840_0001, 0.5);
    let in_r = generate_pink_noise(total_len, 0x7840_0002, 0.5);
    let sc_l = generate_pink_noise(total_len, 0x7840_0003, 0.4);
    let sc_r = generate_pink_noise(total_len, 0x7840_0004, 0.4);

    let params = full_load_params();

    let mut offline_dsp = SpectralDynamicsStudioDsp::new(sr).ok().unwrap();
    offline_dsp.set_params(&params).ok().unwrap();
    let (off_l, off_r, _) = offline_dsp
        .process_offline_stereo(&in_l, &in_r, Some(&sc_l), Some(&sc_r))
        .ok()
        .unwrap();

    for chunk_size in [64_usize, 128, 256] {
        let mut rt_dsp = SpectralDynamicsStudioDsp::new(sr).ok().unwrap();
        rt_dsp.set_params(&params).ok().unwrap();
        let mut rt_l = in_l.clone();
        let mut rt_r = in_r.clone();
        let mut pos = 0_usize;
        while pos < total_len {
            let end = (pos + chunk_size).min(total_len);
            rt_dsp
                .process_block(
                    &mut rt_l[pos..end],
                    &mut rt_r[pos..end],
                    Some(&sc_l[pos..end]),
                    Some(&sc_r[pos..end]),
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
fn bypass_cola_reconstruction_and_lr4_flatness() {
    let sr = 48_000.0;
    let total_len = 12_288_usize;
    let in_l = generate_pink_noise(total_len, 0x7840_0010, 0.7);
    let in_r = generate_pink_noise(total_len, 0x7840_0011, 0.7);

    let mut dsp = SpectralDynamicsStudioDsp::new(sr).ok().unwrap();
    assert_eq!(dsp.latency_samples(), 2048);

    let params = SpectralDynamicsDspParams::default();
    dsp.set_params(&params).ok().unwrap();
    let (out_l, out_r, _) = dsp
        .process_offline_stereo(&in_l, &in_r, None, None)
        .ok()
        .unwrap();

    let lat = dsp.latency_samples();
    let mut max_err = 0.0_f32;
    for i in lat..total_len {
        let err_l = (out_l[i] - in_l[i - lat]).abs();
        let err_r = (out_r[i] - in_r[i - lat]).abs();
        max_err = max_err.max(err_l).max(err_r);
    }
    assert!(max_err <= 1e-6, "bypass COLA max_err={max_err}");

    let test_freqs = [
        40.0, 80.0, 180.0, 400.0, 1200.0, 2500.0, 5500.0, 10_000.0, 16_000.0,
    ];
    let xovers = [180.0, 1200.0, 5500.0];
    for &freq in &test_freqs {
        let mut shaper = Lr4TransientShaperDsp::new(sr);
        let settle = 4800_usize;
        let periods = (freq * 0.25_f64).round().max(12.0);
        let measure = (periods * sr / freq).round() as usize;
        let mut in_energy = 0.0_f64;
        let mut out_energy = 0.0_f64;
        for n in 0..(settle + measure) {
            let x = (TAU * freq * (n as f64) / sr).sin();
            let (bl, _) = shaper.split_4_bands_lr4(x, x, xovers);
            let sum = bl[0] + bl[1] + bl[2] + bl[3];
            if n >= settle {
                in_energy += x * x;
                out_energy += sum * sum;
            }
        }
        let mag_db = 10.0 * (out_energy / in_energy).log10();
        assert!(
            mag_db.abs() <= 0.10,
            "LR4 flatness at {freq} Hz exceeded ±0.10 dB: {mag_db:.4} dB"
        );
    }
}

#[test]
fn tpt_svf_high_freq_high_q_stability_and_external_sidechain() {
    let sr = 48_000.0;
    let mut dsp = SpectralDynamicsStudioDsp::new(sr).ok().unwrap();
    let mut params = SpectralDynamicsDspParams::default();
    params.slot_a.eq_nodes[0] = DynamicEqNodeParams {
        enabled: true,
        solo: false,
        shape: EqFilterShape::Bell,
        channel_mode: ChannelProcessingMode::Stereo,
        freq_hz: 16_000.0,
        static_gain_db: 0.0,
        q: 12.0,
        dynamic_enabled: true,
        dynamic_range_db: -18.0,
        threshold_db: -24.0,
        auto_threshold: false,
        knee_db: 3.0,
        attack_ms: 0.2,
        release_ms: 10.0,
        use_external_sidechain: false,
    };
    dsp.set_params(&params).ok().unwrap();

    let len = 8192_usize;
    let mut in_l = Vec::with_capacity(len);
    let mut in_r = Vec::with_capacity(len);
    for n in 0..len {
        let env = if (n / 128) % 2 == 0 { 0.8 } else { 0.05 };
        let s = (env * (TAU * 16_000.0 * (n as f64) / sr).sin()) as f32;
        in_l.push(s);
        in_r.push(s);
    }
    let (out_l, out_r, _) = dsp
        .process_offline_stereo(&in_l, &in_r, None, None)
        .ok()
        .unwrap();
    for i in 0..len {
        assert!(out_l[i].is_finite() && out_r[i].is_finite());
        assert!(out_l[i].abs() < 2.0 && out_r[i].abs() < 2.0);
    }

    let mut sc_dsp = SpectralDynamicsStudioDsp::new(sr).ok().unwrap();
    let mut sc_params = SpectralDynamicsDspParams::default();
    sc_params.slot_a.eq_nodes[0] = DynamicEqNodeParams {
        enabled: true,
        solo: false,
        shape: EqFilterShape::Bell,
        channel_mode: ChannelProcessingMode::Stereo,
        freq_hz: 1000.0,
        static_gain_db: 0.0,
        q: 2.0,
        dynamic_enabled: true,
        dynamic_range_db: -12.0,
        threshold_db: -24.0,
        auto_threshold: false,
        knee_db: 2.0,
        attack_ms: 2.0,
        release_ms: 60.0,
        use_external_sidechain: true,
    };
    sc_dsp.set_params(&sc_params).ok().unwrap();

    let sc_len = 16_384_usize;
    let mut main_sig = Vec::with_capacity(sc_len);
    let mut ext_sc = Vec::with_capacity(sc_len);
    for n in 0..sc_len {
        let t = (n as f64) / sr;
        main_sig.push((0.3 * (TAU * 1000.0 * t).sin()) as f32);
        ext_sc.push((0.8 * (TAU * 1000.0 * t).sin()) as f32);
    }

    let (no_sc_l, _, _) = sc_dsp
        .process_offline_stereo(&main_sig, &main_sig, None, None)
        .ok()
        .unwrap();
    sc_dsp.reset();
    let (with_sc_l, _, snap) = sc_dsp
        .process_offline_stereo(&main_sig, &main_sig, Some(&ext_sc), Some(&ext_sc))
        .ok()
        .unwrap();

    let p_base = goertzel_power(&no_sc_l[10_000..14_000], sr, 1000.0);
    let p_duck = goertzel_power(&with_sc_l[10_000..14_000], sr, 1000.0);
    let diff_db = 10.0 * (p_duck / p_base).log10();
    assert!(
        (diff_db - (-12.0)).abs() < 1.5,
        "expected external sidechain duck near -12 dB, got {diff_db:.2} dB (dyn_gain={:.2})",
        snap.eq_node_dynamic_gain_db[0]
    );
}

#[test]
fn spectral_resonance_targeted_suppression_and_delta_listen() {
    let sr = 48_000.0;
    let len = 32_768_usize;
    let pink = generate_pink_noise(len, 0x7840_0020, 0.25);

    let mut sig = Vec::with_capacity(len);
    for (n, &p) in pink.iter().enumerate() {
        let t = (n as f64) / sr;
        let res_tone = 0.22 * (TAU * 3500.0 * t).sin();
        sig.push(p + res_tone as f32);
    }

    let mut dsp_bypass = SpectralDynamicsStudioDsp::new(sr).ok().unwrap();
    let (base_l, _, _) = dsp_bypass
        .process_offline_stereo(&sig, &sig, None, None)
        .ok()
        .unwrap();

    let mut params = SpectralDynamicsDspParams::default();
    params.slot_a.resonance.enabled = true;
    params.slot_a.resonance.character = ResonanceCharacterMode::Soft;
    params.slot_a.resonance.depth = 6.0;
    params.slot_a.resonance.sharpness = 6.0;
    params.slot_a.resonance.selectivity = 3.0;
    params.slot_a.resonance.attack_ms = 5.0;
    params.slot_a.resonance.release_ms = 40.0;
    params.slot_a.resonance.wet_mix = 1.0;

    let mut dsp_sup = SpectralDynamicsStudioDsp::new(sr).ok().unwrap();
    dsp_sup.set_params(&params).ok().unwrap();
    let (sup_l, _, snap) = dsp_sup
        .process_offline_stereo(&sig, &sig, None, None)
        .ok()
        .unwrap();

    let slice = 16_384..28_672;
    let p_res_base = goertzel_power(&base_l[slice.clone()], sr, 3500.0);
    let p_res_sup = goertzel_power(&sup_l[slice.clone()], sr, 3500.0);
    let reduction_db = 10.0 * (p_res_base / p_res_sup.max(1e-18)).log10();
    assert!(
        reduction_db >= 8.0,
        "expected >= 8 dB resonance suppression at 3500 Hz, got {reduction_db:.2} dB"
    );

    for &adj_hz in &[900.0, 1500.0, 7500.0] {
        let p_adj_base = goertzel_power(&base_l[slice.clone()], sr, adj_hz);
        let p_adj_sup = goertzel_power(&sup_l[slice.clone()], sr, adj_hz);
        let adj_diff_db = (10.0 * (p_adj_sup / p_adj_base.max(1e-18)).log10()).abs();
        assert!(
            adj_diff_db < 1.0,
            "adjacent band {adj_hz} Hz fluctuated by {adj_diff_db:.3} dB (>= 1.0 dB)"
        );
    }

    let min_tel_red = snap
        .resonance_reduction_db
        .iter()
        .copied()
        .fold(0.0_f32, f32::min);
    assert!(
        min_tel_red < -4.0,
        "expected telemetry resonance reduction < -4 dB, got {min_tel_red:.2}"
    );

    params.listen_mode = AuditionListenMode::ResonanceDelta;
    let mut dsp_delta = SpectralDynamicsStudioDsp::new(sr).ok().unwrap();
    dsp_delta.set_params(&params).ok().unwrap();
    let (delta_l, _, _) = dsp_delta
        .process_offline_stereo(&sig, &sig, None, None)
        .ok()
        .unwrap();

    let p_delta_3500 = goertzel_power(&delta_l[slice.clone()], sr, 3500.0);
    let p_delta_900 = goertzel_power(&delta_l[slice], sr, 900.0);
    let delta_ratio_db = 10.0 * (p_delta_3500 / p_delta_900.max(1e-18)).log10();
    assert!(
        delta_ratio_db > 15.0,
        "delta listen should isolate 3500 Hz resonance, got ratio {delta_ratio_db:.2} dB"
    );
}

#[test]
fn transient_and_sustain_decoupled_shaping() {
    let sr = 48_000.0;
    let len = 32_768_usize;
    let impulse_idx = 16_000_usize;

    let mut sig = Vec::with_capacity(len);
    for n in 0..len {
        let t = (n as f64) / sr;
        let sine = 0.10 * (TAU * 600.0 * t).sin();
        let burst = if n >= impulse_idx && n < impulse_idx + 600 {
            let dt = (n - impulse_idx) as f64;
            let env = (1.0 - (-dt / 12.0).exp()) * (-dt / 140.0).exp();
            0.65 * env * (TAU * 600.0 * t).sin()
        } else {
            0.0
        };
        sig.push((sine + burst) as f32);
    }

    let mut dsp_dry = SpectralDynamicsStudioDsp::new(sr).ok().unwrap();
    let (dry_l, _, _) = dsp_dry
        .process_offline_stereo(&sig, &sig, None, None)
        .ok()
        .unwrap();

    let lat = dsp_dry.latency_samples();
    let peak_win = (impulse_idx + lat)..(impulse_idx + lat + 400);
    let sustain_win = (impulse_idx + lat - 4000)..(impulse_idx + lat - 500);
    let tail_win = (impulse_idx + lat + 6000)..(impulse_idx + lat + 10_000);

    let peak_of = |buf: &[f32], range: std::ops::Range<usize>| -> f64 {
        buf[range]
            .iter()
            .fold(0.0_f64, |acc, &x| acc.max(f64::from(x.abs())))
    };
    let rms_of = |buf: &[f32], range: std::ops::Range<usize>| -> f64 {
        let len = range.len() as f64;
        let sum: f64 = buf[range]
            .iter()
            .map(|&x| f64::from(x) * f64::from(x))
            .sum();
        (sum / len).sqrt()
    };

    let dry_peak = peak_of(&dry_l, peak_win.clone());
    let dry_sustain_rms = rms_of(&dry_l, sustain_win.clone());
    let dry_tail_rms = rms_of(&dry_l, tail_win.clone());

    let mut params_boost = SpectralDynamicsDspParams::default();
    params_boost.slot_a.transient.enabled = true;
    for b in &mut params_boost.slot_a.transient.bands {
        b.transient_gain_db = 9.0;
        b.sustain_gain_db = 0.0;
        b.sensitivity = 2.0;
    }
    let mut dsp_boost = SpectralDynamicsStudioDsp::new(sr).ok().unwrap();
    dsp_boost.set_params(&params_boost).ok().unwrap();
    let (boost_l, _, _) = dsp_boost
        .process_offline_stereo(&sig, &sig, None, None)
        .ok()
        .unwrap();

    let boost_peak = peak_of(&boost_l, peak_win.clone());
    let boost_sustain_rms = rms_of(&boost_l, sustain_win);
    let peak_gain_db = 20.0 * (boost_peak / dry_peak).log10();
    let sustain_fluct_db = (20.0 * (boost_sustain_rms / dry_sustain_rms).log10()).abs();
    assert!(
        peak_gain_db >= 6.0,
        "expected >= 6 dB transient attack boost, got {peak_gain_db:.2} dB"
    );
    assert!(
        sustain_fluct_db < 0.5,
        "expected < 0.5 dB sustain fluctuation during transient boost, got {sustain_fluct_db:.3} dB"
    );

    let mut params_cut = SpectralDynamicsDspParams::default();
    params_cut.slot_a.transient.enabled = true;
    for b in &mut params_cut.slot_a.transient.bands {
        b.transient_gain_db = 0.0;
        b.sustain_gain_db = -9.0;
        b.sensitivity = 2.0;
    }
    let mut dsp_cut = SpectralDynamicsStudioDsp::new(sr).ok().unwrap();
    dsp_cut.set_params(&params_cut).ok().unwrap();
    let (cut_l, _, _) = dsp_cut
        .process_offline_stereo(&sig, &sig, None, None)
        .ok()
        .unwrap();

    let cut_peak = peak_of(&cut_l, peak_win);
    let cut_tail_rms = rms_of(&cut_l, tail_win);
    let retention = cut_peak / dry_peak;
    let tail_cut_db = 20.0 * (cut_tail_rms / dry_tail_rms).log10();
    assert!(
        retention >= 0.90,
        "expected >= 90% attack peak retention on -9 dB sustain cut, got {:.1}%",
        retention * 100.0
    );
    assert!(
        tail_cut_db <= -6.0,
        "expected tail attenuated <= -6 dB, got {tail_cut_db:.2} dB"
    );
}

#[test]
fn ab_clickless_crossfade_autogain_and_nan_denormal_immunity() {
    let sr = 48_000.0;
    let mut dsp = SpectralDynamicsStudioDsp::new(sr).ok().unwrap();
    let mut params = SpectralDynamicsDspParams::default();
    params.slot_a.output_trim_db = 0.0;
    params.slot_b.output_trim_db = -6.0;
    params.auto_gain_match = false;
    dsp.set_params(&params).ok().unwrap();

    let total_blocks = 80_usize;
    let mut out_stream = Vec::with_capacity(total_blocks * BLOCK_FRAMES);
    for blk in 0..total_blocks {
        if blk == 40 {
            dsp.switch_ab_slot(true);
        }
        let mut l = [0.0_f32; BLOCK_FRAMES];
        let mut r = [0.0_f32; BLOCK_FRAMES];
        for i in 0..BLOCK_FRAMES {
            let t = ((blk * BLOCK_FRAMES + i) as f64) / sr;
            let v = (0.5 * (TAU * 440.0 * t).sin()) as f32;
            l[i] = v;
            r[i] = v;
        }
        dsp.process_block(&mut l, &mut r, None, None).ok().unwrap();
        out_stream.extend_from_slice(&l);
    }

    let switch_sample = 40 * BLOCK_FRAMES;
    let mut max_step = 0.0_f32;
    for i in (switch_sample - 16)..(switch_sample + 1024) {
        max_step = max_step.max((out_stream[i] - out_stream[i - 1]).abs());
    }
    assert!(
        max_step < 0.05,
        "A/B crossfade had click jump: max_step={max_step}"
    );

    let mut ag_dsp = SpectralDynamicsStudioDsp::new(sr).ok().unwrap();
    let mut ag_params = SpectralDynamicsDspParams::default();
    ag_params.slot_a.output_trim_db = -6.0;
    ag_params.auto_gain_match = true;
    ag_dsp.set_params(&ag_params).ok().unwrap();
    let len = 48_000_usize;
    let tone: Vec<f32> = (0..len)
        .map(|n| (0.4 * (TAU * 1000.0 * (n as f64) / sr).sin()) as f32)
        .collect();
    let (_, _, ag_snap) = ag_dsp
        .process_offline_stereo(&tone, &tone, None, None)
        .ok()
        .unwrap();
    assert!(
        ag_snap.auto_gain_comp_db > 3.0 && ag_snap.auto_gain_comp_db <= 12.0,
        "expected positive auto-gain comp, got {:.2} dB",
        ag_snap.auto_gain_comp_db
    );

    let mut nan_dsp = SpectralDynamicsStudioDsp::new(sr).ok().unwrap();
    nan_dsp.set_params(&full_load_params()).ok().unwrap();
    let mut bad_l = [0.0_f32; BLOCK_FRAMES];
    let mut bad_r = [0.0_f32; BLOCK_FRAMES];
    let mut bad_sc = [0.0_f32; BLOCK_FRAMES];
    bad_l[0] = f32::NAN;
    bad_l[1] = f32::INFINITY;
    bad_l[2] = f32::NEG_INFINITY;
    bad_l[3] = 1e-40_f32;
    bad_r[0] = f32::NEG_INFINITY;
    bad_r[1] = f32::NAN;
    bad_r[2] = 1e-42_f32;
    bad_sc[0] = f32::NAN;
    bad_sc[1] = f32::INFINITY;
    nan_dsp
        .process_block(&mut bad_l, &mut bad_r, Some(&bad_sc), Some(&bad_sc))
        .ok()
        .unwrap();
    for i in 0..BLOCK_FRAMES {
        assert!(bad_l[i].is_finite() && bad_r[i].is_finite());
    }
    assert_eq!(count_subnormals_f32(&bad_l), 0);
    assert_eq!(count_subnormals_f32(&bad_r), 0);

    for _ in 0..32 {
        let mut rec_l = [0.25_f32; BLOCK_FRAMES];
        let mut rec_r = [0.25_f32; BLOCK_FRAMES];
        nan_dsp
            .process_block(&mut rec_l, &mut rec_r, None, None)
            .ok()
            .unwrap();
        for i in 0..BLOCK_FRAMES {
            assert!(rec_l[i].is_finite() && rec_r[i].is_finite());
        }
        assert_eq!(count_subnormals_f32(&rec_l), 0);
        assert_eq!(count_subnormals_f32(&rec_r), 0);
    }
}

#[test]
fn param_validation_rejects_invalid_inputs() {
    assert!(matches!(
        SpectralDynamicsStudioDsp::new(0.0),
        Err(SpectralDynamicsDspError::InvalidSampleRate(_))
    ));
    assert!(matches!(
        SpectralDynamicsStudioDsp::new(f64::NAN),
        Err(SpectralDynamicsDspError::InvalidSampleRate(_))
    ));

    let mut dsp = SpectralDynamicsStudioDsp::new(48_000.0).ok().unwrap();
    let mut bad_params = SpectralDynamicsDspParams::default();
    bad_params.slot_a.transient.crossover_hz = [400.0, 400.0, 5000.0];
    assert!(matches!(
        dsp.set_params(&bad_params),
        Err(SpectralDynamicsDspError::NonMonotonicCrossovers(_))
    ));

    let mut bad_q = SpectralDynamicsDspParams::default();
    bad_q.slot_a.eq_nodes[0].q = f64::NAN;
    assert!(matches!(
        dsp.set_params(&bad_q),
        Err(SpectralDynamicsDspError::InvalidParam { field: "eq.q", .. })
    ));

    let mut l = [0.0_f32; 64];
    let mut r = [0.0_f32; 32];
    assert!(matches!(
        dsp.process_block(&mut l, &mut r, None, None),
        Err(SpectralDynamicsDspError::BufferLengthMismatch {
            left: 64,
            right: 32
        })
    ));
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/spectral_dynamics_dsp");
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
        "params.rs",
        "tpt_svf_dyn_eq.rs",
        "resonance_ola_dsp.rs",
        "lr4_transient_dsp.rs",
        "ab_autogain.rs",
        "telemetry.rs",
        "engine.rs",
        "tests.rs",
    ] {
        assert!(checked_files.contains(expected), "missing {expected}");
    }
}
