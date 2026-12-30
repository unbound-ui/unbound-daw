use std::collections::BTreeSet;
use std::f64::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use crate::RenderSeed;

use super::{
    ADSR_OUT_ENV, ADSR_OUT_EOC, ADSR_PARAM_ATTACK_SEC, ADSR_PARAM_CURVE, ADSR_PARAM_DECAY_SEC,
    ADSR_PARAM_RELEASE_SEC, ADSR_PARAM_RETRIGGER, ADSR_PARAM_SUSTAIN_LEVEL, AdsrCore, AdsrStage,
    LFO_OUT_INVERTED, LFO_OUT_MAIN, LFO_PARAM_BPM, LFO_PARAM_PHASE_OFFSET, LFO_PARAM_POLARITY,
    LFO_PARAM_RATE_HZ, LFO_PARAM_RATE_MODE, LFO_PARAM_SYNC_BEATS, LFO_PARAM_WAVEFORM, LfoCore,
    MIXER_OUT_INVERTED, MIXER_OUT_SUM, MIXER_PARAM_DC_OFFSET, MIXER_PARAM_GAIN_1,
    MIXER_PARAM_GAIN_2, MIXER_PARAM_GAIN_3, MIXER_PARAM_GAIN_4, MIXER_PARAM_SOFT_CLIP,
    MixerAttenuverterCore, ModularUnitState, SH_OUT_HELD, SH_OUT_NOISE, SH_PARAM_NOISE_GAIN,
    SH_PARAM_SLEW_MS, SH_PARAM_USE_INTERNAL_NOISE, ShCore, VCA_OUT_CH1, VCA_OUT_CH2, VCA_OUT_MIX,
    VCA_PARAM_CH1_CV_AMOUNT, VCA_PARAM_CH1_LEVEL, VCA_PARAM_CH2_CV_AMOUNT, VCA_PARAM_CH2_LEVEL,
    VCA_PARAM_CURVE, VCF_OUT_BP, VCF_OUT_HP, VCF_OUT_LP, VCF_OUT_MAIN, VCF_OUT_NOTCH,
    VCF_PARAM_CUTOFF_CV_DEPTH, VCF_PARAM_CUTOFF_HZ, VCF_PARAM_DRIVE, VCF_PARAM_MODE,
    VCF_PARAM_RESONANCE, VCO_OUT_MAIN, VCO_OUT_SAW, VCO_OUT_SINE, VCO_OUT_SQUARE, VCO_OUT_TRIANGLE,
    VCO_PARAM_BASE_FREQ_HZ, VCO_PARAM_DETUNE_SEMITONES, VCO_PARAM_EXP_FM_DEPTH_OCT,
    VCO_PARAM_LIN_FM_DEPTH_HZ, VCO_PARAM_PULSE_WIDTH, VCO_PARAM_PWM_DEPTH, VCO_PARAM_WAVEFORM,
    VcaCore, VcoCore, ZdfSvfCore,
};

const TEST_SR: f32 = 48_000.0;

fn all_seven_units() -> [ModularUnitState; 7] {
    let seed = RenderSeed::new(0xC0DE_CAFE_1234_5678);
    let mut units = [
        ModularUnitState::Vco(VcoCore::new(TEST_SR)),
        ModularUnitState::Vcf(ZdfSvfCore::new(TEST_SR)),
        ModularUnitState::Adsr(AdsrCore::new(TEST_SR)),
        ModularUnitState::Lfo(LfoCore::new(TEST_SR)),
        ModularUnitState::Vca(VcaCore::new(TEST_SR)),
        ModularUnitState::SampleAndHold(ShCore::new(TEST_SR, seed)),
        ModularUnitState::Mixer(MixerAttenuverterCore::new(TEST_SR)),
    ];
    for unit in &mut units {
        unit.reset(TEST_SR, seed);
    }
    units
}

