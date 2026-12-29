use std::f64::consts::TAU;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::id::AudioAssetId;
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::nodes::NoteSource;
use unbound_daw_dsp::nodes::granular::{
    GranularBuiltinSource, GranularCloudSnapshot, GranularParams, GranularSourceBuffer,
    GranularSynth, GranularWindowKind, HASH_DENSITY_HZ, HASH_FREEZE, HASH_GAIN, HASH_GRAIN_SIZE_MS,
    HASH_PITCH_SEMITONES, HASH_POSITION, HASH_REVERSE_PROB, HASH_SCAN_SPEED, HASH_SPRAY_PAN,
    HASH_SPRAY_PITCH_CENTS, HASH_SPRAY_POS, HASH_STEREO_WIDTH, HASH_WINDOW_KIND, MAX_GRAINS,
    NODE_KIND_SYNTH_GRANULAR, build_synth_granular_descriptor,
};
use unbound_daw_dsp::{
    BLOCK_FRAMES, DecodedAudioAsset, NodeCategory, PORT_AUDIO_OUT, PORT_MIDI_IN, RenderSeed,
    analyze_stereo_slices_detailed,
};

fn compute_rms(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    (sum_sq / (samples.len() as f64)).sqrt()
}

fn estimate_dominant_freq_hz(samples: &[f32], sample_rate_hz: f64, candidates_hz: &[f64]) -> f64 {
    let n = samples.len();
    let mut best_freq = 0.0;
    let mut best_mag = -1.0;
    for &freq in candidates_hz {
        let mut re = 0.0_f64;
        let mut im = 0.0_f64;
        let omega = TAU * freq / sample_rate_hz;
        for (i, &s) in samples.iter().enumerate() {
            let w = 0.5 * (1.0 - (TAU * (i as f64) / ((n.saturating_sub(1)).max(1) as f64)).cos());
            let v = f64::from(s) * w;
            let angle = omega * (i as f64);
            re += v * angle.cos();
            im -= v * angle.sin();
        }
        let mag = (re * re + im * im).sqrt();
        if mag > best_mag {
            best_mag = mag;
            best_freq = freq;
        }
    }
    best_freq
}

#[test]
fn m7_granular_descriptor_and_whitebox_metadata_contract() {
    let desc = build_synth_granular_descriptor().expect("granular descriptor must exist");
    assert_eq!(desc.kind.as_str(), NODE_KIND_SYNTH_GRANULAR);
    assert_eq!(desc.display_name, "颗粒纹理合成器");
    assert_eq!(desc.category, NodeCategory::Instrument);
    assert_eq!(desc.ports.len(), 2);
    assert_eq!(desc.ports[0].name.as_str(), PORT_MIDI_IN);
    assert_eq!(desc.ports[1].name.as_str(), PORT_AUDIO_OUT);

    let required_keys = [
        "density_hz",
        "grain_size_ms",
        "position",
        "scan_speed",
        "freeze",
        "pitch_semitones",
        "spray_pos",
        "spray_pitch_cents",
        "spray_pan",
        "stereo_width",
        "window_kind",
        "reverse_prob",
        "attack_ms",
        "decay_ms",
        "sustain",
        "release_ms",
        "gain",
    ];
    for key in required_keys {
        let meta = desc
            .param(key)
            .unwrap_or_else(|| panic!("missing parameter metadata: {key}"));
        assert!(!meta.display_name.is_empty());
        assert!(!meta.group.is_empty());
    }

    let spec = desc.to_node_spec();
    assert_eq!(spec.kind.as_str(), NODE_KIND_SYNTH_GRANULAR);
    assert_eq!(spec.params.len(), desc.params.len());
}

