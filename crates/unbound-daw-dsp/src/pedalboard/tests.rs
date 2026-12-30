use std::f64::consts::TAU;

use assert_no_alloc::assert_no_alloc;

use crate::BLOCK_FRAMES;
use crate::pedalboard::{
    AutoWahDirection, AutoWahFilterMode, AutoWahParams, AutoWahPedal, ChorusParams, ChorusPedal,
    FlangerParams, FlangerPedal, FuzzParams, FuzzPedal, MAX_PEDAL_SLOTS, OverdriveParams,
    OverdrivePedal, PedalConfig, PedalKind, PedalZone, PedalboardChain, PedalboardError,
    PhaserParams, PhaserPedal, PhaserStages, SpringReverbParams, SpringReverbPedal, TremoloParams,
    TremoloPedal, TremoloWaveform,
};

const SR: f64 = 48_000.0;

fn rms(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples.iter().map(|s| s * s).sum();
    (sum_sq / (samples.len() as f64)).sqrt()
}

fn goertzel_magnitude(samples: &[f64], target_hz: f64, sample_rate_hz: f64) -> f64 {
    let n = samples.len();
    if n == 0 {
        return 0.0;
    }
    let omega = TAU * target_hz / sample_rate_hz;
    let coeff = 2.0 * omega.cos();
    let mut s_prev = 0.0_f64;
    let mut s_prev2 = 0.0_f64;
    for &x in samples {
        let s = x + coeff * s_prev - s_prev2;
        s_prev2 = s_prev;
        s_prev = s;
    }
    let power = s_prev * s_prev + s_prev2 * s_prev2 - coeff * s_prev * s_prev2;
    (power.max(0.0).sqrt()) * 2.0 / (n as f64)
}

fn spectral_centroid_hz(samples: &[f64], sample_rate_hz: f64) -> f64 {
    let freqs = [
        200.0, 350.0, 550.0, 800.0, 1_100.0, 1_500.0, 2_000.0, 2_700.0, 3_600.0, 4_800.0,
    ];
    let mut num = 0.0_f64;
    let mut den = 0.0_f64;
    for &f in &freqs {
        let mag = goertzel_magnitude(samples, f, sample_rate_hz);
        num += f * mag;
        den += mag;
    }
    if den <= 1e-12 { 0.0 } else { num / den }
}

fn build_all_8_pedal_chain() -> PedalboardChain {
    let mut chain = PedalboardChain::new(SR).expect("valid sample rate");
    chain
        .push_pedal(
            PedalZone::PreAmp,
            PedalConfig::Overdrive(OverdriveParams::default()),
        )
        .expect("slot 0");
    chain
        .push_pedal(PedalZone::PreAmp, PedalConfig::Fuzz(FuzzParams::default()))
        .expect("slot 1");
    chain
        .push_pedal(
            PedalZone::PreAmp,
            PedalConfig::AutoWah(AutoWahParams::default()),
        )
        .expect("slot 2");
    chain
        .push_pedal(
            PedalZone::PostAmpLoop,
            PedalConfig::Chorus(ChorusParams::default()),
        )
        .expect("slot 3");
    chain
        .push_pedal(
            PedalZone::PostAmpLoop,
            PedalConfig::Phaser(PhaserParams::default()),
        )
        .expect("slot 4");
    chain
        .push_pedal(
            PedalZone::PostAmpLoop,
            PedalConfig::Flanger(FlangerParams::default()),
        )
        .expect("slot 5");
    chain
        .push_pedal(
            PedalZone::PostAmpLoop,
            PedalConfig::SpringReverb(SpringReverbParams::default()),
        )
        .expect("slot 6");
    chain
        .push_pedal(
            PedalZone::PostAmpLoop,
            PedalConfig::Tremolo(TremoloParams::default()),
        )
        .expect("slot 7");
    chain
}