fn default_params_for(unit: &ModularUnitState) -> [f32; 7] {
    match unit {
        ModularUnitState::Vco(_) => [2.0, 440.0, 0.0, 120.0, 0.25, 0.5, 0.2],
        ModularUnitState::Vcf(_) => [0.0, 1200.0, 0.4, 1.0, 1.0, 0.0, 0.0],
        ModularUnitState::Adsr(_) => [0.005, 0.01, 0.6, 0.015, 1.0, 0.0, 0.0],
        ModularUnitState::Lfo(_) => [0.0, 0.0, 5.0, 120.0, 1.0, 0.0, 0.0],
        ModularUnitState::Vca(_) => [1.0, 0.8, 0.75, 0.5, 1.0, 5.0, 0.0],
        ModularUnitState::SampleAndHold(_) => [1.0, 2.0, 1.0, 0.0, 0.0, 0.0, 0.0],
        ModularUnitState::Mixer(_) => [0.8, -0.5, 0.25, -0.75, 0.1, 0.0, 0.0],
    }
}

fn measure_dft_magnitude(signal: &[f32], freq_hz: f64, sample_rate: f64) -> f64 {
    let n = signal.len() as f64;
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    for (idx, &sample) in signal.iter().enumerate() {
        let angle = TAU * freq_hz * (idx as f64) / sample_rate;
        let s = f64::from(sample);
        re += s * angle.cos();
        im -= s * angle.sin();
    }
    2.0 * (re * re + im * im).sqrt() / n
}

fn measure_rms(signal: &[f32]) -> f64 {
    if signal.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = signal
        .iter()
        .map(|&x| {
            let v = f64::from(x);
            v * v
        })
        .sum();
    (sum_sq / (signal.len() as f64)).sqrt()
}

fn estimate_frequency_zero_crossings(signal: &[f32], sample_rate: f64) -> f64 {
    let mut crossings = Vec::new();
    for i in 1..signal.len() {
        let prev = f64::from(signal[i - 1]);
        let curr = f64::from(signal[i]);
        if prev < 0.0 && curr >= 0.0 {
            let frac = -prev / (curr - prev).max(1e-12);
            crossings.push((i - 1) as f64 + frac);
        }
    }
    assert!(crossings.len() >= 4);
    let periods = (crossings.len() - 1) as f64;
    let total_samples = crossings[crossings.len() - 1] - crossings[0];
    sample_rate * periods / total_samples
}

#[test]
fn rt_zero_alloc_all_seven_units_under_assert_no_alloc() {
    let mut units = all_seven_units();
    let in0 = [0.25_f32; 128];
    let in1 = [0.8_f32; 128];
    let in2 = [-0.3_f32; 128];
    let in3 = [0.4_f32; 128];
    let in4 = [0.0_f32; 128];
    let block_inputs: [&[f32]; 5] = [&in0, &in1, &in2, &in3, &in4];
    let mut out0 = [0.0_f32; 128];
    let mut out1 = [0.0_f32; 128];
    let mut out2 = [0.0_f32; 128];
    let mut sample_out = [0.0_f32; 5];
    let sample_in = [0.25_f32, 0.8, -0.3, 0.4, 0.0];

    for unit in &mut units {
        let params = default_params_for(unit);
        assert_no_alloc(|| {
            unit.process_sample(&sample_in, &params, &mut sample_out);
            let mut block_outputs: [&mut [f32]; 3] = [&mut out0, &mut out1, &mut out2];
            unit.process_block(128, &block_inputs, &params, &mut block_outputs);
        });
    }
}

