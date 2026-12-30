use std::collections::BTreeSet;
use std::f32::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use crate::BLOCK_FRAMES;

use super::{
    ChannelVocoderTalkboxDsp, DspCarrierSource, DspSibilanceMode, DspVocoderMode, DspVocoderParams,
    VOCODER_DSP_LPC_ENVELOPE_BINS, VOCODER_DSP_MAX_BANDS, VOCODER_DSP_MAX_CARRIER_VOICES,
    VocoderMeterSnapshot,
};

const TEST_SAMPLE_RATE: f32 = 48_000.0;

fn next_prng(state: &mut u64) -> f32 {
    let mut x = *state;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *state = x;
    let v = x.wrapping_mul(0x2545_F491_4F6C_DD1D);
    let unit = ((v >> 40) as f32) / ((1u32 << 24) as f32);
    unit * 2.0 - 1.0
}

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f32 = samples.iter().map(|s| s * s).sum();
    (sum_sq / samples.len() as f32).sqrt()
}

fn stereo_rms(left: &[f32], right: &[f32]) -> f32 {
    let n = left.len().min(right.len());
    if n == 0 {
        return 0.0;
    }
    let sum_sq: f32 = left[..n]
        .iter()
        .zip(right[..n].iter())
        .map(|(l, r)| 0.5 * (l * l + r * r))
        .sum();
    (sum_sq / n as f32).sqrt()
}

fn to_db(linear: f32) -> f32 {
    20.0 * linear.max(1e-12).log10()
}

fn assert_clean_audio(left: &[f32], right: &[f32], label: &str) {
    for (idx, (&l, &r)) in left.iter().zip(right.iter()).enumerate() {
        assert!(l.is_finite(), "{label}: left[{idx}] is not finite: {l}");
        assert!(!l.is_subnormal(), "{label}: left[{idx}] is subnormal: {l}");
        assert!(r.is_finite(), "{label}: right[{idx}] is not finite: {r}");
        assert!(!r.is_subnormal(), "{label}: right[{idx}] is subnormal: {r}");
    }
}

fn assert_clean_snapshot(snapshot: &VocoderMeterSnapshot, label: &str) {
    assert_eq!(
        snapshot.lpc_envelope_db.len(),
        VOCODER_DSP_LPC_ENVELOPE_BINS
    );
    for (idx, &v) in snapshot.lpc_envelope_db.iter().enumerate() {
        assert!(
            v.is_finite(),
            "{label}: lpc_envelope_db[{idx}] is not finite: {v}"
        );
    }
    for (idx, &v) in snapshot.formant_peaks_hz.iter().enumerate() {
        assert!(
            v.is_finite(),
            "{label}: formant_peaks_hz[{idx}] is not finite: {v}"
        );
    }
    assert!(
        snapshot.sibilance_activity.is_finite(),
        "{label}: sibilance_activity is not finite"
    );
}

fn make_sine(frames: usize, sample_rate: f32, freq_hz: f32, amp: f32) -> Vec<f32> {
    (0..frames)
        .map(|i| amp * (TAU * freq_hz * (i as f32) / sample_rate).sin())
        .collect()
}

fn make_speech_like(frames: usize, sample_rate: f32) -> Vec<f32> {
    (0..frames)
        .map(|i| {
            let t = i as f32 / sample_rate;
            0.35 * (TAU * 300.0 * t).sin()
                + 0.35 * (TAU * 1_000.0 * t).sin()
                + 0.30 * (TAU * 2_500.0 * t).sin()
        })
        .collect()
}

fn make_noise(frames: usize, seed: u64, amp: f32) -> Vec<f32> {
    let mut state = seed;
    (0..frames).map(|_| amp * next_prng(&mut state)).collect()
}