#[test]
fn m7_granular_realtime_zero_alloc_under_full_pool_and_modulation() {
    let params = GranularParams {
        density_hz: 180.0,
        grain_size_ms: 280.0,
        position: 0.2,
        scan_speed: 0.6,
        pitch_semitones: 2.0,
        spray_pos: 0.25,
        spray_pitch_cents: 45.0,
        spray_pan: 0.9,
        reverse_prob: 0.4,
        freeze: false,
        window_kind: GranularWindowKind::Hann,
        attack_ms: 10.0,
        decay_ms: 80.0,
        sustain: 0.9,
        release_ms: 120.0,
        stereo_width: 0.9,
        gain: 0.9,
    };
    let mut synth = GranularSynth::new(params, 48_000.0, RenderSeed::new(267));
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];
    let mut snapshot = GranularCloudSnapshot::empty();
    let mut max_seen_grains = 0usize;
    let mut peak_abs = 0.0_f64;

    assert_no_alloc(|| {
        for note in [48_u8, 52, 55, 60, 64, 67, 71, 72] {
            synth.note_on(note, 115, NoteSource::Sequence);
        }

        for block in 0..160_usize {
            let phase = (block as f64) / 160.0;
            synth.set_float_param_by_hash(HASH_DENSITY_HZ, 60.0 + 140.0 * phase);
            synth.set_float_param_by_hash(HASH_GRAIN_SIZE_MS, 40.0 + 200.0 * (1.0 - phase));
            synth.set_float_param_by_hash(HASH_POSITION, (phase * 1.7).fract());
            synth.set_float_param_by_hash(HASH_SCAN_SPEED, -1.5 + 3.0 * phase);
            synth.set_float_param_by_hash(HASH_PITCH_SEMITONES, -12.0 + 24.0 * phase);
            synth.set_float_param_by_hash(HASH_SPRAY_POS, 0.05 + 0.35 * phase);
            synth.set_float_param_by_hash(HASH_SPRAY_PITCH_CENTS, 120.0 * phase);
            synth.set_float_param_by_hash(HASH_SPRAY_PAN, phase);
            synth
                .set_float_param_by_hash(HASH_REVERSE_PROB, if block % 2 == 0 { 0.0 } else { 1.0 });
            synth.set_float_param_by_hash(HASH_FREEZE, if block % 5 == 0 { 1.0 } else { 0.0 });
            synth.set_float_param_by_hash(HASH_WINDOW_KIND, (block % 4) as f64);
            synth.set_float_param_by_hash(HASH_STEREO_WIDTH, 0.3 + 0.7 * phase);
            synth.set_float_param_by_hash(HASH_GAIN, 0.85);

            synth.render_range(&mut out_l, &mut out_r, 0, BLOCK_FRAMES);
            synth.fill_grain_snapshot(&mut snapshot);
            if snapshot.active_count > max_seen_grains {
                max_seen_grains = snapshot.active_count;
            }
            for i in 0..BLOCK_FRAMES {
                let l = out_l[i];
                let r = out_r[i];
                assert!(l.is_finite() && r.is_finite());
                assert!(l.abs() <= 1.0 && r.abs() <= 1.0);
                peak_abs = peak_abs.max(l.abs()).max(r.abs());
            }
        }

        synth.all_notes_off();
        synth.hard_fade(64);
        synth.render_range(&mut out_l, &mut out_r, 0, BLOCK_FRAMES);
    });

    assert!(max_seen_grains >= MAX_GRAINS / 2);
    assert!(peak_abs > 0.05);
}

