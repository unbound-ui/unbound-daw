use std::collections::BTreeMap;

use super::{
    BatchQueueStatus, BatchRenderProgressEvent, BatchRenderWorkerConfig, BatchStemRenderWorker,
    BatchStemRenderWorkerError, CancelToken, FadeCurve, MAX_BATCH_STEM_SLOTS,
    MAX_DEPENDENCIES_PER_TASK, MAX_PROGRESS_BPS, MAX_TASK_ATTEMPTS, OfflineLufsMeter,
    StemNormalizeConfig, StemOutputFormat, StemPriority, StemRenderJobSpec, StemRenderSource,
    StemTaskStatus, compute_normalize_gain_plan, db_to_linear,
};

struct DeterministicSineSource {
    amp: f32,
    freq_hz: f32,
    inject_anomalies: bool,
    fail_plan: BTreeMap<u64, u8>,
}

impl DeterministicSineSource {
    fn new(amp: f32, freq_hz: f32, inject_anomalies: bool) -> Self {
        Self {
            amp,
            freq_hz,
            inject_anomalies,
            fail_plan: BTreeMap::new(),
        }
    }
}

impl StemRenderSource for DeterministicSineSource {
    fn render_block(
        &mut self,
        task: &StemRenderJobSpec,
        start_frame: u64,
        frame_count: usize,
        attempt: u8,
        out_interleaved: &mut [f32],
    ) -> Result<(), String> {
        if let Some(&fail_until_attempt) = self.fail_plan.get(&task.id)
            && attempt <= fail_until_attempt
        {
            return Err("模拟渲染源瞬态故障".to_string());
        }
        let channels = task.channels;
        let sr = task.sample_rate_hz as f32;
        for i in 0..frame_count {
            let global_frame = start_frame + i as u64;
            let t = global_frame as f32 / sr;
            let base = (core::f32::consts::TAU * self.freq_hz * t).sin() * self.amp;
            for ch in 0..channels {
                let phase_shift = if ch % 2 == 1 { -0.95 } else { 1.0 };
                let mut sample = base * phase_shift;
                if self.inject_anomalies {
                    if global_frame == 3 && ch == 0 {
                        sample = f32::NAN;
                    } else if global_frame == 17 && ch == 1 {
                        sample = f32::INFINITY;
                    } else if global_frame == 41 && ch == 0 {
                        sample = f32::from_bits(3);
                    }
                }
                out_interleaved[i * channels + ch] = sample;
            }
        }
        Ok(())
    }
}

struct MidRenderCancelSource<'a> {
    inner: DeterministicSineSource,
    target_task: u64,
    trigger_frame: u64,
    cancel_token: &'a CancelToken,
    global: bool,
}

impl StemRenderSource for MidRenderCancelSource<'_> {
    fn render_block(
        &mut self,
        task: &StemRenderJobSpec,
        start_frame: u64,
        frame_count: usize,
        attempt: u8,
        out_interleaved: &mut [f32],
    ) -> Result<(), String> {
        if task.id == self.target_task && start_frame >= self.trigger_frame {
            if self.global {
                self.cancel_token.cancel_global();
            } else {
                self.cancel_token.cancel_task(self.target_task);
            }
        }
        self.inner
            .render_block(task, start_frame, frame_count, attempt, out_interleaved)
    }
}

fn sample_spec(
    id: u64,
    name: &str,
    priority: StemPriority,
    duration_frames: u64,
    dependencies: Vec<u64>,
) -> StemRenderJobSpec {
    StemRenderJobSpec {
        id,
        stem_name: name.to_string(),
        output_path: format!("renders/{name}.wav"),
        format: StemOutputFormat::Wav24,
        sample_rate_hz: 48_000,
        channels: 2,
        duration_frames,
        priority,
        max_attempts: 3,
        dependencies,
        normalize_config: StemNormalizeConfig {
            sample_rate_hz: 48_000.0,
            target_lufs: -14.0,
            true_peak_ceiling_dbtp: -1.0,
            max_gain_boost_db: 18.0,
            max_gain_cut_db: 24.0,
            limiter_attack_ms: 0.4,
            limiter_release_ms: 40.0,
            fade_in_samples: 32,
            fade_out_samples: 48,
            fade_curve: FadeCurve::SCurve,
            ..StemNormalizeConfig::default()
        },
    }
}

