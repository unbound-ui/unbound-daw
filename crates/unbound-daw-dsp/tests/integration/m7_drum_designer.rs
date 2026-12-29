use std::sync::Arc;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_dsp::nodes::NoteSource;
use unbound_daw_dsp::nodes::drum_designer::{
    DRUM_DESIGNER_PAD_COUNT, DrumChokeGroupId, DrumDesigner, DrumDesignerParams, DrumLayerConfig,
    DrumLayerEngine, DrumRoundRobinMode, DrumSampleSlice, HASH_MASTER_DRIVE, HASH_MASTER_GAIN,
    NODE_KIND_DRUM_DESIGNER, PadFilterMode, VelocityZone, build_drum_designer_descriptor,
    pad_param_key_hash,
};
use unbound_daw_dsp::{BLOCK_FRAMES, NodeCategory, RenderSeed};

fn compute_rms(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples.iter().map(|s| s * s).sum();
    (sum_sq / (samples.len() as f64)).sqrt()
}

fn compute_zcr(samples: &[f64]) -> f64 {
    if samples.len() < 2 {
        return 0.0;
    }
    let mut crossings = 0usize;
    for pair in samples.windows(2) {
        if (pair[0] >= 0.0 && pair[1] < 0.0) || (pair[0] < 0.0 && pair[1] >= 0.0) {
            crossings += 1;
        }
    }
    (crossings as f64) / ((samples.len() - 1) as f64)
}

fn render_blocks_stereo(drum: &mut DrumDesigner, blocks: usize) -> (Vec<f64>, Vec<f64>) {
    let mut left = Vec::with_capacity(blocks * BLOCK_FRAMES);
    let mut right = Vec::with_capacity(blocks * BLOCK_FRAMES);
    let mut bl = [0.0_f64; BLOCK_FRAMES];
    let mut br = [0.0_f64; BLOCK_FRAMES];
    for _ in 0..blocks {
        drum.render_range(&mut bl, &mut br, 0, BLOCK_FRAMES);
        left.extend_from_slice(&bl);
        right.extend_from_slice(&br);
    }
    (left, right)
}

#[test]
fn descriptor_exposes_complete_whitebox_metadata_and_live_param_hashes() {
    let desc = build_drum_designer_descriptor().expect("drum designer descriptor must build");
    assert_eq!(desc.kind.as_str(), NODE_KIND_DRUM_DESIGNER);
    assert_eq!(desc.category, NodeCategory::Instrument);
    assert_eq!(desc.ports.len(), 2);
    assert!(desc.param("gain").is_some());
    assert!(desc.param("master_drive").is_some());
    assert!(desc.param("master_punch").is_some());
    assert!(desc.param("choke_fade_ms").is_some());
    assert!(desc.param("round_robin_mode").is_some());

    for pad_idx in 0..DRUM_DESIGNER_PAD_COUNT {
        assert!(desc.param(&format!("pad_{pad_idx:02}_gain")).is_some());
        assert!(desc.param(&format!("pad_{pad_idx:02}_pan")).is_some());
        assert!(
            desc.param(&format!("pad_{pad_idx:02}_pitch_env_st"))
                .is_some()
        );
        assert!(
            desc.param(&format!("pad_{pad_idx:02}_filter_cutoff_hz"))
                .is_some()
        );
        assert!(desc.param(&format!("pad_{pad_idx:02}_send_a")).is_some());
        assert!(desc.param(&format!("pad_{pad_idx:02}_send_b")).is_some());
    }

    let mut drum = DrumDesigner::new(
        DrumDesignerParams::default(),
        48_000.0,
        RenderSeed::new(42),
        1,
    );
    assert!(drum.set_float_param_by_hash(HASH_MASTER_GAIN, 1.25));
    assert!(drum.set_float_param_by_hash(HASH_MASTER_DRIVE, 0.4));
    assert!(drum.set_float_param_by_hash(pad_param_key_hash(0, "filter_cutoff_hz"), 3_200.0));
    assert!(drum.set_float_param_by_hash(pad_param_key_hash(2, "send_a"), 0.75));
    assert!(!drum.set_float_param_by_hash(HASH_MASTER_GAIN, f64::NAN));
    assert!(!drum.set_float_param_by_hash(HASH_MASTER_GAIN, f64::INFINITY));
}

