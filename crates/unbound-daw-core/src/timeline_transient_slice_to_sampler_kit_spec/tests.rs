use super::*;

fn synth_drum_loop(sample_rate: u32, bpm: f64, hit_positions_beats: &[f64]) -> Vec<f32> {
    let total_beats = hit_positions_beats.iter().copied().fold(0.0_f64, f64::max) + 1.0;
    let total_frames = ((total_beats * 60.0 / bpm) * f64::from(sample_rate)).round() as usize;
    let mut buf = vec![0.0_f32; total_frames];
    for (idx, &beat) in hit_positions_beats.iter().enumerate() {
        let start = ((beat * 60.0 / bpm) * f64::from(sample_rate)).round() as usize;
        let hit_len = (f64::from(sample_rate) * 0.12) as usize;
        let freq = 90.0 + (idx as f64) * 35.0;
        let amp = if idx % 2 == 0 { 0.9 } else { 0.55 };
        for n in 0..hit_len {
            if start + n >= total_frames {
                break;
            }
            let t = (n as f64) / f64::from(sample_rate);
            let env = (-t * 28.0).exp();
            let val = amp * env * (2.0 * core::f64::consts::PI * freq * t).sin();
            buf[start + n] += val as f32;
        }
    }
    buf
}

#[test]
fn detects_transients_and_respects_sensitivity() {
    let sr = 48000;
    let bpm = 120.0;
    let audio = synth_drum_loop(sr, bpm, &[0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0]);

    let low = TransientSliceConfig {
        sensitivity: 0.25,
        ..TransientSliceConfig::drums_tight(sr, bpm)
    };
    let high = TransientSliceConfig {
        sensitivity: 0.85,
        ..TransientSliceConfig::drums_tight(sr, bpm)
    };

    let low_tr = detect_transients(&audio, &low).unwrap_or_default();
    let high_tr = detect_transients(&audio, &high).unwrap_or_default();

    assert!(!high_tr.is_empty());
    assert!(high_tr.len() >= low_tr.len());
    for pair in high_tr.windows(2) {
        assert!(pair[1].aligned_frame > pair[0].aligned_frame);
    }
}

#[test]
fn aligns_to_zero_crossing_with_polarity_control() {
    let mut wave = Vec::with_capacity(200);
    for i in 0..200 {
        let phase = (i as f64) * 2.0 * core::f64::consts::PI / 32.0;
        wave.push(phase.sin() as f32);
    }

    let (nearest_idx, found_nearest) =
        align_to_zero_crossing(&wave, 18, 12, ZeroCrossPolicy::Nearest, 0, wave.len() - 1);
    assert!(found_nearest);
    assert!(nearest_idx.abs_diff(16) <= 1);

    let (rising_idx, found_rising) =
        align_to_zero_crossing(&wave, 30, 12, ZeroCrossPolicy::Rising, 0, wave.len() - 1);
    assert!(found_rising);
    assert!(wave[rising_idx - 1] <= 0.0 && wave[rising_idx] > 0.0);

    let (falling_idx, found_falling) =
        align_to_zero_crossing(&wave, 14, 12, ZeroCrossPolicy::Falling, 0, wave.len() - 1);
    assert!(found_falling);
    assert!(wave[falling_idx - 1] >= 0.0 && wave[falling_idx] < 0.0);

    let (disabled_idx, found_disabled) =
        align_to_zero_crossing(&wave, 18, 12, ZeroCrossPolicy::Disabled, 0, wave.len() - 1);
    assert!(!found_disabled);
    assert_eq!(disabled_idx, 18);
}

#[test]
fn applies_anti_click_micro_fades_and_clamps_short_slices() {
    let spec = MicroFadeSpec {
        fade_in_ms: 5.0,
        fade_out_ms: 10.0,
        max_slice_ratio: 0.25,
        curve: FadeCurveKind::EqualPower,
        protect_attack_transient: false,
    };
    let plan = spec.plan_for_slice(48000, 100);
    assert!(plan.clamped_by_length);
    assert_eq!(plan.fade_in_frames, 25);
    assert_eq!(plan.fade_out_frames, 25);

    let constant = vec![0.8_f32; 100];
    let faded = apply_micro_fades(&constant, &plan);
    assert_eq!(faded.len(), 100);
    assert!(faded[0].abs() < 1.0e-6);
    assert!(faded[99].abs() < 1.0e-6);
    assert!((faded[50] - 0.8).abs() < 1.0e-5);
}

