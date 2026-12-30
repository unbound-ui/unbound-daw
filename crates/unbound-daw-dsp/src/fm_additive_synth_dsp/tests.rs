use std::collections::BTreeSet;
use std::f32::consts::{PI, TAU};
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use crate::BLOCK_FRAMES;
use crate::smoother::DENORMAL_FLUSH_THRESHOLD;

use super::mseg_rt::{MsegChannelState, apply_tension_curve};
use super::{
    ADDITIVE_HARMONIC_COUNT, AdditiveHarmonicPlan, FM_MAX_VOICES, FM_OPERATOR_COUNT,
    FmAdditiveCompiledPlan, FmAdditiveSynthEngine, FmModulationMode, FmOperatorPlan,
    FmRoutingMatrixPlan, FmSynthEvent, LISSAJOUS_SCOPE_POINTS, MsegChannelPlan, MsegLoopMode,
    MsegPoint, MsegTarget, OperatorFreqMode, OperatorWaveform, OversampleFactor,
};

fn build_full_load_plan() -> FmAdditiveCompiledPlan {
    let mut plan = FmAdditiveCompiledPlan {
        oversample: OversampleFactor::X4,
        polyphony_limit: FM_MAX_VOICES as u8,
        master_gain_db: -6.0,
        ..Default::default()
    };
    for i in 0..FM_OPERATOR_COUNT {
        plan.operators[i] = FmOperatorPlan {
            enabled: true,
            waveform: match i % 4 {
                0 => OperatorWaveform::Sine,
                1 => OperatorWaveform::BandlimitedSaw,
                2 => OperatorWaveform::BandlimitedSquare,
                _ => OperatorWaveform::Triangle,
            },
            mod_mode: match i % 3 {
                0 => FmModulationMode::ThruZeroLinearFm,
                1 => FmModulationMode::PhaseMod,
                _ => FmModulationMode::RingMod,
            },
            freq_mode: OperatorFreqMode::Ratio,
            ratio: (i as f32) * 0.5 + 1.0,
            fixed_hz: 440.0,
            detune_cents: (i as f32 - 3.5) * 2.0,
            phase_offset_norm: 0.0,
            output_level: 0.4,
            pan: (i as f32 / 3.5) - 1.0,
            self_feedback: if i == 0 { 0.4 } else { 0.1 },
            feedback_damping: 1.5,
            velocity_sensitivity: 0.5,
            key_tracking: 1.0,
        };
        plan.matrix.carrier_mix[i] = if i < 2 { 0.5 } else { 0.0 };
        if i + 1 < FM_OPERATOR_COUNT {
            plan.matrix.mod_depths[i + 1][i] = 0.6;
        }
    }
    plan.additive.enabled = true;
    plan.additive.mix_level = 0.35;
    for (k, amp) in plan.additive.amplitudes.iter_mut().enumerate() {
        *amp = 1.0 / ((k + 1) as f32);
    }
    plan.additive.prism_amount = 0.2;
    plan.additive.inharmonicity = 0.05;
    for (ch, slot) in plan.mseg_channels.iter_mut().enumerate() {
        *slot = MsegChannelPlan {
            enabled: true,
            loop_mode: if ch % 2 == 0 {
                MsegLoopMode::SustainLoop
            } else {
                MsegLoopMode::OneShot
            },
            target: match ch {
                0 => MsegTarget::MasterGain,
                1 => MsegTarget::OperatorLevel(0),
                2 => MsegTarget::OperatorPitch(1),
                3 => MsegTarget::MatrixDepth { src: 1, dst: 0 },
                4 => MsegTarget::AdditiveMix,
                5 => MsegTarget::HarmonicPrism,
                6 => MsegTarget::FormantShift,
                _ => MsegTarget::OperatorLevel(2),
            },
            depth: 0.5,
            ..Default::default()
        };
    }
    plan
}

fn dft_magnitude_at_hz(samples: &[f32], sample_rate: f32, target_hz: f32) -> f32 {
    let n = samples.len();
    if n == 0 {
        return 0.0;
    }
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    let omega = std::f64::consts::TAU * (target_hz as f64) / (sample_rate as f64);
    let nf = n as f64;
    for (idx, &s) in samples.iter().enumerate() {
        let w = 0.5 - 0.5 * (std::f64::consts::TAU * (idx as f64) / nf).cos();
        let angle = omega * (idx as f64);
        let ws = (s as f64) * w;
        re += ws * angle.cos();
        im -= ws * angle.sin();
    }
    ((re * re + im * im).sqrt() * 2.0 / nf) as f32
}

