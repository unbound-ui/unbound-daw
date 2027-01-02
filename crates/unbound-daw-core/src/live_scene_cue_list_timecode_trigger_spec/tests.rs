use super::*;
use std::collections::BTreeMap;

fn make_entry(
    number_raw: &str,
    label: &str,
    scene_id: &str,
    trigger_mode: CueTriggerMode,
    fade_in_ms: u64,
    hold_ms: u64,
    params: &[(&str, i32)],
    enabled: bool,
) -> Result<CueEntry, String> {
    let number = CueNumber::parse(number_raw).map_err(|e| format!("构造编号失败：{e}"))?;
    let mut parameter_overrides = BTreeMap::new();
    for (k, v) in params {
        parameter_overrides.insert((*k).to_string(), *v);
    }
    Ok(CueEntry {
        number,
        label: label.to_string(),
        scene_id: scene_id.to_string(),
        trigger_mode,
        fade_in_ms,
        hold_ms,
        parameter_overrides,
        enabled,
    })
}

fn default_policy(rate: FrameRate) -> TriggerPolicy {
    TriggerPolicy {
        frame_rate: rate,
        go_debounce_ms: 350,
        chase_jump_threshold_frames: 15,
        panic_fade_out_ms: 1500,
    }
}

#[test]
fn cue_number_ordering_and_invalid_number_rejection() -> Result<(), String> {
    let mut engine = CueListEngine::new(default_policy(FrameRate::Fps25))
        .map_err(|e| format!("初始化引擎失败：{e}"))?;

    for raw in ["11", "10.5", "1", "10.25", "10"] {
        let entry = make_entry(
            raw,
            &format!("场景{raw}"),
            &format!("scene_{raw}"),
            CueTriggerMode::ManualGo,
            200,
            0,
            &[],
            true,
        )?;
        engine
            .insert_cue(entry)
            .map_err(|e| format!("插入合法编号 {raw} 失败：{e}"))?;
    }

    let ordered: Vec<String> = engine
        .cue_numbers()
        .into_iter()
        .map(|n| n.to_string())
        .collect();
    assert_eq!(
        ordered,
        vec!["1", "10", "10.25", "10.5", "11"],
        "整数与小数插入编号排序不符合预期"
    );

    let parsed = CueNumber::parse("10.05").map_err(|e| format!("解析两位小数编号失败：{e}"))?;
    assert_eq!(parsed.major(), 10, "主编号提取错误");
    assert_eq!(parsed.minor_thousandths(), 50, "千分位小数提取错误");
    assert_eq!(parsed.to_string(), "10.05", "两位小数格式化结果不符");

    let parsed_three =
        CueNumber::parse("10.005").map_err(|e| format!("解析三位小数编号失败：{e}"))?;
    assert_eq!(parsed_three.to_string(), "10.005", "三位小数格式化结果不符");

    for bad in ["", "0", "0.0", "-1", "10.1234", "10..5", "10.", "abc"] {
        let err = CueNumber::parse(bad);
        assert!(err.is_err(), "非法编号「{bad}」应当被拦截");
        if let Err(reason) = err {
            assert!(
                reason.to_string().contains("非法场景队列编号"),
                "错误提示未使用规范中文前缀"
            );
        }
    }

    assert!(
        CueNumber::new(1, 1000).is_err(),
        "超出千分位上限的编号应当被拦截"
    );

    let duplicate = make_entry(
        "10.5",
        "重复条目",
        "scene_dup",
        CueTriggerMode::ManualGo,
        0,
        0,
        &[],
        true,
    )?;
    let dup_err = engine.insert_cue(duplicate);
    assert!(
        matches!(dup_err, Err(CueListError::DuplicateCueNumber(_))),
        "重复编号应当返回重复错误"
    );

    let empty_label = make_entry(
        "12",
        "   ",
        "scene_12",
        CueTriggerMode::ManualGo,
        0,
        0,
        &[],
        true,
    )?;
    assert!(
        matches!(
            engine.insert_cue(empty_label),
            Err(CueListError::EmptyField(_))
        ),
        "空条目名称应当被拦截"
    );

    let empty_scene = make_entry(
        "13",
        "有效名称",
        "",
        CueTriggerMode::ManualGo,
        0,
        0,
        &[],
        true,
    )?;
    assert!(
        matches!(
            engine.insert_cue(empty_scene),
            Err(CueListError::EmptyField(_))
        ),
        "空场景标识应当被拦截"
    );

    Ok(())
}