fn highpass_energy(samples: &[f32], sample_rate: f32, cutoff_hz: f32) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let rc = 1.0 / (TAU * cutoff_hz);
    let dt = 1.0 / sample_rate;
    let alpha = rc / (rc + dt);
    let mut prev_x = 0.0_f32;
    let mut prev_y = 0.0_f32;
    let mut sum_sq = 0.0_f32;
    for &x in samples {
        let y = alpha * (prev_y + x - prev_x);
        prev_x = x;
        prev_y = y;
        sum_sq += y * y;
    }
    (sum_sq / samples.len() as f32).sqrt()
}

#[test]
fn process_block_zero_heap_alloc() {
    let mut dsp = ChannelVocoderTalkboxDsp::new(TEST_SAMPLE_RATE);
    let modes = [
        DspVocoderMode::AnalogFilterBank,
        DspVocoderMode::ModernErbBank,
        DspVocoderMode::LpcTalkbox,
        DspVocoderMode::SpectralCrossSynth,
    ];
    let sib_modes = [
        DspSibilanceMode::NoiseInjection,
        DspSibilanceMode::HighPassDryBypass,
    ];
    let chord_notes: [u8; VOCODER_DSP_MAX_CARRIER_VOICES] = [48, 52, 55, 59, 60, 64, 67, 71];
    for &note in &chord_notes {
        dsp.note_on(note, 0.8);
    }

    let mod_block = make_speech_like(BLOCK_FRAMES, TEST_SAMPLE_RATE);
    let ext_block = make_noise(BLOCK_FRAMES, 0x1234_5678_9ABC_DEF0, 0.5);
    let mut out_l = vec![0.0_f32; BLOCK_FRAMES];
    let mut out_r = vec![0.0_f32; BLOCK_FRAMES];
    let mut params = DspVocoderParams {
        active_bands: VOCODER_DSP_MAX_BANDS,
        lpc_order: 16,
        carrier_source: DspCarrierSource::PolySaw,
        ..DspVocoderParams::default()
    };
    let mut last_snapshot = dsp.meter_snapshot();

    assert_no_alloc(|| {
        for block_idx in 0..512usize {
            params.mode = modes[block_idx % modes.len()];
            params.sibilance_mode = sib_modes[(block_idx / 4) % sib_modes.len()];
            dsp.update_params(&params);
            dsp.process_block(
                &mod_block, &mod_block, &ext_block, &ext_block, &mut out_l, &mut out_r,
            );
            last_snapshot = dsp.meter_snapshot();
        }
    });

    assert_clean_audio(&out_l, &out_r, "process_block_zero_heap_alloc");
    assert_clean_snapshot(&last_snapshot, "process_block_zero_heap_alloc");
}

#[test]
fn rt_vs_offline_max_abs_diff_le_1e6() {
    let modes = [
        DspVocoderMode::AnalogFilterBank,
        DspVocoderMode::ModernErbBank,
        DspVocoderMode::LpcTalkbox,
        DspVocoderMode::SpectralCrossSynth,
    ];
    let total_frames = 4096usize;
    let schedule = [17usize, 64, 128, 256];
    let mod_in = make_speech_like(total_frames, TEST_SAMPLE_RATE);
    let ext_in = make_noise(total_frames, 0xDEAD_BEEF_CAFE_BABE, 0.6);

    for mode in modes {
        let mut rt = ChannelVocoderTalkboxDsp::new(TEST_SAMPLE_RATE);
        let mut offline = ChannelVocoderTalkboxDsp::new(TEST_SAMPLE_RATE);
        let params = DspVocoderParams {
            mode,
            active_bands: 16,
            lpc_order: 16,
            carrier_source: DspCarrierSource::ExternalSidechain,
            sibilance_mode: DspSibilanceMode::NoiseInjection,
            dry_wet_mix: 1.0,
            ..DspVocoderParams::default()
        };
        rt.update_params(&params);
        offline.update_params(&params);

        let mut rt_l = vec![0.0_f32; total_frames];
        let mut rt_r = vec![0.0_f32; total_frames];
        let mut off_l = vec![0.0_f32; total_frames];
        let mut off_r = vec![0.0_f32; total_frames];

        let mut pos = 0usize;
        let mut sched_idx = 0usize;
        while pos < total_frames {
            let chunk = schedule[sched_idx % schedule.len()].min(total_frames - pos);
            rt.process_block(
                &mod_in[pos..pos + chunk],
                &mod_in[pos..pos + chunk],
                &ext_in[pos..pos + chunk],
                &ext_in[pos..pos + chunk],
                &mut rt_l[pos..pos + chunk],
                &mut rt_r[pos..pos + chunk],
            );
            pos += chunk;
            sched_idx += 1;
        }

        for i in 0..total_frames {
            offline.process_block(
                &mod_in[i..i + 1],
                &mod_in[i..i + 1],
                &ext_in[i..i + 1],
                &ext_in[i..i + 1],
                &mut off_l[i..i + 1],
                &mut off_r[i..i + 1],
            );
        }

        let mut max_diff = 0.0_f32;
        for i in 0..total_frames {
            max_diff = max_diff.max((rt_l[i] - off_l[i]).abs());
            max_diff = max_diff.max((rt_r[i] - off_r[i]).abs());
        }
        assert!(
            max_diff <= 1e-6,
            "mode {mode:?}: max_abs_diff {max_diff} exceeded 1e-6"
        );
    }
}

