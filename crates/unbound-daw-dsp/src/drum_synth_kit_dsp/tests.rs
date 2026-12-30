use std::f64::consts::TAU;

use assert_no_alloc::assert_no_alloc;

use crate::{BLOCK_FRAMES, RenderSeed};

use super::{
    DrumSynthKitEngine, DrumSynthTriggerEvent, DrumVoiceModel, DrumVoiceParams, PadTransientShaper,
    ZeroClickChokeGate,
};

const TEST_SR: f32 = 48_000.0;

fn render_single_hit(params: DrumVoiceParams, total_frames: usize) -> Vec<f32> {
    let mut engine = DrumSynthKitEngine::new(TEST_SR, RenderSeed::new(0x549_0002));
    engine.set_pad_params(0, params);
    let mut left = vec![0.0_f32; total_frames];
    let mut right = vec![0.0_f32; total_frames];
    let events = [DrumSynthTriggerEvent::trigger(0, 0, 1.0)];
    engine.render_offline(&events, total_frames, &mut left, &mut right);
    for (&l, &r) in left.iter().zip(right.iter()) {
        assert!(l.is_finite() && r.is_finite());
        assert!(l == 0.0 || l.is_normal());
        assert!(r == 0.0 || r.is_normal());
    }
    left
}

fn goertzel_power(samples: &[f32], sample_rate: f64, target_hz: f64) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let n = samples.len() as f64;
    let omega = TAU * target_hz / sample_rate;
    let coeff = 2.0 * omega.cos();
    let mut s_prev = 0.0_f64;
    let mut s_prev2 = 0.0_f64;
    for &sample in samples {
        let s = f64::from(sample) + coeff * s_prev - s_prev2;
        s_prev2 = s_prev;
        s_prev = s;
    }
    let power = s_prev2 * s_prev2 + s_prev * s_prev - coeff * s_prev * s_prev2;
    power.max(0.0) / (n * n)
}

fn band_power(samples: &[f32], sample_rate: f64, freqs: &[f64]) -> f64 {
    freqs
        .iter()
        .map(|&f| goertzel_power(samples, sample_rate, f))
        .sum()
}

fn rms(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples.iter().map(|&x| f64::from(x) * f64::from(x)).sum();
    (sum_sq / (samples.len() as f64)).sqrt()
}

#[test]
fn kick_808_has_dominant_sub_bass_energy_and_smooth_decay() {
    let sig = render_single_hit(
        DrumVoiceParams::default_for_model(DrumVoiceModel::Kick808),
        24_000,
    );
    let tail = &sig[1500..12_000];
    let sub_power = band_power(tail, f64::from(TEST_SR), &[48.0, 52.0, 56.0, 62.0]);
    let high_power = band_power(tail, f64::from(TEST_SR), &[2000.0, 4000.0, 8000.0]);
    assert!(sub_power > high_power * 40.0);
    assert!(rms(&sig[0..2400]) > rms(&sig[12_000..20_000]));
}

#[test]
fn kick_909_has_stronger_beater_transient_than_808() {
    let k808 = render_single_hit(
        DrumVoiceParams::default_for_model(DrumVoiceModel::Kick808),
        12_000,
    );
    let k909 = render_single_hit(
        DrumVoiceParams::default_for_model(DrumVoiceModel::Kick909),
        12_000,
    );
    let attack_808 = band_power(&k808[0..600], f64::from(TEST_SR), &[2200.0, 2800.0, 3400.0]);
    let attack_909 = band_power(&k909[0..600], f64::from(TEST_SR), &[2200.0, 2800.0, 3400.0]);
    let body_909 = band_power(&k909[1000..8000], f64::from(TEST_SR), &[55.0, 60.0, 68.0]);
    assert!(body_909 > 1e-4);
    assert!(attack_909 > attack_808 * 4.0);
}