#[test]
fn manual_go_progression_and_debounce_protection() -> Result<(), String> {
    let mut engine = CueListEngine::new(default_policy(FrameRate::Fps25))
        .map_err(|e| format!("初始化引擎失败：{e}"))?;
    assert_eq!(
        engine.policy().go_debounce_ms,
        350,
        "策略防误触窗口读取不符"
    );

    engine
        .insert_cue(make_entry(
            "1",
            "开场暗场",
            "blackout",
            CueTriggerMode::ManualGo,
            300,
            0,
            &[("dimmer", 0)],
            true,
        )?)
        .map_err(|e| format!("插入场景 1 失败：{e}"))?;
    engine
        .insert_cue(make_entry(
            "2",
            "主唱面光",
            "vocal_spot",
            CueTriggerMode::ManualGo,
            500,
            0,
            &[("dimmer", 85)],
            true,
        )?)
        .map_err(|e| format!("插入场景 2 失败：{e}"))?;

    let armed = engine
        .arm_standby(None)
        .map_err(|e| format!("预备默认首条场景失败：{e}"))?;
    assert!(
        matches!(armed, CueExecutionEvent::StandbyArmed { .. }),
        "应当返回预备就绪事件"
    );

    let first_events = engine
        .trigger_manual_go(1000)
        .map_err(|e| format!("首次手动推进失败：{e}"))?;
    assert_eq!(first_events.len(), 1, "首次推进应仅触发一条场景");
    assert_eq!(
        engine.active_scene_id(),
        Some("blackout"),
        "当前激活场景应为开场暗场"
    );

    let debounced_events = engine
        .trigger_manual_go(1200)
        .map_err(|e| format!("防误触窗口内触发不应返回错误：{e}"))?;
    assert_eq!(debounced_events.len(), 1, "防误触拦截应返回单条诊断事件");
    assert!(
        matches!(
            debounced_events.first(),
            Some(CueExecutionEvent::GoDebounced {
                requested_at_ms: 1200,
                remaining_window_ms: 150,
                ..
            })
        ),
        "200毫秒内双击应被防误触窗口拦截并报告剩余150毫秒"
    );
    assert_eq!(
        engine.active_scene_id(),
        Some("blackout"),
        "被防误触拦截后当前场景不应发生跳转"
    );

    let second_events = engine
        .trigger_manual_go(1350)
        .map_err(|e| format!("保护窗口结束后推进失败：{e}"))?;
    assert_eq!(second_events.len(), 1, "窗口结束后应成功触发下一条场景");
    assert_eq!(
        engine.active_scene_id(),
        Some("vocal_spot"),
        "当前激活场景应推进至主唱面光"
    );
    assert_eq!(
        engine.active_parameters().get("dimmer").copied(),
        Some(85),
        "场景参数覆盖值未正确生效"
    );

    let end_err = engine.trigger_manual_go(2000);
    assert!(
        matches!(end_err, Err(CueListError::NoNextCue)),
        "到达队列末尾后再次手动推进应返回无下一条错误"
    );

    Ok(())
}