fn spectral_centroid_hz(samples: &[f32], sample_rate: f32) -> f32 {
    let n = samples.len();
    let bins = 256usize;
    let mut num = 0.0_f64;
    let mut den = 0.0_f64;
    let max_freq = sample_rate * 0.45;
    for b in 1..=bins {
        let freq = max_freq * (b as f32) / (bins as f32);
        let mag = dft_magnitude_at_hz(samples, sample_rate, freq) as f64;
        let power = mag * mag;
        num += (freq as f64) * power;
        den += power;
    }
    if den <= 1e-18 || n == 0 {
        0.0
    } else {
        (num / den) as f32
    }
}

#[test]
fn rt_zero_alloc_1000_blocks_full_load() {
    let mut engine = FmAdditiveSynthEngine::new(48_000);
    let plan = build_full_load_plan();
    engine.load_plan(&plan);

    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    assert_no_alloc(|| {
        for i in 0..32u8 {
            engine.push_event(FmSynthEvent::NoteOn {
                note: 36 + i,
                velocity: 0.85,
                sample_offset: (i as usize) * 2,
            });
        }
        for block in 0..1000usize {
            if block % 50 == 10 {
                engine.push_event(FmSynthEvent::NoteOn {
                    note: 60 + ((block / 50) % 24) as u8,
                    velocity: 0.9,
                    sample_offset: 16,
                });
            }
            if block % 50 == 35 {
                engine.push_event(FmSynthEvent::NoteOff {
                    note: 60 + ((block / 50) % 24) as u8,
                    sample_offset: 32,
                });
            }
            engine.process_block(&mut out_l, &mut out_r);
            let snap = engine.meter_snapshot();
            assert!(snap.active_voices as usize <= FM_MAX_VOICES);
        }
    });

    assert!(out_l.iter().all(|v| v.is_finite()));
    assert!(out_r.iter().all(|v| v.is_finite()));
}

#[test]
fn rt_chunked_vs_offline_max_abs_diff_le_1e6() {
    let sr = 48_000u32;
    let total_frames = 2048usize;
    let mut plan = build_full_load_plan();
    plan.oversample = OversampleFactor::X2;

    let events = [
        FmSynthEvent::NoteOn {
            note: 60,
            velocity: 0.9,
            sample_offset: 0,
        },
        FmSynthEvent::NoteOn {
            note: 64,
            velocity: 0.75,
            sample_offset: 97,
        },
        FmSynthEvent::NoteOn {
            note: 67,
            velocity: 0.8,
            sample_offset: 311,
        },
        FmSynthEvent::NoteOff {
            note: 60,
            sample_offset: 700,
        },
        FmSynthEvent::NoteOn {
            note: 72,
            velocity: 0.85,
            sample_offset: 1025,
        },
        FmSynthEvent::NoteOff {
            note: 64,
            sample_offset: 1500,
        },
    ];

    let mut offline_engine = FmAdditiveSynthEngine::new(sr);
    offline_engine.load_plan(&plan);
    let mut off_l = vec![0.0_f32; total_frames];
    let mut off_r = vec![0.0_f32; total_frames];
    offline_engine.process_offline(&events, &mut off_l, &mut off_r);

    for chunk_size in [64usize, 128usize, 256usize] {
        let mut rt_engine = FmAdditiveSynthEngine::new(sr);
        rt_engine.load_plan(&plan);
        let mut rt_l = vec![0.0_f32; total_frames];
        let mut rt_r = vec![0.0_f32; total_frames];

        let mut offset = 0usize;
        while offset < total_frames {
            let end = (offset + chunk_size).min(total_frames);
            for &ev in &events {
                match ev {
                    FmSynthEvent::NoteOn {
                        note,
                        velocity,
                        sample_offset,
                    } if sample_offset >= offset && sample_offset < end => {
                        rt_engine.push_event(FmSynthEvent::NoteOn {
                            note,
                            velocity,
                            sample_offset: sample_offset - offset,
                        });
                    }
                    FmSynthEvent::NoteOff {
                        note,
                        sample_offset,
                    } if sample_offset >= offset && sample_offset < end => {
                        rt_engine.push_event(FmSynthEvent::NoteOff {
                            note,
                            sample_offset: sample_offset - offset,
                        });
                    }
                    _ => {}
                }
            }
            rt_engine.process_block(&mut rt_l[offset..end], &mut rt_r[offset..end]);
            offset = end;
        }

        let mut max_diff = 0.0_f32;
        for i in 0..total_frames {
            max_diff = max_diff.max((off_l[i] - rt_l[i]).abs());
            max_diff = max_diff.max((off_r[i] - rt_r[i]).abs());
        }
        assert!(
            max_diff <= 1e-6,
            "chunk_size={chunk_size} max_diff={max_diff} exceeded 1e-6"
        );
    }
}

