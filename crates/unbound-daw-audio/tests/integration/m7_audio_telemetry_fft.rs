use std::f64::consts::PI;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::MAX_METER_TRACKS;
use unbound_daw_audio::telemetry_fft::{FftSize, TelemetryFftConfig, create_telemetry_fft_channel};
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::{BLOCK_FRAMES, SILENCE_DBFS, analyze_stereo_slices_detailed};

fn sr_48k() -> SampleRate {
    SampleRate::new(48_000).expect("valid 48kHz sample rate")
}

fn generate_sine(sample_rate_hz: u32, freq_hz: f64, amplitude: f64, frames: usize) -> Vec<f32> {
    let sr = f64::from(sample_rate_hz);
    (0..frames)
        .map(|i| (amplitude * (2.0 * PI * freq_hz * (i as f64) / sr).sin()) as f32)
        .collect()
}

fn generate_pink_noise(frames: usize) -> Vec<f32> {
    let mut state: u64 = 0x5EED_CAFE_BABE_1337;
    let mut b0 = 0.0_f64;
    let mut b1 = 0.0_f64;
    let mut b2 = 0.0_f64;
    let mut b3 = 0.0_f64;
    let mut b4 = 0.0_f64;
    let mut b5 = 0.0_f64;
    let mut b6 = 0.0_f64;
    let mut out = Vec::with_capacity(frames);

    for _ in 0..frames {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let white = (((state >> 11) as f64) / ((1_u64 << 53) as f64)) * 2.0 - 1.0;
        b0 = 0.99886 * b0 + white * 0.0555179;
        b1 = 0.99332 * b1 + white * 0.0750759;
        b2 = 0.96900 * b2 + white * 0.1538520;
        b3 = 0.86650 * b3 + white * 0.3104856;
        b4 = 0.55000 * b4 + white * 0.5329522;
        b5 = -0.7616 * b5 - white * 0.0168980;
        let pink = (b0 + b1 + b2 + b3 + b4 + b5 + b6 + white * 0.5362) * 0.08;
        b6 = white * 0.115926;
        out.push(pink.clamp(-0.99, 0.99) as f32);
    }

    out
}

#[test]
fn m7_zero_alloc_rt_push_and_slow_consumer_non_blocking() {
    let sr = sr_48k();
    let mut cfg = TelemetryFftConfig::new(sr);
    cfg.raw_tap_capacity_frames = 256;
    let (mut producer, mut consumer) =
        create_telemetry_fft_channel(cfg).expect("valid telemetry config");

    let left_block = generate_sine(sr.get(), 1_000.0, 0.5, BLOCK_FRAMES);
    let right_block = left_block.clone();
    let mut interleaved = Vec::with_capacity(BLOCK_FRAMES * 2);
    for (&l, &r) in left_block.iter().zip(right_block.iter()) {
        interleaved.push(l);
        interleaved.push(r);
    }

    let done = Arc::new(AtomicBool::new(false));
    let done_consumer = Arc::clone(&done);

    let consumer_handle = thread::spawn(move || {
        let mut last_seq = 0_u64;
        let mut reads = 0_usize;
        let mut raw_buf = [[0.0_f32; 2]; 64];
        while !done_consumer.load(Ordering::Acquire) {
            let snap = consumer.latest();
            assert!(snap.sequence >= last_seq);
            last_seq = snap.sequence;
            assert!(snap.phase_correlation.is_finite());
            assert!(snap.loudness.momentary_lufs.is_finite());
            assert!(snap.loudness.integrated_lufs.is_finite());
            let _ = consumer.drain_raw_stereo_frames(&mut raw_buf);
            if reads == 2 {
                let _ = consumer.request_reset_peak_hold();
            }
            reads += 1;
            thread::sleep(Duration::from_millis(5));
        }
        consumer.latest()
    });

    assert_no_alloc(|| {
        for block_idx in 0..400 {
            let _ = producer.push_stereo_slices(&left_block, &right_block);
            let _ = producer.report_track_gain_reduction(1, -((block_idx % 12) as f32) * 0.5);
        }
        let _ = producer.push_interleaved_stereo(&interleaved);
        let _ = producer.push_stereo_frame(0.25, 0.25);
        producer.publish_now();
    });

    done.store(true, Ordering::Release);
    let final_snap = consumer_handle.join().expect("consumer thread completed");

    assert_eq!(
        producer.total_frames_processed(),
        (400 * BLOCK_FRAMES + BLOCK_FRAMES + 1) as u64
    );
    assert!(producer.published_snapshots() >= 60);
    assert!(producer.dropped_raw_tap_frames() > 0);
    assert_eq!(final_snap.sequence, producer.published_snapshots());
    assert!(
        final_snap
            .active_spectrum_dbfs()
            .iter()
            .all(|v| v.is_finite())
    );
}