#[test]
fn overdrive_mid_hump_thd_and_4x_antialiasing() {
    let mut pedal_mid = OverdrivePedal::new(
        SR,
        OverdriveParams {
            drive: 0.75,
            tone: 0.65,
            level: 0.7,
        },
    )
    .expect("overdrive");

    let n = 8_192;
    let mut out_440 = Vec::with_capacity(n);
    for i in 0..n {
        let x = 0.45 * (TAU * 440.0 * (i as f64) / SR).sin();
        let (l, _) = pedal_mid.process_frame(x, x);
        out_440.push(l);
    }
    let steady = &out_440[2_048..];
    let f1 = goertzel_magnitude(steady, 440.0, SR);
    let f2 = goertzel_magnitude(steady, 880.0, SR);
    let f3 = goertzel_magnitude(steady, 1_320.0, SR);
    let thd = (f2 * f2 + f3 * f3).sqrt() / f1.max(1e-9);
    assert!(thd > 0.08, "expected overdrive harmonics, got THD={thd}");
    assert!(f2 > 0.01, "expected asymmetric even harmonic, got f2={f2}");

    let mut pedal_720 = OverdrivePedal::new(
        SR,
        OverdriveParams {
            drive: 0.15,
            tone: 0.9,
            level: 0.5,
        },
    )
    .expect("overdrive low drive");
    let mut out_720 = Vec::with_capacity(4_096);
    for i in 0..4_096 {
        let x = 0.08 * (TAU * 720.0 * (i as f64) / SR).sin();
        out_720.push(pedal_720.process_frame(x, x).0);
    }
    pedal_720.reset();
    let mut out_120 = Vec::with_capacity(4_096);
    for i in 0..4_096 {
        let x = 0.08 * (TAU * 120.0 * (i as f64) / SR).sin();
        out_120.push(pedal_720.process_frame(x, x).0);
    }
    assert!(
        rms(&out_720[1_024..]) > rms(&out_120[1_024..]) * 1.25,
        "expected 720 Hz mid-hump boost over 120 Hz"
    );

    let mut pedal_aa = OverdrivePedal::new(
        SR,
        OverdriveParams {
            drive: 0.8,
            tone: 0.8,
            level: 0.7,
        },
    )
    .expect("overdrive aa");
    let mut out_10k = Vec::with_capacity(8_192);
    for i in 0..8_192 {
        let x = 0.5 * (TAU * 10_000.0 * (i as f64) / SR).sin();
        out_10k.push(pedal_aa.process_frame(x, x).0);
    }
    let steady_10k = &out_10k[2_048..];
    let fund = goertzel_magnitude(steady_10k, 10_000.0, SR);
    let alias_18k_fold = goertzel_magnitude(steady_10k, 18_000.0, SR);
    let alias_8k_fold = goertzel_magnitude(steady_10k, 8_000.0, SR);
    assert!(
        fund > 0.05 && alias_8k_fold < fund * 0.08 && alias_18k_fold < fund * 0.25,
        "expected 4x oversampling anti-aliasing suppression: fund={fund}, a8k={alias_8k_fold}, a18k={alias_18k_fold}"
    );
}

#[test]
fn fuzz_hard_clipping_and_bias_sag_gate() {
    let mut fuzz = FuzzPedal::new(
        SR,
        FuzzParams {
            fuzz: 0.85,
            bias_sag_gate: 0.75,
            tone: 0.55,
            level: 0.65,
        },
    )
    .expect("fuzz");

    let mut quiet_out = Vec::with_capacity(4_096);
    for i in 0..4_096 {
        let x = 0.004 * (TAU * 330.0 * (i as f64) / SR).sin();
        quiet_out.push(fuzz.process_frame(x, x).0);
    }
    let quiet_rms = rms(&quiet_out[2_048..]);

    fuzz.reset();
    let mut loud_out = Vec::with_capacity(8_192);
    for i in 0..8_192 {
        let x = 0.55 * (TAU * 330.0 * (i as f64) / SR).sin();
        loud_out.push(fuzz.process_frame(x, x).0);
    }
    let steady_loud = &loud_out[2_048..];
    let loud_rms = rms(steady_loud);
    assert!(
        quiet_rms < 1e-4 && loud_rms > 0.15,
        "expected sag gate to choke quiet input and pass loud input: quiet={quiet_rms}, loud={loud_rms}"
    );

    let f1 = goertzel_magnitude(steady_loud, 330.0, SR);
    let f3 = goertzel_magnitude(steady_loud, 990.0, SR);
    let f5 = goertzel_magnitude(steady_loud, 1_650.0, SR);
    assert!(
        (f3 * f3 + f5 * f5).sqrt() / f1.max(1e-9) > 0.20,
        "expected strong odd harmonics from fuzz hard clipping"
    );
}

