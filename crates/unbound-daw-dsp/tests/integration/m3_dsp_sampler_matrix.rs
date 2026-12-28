use std::f64::consts::TAU;
use std::sync::Arc;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::id::AudioAssetId;
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::{
    AudioAssetStore, BLOCK_FRAMES, BlockOutput, ChokeGroupId, CompiledSamplerMatrix,
    DecodedAudioAsset, KeyVelocityZone, NoteSource, RenderSeed, RoundRobinGroup, RoundRobinMode,
    SAMPLER_MATRIX_MAX_SEND_BUSES, SamplerAdsrConfig, SamplerFilterConfig, SamplerFilterMode,
    SamplerLoopRange, SamplerMatrixEngine, SamplerMatrixError, SamplerMatrixPatch,
    SamplerNoteEvent, SamplerNoteEventKind, SamplerPitchTune, SamplerSendGain, SamplerSlot,
    SamplerSlotSource, WhiteboxDrumKind, analyze_stereo_slices_detailed, param_key_hash,
};

fn make_sine_asset(
    asset_id: AudioAssetId,
    sample_rate_hz: u32,
    frames: usize,
    freq_hz: f64,
    amplitude: f32,
) -> Arc<DecodedAudioAsset> {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = (i as f64) / f64::from(sample_rate_hz);
        let s = amplitude * (TAU * freq_hz * t).sin() as f32;
        left.push(s);
        right.push(s);
    }
    Arc::new(DecodedAudioAsset::from_stereo_samples(
        asset_id,
        sample_rate_hz,
        2,
        left,
        right,
        asset_id.get(),
    ))
}

fn default_adsr(release_ms: f64) -> SamplerAdsrConfig {
    SamplerAdsrConfig {
        attack_ms: 1.0,
        decay_ms: 20.0,
        sustain_level: 1.0,
        release_ms,
    }
}

fn bypass_filter() -> SamplerFilterConfig {
    SamplerFilterConfig {
        enabled: false,
        mode: SamplerFilterMode::Lowpass,
        cutoff_hz: 12_000.0,
        resonance_q: 0.707,
        env_depth_hz: 0.0,
        env_adsr: default_adsr(50.0),
    }
}

fn zero_tune() -> SamplerPitchTune {
    SamplerPitchTune {
        semitones: 0,
        cents: 0.0,
    }
}

fn rms(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    (sum_sq / (samples.len() as f64)).sqrt()
}

fn max_adjacent_delta(samples: &[f32]) -> f32 {
    samples
        .windows(2)
        .fold(0.0_f32, |acc, w| acc.max((w[1] - w[0]).abs()))
}