#[test]
fn m7_granular_dual_path_and_seed_determinism_bit_exact() {
    let params = GranularParams {
        density_hz: 42.0,
        grain_size_ms: 95.0,
        position: 0.15,
        scan_speed: 0.35,
        pitch_semitones: 3.5,
        spray_pos: 0.12,
        spray_pitch_cents: 25.0,
        spray_pan: 0.8,
        reverse_prob: 0.35,
        freeze: false,
        window_kind: GranularWindowKind::Gaussian,
        attack_ms: 15.0,
        decay_ms: 120.0,
        sustain: 0.85,
        release_ms: 200.0,
        stereo_width: 0.9,
        gain: 0.85,
    };
    let sr = 48_000.0;
    let total_frames = 12_288;
    let seed_a = RenderSeed::new(0x1234_5678_9ABC_DEF0);
    let seed_b = RenderSeed::new(0x0FED_CBA9_8765_4321);

    let mut offline_synth = GranularSynth::new(params, sr, seed_a);
    offline_synth.note_on(60, 112, NoteSource::Sequence);
    offline_synth.note_on(67, 98, NoteSource::Sequence);
    let (off_l, off_r) = offline_synth.render_offline(total_frames);

    let mut rt_synth = GranularSynth::new(params, sr, seed_a);
    rt_synth.note_on(60, 112, NoteSource::Sequence);
    rt_synth.note_on(67, 98, NoteSource::Sequence);
    let mut rt_l = Vec::with_capacity(total_frames);
    let mut rt_r = Vec::with_capacity(total_frames);
    let split_pattern = [7_usize, 19, 37, 65, 11, 53, 3, 61, 128];
    let mut produced = 0usize;
    let mut pat_idx = 0usize;
    let mut block_l = [0.0_f64; BLOCK_FRAMES];
    let mut block_r = [0.0_f64; BLOCK_FRAMES];
    while produced < total_frames {
        let step = split_pattern[pat_idx % split_pattern.len()].min(total_frames - produced);
        let offset = (pat_idx * 5) % (BLOCK_FRAMES - step + 1);
        rt_synth.render_range(&mut block_l, &mut block_r, offset, offset + step);
        for i in offset..(offset + step) {
            rt_l.push(block_l[i] as f32);
            rt_r.push(block_r[i] as f32);
        }
        produced += step;
        pat_idx += 1;
    }

    assert_eq!(off_l.len(), rt_l.len());
    let mut max_abs_diff = 0.0_f64;
    for i in 0..total_frames {
        let dl = (f64::from(off_l[i]) - f64::from(rt_l[i])).abs();
        let dr = (f64::from(off_r[i]) - f64::from(rt_r[i])).abs();
        max_abs_diff = max_abs_diff.max(dl).max(dr);
    }
    assert_eq!(max_abs_diff, 0.0);

    let mut seed_b_synth = GranularSynth::new(params, sr, seed_b);
    seed_b_synth.note_on(60, 112, NoteSource::Sequence);
    seed_b_synth.note_on(67, 98, NoteSource::Sequence);
    let (b_l, b_r) = seed_b_synth.render_offline(total_frames);

    let mut diff_energy = 0.0_f64;
    for i in 0..total_frames {
        let dl = f64::from(off_l[i]) - f64::from(b_l[i]);
        let dr = f64::from(off_r[i]) - f64::from(b_r[i]);
        diff_energy += dl * dl + dr * dr;
    }
    assert!(diff_energy > 1.0);
}

#[test]
fn m7_granular_all_windows_click_free_and_clean_acoustics() {
    let sr = 48_000.0;
    let total_frames = 36_000;
    for window_kind in GranularWindowKind::ALL {
        let params = GranularParams {
            density_hz: 28.0,
            grain_size_ms: 80.0,
            position: 0.2,
            scan_speed: 0.2,
            pitch_semitones: 0.0,
            spray_pos: 0.06,
            spray_pitch_cents: 8.0,
            spray_pan: 0.6,
            reverse_prob: 0.2,
            freeze: false,
            window_kind,
            attack_ms: 25.0,
            decay_ms: 150.0,
            sustain: 0.85,
            release_ms: 250.0,
            stereo_width: 0.85,
            gain: 0.85,
        };
        let mut synth = GranularSynth::with_builtin_waveform(
            params,
            sr,
            RenderSeed::new(404),
            GranularBuiltinSource::HarmonicPad,
            2.0,
        );
        synth.note_on(60, 115, NoteSource::Sequence);
        let (left, right) = synth.render_offline(total_frames);
        let report =
            analyze_stereo_slices_detailed(&left, &right, SampleRate::new(48_000).unwrap());

        assert_eq!(report.core.nan_inf_count, 0);
        assert_eq!(report.core.clip_sample_count, 0);
        assert!(report.core.peak_abs <= 1.0);
        assert!(report.core.rms_abs > 0.02);
        assert!(report.core.dc_offset_l.abs() < 0.01);
        assert!(report.core.dc_offset_r.abs() < 0.01);
        assert!(
            report.core.max_step_delta < 0.25,
            "window {:?} had excessive step delta {}",
            window_kind,
            report.core.max_step_delta
        );
    }
}