#[test]
fn rt_chunked_vs_offline_determinism_all_seven_units() {
    let total_frames = 512;
    let chunks = [1_usize, 7, 13, 64, 128, 99, 200];
    assert_eq!(chunks.iter().sum::<usize>(), total_frames);

    let mut ch0 = vec![0.0_f32; total_frames];
    let mut ch1 = vec![0.0_f32; total_frames];
    let mut ch2 = vec![0.0_f32; total_frames];
    let mut ch3 = vec![0.0_f32; total_frames];
    for i in 0..total_frames {
        let t = (i as f64) / f64::from(TEST_SR);
        ch0[i] = (TAU * 220.0 * t).sin() as f32;
        ch1[i] = if (i % 64) < 32 { 1.0 } else { 0.0 };
        ch2[i] = (TAU * 55.0 * t).cos() as f32 * 0.5;
        ch3[i] = if (i % 97) == 5 { 1.0 } else { 0.0 };
    }

    let seed = RenderSeed::new(0x1357_2468_9ABC_DEF0);
    let mut offline_units = all_seven_units();
    let mut rt_units = all_seven_units();

    for idx in 0..offline_units.len() {
        offline_units[idx].reset(TEST_SR, seed);
        rt_units[idx].reset(TEST_SR, seed);
        let params = default_params_for(&offline_units[idx]);

        let mut off_o0 = vec![0.0_f32; total_frames];
        let mut off_o1 = vec![0.0_f32; total_frames];
        let off_in: [&[f32]; 4] = [&ch0, &ch1, &ch2, &ch3];
        let mut off_out: [&mut [f32]; 2] = [&mut off_o0, &mut off_o1];
        offline_units[idx].process_block(total_frames, &off_in, &params, &mut off_out);

        let mut rt_o0 = vec![0.0_f32; total_frames];
        let mut rt_o1 = vec![0.0_f32; total_frames];
        let mut cursor = 0;
        for &chunk in &chunks {
            let end = cursor + chunk;
            let rt_in: [&[f32]; 4] = [
                &ch0[cursor..end],
                &ch1[cursor..end],
                &ch2[cursor..end],
                &ch3[cursor..end],
            ];
            let mut rt_out: [&mut [f32]; 2] = [&mut rt_o0[cursor..end], &mut rt_o1[cursor..end]];
            rt_units[idx].process_block(chunk, &rt_in, &params, &mut rt_out);
            cursor = end;
        }

        let mut max_diff = 0.0_f32;
        for i in 0..total_frames {
            max_diff = max_diff.max((off_o0[i] - rt_o0[i]).abs());
            max_diff = max_diff.max((off_o1[i] - rt_o1[i]).abs());
        }
        assert!(
            max_diff <= 1e-6,
            "unit index {idx} exceeded determinism tolerance: max_diff={max_diff}"
        );
    }
}

#[test]
fn numerical_firewall_nan_inf_denormal_and_extreme_modulation() {
    let subnormal = f32::MIN_POSITIVE * 0.25;
    assert!(subnormal.is_subnormal());

    let hostile_inputs = [
        [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, subnormal, 1e30],
        [1e30, -1e30, f32::NAN, f32::INFINITY, subnormal],
        [subnormal, subnormal, subnormal, subnormal, subnormal],
        [50.0, 50.0, 50.0, 50.0, 50.0],
    ];
    let hostile_params = [
        [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            1e30,
            -1e30,
            subnormal,
            f32::NAN,
        ],
        [2.0, 19_000.0, 48.0, 20_000.0, 8.0, 0.99, 0.5],
        [0.0, 18_000.0, 1.0, 8.0, 4.0, 0.0, 0.0],
    ];

    let mut units = all_seven_units();
    let mut outputs = [0.0_f32; 5];

    for unit in &mut units {
        for params in &hostile_params {
            for inputs in &hostile_inputs {
                for _ in 0..64 {
                    unit.process_sample(inputs, params, &mut outputs);
                    for &val in &outputs {
                        assert!(val.is_finite(), "non-finite output detected: {val}");
                        assert!(!val.is_subnormal(), "subnormal output leaked: {val:e}");
                        assert!(val.abs() <= 10.5, "unbounded output magnitude: {val}");
                    }
                }
            }
        }
    }
}

#[test]
fn vco_polyblep_aliasing_suppression() {
    let sr = 48_000.0_f64;
    let freq = 3_500.0_f64;
    let n = 4096;

    let mut vco = VcoCore::new(sr as f32);
    let mut params = [0.0_f32; 7];
    params[VCO_PARAM_WAVEFORM] = 2.0;
    params[VCO_PARAM_BASE_FREQ_HZ] = freq as f32;

    let mut polyblep_saw = vec![0.0_f32; n];
    let mut naive_saw = vec![0.0_f32; n];
    let mut phase = 0.0_f64;
    let dt = freq / sr;
    let mut out = [0.0_f32; 5];

    for i in 0..n {
        vco.process_sample(&[], &params, &mut out);
        polyblep_saw[i] = out[VCO_OUT_MAIN];
        naive_saw[i] = (2.0 * phase - 1.0) as f32;
        phase = (phase + dt).rem_euclid(1.0);
    }

    let aliased_freqs = [
        sr - 7.0 * freq,
        sr - 8.0 * freq,
        sr - 9.0 * freq,
        sr - 10.0 * freq,
        sr - 11.0 * freq,
    ];
    let mut naive_alias_energy = 0.0_f64;
    let mut blep_alias_energy = 0.0_f64;
    for &af in &aliased_freqs {
        let m_naive = measure_dft_magnitude(&naive_saw, af, sr);
        let m_blep = measure_dft_magnitude(&polyblep_saw, af, sr);
        naive_alias_energy += m_naive * m_naive;
        blep_alias_energy += m_blep * m_blep;
    }

    assert!(
        blep_alias_energy < naive_alias_energy * 0.1,
        "PolyBLEP did not sufficiently suppress aliasing: blep={blep_alias_energy}, naive={naive_alias_energy}"
    );
}

