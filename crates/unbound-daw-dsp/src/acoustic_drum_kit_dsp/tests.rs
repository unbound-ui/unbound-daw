use super::*;
use assert_no_alloc::assert_no_alloc;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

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
        .map(|(l, r)| l * l + r * r)
        .sum();
    (sum_sq / (2 * n) as f32).sqrt()
}

fn stereo_peak(left: &[f32], right: &[f32]) -> f32 {
    left.iter()
        .chain(right.iter())
        .fold(0.0_f32, |acc, s| acc.max(s.abs()))
}

fn assert_clean_audio(left: &[f32], right: &[f32], max_abs: f32) {
    for (idx, (&l, &r)) in left.iter().zip(right.iter()).enumerate() {
        assert!(l.is_finite(), "non-finite left sample at {idx}");
        assert!(r.is_finite(), "non-finite right sample at {idx}");
        assert!(!l.is_subnormal(), "subnormal left sample at {idx}");
        assert!(!r.is_subnormal(), "subnormal right sample at {idx}");
        assert!(
            l.abs() <= max_abs,
            "left sample out of bounds at {idx}: {l}"
        );
        assert!(
            r.abs() <= max_abs,
            "right sample out of bounds at {idx}: {r}"
        );
    }
}

fn render_chunked(
    engine: &mut AcousticDrumKitDsp,
    total_frames: usize,
    chunk_sizes: &[usize],
    events: &[DrumHitEvent],
) -> (Vec<f32>, Vec<f32>) {
    let mut out_l = vec![0.0_f32; total_frames];
    let mut out_r = vec![0.0_f32; total_frames];
    let mut cursor = 0_usize;
    let mut chunk_idx = 0_usize;
    let mut chunk_events = Vec::new();

    while cursor < total_frames {
        let len = chunk_sizes[chunk_idx % chunk_sizes.len()].min(total_frames - cursor);
        let end = cursor + len;
        chunk_events.clear();
        for ev in events {
            if ev.sample_offset >= cursor && ev.sample_offset < end {
                let mut shifted = *ev;
                shifted.sample_offset -= cursor;
                chunk_events.push(shifted);
            }
        }
        engine.process_stereo(
            &chunk_events,
            &mut out_l[cursor..end],
            &mut out_r[cursor..end],
        );
        cursor = end;
        chunk_idx += 1;
    }

    (out_l, out_r)
}

#[test]
fn rt_process_zero_heap_alloc_guard() {
    let mut engine = AcousticDrumKitDsp::new(48_000.0);
    let params = AcousticDrumDspParams::default();
    engine.update_params(&params);

    let mut out_l = [0.0_f32; 128];
    let mut out_r = [0.0_f32; 128];

    let (all_finite, energy_acc, meter_finite) = assert_no_alloc(|| {
        let mut finite_ok = true;
        let mut meter_ok = true;
        let mut energy = 0.0_f32;

        for block in 0_usize..32 {
            if block % 8 == 0 {
                engine.update_params(&params);
            }
            if block % 4 == 0 {
                engine.trigger_hit(DrumHitEvent {
                    piece_index: (block % 8) as u8,
                    velocity: 0.9,
                    strike_radius: 0.25,
                    hihat_openness: 0.5,
                    sample_offset: 0,
                });
            }
            if block == 20 {
                engine.choke_hihat(30.0);
            }

            engine.process_stereo(&[], &mut out_l, &mut out_r);
            let snap = engine.meter_snapshot();
            for &level in &snap.piece_levels {
                if !level.is_finite() {
                    meter_ok = false;
                }
            }
            if !snap.snare_sympathetic_level.is_finite() {
                meter_ok = false;
            }
            for (&l, &r) in out_l.iter().zip(out_r.iter()) {
                if !l.is_finite() || !r.is_finite() {
                    finite_ok = false;
                }
                energy += l * l + r * r;
            }
        }

        (finite_ok, energy, meter_ok)
    });

    assert_eq!(ACDRUM_DELAY_RING_LEN, 2048);
    assert_eq!(ACDRUM_MIC_CHANNELS, 10);
    assert!(all_finite);
    assert!(meter_finite);
    assert!(energy_acc > 1e-4);
}