#[test]
fn thru_zero_fm_pitch_stability_and_zero_dc() {
    let sr = 48_000u32;
    let mut plan = FmAdditiveCompiledPlan {
        oversample: OversampleFactor::X4,
        master_gain_db: 0.0,
        ..Default::default()
    };
    plan.mseg_channels[0].enabled = false;
    plan.operators[0] = FmOperatorPlan {
        enabled: true,
        waveform: OperatorWaveform::Sine,
        mod_mode: FmModulationMode::ThruZeroLinearFm,
        freq_mode: OperatorFreqMode::Ratio,
        ratio: 1.0,
        output_level: 0.7,
        velocity_sensitivity: 0.0,
        ..FmOperatorPlan::default()
    };
    plan.operators[1] = FmOperatorPlan {
        enabled: true,
        waveform: OperatorWaveform::Sine,
        mod_mode: FmModulationMode::PhaseMod,
        freq_mode: OperatorFreqMode::Ratio,
        ratio: 2.0,
        output_level: 1.0,
        velocity_sensitivity: 0.0,
        ..FmOperatorPlan::default()
    };
    plan.matrix = FmRoutingMatrixPlan::default();
    plan.matrix.carrier_mix[0] = 1.0;
    plan.matrix.mod_depths[1][0] = 2.5;

    let mut engine = FmAdditiveSynthEngine::new(sr);
    engine.load_plan(&plan);
    let total = 48_000usize;
    let mut out_l = vec![0.0_f32; total];
    let mut out_r = vec![0.0_f32; total];
    engine.process_offline(
        &[FmSynthEvent::NoteOn {
            note: 69,
            velocity: 1.0,
            sample_offset: 0,
        }],
        &mut out_l,
        &mut out_r,
    );

    let steady = &out_l[24_000..];
    let dc = steady.iter().copied().sum::<f32>() / (steady.len() as f32);
    assert!(dc.abs() <= 1e-4, "dc offset {dc} exceeded 1e-4");

    let target_hz = 440.0_f32;
    let mut best_freq = target_hz;
    let mut best_mag = -1.0_f32;
    for step in -20..=20 {
        let f = target_hz + (step as f32) * 0.2;
        let mag = dft_magnitude_at_hz(steady, sr as f32, f);
        if mag > best_mag {
            best_mag = mag;
            best_freq = f;
        }
    }
    let cents_err = (1200.0 * (best_freq / target_hz).log2()).abs();
    assert!(
        cents_err <= 2.0,
        "thru-zero FM pitch error {cents_err} cents > 2 cents (peak={best_freq} Hz)"
    );
    assert!(best_mag > 0.05);
}

