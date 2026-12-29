use std::f64::consts::TAU;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::fx_mastering_dynamics::{
    AnalogSaturator, AnalogSaturatorConfig, LoFiBitcrusher, LoFiBitcrusherConfig,
    MasteringDynamicsError, MidSideEq, MidSideEqConfig, MsEqBandConfig, MsEqBandKind,
    MultibandBandConfig, MultibandCompressor, MultibandCompressorConfig, OversamplingFactor,
    SaturationMode, TransientShaper, TransientShaperConfig,
};
use unbound_daw_dsp::{
    BLOCK_FRAMES, RenderSeed, analyze_stereo_slices_detailed, compute_acoustic_delta,
};

const SR_HZ: f64 = 48_000.0;

fn sr() -> SampleRate {
    SampleRate::new(48_000).expect("valid sample rate")
}

fn gen_sine(freq_hz: f64, amp: f32, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|i| {
            let phase = TAU * freq_hz * (i as f64) / SR_HZ;
            (phase.sin() as f32) * amp
        })
        .collect()
}

fn gen_three_tone(frames: usize, a_low: f32, a_mid: f32, a_high: f32) -> Vec<f32> {
    (0..frames)
        .map(|i| {
            let t = (i as f64) / SR_HZ;
            let s_low = (TAU * 90.0 * t).sin() as f32 * a_low;
            let s_mid = (TAU * 1000.0 * t).sin() as f32 * a_mid;
            let s_high = (TAU * 6500.0 * t).sin() as f32 * a_high;
            s_low + s_mid + s_high
        })
        .collect()
}

fn gen_percussive_train(frames: usize, amp: f32) -> Vec<f32> {
    let period = (SR_HZ * 0.25) as usize;
    (0..frames)
        .map(|i| {
            let pos = i % period;
            let t = (pos as f64) / SR_HZ;
            let attack = (t / 0.002).min(1.0);
            let decay = (-t / 0.055).exp();
            let env = attack * decay;
            let tone = (TAU * 220.0 * t).sin() * 0.6 + (TAU * 1350.0 * t).sin() * 0.4;
            (tone * env) as f32 * amp
        })
        .collect()
}

fn goertzel_mag(signal: &[f32], target_freq_hz: f64) -> f64 {
    let n = signal.len() as f64;
    let w = TAU * target_freq_hz / SR_HZ;
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    for (i, &s) in signal.iter().enumerate() {
        let angle = w * (i as f64);
        let x = f64::from(s);
        re += x * angle.cos();
        im -= x * angle.sin();
    }
    (2.0 / n) * re.hypot(im)
}

fn max_abs_diff(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b.iter())
        .map(|(&x, &y)| (x - y).abs())
        .fold(0.0_f32, f32::max)
}

#[test]
fn m7_multiband_crossover_flat_bypass_and_isolation() {
    let frames = 48_000;
    let in_l = gen_three_tone(frames, 0.25, 0.25, 0.25);
    let in_r = in_l.clone();

    let mut bypass_cfg = MultibandCompressorConfig::default();
    for b in &mut bypass_cfg.bands {
        b.bypass = true;
    }
    let mut bypass_mb = MultibandCompressor::new(bypass_cfg, SR_HZ).expect("valid config");
    let mut out_l = vec![0.0_f32; frames];
    let mut out_r = vec![0.0_f32; frames];
    bypass_mb
        .process_offline(&in_l, &in_r, &mut out_l, &mut out_r)
        .expect("process offline");

    let base_report = analyze_stereo_slices_detailed(&in_l, &in_r, sr());
    let bypass_report = analyze_stereo_slices_detailed(&out_l, &out_r, sr());
    let bypass_delta = compute_acoustic_delta(&base_report, &bypass_report);

    assert_eq!(bypass_report.core.nan_inf_count, 0);
    assert!(bypass_delta.delta_rms_dbfs.abs() < 0.25);
    assert!(bypass_delta.delta_band_energies.low_dbfs.abs() < 0.35);
    assert!(bypass_delta.delta_band_energies.mid_dbfs.abs() < 0.35);
    assert!(bypass_delta.delta_band_energies.high_dbfs.abs() < 0.35);

    let mut low_only_cfg = MultibandCompressorConfig::default();
    low_only_cfg.bands[0] = MultibandBandConfig {
        threshold_db: -30.0,
        ratio: 8.0,
        attack_ms: 2.0,
        release_ms: 60.0,
        knee_db: 2.0,
        bypass: false,
        ..MultibandBandConfig::default()
    };
    low_only_cfg.bands[1].bypass = true;
    low_only_cfg.bands[2].bypass = true;

    let mut low_mb = MultibandCompressor::new(low_only_cfg, SR_HZ).expect("valid config");
    let mut low_out_l = vec![0.0_f32; frames];
    let mut low_out_r = vec![0.0_f32; frames];
    low_mb
        .process_offline(&in_l, &in_r, &mut low_out_l, &mut low_out_r)
        .expect("process offline");

    let peak_gr = low_mb.peak_band_gain_reduction_db();
    assert!(peak_gr[0] > 6.0);
    assert_eq!(peak_gr[1], 0.0);
    assert_eq!(peak_gr[2], 0.0);

    let low_report = analyze_stereo_slices_detailed(&low_out_l, &low_out_r, sr());
    let low_delta = compute_acoustic_delta(&base_report, &low_report);
    assert!(low_delta.delta_band_energies.low_dbfs < -4.0);
    assert!(low_delta.delta_band_energies.mid_dbfs.abs() < 0.6);
    assert!(low_delta.delta_band_energies.high_dbfs.abs() < 0.6);
}