#[test]
fn rt_and_offline_render_match_within_1e_6() {
    let sample_rate = 48_000.0;
    let total_frames = 2048_usize;
    let params = AcousticDrumDspParams::default();
    let events = vec![
        DrumHitEvent {
            piece_index: 0,
            velocity: 0.95,
            strike_radius: 0.15,
            hihat_openness: 0.5,
            sample_offset: 0,
        },
        DrumHitEvent {
            piece_index: 2,
            velocity: 0.7,
            strike_radius: 0.4,
            hihat_openness: 0.35,
            sample_offset: 113,
        },
        DrumHitEvent {
            piece_index: 1,
            velocity: 0.9,
            strike_radius: 0.25,
            hihat_openness: 0.5,
            sample_offset: 390,
        },
        DrumHitEvent {
            piece_index: 4,
            velocity: 0.8,
            strike_radius: 0.3,
            hihat_openness: 0.5,
            sample_offset: 917,
        },
    ];

    let mut rt_engine = AcousticDrumKitDsp::new(sample_rate);
    rt_engine.update_params(&params);
    let (rt_l, rt_r) = render_chunked(&mut rt_engine, total_frames, &[64, 128, 256], &events);

    let (off_l, off_r) =
        AcousticDrumKitDsp::render_offline_stereo(sample_rate, &params, &events, total_frames);

    let mut max_abs_diff = 0.0_f32;
    for i in 0..total_frames {
        let dl = (rt_l[i] - off_l[i]).abs();
        let dr = (rt_r[i] - off_r[i]).abs();
        max_abs_diff = max_abs_diff.max(dl).max(dr);
    }

    assert!(max_abs_diff <= 1e-6, "max_abs_diff was {max_abs_diff}");
    assert!(stereo_rms(&off_l, &off_r) > 1e-4);
}

#[test]
fn nan_inf_and_denormal_immunity() {
    let mut engine = AcousticDrumKitDsp::new(48_000.0);
    engine.set_sample_rate(f32::NAN);
    engine.set_sample_rate(f32::INFINITY);
    engine.set_sample_rate(f32::NEG_INFINITY);
    engine.set_sample_rate(-44_100.0);
    engine.set_sample_rate(0.0);
    engine.set_sample_rate(48_000.0);

    let mut params = AcousticDrumDspParams {
        global_bleed_scale: f32::NAN,
        master_drive: f32::INFINITY,
        room_decay_s: f32::NEG_INFINITY,
        ..AcousticDrumDspParams::default()
    };
    params.pieces[1].snare_sympathetic_gain = f32::INFINITY;
    params.pieces[0].tuning_hz = f32::NAN;
    engine.update_params(&params);

    let poison_hits = [
        DrumHitEvent {
            piece_index: 0,
            velocity: f32::NAN,
            strike_radius: f32::INFINITY,
            hihat_openness: f32::NEG_INFINITY,
            sample_offset: 0,
        },
        DrumHitEvent {
            piece_index: 1,
            velocity: -5.0,
            strike_radius: -10.0,
            hihat_openness: 5.0,
            sample_offset: 0,
        },
        DrumHitEvent {
            piece_index: 2,
            velocity: 99.0,
            strike_radius: f32::NAN,
            hihat_openness: f32::NAN,
            sample_offset: 0,
        },
        DrumHitEvent {
            piece_index: 255,
            velocity: 1.0,
            strike_radius: 0.5,
            hihat_openness: 0.5,
            sample_offset: 0,
        },
        DrumHitEvent {
            piece_index: 0,
            velocity: 1.0e-40_f32,
            strike_radius: 0.2,
            hihat_openness: 0.5,
            sample_offset: 0,
        },
    ];

    for hit in poison_hits {
        engine.trigger_hit(hit);
    }

    let mut out_l = vec![0.0_f32; 256];
    let mut out_r = vec![0.0_f32; 256];
    for _ in 0..96 {
        engine.process_stereo(&[], &mut out_l, &mut out_r);
        assert_clean_audio(&out_l, &out_r, 16.0);
    }

    engine.choke_hihat(f32::NAN);
    engine.choke_hihat(-10.0);
    engine.process_stereo(&[], &mut out_l, &mut out_r);
    assert_clean_audio(&out_l, &out_r, 16.0);
}