#[test]
fn phase_mod_and_ring_mod_spectral_sidebands() {
    let sr = 48_000u32;
    let total = 16_384usize;

    let mut pm_plan = FmAdditiveCompiledPlan {
        master_gain_db: 0.0,
        ..Default::default()
    };
    pm_plan.mseg_channels[0].enabled = false;
    pm_plan.operators[0] = FmOperatorPlan {
        enabled: true,
        waveform: OperatorWaveform::Sine,
        mod_mode: FmModulationMode::PhaseMod,
        ratio: 1.0,
        output_level: 0.8,
        velocity_sensitivity: 0.0,
        ..FmOperatorPlan::default()
    };
    pm_plan.operators[1] = FmOperatorPlan {
        enabled: true,
        waveform: OperatorWaveform::Sine,
        mod_mode: FmModulationMode::PhaseMod,
        ratio: 2.0,
        output_level: 1.0,
        velocity_sensitivity: 0.0,
        ..FmOperatorPlan::default()
    };
    pm_plan.matrix.carrier_mix[0] = 1.0;
    pm_plan.matrix.mod_depths[1][0] = 1.5;

    let mut pm_engine = FmAdditiveSynthEngine::new(sr);
    pm_engine.load_plan(&pm_plan);
    let mut pm_l = vec![0.0_f32; total];
    let mut pm_r = vec![0.0_f32; total];
    pm_engine.process_offline(
        &[FmSynthEvent::NoteOn {
            note: 69,
            velocity: 1.0,
            sample_offset: 0,
        }],
        &mut pm_l,
        &mut pm_r,
    );
    let pm_steady = &pm_l[4096..];
    let pm_f0 = dft_magnitude_at_hz(pm_steady, sr as f32, 440.0);
    let pm_side = dft_magnitude_at_hz(pm_steady, sr as f32, 440.0 + 880.0);
    assert!(pm_f0 > 0.05, "PM fundamental too weak: {pm_f0}");
    assert!(pm_side > 0.05, "PM sideband too weak: {pm_side}");

    let mut rm_plan = pm_plan;
    rm_plan.operators[0].mod_mode = FmModulationMode::RingMod;
    rm_plan.operators[1].ratio = 0.25;
    rm_plan.matrix.mod_depths[1][0] = 1.0;

    let mut rm_engine = FmAdditiveSynthEngine::new(sr);
    rm_engine.load_plan(&rm_plan);
    let mut rm_l = vec![0.0_f32; total];
    let mut rm_r = vec![0.0_f32; total];
    rm_engine.process_offline(
        &[FmSynthEvent::NoteOn {
            note: 69,
            velocity: 1.0,
            sample_offset: 0,
        }],
        &mut rm_l,
        &mut rm_r,
    );
    let rm_steady = &rm_l[4096..];
    let rm_sum = dft_magnitude_at_hz(rm_steady, sr as f32, 440.0 + 110.0);
    let rm_diff = dft_magnitude_at_hz(rm_steady, sr as f32, 440.0 - 110.0);
    let rm_carrier = dft_magnitude_at_hz(rm_steady, sr as f32, 440.0);
    assert!(rm_sum > 0.1, "RM sum sideband missing: {rm_sum}");
    assert!(rm_diff > 0.1, "RM diff sideband missing: {rm_diff}");
    assert!(
        rm_carrier < rm_sum * 0.15,
        "RM carrier not suppressed: carrier={rm_carrier}, sum={rm_sum}"
    );
}

#[test]
fn self_feedback_anti_hunting_stabilizer_bounds() {
    let sr = 48_000u32;
    for fb_val in [-4.0_f32, 4.0_f32] {
        let mut plan = FmAdditiveCompiledPlan {
            oversample: OversampleFactor::X2,
            ..Default::default()
        };
        plan.mseg_channels[0].enabled = false;
        for i in 0..FM_OPERATOR_COUNT {
            plan.operators[i] = FmOperatorPlan {
                enabled: true,
                waveform: OperatorWaveform::Sine,
                mod_mode: FmModulationMode::PhaseMod,
                ratio: 1.0 + (i as f32) * 0.25,
                output_level: 0.3,
                self_feedback: fb_val,
                feedback_damping: 2.2,
                velocity_sensitivity: 0.0,
                ..FmOperatorPlan::default()
            };
            plan.matrix.carrier_mix[i] = 0.25;
        }
        let mut engine = FmAdditiveSynthEngine::new(sr);
        engine.load_plan(&plan);
        let mut out_l = vec![0.0_f32; 8192];
        let mut out_r = vec![0.0_f32; 8192];
        engine.process_offline(
            &[FmSynthEvent::NoteOn {
                note: 60,
                velocity: 1.0,
                sample_offset: 0,
            }],
            &mut out_l,
            &mut out_r,
        );
        let mut max_abs = 0.0_f32;
        for &s in out_l.iter().chain(out_r.iter()) {
            assert!(s.is_finite(), "non-finite output at fb={fb_val}");
            max_abs = max_abs.max(s.abs());
        }
        assert!(max_abs <= 1.3, "unbounded output {max_abs} at fb={fb_val}");
        let nyq_energy = dft_magnitude_at_hz(&out_l[4096..], sr as f32, (sr as f32) * 0.495);
        assert!(
            nyq_energy < 0.15,
            "nyquist hunting detected: {nyq_energy} at fb={fb_val}"
        );
    }
}