#[test]
fn auto_follow_and_auto_continue_chained_triggers() -> Result<(), String> {
    let mut engine = CueListEngine::new(default_policy(FrameRate::Fps30))
        .map_err(|e| format!("初始化引擎失败：{e}"))?;

    engine
        .insert_cue(make_entry(
            "1",
            "幕布开启",
            "curtain_open",
            CueTriggerMode::ManualGo,
            500,
            200,
            &[("curtain", 100)],
            true,
        )?)
        .map_err(|e| format!("插入场景 1 失败：{e}"))?;
    engine
        .insert_cue(make_entry(
            "1.5",
            "同步烟机",
            "haze_burst",
            CueTriggerMode::AutoContinue { delay_ms: 300 },
            200,
            100,
            &[("haze", 60)],
            true,
        )?)
        .map_err(|e| format!("插入场景 1.5 失败：{e}"))?;
    engine
        .insert_cue(make_entry(
            "2",
            "主灯渐亮",
            "stage_wash",
            CueTriggerMode::AutoFollow { delay_ms: 150 },
            400,
            0,
            &[("wash", 90)],
            true,
        )?)
        .map_err(|e| format!("插入场景 2 失败：{e}"))?;
    engine
        .insert_cue(make_entry(
            "3",
            "背景视频起播",
            "backdrop_play",
            CueTriggerMode::AutoFollow { delay_ms: 100 },
            0,
            0,
            &[("video", 1)],
            true,
        )?)
        .map_err(|e| format!("插入场景 3 失败：{e}"))?;

    engine
        .arm_standby(None)
        .map_err(|e| format!("预备队列失败：{e}"))?;
    engine
        .trigger_manual_go(1000)
        .map_err(|e| format!("手动启动场景 1 失败：{e}"))?;

    let early = engine.advance_clock(1299);
    assert!(early.is_empty(), "到达延迟时刻前不应提前触发自动续接");

    let at_continue = engine.advance_clock(1300);
    assert_eq!(at_continue.len(), 1, "1300毫秒处应触发自动续接场景 1.5");
    assert!(
        matches!(
            at_continue.first(),
            Some(CueExecutionEvent::CueTriggered {
                reason: TriggerReason::AutoContinue,
                timestamp_ms: 1300,
                ..
            })
        ),
        "场景 1.5 触发原因应为自动续接且时刻精确为 1300 毫秒"
    );

    let chain_events = engine.advance_clock(2500);
    assert_eq!(
        chain_events.len(),
        2,
        "推进至 2500 毫秒应按顺序链式触发场景 2 与场景 3"
    );
    assert!(
        matches!(
            chain_events.first(),
            Some(CueExecutionEvent::CueTriggered {
                reason: TriggerReason::AutoFollow,
                timestamp_ms: 1750,
                ..
            })
        ),
        "场景 2 应在场景 1.5 淡入加保持完成后延迟 150 毫秒即 1750 毫秒触发"
    );
    assert!(
        matches!(
            chain_events.get(1),
            Some(CueExecutionEvent::CueTriggered {
                reason: TriggerReason::AutoFollow,
                timestamp_ms: 2250,
                ..
            })
        ),
        "场景 3 应在场景 2 淡入完成后延迟 100 毫秒即 2250 毫秒触发"
    );
    assert_eq!(
        engine.active_scene_id(),
        Some("backdrop_play"),
        "链式触发完成后当前场景应停留在背景视频起播"
    );

    Ok(())
}