#[test]
fn channel_vocoder_modulator_gates_carrier_energy() {
    let frames = 8192usize;
    let silence = vec![0.0_f32; frames];
    let active_mod = make_speech_like(frames, TEST_SAMPLE_RATE);
    let ext_carrier = make_noise(frames, 0x0F0F_F0F0_1234_5678, 0.7);
    let params = DspVocoderParams {
        mode: DspVocoderMode::AnalogFilterBank,
        active_bands: 32,
        carrier_source: DspCarrierSource::ExternalSidechain,
        sibilance_mode: DspSibilanceMode::Off,
        dry_wet_mix: 1.0,
        freeze_enabled: false,
        ..DspVocoderParams::default()
    };

    let mut dsp_silent = ChannelVocoderTalkboxDsp::new(TEST_SAMPLE_RATE);
    dsp_silent.update_params(&params);
    let mut sil_l = vec![0.0_f32; frames];
    let mut sil_r = vec![0.0_f32; frames];
    for pos in (0..frames).step_by(BLOCK_FRAMES) {
        let end = (pos + BLOCK_FRAMES).min(frames);
        dsp_silent.process_block(
            &silence[pos..end],
            &silence[pos..end],
            &ext_carrier[pos..end],
            &ext_carrier[pos..end],
            &mut sil_l[pos..end],
            &mut sil_r[pos..end],
        );
    }
    let silent_rms = stereo_rms(&sil_l[4096..], &sil_r[4096..]);

    let mut dsp_active = ChannelVocoderTalkboxDsp::new(TEST_SAMPLE_RATE);
    dsp_active.update_params(&params);
    let mut act_l = vec![0.0_f32; frames];
    let mut act_r = vec![0.0_f32; frames];
    for pos in (0..frames).step_by(BLOCK_FRAMES) {
        let end = (pos + BLOCK_FRAMES).min(frames);
        dsp_active.process_block(
            &active_mod[pos..end],
            &active_mod[pos..end],
            &ext_carrier[pos..end],
            &ext_carrier[pos..end],
            &mut act_l[pos..end],
            &mut act_r[pos..end],
        );
    }
    let active_rms = stereo_rms(&act_l[4096..], &act_r[4096..]);
    let gate_db = to_db(active_rms) - to_db(silent_rms);
    assert!(
        gate_db >= 30.0,
        "expected active modulator >= 30 dB above silent, got {gate_db:.2} dB (active={active_rms}, silent={silent_rms})"
    );

    let mut freeze_params = params;
    freeze_params.freeze_enabled = true;
    dsp_active.update_params(&freeze_params);
    let mut frz_l = vec![0.0_f32; frames];
    let mut frz_r = vec![0.0_f32; frames];
    for pos in (0..frames).step_by(BLOCK_FRAMES) {
        let end = (pos + BLOCK_FRAMES).min(frames);
        dsp_active.process_block(
            &silence[pos..end],
            &silence[pos..end],
            &ext_carrier[pos..end],
            &ext_carrier[pos..end],
            &mut frz_l[pos..end],
            &mut frz_r[pos..end],
        );
    }
    let frozen_rms = stereo_rms(&frz_l[4096..], &frz_r[4096..]);
    let freeze_drop_db = to_db(active_rms) - to_db(frozen_rms);
    let freeze_vs_silence_db = to_db(frozen_rms) - to_db(silent_rms);
    assert!(
        freeze_drop_db <= 6.0,
        "expected frozen RMS within 6 dB of active, dropped {freeze_drop_db:.2} dB"
    );
    assert!(
        freeze_vs_silence_db >= 24.0,
        "expected frozen RMS >= 24 dB above unfrozen silence, got {freeze_vs_silence_db:.2} dB"
    );
}