#[test]
fn oversampling_2x_4x_aliasing_suppression() {
    let sr = 48_000u32;
    let total = 16_384usize;
    let run_with_os = |os: OversampleFactor| -> f32 {
        let mut plan = FmAdditiveCompiledPlan {
            oversample: os,
            master_gain_db: 0.0,
            ..Default::default()
        };
        plan.mseg_channels[0].enabled = false;
        plan.operators[0] = FmOperatorPlan {
            enabled: true,
            waveform: OperatorWaveform::Sine,
            mod_mode: FmModulationMode::PhaseMod,
            ratio: 1.0,
            output_level: 0.8,
            velocity_sensitivity: 0.0,
            ..FmOperatorPlan::default()
        };
        plan.operators[1] = FmOperatorPlan {
            enabled: true,
            waveform: OperatorWaveform::Sine,
            mod_mode: FmModulationMode::PhaseMod,
            ratio: 2.31,
            output_level: 1.0,
            velocity_sensitivity: 0.0,
            ..FmOperatorPlan::default()
        };
        plan.matrix.carrier_mix[0] = 1.0;
        plan.matrix.mod_depths[1][0] = 6.0;

        let mut engine = FmAdditiveSynthEngine::new(sr);
        engine.load_plan(&plan);
        let mut out_l = vec![0.0_f32; total];
        let mut out_r = vec![0.0_f32; total];
        engine.process_offline(
            &[FmSynthEvent::NoteOn {
                note: 108,
                velocity: 1.0,
                sample_offset: 0,
            }],
            &mut out_l,
            &mut out_r,
        );
        assert!(out_l.iter().all(|v| v.is_finite()));
        let steady = &out_l[4096..];
        let f0 = 4186.009_f32;
        let fm = f0 * 2.31;
        let mut alias_energy = 0.0_f32;
        for k in 3..=7 {
            let f_raw = f0 + (k as f32) * fm;
            let folded = (f_raw % (sr as f32)).min((sr as f32) - (f_raw % (sr as f32)));
            if folded > 500.0 && folded < 18_000.0 {
                let m = dft_magnitude_at_hz(steady, sr as f32, folded);
                alias_energy += m * m;
            }
        }
        alias_energy.sqrt()
    };

    let e1 = run_with_os(OversampleFactor::X1);
    let e2 = run_with_os(OversampleFactor::X2);
    let e4 = run_with_os(OversampleFactor::X4);
    assert!(e2.is_finite() && e4.is_finite());
    assert!(
        e4 < e1 * 0.5,
        "4x oversampling did not suppress folded aliasing: x1={e1}, x2={e2}, x4={e4}"
    );
    assert!(
        e2 < e1 * 0.75,
        "2x oversampling did not suppress folded aliasing: x1={e1}, x2={e2}"
    );
}

#[test]
fn additive_128_harmonics_nyquist_rolloff_under_minus_72db() {
    let sr = 48_000u32;
    let total = 16_384usize;
    let mut plan = FmAdditiveCompiledPlan {
        master_gain_db: 0.0,
        ..Default::default()
    };
    plan.mseg_channels[0].enabled = false;
    plan.operators[0].enabled = false;
    plan.matrix.carrier_mix[0] = 0.0;
    plan.additive = AdditiveHarmonicPlan {
        enabled: true,
        mix_level: 1.0,
        amplitudes: [1.0; ADDITIVE_HARMONIC_COUNT],
        phases_norm: [0.0; ADDITIVE_HARMONIC_COUNT],
        prism_amount: 0.5,
        inharmonicity: 0.0,
        formant_shift_semitones: 0.0,
        formant_q: 1.0,
        tilt_db_per_oct: 0.0,
        odd_even_balance: 0.0,
    };

    let mut engine = FmAdditiveSynthEngine::new(sr);
    engine.load_plan(&plan);
    let mut out_l = vec![0.0_f32; total];
    let mut out_r = vec![0.0_f32; total];
    engine.process_offline(
        &[FmSynthEvent::NoteOn {
            note: 96,
            velocity: 1.0,
            sample_offset: 0,
        }],
        &mut out_l,
        &mut out_r,
    );

    let steady = &out_l[4096..];
    let f0_mag = dft_magnitude_at_hz(steady, sr as f32, 2093.0046);
    assert!(f0_mag > 0.05, "C7 fundamental too weak: {f0_mag}");

    let mut max_high_alias = 0.0_f32;
    for i in 0..8 {
        let freq = (sr as f32) * (0.491 + (i as f32) * 0.001);
        let mag = dft_magnitude_at_hz(steady, sr as f32, freq);
        max_high_alias = max_high_alias.max(mag);
    }
    let ratio_db = 20.0 * ((max_high_alias.max(1e-12)) / f0_mag).log10();
    assert!(
        ratio_db < -72.0,
        "aliasing above 0.49 Fs was {ratio_db} dB (must be < -72 dB)"
    );
}