#[test]
fn hot_path_zero_allocation_under_dense_roll_chokes_and_param_updates() {
    let mut params = DrumDesignerParams::default();
    for pad in &mut params.pads {
        for layer in &mut pad.layers {
            layer.enabled = true;
            layer.velocity_zone = VelocityZone::full();
        }
    }
    let slice_len = 2_048usize;
    let slice_data: Arc<[f32]> = (0..slice_len)
        .map(|i| {
            let t = (i as f64) / 48_000.0;
            ((-t / 0.02).exp() * (std::f64::consts::TAU * 320.0 * t).sin()) as f32
        })
        .collect::<Vec<f32>>()
        .into();
    let sample_slice = DrumSampleSlice::from_stereo_slices(
        Arc::clone(&slice_data),
        Arc::clone(&slice_data),
        48_000.0,
        0,
        slice_len,
    )
    .expect("valid sample slice");
    params.pads[0].layers[3] = DrumLayerConfig::sample(sample_slice, VelocityZone::full(), 0.75);

    let mut drum = DrumDesigner::new(params, 48_000.0, RenderSeed::new(909), 17);
    let cutoff_hash_0 = pad_param_key_hash(0, "filter_cutoff_hz");
    let send_a_hash_2 = pad_param_key_hash(2, "send_a");
    let pan_hash_6 = pad_param_key_hash(6, "pan");
    let choke_hash_10 = pad_param_key_hash(10, "choke_fade_ms");

    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];
    let mut sa_l = [0.0_f64; BLOCK_FRAMES];
    let mut sa_r = [0.0_f64; BLOCK_FRAMES];
    let mut sb_l = [0.0_f64; BLOCK_FRAMES];
    let mut sb_r = [0.0_f64; BLOCK_FRAMES];

    let peak_after_roll = assert_no_alloc(|| {
        let mut peak = 0.0_f64;
        for step in 0..48usize {
            let note = 36 + ((step % DRUM_DESIGNER_PAD_COUNT) as u8);
            let vel = 45 + ((step * 17) % 82) as u8;
            drum.note_on(note, vel, NoteSource::Sequence);
            if step % 3 == 0 {
                drum.note_on(46, 118, NoteSource::Sequence);
            }
            if step % 3 == 1 {
                drum.note_on(42, 112, NoteSource::Sequence);
            }
            drum.set_float_param_by_hash(cutoff_hash_0, 900.0 + ((step * 130) % 7_000) as f64);
            drum.set_float_param_by_hash(send_a_hash_2, ((step % 10) as f64) * 0.1);
            drum.set_float_param_by_hash(pan_hash_6, if step % 2 == 0 { -0.4 } else { 0.4 });
            drum.set_float_param_by_hash(choke_hash_10, 4.0 + (step % 12) as f64);

            drum.render_range_with_sends(
                &mut out_l,
                &mut out_r,
                &mut sa_l,
                &mut sa_r,
                &mut sb_l,
                &mut sb_r,
                0,
                BLOCK_FRAMES,
            );
            for i in 0..BLOCK_FRAMES {
                peak = peak.max(out_l[i].abs()).max(out_r[i].abs());
            }
        }
        let snapshot = drum.pad_peak_snapshot();
        drum.reset_pad_peaks();
        peak.max(snapshot.peaks[0])
    });

    assert!(peak_after_roll > 0.05);
}