#[test]
fn m7_multiband_ott_bidirectional_compression() {
    let frames = 48_000;
    let in_l = gen_three_tone(frames, 0.55, 0.12, 0.004);
    let in_r = in_l.clone();

    let ott_cfg = MultibandCompressorConfig::ott_preset();
    let mut ott = MultibandCompressor::new(ott_cfg, SR_HZ).expect("valid ott preset");
    let mut out_l = vec![0.0_f32; frames];
    let mut out_r = vec![0.0_f32; frames];
    ott.process_offline(&in_l, &in_r, &mut out_l, &mut out_r)
        .expect("process ott");

    let gr = ott.band_gain_reduction_db();
    assert!(gr[0] < -2.0);
    assert!(gr[2] > 2.0);

    let base_report = analyze_stereo_slices_detailed(&in_l, &in_r, sr());
    let ott_report = analyze_stereo_slices_detailed(&out_l, &out_r, sr());
    let delta = compute_acoustic_delta(&base_report, &ott_report);

    assert_eq!(ott_report.core.nan_inf_count, 0);
    assert!(delta.delta_band_energies.low_dbfs < -2.0);
    assert!(delta.delta_band_energies.high_dbfs > 2.0);

    let mut zero_depth_cfg = MultibandCompressorConfig::ott_preset();
    zero_depth_cfg.ott_depth = 0.0;
    let mut ott_zero = MultibandCompressor::new(zero_depth_cfg, SR_HZ).expect("valid ott");
    let mut z_l = vec![0.0_f32; frames];
    let mut z_r = vec![0.0_f32; frames];
    ott_zero
        .process_offline(&in_l, &in_r, &mut z_l, &mut z_r)
        .expect("process zero depth");
    let z_report = analyze_stereo_slices_detailed(&z_l, &z_r, sr());
    let z_delta = compute_acoustic_delta(&base_report, &z_report);
    assert!(z_delta.delta_rms_dbfs.abs() < 0.25);
}