fn build_hybrid_drum_and_multisampler_patch(
    low_asset_id: AudioAssetId,
    high_asset_id: AudioAssetId,
    rr_asset_a: AudioAssetId,
    rr_asset_b: AudioAssetId,
    loop_asset_id: AudioAssetId,
    asset_frames: u64,
) -> SamplerMatrixPatch {
    let choke_hat = ChokeGroupId::new(1).unwrap();
    SamplerMatrixPatch {
        name: "M3 Hybrid Drum & Multisampler Matrix".to_string(),
        master_gain_db: -3.0,
        choke_fade_ms: 8.0,
        dc_block_enabled: true,
        safety_limiter_enabled: true,
        send_bus_count: 2,
        round_robin_groups: vec![
            RoundRobinGroup {
                group_id: 1,
                mode: RoundRobinMode::Sequential,
            },
            RoundRobinGroup {
                group_id: 2,
                mode: RoundRobinMode::SeededShuffle { seed: 42 },
            },
        ],
        zones: vec![
            KeyVelocityZone {
                zone_id: 1,
                key_min: 36,
                key_max: 36,
                root_key: 36,
                pitch_track: false,
                vel_min: 1,
                vel_max: 127,
                round_robin_group_id: None,
                choke_group: None,
                slots: vec![SamplerSlot {
                    slot_id: 101,
                    source: SamplerSlotSource::WhiteboxPercussion {
                        kind: WhiteboxDrumKind::Kick,
                        duration_ms: 280.0,
                    },
                    sample_start_frame: 0,
                    sample_end_frame: 12_000,
                    loop_range: None,
                    pitch_tune: zero_tune(),
                    gain_db: 0.0,
                    pan: 0.0,
                    amp_adsr: default_adsr(40.0),
                    filter: bypass_filter(),
                    output_sends: vec![SamplerSendGain {
                        bus_index: 0,
                        gain_db: -6.0,
                    }],
                }],
            },
            KeyVelocityZone {
                zone_id: 2,
                key_min: 38,
                key_max: 38,
                root_key: 38,
                pitch_track: false,
                vel_min: 1,
                vel_max: 127,
                round_robin_group_id: Some(1),
                choke_group: None,
                slots: vec![
                    SamplerSlot {
                        slot_id: 201,
                        source: SamplerSlotSource::AudioAsset {
                            asset_id: rr_asset_a,
                        },
                        sample_start_frame: 0,
                        sample_end_frame: asset_frames,
                        loop_range: None,
                        pitch_tune: zero_tune(),
                        gain_db: -2.0,
                        pan: -0.15,
                        amp_adsr: default_adsr(30.0),
                        filter: bypass_filter(),
                        output_sends: vec![SamplerSendGain {
                            bus_index: 1,
                            gain_db: 0.0,
                        }],
                    },
                    SamplerSlot {
                        slot_id: 202,
                        source: SamplerSlotSource::AudioAsset {
                            asset_id: rr_asset_b,
                        },
                        sample_start_frame: 0,
                        sample_end_frame: asset_frames,
                        loop_range: None,
                        pitch_tune: zero_tune(),
                        gain_db: -2.0,
                        pan: 0.15,
                        amp_adsr: default_adsr(30.0),
                        filter: bypass_filter(),
                        output_sends: vec![SamplerSendGain {
                            bus_index: 1,
                            gain_db: 0.0,
                        }],
                    },
                ],
            },
            KeyVelocityZone {
                zone_id: 3,
                key_min: 42,
                key_max: 42,
                root_key: 42,
                pitch_track: false,
                vel_min: 1,
                vel_max: 127,
                round_robin_group_id: None,
                choke_group: Some(choke_hat),
                slots: vec![SamplerSlot {
                    slot_id: 301,
                    source: SamplerSlotSource::WhiteboxPercussion {
                        kind: WhiteboxDrumKind::ClosedHat,
                        duration_ms: 90.0,
                    },
                    sample_start_frame: 0,
                    sample_end_frame: 4_000,
                    loop_range: None,
                    pitch_tune: zero_tune(),
                    gain_db: -3.0,
                    pan: 0.2,
                    amp_adsr: default_adsr(20.0),
                    filter: bypass_filter(),
                    output_sends: vec![],
                }],
            },
            KeyVelocityZone {
                zone_id: 4,
                key_min: 46,
                key_max: 46,
                root_key: 46,
                pitch_track: false,
                vel_min: 1,
                vel_max: 127,
                round_robin_group_id: None,
                choke_group: Some(choke_hat),
                slots: vec![SamplerSlot {
                    slot_id: 401,
                    source: SamplerSlotSource::WhiteboxPercussion {
                        kind: WhiteboxDrumKind::OpenHat,
                        duration_ms: 600.0,
                    },
                    sample_start_frame: 0,
                    sample_end_frame: 26_000,
                    loop_range: None,
                    pitch_tune: zero_tune(),
                    gain_db: -2.0,
                    pan: 0.2,
                    amp_adsr: default_adsr(80.0),
                    filter: bypass_filter(),
                    output_sends: vec![],
                }],
            },
            KeyVelocityZone {
                zone_id: 5,
                key_min: 60,
                key_max: 72,
                root_key: 60,
                pitch_track: true,
                vel_min: 1,
                vel_max: 70,
                round_robin_group_id: None,
                choke_group: None,
                slots: vec![SamplerSlot {
                    slot_id: 501,
                    source: SamplerSlotSource::AudioAsset {
                        asset_id: low_asset_id,
                    },
                    sample_start_frame: 0,
                    sample_end_frame: asset_frames,
                    loop_range: Some(SamplerLoopRange {
                        loop_start_frame: 512,
                        loop_end_frame: asset_frames - 512,
                        crossfade_frames: 256,
                    }),
                    pitch_tune: zero_tune(),
                    gain_db: -3.0,
                    pan: -0.1,
                    amp_adsr: SamplerAdsrConfig {
                        attack_ms: 5.0,
                        decay_ms: 30.0,
                        sustain_level: 0.85,
                        release_ms: 60.0,
                    },
                    filter: SamplerFilterConfig {
                        enabled: true,
                        mode: SamplerFilterMode::Lowpass,
                        cutoff_hz: 2_800.0,
                        resonance_q: 1.0,
                        env_depth_hz: 1_600.0,
                        env_adsr: SamplerAdsrConfig {
                            attack_ms: 4.0,
                            decay_ms: 80.0,
                            sustain_level: 0.4,
                            release_ms: 50.0,
                        },
                    },
                    output_sends: vec![SamplerSendGain {
                        bus_index: 0,
                        gain_db: -3.0,
                    }],
                }],
            },
            KeyVelocityZone {
                zone_id: 6,
                key_min: 60,
                key_max: 72,
                root_key: 60,
                pitch_track: true,
                vel_min: 71,
                vel_max: 127,
                round_robin_group_id: None,
                choke_group: None,
                slots: vec![SamplerSlot {
                    slot_id: 601,
                    source: SamplerSlotSource::AudioAsset {
                        asset_id: high_asset_id,
                    },
                    sample_start_frame: 0,
                    sample_end_frame: asset_frames,
                    loop_range: Some(SamplerLoopRange {
                        loop_start_frame: 512,
                        loop_end_frame: asset_frames - 512,
                        crossfade_frames: 256,
                    }),
                    pitch_tune: SamplerPitchTune {
                        semitones: 0,
                        cents: 5.0,
                    },
                    gain_db: -2.0,
                    pan: 0.1,
                    amp_adsr: SamplerAdsrConfig {
                        attack_ms: 3.0,
                        decay_ms: 30.0,
                        sustain_level: 0.9,
                        release_ms: 60.0,
                    },
                    filter: SamplerFilterConfig {
                        enabled: true,
                        mode: SamplerFilterMode::Lowpass,
                        cutoff_hz: 5_500.0,
                        resonance_q: 1.1,
                        env_depth_hz: 2_000.0,
                        env_adsr: default_adsr(50.0),
                    },
                    output_sends: vec![SamplerSendGain {
                        bus_index: 1,
                        gain_db: -2.0,
                    }],
                }],
            },
            KeyVelocityZone {
                zone_id: 7,
                key_min: 74,
                key_max: 84,
                root_key: 74,
                pitch_track: true,
                vel_min: 1,
                vel_max: 127,
                round_robin_group_id: None,
                choke_group: None,
                slots: vec![SamplerSlot {
                    slot_id: 701,
                    source: SamplerSlotSource::AudioAsset {
                        asset_id: loop_asset_id,
                    },
                    sample_start_frame: 0,
                    sample_end_frame: asset_frames,
                    loop_range: Some(SamplerLoopRange {
                        loop_start_frame: 256,
                        loop_end_frame: asset_frames - 256,
                        crossfade_frames: 128,
                    }),
                    pitch_tune: zero_tune(),
                    gain_db: -4.0,
                    pan: 0.0,
                    amp_adsr: default_adsr(40.0),
                    filter: bypass_filter(),
                    output_sends: vec![],
                }],
            },
        ],
    }
}