#[test]
fn offline_and_realtime_subblock_paths_are_sample_exact_identical() {
    let mut params = DrumDesignerParams::default();
    params.pads[2].round_robin_enabled = true;
    params.pads[2].round_robin_mode = DrumRoundRobinMode::NoRepeat;
    params.pads[2].layers = [
        DrumLayerConfig::synth(
            DrumLayerEngine::ShapedNoise,
            VelocityZone::full(),
            0.85,
            2_600.0,
            130.0,
            0.55,
        ),
        DrumLayerConfig::synth(
            DrumLayerEngine::ShapedNoise,
            VelocityZone::full(),
            0.85,
            3_400.0,
            140.0,
            0.65,
        ),
        DrumLayerConfig::synth(
            DrumLayerEngine::ShapedNoise,
            VelocityZone::full(),
            0.85,
            4_100.0,
            150.0,
            0.75,
        ),
        DrumLayerConfig::synth(
            DrumLayerEngine::MembraneSweep,
            VelocityZone::full(),
            0.80,
            195.0,
            125.0,
            0.50,
        ),
    ];
    params.pads[6].round_robin_enabled = true;
    params.pads[6].round_robin_mode = DrumRoundRobinMode::DeterministicRandom;

    let seed = RenderSeed::new(0x5A17_BEEF);
    let mut offline = DrumDesigner::new(params.clone(), 48_000.0, seed, 303);
    let mut realtime = DrumDesigner::new(params, 48_000.0, seed, 303);

    let total_blocks = 24usize;
    let total_frames = total_blocks * BLOCK_FRAMES;
    let mut off_l = Vec::with_capacity(total_frames);
    let mut off_r = Vec::with_capacity(total_frames);
    let mut off_sa = Vec::with_capacity(total_frames);
    let mut off_sb = Vec::with_capacity(total_frames);

    let mut rt_l = Vec::with_capacity(total_frames);
    let mut rt_r = Vec::with_capacity(total_frames);
    let mut rt_sa = Vec::with_capacity(total_frames);
    let mut rt_sb = Vec::with_capacity(total_frames);

    let cutoff_hash = pad_param_key_hash(2, "filter_cutoff_hz");

    for block in 0..total_blocks {
        let trigger_events: &[(u8, u8)] = match block % 6 {
            0 => &[(36, 120), (46, 110)],
            1 => &[(38, 95)],
            2 => &[(42, 105)],
            3 => &[(38, 122), (49, 100)],
            4 => &[(46, 115)],
            _ => &[(42, 98), (36, 112)],
        };
        for &(note, vel) in trigger_events {
            offline.note_on(note, vel, NoteSource::Sequence);
            realtime.note_on(note, vel, NoteSource::Sequence);
        }
        if block == 5 {
            offline.set_float_param_by_hash(cutoff_hash, 4_200.0);
            realtime.set_float_param_by_hash(cutoff_hash, 4_200.0);
        }

        let mut ol = [0.0_f64; BLOCK_FRAMES];
        let mut or = [0.0_f64; BLOCK_FRAMES];
        let mut osa_l = [0.0_f64; BLOCK_FRAMES];
        let mut osa_r = [0.0_f64; BLOCK_FRAMES];
        let mut osb_l = [0.0_f64; BLOCK_FRAMES];
        let mut osb_r = [0.0_f64; BLOCK_FRAMES];
        offline.render_range_with_sends(
            &mut ol,
            &mut or,
            &mut osa_l,
            &mut osa_r,
            &mut osb_l,
            &mut osb_r,
            0,
            BLOCK_FRAMES,
        );
        off_l.extend_from_slice(&ol);
        off_r.extend_from_slice(&or);
        off_sa.extend_from_slice(&osa_l);
        off_sb.extend_from_slice(&osb_r);

        let mut rl = [0.0_f64; BLOCK_FRAMES];
        let mut rr = [0.0_f64; BLOCK_FRAMES];
        let mut rsa_l = [0.0_f64; BLOCK_FRAMES];
        let mut rsa_r = [0.0_f64; BLOCK_FRAMES];
        let mut rsb_l = [0.0_f64; BLOCK_FRAMES];
        let mut rsb_r = [0.0_f64; BLOCK_FRAMES];
        let splits = [(0usize, 19usize), (19, 73), (73, BLOCK_FRAMES)];
        for (start, end) in splits {
            realtime.render_range_with_sends(
                &mut rl, &mut rr, &mut rsa_l, &mut rsa_r, &mut rsb_l, &mut rsb_r, start, end,
            );
        }
        rt_l.extend_from_slice(&rl);
        rt_r.extend_from_slice(&rr);
        rt_sa.extend_from_slice(&rsa_l);
        rt_sb.extend_from_slice(&rsb_r);
    }

    let mut max_abs_diff = 0.0_f64;
    for i in 0..total_frames {
        max_abs_diff = max_abs_diff
            .max((off_l[i] - rt_l[i]).abs())
            .max((off_r[i] - rt_r[i]).abs())
            .max((off_sa[i] - rt_sa[i]).abs())
            .max((off_sb[i] - rt_sb[i]).abs());
    }
    assert_eq!(max_abs_diff, 0.0);
}