#[test]
fn m7_transient_shaper_attack_sustain_and_anti_clip() {
    let frames = 48_000;
    let in_l = gen_percussive_train(frames, 0.20);
    let in_r = in_l.clone();
    let base_report = analyze_stereo_slices_detailed(&in_l, &in_r, sr());
    let base_crest = base_report
        .acoustic_features
        .as_ref()
        .expect("extended features")
        .envelope_profile
        .crest_factor_db;

    let mut boost_atk = TransientShaper::new(
        TransientShaperConfig {
            attack_amount: 0.85,
            sustain_amount: 0.0,
            ..TransientShaperConfig::default()
        },
        SR_HZ,
    )
    .expect("valid transient shaper");
    let mut atk_up_l = vec![0.0_f32; frames];
    let mut atk_up_r = vec![0.0_f32; frames];
    boost_atk
        .process_offline(&in_l, &in_r, &mut atk_up_l, &mut atk_up_r)
        .expect("process");
    let atk_up_report = analyze_stereo_slices_detailed(&atk_up_l, &atk_up_r, sr());
    let atk_up_crest = atk_up_report
        .acoustic_features
        .as_ref()
        .expect("extended features")
        .envelope_profile
        .crest_factor_db;

    let mut cut_atk = TransientShaper::new(
        TransientShaperConfig {
            attack_amount: -0.85,
            sustain_amount: 0.0,
            ..TransientShaperConfig::default()
        },
        SR_HZ,
    )
    .expect("valid transient shaper");
    let mut atk_dn_l = vec![0.0_f32; frames];
    let mut atk_dn_r = vec![0.0_f32; frames];
    cut_atk
        .process_offline(&in_l, &in_r, &mut atk_dn_l, &mut atk_dn_r)
        .expect("process");
    let atk_dn_report = analyze_stereo_slices_detailed(&atk_dn_l, &atk_dn_r, sr());
    let atk_dn_crest = atk_dn_report
        .acoustic_features
        .as_ref()
        .expect("extended features")
        .envelope_profile
        .crest_factor_db;

    assert!(atk_up_report.core.peak_abs > base_report.core.peak_abs * 1.15);
    assert!(atk_dn_report.core.peak_abs < base_report.core.peak_abs * 0.90);
    assert!(atk_up_crest > base_crest);
    assert!(atk_dn_crest < atk_up_crest);

    let mut boost_sus = TransientShaper::new(
        TransientShaperConfig {
            attack_amount: 0.0,
            sustain_amount: 0.85,
            ..TransientShaperConfig::default()
        },
        SR_HZ,
    )
    .expect("valid");
    let mut cut_sus = TransientShaper::new(
        TransientShaperConfig {
            attack_amount: 0.0,
            sustain_amount: -0.85,
            ..TransientShaperConfig::default()
        },
        SR_HZ,
    )
    .expect("valid");
    let mut sus_up_l = vec![0.0_f32; frames];
    let mut sus_up_r = vec![0.0_f32; frames];
    let mut sus_dn_l = vec![0.0_f32; frames];
    let mut sus_dn_r = vec![0.0_f32; frames];
    boost_sus
        .process_offline(&in_l, &in_r, &mut sus_up_l, &mut sus_up_r)
        .expect("process");
    cut_sus
        .process_offline(&in_l, &in_r, &mut sus_dn_l, &mut sus_dn_r)
        .expect("process");
    let sus_up_report = analyze_stereo_slices_detailed(&sus_up_l, &sus_up_r, sr());
    let sus_dn_report = analyze_stereo_slices_detailed(&sus_dn_l, &sus_dn_r, sr());
    assert!(sus_up_report.core.rms_dbfs > sus_dn_report.core.rms_dbfs + 1.0);

    let hot_l = gen_percussive_train(frames, 0.92);
    let hot_r = hot_l.clone();
    let mut hot_shaper = TransientShaper::new(
        TransientShaperConfig {
            attack_amount: 1.0,
            sustain_amount: 0.5,
            output_clip_protect: true,
            ..TransientShaperConfig::default()
        },
        SR_HZ,
    )
    .expect("valid");
    let mut hot_out_l = vec![0.0_f32; frames];
    let mut hot_out_r = vec![0.0_f32; frames];
    hot_shaper
        .process_offline(&hot_l, &hot_r, &mut hot_out_l, &mut hot_out_r)
        .expect("process");
    let hot_report = analyze_stereo_slices_detailed(&hot_out_l, &hot_out_r, sr());
    assert_eq!(hot_report.core.nan_inf_count, 0);
    assert_eq!(hot_report.core.clip_sample_count, 0);
    assert!(hot_report.core.peak_abs <= 1.0);
}