fn assert_patch_is_serde<T: serde::Serialize + serde::de::DeserializeOwned>() {}

#[test]
fn sampler_matrix_fail_fast_validation_and_patch_contract() {
    assert_patch_is_serde::<SamplerMatrixPatch>();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(101);
    let mut assets = AudioAssetStore::new();
    let a1 = AudioAssetId::new(1);
    let a2 = AudioAssetId::new(2);
    let a3 = AudioAssetId::new(3);
    let a4 = AudioAssetId::new(4);
    let a5 = AudioAssetId::new(5);
    let frames = 4_096usize;
    assets.insert(make_sine_asset(a1, 48_000, frames, 220.0, 0.5));
    assets.insert(make_sine_asset(a2, 48_000, frames, 880.0, 0.5));
    assets.insert(make_sine_asset(a3, 48_000, frames, 330.0, 0.5));
    assets.insert(make_sine_asset(a4, 48_000, frames, 660.0, 0.5));
    assets.insert(make_sine_asset(a5, 48_000, frames, 440.0, 0.5));

    let base = build_hybrid_drum_and_multisampler_patch(a1, a2, a3, a4, a5, frames as u64);
    assert!(CompiledSamplerMatrix::compile(&base, sr, &assets, seed).is_ok());

    assert!(matches!(
        ChokeGroupId::new(0),
        Err(SamplerMatrixError::InvalidChokeGroupId { choke_group_id: 0 })
    ));

    let mut bad_key = base.clone();
    bad_key.zones[0].key_min = 60;
    bad_key.zones[0].key_max = 48;
    assert!(matches!(
        CompiledSamplerMatrix::compile(&bad_key, sr, &assets, seed),
        Err(SamplerMatrixError::InvalidKeyRange { .. })
    ));

    let mut bad_vel = base.clone();
    bad_vel.zones[0].vel_min = 0;
    assert!(matches!(
        CompiledSamplerMatrix::compile(&bad_vel, sr, &assets, seed),
        Err(SamplerMatrixError::InvalidVelocityRange { .. })
    ));

    let mut bad_rr = base.clone();
    bad_rr.zones[0].round_robin_group_id = Some(999);
    assert!(matches!(
        CompiledSamplerMatrix::compile(&bad_rr, sr, &assets, seed),
        Err(SamplerMatrixError::UnknownRoundRobinGroup { group_id: 999, .. })
    ));

    let mut bad_sample = base.clone();
    bad_sample.zones[4].slots[0].sample_start_frame = 2_000;
    bad_sample.zones[4].slots[0].sample_end_frame = 1_000;
    assert!(matches!(
        CompiledSamplerMatrix::compile(&bad_sample, sr, &assets, seed),
        Err(SamplerMatrixError::InvalidSampleRange { .. })
    ));

    let mut bad_loop = base.clone();
    bad_loop.zones[4].slots[0].loop_range = Some(SamplerLoopRange {
        loop_start_frame: 3_000,
        loop_end_frame: 2_000,
        crossfade_frames: 0,
    });
    assert!(matches!(
        CompiledSamplerMatrix::compile(&bad_loop, sr, &assets, seed),
        Err(SamplerMatrixError::InvalidLoopRange { .. })
    ));

    let mut bad_xfade = base.clone();
    bad_xfade.zones[4].slots[0].loop_range = Some(SamplerLoopRange {
        loop_start_frame: 1_000,
        loop_end_frame: 1_100,
        crossfade_frames: 80,
    });
    assert!(matches!(
        CompiledSamplerMatrix::compile(&bad_xfade, sr, &assets, seed),
        Err(SamplerMatrixError::InvalidLoopCrossfade { .. })
    ));

    let mut bad_send = base.clone();
    bad_send.zones[0].slots[0].output_sends = vec![SamplerSendGain {
        bus_index: SAMPLER_MATRIX_MAX_SEND_BUSES,
        gain_db: 0.0,
    }];
    assert!(matches!(
        CompiledSamplerMatrix::compile(&bad_send, sr, &assets, seed),
        Err(SamplerMatrixError::InvalidSendBusIndex { .. })
    ));

    let mut missing_asset = base.clone();
    missing_asset.zones[4].slots[0].source = SamplerSlotSource::AudioAsset {
        asset_id: AudioAssetId::new(9_999),
    };
    assert!(matches!(
        CompiledSamplerMatrix::compile(&missing_asset, sr, &assets, seed),
        Err(SamplerMatrixError::MissingAudioAsset { .. })
    ));
}