#[test]
fn timecode_crossing_trigger_and_duplicate_frame_guard() -> Result<(), String> {
    let mut engine = CueListEngine::new(default_policy(FrameRate::Fps25))
        .map_err(|e| format!("初始化引擎失败：{e}"))?;

    let tc1 = Timecode::new(0, 1, 0, 0, FrameRate::Fps25)
        .map_err(|e| format!("构造时间码 1 失败：{e}"))?;
    let tc2 = Timecode::new(0, 1, 0, 10, FrameRate::Fps25)
        .map_err(|e| format!("构造时间码 2 失败：{e}"))?;
    assert_eq!(tc1.to_string(), "00:01:00:00", "非丢帧时间码格式错误");
    assert_eq!(tc1.hours(), 0, "小时字段读取错误");
    assert_eq!(tc1.minutes(), 1, "分钟字段读取错误");
    assert_eq!(tc1.seconds(), 0, "秒字段读取错误");
    assert_eq!(tc1.frames(), 0, "帧字段读取错误");
    assert_eq!(tc1.to_micros(), 60_000_000, "25帧每秒1分钟微秒换算错误");

    engine
        .insert_cue(make_entry(
            "10",
            "副歌灯光",
            "chorus_lights",
            CueTriggerMode::TimecodeTrigger { target: tc1 },
            250,
            0,
            &[("strobe", 1)],
            true,
        )?)
        .map_err(|e| format!("插入时间码场景 10 失败：{e}"))?;
    engine
        .insert_cue(make_entry(
            "20",
            "烟花点爆",
            "pyro_hit",
            CueTriggerMode::TimecodeTrigger { target: tc2 },
            100,
            0,
            &[("pyro", 1)],
            true,
        )?)
        .map_err(|e| format!("插入时间码场景 20 失败：{e}"))?;

    let lock_tc = Timecode::new(0, 0, 59, 20, FrameRate::Fps25)
        .map_err(|e| format!("构造初始锁定时间码失败：{e}"))?;
    let lock_events = engine
        .ingest_timecode(lock_tc, 1000)
        .map_err(|e| format!("首次注入时间码失败：{e}"))?;
    assert_eq!(lock_events.len(), 1, "首次高位时间码锁定时应执行静默追赶");
    assert!(
        matches!(
            lock_events.first(),
            Some(CueExecutionEvent::ChaseJumpSilentCatchup {
                settled_cue: None,
                ..
            })
        ),
        "锁定点早于首个场景时静默追赶不应激活任何场景"
    );

    let cross_first = engine
        .ingest_timecode(
            Timecode::new(0, 1, 0, 2, FrameRate::Fps25)
                .map_err(|e| format!("构造跨越时间码失败：{e}"))?,
            1280,
        )
        .map_err(|e| format!("跨越触发失败：{e}"))?;
    assert_eq!(cross_first.len(), 1, "正向跨越 00:01:00:00 应触发场景 10");
    assert!(
        matches!(
            cross_first.first(),
            Some(CueExecutionEvent::CueTriggered {
                reason: TriggerReason::TimecodeCrossed(_),
                ..
            })
        ),
        "触发原因应为时间码跨越"
    );

    let dup_frame = engine
        .ingest_timecode(
            Timecode::new(0, 1, 0, 2, FrameRate::Fps25)
                .map_err(|e| format!("构造重复帧失败：{e}"))?,
            1320,
        )
        .map_err(|e| format!("重复帧注入不应报错：{e}"))?;
    assert!(dup_frame.is_empty(), "重复时间码帧必须防重复触发");

    let cross_second = engine
        .ingest_timecode(
            Timecode::new(0, 1, 0, 10, FrameRate::Fps25)
                .map_err(|e| format!("构造第二跨越时间码失败：{e}"))?,
            1640,
        )
        .map_err(|e| format!("第二跨越触发失败：{e}"))?;
    assert_eq!(cross_second.len(), 1, "精准到达 00:01:00:10 应触发场景 20");
    assert_eq!(
        engine.last_timecode_frame(),
        Some(tc2.to_total_frames()),
        "最近时间码帧号记录不符"
    );

    Ok(())
}