#[test]
fn queue_capacity_and_dependency_validation() -> Result<(), BatchStemRenderWorkerError> {
    let mut worker = BatchStemRenderWorker::new("容量校验", BatchRenderWorkerConfig::default())?;
    assert_eq!(worker.slot_capacity(), MAX_BATCH_STEM_SLOTS);
    assert_eq!(worker.free_slot_count(), MAX_BATCH_STEM_SLOTS);
    assert_eq!(worker.queue_status(), BatchQueueStatus::Empty);

    for index in 0..MAX_BATCH_STEM_SLOTS {
        let task_id = (index as u64) + 1;
        let slot = worker.enqueue(sample_spec(
            task_id,
            &format!("stem_{task_id}"),
            StemPriority::Normal,
            256,
            Vec::new(),
        ))?;
        assert_eq!(slot, index);
    }

    assert_eq!(
        worker.enqueue(sample_spec(
            999,
            "overflow",
            StemPriority::Low,
            256,
            Vec::new()
        )),
        Err(BatchStemRenderWorkerError::QueueFull {
            capacity: MAX_BATCH_STEM_SLOTS
        })
    );

    let mut dep_worker =
        BatchStemRenderWorker::new("依赖校验", BatchRenderWorkerConfig::default())?;
    assert_eq!(
        dep_worker.enqueue(sample_spec(1, "self", StemPriority::Normal, 256, vec![1])),
        Err(BatchStemRenderWorkerError::SelfDependency { task_id: 1 })
    );
    assert_eq!(
        dep_worker.enqueue(sample_spec(2, "dup", StemPriority::Normal, 256, vec![1, 1])),
        Err(BatchStemRenderWorkerError::DuplicateDependency {
            task_id: 2,
            dependency_id: 1
        })
    );
    let too_many_deps: Vec<u64> = (10..=(10 + MAX_DEPENDENCIES_PER_TASK as u64)).collect();
    assert_eq!(
        dep_worker.enqueue(sample_spec(
            3,
            "many",
            StemPriority::Normal,
            256,
            too_many_deps
        )),
        Err(BatchStemRenderWorkerError::TooManyDependencies {
            task_id: 3,
            found: MAX_DEPENDENCIES_PER_TASK + 1,
            limit: MAX_DEPENDENCIES_PER_TASK
        })
    );
    let _ = dep_worker.enqueue(sample_spec(10, "bus", StemPriority::High, 256, vec![99]))?;
    assert_eq!(
        dep_worker.validate_dependencies(),
        Err(BatchStemRenderWorkerError::MissingDependency {
            task_id: 10,
            dependency_id: 99
        })
    );

    let mut cycle = BatchStemRenderWorker::new("循环依赖", BatchRenderWorkerConfig::default())?;
    let _ = cycle.enqueue(sample_spec(1, "a", StemPriority::Normal, 256, vec![2]))?;
    let _ = cycle.enqueue(sample_spec(2, "b", StemPriority::Normal, 256, vec![3]))?;
    let _ = cycle.enqueue(sample_spec(3, "c", StemPriority::Normal, 256, vec![1]))?;
    assert_eq!(
        cycle.validate_dependencies(),
        Err(BatchStemRenderWorkerError::CyclicDependency {
            cycle_task_ids: vec![1, 2, 3]
        })
    );
    Ok(())
}

#[test]
fn chunk_invariance_bit_exact_across_block_sizes() -> Result<(), BatchStemRenderWorkerError> {
    let frames = 512_u64;
    let run_with_block =
        |block_frames: usize| -> Result<(String, Vec<f32>, f32, u64), BatchStemRenderWorkerError> {
            let mut worker = BatchStemRenderWorker::new(
                "块不变性测试",
                BatchRenderWorkerConfig {
                    block_frames,
                    ..BatchRenderWorkerConfig::default()
                },
            )?;
            let _ = worker.enqueue(sample_spec(
                1,
                "drums",
                StemPriority::High,
                frames,
                Vec::new(),
            ))?;
            let mut src = DeterministicSineSource::new(0.8, 440.0, true);
            let token = CancelToken::new();
            let (summary, audio) = worker.run_all_collect_audio(&mut src, &token)?;
            let report = summary
                .task_reports
                .first()
                .ok_or(BatchStemRenderWorkerError::TaskNotFound { task_id: 1 })?;
            let samples = audio
                .get(&1)
                .cloned()
                .ok_or(BatchStemRenderWorkerError::TaskNotFound { task_id: 1 })?;
            let digest = report.completed_digest.clone().unwrap_or_default();
            let peak = report
                .normalize_stats
                .map_or(0.0, |st| st.output_peak_linear);
            let sanitized = report.normalize_stats.map_or(0, |st| st.sanitized_samples);
            Ok((digest, samples, peak, sanitized))
        };

    let (base_digest, base_samples, base_peak, base_sanitized) = run_with_block(512)?;
    assert_eq!(base_digest.len(), 16);
    assert!(base_sanitized >= 3);
    assert!(base_peak <= db_to_linear(-1.0) + 1.0e-6);

    for block_size in [1_usize, 7, 16, 63, 128, 257] {
        let (digest, samples, peak, sanitized) = run_with_block(block_size)?;
        assert_eq!(base_digest, digest);
        assert_eq!(base_sanitized, sanitized);
        assert_eq!(base_peak.to_bits(), peak.to_bits());
        assert_eq!(base_samples.len(), samples.len());
        for i in 0..base_samples.len() {
            assert_eq!(base_samples[i].to_bits(), samples[i].to_bits());
        }
    }
    Ok(())
}