#[test]
fn snare_dual_mode_combines_body_modes_and_snappy_noise() {
    let mut low_snap = DrumVoiceParams::default_for_model(DrumVoiceModel::SnareDualMode);
    low_snap.snappy_or_fm_amt = 0.05;
    let mut high_snap = low_snap;
    high_snap.snappy_or_fm_amt = 0.95;

    let sig_low = render_single_hit(low_snap, 12_000);
    let sig_high = render_single_hit(high_snap, 12_000);

    let body_power = band_power(&sig_low[200..4000], f64::from(TEST_SR), &[195.0, 355.0]);
    let hf_low = band_power(
        &sig_low[200..6000],
        f64::from(TEST_SR),
        &[2400.0, 3600.0, 5200.0],
    );
    let hf_high = band_power(
        &sig_high[200..6000],
        f64::from(TEST_SR),
        &[2400.0, 3600.0, 5200.0],
    );
    assert!(body_power > 1e-4);
    assert!(hf_high > hf_low * 3.0);
}

#[test]
fn metallic_hats_and_crash_show_hf_dominance_and_distinct_decays() {
    let closed = render_single_hit(
        DrumVoiceParams::default_for_model(DrumVoiceModel::ClosedHatFm),
        24_000,
    );
    let open = render_single_hit(
        DrumVoiceParams::default_for_model(DrumVoiceModel::OpenHatFm),
        24_000,
    );
    let crash = render_single_hit(
        DrumVoiceParams::default_for_model(DrumVoiceModel::CrashCymbalFm),
        36_000,
    );

    for sig in [&closed, &open, &crash] {
        let low = band_power(&sig[0..4096], f64::from(TEST_SR), &[100.0, 200.0, 320.0]);
        let high = band_power(
            &sig[0..4096],
            f64::from(TEST_SR),
            &[5500.0, 7500.0, 9500.0, 11_500.0],
        );
        assert!(high > low * 10.0);
    }

    assert!(rms(&open[7200..12_000]) > rms(&closed[7200..12_000]) * 5.0);
    assert!(rms(&crash[16_800..24_000]) > rms(&open[16_800..24_000]) * 2.0);
}

#[test]
fn tom_analog_sweeps_downward_into_mid_low_fundamental() {
    let sig = render_single_hit(
        DrumVoiceParams::default_for_model(DrumVoiceModel::TomAnalog),
        16_000,
    );
    let early_high = band_power(&sig[0..1200], f64::from(TEST_SR), &[210.0, 240.0, 270.0]);
    let late_base = band_power(
        &sig[3000..10_000],
        f64::from(TEST_SR),
        &[128.0, 135.0, 142.0],
    );
    let late_high = band_power(
        &sig[3000..10_000],
        f64::from(TEST_SR),
        &[240.0, 280.0, 320.0],
    );
    assert!(early_high > 1e-4);
    assert!(late_base > late_high * 5.0);
}

#[test]
fn hand_clap_exhibits_multi_burst_transients_and_midband_focus() {
    let sig = render_single_hit(
        DrumVoiceParams::default_for_model(DrumVoiceModel::HandClapAnalog),
        14_000,
    );
    let burst1 = rms(&sig[0..300]);
    let burst2 = rms(&sig[520..820]);
    let burst3 = rms(&sig[1040..1340]);
    let tail = rms(&sig[2000..6000]);
    assert!(burst1 > 0.02);
    assert!(burst2 > 0.02);
    assert!(burst3 > 0.02);
    assert!(tail > 0.01);

    let mid = band_power(&sig[0..4096], f64::from(TEST_SR), &[1050.0, 1250.0, 1450.0]);
    let sub = band_power(&sig[0..4096], f64::from(TEST_SR), &[80.0, 120.0, 160.0]);
    assert!(mid > sub * 10.0);
}

#[test]
fn cowbell_808_exhibits_540_and_800_hz_dual_spectral_peaks() {
    let sig = render_single_hit(
        DrumVoiceParams::default_for_model(DrumVoiceModel::Cowbell808),
        14_000,
    );
    let p_540 = goertzel_power(&sig[0..8192], f64::from(TEST_SR), 540.0);
    let p_800 = goertzel_power(&sig[0..8192], f64::from(TEST_SR), 800.0);
    let p_off_low = goertzel_power(&sig[0..8192], f64::from(TEST_SR), 300.0);
    let p_off_mid = goertzel_power(&sig[0..8192], f64::from(TEST_SR), 670.0);
    assert!(p_540 > p_off_low * 10.0);
    assert!(p_540 > p_off_mid * 8.0);
    assert!(p_800 > p_off_mid * 4.0);
}