#[test]
fn m7_granular_pitch_shift_and_midi_tracking_shift_spectral_peak() {
    let sr = 48_000.0;
    let candidates = [220.0, 330.0, 440.0, 660.0, 880.0];

    let measure_peak = |midi_note: u8, pitch_semitones: f64| -> f64 {
        let params = GranularParams {
            density_hz: 20.0,
            grain_size_ms: 140.0,
            position: 0.1,
            scan_speed: 0.0,
            pitch_semitones,
            spray_pos: 0.0,
            spray_pitch_cents: 0.0,
            spray_pan: 0.0,
            reverse_prob: 0.0,
            freeze: true,
            window_kind: GranularWindowKind::Hann,
            attack_ms: 10.0,
            decay_ms: 50.0,
            sustain: 1.0,
            release_ms: 100.0,
            stereo_width: 0.0,
            gain: 0.9,
        };
        let mut synth = GranularSynth::with_builtin_waveform(
            params,
            sr,
            RenderSeed::new(99),
            GranularBuiltinSource::PureSine440,
            1.5,
        );
        synth.note_on(midi_note, 120, NoteSource::Sequence);
        let (left, _right) = synth.render_offline(36_000);
        estimate_dominant_freq_hz(&left[8_000..32_000], sr, &candidates)
    };

    assert_eq!(measure_peak(69, 0.0), 440.0);
    assert_eq!(measure_peak(69, 12.0), 880.0);
    assert_eq!(measure_peak(69, -12.0), 220.0);
    assert_eq!(measure_peak(81, 0.0), 880.0);
}

#[test]
fn m7_granular_freeze_sustains_stable_cloud_while_unfrozen_scans_past() {
    let sr = 48_000.0;
    let total_src_frames = 96_000;
    let burst_frames = 14_400;
    let mut src_l = vec![0.0_f32; total_src_frames];
    let mut src_r = vec![0.0_f32; total_src_frames];
    for i in 0..burst_frames {
        let t = (i as f64) / sr;
        let s = (0.7 * (TAU * 330.0 * t).sin() + 0.25 * (TAU * 660.0 * t).sin()) as f32;
        src_l[i] = s;
        src_r[i] = s;
    }
    let source = GranularSourceBuffer::from_stereo_slices(&src_l, &src_r, sr, 60);

    let base_params = GranularParams {
        density_hz: 32.0,
        grain_size_ms: 70.0,
        position: 0.05,
        scan_speed: 1.0,
        pitch_semitones: 0.0,
        spray_pos: 0.01,
        spray_pitch_cents: 4.0,
        spray_pan: 0.3,
        reverse_prob: 0.0,
        freeze: true,
        window_kind: GranularWindowKind::Tukey,
        attack_ms: 10.0,
        decay_ms: 50.0,
        sustain: 1.0,
        release_ms: 100.0,
        stereo_width: 0.5,
        gain: 0.9,
    };

    let mut frozen_synth =
        GranularSynth::with_source_buffer(base_params, sr, RenderSeed::new(777), source.clone());
    frozen_synth.note_on(60, 120, NoteSource::Sequence);
    let (f_l, f_r) = frozen_synth.render_offline(96_000);
    let frozen_early_rms = compute_rms(&f_l[12_000..36_000]);
    let frozen_late_rms = compute_rms(&f_l[60_000..90_000]);
    let frozen_snap = frozen_synth.capture_grain_snapshot();
    assert!(frozen_snap.frozen);
    assert!((f64::from(frozen_snap.playhead_position) - 0.05).abs() < 1e-3);
    assert!(frozen_early_rms > 0.05);
    assert!(frozen_late_rms > 0.05);
    let ratio = frozen_late_rms / frozen_early_rms.max(1e-9);
    assert!((0.6..=1.5).contains(&ratio));
    assert!(compute_rms(&f_r[60_000..90_000]) > 0.05);

    let unfrozen_params = GranularParams {
        freeze: false,
        ..base_params
    };
    let mut scanning_synth =
        GranularSynth::with_source_buffer(unfrozen_params, sr, RenderSeed::new(777), source);
    scanning_synth.note_on(60, 120, NoteSource::Sequence);
    let (s_l, _s_r) = scanning_synth.render_offline(96_000);
    let scanning_late_rms = compute_rms(&s_l[48_000..84_000]);
    assert!(scanning_late_rms < 1e-4);
}