#[test]
fn m7_offline_vs_realtime_chunk_equivalence_and_bs1770_parity() {
    let sr = sr_48k();
    let total_frames = sr.get() as usize * 3;
    let left: Vec<f32> = (0..total_frames)
        .map(|i| {
            let t = (i as f64) / f64::from(sr.get());
            (0.25 * (2.0 * PI * 1_000.0 * t).sin() + 0.10 * (2.0 * PI * 440.0 * t).sin()) as f32
        })
        .collect();
    let right: Vec<f32> = (0..total_frames)
        .map(|i| {
            let t = (i as f64) / f64::from(sr.get());
            (0.25 * (2.0 * PI * 1_000.0 * t).sin() + 0.10 * (2.0 * PI * 440.0 * t + 0.4).sin())
                as f32
        })
        .collect();

    let mut cfg = TelemetryFftConfig::new(sr);
    cfg.fft_size = FftSize::Fft2048;
    cfg.smoothing_alpha = 0.0;
    cfg.raw_tap_capacity_frames = 0;

    let (mut prod_full, mut cons_full) = create_telemetry_fft_channel(cfg).expect("full");
    let (mut prod_128, mut cons_128) = create_telemetry_fft_channel(cfg).expect("128");
    let (mut prod_unaligned, mut cons_unaligned) =
        create_telemetry_fft_channel(cfg).expect("unaligned");

    prod_full.push_stereo_slices(&left, &right);

    for offset in (0..total_frames).step_by(BLOCK_FRAMES) {
        let end = (offset + BLOCK_FRAMES).min(total_frames);
        prod_128.push_stereo_slices(&left[offset..end], &right[offset..end]);
    }

    let chunk_sizes = [7_usize, 19, 63, 131, 257, 53, 409];
    let mut pos = 0_usize;
    let mut chunk_idx = 0_usize;
    while pos < total_frames {
        let len = chunk_sizes[chunk_idx % chunk_sizes.len()].min(total_frames - pos);
        prod_unaligned.push_stereo_slices(&left[pos..pos + len], &right[pos..pos + len]);
        pos += len;
        chunk_idx += 1;
    }

    let snap_full = cons_full.latest();
    let snap_128 = cons_128.latest();
    let snap_unaligned = cons_unaligned.latest();

    assert_eq!(snap_full.sequence, snap_128.sequence);
    assert_eq!(snap_full.sequence, snap_unaligned.sequence);

    for (&a, &b) in snap_full
        .active_spectrum_dbfs()
        .iter()
        .zip(snap_128.active_spectrum_dbfs().iter())
    {
        assert!(
            (a - b).abs() <= 1e-4,
            "128-block spectrum mismatch: {a} vs {b}"
        );
    }
    for (&a, &c) in snap_full
        .active_spectrum_dbfs()
        .iter()
        .zip(snap_unaligned.active_spectrum_dbfs().iter())
    {
        assert!(
            (a - c).abs() <= 1e-4,
            "unaligned spectrum mismatch: {a} vs {c}"
        );
    }

    assert!((snap_full.phase_correlation - snap_128.phase_correlation).abs() <= 1e-5);
    assert!((snap_full.phase_correlation - snap_unaligned.phase_correlation).abs() <= 1e-5);
    assert!((snap_full.loudness.momentary_lufs - snap_128.loudness.momentary_lufs).abs() <= 1e-4);
    assert!((snap_full.loudness.short_term_lufs - snap_128.loudness.short_term_lufs).abs() <= 1e-4);
    assert!((snap_full.loudness.integrated_lufs - snap_128.loudness.integrated_lufs).abs() <= 1e-4);
    assert!(
        (snap_full.loudness.integrated_lufs - snap_unaligned.loudness.integrated_lufs).abs()
            <= 1e-4
    );
    assert!(
        (snap_full.loudness.true_peak_hold_dbtp - snap_128.loudness.true_peak_hold_dbtp).abs()
            <= 1e-4
    );

    let offline_ref = analyze_stereo_slices_detailed(&left, &right, sr);
    assert!(offline_ref.lufs_gated);
    assert!(!snap_full.loudness.integrated_gated);
    assert!(
        (snap_full.loudness.integrated_lufs - offline_ref.integrated_lufs).abs() <= 0.15,
        "integrated LUFS drift: rt={} vs offline={}",
        snap_full.loudness.integrated_lufs,
        offline_ref.integrated_lufs
    );
    assert!(
        (snap_full.loudness.true_peak_hold_dbtp - offline_ref.true_peak_dbtp).abs() <= 0.15,
        "true peak drift: rt={} vs offline={}",
        snap_full.loudness.true_peak_hold_dbtp,
        offline_ref.true_peak_dbtp
    );
}