#[test]
fn true_peak_ceiling_and_silence_gate() -> Result<(), BatchStemRenderWorkerError> {
    let mut worker =
        BatchStemRenderWorker::new("真峰值与静音门控", BatchRenderWorkerConfig::default())?;
    let mut loud = sample_spec(1, "hot_mix", StemPriority::Critical, 1024, Vec::new());
    loud.normalize_config.target_lufs = 0.0;
    loud.normalize_config.true_peak_ceiling_dbtp = -1.0;
    loud.normalize_config.max_gain_cut_db = 0.0;
    loud.normalize_config.fade_in_samples = 0;
    loud.normalize_config.fade_out_samples = 0;
    let _ = worker.enqueue(loud)?;

    let mut silence = sample_spec(2, "silence", StemPriority::Low, 512, Vec::new());
    silence.normalize_config.silence_gate_lufs = -70.0;
    let _ = worker.enqueue(silence)?;

    let mut src = DeterministicSineSource::new(1.5, 12_000.0, false);
    let token = CancelToken::new();
    let (summary, audio) = worker.run_all_collect_audio(&mut src, &token)?;
    assert_eq!(summary.queue_status, BatchQueueStatus::Completed);
    let ceiling = db_to_linear(-1.0);
    if let Some(samples) = audio.get(&1) {
        for &s in samples {
            assert!(s.is_finite());
            assert!(s.abs() <= ceiling + 1.0e-6);
        }
    }
    let hot_report = summary
        .task_reports
        .iter()
        .find(|r| r.task_id == 1)
        .ok_or(BatchStemRenderWorkerError::TaskNotFound { task_id: 1 })?;
    let stats = hot_report
        .normalize_stats
        .ok_or(BatchStemRenderWorkerError::TaskNotFound { task_id: 1 })?;
    assert!(stats.limited_frames > 0);
    assert!(stats.peak_gain_reduction_db > 0.0);

    let cfg = StemNormalizeConfig::default();
    let silent_plan = compute_normalize_gain_plan(-80.0, &cfg);
    assert!(silent_plan.silence_bypassed);
    assert_eq!(silent_plan.applied_gain_linear, 1.0);

    let meter = OfflineLufsMeter::new(48_000.0, 2)?;
    assert_eq!(meter.measured_lufs(), -120.0);
    Ok(())
}