#[test]
fn chorus_bbd_modulation_and_stereo_quadrature() {
    let mut chorus = ChorusPedal::new(
        SR,
        ChorusParams {
            rate_hz: 1.5,
            depth: 0.85,
            tone: 0.6,
            mix: 0.65,
        },
    )
    .expect("chorus");

    let n = 16_384;
    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    for i in 0..n {
        let x = 0.5 * (TAU * 440.0 * (i as f64) / SR).sin();
        let (l, r) = chorus.process_frame(x, x);
        left.push(l);
        right.push(r);
    }
    let diff: Vec<f64> = left[2_048..]
        .iter()
        .zip(&right[2_048..])
        .map(|(l, r)| l - r)
        .collect();
    assert!(
        rms(&diff) > 0.05,
        "expected quadrature stereo spread in chorus, got diff_rms={}",
        rms(&diff)
    );
}

#[test]
fn phaser_stages_notch_sweep_and_feedback() {
    let mut p4 = PhaserPedal::new(
        SR,
        PhaserParams {
            stages: PhaserStages::Four,
            rate_hz: 1.2,
            depth: 0.85,
            feedback: 0.55,
            mix: 0.75,
        },
    )
    .expect("phaser 4");
    let mut p8 = PhaserPedal::new(
        SR,
        PhaserParams {
            stages: PhaserStages::Eight,
            rate_hz: 1.2,
            depth: 0.85,
            feedback: 0.55,
            mix: 0.75,
        },
    )
    .expect("phaser 8");
    let mut p8_neg = PhaserPedal::new(
        SR,
        PhaserParams {
            stages: PhaserStages::Eight,
            rate_hz: 1.2,
            depth: 0.85,
            feedback: -0.55,
            mix: 0.75,
        },
    )
    .expect("phaser 8 neg");

    let mut diff_4_8 = 0.0_f64;
    let mut diff_pos_neg = 0.0_f64;
    for i in 0..8_192 {
        let t = (i as f64) / SR;
        let x = 0.3 * (TAU * 320.0 * t).sin() + 0.3 * (TAU * 1_150.0 * t).sin();
        let (l4, _) = p4.process_frame(x, x);
        let (l8, _) = p8.process_frame(x, x);
        let (l8n, _) = p8_neg.process_frame(x, x);
        if i >= 1_024 {
            diff_4_8 = diff_4_8.max((l4 - l8).abs());
            diff_pos_neg = diff_pos_neg.max((l8 - l8n).abs());
        }
    }
    assert!(diff_4_8 > 0.05, "expected 4-stage vs 8-stage difference");
    assert!(
        diff_pos_neg > 0.05,
        "expected positive vs negative feedback difference"
    );
}

#[test]
fn flanger_comb_and_through_zero_cancellation() {
    let mut flanger = FlangerPedal::new(
        SR,
        FlangerParams {
            rate_hz: 1.0,
            depth: 0.9,
            manual_ms: 2.5,
            feedback: 0.0,
            through_zero: true,
            mix: 1.0,
        },
    )
    .expect("flanger");

    let n = 48_000;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let x = 0.5 * (TAU * 800.0 * (i as f64) / SR).sin();
        out.push(flanger.process_frame(x, x).0);
    }

    let window = 256;
    let mut min_rms = f64::INFINITY;
    let mut max_rms = 0.0_f64;
    for start in (2_048..n - window).step_by(window) {
        let w_rms = rms(&out[start..start + window]);
        min_rms = min_rms.min(w_rms);
        max_rms = max_rms.max(w_rms);
    }
    assert!(
        max_rms > 0.2 && min_rms < max_rms * 0.15,
        "expected deep through-zero cancellation dip: min_rms={min_rms}, max_rms={max_rms}"
    );
}

#[test]
fn spring_reverb_dispersion_and_decay_tail() {
    let mut spring = SpringReverbPedal::new(
        SR,
        SpringReverbParams {
            decay: 0.75,
            tone: 0.65,
            drip: 0.8,
            mix: 1.0,
        },
    )
    .expect("spring reverb");

    let n = 48_000;
    let mut ir = Vec::with_capacity(n);
    for i in 0..n {
        let x = if i == 0 { 1.0 } else { 0.0 };
        ir.push(spring.process_frame(x, x).0);
    }
    let early_rms = rms(&ir[1_000..6_000]);
    let mid_rms = rms(&ir[10_000..20_000]);
    let late_rms = rms(&ir[36_000..48_000]);
    assert!(
        early_rms > 0.005,
        "expected audible spring dispersion tail, early_rms={early_rms}"
    );
    assert!(
        early_rms > mid_rms && mid_rms > late_rms,
        "expected monotonic spring tail decay: early={early_rms}, mid={mid_rms}, late={late_rms}"
    );
    assert!(ir.iter().all(|s| s.is_finite() && s.abs() <= 2.0));
}