#[test]
fn m7_mid_side_eq_exact_matrix_and_mono_bass_maker() {
    let frames = 48_000;
    let in_l = gen_sine(440.0, 0.4, frames);
    let in_r = gen_sine(660.0, 0.3, frames);

    let mut unity_eq = MidSideEq::new(MidSideEqConfig::default(), SR_HZ).expect("valid");
    let mut out_l = vec![0.0_f32; frames];
    let mut out_r = vec![0.0_f32; frames];
    unity_eq
        .process_offline(&in_l, &in_r, &mut out_l, &mut out_r)
        .expect("process");
    assert!(max_abs_diff(&in_l, &out_l) <= 1e-6);
    assert!(max_abs_diff(&in_r, &out_r) <= 1e-6);

    let bass = gen_sine(75.0, 0.5, frames);
    let wide_bass_l = bass.clone();
    let wide_bass_r: Vec<f32> = bass.iter().map(|&x| -x).collect();

    let mono_maker_cfg = MidSideEqConfig {
        side_hpf_enabled: true,
        side_hpf_hz: 180.0,
        ..MidSideEqConfig::default()
    };
    let mut mono_maker = MidSideEq::new(mono_maker_cfg, SR_HZ).expect("valid");
    let mut mm_l = vec![0.0_f32; frames];
    let mut mm_r = vec![0.0_f32; frames];
    mono_maker
        .process_offline(&wide_bass_l, &wide_bass_r, &mut mm_l, &mut mm_r)
        .expect("process");

    let base_wide = analyze_stereo_slices_detailed(&wide_bass_l, &wide_bass_r, sr());
    let out_wide = analyze_stereo_slices_detailed(&mm_l, &mm_r, sr());
    let wide_delta = compute_acoustic_delta(&base_wide, &out_wide);
    assert!(wide_delta.delta_rms_dbfs < -12.0);
    let base_ch = analyze_stereo_slices_detailed(&wide_bass_l, &wide_bass_l, sr());
    let out_ch = analyze_stereo_slices_detailed(&mm_l, &mm_l, sr());
    let ch_delta = compute_acoustic_delta(&base_ch, &out_ch);
    assert!(ch_delta.delta_band_energies.low_dbfs < -12.0);

    mono_maker.reset();
    let mut mono_out_l = vec![0.0_f32; frames];
    let mut mono_out_r = vec![0.0_f32; frames];
    mono_maker
        .process_offline(&bass, &bass, &mut mono_out_l, &mut mono_out_r)
        .expect("process");
    let base_mono = analyze_stereo_slices_detailed(&bass, &bass, sr());
    let out_mono = analyze_stereo_slices_detailed(&mono_out_l, &mono_out_r, sr());
    let mono_delta = compute_acoustic_delta(&base_mono, &out_mono);
    assert!(mono_delta.delta_rms_dbfs.abs() < 0.1);

    let mut ms_cfg = MidSideEqConfig::default();
    ms_cfg.mid_bands[0] = MsEqBandConfig {
        kind: MsEqBandKind::Bell,
        freq_hz: 1000.0,
        q: 1.5,
        gain_db: 6.0,
        enabled: true,
    };
    ms_cfg.side_bands[0] = MsEqBandConfig {
        kind: MsEqBandKind::HighShelf,
        freq_hz: 4000.0,
        q: 0.707,
        gain_db: 6.0,
        enabled: true,
    };
    let mut ms_eq = MidSideEq::new(ms_cfg, SR_HZ).expect("valid");
    let mid_sig = gen_sine(1000.0, 0.2, frames);
    let side_sig = gen_sine(6000.0, 0.2, frames);
    let mix_l: Vec<f32> = mid_sig
        .iter()
        .zip(side_sig.iter())
        .map(|(&m, &s)| m + s)
        .collect();
    let mix_r: Vec<f32> = mid_sig
        .iter()
        .zip(side_sig.iter())
        .map(|(&m, &s)| m - s)
        .collect();
    let mut eq_l = vec![0.0_f32; frames];
    let mut eq_r = vec![0.0_f32; frames];
    ms_eq
        .process_offline(&mix_l, &mix_r, &mut eq_l, &mut eq_r)
        .expect("process");
    let base_mix = analyze_stereo_slices_detailed(&mix_l, &mix_r, sr());
    let eq_mix = analyze_stereo_slices_detailed(&eq_l, &eq_r, sr());
    let eq_delta = compute_acoustic_delta(&base_mix, &eq_mix);
    assert!(eq_delta.delta_band_energies.mid_dbfs > 3.5);
    assert!(eq_delta.delta_band_energies.high_dbfs > 3.5);
}