#[test]
fn all_8_drum_pieces_produce_distinct_audible_energy() {
    let mut engine = AcousticDrumKitDsp::new(48_000.0);
    let params = AcousticDrumDspParams::default();
    let mut signatures = Vec::with_capacity(8);

    for piece_idx in 0..8_u8 {
        engine.reset();
        engine.update_params(&params);
        engine.trigger_hit(DrumHitEvent {
            piece_index: piece_idx,
            velocity: 0.9,
            strike_radius: 0.3,
            hihat_openness: 0.65,
            sample_offset: 0,
        });

        let mut out_l = vec![0.0_f32; 4096];
        let mut out_r = vec![0.0_f32; 4096];
        engine.process_stereo(&[], &mut out_l, &mut out_r);
        assert_clean_audio(&out_l, &out_r, 8.0);

        let r = stereo_rms(&out_l, &out_r);
        let p = stereo_peak(&out_l, &out_r);
        assert!(r > 1e-4, "piece {piece_idx} RMS too low: {r}");

        let snap = engine.meter_snapshot();
        assert!(
            snap.piece_levels[piece_idx as usize] > 0.0,
            "piece {piece_idx} meter level was zero"
        );
        signatures.push((r, p));
    }

    let mut distinct_count = 0_usize;
    for i in 0..signatures.len() {
        let mut is_unique = true;
        for j in 0..i {
            let dr = (signatures[i].0 - signatures[j].0).abs();
            let dp = (signatures[i].1 - signatures[j].1).abs();
            if dr < 1e-5 && dp < 1e-5 {
                is_unique = false;
                break;
            }
        }
        if is_unique {
            distinct_count += 1;
        }
    }
    assert!(
        distinct_count >= 4,
        "expected distinct piece outputs, got {distinct_count}"
    );
}

#[test]
fn kick_hit_excites_snare_sympathetic_wires() {
    let mut engine = AcousticDrumKitDsp::new(48_000.0);
    let mut params = AcousticDrumDspParams::default();
    params.pieces[1].snare_sympathetic_gain = 0.8;
    engine.update_params(&params);

    engine.trigger_hit(DrumHitEvent {
        piece_index: 0,
        velocity: 1.0,
        strike_radius: 0.1,
        hihat_openness: 0.5,
        sample_offset: 0,
    });
    let mut out_l = vec![0.0_f32; 4096];
    let mut out_r = vec![0.0_f32; 4096];
    engine.process_stereo(&[], &mut out_l, &mut out_r);
    let excited_level = engine.meter_snapshot().snare_sympathetic_level;
    assert!(
        excited_level > 0.0,
        "expected positive snare sympathetic level, got {excited_level}"
    );

    engine.reset();
    params.pieces[1].snare_sympathetic_gain = 0.0;
    engine.update_params(&params);
    engine.trigger_hit(DrumHitEvent {
        piece_index: 0,
        velocity: 1.0,
        strike_radius: 0.1,
        hihat_openness: 0.5,
        sample_offset: 0,
    });
    engine.process_stereo(&[], &mut out_l, &mut out_r);
    let muted_level = engine.meter_snapshot().snare_sympathetic_level;
    assert!(
        muted_level == 0.0,
        "expected zero snare sympathetic level, got {muted_level}"
    );
}