#[test]
fn tremolo_waveforms_opto_smoothing_and_stereo_phase() {
    let mut trem = TremoloPedal::new(
        SR,
        TremoloParams {
            rate_hz: 6.0,
            depth: 0.9,
            waveform: TremoloWaveform::Square,
            stereo_phase_deg: 180.0,
        },
    )
    .expect("tremolo");

    let n = 16_000;
    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    for _ in 0..n {
        let (l, r) = trem.process_frame(0.5, 0.5);
        left.push(l);
        right.push(r);
    }

    let min_l = left[2_000..].iter().copied().fold(f64::INFINITY, f64::min);
    let max_l = left[2_000..].iter().copied().fold(0.0_f64, f64::max);
    assert!(
        max_l > 0.42 && min_l < 0.12,
        "expected deep tremolo modulation: min={min_l}, max={max_l}"
    );

    let max_jump = left[2_000..]
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0_f64, f64::max);
    assert!(
        max_jump < 0.015,
        "expected opto-coupler smooth transitions on square tremolo, max_jump={max_jump}"
    );

    let stereo_diff: Vec<f64> = left[2_000..]
        .iter()
        .zip(&right[2_000..])
        .map(|(l, r)| l - r)
        .collect();
    assert!(
        rms(&stereo_diff) > 0.15,
        "expected 180-deg stereo tremolo opposition"
    );
}

#[test]
fn autowah_envelope_centroid_correlation_up_and_down() {
    let mut wah_up = AutoWahPedal::new(
        SR,
        AutoWahParams {
            sensitivity: 0.85,
            resonance: 0.65,
            range: 0.9,
            direction: AutoWahDirection::Up,
            filter_mode: AutoWahFilterMode::BandPass,
            mix: 1.0,
        },
    )
    .expect("autowah up");

    let n = 8_192;
    let rich_sample = |i: usize, amp: f64| -> f64 {
        let t = (i as f64) / SR;
        amp * (0.25 * (TAU * 260.0 * t).sin()
            + 0.25 * (TAU * 780.0 * t).sin()
            + 0.25 * (TAU * 1_850.0 * t).sin()
            + 0.25 * (TAU * 3_400.0 * t).sin())
    };

    let mut quiet_up = Vec::with_capacity(n);
    for i in 0..n {
        let x = rich_sample(i, 0.04);
        quiet_up.push(wah_up.process_frame(x, x).0);
    }
    wah_up.reset();
    let mut loud_up = Vec::with_capacity(n);
    for i in 0..n {
        let x = rich_sample(i, 0.85);
        loud_up.push(wah_up.process_frame(x, x).0);
    }
    let c_quiet_up = spectral_centroid_hz(&quiet_up[2_048..], SR);
    let c_loud_up = spectral_centroid_hz(&loud_up[2_048..], SR);
    assert!(
        c_loud_up > c_quiet_up + 350.0,
        "expected Up auto-wah centroid to rise with loudness: quiet={c_quiet_up}, loud={c_loud_up}"
    );

    let mut wah_down = AutoWahPedal::new(
        SR,
        AutoWahParams {
            direction: AutoWahDirection::Down,
            ..wah_up.params()
        },
    )
    .expect("autowah down");
    let mut quiet_down = Vec::with_capacity(n);
    for i in 0..n {
        let x = rich_sample(i, 0.04);
        quiet_down.push(wah_down.process_frame(x, x).0);
    }
    wah_down.reset();
    let mut loud_down = Vec::with_capacity(n);
    for i in 0..n {
        let x = rich_sample(i, 0.85);
        loud_down.push(wah_down.process_frame(x, x).0);
    }
    let c_quiet_down = spectral_centroid_hz(&quiet_down[2_048..], SR);
    let c_loud_down = spectral_centroid_hz(&loud_down[2_048..], SR);
    assert!(
        c_loud_down + 350.0 < c_quiet_down,
        "expected Down auto-wah centroid to drop with loudness: quiet={c_quiet_down}, loud={c_loud_down}"
    );
}