#[test]
fn m7_analog_saturator_tape_vs_tube_harmonics_and_oversampling() {
    let frames = 48_000;
    let sine_500 = gen_sine(500.0, 0.45, frames);

    let mut tape = AnalogSaturator::new(
        AnalogSaturatorConfig {
            mode: SaturationMode::Tape,
            oversampling: OversamplingFactor::X4,
            drive_db: 14.0,
            bias: 0.0,
            tone: 0.0,
            auto_gain: true,
            ..AnalogSaturatorConfig::default()
        },
        SR_HZ,
    )
    .expect("valid tape");
    let mut tape_l = vec![0.0_f32; frames];
    let mut tape_r = vec![0.0_f32; frames];
    tape.process_offline(&sine_500, &sine_500, &mut tape_l, &mut tape_r)
        .expect("process tape");

    let tape_tail = &tape_l[8_000..];
    let tape_h2 = goertzel_mag(tape_tail, 1000.0);
    let tape_h3 = goertzel_mag(tape_tail, 1500.0);
    assert!(tape_h3 > 0.01);
    assert!(tape_h3 > tape_h2 * 10.0);

    let mut tube = AnalogSaturator::new(
        AnalogSaturatorConfig {
            mode: SaturationMode::Tube,
            oversampling: OversamplingFactor::X4,
            drive_db: 14.0,
            bias: 0.0,
            tone: 0.0,
            auto_gain: true,
            ..AnalogSaturatorConfig::default()
        },
        SR_HZ,
    )
    .expect("valid tube");
    let mut tube_l = vec![0.0_f32; frames];
    let mut tube_r = vec![0.0_f32; frames];
    tube.process_offline(&sine_500, &sine_500, &mut tube_l, &mut tube_r)
        .expect("process tube");

    let tube_tail = &tube_l[8_000..];
    let tube_h1 = goertzel_mag(tube_tail, 500.0);
    let tube_h2 = goertzel_mag(tube_tail, 1000.0);
    let tube_h3 = goertzel_mag(tube_tail, 1500.0);
    assert!(tube_h2 > tube_h1 * 0.02);
    assert!(tube_h3 > 0.005);
    assert!(tube_h2 > tape_h2 * 5.0);

    let base_report = analyze_stereo_slices_detailed(&sine_500, &sine_500, sr());
    let tape_report = analyze_stereo_slices_detailed(&tape_l, &tape_r, sr());
    let tape_delta = compute_acoustic_delta(&base_report, &tape_report);
    assert_eq!(tape_report.core.nan_inf_count, 0);
    assert!(tape_delta.delta_integrated_lufs.abs() < 6.0);
    let base_cent = base_report
        .acoustic_features
        .as_ref()
        .expect("features")
        .spectral_centroid_hz;
    let tape_cent = tape_report
        .acoustic_features
        .as_ref()
        .expect("features")
        .spectral_centroid_hz;
    assert!(tape_cent > base_cent + 50.0);

    let sine_hi = gen_sine(9_000.0, 0.5, frames);
    let mut sat_1x = AnalogSaturator::new(
        AnalogSaturatorConfig {
            mode: SaturationMode::Tube,
            oversampling: OversamplingFactor::X1,
            drive_db: 18.0,
            auto_gain: true,
            ..AnalogSaturatorConfig::default()
        },
        SR_HZ,
    )
    .expect("valid 1x");
    let mut sat_4x = AnalogSaturator::new(
        AnalogSaturatorConfig {
            mode: SaturationMode::Tube,
            oversampling: OversamplingFactor::X4,
            drive_db: 18.0,
            auto_gain: true,
            ..AnalogSaturatorConfig::default()
        },
        SR_HZ,
    )
    .expect("valid 4x");
    let mut os1_l = vec![0.0_f32; frames];
    let mut os1_r = vec![0.0_f32; frames];
    let mut os4_l = vec![0.0_f32; frames];
    let mut os4_r = vec![0.0_f32; frames];
    sat_1x
        .process_offline(&sine_hi, &sine_hi, &mut os1_l, &mut os1_r)
        .expect("process 1x");
    sat_4x
        .process_offline(&sine_hi, &sine_hi, &mut os4_l, &mut os4_r)
        .expect("process 4x");

    let alias_1x = goertzel_mag(&os1_l[8_000..], 3_000.0) + goertzel_mag(&os1_l[8_000..], 6_000.0);
    let alias_4x = goertzel_mag(&os4_l[8_000..], 3_000.0) + goertzel_mag(&os4_l[8_000..], 6_000.0);
    assert!(alias_4x < alias_1x * 0.5);
}

#[test]
fn m7_lofi_bitcrusher_quantization_dither_downsample_and_lpf() {
    let frames = 48_000;
    let sine = gen_sine(440.0, 0.4, frames);
    let base_report = analyze_stereo_slices_detailed(&sine, &sine, sr());

    let cfg_crush = LoFiBitcrusherConfig {
        bit_depth: 4.0,
        dither_enabled: true,
        downsample_factor: 6.0,
        vintage_lpf_enabled: false,
        ..LoFiBitcrusherConfig::default()
    };
    let mut crusher_a =
        LoFiBitcrusher::new(cfg_crush, SR_HZ, RenderSeed::new(42)).expect("valid crusher");
    let mut crusher_b =
        LoFiBitcrusher::new(cfg_crush, SR_HZ, RenderSeed::new(42)).expect("valid crusher");
    let mut crusher_c =
        LoFiBitcrusher::new(cfg_crush, SR_HZ, RenderSeed::new(99)).expect("valid crusher");

    let mut a_l = vec![0.0_f32; frames];
    let mut a_r = vec![0.0_f32; frames];
    let mut b_l = vec![0.0_f32; frames];
    let mut b_r = vec![0.0_f32; frames];
    let mut c_l = vec![0.0_f32; frames];
    let mut c_r = vec![0.0_f32; frames];

    crusher_a
        .process_offline(&sine, &sine, &mut a_l, &mut a_r)
        .expect("process a");
    crusher_b
        .process_offline(&sine, &sine, &mut b_l, &mut b_r)
        .expect("process b");
    crusher_c
        .process_offline(&sine, &sine, &mut c_l, &mut c_r)
        .expect("process c");

    assert_eq!(a_l, b_l);
    assert_eq!(a_r, b_r);
    assert!(max_abs_diff(&a_l, &c_l) > 1e-4);

    let crush_report = analyze_stereo_slices_detailed(&a_l, &a_r, sr());
    assert_eq!(crush_report.core.nan_inf_count, 0);
    let base_cent = base_report
        .acoustic_features
        .as_ref()
        .expect("features")
        .spectral_centroid_hz;
    let crush_cent = crush_report
        .acoustic_features
        .as_ref()
        .expect("features")
        .spectral_centroid_hz;
    assert!(crush_cent > base_cent + 100.0);

    let mut cfg_lpf = cfg_crush;
    cfg_lpf.vintage_lpf_enabled = true;
    cfg_lpf.vintage_lpf_hz = 1600.0;
    let mut lpf_crusher =
        LoFiBitcrusher::new(cfg_lpf, SR_HZ, RenderSeed::new(42)).expect("valid lpf crusher");
    let mut lpf_l = vec![0.0_f32; frames];
    let mut lpf_r = vec![0.0_f32; frames];
    lpf_crusher
        .process_offline(&sine, &sine, &mut lpf_l, &mut lpf_r)
        .expect("process lpf");
    let lpf_report = analyze_stereo_slices_detailed(&lpf_l, &lpf_r, sr());
    let lpf_delta = compute_acoustic_delta(&crush_report, &lpf_report);
    assert!(lpf_delta.delta_band_energies.high_dbfs < -6.0);
}

