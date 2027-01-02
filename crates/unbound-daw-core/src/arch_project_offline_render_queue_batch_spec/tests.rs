use super::{
    ConflictResolution, OverwritePolicy, RenderFailureKind, RenderJobSpec, RenderJobState,
    RenderOutputFormat, RenderQueueError, RenderQueueScheduler, RetryDecision, RetryPolicy,
    build_batch_render_plan, normalize_output_path,
};

#[test]
fn topology_orders_waves_and_priorities_deterministically() -> Result<(), String> {
    let jobs = vec![
        RenderJobSpec::new(
            "master",
            "母带",
            "renders/master.wav",
            RenderOutputFormat::Wav,
        )
        .with_dependency("drums")
        .with_dependency("vocals")
        .with_estimated_duration_ms(2000),
        RenderJobSpec::new(
            "drums",
            "鼓组",
            "renders/drums.wav",
            RenderOutputFormat::Wav,
        )
        .with_priority(10)
        .with_estimated_duration_ms(1200),
        RenderJobSpec::new(
            "vocals",
            "人声",
            "renders/vocals.wav",
            RenderOutputFormat::Wav,
        )
        .with_priority(20)
        .with_estimated_duration_ms(1500),
        RenderJobSpec::new("bass", "贝斯", "renders/bass.wav", RenderOutputFormat::Flac)
            .with_priority(20)
            .with_estimated_duration_ms(800),
    ];

    let plan = build_batch_render_plan(jobs, OverwritePolicy::Fail).map_err(|e| e.to_string())?;
    let expected_order = vec![
        "bass".to_string(),
        "vocals".to_string(),
        "drums".to_string(),
        "master".to_string(),
    ];
    if plan.ordered_job_ids != expected_order {
        return Err(format!("拓扑顺序不符合预期：{:?}", plan.ordered_job_ids));
    }
    if plan.parallel_waves.len() != 2 {
        return Err(format!("并行波次数量错误：{}", plan.parallel_waves.len()));
    }
    if plan.total_estimated_duration_ms != 5500 {
        return Err(format!(
            "预估总时长错误：{}",
            plan.total_estimated_duration_ms
        ));
    }
    if plan.dependency_depth.get("master").copied() != Some(1) {
        return Err("master 依赖深度应为 1".to_string());
    }
    Ok(())
}

#[test]
fn cycle_and_missing_dependency_are_rejected() -> Result<(), String> {
    let cyclic = vec![
        RenderJobSpec::new("a", "A", "out/a.wav", RenderOutputFormat::Wav).with_dependency("b"),
        RenderJobSpec::new("b", "B", "out/b.wav", RenderOutputFormat::Wav).with_dependency("a"),
    ];
    match build_batch_render_plan(cyclic, OverwritePolicy::Fail) {
        Err(RenderQueueError::CycleDetected(nodes)) => {
            if nodes != vec!["a".to_string(), "b".to_string()] {
                return Err(format!("循环节点列表错误：{nodes:?}"));
            }
        }
        other => return Err(format!("预期检测到循环依赖，实际：{other:?}")),
    }

    let missing = vec![
        RenderJobSpec::new("x", "X", "out/x.wav", RenderOutputFormat::Wav).with_dependency("ghost"),
    ];
    match build_batch_render_plan(missing, OverwritePolicy::Fail) {
        Err(RenderQueueError::MissingDependency {
            job_id,
            dependency_id,
        }) => {
            if job_id != "x" || dependency_id != "ghost" {
                return Err("缺失依赖错误字段不匹配".to_string());
            }
        }
        other => return Err(format!("预期检测到缺失依赖，实际：{other:?}")),
    }

    Ok(())
}