#[test]
fn sampler_matrix_realtime_process_block_zero_heap_allocations() {
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(77);
    let mut assets = AudioAssetStore::new();
    let a1 = AudioAssetId::new(11);
    let a2 = AudioAssetId::new(12);
    let a3 = AudioAssetId::new(13);
    let a4 = AudioAssetId::new(14);
    let a5 = AudioAssetId::new(15);
    let frames = 4_096usize;
    assets.insert(make_sine_asset(a1, 44_100, frames, 220.0, 0.45));
    assets.insert(make_sine_asset(a2, 48_000, frames, 660.0, 0.45));
    assets.insert(make_sine_asset(a3, 48_000, frames, 330.0, 0.45));
    assets.insert(make_sine_asset(a4, 48_000, frames, 550.0, 0.45));
    assets.insert(make_sine_asset(a5, 48_000, frames, 440.0, 0.45));

    let patch = build_hybrid_drum_and_multisampler_patch(a1, a2, a3, a4, a5, frames as u64);
    let compiled = CompiledSamplerMatrix::compile(&patch, sr, &assets, seed).unwrap();
    let mut engine = SamplerMatrixEngine::new(compiled);

    let events = [
        SamplerNoteEvent {
            sample_frame: 0,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: 36,
                velocity: 110,
                source: NoteSource::Sequence,
            },
        },
        SamplerNoteEvent {
            sample_frame: 32,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: 46,
                velocity: 95,
                source: NoteSource::Sequence,
            },
        },
        SamplerNoteEvent {
            sample_frame: 96,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: 60,
                velocity: 100,
                source: NoteSource::Sequence,
            },
        },
        SamplerNoteEvent {
            sample_frame: 256,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: 42,
                velocity: 105,
                source: NoteSource::Sequence,
            },
        },
        SamplerNoteEvent {
            sample_frame: 384,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: 38,
                velocity: 100,
                source: NoteSource::Sequence,
            },
        },
        SamplerNoteEvent {
            sample_frame: 512,
            kind: SamplerNoteEventKind::NoteOff {
                pitch: 60,
                source: NoteSource::Sequence,
            },
        },
    ];

    let mut out = BlockOutput::zeroed();
    let mut send_l = [[0.0_f64; BLOCK_FRAMES]; 2];
    let mut send_r = [[0.0_f64; BLOCK_FRAMES]; 2];
    let cutoff_hash = param_key_hash("cutoff_scale");
    let gain_hash = param_key_hash("gain_db");

    assert_no_alloc(|| {
        for block_idx in 0..32 {
            if block_idx == 4 {
                assert!(engine.set_float_param_by_hash(cutoff_hash, 1.25));
                assert!(engine.set_float_param_by_hash(gain_hash, -2.5));
            }
            engine
                .process_block_with_sends(&events, &mut out, &mut send_l, &mut send_r)
                .unwrap();
        }
    });

    assert!(out.left.iter().all(|s| s.is_finite()));
    assert!(out.right.iter().all(|s| s.is_finite()));
}