#[test]
fn retry_budget_and_cascade_cancel_on_exhaustion() -> Result<(), BatchStemRenderWorkerError> {
    let mut worker =
        BatchStemRenderWorker::new("重试与级联取消", BatchRenderWorkerConfig::default())?;
    let mut recoverable = sample_spec(1, "vocal", StemPriority::High, 256, Vec::new());
    recoverable.max_attempts = 3;
    let _ = worker.enqueue(recoverable)?;

    let mut doomed = sample_spec(2, "synth", StemPriority::Normal, 256, Vec::new());
    doomed.max_attempts = 2;
    let _ = worker.enqueue(doomed)?;

    let dependent = sample_spec(3, "master_bus", StemPriority::Low, 256, vec![1, 2]);
    let _ = worker.enqueue(dependent)?;

    let mut src = DeterministicSineSource::new(0.4, 440.0, false);
    src.fail_plan.insert(1, 2);
    src.fail_plan.insert(2, 5);

    let token = CancelToken::new();
    let mut events = Vec::new();
    let summary = worker.run_all(&mut src, &token, &mut |ev| events.push(ev))?;

    assert_eq!(summary.queue_status, BatchQueueStatus::CompletedWithErrors);
    assert_eq!(summary.progress.completed_count, 1);
    assert_eq!(summary.progress.failed_count, 1);
    assert_eq!(summary.progress.cancelled_count, 1);
    assert_eq!(summary.progress.running_count, 0);
    assert_eq!(summary.progress.pending_count, 0);
    assert!(summary.progress.is_finished);
    assert!(summary.progress.has_failures);

    let r1 = worker
        .get_task(1)
        .ok_or(BatchStemRenderWorkerError::TaskNotFound { task_id: 1 })?;
    assert_eq!(r1.status, StemTaskStatus::Completed);
    assert_eq!(r1.attempts, 3);
    assert_eq!(r1.progress_bps, MAX_PROGRESS_BPS);

    let r2 = worker
        .get_task(2)
        .ok_or(BatchStemRenderWorkerError::TaskNotFound { task_id: 2 })?;
    assert_eq!(r2.status, StemTaskStatus::Failed);
    assert_eq!(r2.attempts, 2);
    assert_eq!(r2.progress_bps, 0);
    assert_eq!(r2.rendered_bytes, 0);
    assert!(r2.completed_digest.is_none());

    let r3 = worker
        .get_task(3)
        .ok_or(BatchStemRenderWorkerError::TaskNotFound { task_id: 3 })?;
    assert_eq!(r3.status, StemTaskStatus::Cancelled);
    assert_eq!(r3.progress_bps, 0);
    assert_eq!(r3.rendered_bytes, 0);

    let (retried, exhausted) = worker.retry_all_failed();
    assert!(retried.is_empty());
    assert_eq!(exhausted, vec![2]);

    let mut invalid_spec = sample_spec(4, "bad", StemPriority::Low, 128, Vec::new());
    invalid_spec.max_attempts = MAX_TASK_ATTEMPTS + 1;
    assert_eq!(
        worker.enqueue(invalid_spec),
        Err(BatchStemRenderWorkerError::InvalidMaxAttempts {
            task_id: 4,
            max_attempts: MAX_TASK_ATTEMPTS + 1,
            limit: MAX_TASK_ATTEMPTS
        })
    );
    Ok(())
}

#[test]
fn single_cascade_and_global_cancel_rollback() -> Result<(), BatchStemRenderWorkerError> {
    let mut worker = BatchStemRenderWorker::new(
        "取消回滚",
        BatchRenderWorkerConfig {
            block_frames: 64,
            ..BatchRenderWorkerConfig::default()
        },
    )?;
    let _ = worker.enqueue(sample_spec(1, "drums", StemPriority::High, 512, Vec::new()))?;
    let _ = worker.enqueue(sample_spec(
        2,
        "drum_bus",
        StemPriority::Normal,
        512,
        vec![1],
    ))?;
    let _ = worker.enqueue(sample_spec(3, "fx", StemPriority::Low, 512, Vec::new()))?;

    let token = CancelToken::new();
    let mut src = MidRenderCancelSource {
        inner: DeterministicSineSource::new(0.5, 440.0, false),
        target_task: 1,
        trigger_frame: 128,
        cancel_token: &token,
        global: false,
    };
    let mut events = Vec::new();
    let summary = worker.run_all(&mut src, &token, &mut |ev| events.push(ev))?;

    assert_eq!(summary.progress.cancelled_count, 2);
    assert_eq!(summary.progress.completed_count, 1);
    assert_eq!(summary.progress.running_count, 0);
    assert_eq!(summary.progress.pending_count, 0);
    assert_eq!(
        worker.get_task(1).map(|t| (t.status, t.rendered_bytes)),
        Some((StemTaskStatus::Cancelled, 0))
    );
    assert_eq!(
        worker.get_task(2).map(|t| t.status),
        Some(StemTaskStatus::Cancelled)
    );
    assert_eq!(
        worker.get_task(3).map(|t| t.status),
        Some(StemTaskStatus::Completed)
    );

    let mut global_worker = BatchStemRenderWorker::new(
        "全局取消",
        BatchRenderWorkerConfig {
            block_frames: 64,
            ..BatchRenderWorkerConfig::default()
        },
    )?;
    let _ = global_worker.enqueue(sample_spec(1, "a", StemPriority::High, 512, Vec::new()))?;
    let _ = global_worker.enqueue(sample_spec(2, "b", StemPriority::Normal, 512, Vec::new()))?;
    let global_token = CancelToken::new();
    let mut global_src = MidRenderCancelSource {
        inner: DeterministicSineSource::new(0.5, 440.0, false),
        target_task: 1,
        trigger_frame: 128,
        cancel_token: &global_token,
        global: true,
    };
    let global_summary = global_worker.run_all(&mut global_src, &global_token, &mut |_ev| {})?;
    assert_eq!(global_summary.queue_status, BatchQueueStatus::Cancelled);
    assert_eq!(global_summary.progress.cancelled_count, 2);
    assert_eq!(global_summary.progress.total_rendered_bytes, 0);
    Ok(())
}

