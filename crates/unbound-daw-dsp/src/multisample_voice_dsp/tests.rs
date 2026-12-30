use core::f64::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use super::*;
use crate::RenderSeed;

const SR: f64 = 48_000.0;

fn make_sine_bank(freq_hz: f64, frames: usize, sample_rate_hz: f64) -> Vec<f32> {
    (0..frames)
        .map(|i| ((i as f64) * TAU * freq_hz / sample_rate_hz).sin() as f32)
        .collect()
}

fn make_dc_bank(value: f32, frames: usize) -> Vec<f32> {
    vec![value; frames]
}

fn rms_db(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return -120.0;
    }
    let sum_sq: f64 = samples.iter().map(|&s| (s as f64) * (s as f64)).sum();
    let rms = (sum_sq / (samples.len() as f64)).sqrt();
    if rms <= 1e-12 {
        -240.0
    } else {
        20.0 * rms.log10()
    }
}

fn goertzel_mag(samples: &[f32], freq_hz: f64, sample_rate_hz: f64) -> f64 {
    let n = samples.len();
    if n == 0 {
        return 0.0;
    }
    let w = TAU * freq_hz / sample_rate_hz;
    let coeff = 2.0 * w.cos();
    let mut s1 = 0.0_f64;
    let mut s2 = 0.0_f64;
    for &x in samples {
        let s0 = (x as f64) + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    let power = s1 * s1 + s2 * s2 - coeff * s1 * s2;
    (power.max(0.0).sqrt()) * 2.0 / (n as f64)
}

fn base_loop_zone(frames: usize) -> RtZoneDescriptor {
    RtZoneDescriptor {
        sample_bank_index: 0,
        sample_rate_hz: 48_000,
        root_key: 60,
        low_key: 0,
        high_key: 127,
        low_vel: 1,
        high_vel: 127,
        rr_index: 0,
        rr_total: 1,
        keyswitch_group: 0,
        is_release_trigger: false,
        tune_cents: 0,
        gain_linear: 1.0,
        pan: 0.0,
        start_frame: 0,
        end_frame: frames,
        loop_enabled: true,
        loop_start: 256,
        loop_end: frames.saturating_sub(256),
        loop_crossfade: 64,
    }
}

#[test]
fn polyphony_64_voices_assert_no_alloc_and_voice_stealing() {
    let mut engine = MultisampleVoiceEngine::new(SR, RenderSeed::new(42))
        .ok()
        .unwrap();
    let bank = make_sine_bank(261.625_565, 8192, SR);
    let zone = base_loop_zone(bank.len());
    let loaded = engine.load_zones(&[zone]);
    assert!(loaded.is_ok());

    let cfg = VoiceEngineConfig {
        quality: ResampleQuality::BandLimitedSinc8Tap,
        play_mode: VoicePlayMode::Poly,
        glide_time_ms: 0.0,
        amp_env: AhdsrParams {
            attack_ms: 2.0,
            hold_ms: 5.0,
            decay_ms: 100.0,
            sustain_level: 0.7,
            release_ms: 50.0,
            curve: 0.25,
        },
        filter_env: AhdsrParams {
            attack_ms: 4.0,
            hold_ms: 0.0,
            decay_ms: 120.0,
            sustain_level: 0.4,
            release_ms: 40.0,
            curve: -0.2,
        },
        filter: SvfFilterParams {
            mode: SvfFilterMode::LowPass,
            cutoff_hz: 2400.0,
            resonance_q: 1.4,
            key_track: 0.5,
            env_amount_semitones: 12.0,
        },
        mod_slots: [
            ModMatrixSlot {
                enabled: true,
                source: ModSource::Lfo1,
                target: ModTarget::PitchCents,
                amount: 12.0,
            },
            ModMatrixSlot {
                enabled: true,
                source: ModSource::Lfo2,
                target: ModTarget::Pan,
                amount: 0.3,
            },
            ModMatrixSlot {
                enabled: true,
                source: ModSource::Velocity,
                target: ModTarget::FilterCutoffSemitones,
                amount: 6.0,
            },
            ModMatrixSlot {
                enabled: true,
                source: ModSource::ModWheel,
                target: ModTarget::FilterResonance,
                amount: 2.0,
            },
            ModMatrixSlot {
                enabled: true,
                source: ModSource::Aftertouch,
                target: ModTarget::AmpGainDb,
                amount: 1.5,
            },
            ModMatrixSlot {
                enabled: true,
                source: ModSource::RandomPerVoice,
                target: ModTarget::PitchCents,
                amount: 4.0,
            },
            ModMatrixSlot {
                enabled: true,
                source: ModSource::KeyTrack,
                target: ModTarget::Pan,
                amount: 0.2,
            },
            ModMatrixSlot {
                enabled: true,
                source: ModSource::FilterEnv,
                target: ModTarget::FilterCutoffSemitones,
                amount: 8.0,
            },
        ],
        lfo1_rate_hz: 5.0,
        lfo2_rate_hz: 0.4,
        master_gain_db: -18.0,
    };
    assert!(engine.set_config(cfg).is_ok());

    for i in 0..MULTISAMPLE_MAX_VOICES {
        engine.note_on(24 + (i as u8), 100, 0);
    }

    let banks_l: [&[f32]; 1] = [&bank];
    let banks_r: [&[f32]; 1] = [&bank];
    let mut out_l = [0.0_f32; 128];
    let mut out_r = [0.0_f32; 128];
    let mut last_tel = VoiceEngineTelemetry::default();

    assert_no_alloc(|| {
        for block in 0..256 {
            if block == 128 {
                engine.note_on(90, 110, 0);
            }
            last_tel = engine.process_block(&banks_l, &banks_r, &mut out_l, &mut out_r);
            for &s in &out_l {
                assert!(s.is_finite());
            }
            for &s in &out_r {
                assert!(s.is_finite());
            }
        }
    });

    assert_eq!(last_tel.active_voice_count, MULTISAMPLE_MAX_VOICES as u8);
    assert!(last_tel.peak_left_linear > 0.0);
    assert!(last_tel.peak_right_linear > 0.0);
}

#[test]
fn hermite_dc_accuracy_and_sinc_aliasing_suppression() {
    let dc_bank = make_dc_bank(0.75, 4096);
    let bounds = LoopBounds {
        start_frame: 0,
        end_frame: dc_bank.len(),
        loop_enabled: false,
        loop_start: 0,
        loop_end: 0,
        loop_crossfade: 0,
    };
    let mut max_dc_err = 0.0_f64;
    for i in 0..1000 {
        let phase = 100.0 + (i as f64) * 0.371_9;
        let val = interpolate_hermite_4pt(&dc_bank, phase, &bounds);
        let err = (val - 0.75).abs();
        if err > max_dc_err {
            max_dc_err = err;
        }
    }
    assert!(max_dc_err < 1e-6, "hermite dc error={max_dc_err}");

    let table = SincTable::new();
    let test_freq = 16_000.0_f64;
    let src_frames = 16_384_usize;
    let hi_bank = make_sine_bank(test_freq, src_frames, SR);
    let loop_bounds = LoopBounds {
        start_frame: 0,
        end_frame: src_frames,
        loop_enabled: false,
        loop_start: 0,
        loop_end: 0,
        loop_crossfade: 0,
    };
    let ratio = 2.0_f64;
    let out_frames = 4096_usize;
    let mut resampled = Vec::with_capacity(out_frames);
    for n in 0..out_frames {
        let phase = 128.0 + (n as f64) * ratio;
        let y = interpolate_sinc_bandlimited(&hi_bank, phase, ratio, &loop_bounds, &table);
        resampled.push(y as f32);
    }
    let out_db = rms_db(&resampled);
    assert!(
        out_db <= -72.0,
        "expected aliasing suppression <= -72 dB, got {out_db:.2} dB"
    );
}

#[test]
fn svf_four_mode_frequency_responses() {
    let cutoff = 1000.0_f64;
    let frames = 8192_usize;
    let settle = 2048_usize;

    let run_tone = |mode: SvfFilterMode, freq: f64, q: f64| -> f64 {
        let mut filter = SvfFilterCore::new();
        let mut out = Vec::with_capacity(frames - settle);
        for i in 0..frames {
            let x = ((i as f64) * TAU * freq / SR).sin();
            let y = filter.process(x, cutoff, q, mode, SR);
            if i >= settle {
                out.push(y as f32);
            }
        }
        rms_db(&out)
    };

    let lp_pass = run_tone(
        SvfFilterMode::LowPass,
        1000.0,
        core::f64::consts::FRAC_1_SQRT_2,
    );
    let lp_stop = run_tone(
        SvfFilterMode::LowPass,
        8000.0,
        core::f64::consts::FRAC_1_SQRT_2,
    );
    assert!(
        lp_pass - lp_stop >= 24.0,
        "LP attenuation too small: pass={lp_pass:.2} stop={lp_stop:.2}"
    );

    let hp_pass = run_tone(
        SvfFilterMode::HighPass,
        1000.0,
        core::f64::consts::FRAC_1_SQRT_2,
    );
    let hp_stop = run_tone(
        SvfFilterMode::HighPass,
        125.0,
        core::f64::consts::FRAC_1_SQRT_2,
    );
    assert!(
        hp_pass - hp_stop >= 24.0,
        "HP attenuation too small: pass={hp_pass:.2} stop={hp_stop:.2}"
    );

    let bp_low = run_tone(SvfFilterMode::BandPass, 250.0, 2.0);
    let bp_center = run_tone(SvfFilterMode::BandPass, 1000.0, 2.0);
    let bp_high = run_tone(SvfFilterMode::BandPass, 4000.0, 2.0);
    assert!(bp_center > bp_low + 10.0 && bp_center > bp_high + 10.0);

    let notch_center = run_tone(SvfFilterMode::Notch, 1000.0, 4.0);
    let notch_side = run_tone(SvfFilterMode::Notch, 4000.0, 4.0);
    assert!(
        notch_side - notch_center >= 30.0,
        "Notch depth too small: side={notch_side:.2} center={notch_center:.2}"
    );

    let mut stress = SvfFilterCore::new();
    for i in 0..4096 {
        let fc = if i % 2 == 0 { 20.0 } else { 20_000.0 };
        let y = stress.process(1.0, fc, 18.0, SvfFilterMode::BandPass, SR);
        assert!(y.is_finite());
    }
}

#[test]
fn ahdsr_all_five_stages_and_transitions() {
    let params = AhdsrParams {
        attack_ms: 10.0,
        hold_ms: 5.0,
        decay_ms: 10.0,
        sustain_level: 0.5,
        release_ms: 10.0,
        curve: 0.0,
    };
    let mut env = AhdsrEnvelope::new(SR);
    assert_eq!(env.stage(), AhdsrStage::Idle);
    env.trigger(&params, false);
    assert_eq!(env.stage(), AhdsrStage::Attack);

    let mut seen_hold = false;
    let mut seen_decay = false;
    let mut seen_sustain = false;
    for _ in 0..2000 {
        let _ = env.next_sample(&params);
        match env.stage() {
            AhdsrStage::Hold => seen_hold = true,
            AhdsrStage::Decay => seen_decay = true,
            AhdsrStage::Sustain => {
                seen_sustain = true;
                break;
            }
            _ => {}
        }
    }
    assert!(seen_hold && seen_decay && seen_sustain);
    assert!((env.level() - 0.5).abs() < 1e-4);

    env.release(&params);
    assert_eq!(env.stage(), AhdsrStage::Release);
    for _ in 0..1000 {
        let _ = env.next_sample(&params);
        if env.stage() == AhdsrStage::Idle {
            break;
        }
    }
    assert_eq!(env.stage(), AhdsrStage::Idle);
    assert_eq!(env.level(), 0.0);
}

#[test]
fn true_legato_glide_no_retrigger_and_smooth_pitch() {
    let mut engine = MultisampleVoiceEngine::new(SR, RenderSeed::new(7))
        .ok()
        .unwrap();
    let base_freq = 261.625_565;
    let bank = make_sine_bank(base_freq, 8192, SR);
    let zone = base_loop_zone(bank.len());
    assert!(engine.load_zones(&[zone]).is_ok());

    let cfg = VoiceEngineConfig {
        quality: ResampleQuality::Hermite4Point,
        play_mode: VoicePlayMode::LegatoGlide,
        glide_time_ms: 80.0,
        amp_env: AhdsrParams {
            attack_ms: 40.0,
            hold_ms: 0.0,
            decay_ms: 10.0,
            sustain_level: 1.0,
            release_ms: 50.0,
            curve: 0.0,
        },
        ..VoiceEngineConfig::default()
    };
    assert!(engine.set_config(cfg).is_ok());

    let total = 16_000_usize;
    let events = [
        VoiceMidiEvent::note_on(0, 60, 100),
        VoiceMidiEvent::note_on(3000, 67, 100),
    ];
    let mut out_l = vec![0.0_f32; total];
    let mut out_r = vec![0.0_f32; total];
    let banks_l: [&[f32]; 1] = [&bank];
    let banks_r: [&[f32]; 1] = [&bank];
    let tel = engine.render_offline(&events, &banks_l, &banks_r, total, &mut out_l, &mut out_r);
    assert_eq!(tel.active_voice_count, 1);

    let mut max_step_at_legato = 0.0_f32;
    for i in 2995..3005 {
        let step = (out_l[i] - out_l[i - 1]).abs();
        if step > max_step_at_legato {
            max_step_at_legato = step;
        }
    }
    assert!(
        max_step_at_legato < 0.25,
        "click detected: {max_step_at_legato}"
    );

    let g4_freq = base_freq * 2.0_f64.powf(7.0 / 12.0);
    let tail = &out_l[10_000..14_096];
    let mag_g4 = goertzel_mag(tail, g4_freq, SR);
    let mag_c4 = goertzel_mag(tail, base_freq, SR);
    assert!(mag_g4 > mag_c4 * 5.0, "g4={mag_g4} c4={mag_c4}");
}

#[test]
fn round_robin_keyswitch_and_release_trigger() {
    let mut engine = MultisampleVoiceEngine::new(SR, RenderSeed::new(99))
        .ok()
        .unwrap();
    let bank0 = make_dc_bank(0.25, 2048);
    let bank1 = make_dc_bank(0.50, 2048);
    let bank2 = make_dc_bank(0.75, 2048);
    let bank_rel = make_dc_bank(-0.4, 2048);

    let zones = [
        RtZoneDescriptor {
            sample_bank_index: 0,
            rr_index: 0,
            rr_total: 2,
            keyswitch_group: 0,
            end_frame: 2048,
            ..RtZoneDescriptor::default()
        },
        RtZoneDescriptor {
            sample_bank_index: 1,
            rr_index: 1,
            rr_total: 2,
            keyswitch_group: 0,
            end_frame: 2048,
            ..RtZoneDescriptor::default()
        },
        RtZoneDescriptor {
            sample_bank_index: 2,
            rr_index: 0,
            rr_total: 1,
            keyswitch_group: 1,
            end_frame: 2048,
            ..RtZoneDescriptor::default()
        },
        RtZoneDescriptor {
            sample_bank_index: 3,
            is_release_trigger: true,
            keyswitch_group: 0,
            end_frame: 2048,
            ..RtZoneDescriptor::default()
        },
    ];
    assert!(engine.load_zones(&zones).is_ok());

    let cfg = VoiceEngineConfig {
        amp_env: AhdsrParams {
            attack_ms: 0.0,
            hold_ms: 0.0,
            decay_ms: 0.0,
            sustain_level: 1.0,
            release_ms: 2.0,
            curve: 0.0,
        },
        ..VoiceEngineConfig::default()
    };
    assert!(engine.set_config(cfg).is_ok());

    let banks_l: [&[f32]; 4] = [&bank0, &bank1, &bank2, &bank_rel];
    let banks_r: [&[f32]; 4] = [&bank0, &bank1, &bank2, &bank_rel];
    let mut l = [0.0_f32; 64];
    let mut r = [0.0_f32; 64];

    engine.note_on(60, 127, 0);
    let _ = engine.process_block(&banks_l, &banks_r, &mut l, &mut r);
    let v1 = l[10];
    engine.note_off(60, 127, 0);
    let _ = engine.process_block(&banks_l, &banks_r, &mut l, &mut r);
    let v_rel = l[63];

    engine.reset(RenderSeed::new(99));
    assert!(engine.load_zones(&zones).is_ok());
    assert!(engine.set_config(cfg).is_ok());
    engine.note_on(60, 127, 0);
    let _ = engine.process_block(&banks_l, &banks_r, &mut l, &mut r);
    engine.note_off(60, 127, 0);
    let mut dummy_l = [0.0_f32; 512];
    let mut dummy_r = [0.0_f32; 512];
    let _ = engine.process_block(&banks_l, &banks_r, &mut dummy_l, &mut dummy_r);
    engine.note_on(60, 127, 0);
    let _ = engine.process_block(&banks_l, &banks_r, &mut l, &mut r);
    let v2 = l[10];

    assert!((v1 - v2).abs() > 0.1, "RR failed: v1={v1} v2={v2}");
    assert!(v_rel < 0.0, "Release trigger failed: v_rel={v_rel}");

    engine.reset(RenderSeed::new(99));
    assert!(engine.load_zones(&zones).is_ok());
    assert!(engine.set_config(cfg).is_ok());
    engine.set_keyswitch_group(1);
    engine.note_on(60, 127, 0);
    let _ = engine.process_block(&banks_l, &banks_r, &mut l, &mut r);
    let v_ks = l[10];
    assert!(v_ks > v2, "Keyswitch failed: v_ks={v_ks} v2={v2}");
}

#[test]
fn rt_chunking_vs_offline_exact_parity() {
    let bank = make_sine_bank(220.0, 8192, SR);
    let zone = base_loop_zone(bank.len());
    let cfg = VoiceEngineConfig {
        quality: ResampleQuality::BandLimitedSinc8Tap,
        filter: SvfFilterParams {
            mode: SvfFilterMode::LowPass,
            cutoff_hz: 1800.0,
            resonance_q: 1.5,
            key_track: 0.3,
            env_amount_semitones: 18.0,
        },
        mod_slots: [
            ModMatrixSlot {
                enabled: true,
                source: ModSource::Lfo1,
                target: ModTarget::PitchCents,
                amount: 15.0,
            },
            ModMatrixSlot {
                enabled: true,
                source: ModSource::ModWheel,
                target: ModTarget::FilterCutoffSemitones,
                amount: 12.0,
            },
            ModMatrixSlot::default(),
            ModMatrixSlot::default(),
            ModMatrixSlot::default(),
            ModMatrixSlot::default(),
            ModMatrixSlot::default(),
            ModMatrixSlot::default(),
        ],
        ..VoiceEngineConfig::default()
    };
    let events = [
        VoiceMidiEvent::note_on(0, 60, 110),
        VoiceMidiEvent::mod_wheel(150, 0.6),
        VoiceMidiEvent::pitch_bend(320, 1.5),
        VoiceMidiEvent::note_on(512, 64, 96),
        VoiceMidiEvent::note_off(1024, 60, 64),
        VoiceMidiEvent::note_off(1500, 64, 64),
    ];
    let total = 2048_usize;
    let banks_l: [&[f32]; 1] = [&bank];
    let banks_r: [&[f32]; 1] = [&bank];

    let mut offline_engine = MultisampleVoiceEngine::new(SR, RenderSeed::new(1234))
        .ok()
        .unwrap();
    assert!(offline_engine.load_zones(&[zone]).is_ok());
    assert!(offline_engine.set_config(cfg).is_ok());
    let mut off_l = vec![0.0_f32; total];
    let mut off_r = vec![0.0_f32; total];
    let _ =
        offline_engine.render_offline(&events, &banks_l, &banks_r, total, &mut off_l, &mut off_r);

    for &block_size in &[32_usize, 64, 128, 256, 512] {
        let mut rt_engine = MultisampleVoiceEngine::new(SR, RenderSeed::new(1234))
            .ok()
            .unwrap();
        assert!(rt_engine.load_zones(&[zone]).is_ok());
        assert!(rt_engine.set_config(cfg).is_ok());
        let mut rt_l = vec![0.0_f32; total];
        let mut rt_r = vec![0.0_f32; total];

        let mut offset = 0_usize;
        while offset < total {
            let end = (offset + block_size).min(total);
            for ev in &events {
                if ev.sample_offset >= offset && ev.sample_offset < end {
                    let rel = ev.sample_offset - offset;
                    let mut scheduled = *ev;
                    scheduled.sample_offset = rel;
                    rt_engine.schedule_event(scheduled);
                }
            }
            let _ = rt_engine.process_block(
                &banks_l,
                &banks_r,
                &mut rt_l[offset..end],
                &mut rt_r[offset..end],
            );
            offset = end;
        }

        let mut max_diff = 0.0_f32;
        for i in 0..total {
            let dl = (rt_l[i] - off_l[i]).abs();
            let dr = (rt_r[i] - off_r[i]).abs();
            if dl > max_diff {
                max_diff = dl;
            }
            if dr > max_diff {
                max_diff = dr;
            }
        }
        assert!(
            max_diff <= 1e-6,
            "block_size={block_size} mismatch: max_diff={max_diff}"
        );
    }
}

#[test]
fn nan_inf_denormal_immunity() {
    let mut dirty = vec![0.0_f32; 2048];
    for (i, s) in dirty.iter_mut().enumerate() {
        *s = match i % 5 {
            0 => f32::NAN,
            1 => f32::INFINITY,
            2 => f32::NEG_INFINITY,
            3 => 1e-30_f32,
            _ => 0.5_f32,
        };
    }
    let mut engine = MultisampleVoiceEngine::new(SR, RenderSeed::new(5))
        .ok()
        .unwrap();
    let zone = base_loop_zone(dirty.len());
    assert!(engine.load_zones(&[zone]).is_ok());
    engine.set_pitch_bend(f32::NAN);
    engine.set_mod_wheel(f32::INFINITY);
    engine.set_aftertouch(f32::NEG_INFINITY);
    engine.note_on(60, 127, 0);

    let banks_l: [&[f32]; 1] = [&dirty];
    let banks_r: [&[f32]; 1] = [&dirty];
    let mut out_l = [0.0_f32; 256];
    let mut out_r = [0.0_f32; 256];
    let _ = engine.process_block(&banks_l, &banks_r, &mut out_l, &mut out_r);
    for &s in out_l.iter().chain(out_r.iter()) {
        assert!(s.is_finite());
        assert!(s == 0.0 || s.abs() >= DENORMAL_FLOOR_F32);
    }
}

#[test]
fn validation_rejects_invalid_inputs() {
    assert!(MultisampleVoiceEngine::new(f64::NAN, RenderSeed::new(1)).is_err());
    assert!(MultisampleVoiceEngine::new(100.0, RenderSeed::new(1)).is_err());

    let mut engine = MultisampleVoiceEngine::new(SR, RenderSeed::new(1))
        .ok()
        .unwrap();
    let bad_cfg = VoiceEngineConfig {
        glide_time_ms: 5000.0,
        ..VoiceEngineConfig::default()
    };
    assert!(engine.set_config(bad_cfg).is_err());

    let bad_zone = RtZoneDescriptor {
        low_key: 80,
        high_key: 40,
        end_frame: 1024,
        ..RtZoneDescriptor::default()
    };
    assert!(engine.load_zones(&[bad_zone]).is_err());

    let bad_loop = RtZoneDescriptor {
        end_frame: 1024,
        loop_enabled: true,
        loop_start: 800,
        loop_end: 200,
        ..RtZoneDescriptor::default()
    };
    assert!(engine.load_zones(&[bad_loop]).is_err());

    let too_many = vec![
        RtZoneDescriptor {
            end_frame: 1024,
            ..RtZoneDescriptor::default()
        };
        MULTISAMPLE_MAX_ZONES_POOL + 1
    ];
    assert!(engine.load_zones(&too_many).is_err());
}

#[test]
fn multi_velocity_layer_equal_power_crossfade() {
    let bank_soft = make_dc_bank(0.20, 2048);
    let bank_loud = make_dc_bank(0.80, 2048);
    let zones = [
        RtZoneDescriptor {
            sample_bank_index: 0,
            low_vel: 1,
            high_vel: 80,
            end_frame: 2048,
            ..RtZoneDescriptor::default()
        },
        RtZoneDescriptor {
            sample_bank_index: 1,
            low_vel: 50,
            high_vel: 127,
            end_frame: 2048,
            ..RtZoneDescriptor::default()
        },
    ];
    let cfg = VoiceEngineConfig {
        amp_env: AhdsrParams {
            attack_ms: 0.0,
            hold_ms: 0.0,
            decay_ms: 0.0,
            sustain_level: 1.0,
            release_ms: 5.0,
            curve: 0.0,
        },
        ..VoiceEngineConfig::default()
    };
    let banks_l: [&[f32]; 2] = [&bank_soft, &bank_loud];
    let banks_r: [&[f32]; 2] = [&bank_soft, &bank_loud];

    let measure_norm = |vel: u8| -> (f64, u8) {
        let mut engine = MultisampleVoiceEngine::new(SR, RenderSeed::new(77))
            .ok()
            .unwrap();
        assert!(engine.load_zones(&zones).is_ok());
        assert!(engine.set_config(cfg).is_ok());
        let mut out_l = [0.0_f32; 64];
        let mut out_r = [0.0_f32; 64];
        let mut tel = VoiceEngineTelemetry::default();
        assert_no_alloc(|| {
            engine.note_on(60, vel, 0);
            tel = engine.process_block(&banks_l, &banks_r, &mut out_l, &mut out_r);
        });
        let vel_scale = (vel as f64) / 127.0 * core::f64::consts::FRAC_1_SQRT_2;
        ((out_l[16] as f64) / vel_scale, tel.active_voice_count)
    };

    let (val_below, count_below) = measure_norm(40);
    let (val_ov_lo, count_ov_lo) = measure_norm(50);
    let (val_ov_mid, count_ov_mid) = measure_norm(65);
    let (val_ov_hi, count_ov_hi) = measure_norm(80);
    let (val_above, count_above) = measure_norm(100);

    assert_eq!(count_below, 1);
    assert_eq!(count_ov_lo, 2);
    assert_eq!(count_ov_mid, 2);
    assert_eq!(count_ov_hi, 2);
    assert_eq!(count_above, 1);

    assert!((val_below - 0.20).abs() < 1e-4, "val_below={val_below}");
    assert!((val_above - 0.80).abs() < 1e-4, "val_above={val_above}");
    let expected_mid = (0.20 + 0.80) * core::f64::consts::FRAC_1_SQRT_2;
    assert!(
        (val_ov_mid - expected_mid).abs() < 1e-3,
        "val_ov_mid={val_ov_mid} expected={expected_mid}"
    );
    assert!(val_ov_lo < val_ov_mid && val_ov_mid < val_ov_hi);
}

#[test]
fn source_hygiene_guard() {
    static_policy_guard_no_unsafe_comments_hashmap_panics();
}

#[test]
fn static_policy_guard_no_unsafe_comments_hashmap_panics() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/multisample_voice_dsp");
    let entries = fs::read_dir(&dir).ok().unwrap();
    let mut checked = 0_usize;

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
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
        checked += 1;
    }
    assert!(checked >= 8);
}