#[test]
fn additive_formant_shift_spectral_centroid_shift() {
    let sr = 48_000u32;
    let total = 8192usize;
    let measure_centroid = |shift: f32| -> f32 {
        let mut plan = FmAdditiveCompiledPlan {
            master_gain_db: 0.0,
            ..Default::default()
        };
        plan.mseg_channels[0].enabled = false;
        plan.operators[0].enabled = false;
        plan.matrix.carrier_mix[0] = 0.0;
        let mut amps = [0.0_f32; ADDITIVE_HARMONIC_COUNT];
        for (idx, a) in amps.iter_mut().enumerate() {
            *a = 1.0 / ((idx + 1) as f32).powf(0.5);
        }
        plan.additive = AdditiveHarmonicPlan {
            enabled: true,
            mix_level: 1.0,
            amplitudes: amps,
            phases_norm: [0.0; ADDITIVE_HARMONIC_COUNT],
            prism_amount: 0.0,
            inharmonicity: 0.0,
            formant_shift_semitones: shift,
            formant_q: 2.5,
            tilt_db_per_oct: 0.0,
            odd_even_balance: 0.0,
        };
        let mut engine = FmAdditiveSynthEngine::new(sr);
        engine.load_plan(&plan);
        let mut out_l = vec![0.0_f32; total];
        let mut out_r = vec![0.0_f32; total];
        engine.process_offline(
            &[FmSynthEvent::NoteOn {
                note: 48,
                velocity: 1.0,
                sample_offset: 0,
            }],
            &mut out_l,
            &mut out_r,
        );
        spectral_centroid_hz(&out_l[2048..], sr as f32)
    };

    let c_neg = measure_centroid(-12.0);
    let c_zero = measure_centroid(0.0);
    let c_pos = measure_centroid(12.0);
    assert!(
        c_neg < c_zero && c_zero < c_pos,
        "formant shift centroids not monotonic: -12={c_neg}, 0={c_zero}, +12={c_pos}"
    );
}

#[test]
fn mseg_sustain_loop_and_release_smooth_transition() {
    let mut plan = MsegChannelPlan {
        enabled: true,
        loop_mode: MsegLoopMode::SustainLoop,
        point_count: 5,
        loop_start_idx: 1,
        loop_end_idx: 3,
        release_idx: 3,
        ..Default::default()
    };
    plan.points[0] = MsegPoint {
        time_sec: 0.0,
        level: 0.0,
        tension: 0.3,
    };
    plan.points[1] = MsegPoint {
        time_sec: 0.01,
        level: 0.4,
        tension: 0.0,
    };
    plan.points[2] = MsegPoint {
        time_sec: 0.02,
        level: 0.9,
        tension: -0.3,
    };
    plan.points[3] = MsegPoint {
        time_sec: 0.03,
        level: 0.4,
        tension: 0.0,
    };
    plan.points[4] = MsegPoint {
        time_sec: 0.05,
        level: 0.0,
        tension: 0.0,
    };
    let plan = plan.sanitized();

    let mut state = MsegChannelState::default();
    state.trigger(&plan);
    let dt = 1.0 / 1000.0;
    let mut loop_min = 1.0_f32;
    let mut loop_max = 0.0_f32;
    let mut prev = 0.0_f32;
    for step in 0..80 {
        let v = state.next_sample(&plan, dt, 120.0);
        if step >= 15 {
            loop_min = loop_min.min(v);
            loop_max = loop_max.max(v);
        }
        prev = v;
    }
    assert!(
        loop_min <= 0.46 && loop_max >= 0.84,
        "sustain loop failed to oscillate: min={loop_min}, max={loop_max}"
    );

    let level_before_off = prev;
    state.note_off(&plan);
    let first_release = state.next_sample(&plan, dt, 120.0);
    assert!(
        (first_release - level_before_off).abs() < 0.08,
        "discontinuous jump on release: before={level_before_off}, after={first_release}"
    );
    for _ in 0..40 {
        state.next_sample(&plan, dt, 120.0);
    }
    assert!(state.is_finished());
    assert!(state.current_level() <= 1e-4);

    let mut prev_t = -1.0_f32;
    for i in 0..=10 {
        let u = (i as f32) / 10.0;
        let y = apply_tension_curve(u, 0.7);
        assert!(y >= prev_t - 1e-6);
        prev_t = y;
    }
}