#[test]
fn lpc_talkbox_strictly_stable_under_impulse_and_noise() {
    let total_frames = 16_384usize;
    let mut prng_state = 0xCAFE_F00D_1357_2468_u64;
    let mod_in: Vec<f32> = (0..total_frames)
        .map(|i| {
            let impulse = if i % 240 == 0 { 1.0 } else { 0.0 };
            (impulse + 0.5 * next_prng(&mut prng_state)).clamp(-1.0, 1.0)
        })
        .collect();
    let ext_in = make_noise(total_frames, 0x9988_7766_5544_3322, 0.7);
    let mut out_l = vec![0.0_f32; total_frames];
    let mut out_r = vec![0.0_f32; total_frames];

    let mut dsp = ChannelVocoderTalkboxDsp::new(TEST_SAMPLE_RATE);
    let params = DspVocoderParams {
        mode: DspVocoderMode::LpcTalkbox,
        lpc_order: 16,
        carrier_source: DspCarrierSource::ExternalSidechain,
        sibilance_mode: DspSibilanceMode::Off,
        dry_wet_mix: 1.0,
        ..DspVocoderParams::default()
    };
    dsp.update_params(&params);

    for pos in (0..total_frames).step_by(BLOCK_FRAMES) {
        let end = (pos + BLOCK_FRAMES).min(total_frames);
        dsp.process_block(
            &mod_in[pos..end],
            &mod_in[pos..end],
            &ext_in[pos..end],
            &ext_in[pos..end],
            &mut out_l[pos..end],
            &mut out_r[pos..end],
        );
    }

    assert_clean_audio(&out_l, &out_r, "lpc_talkbox_strictly_stable");
    for (idx, (&l, &r)) in out_l.iter().zip(out_r.iter()).enumerate() {
        assert!(
            l.abs() <= 4.0,
            "lpc_talkbox left[{idx}] exceeded bound 4.0: {l}"
        );
        assert!(
            r.abs() <= 4.0,
            "lpc_talkbox right[{idx}] exceeded bound 4.0: {r}"
        );
    }
    let snapshot = dsp.meter_snapshot();
    assert_clean_snapshot(&snapshot, "lpc_talkbox_strictly_stable");
}