#[test]
fn vco_one_volt_per_octave_accuracy_and_fm_pwm() {
    let sr = 48_000.0_f64;
    let base_hz = 220.0_f64;
    let octaves = [-1.0_f32, 0.0, 1.0, 2.0];
    let mut params = [0.0_f32; 7];
    params[VCO_PARAM_WAVEFORM] = 0.0;
    params[VCO_PARAM_BASE_FREQ_HZ] = base_hz as f32;
    params[VCO_PARAM_DETUNE_SEMITONES] = 0.0;
    params[VCO_PARAM_LIN_FM_DEPTH_HZ] = 0.0;
    params[VCO_PARAM_EXP_FM_DEPTH_OCT] = 0.0;
    params[VCO_PARAM_PULSE_WIDTH] = 0.5;
    params[VCO_PARAM_PWM_DEPTH] = 0.0;

    for &voct in &octaves {
        let mut vco = VcoCore::new(sr as f32);
        let mut buf = vec![0.0_f32; 4096];
        let mut out = [0.0_f32; 5];
        for sample in &mut buf {
            vco.process_sample(&[voct], &params, &mut out);
            *sample = out[VCO_OUT_SINE];
        }
        let measured = estimate_frequency_zero_crossings(&buf, sr);
        let expected = base_hz * 2.0_f64.powf(f64::from(voct));
        let rel_err = (measured - expected).abs() / expected;
        assert!(
            rel_err < 1e-3,
            "1V/Oct tracking error at {voct}V: expected={expected}, measured={measured}"
        );
    }

    let mut vco_pwm = VcoCore::new(sr as f32);
    params[VCO_PARAM_WAVEFORM] = 3.0;
    params[VCO_PARAM_PULSE_WIDTH] = 0.5;
    params[VCO_PARAM_PWM_DEPTH] = 0.3;
    let mut positive_count = 0_usize;
    let total = 4800;
    let mut out = [0.0_f32; 5];
    for _ in 0..total {
        vco_pwm.process_sample(&[0.0, 0.0, 0.0, 1.0], &params, &mut out);
        if out[VCO_OUT_SQUARE] > 0.0 {
            positive_count += 1;
        }
    }
    let duty = (positive_count as f64) / (total as f64);
    assert!(
        (duty - 0.8).abs() < 0.03,
        "expected ~0.8 duty cycle, got {duty}"
    );

    let mut vco_fm = VcoCore::new(sr as f32);
    params[VCO_PARAM_WAVEFORM] = 1.0;
    params[VCO_PARAM_LIN_FM_DEPTH_HZ] = 220.0;
    params[VCO_PARAM_EXP_FM_DEPTH_OCT] = 1.0;
    let mut out_tri = [0.0_f32; 5];
    vco_fm.process_sample(&[0.0, 0.5, 0.5], &params, &mut out_tri);
    assert!(out_tri[VCO_OUT_TRIANGLE].is_finite());
    assert!(out_tri[VCO_OUT_SAW].is_finite());
}