#[test]
fn m7_realtime_zero_alloc_and_dual_path_determinism() {
    let frames = 4096;
    let in_l = gen_three_tone(frames, 0.35, 0.25, 0.20);
    let in_r = gen_percussive_train(frames, 0.45);
    let chunks: &[usize] = &[1, 17, 63, BLOCK_FRAMES, 257, 73, 19, BLOCK_FRAMES];

    let mut mb_off =
        MultibandCompressor::new(MultibandCompressorConfig::ott_preset(), SR_HZ).expect("mb");
    let mut mb_rt =
        MultibandCompressor::new(MultibandCompressorConfig::ott_preset(), SR_HZ).expect("mb");
    let mut mb_off_l = vec![0.0_f32; frames];
    let mut mb_off_r = vec![0.0_f32; frames];
    mb_off
        .process_offline(&in_l, &in_r, &mut mb_off_l, &mut mb_off_r)
        .expect("mb off");

    let mut mb_rt_l = in_l.clone();
    let mut mb_rt_r = in_r.clone();
    assert_no_alloc(|| {
        let mut offset = 0;
        let mut ci = 0;
        while offset < frames {
            let len = chunks[ci % chunks.len()].min(frames - offset);
            mb_rt
                .process_block(
                    &mut mb_rt_l[offset..offset + len],
                    &mut mb_rt_r[offset..offset + len],
                )
                .expect("mb rt");
            offset += len;
            ci += 1;
        }
    });
    assert!(max_abs_diff(&mb_off_l, &mb_rt_l) <= 1e-6);
    assert!(max_abs_diff(&mb_off_r, &mb_rt_r) <= 1e-6);

    let ts_cfg = TransientShaperConfig {
        attack_amount: 0.6,
        sustain_amount: -0.4,
        ..TransientShaperConfig::default()
    };
    let mut ts_off = TransientShaper::new(ts_cfg, SR_HZ).expect("ts");
    let mut ts_rt = TransientShaper::new(ts_cfg, SR_HZ).expect("ts");
    let mut ts_off_l = vec![0.0_f32; frames];
    let mut ts_off_r = vec![0.0_f32; frames];
    ts_off
        .process_offline(&in_l, &in_r, &mut ts_off_l, &mut ts_off_r)
        .expect("ts off");
    let mut ts_rt_l = in_l.clone();
    let mut ts_rt_r = in_r.clone();
    assert_no_alloc(|| {
        let mut offset = 0;
        let mut ci = 0;
        while offset < frames {
            let len = chunks[ci % chunks.len()].min(frames - offset);
            ts_rt
                .process_block(
                    &mut ts_rt_l[offset..offset + len],
                    &mut ts_rt_r[offset..offset + len],
                )
                .expect("ts rt");
            offset += len;
            ci += 1;
        }
    });
    assert!(max_abs_diff(&ts_off_l, &ts_rt_l) <= 1e-6);
    assert!(max_abs_diff(&ts_off_r, &ts_rt_r) <= 1e-6);

    let mut ms_cfg = MidSideEqConfig {
        side_hpf_enabled: true,
        side_hpf_hz: 140.0,
        ..MidSideEqConfig::default()
    };
    ms_cfg.mid_bands[0] = MsEqBandConfig {
        kind: MsEqBandKind::Bell,
        freq_hz: 800.0,
        q: 1.2,
        gain_db: 3.0,
        enabled: true,
    };
    let mut ms_off = MidSideEq::new(ms_cfg, SR_HZ).expect("ms");
    let mut ms_rt = MidSideEq::new(ms_cfg, SR_HZ).expect("ms");
    let mut ms_off_l = vec![0.0_f32; frames];
    let mut ms_off_r = vec![0.0_f32; frames];
    ms_off
        .process_offline(&in_l, &in_r, &mut ms_off_l, &mut ms_off_r)
        .expect("ms off");
    let mut ms_rt_l = in_l.clone();
    let mut ms_rt_r = in_r.clone();
    assert_no_alloc(|| {
        let mut offset = 0;
        let mut ci = 0;
        while offset < frames {
            let len = chunks[ci % chunks.len()].min(frames - offset);
            ms_rt
                .process_block(
                    &mut ms_rt_l[offset..offset + len],
                    &mut ms_rt_r[offset..offset + len],
                )
                .expect("ms rt");
            offset += len;
            ci += 1;
        }
    });
    assert!(max_abs_diff(&ms_off_l, &ms_rt_l) <= 1e-6);
    assert!(max_abs_diff(&ms_off_r, &ms_rt_r) <= 1e-6);

    let sat_cfg = AnalogSaturatorConfig {
        mode: SaturationMode::Tube,
        oversampling: OversamplingFactor::X4,
        drive_db: 12.0,
        bias: 0.2,
        tone: -0.3,
        auto_gain: true,
        ..AnalogSaturatorConfig::default()
    };
    let mut sat_off = AnalogSaturator::new(sat_cfg, SR_HZ).expect("sat");
    let mut sat_rt = AnalogSaturator::new(sat_cfg, SR_HZ).expect("sat");
    let mut sat_off_l = vec![0.0_f32; frames];
    let mut sat_off_r = vec![0.0_f32; frames];
    sat_off
        .process_offline(&in_l, &in_r, &mut sat_off_l, &mut sat_off_r)
        .expect("sat off");
    let mut sat_rt_l = in_l.clone();
    let mut sat_rt_r = in_r.clone();
    assert_no_alloc(|| {
        let mut offset = 0;
        let mut ci = 0;
        while offset < frames {
            let len = chunks[ci % chunks.len()].min(frames - offset);
            sat_rt
                .process_block(
                    &mut sat_rt_l[offset..offset + len],
                    &mut sat_rt_r[offset..offset + len],
                )
                .expect("sat rt");
            offset += len;
            ci += 1;
        }
    });
    assert!(max_abs_diff(&sat_off_l, &sat_rt_l) <= 1e-6);
    assert!(max_abs_diff(&sat_off_r, &sat_rt_r) <= 1e-6);

    let lofi_cfg = LoFiBitcrusherConfig {
        bit_depth: 6.5,
        dither_enabled: true,
        downsample_factor: 4.5,
        vintage_lpf_enabled: true,
        vintage_lpf_hz: 3200.0,
        ..LoFiBitcrusherConfig::default()
    };
    let seed = RenderSeed::new(2026);
    let mut lofi_off = LoFiBitcrusher::new(lofi_cfg, SR_HZ, seed).expect("lofi");
    let mut lofi_rt = LoFiBitcrusher::new(lofi_cfg, SR_HZ, seed).expect("lofi");
    let mut lofi_off_l = vec![0.0_f32; frames];
    let mut lofi_off_r = vec![0.0_f32; frames];
    lofi_off
        .process_offline(&in_l, &in_r, &mut lofi_off_l, &mut lofi_off_r)
        .expect("lofi off");
    let mut lofi_rt_l = in_l.clone();
    let mut lofi_rt_r = in_r.clone();
    assert_no_alloc(|| {
        let mut offset = 0;
        let mut ci = 0;
        while offset < frames {
            let len = chunks[ci % chunks.len()].min(frames - offset);
            lofi_rt
                .process_block(
                    &mut lofi_rt_l[offset..offset + len],
                    &mut lofi_rt_r[offset..offset + len],
                )
                .expect("lofi rt");
            offset += len;
            ci += 1;
        }
    });
    assert!(max_abs_diff(&lofi_off_l, &lofi_rt_l) <= 1e-6);
    assert!(max_abs_diff(&lofi_off_r, &lofi_rt_r) <= 1e-6);

    let mut mod_l = [0.25_f32; BLOCK_FRAMES];
    let mut mod_r = [-0.25_f32; BLOCK_FRAMES];
    assert_no_alloc(|| {
        mb_rt.set_ott_depth(0.4).expect("set ott");
        mb_rt.set_crossovers(250.0, 3000.0).expect("set xover");
        mb_rt.process_block(&mut mod_l, &mut mod_r).expect("mb");

        ts_rt.set_attack_amount(-0.3).expect("set atk");
        ts_rt.set_sustain_amount(0.5).expect("set sus");
        ts_rt.process_block(&mut mod_l, &mut mod_r).expect("ts");

        ms_rt.set_side_hpf(true, 160.0).expect("set hpf");
        ms_rt.set_mid_gain_db(1.5).expect("set mid");
        ms_rt.process_block(&mut mod_l, &mut mod_r).expect("ms");

        sat_rt.set_drive_db(15.0).expect("set drive");
        sat_rt.set_tone(0.4).expect("set tone");
        sat_rt.set_oversampling(OversamplingFactor::X2);
        sat_rt.process_block(&mut mod_l, &mut mod_r).expect("sat");

        lofi_rt.set_bit_depth(5.0).expect("set bits");
        lofi_rt.set_downsample_factor(3.0).expect("set ds");
        lofi_rt
            .set_vintage_lpf(true, 2400.0, 1.2)
            .expect("set lpf");
        lofi_rt.process_block(&mut mod_l, &mut mod_r).expect("lofi");
    });
}