#[test]
fn sampler_matrix_choke_group_smooth_cutoff_without_clicks() {
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(202);
    let assets = AudioAssetStore::new();
    let choke_id = ChokeGroupId::new(1).unwrap();

    let patch = SamplerMatrixPatch {
        name: "Choke Group Gate".to_string(),
        master_gain_db: 0.0,
        choke_fade_ms: 8.0,
        dc_block_enabled: true,
        safety_limiter_enabled: true,
        send_bus_count: 0,
        round_robin_groups: vec![],
        zones: vec![
            KeyVelocityZone {
                zone_id: 1,
                key_min: 46,
                key_max: 46,
                root_key: 46,
                pitch_track: false,
                vel_min: 1,
                vel_max: 127,
                round_robin_group_id: None,
                choke_group: Some(choke_id),
                slots: vec![SamplerSlot {
                    slot_id: 1,
                    source: SamplerSlotSource::WhiteboxPercussion {
                        kind: WhiteboxDrumKind::OpenHat,
                        duration_ms: 800.0,
                    },
                    sample_start_frame: 0,
                    sample_end_frame: 36_000,
                    loop_range: None,
                    pitch_tune: zero_tune(),
                    gain_db: 0.0,
                    pan: 0.0,
                    amp_adsr: default_adsr(40.0),
                    filter: bypass_filter(),
                    output_sends: vec![],
                }],
            },
            KeyVelocityZone {
                zone_id: 2,
                key_min: 42,
                key_max: 42,
                root_key: 42,
                pitch_track: false,
                vel_min: 1,
                vel_max: 127,
                round_robin_group_id: None,
                choke_group: Some(choke_id),
                slots: vec![SamplerSlot {
                    slot_id: 2,
                    source: SamplerSlotSource::WhiteboxPercussion {
                        kind: WhiteboxDrumKind::ClosedHat,
                        duration_ms: 40.0,
                    },
                    sample_start_frame: 0,
                    sample_end_frame: 1_800,
                    loop_range: None,
                    pitch_tune: zero_tune(),
                    gain_db: -6.0,
                    pan: 0.0,
                    amp_adsr: default_adsr(10.0),
                    filter: bypass_filter(),
                    output_sends: vec![],
                }],
            },
        ],
    };

    let compiled = CompiledSamplerMatrix::compile(&patch, sr, &assets, seed).unwrap();
    let mut unchoked_engine = SamplerMatrixEngine::new(compiled.clone());
    let mut choked_engine = SamplerMatrixEngine::new(compiled);

    let total_frames = 24_000usize;
    let open_only = [SamplerNoteEvent {
        sample_frame: 0,
        kind: SamplerNoteEventKind::NoteOn {
            pitch: 46,
            velocity: 120,
            source: NoteSource::Sequence,
        },
    }];
    let open_then_closed = [
        open_only[0],
        SamplerNoteEvent {
            sample_frame: 4_800,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: 42,
                velocity: 110,
                source: NoteSource::Sequence,
            },
        },
    ];

    let out_open = unchoked_engine
        .render_offline(&open_only, total_frames)
        .unwrap();
    let out_choked = choked_engine
        .render_offline(&open_then_closed, total_frames)
        .unwrap();

    let tail_open_rms = rms(&out_open.left[10_000..20_000]);
    let tail_choked_rms = rms(&out_choked.left[10_000..20_000]);
    assert!(tail_open_rms > 0.01);
    assert!(
        tail_choked_rms < tail_open_rms * 0.05,
        "choke failed to silence open hat tail: open={tail_open_rms}, choked={tail_choked_rms}"
    );

    let choke_window_delta = max_adjacent_delta(&out_choked.left[4_750..5_400]);
    assert!(
        choke_window_delta < 0.65,
        "choke transition step delta too high: {choke_window_delta}"
    );
    assert_eq!(out_choked.report.core.nan_inf_count, 0);
    assert_eq!(out_choked.report.core.clip_sample_count, 0);
    assert!(out_choked.report.core.dc_offset_l.abs() < 1e-3);
}