#[test]
fn hihat_openness_and_choke_control_decay() {
    let total_frames = 12_000_usize;
    let tail_start = 4800_usize;
    let params = AcousticDrumDspParams::default();

    let mut open_engine = AcousticDrumKitDsp::new(48_000.0);
    open_engine.update_params(&params);
    open_engine.trigger_hit(DrumHitEvent {
        piece_index: 2,
        velocity: 0.9,
        strike_radius: 0.45,
        hihat_openness: 0.95,
        sample_offset: 0,
    });
    let mut open_l = vec![0.0_f32; total_frames];
    let mut open_r = vec![0.0_f32; total_frames];
    open_engine.process_stereo(&[], &mut open_l, &mut open_r);

    let mut closed_engine = AcousticDrumKitDsp::new(48_000.0);
    closed_engine.update_params(&params);
    closed_engine.trigger_hit(DrumHitEvent {
        piece_index: 2,
        velocity: 0.9,
        strike_radius: 0.45,
        hihat_openness: 0.05,
        sample_offset: 0,
    });
    let mut closed_l = vec![0.0_f32; total_frames];
    let mut closed_r = vec![0.0_f32; total_frames];
    closed_engine.process_stereo(&[], &mut closed_l, &mut closed_r);

    let open_tail_rms = stereo_rms(&open_l[tail_start..], &open_r[tail_start..]);
    let closed_tail_rms = stereo_rms(&closed_l[tail_start..], &closed_r[tail_start..]);
    assert!(
        open_tail_rms > closed_tail_rms * 2.0,
        "open tail {open_tail_rms} should exceed 2x closed tail {closed_tail_rms}"
    );

    let mut choked_engine = AcousticDrumKitDsp::new(48_000.0);
    choked_engine.update_params(&params);
    choked_engine.trigger_hit(DrumHitEvent {
        piece_index: 2,
        velocity: 0.9,
        strike_radius: 0.45,
        hihat_openness: 0.95,
        sample_offset: 0,
    });
    let mut choked_l = vec![0.0_f32; total_frames];
    let mut choked_r = vec![0.0_f32; total_frames];
    let burst = 1024_usize;
    choked_engine.process_stereo(&[], &mut choked_l[..burst], &mut choked_r[..burst]);
    choked_engine.choke_hihat(25.0);
    choked_engine.process_stereo(&[], &mut choked_l[burst..], &mut choked_r[burst..]);

    let late_start = 7200_usize;
    let unchoked_late = stereo_rms(&open_l[late_start..], &open_r[late_start..]);
    let choked_late = stereo_rms(&choked_l[late_start..], &choked_r[late_start..]);
    assert!(
        choked_late < unchoked_late * 0.5,
        "choked late tail {choked_late} should be < 50% of unchoked {unchoked_late}"
    );
}

#[test]
fn mic_phase_invert_changes_snare_summation_energy() {
    let mut engine = AcousticDrumKitDsp::new(48_000.0);
    let mut params = AcousticDrumDspParams::default();
    let hit = DrumHitEvent {
        piece_index: 1,
        velocity: 0.95,
        strike_radius: 0.25,
        hihat_openness: 0.5,
        sample_offset: 0,
    };

    params.mics[2].phase_invert = false;
    engine.update_params(&params);
    engine.trigger_hit(hit);
    let mut norm_l = vec![0.0_f32; 4096];
    let mut norm_r = vec![0.0_f32; 4096];
    engine.process_stereo(&[], &mut norm_l, &mut norm_r);
    let rms_norm = stereo_rms(&norm_l, &norm_r);
    let peak_norm = stereo_peak(&norm_l, &norm_r);

    engine.reset();
    params.mics[2].phase_invert = true;
    engine.update_params(&params);
    engine.trigger_hit(hit);
    let mut inv_l = vec![0.0_f32; 4096];
    let mut inv_r = vec![0.0_f32; 4096];
    engine.process_stereo(&[], &mut inv_l, &mut inv_r);
    let rms_inv = stereo_rms(&inv_l, &inv_r);
    let peak_inv = stereo_peak(&inv_l, &inv_r);

    let rms_rel = (rms_norm - rms_inv).abs() / rms_norm.max(1e-6);
    let peak_rel = (peak_norm - peak_inv).abs() / peak_norm.max(1e-6);
    assert!(
        rms_rel > 0.05 || peak_rel > 0.05,
        "expected >5% difference from phase invert, got rms_rel={rms_rel}, peak_rel={peak_rel}"
    );
}