#[test]
fn m7_acoustic_gates_spectrum_correlation_lufs_and_track_gr() {
    let sr = sr_48k();

    for fft_size in [FftSize::Fft1024, FftSize::Fft2048] {
        let mut cfg = TelemetryFftConfig::new(sr);
        cfg.fft_size = fft_size;
        cfg.smoothing_alpha = 0.0;
        let (mut producer, mut consumer) = create_telemetry_fft_channel(cfg).expect("valid");

        let mono = generate_sine(sr.get(), 1_000.0, 0.5, sr.get() as usize);
        producer.push_stereo_slices(&mono, &mono);
        let snap = consumer.latest();

        let expected_bin =
            ((1_000.0 * (fft_size.len() as f64)) / f64::from(sr.get())).round() as usize;
        let (peak_bin, _peak_hz, peak_db) = snap.peak_bin_and_frequency_hz();
        assert!(
            peak_bin.abs_diff(expected_bin) <= 1,
            "fft={fft_size:?} expected_bin={expected_bin} got={peak_bin}"
        );
        assert!((peak_db - (-6.02_f32)).abs() <= 1.0, "peak_db={peak_db}");
        assert!(
            snap.phase_correlation > 0.99,
            "mono correlation={}",
            snap.phase_correlation
        );

        let bands_31 = snap.compress_log_bands_31();
        let bands_64 = snap.compress_log_bands_64();
        assert!(bands_31.iter().all(|v| v.is_finite()));
        assert!(bands_64.iter().all(|v| v.is_finite()));
        assert!(bands_31.iter().copied().fold(SILENCE_DBFS as f32, f32::max) > -10.0);
    }

    {
        let cfg = TelemetryFftConfig::new(sr);
        let (mut producer, mut consumer) = create_telemetry_fft_channel(cfg).expect("valid");
        let left = generate_sine(sr.get(), 1_000.0, 0.5, sr.get() as usize);
        let right: Vec<f32> = left.iter().map(|&s| -s).collect();
        producer.push_stereo_slices(&left, &right);
        let snap = consumer.latest();
        assert!(
            snap.phase_correlation < -0.99,
            "inverted correlation={}",
            snap.phase_correlation
        );
    }

    {
        let cfg = TelemetryFftConfig::new(sr);
        let (mut producer, mut consumer) = create_telemetry_fft_channel(cfg).expect("valid");
        let silence = vec![0.0_f32; sr.get() as usize / 2];
        producer.push_stereo_slices(&silence, &silence);
        producer.push_stereo_frame(f32::NAN, f32::INFINITY);
        producer.push_stereo_frame(f32::NEG_INFINITY, f32::NAN);
        producer.publish_now();
        let snap = consumer.latest();
        assert!(snap.phase_correlation.is_finite());
        assert_eq!(snap.phase_correlation, 0.0);
        assert!(snap.loudness.integrated_gated);
        assert!(snap.active_spectrum_dbfs().iter().all(|v| v.is_finite()));
    }

    {
        let mut cfg = TelemetryFftConfig::new(sr);
        cfg.smoothing_alpha = 0.8;
        let (mut producer, mut consumer) = create_telemetry_fft_channel(cfg).expect("valid");
        let pink = generate_pink_noise(sr.get() as usize * 2);
        producer.push_stereo_slices(&pink, &pink);
        let snap = consumer.latest();
        let bands = snap.compress_log_bands_31();
        let low_avg: f32 = bands[6..12].iter().sum::<f32>() / 6.0;
        let high_avg: f32 = bands[22..28].iter().sum::<f32>() / 6.0;
        assert!(
            low_avg - high_avg >= 4.0,
            "expected pink tilt: low_avg={low_avg}, high_avg={high_avg}"
        );
    }

    {
        let cfg = TelemetryFftConfig::new(sr);
        let (mut producer, mut consumer) = create_telemetry_fft_channel(cfg).expect("valid");
        let loud = generate_sine(sr.get(), 1_000.0, 0.5, sr.get() as usize * 2);
        producer.push_stereo_slices(&loud, &loud);
        let snap_loud = consumer.latest();
        assert!(!snap_loud.loudness.integrated_gated);

        assert!(consumer.request_reset_integrated());
        let quiet = generate_sine(sr.get(), 1_000.0, 0.05, sr.get() as usize * 2);
        producer.push_stereo_slices(&quiet, &quiet);
        let snap_quiet = consumer.latest();
        assert!(!snap_quiet.loudness.integrated_gated);
        let drop_lu = snap_loud.loudness.integrated_lufs - snap_quiet.loudness.integrated_lufs;
        assert!(
            (drop_lu - 20.0).abs() <= 2.0,
            "expected ~20 LU drop after reset, got {drop_lu}"
        );
    }

    {
        let cfg = TelemetryFftConfig::new(sr);
        let (mut producer, mut consumer) = create_telemetry_fft_channel(cfg).expect("valid");
        assert!(producer.report_track_gain_reduction(10, -6.5));
        assert!(producer.report_track_gain_reduction(10, -1.2));
        for idx in 1..MAX_METER_TRACKS {
            assert!(producer.report_track_gain_reduction(100 + idx as u64, -3.0));
        }
        assert!(!producer.report_track_gain_reduction(999, -4.0));
        producer.publish_now();

        let snap = consumer.latest();
        let trk = snap
            .track_gain_reduction(10)
            .expect("track 10 GR entry present");
        assert!((trk.gain_reduction_db - (-1.2)).abs() <= 1e-5);
        assert!((trk.peak_hold_db - (-6.5)).abs() <= 1e-5);

        assert!(consumer.request_reset_peak_hold());
        producer.publish_now();
        let snap_after = consumer.latest();
        let trk_after = snap_after
            .track_gain_reduction(10)
            .expect("track 10 still present");
        assert!((trk_after.peak_hold_db - (-1.2)).abs() <= 1e-5);
    }

    {
        let mut bad_fps = TelemetryFftConfig::new(sr);
        bad_fps.target_fps = 0.0;
        assert!(create_telemetry_fft_channel(bad_fps).is_err());

        let mut bad_alpha = TelemetryFftConfig::new(sr);
        bad_alpha.smoothing_alpha = 1.0;
        assert!(create_telemetry_fft_channel(bad_alpha).is_err());

        let mut bad_decay = TelemetryFftConfig::new(sr);
        bad_decay.peak_hold_decay_db_per_sec = -1.0;
        assert!(create_telemetry_fft_channel(bad_decay).is_err());

        let mut bad_tau = TelemetryFftConfig::new(sr);
        bad_tau.correlation_time_constant_sec = 0.0;
        assert!(create_telemetry_fft_channel(bad_tau).is_err());
    }
}