#[test]
fn rt_256_blocks_zero_heap_allocations_under_assert_no_alloc() {
    let mut engine = DrumSynthKitEngine::new(TEST_SR, RenderSeed::new(0xBEEF_5492));
    for (idx, &model) in DrumVoiceModel::ALL.iter().enumerate() {
        engine.set_pad_params(idx as u8, DrumVoiceParams::default_for_model(model));
    }

    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    let (all_finite, energy_acc, peak_seen) = assert_no_alloc(|| {
        let mut finite = true;
        let mut energy = 0.0_f64;
        let mut max_peak = 0.0_f32;

        for block in 0..256_usize {
            let pad = (block % DrumVoiceModel::ALL.len()) as u8;
            if block % 2 == 0 {
                engine.trigger_pad(pad, 0.85, (block * 7) % BLOCK_FRAMES);
            }
            if block % 5 == 0 {
                engine.choke_group(1, (block * 11) % BLOCK_FRAMES);
            }
            engine.process_block(&mut out_l, &mut out_r);
            for i in 0..BLOCK_FRAMES {
                let l = out_l[i];
                let r = out_r[i];
                if !l.is_finite() || !r.is_finite() {
                    finite = false;
                }
                energy += f64::from(l) * f64::from(l) + f64::from(r) * f64::from(r);
            }
            let snap = engine.meter_snapshot();
            if snap.master_peak_left > max_peak {
                max_peak = snap.master_peak_left;
            }
        }
        (finite, energy, max_peak)
    });

    assert!(all_finite);
    assert!(energy_acc > 1.0);
    assert!(peak_seen > 0.05);
}

#[test]
fn rt_block_render_matches_offline_render_within_1e_6() {
    let total_frames = BLOCK_FRAMES * 64;
    let seed = RenderSeed::new(0x1234_5678_9ABC_DEF0);

    let events = [
        DrumSynthTriggerEvent::trigger(0, 0, 1.0),
        DrumSynthTriggerEvent::trigger(19, 4, 0.9),
        DrumSynthTriggerEvent::trigger(311, 2, 0.82),
        DrumSynthTriggerEvent::choke(517, 1),
        DrumSynthTriggerEvent::trigger(520, 3, 0.78),
        DrumSynthTriggerEvent::trigger(1024, 1, 0.95),
        DrumSynthTriggerEvent::trigger(1433, 7, 0.88),
        DrumSynthTriggerEvent::trigger(2100, 8, 0.84),
        DrumSynthTriggerEvent::trigger(2800, 6, 0.9),
        DrumSynthTriggerEvent::trigger(3500, 5, 0.75),
        DrumSynthTriggerEvent::trigger(4100, 4, 0.92),
        DrumSynthTriggerEvent::trigger(4450, 3, 0.85),
    ];

    let mut offline_engine = DrumSynthKitEngine::new(TEST_SR, seed);
    let mut rt_engine = DrumSynthKitEngine::new(TEST_SR, seed);
    for (idx, &model) in DrumVoiceModel::ALL.iter().enumerate() {
        let params = DrumVoiceParams::default_for_model(model);
        offline_engine.set_pad_params(idx as u8, params);
        rt_engine.set_pad_params(idx as u8, params);
    }

    let mut off_l = vec![0.0_f32; total_frames];
    let mut off_r = vec![0.0_f32; total_frames];
    offline_engine.render_offline(&events, total_frames, &mut off_l, &mut off_r);

    let mut rt_l = vec![0.0_f32; total_frames];
    let mut rt_r = vec![0.0_f32; total_frames];
    let mut cursor = 0;
    while cursor < total_frames {
        let end = (cursor + BLOCK_FRAMES).min(total_frames);
        for ev in &events {
            if ev.sample_frame >= cursor && ev.sample_frame < end {
                let offset = ev.sample_frame - cursor;
                match ev.kind {
                    super::DrumSynthEventKind::TriggerPad {
                        pad_index,
                        velocity,
                    } => rt_engine.trigger_pad(pad_index, velocity, offset),
                    super::DrumSynthEventKind::ChokeGroup { group_id } => {
                        rt_engine.choke_group(group_id, offset);
                    }
                }
            }
        }
        rt_engine.process_block(&mut rt_l[cursor..end], &mut rt_r[cursor..end]);
        cursor = end;
    }

    let mut max_abs_diff = 0.0_f32;
    for i in 0..total_frames {
        let dl = (off_l[i] - rt_l[i]).abs();
        let dr = (off_r[i] - rt_r[i]).abs();
        max_abs_diff = max_abs_diff.max(dl).max(dr);
    }
    assert!(max_abs_diff <= 1e-6);
}