#[test]
fn voice_pool_32_polyphony_and_stealing_declick() {
    let sr = 48_000u32;
    let mut plan = FmAdditiveCompiledPlan {
        master_gain_db: -12.0,
        ..Default::default()
    };
    plan.mseg_channels[0].enabled = false;
    plan.operators[0].enabled = true;
    plan.operators[0].output_level = 0.4;

    let mut engine = FmAdditiveSynthEngine::new(sr);
    engine.load_plan(&plan);

    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    let mut max_jump = 0.0_f32;
    let mut prev_l = 0.0_f32;

    for note_idx in 0..48u8 {
        engine.push_event(FmSynthEvent::NoteOn {
            note: 36 + note_idx,
            velocity: 0.8,
            sample_offset: 0,
        });
        engine.process_block(&mut out_l, &mut out_r);
        let snap = engine.meter_snapshot();
        assert!(
            snap.active_voices as usize <= FM_MAX_VOICES,
            "active voices {} exceeded {}",
            snap.active_voices,
            FM_MAX_VOICES
        );
        for &s in &out_l {
            max_jump = max_jump.max((s - prev_l).abs());
            prev_l = s;
        }
    }
    assert!(
        max_jump < 0.65,
        "excessive click jump during voice stealing: {max_jump}"
    );
}

#[test]
fn nan_inf_denormal_immunity_and_recovery() {
    let sr = 48_000u32;
    let mut bad_plan = FmAdditiveCompiledPlan {
        master_gain_db: f32::NAN,
        tempo_bpm: f32::INFINITY,
        ..Default::default()
    };
    bad_plan.operators[0].ratio = f32::NAN;
    bad_plan.operators[0].self_feedback = f32::NEG_INFINITY;
    bad_plan.operators[0].detune_cents = f32::INFINITY;
    bad_plan.matrix.mod_depths[0][0] = f32::NAN;
    bad_plan.additive.enabled = true;
    bad_plan.additive.prism_amount = f32::NAN;
    bad_plan.additive.amplitudes[0] = f32::MIN_POSITIVE;
    bad_plan.additive.amplitudes[1] = 1e-38;

    let mut engine = FmAdditiveSynthEngine::new(sr);
    engine.load_plan(&bad_plan);

    engine.push_event(FmSynthEvent::PitchBend {
        semitones: f32::NAN,
    });
    engine.push_event(FmSynthEvent::ModWheel {
        value: f32::INFINITY,
    });
    engine.push_event(FmSynthEvent::NoteOn {
        note: 255,
        velocity: f32::NAN,
        sample_offset: 0,
    });
    engine.push_event(FmSynthEvent::NoteOn {
        note: 60,
        velocity: f32::MIN_POSITIVE,
        sample_offset: 8,
    });

    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    for _ in 0..8 {
        engine.process_block(&mut out_l, &mut out_r);
        for &s in out_l.iter().chain(out_r.iter()) {
            assert!(s.is_finite());
            assert!(
                s == 0.0 || (s.abs() as f64) >= DENORMAL_FLUSH_THRESHOLD,
                "denormal leaked: {s:e}"
            );
        }
    }

    let clean_plan = FmAdditiveCompiledPlan::default();
    engine.load_plan(&clean_plan);
    engine.push_event(FmSynthEvent::PitchBend { semitones: 0.0 });
    engine.push_event(FmSynthEvent::NoteOn {
        note: 69,
        velocity: 0.9,
        sample_offset: 0,
    });
    let mut peak = 0.0_f32;
    for _ in 0..8 {
        engine.process_block(&mut out_l, &mut out_r);
        for &s in &out_l {
            assert!(s.is_finite());
            peak = peak.max(s.abs());
        }
    }
    assert!(
        peak > 0.1,
        "engine failed to recover normal audio: peak={peak}"
    );
}