#[test]
fn bleed_scale_controls_cross_mic_bleed_matrix() {
    let mut engine = AcousticDrumKitDsp::new(48_000.0);
    let mut params = AcousticDrumDspParams::default();
    let hits = [
        DrumHitEvent {
            piece_index: 0,
            velocity: 0.95,
            strike_radius: 0.1,
            hihat_openness: 0.5,
            sample_offset: 0,
        },
        DrumHitEvent {
            piece_index: 1,
            velocity: 0.9,
            strike_radius: 0.25,
            hihat_openness: 0.5,
            sample_offset: 64,
        },
        DrumHitEvent {
            piece_index: 2,
            velocity: 0.85,
            strike_radius: 0.4,
            hihat_openness: 0.8,
            sample_offset: 128,
        },
    ];

    params.global_bleed_scale = 0.0;
    engine.update_params(&params);
    let mut out_l = vec![0.0_f32; 4096];
    let mut out_r = vec![0.0_f32; 4096];
    engine.process_stereo(&hits, &mut out_l, &mut out_r);
    let zero_matrix = engine.meter_snapshot().bleed_energy_matrix;
    for (i, row) in zero_matrix.iter().enumerate() {
        for (j, &cell) in row.iter().enumerate() {
            if i != j {
                assert!(
                    cell == 0.0,
                    "expected zero off-diagonal bleed at ({i}, {j}), got {cell}"
                );
            }
        }
    }

    engine.reset();
    params.global_bleed_scale = 1.0;
    engine.update_params(&params);
    engine.process_stereo(&hits, &mut out_l, &mut out_r);
    let active_matrix = engine.meter_snapshot().bleed_energy_matrix;
    let mut off_diag_sum = 0.0_f32;
    let mut non_zero_off_diag = 0_usize;
    for (i, row) in active_matrix.iter().enumerate() {
        for (j, &cell) in row.iter().enumerate() {
            if i != j && cell > 0.0 {
                off_diag_sum += cell;
                non_zero_off_diag += 1;
            }
        }
    }
    assert!(non_zero_off_diag > 0);
    assert!(off_diag_sum > 0.0);
}

#[test]
fn multi_sample_rate_44100_48000_96000_stability() {
    let sample_rates = [44_100.0_f32, 48_000.0_f32, 96_000.0_f32];
    let params = AcousticDrumDspParams::default();

    for sr in sample_rates {
        let mut engine = AcousticDrumKitDsp::new(sr);
        engine.update_params(&params);

        let active_frames = (sr * 0.15) as usize;
        let tail_frames = (sr * 0.5) as usize;
        let total_frames = active_frames + tail_frames;

        let groove = [
            DrumHitEvent {
                piece_index: 0,
                velocity: 0.9,
                strike_radius: 0.15,
                hihat_openness: 0.5,
                sample_offset: 0,
            },
            DrumHitEvent {
                piece_index: 1,
                velocity: 0.85,
                strike_radius: 0.25,
                hihat_openness: 0.5,
                sample_offset: (sr * 0.04) as usize,
            },
            DrumHitEvent {
                piece_index: 2,
                velocity: 0.75,
                strike_radius: 0.4,
                hihat_openness: 0.3,
                sample_offset: (sr * 0.08) as usize,
            },
        ];

        let (out_l, out_r) = render_chunked(&mut engine, total_frames, &[128, 256], &groove);
        assert_clean_audio(&out_l, &out_r, 4.0);

        let active_rms = stereo_rms(&out_l[..active_frames], &out_r[..active_frames]);
        let late_start = total_frames - (sr * 0.1) as usize;
        let late_rms = stereo_rms(&out_l[late_start..], &out_r[late_start..]);

        assert!(
            active_rms > 1e-4,
            "sr {sr} active RMS too low: {active_rms}"
        );
        assert!(
            late_rms < active_rms,
            "sr {sr} did not decay: late={late_rms}, active={active_rms}"
        );
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/acoustic_drum_kit_dsp");
    let expected: BTreeSet<&str> = [
        "mod.rs",
        "membrane_shell.rs",
        "snare_wires.rs",
        "cymbal_hihat.rs",
        "mic_bleed_mixer.rs",
        "engine.rs",
        "tests.rs",
    ]
    .into_iter()
    .collect();

    let tok_line = concat!("/", "/");
    let tok_open = concat!("/", "*");
    let tok_close = concat!("*", "/");
    let tok_u = concat!("un", "safe");
    let tok_e = concat!("ex", "tern");
    let tok_hm = concat!("Hash", "Map");
    let tok_hs = concat!("Hash", "Set");
    let tok_uw = concat!(".un", "wrap(");
    let tok_ex = concat!(".ex", "pect(");
    let tok_pn = concat!("pan", "ic!(");
    let tok_td = concat!("to", "do!(");
    let tok_ui = concat!("unimple", "mented!(");

    let forbidden_all = [tok_line, tok_open, tok_close, tok_u, tok_e, tok_hm, tok_hs];
    let forbidden_prod = [tok_uw, tok_ex, tok_pn, tok_td, tok_ui];

    let read_dir_res = fs::read_dir(&dir);
    assert!(read_dir_res.is_ok(), "failed to read {}", dir.display());
    let mut found = BTreeSet::new();

    if let Ok(entries) = read_dir_res {
        for entry_res in entries {
            assert!(entry_res.is_ok(), "failed to read dir entry");
            if let Ok(entry) = entry_res {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) != Some("rs") {
                    continue;
                }
                let Some(name_str) = path.file_name().and_then(|s| s.to_str()) else {
                    continue;
                };
                let name = name_str.to_string();
                found.insert(name.clone());

                let content_res = fs::read_to_string(&path);
                assert!(content_res.is_ok(), "failed to read {name}");
                if let Ok(content) = content_res {
                    for token in forbidden_all {
                        assert!(!content.contains(token), "forbidden token found in {name}");
                    }
                    if name != "tests.rs" {
                        for token in forbidden_prod {
                            assert!(
                                !content.contains(token),
                                "forbidden prod token found in {name}"
                            );
                        }
                    }
                }
            }
        }
    }

    for req in expected {
        assert!(found.contains(req), "missing expected file: {req}");
    }
}