#[test]
fn overwrite_policies_handle_duplicate_paths() -> Result<(), String> {
    let sample = vec![
        RenderJobSpec::new("j1", "任务1", "exports\\mix.wav", RenderOutputFormat::Wav)
            .with_priority(10),
        RenderJobSpec::new("j2", "任务2", "exports/mix.wav", RenderOutputFormat::Wav)
            .with_priority(5),
        RenderJobSpec::new("j3", "任务3", "exports/mix.wav", RenderOutputFormat::Wav)
            .with_priority(1),
    ];

    if normalize_output_path("exports\\mix.wav") != "exports/mix.wav" {
        return Err("路径分隔符归一化失败".to_string());
    }

    match build_batch_render_plan(sample.clone(), OverwritePolicy::Fail) {
        Err(RenderQueueError::OutputPathConflict { path, .. }) => {
            if path != "exports/mix.wav" {
                return Err(format!("冲突路径不正确：{path}"));
            }
        }
        other => return Err(format!("预期重名失败，实际：{other:?}")),
    }

    let renamed = build_batch_render_plan(sample.clone(), OverwritePolicy::RenameWithSuffix)
        .map_err(|e| e.to_string())?;
    if renamed.effective_paths.get("j1").map(String::as_str) != Some("exports/mix.wav")
        || renamed.effective_paths.get("j2").map(String::as_str) != Some("exports/mix_1.wav")
        || renamed.effective_paths.get("j3").map(String::as_str) != Some("exports/mix_2.wav")
    {
        return Err(format!("重命名后缀分配错误：{:?}", renamed.effective_paths));
    }

    let overwritten = build_batch_render_plan(sample.clone(), OverwritePolicy::Overwrite)
        .map_err(|e| e.to_string())?;
    if overwritten.effective_paths.get("j2").map(String::as_str) != Some("exports/mix.wav") {
        return Err("覆盖策略未保留目标路径".to_string());
    }

    let skipped =
        build_batch_render_plan(sample, OverwritePolicy::Skip).map_err(|e| e.to_string())?;
    if !skipped.skipped_job_ids.contains("j2") || !skipped.skipped_job_ids.contains("j3") {
        return Err(format!("跳过策略集合错误：{:?}", skipped.skipped_job_ids));
    }
    let has_skip_record = skipped
        .conflict_resolutions
        .iter()
        .any(|r| matches!(r, ConflictResolution::SkippedJob { job_id, .. } if job_id == "j2"));
    if !has_skip_record {
        return Err("缺少跳过记录".to_string());
    }
    Ok(())
}

#[test]
fn retry_backoff_and_blocking_propagation_work() -> Result<(), String> {
    let retry_policy = RetryPolicy {
        max_retries: 2,
        base_backoff_ms: 100,
        max_backoff_ms: 350,
        multiplier: 2,
        ..RetryPolicy::default()
    };
    let jobs = vec![
        RenderJobSpec::new("stem", "分轨", "out/stem.wav", RenderOutputFormat::Wav),
        RenderJobSpec::new("bus", "总线", "out/bus.wav", RenderOutputFormat::Wav)
            .with_dependency("stem"),
    ];
    let mut scheduler = RenderQueueScheduler::build(jobs, OverwritePolicy::Fail, retry_policy)
        .map_err(|e| e.to_string())?;

    if scheduler.next_runnable_jobs() != vec!["stem".to_string()] {
        return Err("初始可执行队列错误".to_string());
    }

    scheduler.mark_running("stem").map_err(|e| e.to_string())?;
    let d1 = scheduler
        .record_failure("stem", RenderFailureKind::IoTransient, "磁盘忙")
        .map_err(|e| e.to_string())?;
    if d1
        != (RetryDecision::Retry {
            next_attempt: 2,
            delay_ms: 100,
        })
    {
        return Err(format!("第一次重试决策错误：{d1:?}"));
    }

    scheduler
        .requeue_retry_waiting("stem")
        .map_err(|e| e.to_string())?;
    scheduler.mark_running("stem").map_err(|e| e.to_string())?;
    let d2 = scheduler
        .record_failure("stem", RenderFailureKind::PluginTimeout, "响应超时")
        .map_err(|e| e.to_string())?;
    if d2
        != (RetryDecision::Retry {
            next_attempt: 3,
            delay_ms: 200,
        })
    {
        return Err(format!("第二次重试决策错误：{d2:?}"));
    }

    scheduler
        .requeue_retry_waiting("stem")
        .map_err(|e| e.to_string())?;
    scheduler.mark_running("stem").map_err(|e| e.to_string())?;
    let d3 = scheduler
        .record_failure("stem", RenderFailureKind::IoTransient, "持续失败")
        .map_err(|e| e.to_string())?;
    if !matches!(d3, RetryDecision::TerminalFailure { .. }) {
        return Err(format!("耗尽重试后应终止失败：{d3:?}"));
    }

    if scheduler.state_of("stem") != Some(RenderJobState::Failed) {
        return Err("stem 状态应为 Failed".to_string());
    }
    if scheduler.state_of("bus") != Some(RenderJobState::BlockedByDependency) {
        return Err("bus 应因依赖失败被阻塞".to_string());
    }
    if !scheduler.is_complete() {
        return Err("全部终态后队列应完成".to_string());
    }
    let summary = scheduler.summary();
    if summary.failed != 1 || summary.blocked != 1 || summary.total != 2 {
        return Err(format!("摘要统计错误：{summary:?}"));
    }
    Ok(())
}

