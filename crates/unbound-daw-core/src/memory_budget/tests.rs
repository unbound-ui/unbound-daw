use std::collections::{BTreeMap, BTreeSet};

use crate::audio_clip::{WaveformPeakBucket, WaveformPeakLevel, WaveformPeaks};
use crate::automation::{AutomationCurve, AutomationLane, AutomationPoint, AutomationTarget};
use crate::bus::Actor;
use crate::freeze::TrackFreezeState;
use crate::id::{
    AudioAssetId, AutomationLaneId, AutomationPointId, ClipId, NoteId, PatchNodeId,
    ProjectRevision, TrackId, TransactionId,
};
use crate::midi_record::TrackRecordArm;
use crate::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use crate::patch::{FiniteF64, NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use crate::timebase::{BeatUnit, BpmMilli, Tick, TickDuration, TimeSignature, Timebase};

use super::{
    BoundedUndoArena, DEFAULT_HOT_SNAPSHOT_COUNT, MemoryBudgetCategory, MemoryBudgetCenter,
    MemoryBudgetError, MemoryBudgetPolicy, MemoryPressureLevel, MemoryTelemetryCounters,
    PeakLookupOutcome, StructuralProjectSnapshot, WaveformPeakLruCache, estimate_project_bytes,
    estimate_waveform_peaks_bytes,
};

const MIB: u64 = 1024 * 1024;

fn make_non_empty(text: &str) -> NonEmptyString {
    NonEmptyString::new(text).unwrap_or_else(|_| unreachable!())
}

fn make_gain(db: f64) -> GainDb {
    GainDb::new(db).unwrap_or_else(|_| unreachable!())
}

fn make_pan(pan: f64) -> Pan {
    Pan::new(pan).unwrap_or_else(|_| unreachable!())
}

fn make_finite(val: f64) -> FiniteF64 {
    FiniteF64::new(val).unwrap_or_else(|_| unreachable!())
}

fn make_pitch(val: u8) -> MidiPitch {
    MidiPitch::new(val).unwrap_or_else(|_| unreachable!())
}

fn make_velocity(val: u8) -> MidiVelocity {
    MidiVelocity::new(val).unwrap_or_else(|_| unreachable!())
}

fn make_duration(ticks: u64) -> TickDuration {
    TickDuration::new(ticks).unwrap_or_else(|_| unreachable!())
}

fn make_timebase() -> Timebase {
    let bpm = BpmMilli::new(120_000).unwrap_or_else(|_| unreachable!());
    let ts = TimeSignature::new(4, BeatUnit::Quarter).unwrap_or_else(|_| unreachable!());
    Timebase::new(bpm, ts)
}

fn make_basic_patch(node_id: PatchNodeId) -> PatchGraph {
    let kind = NodeKindId::new("synth.basic").unwrap_or_else(|_| unreachable!());
    PatchGraph::new(PatchNode {
        id: node_id,
        kind,
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    })
}

fn build_benchmark_project(
    track_count: usize,
    notes_per_track: usize,
    automation_points_per_track: usize,
) -> Project {
    let mut project = Project::new(make_non_empty("RelW3Benchmark"), make_timebase());
    let mut next_note_id = 1_u64;
    let mut next_point_id = 1_u64;

    for t in 0..track_count {
        let track_id = TrackId::new((t as u64) + 1);
        let clip_id = ClipId::new((t as u64) + 1000);
        let node_id = PatchNodeId::new((t as u64) + 2000);
        let lane_id = AutomationLaneId::new((t as u64) + 3000);

        let mut notes = BTreeMap::new();
        for n in 0..notes_per_track {
            let note_id = NoteId::new(next_note_id);
            next_note_id += 1;
            let pitch = ((n % 48) + 36) as u8;
            let velocity = ((n % 100) + 20) as u8;
            notes.insert(
                note_id,
                MidiNote {
                    id: note_id,
                    start_offset: Tick::new((n as u64) * 240),
                    duration: make_duration(240),
                    pitch: make_pitch(pitch),
                    velocity: make_velocity(velocity),
                    extra_fields: BTreeMap::new(),
                },
            );
        }

        let mut clips = BTreeMap::new();
        clips.insert(
            clip_id,
            MidiClip {
                id: clip_id,
                name: make_non_empty(&format!("Clip-{t}")),
                start: Tick::ZERO,
                duration: make_duration((notes_per_track as u64) * 240 + 480),
                notes,
                extra_fields: BTreeMap::new(),
            },
        );

        let track = Track {
            id: track_id,
            name: make_non_empty(&format!("Track-{t}")),
            mute: false,
            solo: false,
            gain_db: make_gain(0.0),
            pan: make_pan(0.0),
            color_index: (t % 12) as u8,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            patch: make_basic_patch(node_id),
            clips,
            audio_clips: BTreeMap::new(),
            freeze_state: TrackFreezeState::Unfrozen,
            extra_fields: BTreeMap::new(),
        };
        project.tracks.insert(track_id, track);

        let mut points = BTreeMap::new();
        for p in 0..automation_points_per_track {
            let point_id = AutomationPointId::new(next_point_id);
            next_point_id += 1;
            points.insert(
                point_id,
                AutomationPoint {
                    id: point_id,
                    tick: Tick::new((p as u64) * 480),
                    value: make_finite((p as f64) / (automation_points_per_track.max(1) as f64)),
                    curve: AutomationCurve::Linear,
                    extra_fields: BTreeMap::new(),
                },
            );
        }
        project.automation_lanes.insert(
            lane_id,
            AutomationLane {
                id: lane_id,
                target: AutomationTarget::TrackGainDb { track_id },
                enabled: true,
                points,
                extra_fields: BTreeMap::new(),
            },
        );
    }

    project
}

fn make_waveform_peaks_with_approx_bytes(target_bytes: usize) -> WaveformPeaks {
    let bucket_size = std::mem::size_of::<WaveformPeakBucket>();
    let base_overhead =
        std::mem::size_of::<WaveformPeaks>() + std::mem::size_of::<WaveformPeakLevel>();
    let bucket_count = target_bytes.saturating_sub(base_overhead) / bucket_size;
    let buckets = vec![
        WaveformPeakBucket {
            min_l: -0.5,
            max_l: 0.5,
            min_r: -0.4,
            max_r: 0.4,
        };
        bucket_count
    ];
    WaveformPeaks {
        source_sample_rate_hz: 48_000,
        source_frame_count: (bucket_count as u64) * 64,
        channels: 2,
        levels: vec![WaveformPeakLevel {
            frames_per_bucket: 64,
            buckets,
        }],
    }
}

#[test]
fn structural_snapshot_shares_untouched_63_tracks() {
    let project = build_benchmark_project(64, 200, 16);
    let base = StructuralProjectSnapshot::from_project(&project);
    let mut edited = base.clone();
    assert!(edited.update_track(TrackId::new(17), |track| {
        track.gain_db = make_gain(-3.5);
    }));
    edited.set_revision(ProjectRevision::new(1));

    assert_eq!(base.shared_track_count_with(&edited), 63);
    assert_ne!(base.to_project(), edited.to_project());
}

#[test]
fn undo_memory_reduction_at_least_85_percent_and_bounded() {
    let project = build_benchmark_project(64, 200, 32);
    let single_project_bytes = estimate_project_bytes(&project);
    let steps = 500_usize;
    let full_clone_baseline_bytes = single_project_bytes.saturating_mul(steps as u64);

    let policy = MemoryBudgetPolicy {
        undo_stack_max_bytes: 64 * MIB,
        redo_stack_max_bytes: 32 * MIB,
        ..MemoryBudgetPolicy::default()
    };
    let mut arena = BoundedUndoArena::new(&project, policy, DEFAULT_HOT_SNAPSHOT_COUNT)
        .unwrap_or_else(|err| panic!("arena init failed: {err}"));

    for step in 0..steps {
        let mut next = arena.current_snapshot().clone();
        let track_idx = (step % 64) as u64 + 1;
        let track_id = TrackId::new(track_idx);
        let clip_id = ClipId::new(track_idx - 1 + 1000);
        let lane_id = AutomationLaneId::new(track_idx - 1 + 3000);

        match step % 3 {
            0 => {
                let db = -12.0 + ((step % 24) as f64) * 0.5;
                assert!(next.update_track(track_id, |track| {
                    track.gain_db = make_gain(db);
                }));
            }
            1 => {
                assert!(next.update_track(track_id, |track| {
                    if let Some(clip) = track.clips.get_mut(&clip_id)
                        && let Some((_, note)) = clip.notes.iter_mut().next()
                    {
                        note.velocity = make_velocity(((step % 100) + 20) as u8);
                    }
                }));
            }
            _ => {
                assert!(next.update_automation_lane(lane_id, |lane| {
                    if let Some((_, point)) = lane.points.iter_mut().next() {
                        point.value = make_finite(((step % 100) as f64) / 100.0);
                    }
                }));
            }
        }
        next.set_revision(ProjectRevision::new((step as u64) + 1));

        arena.commit_snapshot(
            TransactionId::new((step as u64) + 1),
            Actor::Human,
            make_non_empty(&format!("Edit-{step}")),
            next,
        );

        assert!(
            arena.undo_stack_bytes() <= policy.undo_stack_max_bytes,
            "undo stack exceeded hard cap at step {step}: {} > {}",
            arena.undo_stack_bytes(),
            policy.undo_stack_max_bytes
        );
    }

    assert_eq!(arena.undo_depth(), steps);
    assert!(arena.undo_stack_peak_bytes() <= policy.undo_stack_max_bytes);
    assert!(arena.compressed_delta_count() >= steps - DEFAULT_HOT_SNAPSHOT_COUNT);

    let reduction_ratio =
        1.0 - (arena.undo_stack_peak_bytes() as f64) / (full_clone_baseline_bytes as f64);
    assert!(
        reduction_ratio >= 0.85,
        "expected >= 85% undo memory reduction, got {:.2}% (peak={} bytes, baseline={} bytes)",
        reduction_ratio * 100.0,
        arena.undo_stack_peak_bytes(),
        full_clone_baseline_bytes
    );
}

#[test]
fn undo_redo_200_steps_round_trip_exact_equivalence() {
    let project = build_benchmark_project(16, 40, 12);
    let policy = MemoryBudgetPolicy {
        undo_stack_max_bytes: 64 * MIB,
        redo_stack_max_bytes: 32 * MIB,
        ..MemoryBudgetPolicy::default()
    };
    let mut arena = BoundedUndoArena::new(&project, policy, 8)
        .unwrap_or_else(|err| panic!("arena init failed: {err}"));

    let total_steps = 200_usize;
    let mut baselines = Vec::with_capacity(total_steps + 1);
    baselines.push(arena.current_project());

    let mut extra_note_id = 900_000_u64;
    let mut extra_point_id = 950_000_u64;

    for step in 0..total_steps {
        let mut next = arena.current_snapshot().clone();
        let track_idx = (step % 16) as u64 + 1;
        let track_id = TrackId::new(track_idx);
        let clip_id = ClipId::new(track_idx - 1 + 1000);
        let lane_id = AutomationLaneId::new(track_idx - 1 + 3000);

        match step % 5 {
            0 => {
                let db = -18.0 + ((step % 30) as f64) * 0.5;
                let pan = -0.8 + ((step % 16) as f64) * 0.1;
                assert!(next.update_track(track_id, |track| {
                    track.gain_db = make_gain(db);
                    track.pan = make_pan(pan);
                    track.mute = step % 2 == 0;
                }));
            }
            1 => {
                let note_id = NoteId::new(extra_note_id);
                extra_note_id += 1;
                assert!(next.update_track(track_id, |track| {
                    if let Some(clip) = track.clips.get_mut(&clip_id) {
                        clip.notes.insert(
                            note_id,
                            MidiNote {
                                id: note_id,
                                start_offset: Tick::new((step as u64) * 120),
                                duration: make_duration(120),
                                pitch: make_pitch(60 + (step % 12) as u8),
                                velocity: make_velocity(96),
                                extra_fields: BTreeMap::new(),
                            },
                        );
                    }
                }));
            }
            2 => {
                assert!(next.update_track(track_id, |track| {
                    if let Some(clip) = track.clips.get_mut(&clip_id) {
                        let first_key = clip.notes.keys().next().copied();
                        if let Some(key) = first_key {
                            clip.notes.remove(&key);
                        }
                    }
                }));
            }
            3 => {
                let point_id = AutomationPointId::new(extra_point_id);
                extra_point_id += 1;
                assert!(next.update_automation_lane(lane_id, |lane| {
                    lane.points.insert(
                        point_id,
                        AutomationPoint {
                            id: point_id,
                            tick: Tick::new((step as u64) * 240),
                            value: make_finite(((step % 50) as f64) / 50.0),
                            curve: AutomationCurve::Step,
                            extra_fields: BTreeMap::new(),
                        },
                    );
                }));
            }
            _ => {
                assert!(next.update_track(track_id, |track| {
                    if let Some(clip) = track.clips.get_mut(&clip_id) {
                        clip.start = Tick::new((step as u64) * 60);
                        clip.name = make_non_empty(&format!("RenamedClip-{step}"));
                    }
                }));
            }
        }
        next.set_revision(ProjectRevision::new((step as u64) + 1));

        arena.commit_snapshot(
            TransactionId::new((step as u64) + 1),
            Actor::Human,
            make_non_empty(&format!("Step-{step}")),
            next,
        );
        baselines.push(arena.current_project());
    }

    assert_eq!(arena.undo_depth(), total_steps);
    assert!(arena.compressed_delta_count() >= total_steps - 8);

    for step in (0..total_steps).rev() {
        let meta = arena
            .undo()
            .unwrap_or_else(|err| panic!("undo failed at step {step}: {err}"));
        assert_eq!(meta.before_revision, ProjectRevision::new(step as u64));
        assert_eq!(arena.current_project(), baselines[step]);
        assert!(arena.redo_stack_bytes() <= policy.redo_stack_max_bytes);
    }
    assert!(!arena.can_undo());
    assert_eq!(arena.redo_depth(), total_steps);
    assert_eq!(arena.undo(), Err(MemoryBudgetError::NothingToUndo));

    for (step, expected_project) in baselines.iter().enumerate().take(total_steps + 1).skip(1) {
        let meta = arena
            .redo()
            .unwrap_or_else(|err| panic!("redo failed at step {step}: {err}"));
        assert_eq!(meta.after_revision, ProjectRevision::new(step as u64));
        assert_eq!(&arena.current_project(), expected_project);
        assert!(arena.undo_stack_bytes() <= policy.undo_stack_max_bytes);
    }
    assert!(!arena.can_redo());
    assert_eq!(arena.undo_depth(), total_steps);
    assert_eq!(arena.redo(), Err(MemoryBudgetError::NothingToRedo));
}

#[test]
fn redo_stack_respects_tight_byte_cap() {
    let project = build_benchmark_project(8, 20, 4);
    let tight_redo_cap = 24 * 1024;
    let policy = MemoryBudgetPolicy {
        undo_stack_max_bytes: 32 * MIB,
        redo_stack_max_bytes: tight_redo_cap,
        ..MemoryBudgetPolicy::default()
    };
    let mut arena = BoundedUndoArena::new(&project, policy, 4)
        .unwrap_or_else(|err| panic!("arena init failed: {err}"));

    for step in 0..80_u64 {
        let mut next = arena.current_snapshot().clone();
        assert!(next.update_track(TrackId::new((step % 8) + 1), |track| {
            track.gain_db = make_gain(-10.0 + ((step % 20) as f64) * 0.5);
        }));
        next.set_revision(ProjectRevision::new(step + 1));
        arena.commit_snapshot(
            TransactionId::new(step + 1),
            Actor::Human,
            make_non_empty(&format!("TightRedo-{step}")),
            next,
        );
    }

    for _ in 0..80 {
        let _ = arena
            .undo()
            .unwrap_or_else(|err| panic!("undo failed: {err}"));
        assert!(
            arena.redo_stack_bytes() <= tight_redo_cap,
            "redo stack exceeded tight cap: {} > {}",
            arena.redo_stack_bytes(),
            tight_redo_cap
        );
    }
    assert!(arena.redo_stack_peak_bytes() <= tight_redo_cap);
    assert!(arena.redo_trimmed_count() > 0);
}

#[test]
fn waveform_peak_lru_cache_hard_cap_and_pinned_hit_rate() {
    let hard_cap = 32 * MIB;
    let total_objects = 500_u64;
    let approx_obj_bytes = (256 * MIB / total_objects) as usize;
    let mut cache = WaveformPeakLruCache::new(hard_cap)
        .unwrap_or_else(|err| panic!("cache init failed: {err}"));

    let pinned_ids: Vec<AudioAssetId> = (1..=8).map(AudioAssetId::new).collect();
    let sample_peaks = make_waveform_peaks_with_approx_bytes(approx_obj_bytes);
    let actual_entry_bytes = estimate_waveform_peaks_bytes(&sample_peaks);
    assert!(actual_entry_bytes > 500 * 1024);

    for &asset_id in &pinned_ids {
        let report = cache
            .insert(asset_id, sample_peaks.clone(), true)
            .unwrap_or_else(|err| panic!("pinned insert failed: {err}"));
        assert!(report.current_bytes <= hard_cap);
    }

    for raw_id in 9..=total_objects {
        let asset_id = AudioAssetId::new(raw_id);
        let report = cache
            .insert(asset_id, sample_peaks.clone(), false)
            .unwrap_or_else(|err| panic!("insert failed for {raw_id}: {err}"));
        assert!(
            report.current_bytes <= hard_cap,
            "cache exceeded 32 MiB cap on asset {raw_id}: {} > {}",
            report.current_bytes,
            hard_cap
        );
        assert!(cache.current_bytes() <= hard_cap);
    }

    assert!(cache.eviction_count() > 0);

    for &asset_id in &pinned_ids {
        let outcome = cache
            .lookup(asset_id)
            .unwrap_or_else(|err| panic!("pinned lookup failed: {err}"));
        assert!(
            matches!(outcome, PeakLookupOutcome::Hit(_)),
            "pinned asset {} was unexpectedly evicted",
            asset_id.get()
        );
    }

    let remaining_capacity_entries =
        (hard_cap.saturating_sub(cache.pinned_bytes())) / actual_entry_bytes;
    assert!(remaining_capacity_entries > 0);
    let recent_start = total_objects - remaining_capacity_entries + 1;
    for raw_id in recent_start..=total_objects {
        let asset_id = AudioAssetId::new(raw_id);
        let outcome = cache
            .lookup(asset_id)
            .unwrap_or_else(|err| panic!("recent lookup failed: {err}"));
        assert!(
            matches!(outcome, PeakLookupOutcome::Hit(_)),
            "recent asset {raw_id} was unexpectedly evicted"
        );
    }

    let evicted_id = AudioAssetId::new(9);
    let miss_outcome = cache
        .lookup(evicted_id)
        .unwrap_or_else(|err| panic!("evicted lookup failed: {err}"));
    assert_eq!(
        miss_outcome,
        PeakLookupOutcome::NeedsRegeneration {
            asset_id: evicted_id,
            previously_evicted: true,
        }
    );
    assert!(cache.needs_regeneration(evicted_id));

    let reinsert = cache
        .insert(evicted_id, sample_peaks, false)
        .unwrap_or_else(|err| panic!("reinsert failed: {err}"));
    assert!(reinsert.current_bytes <= hard_cap);
    assert!(!cache.needs_regeneration(evicted_id));
}

#[test]
fn peak_lru_pin_protection_and_viewport_updates() {
    let cap = 2 * MIB;
    let mut cache =
        WaveformPeakLruCache::new(cap).unwrap_or_else(|err| panic!("cache init failed: {err}"));
    let peaks_1mib = make_waveform_peaks_with_approx_bytes(MIB as usize);

    let id1 = AudioAssetId::new(1);
    let id2 = AudioAssetId::new(2);
    let id3 = AudioAssetId::new(3);

    assert!(cache.insert(id1, peaks_1mib.clone(), true).is_ok());
    assert!(cache.insert(id2, peaks_1mib.clone(), true).is_ok());
    assert!(matches!(
        cache.insert(id3, peaks_1mib.clone(), false),
        Err(MemoryBudgetError::EvictionBlockedByPins { .. })
    ));
    assert!(cache.contains(id1));
    assert!(cache.contains(id2));
    assert!(cache.current_bytes() <= cap);

    let mut visible = BTreeSet::new();
    visible.insert(id2);
    cache.set_viewport_pins(&visible);
    assert!(!cache.is_pinned(id1));
    assert!(cache.is_pinned(id2));

    let report = cache
        .insert(id3, peaks_1mib, false)
        .unwrap_or_else(|err| panic!("insert after unpin failed: {err}"));
    assert_eq!(report.evicted_assets, vec![id1]);
    assert!(cache.contains(id2));
    assert!(cache.contains(id3));
}

#[test]
fn memory_budget_policy_validation_and_pressure_levels() {
    let invalid_zero = MemoryBudgetPolicy {
        undo_stack_max_bytes: 0,
        ..MemoryBudgetPolicy::default()
    };
    assert_eq!(
        invalid_zero.validate(),
        Err(MemoryBudgetError::ZeroBudgetCap {
            field: "undo_stack_max_bytes",
        })
    );

    let invalid_soft = MemoryBudgetPolicy {
        global_soft_cap_bytes: 2 * 1024 * MIB,
        global_hard_cap_bytes: 1024 * MIB,
        ..MemoryBudgetPolicy::default()
    };
    assert!(matches!(
        invalid_soft.validate(),
        Err(MemoryBudgetError::SoftCapExceedsHardCap { .. })
    ));

    let policy = MemoryBudgetPolicy {
        undo_stack_max_bytes: 100,
        redo_stack_max_bytes: 50,
        peak_cache_max_bytes: 100,
        pcm_cache_max_bytes: 200,
        global_soft_cap_bytes: 400,
        global_hard_cap_bytes: 500,
    };
    let mut center =
        MemoryBudgetCenter::new(policy).unwrap_or_else(|err| panic!("center init failed: {err}"));
    assert_eq!(center.pressure_level(), MemoryPressureLevel::Normal);

    center.record_usage(MemoryBudgetCategory::PcmCache, 180);
    assert_eq!(center.pressure_level(), MemoryPressureLevel::Elevated);

    center.record_usage(MemoryBudgetCategory::UndoStack, 100);
    center.record_usage(MemoryBudgetCategory::PeakCache, 120);
    assert_eq!(center.pressure_level(), MemoryPressureLevel::High);

    center.record_usage(MemoryBudgetCategory::Other, 120);
    assert_eq!(center.pressure_level(), MemoryPressureLevel::Critical);

    let snap = center.snapshot(MemoryTelemetryCounters {
        undo_depth: 12,
        redo_depth: 3,
        hot_snapshot_count: 4,
        compressed_delta_count: 8,
        peak_cache_entries: 10,
        peak_cache_pinned_entries: 2,
        peak_cache_evictions: 5,
        peak_cache_hits: 90,
        peak_cache_misses: 10,
    });
    assert_eq!(snap.pressure_level, MemoryPressureLevel::Critical);
    assert_eq!(snap.total_bytes, 520);
    assert!((snap.peak_cache_hit_rate() - 0.9).abs() < 1e-9);
}