#[test]
fn mic_solo_and_mute_routing() {
    let mut engine = AcousticDrumKitDsp::new(48_000.0);
    let mut params = AcousticDrumDspParams::default();
    let hit = DrumHitEvent {
        piece_index: 1,
        velocity: 0.9,
        strike_radius: 0.2,
        hihat_openness: 0.5,
        sample_offset: 0,
    };

    engine.update_params(&params);
    engine.trigger_hit(hit);
    let mut base_l = vec![0.0_f32; 2048];
    let mut base_r = vec![0.0_f32; 2048];
    engine.process_stereo(&[], &mut base_l, &mut base_r);
    let base_rms = stereo_rms(&base_l, &base_r);
    assert!(base_rms > 1e-4);

    engine.reset();
    for mic in &mut params.mics {
        mic.muted = true;
        mic.solo = false;
    }
    engine.update_params(&params);
    engine.trigger_hit(hit);
    let mut mute_l = vec![0.0_f32; 2048];
    let mut mute_r = vec![0.0_f32; 2048];
    engine.process_stereo(&[], &mut mute_l, &mut mute_r);
    assert!(stereo_rms(&mute_l, &mute_r) <= 1e-6);

    engine.reset();
    for mic in &mut params.mics {
        mic.muted = false;
        mic.solo = false;
    }
    params.mics[0].solo = true;
    engine.update_params(&params);
    engine.trigger_hit(hit);
    let mut solo_l = vec![0.0_f32; 2048];
    let mut solo_r = vec![0.0_f32; 2048];
    engine.process_stereo(&[], &mut solo_l, &mut solo_r);
    let diff: Vec<f32> = base_l
        .iter()
        .zip(solo_l.iter())
        .map(|(a, b)| a - b)
        .collect();
    assert!(rms(&diff) > 1e-5);
}

#[test]
fn shell_materials_and_room_profiles_differentiate_output() {
    let hit = DrumHitEvent {
        piece_index: 1,
        velocity: 0.9,
        strike_radius: 0.25,
        hihat_openness: 0.5,
        sample_offset: 0,
    };

    let mut params_a = AcousticDrumDspParams::default();
    params_a.pieces[1].shell_material_index = 0;
    params_a.room_profile_index = 0;
    let (a_l, a_r) = AcousticDrumKitDsp::render_offline_stereo(48_000.0, &params_a, &[hit], 4096);

    let mut params_b = AcousticDrumDspParams::default();
    params_b.pieces[1].shell_material_index = 4;
    params_b.room_profile_index = 3;
    let (b_l, b_r) = AcousticDrumKitDsp::render_offline_stereo(48_000.0, &params_b, &[hit], 4096);

    assert_clean_audio(&a_l, &a_r, 8.0);
    assert_clean_audio(&b_l, &b_r, 8.0);
    let diff: Vec<f32> = a_l
        .iter()
        .zip(b_l.iter())
        .chain(a_r.iter().zip(b_r.iter()))
        .map(|(x, y)| x - y)
        .collect();
    assert!(rms(&diff) > 1e-4);
}