#[test]
fn choke_3ms_hann_fade_eliminates_clicks_and_silences_voice() {
    let mut gate = ZeroClickChokeGate::new(TEST_SR, 3.0);
    assert_eq!(gate.fade_frames(), 144);
    assert!((gate.next_gain() - 1.0).abs() < 1e-12);

    gate.trigger_choke();
    let mut prev = 1.0_f64;
    let mut max_step = 0.0_f64;
    for _ in 0..160 {
        let g = gate.next_gain();
        max_step = max_step.max((g - prev).abs());
        assert!(g <= prev + 1e-12);
        prev = g;
    }
    assert!(gate.is_finished());
    assert_eq!(prev, 0.0);
    assert!(max_step < 0.02);

    let mut engine = DrumSynthKitEngine::new(TEST_SR, RenderSeed::new(0xC40E_0003));
    let mut kick_choke = DrumVoiceParams::default_for_model(DrumVoiceModel::Kick808);
    kick_choke.choke_group = 2;
    kick_choke.decay_ms = 900.0;
    kick_choke.gain_linear = 0.85;
    engine.set_pad_params(0, kick_choke);

    let total_frames = 6000;
    let choke_frame = 2000;
    let mut left = vec![0.0_f32; total_frames];
    let mut right = vec![0.0_f32; total_frames];
    let events = [
        DrumSynthTriggerEvent::trigger(0, 0, 1.0),
        DrumSynthTriggerEvent::choke(choke_frame, 2),
    ];
    engine.render_offline(&events, total_frames, &mut left, &mut right);

    let mut max_choke_delta = 0.0_f32;
    for i in choke_frame..(choke_frame + 220) {
        let delta = (left[i] - left[i - 1]).abs();
        max_choke_delta = max_choke_delta.max(delta);
    }
    assert!(max_choke_delta < 0.02);
    assert!(rms(&left[(choke_frame + 220)..total_frames]) < 1e-6);
}

#[test]
fn pad_transient_shaper_and_parameter_sanitization_are_stable() {
    let mut shaper_neutral = PadTransientShaper::new(TEST_SR);
    let mut shaper_boost = PadTransientShaper::new(TEST_SR);
    let mut neutral_peak = 0.0_f64;
    let mut boost_peak = 0.0_f64;
    for i in 0..400 {
        let x = if i < 80 {
            (i as f64 / 80.0) * 0.8
        } else {
            0.8 * (-(i - 80) as f64 / 120.0).exp()
        };
        let y_n = shaper_neutral.process_sample(x, 0.0, 0.0);
        let y_b = shaper_boost.process_sample(x, 0.9, 0.0);
        neutral_peak = neutral_peak.max(y_n.abs());
        boost_peak = boost_peak.max(y_b.abs());
    }
    assert!(boost_peak > neutral_peak * 1.15);

    let mut engine = DrumSynthKitEngine::new(f32::NAN, RenderSeed::new(42));
    let mut dirty = DrumVoiceParams::default_for_model(DrumVoiceModel::Kick808);
    dirty.decay_ms = f32::NAN;
    dirty.tone_hz = f32::INFINITY;
    dirty.drive = f32::NEG_INFINITY;
    dirty.pan = 99.0;
    dirty.gain_linear = f32::NAN;
    engine.set_pad_params(0, dirty);
    engine.trigger_pad(0, 1.0, 0);
    let mut l = [0.0_f32; BLOCK_FRAMES];
    let mut r = [0.0_f32; BLOCK_FRAMES];
    engine.process_block(&mut l, &mut r);
    assert!(l.iter().all(|x| x.is_finite()));
    assert!(r.iter().all(|x| x.is_finite()));
}