#[test]
fn timecode_chase_jump_silent_catchup_and_backward_rearm() -> Result<(), String> {
    let mut engine = CueListEngine::new(default_policy(FrameRate::Fps25))
        .map_err(|e| format!("初始化引擎失败：{e}"))?;

    let tc1 = Timecode::new(0, 0, 10, 0, FrameRate::Fps25)
        .map_err(|e| format!("构造时间码 1 失败：{e}"))?;
    let tc2 = Timecode::new(0, 0, 20, 0, FrameRate::Fps25)
        .map_err(|e| format!("构造时间码 2 失败：{e}"))?;
    let tc3 = Timecode::new(0, 0, 30, 0, FrameRate::Fps25)
        .map_err(|e| format!("构造时间码 3 失败：{e}"))?;

    engine
        .insert_cue(make_entry(
            "1",
            "第一段底光",
            "base_wash",
            CueTriggerMode::TimecodeTrigger { target: tc1 },
            0,
            0,
            &[("dimmer", 50), ("haze", 20)],
            true,
        )?)
        .map_err(|e| format!("插入场景 1 失败：{e}"))?;
    engine
        .insert_cue(make_entry(
            "2",
            "第二段追光",
            "follow_spot",
            CueTriggerMode::TimecodeTrigger { target: tc2 },
            0,
            0,
            &[("dimmer", 90), ("spot", 100)],
            true,
        )?)
        .map_err(|e| format!("插入场景 2 失败：{e}"))?;
    engine
        .insert_cue(make_entry(
            "3",
            "第三段尾声",
            "outro_fade",
            CueTriggerMode::TimecodeTrigger { target: tc3 },
            0,
            0,
            &[("dimmer", 10)],
            true,
        )?)
        .map_err(|e| format!("插入场景 3 失败：{e}"))?;

    engine
        .ingest_timecode(
            Timecode::new(0, 0, 0, 0, FrameRate::Fps25)
                .map_err(|e| format!("构造零点时间码失败：{e}"))?,
            0,
        )
        .map_err(|e| format!("零点锁定失败：{e}"))?;

    let forward_jump = engine
        .ingest_timecode(
            Timecode::new(0, 0, 25, 0, FrameRate::Fps25)
                .map_err(|e| format!("构造前跳时间码失败：{e}"))?,
            1000,
        )
        .map_err(|e| format!("时间码前跳处理失败：{e}"))?;
    assert_eq!(
        forward_jump.len(),
        1,
        "时间码大跨度前跳应仅产生静默追赶事件"
    );
    match forward_jump.first() {
        Some(CueExecutionEvent::ChaseJumpSilentCatchup {
            settled_cue,
            skipped_cues,
            active_parameters,
            ..
        }) => {
            assert_eq!(
                settled_cue.map(|c| c.to_string()),
                Some("2".to_string()),
                "前跳至 25 秒后静默落点应为场景 2"
            );
            assert_eq!(skipped_cues.len(), 2, "前跳应记录被静默跨越的两条场景");
            assert_eq!(
                active_parameters.get("dimmer").copied(),
                Some(90),
                "场景 2 应当覆盖场景 1 的调光值"
            );
            assert_eq!(
                active_parameters.get("haze").copied(),
                Some(20),
                "场景 1 遗留的烟雾参数应当在静默追赶中保留"
            );
            assert_eq!(
                active_parameters.get("spot").copied(),
                Some(100),
                "场景 2 追光参数应当生效"
            );
        }
        other => {
            return Err(format!("期望静默追赶事件，实际得到：{other:?}"));
        }
    }

    let backward_jump = engine
        .ingest_timecode(
            Timecode::new(0, 0, 19, 20, FrameRate::Fps25)
                .map_err(|e| format!("构造回跳时间码失败：{e}"))?,
            2000,
        )
        .map_err(|e| format!("时间码回跳处理失败：{e}"))?;
    assert!(
        matches!(
            backward_jump.first(),
            Some(CueExecutionEvent::ChaseJumpSilentCatchup { .. })
        ),
        "时间码倒跳应触发静默状态重建"
    );
    assert_eq!(
        engine.active_scene_id(),
        Some("base_wash"),
        "回跳至场景 2 之前时当前场景应回退至场景 1"
    );

    let retrigger = engine
        .ingest_timecode(
            Timecode::new(0, 0, 20, 2, FrameRate::Fps25)
                .map_err(|e| format!("构造重播跨越时间码失败：{e}"))?,
            2280,
        )
        .map_err(|e| format!("回跳后正向跨越失败：{e}"))?;
    assert_eq!(retrigger.len(), 1, "回跳后再次跨越场景 2 应正常重新触发");
    assert_eq!(
        engine.active_scene_id(),
        Some("follow_spot"),
        "重新跨越后场景 2 应当激活"
    );

    Ok(())
}

