use super::*;

fn make_job(
    job_id: &str,
    stem_name: &str,
    source: StemSourceKind,
    deps: &[&str],
    priority: u16,
) -> StemBounceJobSpec {
    let mut depends_on = BTreeSet::new();
    for dep in deps {
        depends_on.insert((*dep).to_owned());
    }
    StemBounceJobSpec {
        job_id: job_id.to_owned(),
        stem_name: stem_name.to_owned(),
        source,
        sample_rate_hz: 48_000,
        bit_depth: BitDepth::Int24,
        channel_layout: ChannelLayout::Stereo,
        loudness: LoudnessNormalization::IntegratedLufsMilli {
            target_milli_lufs: -14_000,
            true_peak_milli_dbtp: -1_000,
        },
        range: RenderRange {
            start_frame: 0,
            end_frame: 480_000,
            tail_frames: 48_000,
        },
        depends_on,
        priority,
        max_retries: 2,
        output_dir: String::from("/exports/stems"),
        file_extension: String::from("wav"),
    }
}

fn default_queue(policy: RollbackPolicy) -> Result<OfflineBounceQueue, StemBounceError> {
    OfflineBounceQueue::new(
        SlotQuotaConfig {
            max_total_slots: 3,
            max_master_slots: 1,
            max_bus_slots: 2,
            max_track_slots: 2,
        },
        RetryBackoffConfig {
            base_backoff_ticks: 5,
            max_backoff_ticks: 20,
        },
        policy,
    )
}

#[test]
fn validates_job_spec_and_audio_metrics() {
    let mut spec = make_job(
        "trk_1",
        "Lead Vocal",
        StemSourceKind::AudioTrack(1),
        &[],
        10,
    );
    assert!(spec.validate().is_ok());
    assert_eq!(spec.range.active_frames(), 480_000);
    assert_eq!(spec.range.total_frames(), Ok(528_000));
    assert_eq!(spec.range.duration_millis(48_000), Ok(11_000));
    assert_eq!(spec.estimated_raw_bytes(), Ok(528_000 * 2 * 3));
    assert_eq!(BitDepth::Int16.bytes_per_sample(), 2);
    assert_eq!(BitDepth::Float32.bytes_per_sample(), 4);
    assert_eq!(BitDepth::Float64.bytes_per_sample(), 8);
    assert_eq!(BitDepth::Int16.label(), "16bit");
    assert_eq!(BitDepth::Float32.label(), "32f");
    assert_eq!(BitDepth::Float64.label(), "64f");
    assert_eq!(ChannelLayout::Mono.channel_count(), 1);
    assert_eq!(ChannelLayout::Surround51.channel_count(), 6);
    assert_eq!(ChannelLayout::Mono.label(), "mono");
    assert_eq!(ChannelLayout::Surround51.label(), "5p1");

    spec.sample_rate_hz = 22_050;
    let err_sr = spec.validate();
    assert!(matches!(
        err_sr,
        Err(StemBounceError::UnsupportedSampleRate {
            sample_rate_hz: 22_050
        })
    ));
    if let Err(err) = err_sr {
        assert!(err.to_string().contains("不支持的导出采样率"));
    }

    spec.sample_rate_hz = 48_000;
    spec.file_extension = String::from("mp3");
    assert!(matches!(
        spec.validate(),
        Err(StemBounceError::UnsupportedExtension { .. })
    ));

    spec.file_extension = String::from("flac");
    spec.loudness = LoudnessNormalization::PeakCeilingMilliDb(500);
    assert!(matches!(
        spec.validate(),
        Err(StemBounceError::InvalidLoudnessTarget { .. })
    ));

    spec.loudness = LoudnessNormalization::Off;
    spec.range.end_frame = 0;
    assert!(matches!(
        spec.validate(),
        Err(StemBounceError::InvalidRenderRange { .. })
    ));
}