#[test]
fn builds_sampler_kit_and_handles_pad_overflow_policies() {
    let sr = 48000;
    let audio = synth_drum_loop(sr, 120.0, &[0.0, 0.5, 1.0, 1.5, 2.0, 2.5]);
    let cfg = TransientSliceConfig::drums_tight(sr, 120.0);
    let (_, slices) = slice_audio_buffer(&audio, &cfg).unwrap_or_default();
    assert!(slices.len() >= 4);

    let err_pad_cfg = SamplerPadConfig {
        layout: PadMappingLayout::CustomTable(vec![36, 37]),
        overflow_policy: PadOverflowPolicy::Error,
        ..SamplerPadConfig::default()
    };
    let err = build_sampler_kit(&slices, sr, audio.len(), &err_pad_cfg);
    assert!(matches!(err, Err(SliceToSamplerError::PadOverflow { .. })));

    let trunc_cfg = SamplerPadConfig {
        layout: PadMappingLayout::CustomTable(vec![36, 37]),
        overflow_policy: PadOverflowPolicy::TruncateToCapacity,
        ..SamplerPadConfig::default()
    };
    let trunc_kit = build_sampler_kit(&slices, sr, audio.len(), &trunc_cfg);
    assert!(trunc_kit.is_ok());
    if let Ok(kit) = trunc_kit {
        assert_eq!(kit.pads.len(), 2);
        assert_eq!(kit.truncated_slice_count, slices.len() - 2);
    }

    let merge_cfg = SamplerPadConfig {
        layout: PadMappingLayout::CustomTable(vec![36, 37]),
        overflow_policy: PadOverflowPolicy::MergeTailIntoLastPad,
        ..SamplerPadConfig::default()
    };
    let merge_kit = build_sampler_kit(&slices, sr, audio.len(), &merge_cfg);
    assert!(merge_kit.is_ok());
    if let Ok(kit) = merge_kit {
        assert_eq!(kit.pads.len(), 2);
        assert_eq!(kit.merged_tail_slice_ids.len(), slices.len() - 2);
        if let Some(last_pad) = kit.pads.get(&37) {
            assert_eq!(last_pad.end_frame, slices[slices.len() - 1].end_frame);
        }
    }
}

#[test]
fn generates_companion_midi_groove_with_quantize_and_swing() {
    let sr = 48000;
    let bpm = 120.0;
    let audio = synth_drum_loop(sr, bpm, &[0.0, 0.52, 1.01, 1.49]);
    let request = SliceToSamplerRequest {
        slice_config: TransientSliceConfig {
            include_leading_region: false,
            ..TransientSliceConfig::drums_tight(sr, bpm)
        },
        pad_config: SamplerPadConfig {
            layout: PadMappingLayout::WhiteKeysOnly { root_note: 36 },
            auto_choke_group_for_short_tails: Some(1),
            short_tail_threshold_ms: 500.0,
            ..SamplerPadConfig::default()
        },
        midi_config: MidiGrooveConfig {
            midi_channel: 9,
            quantize_grid: QuantizeGrid::Eighth,
            quantize_strength: 1.0,
            swing_ratio: 0.62,
            velocity_curve: VelocityMapCurve::Hard,
            ..MidiGrooveConfig::default()
        },
    };

    let plan_res = build_slice_to_sampler_plan(&audio, &request);
    assert!(plan_res.is_ok());
    if let Ok(plan) = plan_res {
        assert!(verify_plan_invariants(&plan).is_ok());
        assert_eq!(plan.summary.slice_count, plan.summary.mapped_pad_count);
        assert_eq!(plan.summary.mapped_pad_count, plan.summary.midi_event_count);
        assert!(!plan.groove.groove_offsets_by_step.is_empty());
        assert!(plan.groove.events.iter().all(|e| e.velocity >= 28));
        assert!(plan.groove.events.iter().all(|e| e.channel == 9));

        let exported = export_slice_audio_regions(&audio, &plan.kit);
        assert!(exported.is_ok());
        if let Ok(regions) = exported {
            assert_eq!(regions.len(), plan.kit.pads.len());
            for pcm in regions.values() {
                assert!(!pcm.is_empty());
            }
        }
    }
}