#[test]
fn panic_fade_out_state_machine_and_recovery() -> Result<(), String> {
    let mut engine = CueListEngine::new(default_policy(FrameRate::Fps25))
        .map_err(|e| format!("初始化引擎失败：{e}"))?;

    engine
        .insert_cue(make_entry(
            "10",
            "主演出场景",
            "main_show",
            CueTriggerMode::ManualGo,
            200,
            100,
            &[("master", 100)],
            true,
        )?)
        .map_err(|e| format!("插入场景 10 失败：{e}"))?;
    engine
        .insert_cue(make_entry(
            "20",
            "自动跟随场景",
            "auto_next",
            CueTriggerMode::AutoFollow { delay_ms: 500 },
            200,
            0,
            &[("master", 80)],
            true,
        )?)
        .map_err(|e| format!("插入场景 20 失败：{e}"))?;

    assert!(
        matches!(
            engine.recover_from_panic(None),
            Err(CueListError::NotInPanic)
        ),
        "非急停状态下解除急停应返回错误"
    );

    engine
        .arm_standby(None)
        .map_err(|e| format!("预备失败：{e}"))?;
    engine
        .trigger_manual_go(1000)
        .map_err(|e| format!("手动推进失败：{e}"))?;

    let panic_start = engine
        .trigger_panic_fade_out(1200)
        .map_err(|e| format!("触发急停淡出失败：{e}"))?;
    assert!(
        matches!(
            panic_start,
            CueExecutionEvent::PanicFadeStarted {
                fade_duration_ms: 1500,
                ..
            }
        ),
        "应当返回急停淡出启动事件"
    );

    assert!(
        matches!(
            engine.trigger_panic_fade_out(1300),
            Err(CueListError::AlreadyInPanic)
        ),
        "急停进行中重复触发急停应被拒绝"
    );
    assert!(
        matches!(
            engine.trigger_manual_go(1400),
            Err(CueListError::BlockedByPanic)
        ),
        "急停期间必须拦截手动推进"
    );
    assert!(
        matches!(engine.arm_standby(None), Err(CueListError::BlockedByPanic)),
        "急停期间必须拦截预备操作"
    );
    assert!(
        matches!(
            engine.ingest_timecode(
                Timecode::new(0, 0, 1, 0, FrameRate::Fps25)
                    .map_err(|e| format!("构造时间码失败：{e}"))?,
                1400
            ),
            Err(CueListError::BlockedByPanic)
        ),
        "急停期间必须拦截时间码触发"
    );
    assert!(
        matches!(
            engine.recover_from_panic(None),
            Err(CueListError::PanicFadeStillRunning)
        ),
        "急停淡出尚未结束时不允许提前解除"
    );

    let mid = engine.advance_clock(2000);
    assert!(mid.is_empty(), "急停淡出进行中不应产出完成或自动跟随事件");
    assert!(
        matches!(
            engine.phase(),
            PlaybackPhase::PanicFading {
                remaining_ms: 700,
                ..
            }
        ),
        "800毫秒后剩余急停淡出时间应为 700 毫秒"
    );

    let done = engine.advance_clock(2700);
    assert_eq!(done.len(), 1, "达到 1500 毫秒后应产出急停完成事件");
    assert!(
        matches!(
            done.first(),
            Some(CueExecutionEvent::PanicFadeCompleted { .. })
        ),
        "应当返回急停淡出完成事件"
    );
    assert_eq!(
        engine.phase(),
        PlaybackPhase::PanicHalted,
        "完成后系统应进入急停锁定状态"
    );
    assert!(
        engine.active_scene_id().is_none() && engine.active_parameters().is_empty(),
        "急停完成后激活场景与输出参数必须全部清空"
    );

    let cue_10 = CueNumber::parse("10").map_err(|e| format!("解析编号失败：{e}"))?;
    let recovered = engine
        .recover_from_panic(Some(cue_10))
        .map_err(|e| format!("解除急停锁定失败：{e}"))?;
    assert!(
        matches!(
            recovered,
            CueExecutionEvent::PanicRecovered {
                armed_cue: Some(_),
                ..
            }
        ),
        "解除急停后应当重新预备指定场景"
    );
    assert!(
        matches!(
            engine.phase(),
            PlaybackPhase::Standby { armed_cue } if armed_cue == cue_10
        ),
        "解除急停后状态机应回到场景 10 预备态"
    );

    Ok(())
}