#[test]
fn sibilance_guard_boosts_high_freq_clarity() {
    let frames = 4096usize;
    let voiced_mod = make_sine(frames, TEST_SAMPLE_RATE, 200.0, 0.7);
    let burst_sine = make_sine(frames, TEST_SAMPLE_RATE, 6_500.0, 0.6);
    let burst_noise = make_noise(frames, 0xABCD_EF01_2345_6789, 0.35);
    let sibilance_mod: Vec<f32> = burst_sine
        .iter()
        .zip(burst_noise.iter())
        .map(|(s, n)| (s + n).clamp(-1.0, 1.0))
        .collect();
    let silent_ext = vec![0.0_f32; frames];

    let run_mode = |mode: DspSibilanceMode, mod_in: &[f32]| -> (f32, f32) {
        let mut dsp = ChannelVocoderTalkboxDsp::new(TEST_SAMPLE_RATE);
        dsp.note_on(36, 0.7);
        let params = DspVocoderParams {
            mode: DspVocoderMode::AnalogFilterBank,
            active_bands: 16,
            carrier_source: DspCarrierSource::PolySaw,
            sibilance_mode: mode,
            dry_wet_mix: 1.0,
            ..DspVocoderParams::default()
        };
        dsp.update_params(&params);
        let mut out_l = vec![0.0_f32; frames];
        let mut out_r = vec![0.0_f32; frames];
        for pos in (0..frames).step_by(BLOCK_FRAMES) {
            let end = (pos + BLOCK_FRAMES).min(frames);
            dsp.process_block(
                &mod_in[pos..end],
                &mod_in[pos..end],
                &silent_ext[pos..end],
                &silent_ext[pos..end],
                &mut out_l[pos..end],
                &mut out_r[pos..end],
            );
        }
        assert_clean_audio(&out_l, &out_r, "sibilance_guard");
        let hp = highpass_energy(&out_l[1024..], TEST_SAMPLE_RATE, 4_000.0);
        let activity = dsp.meter_snapshot().sibilance_activity;
        (hp, activity)
    };

    let (_voiced_hp, voiced_activity) = run_mode(DspSibilanceMode::NoiseInjection, &voiced_mod);
    let (off_hp, _off_activity) = run_mode(DspSibilanceMode::Off, &sibilance_mod);
    let (noise_hp, burst_activity) = run_mode(DspSibilanceMode::NoiseInjection, &sibilance_mod);
    let (bypass_hp, _bypass_activity) =
        run_mode(DspSibilanceMode::HighPassDryBypass, &sibilance_mod);

    assert!(
        burst_activity > 0.25,
        "expected sibilance_activity > 0.25 during 6.5 kHz burst, got {burst_activity}"
    );
    assert!(
        burst_activity > voiced_activity,
        "expected burst activity ({burst_activity}) > voiced activity ({voiced_activity})"
    );
    assert!(
        noise_hp > off_hp * 1.5,
        "expected NoiseInjection HF energy ({noise_hp}) significantly above Off ({off_hp})"
    );
    assert!(
        bypass_hp > off_hp * 1.5,
        "expected HighPassDryBypass HF energy ({bypass_hp}) significantly above Off ({off_hp})"
    );
}