#[test]
fn zdf_svf_four_modes_frequency_response_and_high_q_stability() {
    let sr = 48_000.0_f64;
    let cutoff = 1_000.0_f32;
    let freqs = [150.0_f64, 1_000.0_f64, 8_000.0_f64];
    let n = 4096;
    let settle = 1024;

    let mut lp_rms = [0.0_f64; 3];
    let mut bp_rms = [0.0_f64; 3];
    let mut hp_rms = [0.0_f64; 3];
    let mut notch_rms = [0.0_f64; 3];

    let mut params = [0.0_f32; 5];
    params[VCF_PARAM_MODE] = 0.0;
    params[VCF_PARAM_CUTOFF_HZ] = cutoff;
    params[VCF_PARAM_RESONANCE] = 0.3;
    params[VCF_PARAM_CUTOFF_CV_DEPTH] = 1.0;
    params[VCF_PARAM_DRIVE] = 1.0;

    for (f_idx, &freq) in freqs.iter().enumerate() {
        let mut vcf = ZdfSvfCore::new(sr as f32);
        let mut lp_buf = Vec::with_capacity(n - settle);
        let mut bp_buf = Vec::with_capacity(n - settle);
        let mut hp_buf = Vec::with_capacity(n - settle);
        let mut notch_buf = Vec::with_capacity(n - settle);
        let mut out = [0.0_f32; 5];
        for i in 0..n {
            let x = (TAU * freq * (i as f64) / sr).sin() as f32 * 0.5;
            vcf.process_sample(&[x], &params, &mut out);
            if i >= settle {
                lp_buf.push(out[VCF_OUT_LP]);
                bp_buf.push(out[VCF_OUT_BP]);
                hp_buf.push(out[VCF_OUT_HP]);
                notch_buf.push(out[VCF_OUT_NOTCH]);
            }
        }
        lp_rms[f_idx] = measure_rms(&lp_buf);
        bp_rms[f_idx] = measure_rms(&bp_buf);
        hp_rms[f_idx] = measure_rms(&hp_buf);
        notch_rms[f_idx] = measure_rms(&notch_buf);
    }

    assert!(lp_rms[0] > lp_rms[2] * 10.0, "LP failed: {lp_rms:?}");
    assert!(hp_rms[2] > hp_rms[0] * 10.0, "HP failed: {hp_rms:?}");
    assert!(
        bp_rms[1] > bp_rms[0] * 3.0 && bp_rms[1] > bp_rms[2] * 3.0,
        "BP failed: {bp_rms:?}"
    );
    assert!(
        notch_rms[0] > notch_rms[1] * 5.0 && notch_rms[2] > notch_rms[1] * 5.0,
        "Notch failed: {notch_rms:?}"
    );

    let mut self_osc = ZdfSvfCore::new(sr as f32);
    params[VCF_PARAM_RESONANCE] = 1.0;
    params[VCF_PARAM_DRIVE] = 2.0;
    let mut out = [0.0_f32; 5];
    let mut max_abs = 0.0_f32;
    for i in 0..8192 {
        let impulse = if i == 0 { 1.0 } else { 0.0 };
        self_osc.process_sample(&[impulse, 0.0, 0.0], &params, &mut out);
        assert!(out[VCF_OUT_MAIN].is_finite());
        assert!(!out[VCF_OUT_MAIN].is_subnormal());
        max_abs = max_abs.max(out[VCF_OUT_MAIN].abs());
    }
    assert!(
        max_abs > 0.01 && max_abs <= 4.01,
        "self-oscillation out of safe bounds: {max_abs}"
    );
}

#[test]
fn adsr_curves_retrigger_and_eoc() {
    for &curve in &[0.0_f32, 1.0_f32] {
        let mut adsr = AdsrCore::new(TEST_SR);
        let mut params = [0.0_f32; 6];
        params[ADSR_PARAM_ATTACK_SEC] = 0.005;
        params[ADSR_PARAM_DECAY_SEC] = 0.01;
        params[ADSR_PARAM_SUSTAIN_LEVEL] = 0.5;
        params[ADSR_PARAM_RELEASE_SEC] = 0.01;
        params[ADSR_PARAM_CURVE] = curve;
        params[ADSR_PARAM_RETRIGGER] = 1.0;

        let mut out = [0.0_f32; 2];
        let mut reached_peak = false;
        let mut reached_sustain = false;
        for _ in 0..1500 {
            adsr.process_sample(&[1.0, 0.0], &params, &mut out);
            if out[ADSR_OUT_ENV] >= 0.99 {
                reached_peak = true;
            }
            if adsr.stage() == AdsrStage::Sustain {
                reached_sustain = true;
            }
            assert_eq!(out[ADSR_OUT_EOC], 0.0);
        }
        assert!(reached_peak);
        assert!(reached_sustain);
        assert!((out[ADSR_OUT_ENV] - 0.5).abs() < 0.02);

        adsr.process_sample(&[1.0, 1.0], &params, &mut out);
        assert_eq!(adsr.stage(), AdsrStage::Attack);
        assert!(out[ADSR_OUT_ENV] < 0.2);

        for _ in 0..1000 {
            adsr.process_sample(&[1.0, 0.0], &params, &mut out);
        }

        let mut eoc_count = 0_usize;
        for _ in 0..1500 {
            adsr.process_sample(&[0.0, 0.0], &params, &mut out);
            if out[ADSR_OUT_EOC] >= 0.5 {
                eoc_count += 1;
            }
        }
        assert_eq!(
            eoc_count, 1,
            "expected exactly 1 EOC pulse for curve={curve}"
        );
        assert_eq!(adsr.stage(), AdsrStage::Idle);
        assert_eq!(out[ADSR_OUT_ENV], 0.0);
    }
}