#[test]
fn progress_bps_monotonic_and_weighted_summary() -> Result<(), BatchStemRenderWorkerError> {
    let mut worker = BatchStemRenderWorker::new(
        "进度万分比",
        BatchRenderWorkerConfig {
            block_frames: 128,
            ..BatchRenderWorkerConfig::default()
        },
    )?;
    let _ = worker.enqueue(sample_spec(
        10,
        "drums",
        StemPriority::High,
        256,
        Vec::new(),
    ))?;
    let _ = worker.enqueue(sample_spec(
        20,
        "bass",
        StemPriority::Normal,
        256,
        Vec::new(),
    ))?;
    let _ = worker.enqueue(sample_spec(
        30,
        "master",
        StemPriority::Critical,
        512,
        vec![10, 20],
    ))?;

    let mut src = DeterministicSineSource::new(0.3, 440.0, false);
    let token = CancelToken::new();
    let mut events: Vec<BatchRenderProgressEvent> = Vec::new();
    let summary = worker.run_all(&mut src, &token, &mut |ev| events.push(ev))?;

    assert_eq!(summary.execution_order, vec![10, 20, 30]);
    assert_eq!(summary.queue_status, BatchQueueStatus::Completed);
    assert_eq!(summary.progress.overall_progress_bps, MAX_PROGRESS_BPS);
    assert_eq!(summary.progress.weighted_progress_bps, MAX_PROGRESS_BPS);
    assert_eq!(summary.progress.total_duration_frames, 1024);
    assert_eq!(summary.progress.completed_duration_frames, 1024);
    assert!(summary.progress.total_rendered_bytes > 0);
    assert_eq!(summary.checksum_hex.len(), 16);

    let mut prev_bps_by_task: BTreeMap<u64, u32> = BTreeMap::new();
    for ev in &events {
        assert!(ev.task_progress_bps <= MAX_PROGRESS_BPS);
        assert!(ev.overall_progress_bps <= MAX_PROGRESS_BPS);
        assert!(ev.weighted_progress_bps <= MAX_PROGRESS_BPS);
        let prev = prev_bps_by_task.get(&ev.task_id).copied().unwrap_or(0);
        assert!(ev.task_progress_bps >= prev);
        prev_bps_by_task.insert(ev.task_id, ev.task_progress_bps);
    }
    assert_eq!(prev_bps_by_task.get(&10), Some(&MAX_PROGRESS_BPS));
    assert_eq!(prev_bps_by_task.get(&20), Some(&MAX_PROGRESS_BPS));
    assert_eq!(prev_bps_by_task.get(&30), Some(&MAX_PROGRESS_BPS));
    Ok(())
}

#[test]
fn error_messages_and_remove_guards() -> Result<(), BatchStemRenderWorkerError> {
    let mut worker = BatchStemRenderWorker::new("错误文案", BatchRenderWorkerConfig::default())?;
    let _ = worker.enqueue(sample_spec(1, "lead", StemPriority::High, 128, Vec::new()))?;
    let _ = worker.enqueue(sample_spec(2, "bus", StemPriority::Normal, 128, vec![1]))?;

    let err = worker
        .remove_task(1)
        .err()
        .ok_or(BatchStemRenderWorkerError::TaskNotFound { task_id: 1 })?;
    let msg = err.to_string();
    assert!(msg.contains("仍被下游任务"));

    let bad_cfg = BatchRenderWorkerConfig {
        block_frames: 0,
        ..BatchRenderWorkerConfig::default()
    };
    let cfg_err = BatchStemRenderWorker::new("非法配置", bad_cfg)
        .err()
        .ok_or(BatchStemRenderWorkerError::InvalidBlockFrames {
            block_frames: 0,
            limit: 65_536,
        })?;
    assert!(cfg_err.to_string().contains("分块帧数非法"));

    let removed = worker.remove_task(2)?;
    assert_eq!(removed.spec.id, 2);
    assert_eq!(worker.task_count(), 1);
    Ok(())
}