#[test]
fn nan_inf_denormal_immunity() {
    let modes = [DspVocoderMode::AnalogFilterBank, DspVocoderMode::LpcTalkbox];
    let poison_values = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1e-38_f32,
        -1e-38_f32,
    ];
    let poison_frames = BLOCK_FRAMES * 4;
    let silence_frames = 2048usize;
    let recovery_frames = 4096usize;

    let mut poison_mod = vec![0.0_f32; poison_frames];
    let mut poison_ext = vec![0.0_f32; poison_frames];
    for i in 0..poison_frames {
        poison_mod[i] = poison_values[i % poison_values.len()];
        poison_ext[i] = poison_values[(i + 2) % poison_values.len()];
    }
    let silence = vec![0.0_f32; silence_frames];
    let active_mod = make_speech_like(recovery_frames, TEST_SAMPLE_RATE);
    let active_ext = make_noise(recovery_frames, 0x1122_3344_5566_7788, 0.7);

    for mode in modes {
        let mut dsp = ChannelVocoderTalkboxDsp::new(TEST_SAMPLE_RATE);
        let params = DspVocoderParams {
            mode,
            active_bands: 16,
            lpc_order: 16,
            carrier_source: DspCarrierSource::ExternalSidechain,
            dry_wet_mix: 1.0,
            ..DspVocoderParams::default()
        };
        dsp.update_params(&params);

        let mut out_l = vec![0.0_f32; poison_frames];
        let mut out_r = vec![0.0_f32; poison_frames];
        for pos in (0..poison_frames).step_by(BLOCK_FRAMES) {
            let end = (pos + BLOCK_FRAMES).min(poison_frames);
            dsp.process_block(
                &poison_mod[pos..end],
                &poison_mod[pos..end],
                &poison_ext[pos..end],
                &poison_ext[pos..end],
                &mut out_l[pos..end],
                &mut out_r[pos..end],
            );
        }
        assert_clean_audio(&out_l, &out_r, "nan_inf_denormal_poison");

        let mut sil_l = vec![0.0_f32; silence_frames];
        let mut sil_r = vec![0.0_f32; silence_frames];
        for pos in (0..silence_frames).step_by(BLOCK_FRAMES) {
            let end = (pos + BLOCK_FRAMES).min(silence_frames);
            dsp.process_block(
                &silence[pos..end],
                &silence[pos..end],
                &silence[pos..end],
                &silence[pos..end],
                &mut sil_l[pos..end],
                &mut sil_r[pos..end],
            );
        }
        assert_clean_audio(&sil_l, &sil_r, "nan_inf_denormal_silence");

        let mut rec_l = vec![0.0_f32; recovery_frames];
        let mut rec_r = vec![0.0_f32; recovery_frames];
        for pos in (0..recovery_frames).step_by(BLOCK_FRAMES) {
            let end = (pos + BLOCK_FRAMES).min(recovery_frames);
            dsp.process_block(
                &active_mod[pos..end],
                &active_mod[pos..end],
                &active_ext[pos..end],
                &active_ext[pos..end],
                &mut rec_l[pos..end],
                &mut rec_r[pos..end],
            );
        }
        assert_clean_audio(&rec_l, &rec_r, "nan_inf_denormal_recovery");
        let rec_rms = stereo_rms(&rec_l[2048..], &rec_r[2048..]);
        assert!(
            rec_rms > 0.01,
            "mode {mode:?}: expected recovery RMS > 0.01, got {rec_rms}"
        );
    }
}