#[test]
fn detects_cycles_missing_deps_and_self_dependency() {
    let mut queue = match default_queue(RollbackPolicy::KeepCompletedArtifacts) {
        Ok(q) => q,
        Err(e) => {
            assert!(false, "初始化队列失败：{e}");
            return;
        }
    };

    let self_dep = make_job("bad", "Self", StemSourceKind::AudioTrack(9), &["bad"], 1);
    assert!(matches!(
        queue.enqueue(self_dep),
        Err(StemBounceError::SelfDependency { .. })
    ));

    assert!(
        queue
            .enqueue(make_job(
                "a",
                "Stem A",
                StemSourceKind::AudioTrack(1),
                &["b"],
                5
            ))
            .is_ok()
    );
    assert!(
        queue
            .enqueue(make_job(
                "b",
                "Stem B",
                StemSourceKind::AuxBus(2),
                &["a"],
                5
            ))
            .is_ok()
    );

    let cycle_res = queue.validate_dag();
    assert!(matches!(
        cycle_res,
        Err(StemBounceError::DependencyCycle { .. })
    ));
    if let Err(err) = cycle_res {
        assert!(err.to_string().contains("循环依赖"));
    }

    let mut queue2 = match default_queue(RollbackPolicy::KeepCompletedArtifacts) {
        Ok(q) => q,
        Err(e) => {
            assert!(false, "初始化队列失败：{e}");
            return;
        }
    };
    assert!(
        queue2
            .enqueue(make_job(
                "bus_1",
                "Drum Bus",
                StemSourceKind::GroupBus(10),
                &["missing_kick"],
                5
            ))
            .is_ok()
    );
    assert!(matches!(
        queue2.validate_dag(),
        Err(StemBounceError::MissingDependency { .. })
    ));
}

#[test]
fn enforces_dag_order_and_category_slot_quotas() {
    let mut queue = match default_queue(RollbackPolicy::KeepCompletedArtifacts) {
        Ok(q) => q,
        Err(e) => {
            assert!(false, "初始化队列失败：{e}");
            return;
        }
    };

    assert!(
        queue
            .enqueue(make_job(
                "t1",
                "Kick",
                StemSourceKind::AudioTrack(1),
                &[],
                20
            ))
            .is_ok()
    );
    assert!(
        queue
            .enqueue(make_job(
                "t2",
                "Snare",
                StemSourceKind::InstrumentTrack(2),
                &[],
                15
            ))
            .is_ok()
    );
    assert!(
        queue
            .enqueue(make_job(
                "t3",
                "HiHat",
                StemSourceKind::AudioTrack(3),
                &[],
                10
            ))
            .is_ok()
    );
    assert!(
        queue
            .enqueue(make_job(
                "bus_drums",
                "Drums Bus",
                StemSourceKind::GroupBus(100),
                &["t1", "t2"],
                30
            ))
            .is_ok()
    );
    assert!(
        queue
            .enqueue(make_job(
                "master",
                "Master Out",
                StemSourceKind::MasterBus,
                &["bus_drums", "t3"],
                50
            ))
            .is_ok()
    );

    let topo = queue.validate_dag();
    assert!(topo.is_ok());

    let batch1 = queue.schedule_ready_jobs(10);
    assert_eq!(batch1, Ok(vec![String::from("t1"), String::from("t2")]));
    let snap = queue.slot_snapshot();
    assert_eq!(snap.active_total, 2);
    assert_eq!(snap.active_track, 2);
    assert_eq!(snap.active_bus, 0);
    assert_eq!(snap.active_master, 0);
    assert_eq!(snap.remaining_total, 1);

    assert_eq!(queue.report_progress("t1", 264_000, 15), Ok(500));
    assert!(queue.complete_job("t1", 20).is_ok());
    assert!(queue.complete_job("t2", 20).is_ok());

    let batch2 = queue.schedule_ready_jobs(21);
    assert_eq!(
        batch2,
        Ok(vec![String::from("bus_drums"), String::from("t3")])
    );
    assert!(queue.complete_job("bus_drums", 30).is_ok());
    assert!(queue.complete_job("t3", 30).is_ok());

    let batch3 = queue.schedule_ready_jobs(31);
    assert_eq!(batch3, Ok(vec![String::from("master")]));
    assert!(queue.complete_job("master", 40).is_ok());

    let progress = queue.progress_snapshot(40);
    assert_eq!(progress.completed_jobs, 5);
    assert_eq!(progress.permille, 1_000);
    assert_eq!(progress.estimated_remaining_ticks, Some(0));
    assert_eq!(queue.committed_paths().len(), 5);
    assert!(queue.active_staging_paths().is_empty());
}