#[test]
fn timecode_drop_frame_validation_and_rate_mismatch() -> Result<(), String> {
    assert!(
        matches!(
            Timecode::new(24, 0, 0, 0, FrameRate::Fps24),
            Err(CueListError::InvalidTimecode(_))
        ),
        "超过 23 小时应报错"
    );
    assert!(
        matches!(
            Timecode::new(0, 60, 0, 0, FrameRate::Fps24),
            Err(CueListError::InvalidTimecode(_))
        ),
        "超过 59 分钟应报错"
    );
    assert!(
        matches!(
            Timecode::new(0, 0, 60, 0, FrameRate::Fps24),
            Err(CueListError::InvalidTimecode(_))
        ),
        "超过 59 秒应报错"
    );
    assert!(
        matches!(
            Timecode::new(0, 0, 0, 24, FrameRate::Fps24),
            Err(CueListError::InvalidTimecode(_))
        ),
        "24帧每秒下帧号 24 应报错"
    );
    assert!(
        matches!(
            Timecode::new(0, 1, 0, 0, FrameRate::Fps2997Drop),
            Err(CueListError::InvalidTimecode(_))
        ),
        "非十分钟整点丢帧时间码 00:01:00;00 必须拦截"
    );
    assert!(
        matches!(
            Timecode::new(0, 1, 0, 1, FrameRate::Fps2997Drop),
            Err(CueListError::InvalidTimecode(_))
        ),
        "非十分钟整点丢帧时间码 00:01:00;01 必须拦截"
    );

    let df_valid = Timecode::new(0, 1, 0, 2, FrameRate::Fps2997Drop)
        .map_err(|e| format!("合法丢帧时间码构造失败：{e}"))?;
    assert_eq!(
        df_valid.to_string(),
        "00:01:00;02",
        "丢帧时间码应使用分号分隔"
    );
    assert_eq!(
        df_valid.to_total_frames(),
        1800,
        "丢帧 00:01:00;02 对应的累计帧数应为 1800"
    );

    let df_ten_min = Timecode::new(0, 10, 0, 0, FrameRate::Fps2997Drop)
        .map_err(|e| format!("十分钟整点丢帧时间码构造失败：{e}"))?;
    assert_eq!(
        df_ten_min.to_total_frames(),
        17_982,
        "丢帧 00:10:00;00 对应的累计帧数应为 17982"
    );

    assert!(
        matches!(
            CueListEngine::new(TriggerPolicy {
                frame_rate: FrameRate::Fps24,
                go_debounce_ms: 200,
                chase_jump_threshold_frames: 0,
                panic_fade_out_ms: 500,
            }),
            Err(CueListError::InvalidPolicy(_))
        ),
        "零跳帧阈值策略应被拦截"
    );
    assert!(
        matches!(
            CueListEngine::new(TriggerPolicy {
                frame_rate: FrameRate::Fps24,
                go_debounce_ms: 200,
                chase_jump_threshold_frames: 10,
                panic_fade_out_ms: 0,
            }),
            Err(CueListError::InvalidPolicy(_))
        ),
        "零急停淡出时长策略应被拦截"
    );

    let mut engine = CueListEngine::new(default_policy(FrameRate::Fps2997Drop))
        .map_err(|e| format!("初始化丢帧引擎失败：{e}"))?;
    let wrong_tc = Timecode::new(0, 0, 5, 0, FrameRate::Fps25)
        .map_err(|e| format!("构造 25 帧时间码失败：{e}"))?;
    let mismatch_entry = make_entry(
        "1",
        "错配场景",
        "bad_rate",
        CueTriggerMode::TimecodeTrigger { target: wrong_tc },
        0,
        0,
        &[],
        true,
    )?;
    assert!(
        matches!(
            engine.insert_cue(mismatch_entry),
            Err(CueListError::FrameRateMismatch { .. })
        ),
        "插入帧率不匹配的时间码场景应当被拦截"
    );
    assert!(
        matches!(
            engine.ingest_timecode(wrong_tc, 100),
            Err(CueListError::FrameRateMismatch { .. })
        ),
        "注入帧率不匹配的外部时间码应当被拦截"
    );

    Ok(())
}