#[test]
fn m7_parameter_validation_and_nan_input_resilience() {
    assert!(matches!(
        MultibandCompressor::new(MultibandCompressorConfig::default(), 0.0),
        Err(MasteringDynamicsError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        MultibandCompressor::new(
            MultibandCompressorConfig {
                low_mid_hz: 2000.0,
                mid_high_hz: 1500.0,
                ..MultibandCompressorConfig::default()
            },
            SR_HZ
        ),
        Err(MasteringDynamicsError::InvalidCrossoverOrder { .. })
    ));
    assert!(matches!(
        TransientShaper::new(
            TransientShaperConfig {
                attack_amount: f64::NAN,
                ..TransientShaperConfig::default()
            },
            SR_HZ
        ),
        Err(MasteringDynamicsError::NonFiniteParam { .. })
    ));
    assert!(matches!(
        MidSideEq::new(
            MidSideEqConfig {
                side_hpf_hz: 600.0,
                ..MidSideEqConfig::default()
            },
            SR_HZ
        ),
        Err(MasteringDynamicsError::OutOfRangeParam { .. })
    ));
    assert!(matches!(
        AnalogSaturator::new(
            AnalogSaturatorConfig {
                drive_db: 50.0,
                ..AnalogSaturatorConfig::default()
            },
            SR_HZ
        ),
        Err(MasteringDynamicsError::OutOfRangeParam { .. })
    ));
    assert!(matches!(
        LoFiBitcrusher::new(
            LoFiBitcrusherConfig {
                vintage_lpf_hz: 30_000.0,
                ..LoFiBitcrusherConfig::default()
            },
            SR_HZ,
            RenderSeed::new(1)
        ),
        Err(MasteringDynamicsError::FrequencyExceedsNyquist { .. })
    ));

    let mut dirty_l = vec![0.1_f32, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.2];
    let mut dirty_r = vec![f32::NAN, -0.1, 0.3, f32::INFINITY, f32::NEG_INFINITY];

    let mut mb =
        MultibandCompressor::new(MultibandCompressorConfig::ott_preset(), SR_HZ).expect("mb");
    let mut ts = TransientShaper::new(TransientShaperConfig::default(), SR_HZ).expect("ts");
    let mut ms = MidSideEq::new(MidSideEqConfig::default(), SR_HZ).expect("ms");
    let mut sat = AnalogSaturator::new(AnalogSaturatorConfig::default(), SR_HZ).expect("sat");
    let mut lofi =
        LoFiBitcrusher::new(LoFiBitcrusherConfig::default(), SR_HZ, RenderSeed::new(7))
            .expect("lofi");

    mb.process_block(&mut dirty_l, &mut dirty_r).expect("mb");
    ts.process_block(&mut dirty_l, &mut dirty_r).expect("ts");
    ms.process_block(&mut dirty_l, &mut dirty_r).expect("ms");
    sat.process_block(&mut dirty_l, &mut dirty_r).expect("sat");
    lofi.process_block(&mut dirty_l, &mut dirty_r)
        .expect("lofi");

    assert!(dirty_l.iter().all(|s| s.is_finite()));
    assert!(dirty_r.iter().all(|s| s.is_finite()));
}