#[test]
fn velocity_layers_produce_distinct_spectrum_and_loudness() {
    let mut params = DrumDesignerParams::default();
    params.pads[0].round_robin_enabled = false;
    params.pads[0].filter.cutoff_hz = 16_000.0;
    params.pads[0].layers = [
        DrumLayerConfig::synth(
            DrumLayerEngine::MembraneSweep,
            VelocityZone::split(1, 63),
            0.70,
            60.0,
            180.0,
            0.05,
        ),
        DrumLayerConfig::synth(
            DrumLayerEngine::FmMetallic,
            VelocityZone::split(64, 127),
            1.15,
            3_600.0,
            180.0,
            0.90,
        ),
        DrumLayerConfig::disabled(),
        DrumLayerConfig::disabled(),
    ];

    let mut low_drum = DrumDesigner::new(params.clone(), 48_000.0, RenderSeed::new(7), 1);
    low_drum.note_on(36, 36, NoteSource::Sequence);
    let (low_l, _) = render_blocks_stereo(&mut low_drum, 24);

    let mut high_drum = DrumDesigner::new(params, 48_000.0, RenderSeed::new(7), 1);
    high_drum.note_on(36, 120, NoteSource::Sequence);
    let (high_l, _) = render_blocks_stereo(&mut high_drum, 24);

    let low_rms = compute_rms(&low_l);
    let high_rms = compute_rms(&high_l);
    let low_zcr = compute_zcr(&low_l);
    let high_zcr = compute_zcr(&high_l);

    assert!(high_rms > low_rms * 2.0);
    assert!(high_zcr > low_zcr * 3.0);
}

#[test]
fn round_robin_policies_are_deterministic_and_follow_rules() {
    let make_rr_params = |mode: DrumRoundRobinMode| {
        let mut params = DrumDesignerParams::default();
        params.pads[2].round_robin_enabled = true;
        params.pads[2].round_robin_mode = mode;
        params.pads[2].layers = [
            DrumLayerConfig::synth(
                DrumLayerEngine::MembraneSweep,
                VelocityZone::full(),
                0.8,
                160.0,
                80.0,
                0.2,
            ),
            DrumLayerConfig::synth(
                DrumLayerEngine::MembraneSweep,
                VelocityZone::full(),
                0.8,
                220.0,
                80.0,
                0.4,
            ),
            DrumLayerConfig::synth(
                DrumLayerEngine::MembraneSweep,
                VelocityZone::full(),
                0.8,
                310.0,
                80.0,
                0.6,
            ),
            DrumLayerConfig::synth(
                DrumLayerEngine::MembraneSweep,
                VelocityZone::full(),
                0.8,
                440.0,
                80.0,
                0.8,
            ),
        ];
        params
    };

    let mut seq = DrumDesigner::new(
        make_rr_params(DrumRoundRobinMode::Sequential),
        48_000.0,
        RenderSeed::new(10),
        1,
    );
    let mut seq_layers = Vec::new();
    for _ in 0..8 {
        seq.note_on(38, 100, NoteSource::Sequence);
        seq_layers.push(seq.last_triggered_layer(2).expect("layer selected"));
    }
    assert_eq!(seq_layers, vec![0, 1, 2, 3, 0, 1, 2, 3]);

    let mut rnd_a = DrumDesigner::new(
        make_rr_params(DrumRoundRobinMode::DeterministicRandom),
        48_000.0,
        RenderSeed::new(2026),
        77,
    );
    let mut rnd_b = DrumDesigner::new(
        make_rr_params(DrumRoundRobinMode::DeterministicRandom),
        48_000.0,
        RenderSeed::new(2026),
        77,
    );
    let mut rnd_c = DrumDesigner::new(
        make_rr_params(DrumRoundRobinMode::DeterministicRandom),
        48_000.0,
        RenderSeed::new(9999),
        77,
    );
    let mut seq_a = Vec::new();
    let mut seq_b = Vec::new();
    let mut seq_c = Vec::new();
    for _ in 0..24 {
        rnd_a.note_on(38, 100, NoteSource::Sequence);
        rnd_b.note_on(38, 100, NoteSource::Sequence);
        rnd_c.note_on(38, 100, NoteSource::Sequence);
        seq_a.push(rnd_a.last_triggered_layer(2).expect("a"));
        seq_b.push(rnd_b.last_triggered_layer(2).expect("b"));
        seq_c.push(rnd_c.last_triggered_layer(2).expect("c"));
    }
    assert_eq!(seq_a, seq_b);
    assert_ne!(seq_a, seq_c);

    let mut nr_a = DrumDesigner::new(
        make_rr_params(DrumRoundRobinMode::NoRepeat),
        48_000.0,
        RenderSeed::new(555),
        99,
    );
    let mut nr_b = DrumDesigner::new(
        make_rr_params(DrumRoundRobinMode::NoRepeat),
        48_000.0,
        RenderSeed::new(555),
        99,
    );
    let mut prev = None;
    for _ in 0..64 {
        nr_a.note_on(38, 110, NoteSource::Sequence);
        nr_b.note_on(38, 110, NoteSource::Sequence);
        let cur_a = nr_a.last_triggered_layer(2).expect("nr_a");
        let cur_b = nr_b.last_triggered_layer(2).expect("nr_b");
        assert_eq!(cur_a, cur_b);
        if let Some(p) = prev {
            assert_ne!(cur_a, p);
        }
        prev = Some(cur_a);
    }
}