#[test]
fn chain_reorder_changes_output_overdrive_vs_autowah() {
    let n = 4_096;
    let mut in_l = vec![0.0_f64; n];
    let mut in_r = vec![0.0_f64; n];
    for i in 0..n {
        let env = if i < 2_048 { 0.7 } else { 0.15 };
        let s = env * (TAU * 220.0 * (i as f64) / SR).sin();
        in_l[i] = s;
        in_r[i] = s;
    }

    let mut chain = PedalboardChain::new(SR).expect("chain");
    chain
        .push_pedal(
            PedalZone::PreAmp,
            PedalConfig::Overdrive(OverdriveParams {
                drive: 0.85,
                tone: 0.6,
                level: 0.75,
            }),
        )
        .expect("od");
    chain
        .push_pedal(
            PedalZone::PreAmp,
            PedalConfig::AutoWah(AutoWahParams {
                sensitivity: 0.8,
                resonance: 0.75,
                range: 0.85,
                direction: AutoWahDirection::Up,
                filter_mode: AutoWahFilterMode::BandPass,
                mix: 1.0,
            }),
        )
        .expect("wah");

    let mut out_a_l = vec![0.0_f64; n];
    let mut out_a_r = vec![0.0_f64; n];
    chain
        .process_pre_amp_block(&in_l, &in_r, &mut out_a_l, &mut out_a_r)
        .expect("order A");

    chain.reorder_slot(0, 1).expect("reorder 0 -> 1");
    assert_eq!(
        chain.slot(0).expect("slot 0").expect("occupied").kind(),
        PedalKind::AutoWah
    );
    assert_eq!(
        chain.slot(1).expect("slot 1").expect("occupied").kind(),
        PedalKind::Overdrive
    );
    chain.reset();

    let mut out_b_l = vec![0.0_f64; n];
    let mut out_b_r = vec![0.0_f64; n];
    chain
        .process_pre_amp_block(&in_l, &in_r, &mut out_b_l, &mut out_b_r)
        .expect("order B");

    let max_diff = out_a_l
        .iter()
        .zip(&out_b_l)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f64, f64::max);
    assert!(
        max_diff > 0.05,
        "expected Overdrive->AutoWah vs AutoWah->Overdrive to differ, max_diff={max_diff}"
    );
}

#[test]
fn chain_bypass_click_free_crossfade_max_jump_le_0_02() {
    let mut chain = PedalboardChain::new(SR).expect("chain");
    chain
        .push_pedal(
            PedalZone::PreAmp,
            PedalConfig::Chorus(ChorusParams {
                rate_hz: 1.2,
                depth: 0.75,
                tone: 0.65,
                mix: 0.85,
            }),
        )
        .expect("chorus");

    let total_frames = 2_048;
    let mut out_l = Vec::with_capacity(total_frames);
    for i in 0..total_frames {
        if i == 512 {
            chain.set_slot_bypass(0, true).expect("bypass on");
        } else if i == 1_024 {
            chain.set_slot_bypass(0, false).expect("bypass off");
        }
        let x = 0.35 * (TAU * 110.0 * (i as f64) / SR).sin();
        let mut ol = [0.0_f64; 1];
        let mut or = [0.0_f64; 1];
        chain
            .process_pre_amp_block(&[x], &[x], &mut ol, &mut or)
            .expect("process");
        out_l.push(ol[0]);
    }

    let max_jump = out_l[256..]
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0_f64, f64::max);
    assert!(
        max_jump <= 0.02,
        "expected click-free 64-sample equal-power bypass crossfade (<= 0.02), got {max_jump}"
    );
}

#[test]
fn chain_rt_zero_alloc_all_8_pedals_active() {
    let mut chain = build_all_8_pedal_chain();
    assert_eq!(chain.active_slot_count(), MAX_PEDAL_SLOTS);

    let mut in_l = [0.0_f64; BLOCK_FRAMES];
    let mut in_r = [0.0_f64; BLOCK_FRAMES];
    let mut mid_l = [0.0_f64; BLOCK_FRAMES];
    let mut mid_r = [0.0_f64; BLOCK_FRAMES];
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];

    for i in 0..BLOCK_FRAMES {
        let s = 0.4 * (TAU * 330.0 * (i as f64) / SR).sin();
        in_l[i] = s;
        in_r[i] = s;
    }

    assert_no_alloc(|| {
        for block in 0..256 {
            if block == 64 {
                let _ = chain.set_slot_bypass(0, true);
            } else if block == 128 {
                let _ = chain.set_slot_bypass(0, false);
            }
            let pre = chain.process_pre_amp_block(&in_l, &in_r, &mut mid_l, &mut mid_r);
            assert!(pre.is_ok());
            let post = chain.process_post_amp_block(&mid_l, &mid_r, &mut out_l, &mut out_r);
            assert!(post.is_ok());
        }
    });

    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));
}