#[test]
fn carrier_poly_voices_and_external_sidechain_routing() {
    let sources = [
        DspCarrierSource::PolySaw,
        DspCarrierSource::PolyPulsePwm,
        DspCarrierSource::SuperSaw,
        DspCarrierSource::ChoirNoise,
    ];
    let notes: [u8; VOCODER_DSP_MAX_CARRIER_VOICES] = [48, 52, 55, 59, 60, 64, 67, 71];
    let frames = 2048usize;
    let mod_in = make_speech_like(frames, TEST_SAMPLE_RATE);
    let silent_ext = vec![0.0_f32; frames];

    for source in sources {
        let mut dsp = ChannelVocoderTalkboxDsp::new(TEST_SAMPLE_RATE);
        let mut params = DspVocoderParams {
            mode: DspVocoderMode::AnalogFilterBank,
            active_bands: 16,
            carrier_source: source,
            carrier_chord_hold: true,
            dry_wet_mix: 1.0,
            ..DspVocoderParams::default()
        };
        dsp.update_params(&params);

        for &note in &notes {
            dsp.note_on(note, 0.8);
        }

        let mut out_l = vec![0.0_f32; frames];
        let mut out_r = vec![0.0_f32; frames];
        for pos in (0..frames).step_by(BLOCK_FRAMES) {
            let end = (pos + BLOCK_FRAMES).min(frames);
            dsp.process_block(
                &mod_in[pos..end],
                &mod_in[pos..end],
                &silent_ext[pos..end],
                &silent_ext[pos..end],
                &mut out_l[pos..end],
                &mut out_r[pos..end],
            );
        }
        assert_eq!(dsp.meter_snapshot().active_carrier_voices, 8);
        assert!(stereo_rms(&out_l[512..], &out_r[512..]) > 0.001);

        for &note in &notes {
            dsp.note_off(note);
        }
        for pos in (0..BLOCK_FRAMES * 4).step_by(BLOCK_FRAMES) {
            let end = (pos + BLOCK_FRAMES).min(frames);
            dsp.process_block(
                &mod_in[pos..end],
                &mod_in[pos..end],
                &silent_ext[pos..end],
                &silent_ext[pos..end],
                &mut out_l[pos..end],
                &mut out_r[pos..end],
            );
        }
        assert_eq!(dsp.meter_snapshot().active_carrier_voices, 8);

        params.carrier_chord_hold = false;
        dsp.update_params(&params);
        for &note in &notes {
            dsp.note_off(note);
        }
        let release_frames = 48_000usize;
        let mod_rel = make_speech_like(BLOCK_FRAMES, TEST_SAMPLE_RATE);
        let ext_rel = vec![0.0_f32; BLOCK_FRAMES];
        let mut rel_l = vec![0.0_f32; BLOCK_FRAMES];
        let mut rel_r = vec![0.0_f32; BLOCK_FRAMES];
        for _ in (0..release_frames).step_by(BLOCK_FRAMES) {
            dsp.process_block(
                &mod_rel, &mod_rel, &ext_rel, &ext_rel, &mut rel_l, &mut rel_r,
            );
        }
        assert_eq!(dsp.meter_snapshot().active_carrier_voices, 0);
    }

    let mut ext_dsp = ChannelVocoderTalkboxDsp::new(TEST_SAMPLE_RATE);
    let ext_params = DspVocoderParams {
        mode: DspVocoderMode::AnalogFilterBank,
        active_bands: 16,
        carrier_source: DspCarrierSource::ExternalSidechain,
        sibilance_mode: DspSibilanceMode::Off,
        dry_wet_mix: 1.0,
        ..DspVocoderParams::default()
    };
    ext_dsp.update_params(&ext_params);

    let mut out_l = vec![0.0_f32; frames];
    let mut out_r = vec![0.0_f32; frames];
    for pos in (0..frames).step_by(BLOCK_FRAMES) {
        let end = (pos + BLOCK_FRAMES).min(frames);
        ext_dsp.process_block(
            &mod_in[pos..end],
            &mod_in[pos..end],
            &silent_ext[pos..end],
            &silent_ext[pos..end],
            &mut out_l[pos..end],
            &mut out_r[pos..end],
        );
    }
    assert!(stereo_rms(&out_l[512..], &out_r[512..]) < 1e-4);

    let active_ext = make_noise(frames, 0x7777_8888_9999_AAAA, 0.7);
    for pos in (0..frames).step_by(BLOCK_FRAMES) {
        let end = (pos + BLOCK_FRAMES).min(frames);
        ext_dsp.process_block(
            &mod_in[pos..end],
            &mod_in[pos..end],
            &active_ext[pos..end],
            &active_ext[pos..end],
            &mut out_l[pos..end],
            &mut out_r[pos..end],
        );
    }
    assert!(stereo_rms(&out_l[512..], &out_r[512..]) > 0.01);
}