#[test]
fn lfo_polarity_sync_and_phase_reset() {
    let mut lfo = LfoCore::new(TEST_SR);
    let mut params = [0.0_f32; 7];
    params[LFO_PARAM_WAVEFORM] = 0.0;
    params[LFO_PARAM_RATE_MODE] = 1.0;
    params[LFO_PARAM_RATE_HZ] = 1.0;
    params[LFO_PARAM_BPM] = 120.0;
    params[LFO_PARAM_SYNC_BEATS] = 1.0;
    params[LFO_PARAM_POLARITY] = 1.0;
    params[LFO_PARAM_PHASE_OFFSET] = 0.25;

    let mut out = [0.0_f32; 2];
    let mut min_val = f32::MAX;
    let mut max_val = f32::MIN;
    for _ in 0..48_000 {
        lfo.process_sample(&[0.0, 0.0], &params, &mut out);
        min_val = min_val.min(out[LFO_OUT_MAIN]);
        max_val = max_val.max(out[LFO_OUT_MAIN]);
        assert!((out[LFO_OUT_MAIN] + out[LFO_OUT_INVERTED] - 1.0).abs() < 1e-5);
    }
    assert!(min_val >= -1e-6 && max_val <= 1.0 + 1e-6);
    assert!(max_val > 0.99 && min_val < 0.01);

    lfo.process_sample(&[0.0, 1.0], &params, &mut out);
    assert!((out[LFO_OUT_MAIN] - 1.0).abs() < 1e-3);
}

#[test]
fn vca_dual_channel_curves_and_zipper_smoothing() {
    let mut vca = VcaCore::new(TEST_SR);
    let mut params = [0.0_f32; 6];
    params[VCA_PARAM_CH1_LEVEL] = 1.0;
    params[VCA_PARAM_CH1_CV_AMOUNT] = 1.0;
    params[VCA_PARAM_CH2_LEVEL] = 1.0;
    params[VCA_PARAM_CH2_CV_AMOUNT] = 1.0;
    params[VCA_PARAM_CURVE] = 0.0;

    let mut out = [0.0_f32; 3];
    let mut prev = 0.0_f32;
    let mut max_step = 0.0_f32;
    for _ in 0..2400 {
        vca.process_sample(&[1.0, 1.0, 0.5, 0.5], &params, &mut out);
        max_step = max_step.max((out[VCA_OUT_CH1] - prev).abs());
        prev = out[VCA_OUT_CH1];
    }
    assert!(
        max_step < 0.02,
        "ParamSmoother failed to suppress zipper step: {max_step}"
    );
    assert!((out[VCA_OUT_CH1] - 1.0).abs() < 0.02);
    assert!((out[VCA_OUT_CH2] - 0.25).abs() < 0.02);
    assert!((out[VCA_OUT_MIX] - (out[VCA_OUT_CH1] + out[VCA_OUT_CH2])).abs() < 0.05);

    let mut vca_exp = VcaCore::new(TEST_SR);
    params[VCA_PARAM_CURVE] = 1.0;
    let mut exp_out = [0.0_f32; 3];
    for _ in 0..2400 {
        vca_exp.process_sample(&[1.0, 0.5, 1.0, 1.0], &params, &mut exp_out);
    }
    assert!(exp_out[VCA_OUT_CH1] < 0.45 && exp_out[VCA_OUT_CH1] > 0.05);
}