#[test]
fn remaps_root_note_and_rejects_out_of_bounds_shift() {
    let sr = 48000;
    let audio = synth_drum_loop(sr, 120.0, &[0.0, 1.0, 2.0]);
    let request = SliceToSamplerRequest::default();
    let plan_res = build_slice_to_sampler_plan(&audio, &request);
    assert!(plan_res.is_ok());
    if let Ok(plan) = plan_res {
        let shifted = remap_kit_root_note(&plan.kit, &plan.groove, 12);
        assert!(shifted.is_ok());
        if let Ok((new_kit, new_groove)) = shifted {
            for (&old_note, old_pad) in &plan.kit.pads {
                assert!(new_kit.pads.contains_key(&(old_note + 12)));
                assert_eq!(
                    new_kit.slice_to_note.get(&old_pad.slice_id),
                    Some(&(old_note + 12))
                );
            }
            for (old_ev, new_ev) in plan.groove.events.iter().zip(new_groove.events.iter()) {
                assert_eq!(new_ev.note, old_ev.note + 12);
            }
        }

        let oob = remap_kit_root_note(&plan.kit, &plan.groove, -60);
        assert!(matches!(oob, Err(SliceToSamplerError::InvalidKitOffset)));
    }
}

#[test]
fn validates_errors_in_simplified_chinese_and_keeps_determinism() {
    let bad_empty = build_slice_to_sampler_plan(&[], &SliceToSamplerRequest::default());
    assert!(matches!(
        bad_empty,
        Err(SliceToSamplerError::EmptyAudioBuffer)
    ));
    if let Err(err) = bad_empty {
        assert!(err.to_string().contains("空"));
    }

    let bad_nan = vec![0.0_f32, f32::NAN, 0.2];
    let nan_res = detect_transients(&bad_nan, &TransientSliceConfig::default());
    assert!(matches!(
        nan_res,
        Err(SliceToSamplerError::NonFiniteSample(1))
    ));
    if let Err(err) = nan_res {
        assert!(err.to_string().contains("非有限"));
    }

    let bad_cfg = TransientSliceConfig {
        tempo_bpm: 5.0,
        ..TransientSliceConfig::default()
    };
    let cfg_res = detect_transients(&[0.0; 128], &bad_cfg);
    assert!(matches!(cfg_res, Err(SliceToSamplerError::InvalidTempoBpm)));

    let bad_midi = MidiGrooveConfig {
        midi_channel: 16,
        ..MidiGrooveConfig::default()
    };
    let midi_err = bad_midi.validate();
    assert!(matches!(
        midi_err,
        Err(SliceToSamplerError::InvalidMidiChannel(16))
    ));

    let sr = 48000;
    let audio = synth_drum_loop(sr, 128.0, &[0.0, 0.5, 1.0, 1.75]);
    let req = SliceToSamplerRequest {
        slice_config: TransientSliceConfig::percussion_balanced(sr, 128.0),
        pad_config: SamplerPadConfig {
            layout: PadMappingLayout::GmDrumRow { root_note: 36 },
            ..SamplerPadConfig::default()
        },
        midi_config: MidiGrooveConfig::default(),
    };
    let p1 = build_slice_to_sampler_plan(&audio, &req);
    let p2 = build_slice_to_sampler_plan(&audio, &req);
    assert!(p1.is_ok() && p2.is_ok());
    if let (Ok(a), Ok(b)) = (p1, p2) {
        assert_eq!(a.summary.fingerprint_hex, b.summary.fingerprint_hex);
        assert_eq!(a.slices, b.slices);
        assert_eq!(a.groove, b.groove);
    }
}