#[test]
fn sampler_matrix_round_robin_velocity_layers_and_loop_playback() {
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(303);
    let mut assets = AudioAssetStore::new();
    let rr_a = AudioAssetId::new(31);
    let rr_b = AudioAssetId::new(32);
    let vel_soft = AudioAssetId::new(33);
    let vel_hard = AudioAssetId::new(34);
    let loop_id = AudioAssetId::new(35);
    let frames = 2_048usize;
    assets.insert(make_sine_asset(rr_a, 48_000, frames, 240.0, 0.4));
    assets.insert(make_sine_asset(rr_b, 48_000, frames, 960.0, 0.4));
    assets.insert(make_sine_asset(vel_soft, 48_000, frames, 180.0, 0.35));
    assets.insert(make_sine_asset(vel_hard, 48_000, frames, 1_440.0, 0.5));
    assets.insert(make_sine_asset(loop_id, 48_000, frames, 440.0, 0.45));

    let patch = build_hybrid_drum_and_multisampler_patch(
        vel_soft,
        vel_hard,
        rr_a,
        rr_b,
        loop_id,
        frames as u64,
    );
    let compiled = CompiledSamplerMatrix::compile(&patch, sr, &assets, seed).unwrap();
    let mut engine = SamplerMatrixEngine::new(compiled.clone());

    let rr_events = [
        SamplerNoteEvent {
            sample_frame: 0,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: 38,
                velocity: 100,
                source: NoteSource::Sequence,
            },
        },
        SamplerNoteEvent {
            sample_frame: 4_096,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: 38,
                velocity: 100,
                source: NoteSource::Sequence,
            },
        },
        SamplerNoteEvent {
            sample_frame: 8_192,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: 38,
                velocity: 100,
                source: NoteSource::Sequence,
            },
        },
    ];
    let rr_out = engine.render_offline(&rr_events, 12_288).unwrap();
    let hit1 = &rr_out.left[0..2_048];
    let hit2 = &rr_out.left[4_096..6_144];
    let hit3 = &rr_out.left[8_192..10_240];
    let diff_1_2: f32 = hit1
        .iter()
        .zip(hit2.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max);
    let diff_1_3: f32 = hit1
        .iter()
        .zip(hit3.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max);
    assert!(
        diff_1_2 > 0.05,
        "sequential round-robin must alternate slots"
    );
    assert!(
        diff_1_3 < 0.02,
        "sequential round-robin must cycle deterministically back to slot 0: diff={diff_1_3}"
    );

    let loop_events = [
        SamplerNoteEvent {
            sample_frame: 0,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: 74,
                velocity: 110,
                source: NoteSource::Sequence,
            },
        },
        SamplerNoteEvent {
            sample_frame: 14_000,
            kind: SamplerNoteEventKind::NoteOff {
                pitch: 74,
                source: NoteSource::Sequence,
            },
        },
    ];
    let loop_out = engine.render_offline(&loop_events, 18_000).unwrap();
    let sustained_rms = rms(&loop_out.left[6_000..12_000]);
    let released_tail_rms = rms(&loop_out.left[16_500..18_000]);
    assert!(
        sustained_rms > 0.05,
        "loop playback must sustain past original 2048-frame buffer length"
    );
    assert!(
        released_tail_rms < sustained_rms * 0.15,
        "loop voice must release cleanly after NoteOff"
    );

    let soft_events = [SamplerNoteEvent {
        sample_frame: 0,
        kind: SamplerNoteEventKind::NoteOn {
            pitch: 60,
            velocity: 45,
            source: NoteSource::Sequence,
        },
    }];
    let hard_events = [SamplerNoteEvent {
        sample_frame: 0,
        kind: SamplerNoteEventKind::NoteOn {
            pitch: 60,
            velocity: 120,
            source: NoteSource::Sequence,
        },
    }];
    let soft_out = engine.render_offline(&soft_events, 4_096).unwrap();
    let hard_out = engine.render_offline(&hard_events, 4_096).unwrap();
    assert!(
        hard_out.report.core.band_energies.high_dbfs > soft_out.report.core.band_energies.high_dbfs
            || hard_out.report.core.rms_dbfs > soft_out.report.core.rms_dbfs + 3.0
    );
    assert!(rms(&soft_out.send_left[0]) > 0.01);
    assert!(rms(&soft_out.send_left[1]) < 1e-6);
    assert!(rms(&hard_out.send_left[1]) > 0.01);
    assert!(rms(&hard_out.send_left[0]) < 1e-6);
}

#[test]
fn sampler_matrix_offline_and_realtime_parity_and_acoustic_gate() {
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(404);
    let mut assets = AudioAssetStore::new();
    let a1 = AudioAssetId::new(41);
    let a2 = AudioAssetId::new(42);
    let a3 = AudioAssetId::new(43);
    let a4 = AudioAssetId::new(44);
    let a5 = AudioAssetId::new(45);
    let frames = 4_096usize;
    assets.insert(make_sine_asset(a1, 44_100, frames, 220.0, 0.45));
    assets.insert(make_sine_asset(a2, 48_000, frames, 880.0, 0.45));
    assets.insert(make_sine_asset(a3, 44_100, frames, 330.0, 0.45));
    assets.insert(make_sine_asset(a4, 48_000, frames, 660.0, 0.45));
    assets.insert(make_sine_asset(a5, 48_000, frames, 523.25, 0.40));

    let patch = build_hybrid_drum_and_multisampler_patch(a1, a2, a3, a4, a5, frames as u64);
    let compiled = CompiledSamplerMatrix::compile(&patch, sr, &assets, seed).unwrap();

    let total_frames = 24_000usize;
    let events = [
        SamplerNoteEvent {
            sample_frame: 0,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: 36,
                velocity: 118,
                source: NoteSource::Sequence,
            },
        },
        SamplerNoteEvent {
            sample_frame: 0,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: 60,
                velocity: 55,
                source: NoteSource::Sequence,
            },
        },
        SamplerNoteEvent {
            sample_frame: 0,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: 67,
                velocity: 110,
                source: NoteSource::Sequence,
            },
        },
        SamplerNoteEvent {
            sample_frame: 2_400,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: 46,
                velocity: 100,
                source: NoteSource::Sequence,
            },
        },
        SamplerNoteEvent {
            sample_frame: 6_000,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: 42,
                velocity: 105,
                source: NoteSource::Sequence,
            },
        },
        SamplerNoteEvent {
            sample_frame: 8_000,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: 38,
                velocity: 115,
                source: NoteSource::Sequence,
            },
        },
        SamplerNoteEvent {
            sample_frame: 12_000,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: 74,
                velocity: 95,
                source: NoteSource::Sequence,
            },
        },
        SamplerNoteEvent {
            sample_frame: 18_000,
            kind: SamplerNoteEventKind::AllNotesOff,
        },
    ];

    let mut offline_engine = SamplerMatrixEngine::new(compiled.clone());
    let offline = offline_engine
        .render_offline(&events, total_frames)
        .unwrap();

    let mut realtime_engine = SamplerMatrixEngine::new(compiled);
    let mut rt_left = Vec::with_capacity(total_frames);
    let mut rt_right = Vec::with_capacity(total_frames);
    let mut block = BlockOutput::zeroed();
    let mut rendered = 0usize;
    while rendered < total_frames {
        realtime_engine.process_block(&events, &mut block);
        let take = (total_frames - rendered).min(BLOCK_FRAMES);
        rt_left.extend_from_slice(&block.left[..take]);
        rt_right.extend_from_slice(&block.right[..take]);
        rendered += take;
    }

    let mut max_abs_diff = 0.0_f64;
    for i in 0..total_frames {
        max_abs_diff = max_abs_diff.max((f64::from(offline.left[i]) - f64::from(rt_left[i])).abs());
        max_abs_diff =
            max_abs_diff.max((f64::from(offline.right[i]) - f64::from(rt_right[i])).abs());
    }
    assert!(
        max_abs_diff <= 1e-6,
        "offline vs realtime sample diff exceeded 1e-6: {max_abs_diff}"
    );

    let detailed = analyze_stereo_slices_detailed(&offline.left, &offline.right, sr);
    assert_eq!(detailed.core.nan_inf_count, 0);
    assert_eq!(detailed.core.clip_sample_count, 0);
    assert!(detailed.core.peak_abs > 0.05 && detailed.core.peak_abs < 1.0);
    assert!(detailed.core.rms_dbfs > -40.0);
    assert!(detailed.core.dc_offset_l.abs() < 1e-3);
    assert!(detailed.core.dc_offset_r.abs() < 1e-3);
    assert!(detailed.core.band_energies.low_dbfs > -50.0);
    assert!(detailed.core.band_energies.mid_dbfs > -50.0);
    assert!(detailed.core.band_energies.high_dbfs > -55.0);
}