#[test]
fn choke_groups_fade_smoothly_without_clicks_and_isolate_other_groups() {
    let mut params = DrumDesignerParams::default();
    params.pads[10].choke_group = DrumChokeGroupId::new(0);
    params.pads[10].choke_fade_ms = 12.0;
    params.pads[10].layers = [
        DrumLayerConfig::synth(
            DrumLayerEngine::MembraneSweep,
            VelocityZone::full(),
            1.0,
            440.0,
            1_200.0,
            0.1,
        ),
        DrumLayerConfig::disabled(),
        DrumLayerConfig::disabled(),
        DrumLayerConfig::disabled(),
    ];
    params.pads[6].choke_group = DrumChokeGroupId::new(0);
    params.pads[6].choke_fade_ms = 12.0;
    params.pads[6].gain = 0.0;
    params.pads[6].layers = [
        DrumLayerConfig::synth(
            DrumLayerEngine::TransientClick,
            VelocityZone::full(),
            0.0,
            1_000.0,
            5.0,
            0.0,
        ),
        DrumLayerConfig::disabled(),
        DrumLayerConfig::disabled(),
        DrumLayerConfig::disabled(),
    ];
    params.pads[13].choke_group = DrumChokeGroupId::new(1);

    let mut drum = DrumDesigner::new(params, 48_000.0, RenderSeed::new(88), 5);
    drum.note_on(46, 120, NoteSource::Sequence);
    drum.note_on(49, 110, NoteSource::Sequence);

    let (before_l, _) = render_blocks_stereo(&mut drum, 8);
    assert!(drum.active_voice_count_for_pad(10) > 0);
    assert!(drum.active_voice_count_for_pad(13) > 0);

    let mut drum_isolated = DrumDesigner::new(
        {
            let mut p = DrumDesignerParams::default();
            p.pads[10].choke_group = DrumChokeGroupId::new(0);
            p.pads[10].choke_fade_ms = 10.0;
            p.pads[10].layers = [
                DrumLayerConfig::synth(
                    DrumLayerEngine::MembraneSweep,
                    VelocityZone::full(),
                    1.0,
                    320.0,
                    1_200.0,
                    0.05,
                ),
                DrumLayerConfig::disabled(),
                DrumLayerConfig::disabled(),
                DrumLayerConfig::disabled(),
            ];
            p.pads[6].choke_group = DrumChokeGroupId::new(0);
            p.pads[6].choke_fade_ms = 10.0;
            p.pads[6].gain = 0.0;
            p
        },
        48_000.0,
        RenderSeed::new(88),
        5,
    );
    drum_isolated.note_on(46, 120, NoteSource::Sequence);
    let (pre_choke, _) = render_blocks_stereo(&mut drum_isolated, 4);
    let last_pre = *pre_choke.last().expect("pre sample");

    drum_isolated.note_on(42, 100, NoteSource::Sequence);
    let (post_choke, _) = render_blocks_stereo(&mut drum_isolated, 10);

    let boundary_jump = (post_choke[0] - last_pre).abs();
    assert!(boundary_jump < 0.08);
    let mut max_step_jump = 0.0_f64;
    for pair in post_choke.windows(2) {
        max_step_jump = max_step_jump.max((pair[1] - pair[0]).abs());
    }
    assert!(max_step_jump < 0.08);

    let tail_rms = compute_rms(&post_choke[768..]);
    assert!(tail_rms < 1e-4);
    assert_eq!(drum_isolated.active_voice_count_for_pad(10), 0);

    drum.note_on(42, 100, NoteSource::Sequence);
    let _ = render_blocks_stereo(&mut drum, 10);
    assert_eq!(drum.active_voice_count_for_pad(10), 0);
    assert!(drum.active_voice_count_for_pad(13) > 0);
    assert!(compute_rms(&before_l) > 0.05);
}