#[test]
fn meter_snapshot_and_band_controls() {
    let frames = 4096usize;
    let mod_in = make_speech_like(frames, TEST_SAMPLE_RATE);
    let ext_in = make_noise(frames, 0x2468_ACE0_1357_9BDF, 0.7);

    let run_with_params =
        |params: &DspVocoderParams| -> (Vec<f32>, Vec<f32>, VocoderMeterSnapshot) {
            let mut dsp = ChannelVocoderTalkboxDsp::new(TEST_SAMPLE_RATE);
            dsp.update_params(params);
            let mut out_l = vec![0.0_f32; frames];
            let mut out_r = vec![0.0_f32; frames];
            for pos in (0..frames).step_by(BLOCK_FRAMES) {
                let end = (pos + BLOCK_FRAMES).min(frames);
                dsp.process_block(
                    &mod_in[pos..end],
                    &mod_in[pos..end],
                    &ext_in[pos..end],
                    &ext_in[pos..end],
                    &mut out_l[pos..end],
                    &mut out_r[pos..end],
                );
            }
            let snap = dsp.meter_snapshot();
            assert_clean_audio(&out_l, &out_r, "meter_snapshot_and_band_controls");
            assert_clean_snapshot(&snap, "meter_snapshot_and_band_controls");
            (out_l, out_r, snap)
        };

    let base_params = DspVocoderParams {
        mode: DspVocoderMode::AnalogFilterBank,
        active_bands: 16,
        carrier_source: DspCarrierSource::ExternalSidechain,
        sibilance_mode: DspSibilanceMode::Off,
        dry_wet_mix: 1.0,
        ..DspVocoderParams::default()
    };
    let (base_l, base_r, _base_snap) = run_with_params(&base_params);
    let base_rms = stereo_rms(&base_l[1024..], &base_r[1024..]);
    assert!(base_rms > 0.01);

    let muted_params = DspVocoderParams {
        band_mute: [true; VOCODER_DSP_MAX_BANDS],
        ..base_params
    };
    let (muted_l, muted_r, _muted_snap) = run_with_params(&muted_params);
    assert!(stereo_rms(&muted_l[1024..], &muted_r[1024..]) < base_rms * 0.1);

    let pan_left_params = DspVocoderParams {
        band_pan: [-1.0; VOCODER_DSP_MAX_BANDS],
        ..base_params
    };
    let (pl_l, pl_r, _pl_snap) = run_with_params(&pan_left_params);
    assert!(rms(&pl_l[1024..]) > rms(&pl_r[1024..]) * 2.0);

    let pan_right_params = DspVocoderParams {
        band_pan: [1.0; VOCODER_DSP_MAX_BANDS],
        ..base_params
    };
    let (pr_l, pr_r, _pr_snap) = run_with_params(&pan_right_params);
    assert!(rms(&pr_r[1024..]) > rms(&pr_l[1024..]) * 2.0);

    let shifted_params = DspVocoderParams {
        formant_shift_semitones: 7.0,
        ..base_params
    };
    let (sh_l, sh_r, _sh_snap) = run_with_params(&shifted_params);
    assert!(stereo_rms(&sh_l[1024..], &sh_r[1024..]) > 0.001);

    let dry_params = DspVocoderParams {
        dry_wet_mix: 0.0,
        ..base_params
    };
    let (dry_l, dry_r, _dry_snap) = run_with_params(&dry_params);
    let mod_rms = rms(&mod_in[1024..]);
    let dry_rms = stereo_rms(&dry_l[1024..], &dry_r[1024..]);
    assert!(
        (dry_rms - mod_rms).abs() < 0.05,
        "expected dry_wet_mix=0.0 output RMS ({dry_rms}) close to modulator RMS ({mod_rms})"
    );
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/channel_vocoder_talkbox_dsp");
    let expected_files: BTreeSet<&str> = [
        "mod.rs",
        "svf_bank.rs",
        "lpc_talkbox.rs",
        "carrier_synth.rs",
        "sibilance_guard.rs",
        "engine.rs",
        "tests.rs",
    ]
    .into_iter()
    .collect();

    let forbidden_all = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("un", "safe"),
        concat!("ex", "tern "),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
    ];
    let forbidden_non_test = [
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
    ];

    let mut found_files = BTreeSet::new();
    let entries = fs::read_dir(&dir).expect("failed to read channel_vocoder_talkbox_dsp directory");
    for entry in entries {
        let entry = entry.expect("failed to read directory entry");
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .expect("invalid utf-8 filename")
            .to_owned();
        let content = fs::read_to_string(&path).expect("failed to read source file");

        for token in forbidden_all {
            assert!(!content.contains(token), "forbidden token found in {name}");
        }
        if name != "tests.rs" {
            for token in forbidden_non_test {
                assert!(
                    !content.contains(token),
                    "forbidden non-test token found in {name}"
                );
            }
        }
        found_files.insert(name);
    }

    for required in expected_files {
        assert!(
            found_files.contains(required),
            "missing expected module file: {required}"
        );
    }
}