#[test]
fn handles_retry_backoff_and_deterministic_progress() {
    let mut queue = match default_queue(RollbackPolicy::KeepCompletedArtifacts) {
        Ok(q) => q,
        Err(e) => {
            assert!(false, "初始化队列失败：{e}");
            return;
        }
    };

    assert!(
        queue
            .enqueue(make_job(
                "synth",
                "Lead Synth",
                StemSourceKind::InstrumentTrack(7),
                &[],
                10
            ))
            .is_ok()
    );
    assert_eq!(
        queue.schedule_ready_jobs(100),
        Ok(vec![String::from("synth")])
    );

    let retry1 = queue.report_failure(
        "synth",
        FailureKind::TransientIo,
        String::from("磁盘写入临时超时"),
        102,
    );
    assert_eq!(
        retry1,
        Ok(FailureOutcome::ScheduledRetry {
            attempt: 1,
            next_retry_tick: 107,
        })
    );
    assert!(queue.active_staging_paths().is_empty());
    assert_eq!(queue.schedule_ready_jobs(106), Ok(Vec::new()));
    assert_eq!(
        queue.schedule_ready_jobs(107),
        Ok(vec![String::from("synth")])
    );

    let retry2 = queue.report_failure(
        "synth",
        FailureKind::PluginTimeout,
        String::from("效果器渲染超时"),
        110,
    );
    assert_eq!(
        retry2,
        Ok(FailureOutcome::ScheduledRetry {
            attempt: 2,
            next_retry_tick: 120,
        })
    );
    assert_eq!(
        queue.schedule_ready_jobs(120),
        Ok(vec![String::from("synth")])
    );

    assert_eq!(queue.report_progress("synth", 132_000, 125), Ok(250));
    let regressed = queue.report_progress("synth", 100_000, 126);
    assert!(matches!(
        regressed,
        Err(StemBounceError::InvalidProgressUpdate { .. })
    ));

    let snap = queue.progress_snapshot(125);
    assert_eq!(snap.permille, 250);
    assert_eq!(snap.running_jobs, 1);
    assert_eq!(snap.estimated_remaining_ticks, Some(75));

    assert!(queue.complete_job("synth", 130).is_ok());
    if let Some(rec) = queue.job("synth") {
        assert_eq!(rec.state, JobState::Completed);
        assert_eq!(rec.attempt, 3);
    } else {
        assert!(false, "未找到已完成任务记录");
    }
}

#[test]
fn atomic_batch_rollback_reverts_completed_and_running_jobs() {
    let mut queue = match default_queue(RollbackPolicy::AtomicBatchRollback) {
        Ok(q) => q,
        Err(e) => {
            assert!(false, "初始化队列失败：{e}");
            return;
        }
    };

    assert!(
        queue
            .enqueue(make_job(
                "t1",
                "Bass",
                StemSourceKind::AudioTrack(1),
                &[],
                10
            ))
            .is_ok()
    );
    assert!(
        queue
            .enqueue(make_job(
                "t2",
                "Guitar",
                StemSourceKind::AudioTrack(2),
                &[],
                10
            ))
            .is_ok()
    );
    assert!(
        queue
            .enqueue(make_job(
                "master",
                "Master",
                StemSourceKind::MasterBus,
                &["t1", "t2"],
                20
            ))
            .is_ok()
    );

    assert_eq!(
        queue.schedule_ready_jobs(1),
        Ok(vec![String::from("t1"), String::from("t2")])
    );
    assert!(queue.complete_job("t1", 5).is_ok());
    assert_eq!(queue.committed_paths().len(), 1);

    let fail_res = queue.report_failure(
        "t2",
        FailureKind::DiskFull,
        String::from("目标导出磁盘空间不足"),
        6,
    );
    match fail_res {
        Ok(FailureOutcome::FailedPermanent {
            cascaded_cancelled,
            rollback_actions,
        }) => {
            assert_eq!(cascaded_cancelled, vec![String::from("master")]);
            assert!(rollback_actions.iter().any(|a| matches!(
                a,
                RollbackAction::RemoveCommittedFile { job_id, .. } if job_id == "t1"
            )));
            assert!(rollback_actions.iter().any(|a| matches!(
                a,
                RollbackAction::RemoveStagingFile { job_id, .. } if job_id == "t2"
            )));
        }
        other => {
            assert!(false, "预期永久失败回滚结果，实际：{other:?}");
        }
    }

    assert!(queue.committed_paths().is_empty());
    assert!(queue.active_staging_paths().is_empty());
    assert_eq!(queue.job("t1").map(|r| r.state), Some(JobState::RolledBack));
    assert_eq!(queue.job("t2").map(|r| r.state), Some(JobState::Failed));
    assert_eq!(
        queue.job("master").map(|r| r.state),
        Some(JobState::Cancelled)
    );
    assert_eq!(queue.rollback_journal().len(), 1);
}

