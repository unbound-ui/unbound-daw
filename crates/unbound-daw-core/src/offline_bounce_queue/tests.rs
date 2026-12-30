use crate::disk_stream_cache::WatermarkLevel;
use crate::id::TrackId;

use super::{
    BounceDeterminismProof, BounceJobPriority, BounceJobSpec, BounceJobStatus, BounceQueueError,
    FastLoadTrackDescriptor, MAX_RT_OFFLINE_ABS_DIFF, OfflineBounceQueue, OfflineBounceQueuePort,
    ProjectFastLoadScheduler, ProjectLoadStage, compute_rt_offline_max_abs_diff,
};

fn valid_sha256() -> String {
    "0123456789abcdef".repeat(4)
}

fn make_spec(track: u64, priority: BounceJobPriority, bypass: bool) -> BounceJobSpec {
    BounceJobSpec {
        job_id: 0,
        track_id: TrackId::new(track),
        priority,
        label_zh: format!("轨道 {track} 冻结并轨"),
        estimated_frames: 96_000,
        estimated_memory_bytes: 512 * 1024,
        control_room_offline_bypass: bypass,
        register_peak_pyramid: true,
        register_stream_cache: true,
    }
}

#[test]
fn queue_enforces_priority_and_hard_watermark_throttling_for_128_tracks() {
    let mut queue = OfflineBounceQueue::new(2);
    for idx in 1..=128u64 {
        let prio = if idx % 16 == 0 {
            BounceJobPriority::FreezeUrgent
        } else if idx % 4 == 0 {
            BounceJobPriority::StemBounce
        } else {
            BounceJobPriority::MixdownBatch
        };
        let _ = queue.enqueue(make_spec(idx, prio, true)).expect("enqueue");
    }

    let first = queue
        .next_runnable(WatermarkLevel::HardLimitReached)
        .expect("urgent job must run under hard watermark");
    assert_eq!(first.priority, BounceJobPriority::FreezeUrgent);
    assert!(
        queue
            .next_runnable(WatermarkLevel::HardLimitReached)
            .is_none()
    );
    queue
        .complete_job(
            first.job_id,
            BounceDeterminismProof {
                job_id: first.job_id,
                control_room_bypass_verified: true,
                output_sha256_hex: valid_sha256(),
                rt_offline_max_abs_diff: 2.5e-7,
                peak_pyramid_registered: true,
            },
        )
        .expect("complete first");

    let mut completed_urgent = 1usize;
    let mut completed_stem = 0usize;
    while let Some(job) = queue.next_runnable(WatermarkLevel::HardLimitReached) {
        assert_ne!(job.priority, BounceJobPriority::MixdownBatch);
        if job.priority == BounceJobPriority::FreezeUrgent {
            completed_urgent += 1;
        } else if job.priority == BounceJobPriority::StemBounce {
            completed_stem += 1;
        }
        queue
            .complete_job(
                job.job_id,
                BounceDeterminismProof {
                    job_id: job.job_id,
                    control_room_bypass_verified: true,
                    output_sha256_hex: valid_sha256(),
                    rt_offline_max_abs_diff: 1e-7,
                    peak_pyramid_registered: true,
                },
            )
            .expect("complete");
    }
    assert_eq!(completed_urgent, 8);
    assert_eq!(completed_stem, 24);
    assert!(queue.metrics().throttled_low_priority_count >= 1);

    let mut completed_mixdown = 0usize;
    while let Some(job) = queue.next_runnable(WatermarkLevel::Normal) {
        assert_eq!(job.priority, BounceJobPriority::MixdownBatch);
        completed_mixdown += 1;
        queue
            .complete_job(
                job.job_id,
                BounceDeterminismProof {
                    job_id: job.job_id,
                    control_room_bypass_verified: true,
                    output_sha256_hex: valid_sha256(),
                    rt_offline_max_abs_diff: 0.0,
                    peak_pyramid_registered: true,
                },
            )
            .expect("complete mixdown");
    }
    assert_eq!(completed_mixdown, 96);
    let metrics = queue.metrics();
    assert_eq!(metrics.completed_count, 128);
    assert_eq!(metrics.stream_cache_registered_count, 128);
    assert_eq!(metrics.peak_pyramid_registered_count, 128);
}