#[test]
fn pitch_envelope_and_transient_punch_shape_spectrum_and_attack() {
    let mut flat_params = DrumDesignerParams {
        master_punch: 0.0,
        master_drive: 0.0,
        ..Default::default()
    };
    flat_params.pads[0].gain = 0.55;
    flat_params.pads[0].pitch_env.pitch_env_st = 0.0;
    flat_params.pads[0].transient.attack_punch = 0.0;
    flat_params.pads[0].transient.click_blend = 0.0;
    flat_params.pads[0].transient.drive = 0.0;
    flat_params.pads[0].layers = [
        DrumLayerConfig::synth(
            DrumLayerEngine::MembraneSweep,
            VelocityZone::full(),
            0.9,
            55.0,
            260.0,
            0.1,
        ),
        DrumLayerConfig::disabled(),
        DrumLayerConfig::disabled(),
        DrumLayerConfig::disabled(),
    ];

    let mut sweep_params = flat_params.clone();
    sweep_params.pads[0].pitch_env.pitch_env_st = 24.0;
    sweep_params.pads[0].pitch_env.pitch_env_decay_ms = 20.0;

    let mut punch_params = flat_params.clone();
    punch_params.pads[0].transient.attack_punch = 1.0;
    punch_params.pads[0].transient.click_blend = 0.85;

    let mut flat_drum = DrumDesigner::new(flat_params, 48_000.0, RenderSeed::new(12), 3);
    flat_drum.note_on(36, 110, NoteSource::Sequence);
    let (flat_l, _) = render_blocks_stereo(&mut flat_drum, 12);

    let mut sweep_drum = DrumDesigner::new(sweep_params, 48_000.0, RenderSeed::new(12), 3);
    sweep_drum.note_on(36, 110, NoteSource::Sequence);
    let (sweep_l, _) = render_blocks_stereo(&mut sweep_drum, 12);

    let mut punch_drum = DrumDesigner::new(punch_params, 48_000.0, RenderSeed::new(12), 3);
    punch_drum.note_on(36, 110, NoteSource::Sequence);
    let (punch_l, _) = render_blocks_stereo(&mut punch_drum, 12);

    let attack_window = 720usize;
    let flat_attack_zcr = compute_zcr(&flat_l[..attack_window]);
    let sweep_attack_zcr = compute_zcr(&sweep_l[..attack_window]);
    assert!(sweep_attack_zcr > flat_attack_zcr * 1.4);

    let flat_attack_rms = compute_rms(&flat_l[..384]);
    let punch_attack_rms = compute_rms(&punch_l[..384]);
    assert!(punch_attack_rms > flat_attack_rms * 1.25);
}