#[test]
fn cancels_job_with_cascade_and_prevents_hash_path_collision() {
    let mut queue = match default_queue(RollbackPolicy::KeepCompletedArtifacts) {
        Ok(q) => q,
        Err(e) => {
            assert!(false, "初始化队列失败：{e}");
            return;
        }
    };

    let mut job_a = make_job(
        "stem_a",
        "Vocal / Main * 01",
        StemSourceKind::AudioTrack(1),
        &[],
        10,
    );
    job_a.loudness = LoudnessNormalization::PeakCeilingMilliDb(-1_000);
    let plan_a = queue.enqueue(job_a.clone());
    assert!(plan_a.is_ok());
    if let Ok(plan) = &plan_a {
        assert!(
            plan.final_path
                .starts_with("/exports/stems/vocal_main_01_48000hz_24bit_stereo_")
        );
        assert!(plan.staging_path.ends_with(".wav.part"));
        assert_eq!(plan.collision_suffix, None);
    }

    let hash_a1 = compute_deterministic_spec_hash(&job_a);
    let hash_a2 = compute_deterministic_spec_hash(&job_a);
    assert_eq!(hash_a1, hash_a2);

    assert_eq!(sanitize_stem_slug("!!!"), "stem");

    assert!(
        queue
            .enqueue(make_job(
                "bus_vox",
                "Vocal Bus",
                StemSourceKind::AuxBus(5),
                &["stem_a"],
                5
            ))
            .is_ok()
    );
    assert_eq!(
        queue.schedule_ready_jobs(10),
        Ok(vec![String::from("stem_a")])
    );

    let cancel_report = queue.cancel_job("stem_a", true, 12);
    match cancel_report {
        Ok(report) => {
            assert_eq!(
                report.cancelled_jobs,
                vec![String::from("bus_vox"), String::from("stem_a")]
            );
            assert_eq!(report.rollback_actions.len(), 2);
        }
        Err(e) => {
            assert!(false, "取消任务失败：{e}");
        }
    }

    assert!(matches!(
        queue.cancel_job("stem_a", false, 13),
        Err(StemBounceError::InvalidStateTransition { .. })
    ));

    let bad_quota = OfflineBounceQueue::new(
        SlotQuotaConfig {
            max_total_slots: 1,
            max_master_slots: 2,
            max_bus_slots: 1,
            max_track_slots: 1,
        },
        RetryBackoffConfig {
            base_backoff_ticks: 2,
            max_backoff_ticks: 8,
        },
        RollbackPolicy::KeepCompletedArtifacts,
    );
    assert!(matches!(
        bad_quota,
        Err(StemBounceError::InvalidQuotaConfig { .. })
    ));

    let bad_retry = OfflineBounceQueue::new(
        SlotQuotaConfig {
            max_total_slots: 2,
            max_master_slots: 1,
            max_bus_slots: 1,
            max_track_slots: 1,
        },
        RetryBackoffConfig {
            base_backoff_ticks: 10,
            max_backoff_ticks: 5,
        },
        RollbackPolicy::KeepCompletedArtifacts,
    );
    assert!(matches!(
        bad_retry,
        Err(StemBounceError::InvalidRetryConfig { .. })
    ));
}