#[test]
fn sampler_matrix_seeded_shuffle_round_robin_and_multi_zone_layering() {
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(505);
    let mut assets = AudioAssetStore::new();
    let s1 = AudioAssetId::new(51);
    let s2 = AudioAssetId::new(52);
    let s3 = AudioAssetId::new(53);
    let layer_b = AudioAssetId::new(54);
    let frames = 2_048usize;
    assets.insert(make_sine_asset(s1, 48_000, frames, 200.0, 0.35));
    assets.insert(make_sine_asset(s2, 48_000, frames, 500.0, 0.35));
    assets.insert(make_sine_asset(s3, 48_000, frames, 1_100.0, 0.35));
    assets.insert(make_sine_asset(layer_b, 48_000, frames, 150.0, 0.35));

    let patch = SamplerMatrixPatch {
        name: "Seeded Shuffle & Multi-Zone Layering".to_string(),
        master_gain_db: -3.0,
        choke_fade_ms: 5.0,
        dc_block_enabled: true,
        safety_limiter_enabled: true,
        send_bus_count: 0,
        round_robin_groups: vec![RoundRobinGroup {
            group_id: 7,
            mode: RoundRobinMode::SeededShuffle { seed: 9_876 },
        }],
        zones: vec![
            KeyVelocityZone {
                zone_id: 1,
                key_min: 48,
                key_max: 64,
                root_key: 60,
                pitch_track: true,
                vel_min: 1,
                vel_max: 127,
                round_robin_group_id: Some(7),
                choke_group: None,
                slots: vec![
                    SamplerSlot {
                        slot_id: 1,
                        source: SamplerSlotSource::AudioAsset { asset_id: s1 },
                        sample_start_frame: 0,
                        sample_end_frame: frames as u64,
                        loop_range: None,
                        pitch_tune: zero_tune(),
                        gain_db: 0.0,
                        pan: -0.2,
                        amp_adsr: default_adsr(20.0),
                        filter: bypass_filter(),
                        output_sends: vec![],
                    },
                    SamplerSlot {
                        slot_id: 2,
                        source: SamplerSlotSource::AudioAsset { asset_id: s2 },
                        sample_start_frame: 0,
                        sample_end_frame: frames as u64,
                        loop_range: None,
                        pitch_tune: zero_tune(),
                        gain_db: 0.0,
                        pan: 0.0,
                        amp_adsr: default_adsr(20.0),
                        filter: bypass_filter(),
                        output_sends: vec![],
                    },
                    SamplerSlot {
                        slot_id: 3,
                        source: SamplerSlotSource::AudioAsset { asset_id: s3 },
                        sample_start_frame: 0,
                        sample_end_frame: frames as u64,
                        loop_range: None,
                        pitch_tune: zero_tune(),
                        gain_db: 0.0,
                        pan: 0.2,
                        amp_adsr: default_adsr(20.0),
                        filter: bypass_filter(),
                        output_sends: vec![],
                    },
                ],
            },
            KeyVelocityZone {
                zone_id: 2,
                key_min: 55,
                key_max: 64,
                root_key: 60,
                pitch_track: true,
                vel_min: 1,
                vel_max: 127,
                round_robin_group_id: None,
                choke_group: None,
                slots: vec![SamplerSlot {
                    slot_id: 4,
                    source: SamplerSlotSource::AudioAsset { asset_id: layer_b },
                    sample_start_frame: 0,
                    sample_end_frame: frames as u64,
                    loop_range: None,
                    pitch_tune: SamplerPitchTune {
                        semitones: 12,
                        cents: -10.0,
                    },
                    gain_db: -3.0,
                    pan: 0.0,
                    amp_adsr: default_adsr(20.0),
                    filter: bypass_filter(),
                    output_sends: vec![],
                }],
            },
        ],
    };

    let compiled = CompiledSamplerMatrix::compile(&patch, sr, &assets, seed).unwrap();
    let mut engine_a = SamplerMatrixEngine::new(compiled.clone());
    let mut engine_b = SamplerMatrixEngine::new(compiled);

    let events = [
        SamplerNoteEvent {
            sample_frame: 0,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: 50,
                velocity: 100,
                source: NoteSource::Sequence,
            },
        },
        SamplerNoteEvent {
            sample_frame: 3_072,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: 50,
                velocity: 100,
                source: NoteSource::Sequence,
            },
        },
        SamplerNoteEvent {
            sample_frame: 6_144,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: 60,
                velocity: 100,
                source: NoteSource::Sequence,
            },
        },
    ];

    let out_a = engine_a.render_offline(&events, 9_216).unwrap();
    let out_b = engine_b.render_offline(&events, 9_216).unwrap();
    assert_eq!(out_a.left, out_b.left);
    assert_eq!(out_a.right, out_b.right);

    let hit1 = &out_a.left[0..2_048];
    let hit2 = &out_a.left[3_072..5_120];
    let max_diff = hit1
        .iter()
        .zip(hit2.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        max_diff > 0.02,
        "seeded shuffle must avoid immediate repeat"
    );

    engine_a.reset();
    engine_a.note_on(50, 100, NoteSource::Live);
    assert_eq!(engine_a.active_voice_count(), 1);
    engine_a.note_on(60, 100, NoteSource::Live);
    assert_eq!(engine_a.active_voice_count(), 3);
}