#[test]
fn per_pad_filter_pan_sends_and_peak_snapshot_work_independently() {
    let mut lp_params = DrumDesignerParams::default();
    lp_params.pads[2].filter.mode = PadFilterMode::Lowpass;
    lp_params.pads[2].filter.cutoff_hz = 450.0;
    lp_params.pads[2].pan = -1.0;
    lp_params.pads[2].send_a = 0.8;
    lp_params.pads[2].send_b = 0.0;

    let mut hp_params = lp_params.clone();
    hp_params.pads[2].filter.mode = PadFilterMode::Highpass;
    hp_params.pads[2].filter.cutoff_hz = 4_500.0;
    hp_params.pads[2].pan = 1.0;
    hp_params.pads[2].send_a = 0.0;
    hp_params.pads[2].send_b = 0.9;

    let mut lp_drum = DrumDesigner::new(lp_params, 48_000.0, RenderSeed::new(50), 9);
    lp_drum.note_on(38, 120, NoteSource::Sequence);
    let mut lp_l = Vec::new();
    let mut lp_r = Vec::new();
    let mut lp_sa = Vec::new();
    let mut lp_sb = Vec::new();
    for _ in 0..16 {
        let mut bl = [0.0; BLOCK_FRAMES];
        let mut br = [0.0; BLOCK_FRAMES];
        let mut sal = [0.0; BLOCK_FRAMES];
        let mut sar = [0.0; BLOCK_FRAMES];
        let mut sbl = [0.0; BLOCK_FRAMES];
        let mut sbr = [0.0; BLOCK_FRAMES];
        lp_drum.render_range_with_sends(
            &mut bl,
            &mut br,
            &mut sal,
            &mut sar,
            &mut sbl,
            &mut sbr,
            0,
            BLOCK_FRAMES,
        );
        lp_l.extend_from_slice(&bl);
        lp_r.extend_from_slice(&br);
        lp_sa.extend_from_slice(&sal);
        lp_sb.extend_from_slice(&sbl);
    }

    let mut hp_drum = DrumDesigner::new(hp_params, 48_000.0, RenderSeed::new(50), 9);
    hp_drum.note_on(38, 120, NoteSource::Sequence);
    let mut hp_l = Vec::new();
    let mut hp_r = Vec::new();
    let mut hp_sa = Vec::new();
    let mut hp_sb = Vec::new();
    for _ in 0..16 {
        let mut bl = [0.0; BLOCK_FRAMES];
        let mut br = [0.0; BLOCK_FRAMES];
        let mut sal = [0.0; BLOCK_FRAMES];
        let mut sar = [0.0; BLOCK_FRAMES];
        let mut sbl = [0.0; BLOCK_FRAMES];
        let mut sbr = [0.0; BLOCK_FRAMES];
        hp_drum.render_range_with_sends(
            &mut bl,
            &mut br,
            &mut sal,
            &mut sar,
            &mut sbl,
            &mut sbr,
            0,
            BLOCK_FRAMES,
        );
        hp_l.extend_from_slice(&bl);
        hp_r.extend_from_slice(&br);
        hp_sa.extend_from_slice(&sar);
        hp_sb.extend_from_slice(&sbr);
    }

    assert!(compute_zcr(&hp_r) > compute_zcr(&lp_l) * 2.5);
    assert!(compute_rms(&lp_l) > compute_rms(&lp_r) * 10.0);
    assert!(compute_rms(&hp_r) > compute_rms(&hp_l) * 10.0);
    assert!(compute_rms(&lp_sa) > 0.01);
    assert!(compute_rms(&lp_sb) < 1e-9);
    assert!(compute_rms(&hp_sa) < 1e-9);
    assert!(compute_rms(&hp_sb) > 0.01);

    let snap = lp_drum.pad_peak_snapshot();
    assert!(snap.peaks[2] > 0.02);
    assert_eq!(snap.peaks[0], 0.0);
}

#[test]
fn full_16_pad_acoustic_safety_no_nan_no_clipping_and_dc_controlled() {
    let mut drum = DrumDesigner::new(
        DrumDesignerParams::default(),
        48_000.0,
        RenderSeed::new(2026),
        42,
    );
    let mut left_all = Vec::new();
    let mut right_all = Vec::new();
    let mut bl = [0.0_f64; BLOCK_FRAMES];
    let mut br = [0.0_f64; BLOCK_FRAMES];

    for pad_idx in 0..DRUM_DESIGNER_PAD_COUNT {
        let note = 36 + pad_idx as u8;
        drum.note_on(note, 127, NoteSource::Sequence);
        for _ in 0..10 {
            drum.render_range(&mut bl, &mut br, 0, BLOCK_FRAMES);
            left_all.extend_from_slice(&bl);
            right_all.extend_from_slice(&br);
        }
    }

    let mut peak = 0.0_f64;
    let mut sum_l = 0.0_f64;
    let mut sum_r = 0.0_f64;
    for i in 0..left_all.len() {
        let l = left_all[i];
        let r = right_all[i];
        assert!(l.is_finite() && r.is_finite());
        assert!(l.abs() <= 1.0 && r.abs() <= 1.0);
        peak = peak.max(l.abs()).max(r.abs());
        sum_l += l;
        sum_r += r;
    }

    let dc_l = (sum_l / (left_all.len() as f64)).abs();
    let dc_r = (sum_r / (right_all.len() as f64)).abs();
    assert!(peak > 0.20);
    assert!(dc_l < 0.01);
    assert!(dc_r < 0.01);
}