#[test]
fn disabled_cue_skip_and_idle_guard() -> Result<(), String> {
    let mut engine = CueListEngine::new(default_policy(FrameRate::Fps24))
        .map_err(|e| format!("初始化引擎失败：{e}"))?;

    assert!(
        matches!(engine.arm_standby(None), Err(CueListError::NoEnabledCue)),
        "空队列预备应返回无启用条目错误"
    );
    assert!(
        matches!(engine.trigger_manual_go(0), Err(CueListError::NotInStandby)),
        "空闲态执行手动推进应被拦截"
    );

    engine
        .insert_cue(make_entry(
            "1",
            "有效起点",
            "start_scene",
            CueTriggerMode::ManualGo,
            0,
            0,
            &[],
            true,
        )?)
        .map_err(|e| format!("插入场景 1 失败：{e}"))?;
    engine
        .insert_cue(make_entry(
            "2",
            "禁用备选",
            "disabled_scene",
            CueTriggerMode::ManualGo,
            0,
            0,
            &[],
            false,
        )?)
        .map_err(|e| format!("插入场景 2 失败：{e}"))?;
    engine
        .insert_cue(make_entry(
            "3",
            "有效终点",
            "end_scene",
            CueTriggerMode::ManualGo,
            0,
            0,
            &[],
            true,
        )?)
        .map_err(|e| format!("插入场景 3 失败：{e}"))?;

    let cue_2 = CueNumber::parse("2").map_err(|e| format!("解析编号 2 失败：{e}"))?;
    let cue_99 = CueNumber::parse("99").map_err(|e| format!("解析编号 99 失败：{e}"))?;
    assert!(
        matches!(
            engine.arm_standby(Some(cue_2)),
            Err(CueListError::CueDisabled(_))
        ),
        "预备已禁用场景应返回禁用错误"
    );
    assert!(
        matches!(
            engine.arm_standby(Some(cue_99)),
            Err(CueListError::CueNotFound(_))
        ),
        "预备不存在的场景应返回未找到错误"
    );

    engine
        .arm_standby(None)
        .map_err(|e| format!("预备场景 1 失败：{e}"))?;
    engine
        .trigger_manual_go(1000)
        .map_err(|e| format!("推进至场景 1 失败：{e}"))?;
    assert_eq!(
        engine.active_scene_id(),
        Some("start_scene"),
        "应激活场景 1"
    );

    engine
        .trigger_manual_go(2000)
        .map_err(|e| format!("跨越禁用场景推进失败：{e}"))?;
    assert_eq!(
        engine.active_scene_id(),
        Some("end_scene"),
        "手动推进应自动跳过禁用场景 2 并直接触发场景 3"
    );

    Ok(())
}