#[test]
fn chain_rt_vs_offline_determinism_le_1e_6() {
    let total_frames = BLOCK_FRAMES * 32;
    let mut in_l = vec![0.0_f64; total_frames];
    let mut in_r = vec![0.0_f64; total_frames];
    for i in 0..total_frames {
        let t = (i as f64) / SR;
        in_l[i] = 0.35 * (TAU * 220.0 * t).sin() + 0.15 * (TAU * 660.0 * t).sin();
        in_r[i] = 0.35 * (TAU * 220.0 * t + 0.3).sin() + 0.15 * (TAU * 550.0 * t).sin();
    }

    let mut rt_chain = build_all_8_pedal_chain();
    let mut rt_mid_l = vec![0.0_f64; BLOCK_FRAMES];
    let mut rt_mid_r = vec![0.0_f64; BLOCK_FRAMES];
    let mut rt_out_l = vec![0.0_f64; total_frames];
    let mut rt_out_r = vec![0.0_f64; total_frames];

    for chunk_start in (0..total_frames).step_by(BLOCK_FRAMES) {
        let end = chunk_start + BLOCK_FRAMES;
        rt_chain
            .process_pre_amp_block(
                &in_l[chunk_start..end],
                &in_r[chunk_start..end],
                &mut rt_mid_l,
                &mut rt_mid_r,
            )
            .expect("rt pre");
        rt_chain
            .process_post_amp_block(
                &rt_mid_l,
                &rt_mid_r,
                &mut rt_out_l[chunk_start..end],
                &mut rt_out_r[chunk_start..end],
            )
            .expect("rt post");
    }

    let mut offline_chain = build_all_8_pedal_chain();
    let mut off_out_l = vec![0.0_f64; total_frames];
    let mut off_out_r = vec![0.0_f64; total_frames];
    offline_chain
        .process_all_offline(&in_l, &in_r, &mut off_out_l, &mut off_out_r)
        .expect("offline");

    let max_diff_l = rt_out_l
        .iter()
        .zip(&off_out_l)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f64, f64::max);
    let max_diff_r = rt_out_r
        .iter()
        .zip(&off_out_r)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f64, f64::max);

    assert!(
        max_diff_l <= 1e-6 && max_diff_r <= 1e-6,
        "expected RT vs offline max_abs_diff <= 1e-6, got L={max_diff_l}, R={max_diff_r}"
    );
}

#[test]
fn chain_nan_inf_denormal_guard_and_validation() {
    let mut chain = build_all_8_pedal_chain();
    let bad_in = [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        1e-310,
        -1e-310,
        0.5,
        -0.5,
        0.0,
    ];
    let mut out_l = [0.0_f64; 8];
    let mut out_r = [0.0_f64; 8];
    chain
        .process_all_offline(&bad_in, &bad_in, &mut out_l, &mut out_r)
        .expect("sanitized");
    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));

    assert!(matches!(
        PedalboardChain::new(0.0),
        Err(PedalboardError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        chain.push_pedal(
            PedalZone::PreAmp,
            PedalConfig::Overdrive(OverdriveParams::default())
        ),
        Err(PedalboardError::BoardFull { max_slots: 8 })
    ));
    assert!(matches!(
        chain.reorder_slot(0, 9),
        Err(PedalboardError::InvalidSlotIndex { index: 9, .. })
    ));
    assert!(matches!(
        OverdrivePedal::new(
            SR,
            OverdriveParams {
                drive: f64::NAN,
                tone: 0.5,
                level: 0.5,
            }
        ),
        Err(PedalboardError::NonFiniteParam { .. })
    ));
    assert!(matches!(
        FlangerPedal::new(
            SR,
            FlangerParams {
                manual_ms: 25.0,
                ..FlangerParams::default()
            }
        ),
        Err(PedalboardError::OutOfRangeParam { .. })
    ));
}

#[test]
fn pedal_kind_chinese_display_names_zero_jargon() {
    for kind in PedalKind::all() {
        let name = kind.display_name_zh();
        assert!(!name.is_empty());
        assert!(
            !name.chars().any(|c| c.is_ascii_alphabetic()),
            "unexpected ASCII letters in Chinese pedal name: {name}"
        );
    }
}