#[test]
fn m7_wave3_audio_bridge_mounts_telemetry_fft_and_enum_index_zero_alloc() {
    use std::collections::BTreeMap;
    use unbound_daw_audio::{BridgeConfig, EngineCommand, create_audio_bridge};
    use unbound_daw_core::id::{ClipId, NoteId, PatchEdgeId, PatchNodeId, TrackId};
    use unbound_daw_core::model::{
        BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
    };
    use unbound_daw_core::patch::{
        FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchEdge, PatchGraph,
        PatchNode, PortName, PortRef,
    };
    use unbound_daw_core::timebase::{
        BeatUnit, BpmMilli, Tick, TickDuration, TimeSignature, Timebase,
    };
    use unbound_daw_dsp::{
        BlockOutput, CompiledRenderPlan, DspNodeRegistry, NODE_KIND_FX_MULTIBAND_COMP,
        NODE_KIND_FX_REVERB_SUITE, NODE_KIND_OUTPUT, NODE_KIND_SYNTH_LEAD, PORT_AUDIO_IN,
        PORT_AUDIO_OUT, RenderSeed, param_key_hash,
    };

    let sr = sr_48k();
    let registry = DspNodeRegistry::new();
    let tb = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let mut project = Project::new(NonEmptyString::new("M7AudioBridgeTest").unwrap(), tb);

    let mut graph = PatchGraph::new(PatchNode {
        id: PatchNodeId::new(4),
        kind: NodeKindId::new(NODE_KIND_OUTPUT).unwrap(),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    });
    graph.nodes.insert(
        PatchNodeId::new(1),
        PatchNode {
            id: PatchNodeId::new(1),
            kind: NodeKindId::new(NODE_KIND_SYNTH_LEAD).unwrap(),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        },
    );
    let mut mb_params = BTreeMap::new();
    mb_params.insert(
        ParamKey::new("low_threshold_db").unwrap(),
        ParamValue::Float(FiniteF64::new(-40.0).unwrap()),
    );
    mb_params.insert(
        ParamKey::new("mid_threshold_db").unwrap(),
        ParamValue::Float(FiniteF64::new(-40.0).unwrap()),
    );
    mb_params.insert(
        ParamKey::new("high_threshold_db").unwrap(),
        ParamValue::Float(FiniteF64::new(-40.0).unwrap()),
    );
    graph.nodes.insert(
        PatchNodeId::new(2),
        PatchNode {
            id: PatchNodeId::new(2),
            kind: NodeKindId::new(NODE_KIND_FX_MULTIBAND_COMP).unwrap(),
            bypass: false,
            params: mb_params,
            extra_fields: BTreeMap::new(),
        },
    );
    graph.nodes.insert(
        PatchNodeId::new(3),
        PatchNode {
            id: PatchNodeId::new(3),
            kind: NodeKindId::new(NODE_KIND_FX_REVERB_SUITE).unwrap(),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        },
    );
    for (eid, from, to) in [(1, 1, 2), (2, 2, 3), (3, 3, 4)] {
        graph.edges.insert(
            PatchEdgeId::new(eid),
            PatchEdge {
                id: PatchEdgeId::new(eid),
                from: PortRef {
                    node_id: PatchNodeId::new(from),
                    port: PortName::new(PORT_AUDIO_OUT).unwrap(),
                },
                to: PortRef {
                    node_id: PatchNodeId::new(to),
                    port: PortName::new(PORT_AUDIO_IN).unwrap(),
                },
                extra_fields: BTreeMap::new(),
            },
        );
    }

    let mut notes = BTreeMap::new();
    notes.insert(
        NoteId::new(1),
        MidiNote {
            id: NoteId::new(1),
            start_offset: Tick::ZERO,
            duration: TickDuration::new(960 * 4).unwrap(),
            pitch: MidiPitch::new(60).unwrap(),
            velocity: MidiVelocity::new(118).unwrap(),
            extra_fields: BTreeMap::new(),
        },
    );
    let mut clips = BTreeMap::new();
    clips.insert(
        ClipId::new(1),
        MidiClip {
            id: ClipId::new(1),
            name: NonEmptyString::new("LeadClip").unwrap(),
            start: Tick::ZERO,
            duration: TickDuration::new(960 * 4).unwrap(),
            notes,
            extra_fields: BTreeMap::new(),
        },
    );
    project.tracks.insert(
        TrackId::new(1),
        Track {
            id: TrackId::new(1),
            name: NonEmptyString::new("Lead").unwrap(),
            color_index: 0,
            gain_db: GainDb::new(0.0).unwrap(),
            pan: Pan::new(0.0).unwrap(),
            mute: false,
            solo: false,
            record_arm: Default::default(),
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            patch: graph,
            clips,
            audio_clips: BTreeMap::new(),
            freeze_state: Default::default(),
            extra_fields: BTreeMap::new(),
        },
    );
    project.id_allocator.ensure_above(10_000).unwrap();

    let project_arc = Arc::new(project);
    let plan = CompiledRenderPlan::compile(&project_arc, sr, RenderSeed::new(77), &registry)
        .expect("compile plan");
    let (mut controller, mut processor) = create_audio_bridge(sr, BridgeConfig::standard());
    assert!(controller.push_plan(Box::new(plan)).is_ok());

    assert!(controller.send_command(EngineCommand::Play).is_ok());
    assert!(
        controller
            .send_command(EngineCommand::SetNodeEnumIndex {
                node_id: PatchNodeId::new(3),
                param_hash: param_key_hash("algorithm"),
                index: 1,
            })
            .is_ok()
    );

    let mut block = BlockOutput::zeroed();
    assert_no_alloc(|| {
        for _ in 0..80 {
            processor.process_block(&mut block);
        }
    });

    assert!(controller.telemetry_fft_updated());
    let snap = controller.latest_telemetry_fft_snapshot();
    assert!(snap.sequence > 0);
    assert!(snap.loudness.momentary_lufs.is_finite());
    assert!(snap.phase_correlation.is_finite());
    assert!(snap.active_spectrum_dbfs().iter().all(|v| v.is_finite()));
    let gr = snap
        .track_gain_reduction(1)
        .expect("track 1 GR published via bridge");
    assert!(gr.gain_reduction_db.is_finite() && gr.gain_reduction_db < 0.0);
}