#[test]
fn sampler_matrix_voice_pool_stealing_under_polyphonic_burst_is_safe() {
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(606);
    let assets = AudioAssetStore::new();
    let patch = SamplerMatrixPatch {
        name: "Polyphonic Burst Stress".to_string(),
        master_gain_db: -6.0,
        choke_fade_ms: 4.0,
        dc_block_enabled: true,
        safety_limiter_enabled: true,
        send_bus_count: 0,
        round_robin_groups: vec![],
        zones: vec![KeyVelocityZone {
            zone_id: 1,
            key_min: 36,
            key_max: 96,
            root_key: 60,
            pitch_track: true,
            vel_min: 1,
            vel_max: 127,
            round_robin_group_id: None,
            choke_group: None,
            slots: vec![SamplerSlot {
                slot_id: 1,
                source: SamplerSlotSource::WhiteboxPercussion {
                    kind: WhiteboxDrumKind::MidTom,
                    duration_ms: 400.0,
                },
                sample_start_frame: 0,
                sample_end_frame: 18_000,
                loop_range: None,
                pitch_tune: zero_tune(),
                gain_db: -6.0,
                pan: 0.0,
                amp_adsr: default_adsr(60.0),
                filter: bypass_filter(),
                output_sends: vec![],
            }],
        }],
    };

    let compiled = CompiledSamplerMatrix::compile(&patch, sr, &assets, seed).unwrap();
    let mut engine = SamplerMatrixEngine::new(compiled);
    let mut out = BlockOutput::zeroed();
    let mut left = Vec::new();
    let mut right = Vec::new();

    assert_no_alloc(|| {
        for i in 0..48_u8 {
            engine.note_on(36 + (i % 48), 110, NoteSource::Sequence);
            engine.process_block(&[], &mut out);
        }
        engine.hard_fade(64);
        for _ in 0..8 {
            engine.process_block(&[], &mut out);
        }
    });

    engine.reset();
    let mut events = Vec::new();
    for i in 0..48_u64 {
        events.push(SamplerNoteEvent {
            sample_frame: i * 64,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: 36 + ((i as u8) % 48),
                velocity: 100,
                source: NoteSource::Sequence,
            },
        });
    }
    let rendered = engine.render_offline(&events, 8_192).unwrap();
    left.extend_from_slice(&rendered.left);
    right.extend_from_slice(&rendered.right);
    let report = analyze_stereo_slices_detailed(&left, &right, sr);
    assert_eq!(report.core.nan_inf_count, 0);
    assert_eq!(report.core.clip_sample_count, 0);
    assert!(report.core.peak_abs > 0.05 && report.core.peak_abs < 1.0);
    assert!(report.core.dc_offset_l.abs() < 1e-3);
    assert!(report.core.dc_offset_r.abs() < 1e-3);
}