#[test]
fn telemetry_snapshot_lissajous_and_meters_valid() {
    let mut engine = FmAdditiveSynthEngine::new(48_000);
    let plan = build_full_load_plan();
    engine.load_plan(&plan);

    engine.push_event(FmSynthEvent::NoteOn {
        note: 60,
        velocity: 0.9,
        sample_offset: 0,
    });
    engine.push_event(FmSynthEvent::NoteOn {
        note: 67,
        velocity: 0.85,
        sample_offset: 0,
    });

    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    for _ in 0..4 {
        engine.process_block(&mut out_l, &mut out_r);
    }

    let snap = engine.meter_snapshot();
    assert_eq!(snap.active_voices, 2);
    assert!(snap.peak_l > 0.0 && snap.peak_l.is_finite());
    assert!(snap.peak_r > 0.0 && snap.peak_r.is_finite());
    assert!(snap.operator_levels.iter().all(|v| v.is_finite()));
    assert!(snap.operator_levels[0] > 0.0);
    assert!(snap.harmonic_live_amps.iter().all(|v| v.is_finite()));
    assert!(snap.harmonic_live_amps[0] > 0.0);
    assert_eq!(snap.lissajous_x.len(), LISSAJOUS_SCOPE_POINTS);
    assert_eq!(snap.lissajous_y.len(), LISSAJOUS_SCOPE_POINTS);
    assert!(snap.lissajous_x.iter().all(|v| v.is_finite()));
    assert!(snap.lissajous_y.iter().all(|v| v.is_finite()));
    assert!(snap.lissajous_x.iter().any(|&v| v.abs() > 1e-4));
}

#[test]
fn reset_clears_state_deterministically() {
    let mut engine = FmAdditiveSynthEngine::new(48_000);
    let plan = build_full_load_plan();
    engine.load_plan(&plan);

    let events = [
        FmSynthEvent::NoteOn {
            note: 60,
            velocity: 0.85,
            sample_offset: 0,
        },
        FmSynthEvent::NoteOn {
            note: 64,
            velocity: 0.8,
            sample_offset: 64,
        },
        FmSynthEvent::NoteOff {
            note: 60,
            sample_offset: 256,
        },
    ];

    let mut l1 = vec![0.0_f32; 512];
    let mut r1 = vec![0.0_f32; 512];
    engine.process_offline(&events, &mut l1, &mut r1);

    engine.reset();
    let snap_after_reset = engine.meter_snapshot();
    assert_eq!(snap_after_reset.active_voices, 0);
    assert_eq!(snap_after_reset.peak_l, 0.0);
    assert_eq!(snap_after_reset.peak_r, 0.0);

    let mut l2 = vec![0.0_f32; 512];
    let mut r2 = vec![0.0_f32; 512];
    engine.process_offline(&events, &mut l2, &mut r2);

    assert_eq!(l1.len(), l2.len());
    for i in 0..l1.len() {
        assert_eq!(l1[i].to_bits(), l2[i].to_bits());
        assert_eq!(r1[i].to_bits(), r2[i].to_bits());
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/fm_additive_synth_dsp");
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
                    "forbidden prod token {forbidden} found in {name}"
                );
            }
        }
        checked_files.insert(name);
    }

    for expected in [
        "mod.rs",
        "plan_dto.rs",
        "mseg_rt.rs",
        "operator_rt.rs",
        "additive_rt.rs",
        "voice_pool.rs",
        "telemetry.rs",
        "tests.rs",
    ] {
        assert!(
            checked_files.contains(expected),
            "missing expected source file {expected}"
        );
    }
    let _ = (PI, TAU);
}