#[test]
fn m7_granular_decoded_asset_and_reverse_grain_behavior() {
    let sr = 48_000;
    let frames = 48_000;
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = (i as f64) / f64::from(sr);
        let freq = 220.0 + 440.0 * t;
        let phase = TAU * (220.0 * t + 220.0 * t * t);
        let amp = 0.25 + 0.65 * (t / 1.0);
        let l = (amp * phase.sin()) as f32;
        let r = (amp * (phase + 0.3 + 0.001 * freq).sin()) as f32;
        left.push(l);
        right.push(r);
    }
    let asset = DecodedAudioAsset::from_stereo_samples(
        AudioAssetId::new(42),
        sr,
        2,
        left,
        right,
        0xDEAD_BEEF,
    );

    let fwd_params = GranularParams {
        density_hz: 24.0,
        grain_size_ms: 90.0,
        position: 0.3,
        scan_speed: 0.25,
        pitch_semitones: 0.0,
        spray_pos: 0.05,
        spray_pitch_cents: 0.0,
        spray_pan: 0.4,
        reverse_prob: 0.0,
        freeze: false,
        window_kind: GranularWindowKind::Hann,
        attack_ms: 15.0,
        decay_ms: 100.0,
        sustain: 0.9,
        release_ms: 150.0,
        stereo_width: 0.8,
        gain: 0.85,
    };
    let rev_params = GranularParams {
        reverse_prob: 1.0,
        ..fwd_params
    };

    let mut fwd_synth = GranularSynth::with_decoded_asset(
        fwd_params,
        f64::from(sr),
        RenderSeed::new(11),
        &asset,
        60,
    );
    fwd_synth.note_on(60, 110, NoteSource::Sequence);
    let (fwd_l, fwd_r) = fwd_synth.render_offline(24_000);
    let fwd_snap = fwd_synth.capture_grain_snapshot();
    assert!(fwd_snap.active_count > 0);
    assert!(fwd_snap.active_cursors().iter().all(|c| !c.reversed));

    let mut rev_synth = GranularSynth::with_decoded_asset(
        rev_params,
        f64::from(sr),
        RenderSeed::new(11),
        &asset,
        60,
    );
    rev_synth.note_on(60, 110, NoteSource::Sequence);
    let (rev_l, rev_r) = rev_synth.render_offline(24_000);
    let rev_snap = rev_synth.capture_grain_snapshot();
    assert!(rev_snap.active_count > 0);
    assert!(rev_snap.active_cursors().iter().all(|c| c.reversed));

    let mut diff_sum = 0.0_f64;
    for i in 0..fwd_l.len() {
        diff_sum += (f64::from(fwd_l[i]) - f64::from(rev_l[i])).abs();
    }
    assert!(diff_sum > 10.0);

    let report = analyze_stereo_slices_detailed(&rev_l, &rev_r, SampleRate::new(sr).unwrap());
    assert_eq!(report.core.nan_inf_count, 0);
    assert_eq!(report.core.clip_sample_count, 0);
    assert!(report.core.peak_abs <= 1.0);
    assert!(report.core.rms_abs > 0.02);
    assert!(report.core.dc_offset_l.abs() < 0.01);
    assert!(report.core.dc_offset_r.abs() < 0.01);
    assert!(compute_rms(&fwd_r) > 0.02);
}