#[test]
fn rejects_unverified_control_room_bypass_and_parity_violations() {
    let mut queue = OfflineBounceQueue::new(2);
    let err = queue
        .enqueue(make_spec(1, BounceJobPriority::FreezeUrgent, false))
        .expect_err("must reject unverified bypass on enqueue");
    assert_eq!(err, BounceQueueError::ControlRoomBypassNotVerified);

    let job_id = queue
        .enqueue(make_spec(1, BounceJobPriority::FreezeUrgent, true))
        .expect("enqueue");
    let _ = queue.next_runnable(WatermarkLevel::Normal).expect("run");

    let err_bypass = queue
        .complete_job(
            job_id,
            BounceDeterminismProof {
                job_id,
                control_room_bypass_verified: false,
                output_sha256_hex: valid_sha256(),
                rt_offline_max_abs_diff: 0.0,
                peak_pyramid_registered: true,
            },
        )
        .expect_err("must reject unverified proof bypass");
    assert_eq!(err_bypass, BounceQueueError::ControlRoomBypassNotVerified);

    let err_diff = queue
        .complete_job(
            job_id,
            BounceDeterminismProof {
                job_id,
                control_room_bypass_verified: true,
                output_sha256_hex: valid_sha256(),
                rt_offline_max_abs_diff: MAX_RT_OFFLINE_ABS_DIFF * 2.0,
                peak_pyramid_registered: true,
            },
        )
        .expect_err("must reject parity diff > 1e-6");
    assert!(matches!(
        err_diff,
        BounceQueueError::DeterminismParityExceeded { .. }
    ));

    let rt = [0.25_f32, -0.5, 0.75, 0.125];
    let off = [0.25_f32, -0.500_000_5, 0.75, 0.125];
    let diff = compute_rt_offline_max_abs_diff(&rt, &off).expect("diff");
    assert!(diff <= MAX_RT_OFFLINE_ABS_DIFF);
}

#[test]
fn cancel_fail_and_retry_state_transitions() {
    let mut queue = OfflineBounceQueue::new(1);
    let job_id = queue
        .enqueue(make_spec(7, BounceJobPriority::StemBounce, true))
        .expect("enqueue");
    let _ = queue.next_runnable(WatermarkLevel::Normal).expect("run");
    queue
        .fail_job(job_id, "磁盘写入暂时受阻".to_string())
        .expect("fail");
    assert_eq!(
        queue.get(job_id).expect("rec").status,
        BounceJobStatus::Failed
    );

    queue.retry_job(job_id).expect("retry");
    assert_eq!(
        queue.get(job_id).expect("rec").status,
        BounceJobStatus::Queued
    );
    assert_eq!(queue.get(job_id).expect("rec").retry_count, 1);
    assert!(queue.cancel(job_id));
    assert_eq!(
        queue.get(job_id).expect("rec").status,
        BounceJobStatus::Cancelled
    );
}

#[test]
fn fast_load_scheduler_prioritizes_visible_tracks_across_l0_l1_l2_for_128_tracks() {
    let mut descriptors = Vec::with_capacity(128);
    for idx in 0..128u16 {
        descriptors.push(FastLoadTrackDescriptor {
            track_id: TrackId::new(u64::from(idx) + 1),
            track_index: idx,
            visible_in_viewport: (16..32).contains(&idx),
            is_frozen: idx % 3 == 0,
            has_peak_pyramid: true,
            estimated_stream_bytes: 256 * 1024,
        });
    }

    let mut scheduler = ProjectFastLoadScheduler::new(descriptors);
    assert_eq!(
        scheduler.current_stage(),
        ProjectLoadStage::L0SkeletonMetadata
    );

    let first_l0 = scheduler.next_batch(16, 15);
    assert_eq!(first_l0.len(), 16);
    assert!(first_l0.iter().all(|item| item.visible_in_viewport));

    while scheduler.current_stage() == ProjectLoadStage::L0SkeletonMetadata {
        let _ = scheduler.next_batch(32, 20);
    }
    assert_eq!(
        scheduler.current_stage(),
        ProjectLoadStage::L1ViewportPeakPyramids
    );
    assert!(scheduler.metrics().l0_within_budget);

    let first_l1 = scheduler.next_batch(16, 30);
    assert!(first_l1.iter().all(|item| item.visible_in_viewport));
    while scheduler.current_stage() == ProjectLoadStage::L1ViewportPeakPyramids {
        let _ = scheduler.next_batch(32, 40);
    }
    assert_eq!(
        scheduler.current_stage(),
        ProjectLoadStage::L2BackgroundStreamPrefetch
    );
    assert!(scheduler.metrics().l1_within_budget);

    while scheduler.current_stage() == ProjectLoadStage::L2BackgroundStreamPrefetch {
        let _ = scheduler.next_batch(64, 50);
    }
    assert_eq!(
        scheduler.current_stage(),
        ProjectLoadStage::ReadyInteractive
    );
    let m = scheduler.metrics();
    assert_eq!(m.l0_completed, 128);
    assert_eq!(m.l1_completed, 128);
    assert_eq!(m.l2_completed, 128);
}