#[test]
fn sh_rising_edge_external_and_seed_determinism() {
    let seed_a = RenderSeed::new(42);
    let seed_b = RenderSeed::new(99);
    let mut sh1 = ShCore::new(TEST_SR, seed_a);
    let mut sh2 = ShCore::new(TEST_SR, seed_a);
    let mut sh3 = ShCore::new(TEST_SR, seed_b);

    let mut params = [0.0_f32; 3];
    params[SH_PARAM_USE_INTERNAL_NOISE] = 1.0;
    params[SH_PARAM_SLEW_MS] = 0.0;
    params[SH_PARAM_NOISE_GAIN] = 1.0;

    let mut out1 = [0.0_f32; 2];
    let mut out2 = [0.0_f32; 2];
    let mut out3 = [0.0_f32; 2];
    let mut differed = false;

    for i in 0..256 {
        let trig = if i % 32 == 4 { 1.0 } else { 0.0 };
        sh1.process_sample(&[0.0, trig], &params, &mut out1);
        sh2.process_sample(&[0.0, trig], &params, &mut out2);
        sh3.process_sample(&[0.0, trig], &params, &mut out3);
        assert_eq!(out1[SH_OUT_HELD].to_bits(), out2[SH_OUT_HELD].to_bits());
        assert_eq!(out1[SH_OUT_NOISE].to_bits(), out2[SH_OUT_NOISE].to_bits());
        if (out1[SH_OUT_HELD] - out3[SH_OUT_HELD]).abs() > 1e-4 {
            differed = true;
        }
    }
    assert!(differed);

    let mut sh_ext = ShCore::new(TEST_SR, seed_a);
    params[SH_PARAM_USE_INTERNAL_NOISE] = 0.0;
    sh_ext.process_sample(&[0.75, 0.0], &params, &mut out1);
    assert_eq!(out1[SH_OUT_HELD], 0.0);
    sh_ext.process_sample(&[0.75, 1.0], &params, &mut out1);
    assert!((out1[SH_OUT_HELD] - 0.75).abs() < 1e-3);
    sh_ext.process_sample(&[-0.5, 1.0], &params, &mut out1);
    assert!((out1[SH_OUT_HELD] - 0.75).abs() < 1e-3);
}

#[test]
fn mixer_attenuverter_sum_polarity_and_dc_offset() {
    let mut mixer = MixerAttenuverterCore::new(TEST_SR);
    let mut params = [0.0_f32; 6];
    params[MIXER_PARAM_GAIN_1] = 1.0;
    params[MIXER_PARAM_GAIN_2] = -0.5;
    params[MIXER_PARAM_GAIN_3] = 0.25;
    params[MIXER_PARAM_GAIN_4] = -1.0;
    params[MIXER_PARAM_DC_OFFSET] = 0.5;
    params[MIXER_PARAM_SOFT_CLIP] = 0.0;

    let mut out = [0.0_f32; 2];
    mixer.process_sample(&[1.0, 2.0, 4.0, 0.5], &params, &mut out);
    let expected = 1.0_f32 + 2.0 * -0.5 + 4.0 * 0.25 - 0.5 + 0.5;
    assert!((out[MIXER_OUT_SUM] - expected).abs() < 1e-6);
    assert!((out[MIXER_OUT_INVERTED] + expected).abs() < 1e-6);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/modular_cv_modules_dsp");
    let entries = fs::read_dir(&dir).ok().unwrap();
    let mut checked_files = BTreeSet::new();

    let global_forbidden = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("un", "safe"),
        concat!("ex", "tern "),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
    ];
    let prod_forbidden = [
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pa", "nic!("),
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
        for forbidden in global_forbidden {
            assert!(
                !content.contains(forbidden),
                "forbidden token '{forbidden}' found in {name}"
            );
        }
        if name != "tests.rs" {
            for forbidden in prod_forbidden {
                assert!(
                    !content.contains(forbidden),
                    "forbidden prod token '{forbidden}' found in {name}"
                );
            }
        }
        checked_files.insert(name);
    }

    assert_eq!(checked_files.len(), 9);
    assert!(checked_files.contains("mod.rs"));
    assert!(checked_files.contains("vco.rs"));
    assert!(checked_files.contains("vcf.rs"));
    assert!(checked_files.contains("adsr.rs"));
    assert!(checked_files.contains("lfo.rs"));
    assert!(checked_files.contains("vca.rs"));
    assert!(checked_files.contains("sh.rs"));
    assert!(checked_files.contains("mixer.rs"));
    assert!(checked_files.contains("tests.rs"));
}