#[test]
fn non_retryable_error_fails_immediately_and_skip_blocks_dependents() -> Result<(), String> {
    let jobs = vec![
        RenderJobSpec::new("a", "A", "out/same.wav", RenderOutputFormat::Wav).with_priority(5),
        RenderJobSpec::new("b", "B", "out/same.wav", RenderOutputFormat::Wav).with_priority(1),
        RenderJobSpec::new("c", "C", "out/c.wav", RenderOutputFormat::Wav).with_dependency("b"),
    ];
    let mut scheduler =
        RenderQueueScheduler::build(jobs, OverwritePolicy::Skip, RetryPolicy::default())
            .map_err(|e| e.to_string())?;

    if scheduler.state_of("b") != Some(RenderJobState::Skipped) {
        return Err("重名任务 b 应被跳过".to_string());
    }
    if scheduler.state_of("c") != Some(RenderJobState::BlockedByDependency) {
        return Err("依赖被跳过任务的 c 应被阻塞".to_string());
    }

    scheduler.mark_running("a").map_err(|e| e.to_string())?;
    let decision = scheduler
        .record_failure("a", RenderFailureKind::OutOfDiskSpace, "无可用空间")
        .map_err(|e| e.to_string())?;
    if !matches!(decision, RetryDecision::TerminalFailure { .. }) {
        return Err("不可重试错误不应进入重试".to_string());
    }
    if scheduler.attempts_of("a") != Some(1) {
        return Err("失败任务尝试次数应为 1".to_string());
    }
    Ok(())
}

#[test]
fn invalid_retry_config_and_transitions_return_chinese_errors() -> Result<(), String> {
    let bad_policy = RetryPolicy {
        max_retries: 2,
        base_backoff_ms: 0,
        max_backoff_ms: 100,
        multiplier: 2,
        ..RetryPolicy::default()
    };
    let jobs = vec![RenderJobSpec::new(
        "a",
        "A",
        "out/a.wav",
        RenderOutputFormat::Ogg,
    )];
    match RenderQueueScheduler::build(jobs.clone(), OverwritePolicy::Fail, bad_policy) {
        Err(err) => {
            let msg = err.to_string();
            if !msg.contains("重试") {
                return Err(format!("错误消息缺少中文语义：{msg}"));
            }
        }
        Ok(_) => return Err("预期拒绝无效重试配置".to_string()),
    }

    let mut scheduler =
        RenderQueueScheduler::build(jobs, OverwritePolicy::Fail, RetryPolicy::default())
            .map_err(|e| e.to_string())?;
    match scheduler.mark_succeeded("a") {
        Err(RenderQueueError::InvalidTransition { .. }) => {}
        other => return Err(format!("预期非法状态流转，实际：{other:?}")),
    }
    scheduler.mark_running("a").map_err(|e| e.to_string())?;
    scheduler.mark_succeeded("a").map_err(|e| e.to_string())?;
    if scheduler.last_error_of("a").is_some() {
        return Err("成功任务不应保留错误消息".to_string());
    }
    Ok(())
}
