use super::{
    ChannelMergePolicy, ChannelTarget, ChaseDirection, ChaseRunStatus, ChaseSpec, ChaseStep,
    ChaseTimingMode, CueLinkMode, CueNode, CueNumber, CuePlaybackPhase, CueStack, CueTiming,
    DmxAddress, DmxCueSpecError, DmxTimecodeEngine, SmpteTimecode, TimecodeFrameRate,
    compute_fnv1a_64, verify_snapshot_fingerprint,
};

fn addr(u: u16, ch: u16) -> Result<DmxAddress, DmxCueSpecError> {
    DmxAddress::new(u, ch)
}

fn tc30(h: u8, m: u8, s: u8, f: u8) -> Result<SmpteTimecode, DmxCueSpecError> {
    SmpteTimecode::new(h, m, s, f, TimecodeFrameRate::Fps30)
}

#[test]
fn test_dmx_address_and_timecode_validation() -> Result<(), DmxCueSpecError> {
    assert!(DmxAddress::new(0, 1).is_ok());
    assert!(DmxAddress::new(63, 512).is_ok());
    assert_eq!(
        DmxAddress::new(64, 1),
        Err(DmxCueSpecError::InvalidUniverse { universe: 64 })
    );
    assert_eq!(
        DmxAddress::new(0, 0),
        Err(DmxCueSpecError::InvalidChannel { channel: 0 })
    );
    assert_eq!(
        DmxAddress::new(0, 513),
        Err(DmxCueSpecError::InvalidChannel { channel: 513 })
    );

    assert_eq!(ChannelMergePolicy::Htp.label_zh(), "HTP最高优先");
    assert_eq!(ChannelMergePolicy::Ltp.label_zh(), "LTP最新优先");

    let df_valid = SmpteTimecode::new(0, 10, 0, 0, TimecodeFrameRate::Fps2997Drop)?;
    assert!(df_valid.to_total_ms()? > 599_000);

    let df_invalid = SmpteTimecode::new(0, 1, 0, 1, TimecodeFrameRate::Fps2997Drop);
    assert!(matches!(
        df_invalid,
        Err(DmxCueSpecError::InvalidTimecode { .. })
    ));
    if let Err(err) = df_invalid {
        assert!(err.to_string().contains("29.97丢帧"));
    }

    let bad_hour = SmpteTimecode::new(24, 0, 0, 0, TimecodeFrameRate::Fps24);
    assert!(matches!(
        bad_hour,
        Err(DmxCueSpecError::InvalidTimecode { .. })
    ));
    let bad_frame = SmpteTimecode::new(0, 0, 0, 25, TimecodeFrameRate::Fps25);
    assert!(matches!(
        bad_frame,
        Err(DmxCueSpecError::InvalidTimecode { .. })
    ));
    Ok(())
}

#[test]
fn test_cue_stack_monotonicity_and_link_constraints() -> Result<(), DmxCueSpecError> {
    assert_eq!(
        CueStack::new("   ", TimecodeFrameRate::Fps30),
        Err(DmxCueSpecError::EmptyStackId)
    );

    let mut stack = CueStack::new("主舞台秀", TimecodeFrameRate::Fps30)?;
    assert_eq!(stack.validate(), Err(DmxCueSpecError::EmptyCueStack));

    let ch1 = addr(0, 1)?;
    stack.add_cue(CueNode {
        number: CueNumber::new(1, 0),
        label: String::from("开场暗场"),
        trigger_tc: Some(tc30(0, 0, 1, 0)?),
        timing: CueTiming {
            fade_in_ms: 1000,
            fade_out_ms: 500,
            delay_ms: 0,
        },
        link_mode: CueLinkMode::Hang { wait_ms: 1000 },
        targets: vec![ChannelTarget {
            address: ch1,
            value: 200,
            policy: ChannelMergePolicy::Htp,
        }],
    })?;

    assert_eq!(
        stack.validate(),
        Err(DmxCueSpecError::DanglingAutoLink {
            cue: CueNumber::new(1, 0)
        })
    );

    let bad_num = stack.add_cue(CueNode {
        number: CueNumber::new(1, 0),
        label: String::from("重复编号"),
        trigger_tc: Some(tc30(0, 0, 5, 0)?),
        timing: CueTiming {
            fade_in_ms: 0,
            fade_out_ms: 0,
            delay_ms: 0,
        },
        link_mode: CueLinkMode::Manual,
        targets: vec![],
    });
    assert_eq!(
        bad_num,
        Err(DmxCueSpecError::NonMonotonicCueNumber {
            previous: CueNumber::new(1, 0),
            incoming: CueNumber::new(1, 0),
        })
    );

    let bad_conflict = stack.add_cue(CueNode {
        number: CueNumber::new(2, 0),
        label: String::from("过早触发"),
        trigger_tc: Some(tc30(0, 0, 2, 0)?),
        timing: CueTiming {
            fade_in_ms: 0,
            fade_out_ms: 0,
            delay_ms: 0,
        },
        link_mode: CueLinkMode::Manual,
        targets: vec![],
    });
    assert_eq!(
        bad_conflict,
        Err(DmxCueSpecError::AutoLinkTimeConflict {
            planned_auto_ms: 3000,
            trigger_ms: 2000,
        })
    );

    let bad_dup_ch = stack.add_cue(CueNode {
        number: CueNumber::new(2, 0),
        label: String::from("重复通道"),
        trigger_tc: None,
        timing: CueTiming {
            fade_in_ms: 0,
            fade_out_ms: 0,
            delay_ms: 0,
        },
        link_mode: CueLinkMode::Manual,
        targets: vec![
            ChannelTarget {
                address: ch1,
                value: 100,
                policy: ChannelMergePolicy::Htp,
            },
            ChannelTarget {
                address: ch1,
                value: 150,
                policy: ChannelMergePolicy::Htp,
            },
        ],
    });
    assert_eq!(
        bad_dup_ch,
        Err(DmxCueSpecError::DuplicateChannel { address: ch1 })
    );

    stack.add_cue(CueNode {
        number: CueNumber::new(2, 0),
        label: String::from("主歌亮灯"),
        trigger_tc: None,
        timing: CueTiming {
            fade_in_ms: 500,
            fade_out_ms: 500,
            delay_ms: 0,
        },
        link_mode: CueLinkMode::Manual,
        targets: vec![ChannelTarget {
            address: ch1,
            value: 255,
            policy: ChannelMergePolicy::Htp,
        }],
    })?;
    stack.validate()?;
    Ok(())
}

#[test]
fn test_htp_ltp_overlap_fade_and_master_dimmer() -> Result<(), DmxCueSpecError> {
    let mut stack = CueStack::new("重叠过渡测试", TimecodeFrameRate::Fps30)?;
    let dim_ch = addr(0, 1)?;
    let pan_ch = addr(0, 2)?;

    stack.add_cue(CueNode {
        number: CueNumber::new(1, 0),
        label: String::from("第一幕"),
        trigger_tc: Some(tc30(0, 0, 1, 0)?),
        timing: CueTiming {
            fade_in_ms: 1000,
            fade_out_ms: 1000,
            delay_ms: 0,
        },
        link_mode: CueLinkMode::Manual,
        targets: vec![
            ChannelTarget {
                address: dim_ch,
                value: 200,
                policy: ChannelMergePolicy::Htp,
            },
            ChannelTarget {
                address: pan_ch,
                value: 40,
                policy: ChannelMergePolicy::Ltp,
            },
        ],
    })?;

    stack.add_cue(CueNode {
        number: CueNumber::new(2, 0),
        label: String::from("第二幕"),
        trigger_tc: Some(tc30(0, 0, 2, 0)?),
        timing: CueTiming {
            fade_in_ms: 1000,
            fade_out_ms: 1000,
            delay_ms: 0,
        },
        link_mode: CueLinkMode::Manual,
        targets: vec![
            ChannelTarget {
                address: dim_ch,
                value: 100,
                policy: ChannelMergePolicy::Htp,
            },
            ChannelTarget {
                address: pan_ch,
                value: 240,
                policy: ChannelMergePolicy::Ltp,
            },
        ],
    })?;

    let mut engine = DmxTimecodeEngine::new(stack)?;

    let s1 = engine.ingest_timecode(tc30(0, 0, 1, 15)?)?;
    assert_eq!(s1.active_cues.len(), 1);
    assert_eq!(s1.active_cues[0].phase, CuePlaybackPhase::FadingIn);
    assert_eq!(s1.active_cues[0].intensity_permille, 500);
    assert_eq!(s1.merged_frame.get(&dim_ch), Some(&100));
    assert_eq!(s1.merged_frame.get(&pan_ch), Some(&20));

    let s2 = engine.ingest_timecode(tc30(0, 0, 2, 0)?)?;
    assert_eq!(s2.active_cues.len(), 2);
    assert_eq!(s2.merged_frame.get(&dim_ch), Some(&200));
    assert_eq!(s2.merged_frame.get(&pan_ch), Some(&40));

    let s3 = engine.ingest_timecode(tc30(0, 0, 2, 15)?)?;
    assert_eq!(s3.active_cues.len(), 2);
    assert_eq!(s3.active_cues[0].phase, CuePlaybackPhase::FadingOut);
    assert_eq!(s3.active_cues[1].phase, CuePlaybackPhase::FadingIn);
    assert_eq!(s3.merged_frame.get(&dim_ch), Some(&100));
    assert_eq!(s3.merged_frame.get(&pan_ch), Some(&140));

    engine.set_master_dimmer(500)?;
    let s4 = engine.snapshot();
    assert_eq!(s4.merged_frame.get(&dim_ch), Some(&50));
    assert_eq!(s4.merged_frame.get(&pan_ch), Some(&140));

    assert_eq!(
        engine.set_master_dimmer(1001),
        Err(DmxCueSpecError::InvalidMasterDimmer { permille: 1001 })
    );
    Ok(())
}

#[test]
fn test_follow_and_hang_auto_link_chain() -> Result<(), DmxCueSpecError> {
    let mut stack = CueStack::new("自动跳转链", TimecodeFrameRate::Fps30)?;
    let ch1 = addr(0, 10)?;

    stack.add_cue(CueNode {
        number: CueNumber::new(1, 0),
        label: String::from("起跳"),
        trigger_tc: Some(tc30(0, 0, 1, 0)?),
        timing: CueTiming {
            fade_in_ms: 400,
            fade_out_ms: 200,
            delay_ms: 100,
        },
        link_mode: CueLinkMode::Follow { offset_ms: 500 },
        targets: vec![ChannelTarget {
            address: ch1,
            value: 100,
            policy: ChannelMergePolicy::Htp,
        }],
    })?;
    stack.add_cue(CueNode {
        number: CueNumber::new(2, 0),
        label: String::from("中继"),
        trigger_tc: None,
        timing: CueTiming {
            fade_in_ms: 500,
            fade_out_ms: 200,
            delay_ms: 0,
        },
        link_mode: CueLinkMode::Hang { wait_ms: 500 },
        targets: vec![ChannelTarget {
            address: ch1,
            value: 180,
            policy: ChannelMergePolicy::Htp,
        }],
    })?;
    stack.add_cue(CueNode {
        number: CueNumber::new(3, 0),
        label: String::from("终局"),
        trigger_tc: None,
        timing: CueTiming {
            fade_in_ms: 0,
            fade_out_ms: 0,
            delay_ms: 0,
        },
        link_mode: CueLinkMode::Manual,
        targets: vec![ChannelTarget {
            address: ch1,
            value: 255,
            policy: ChannelMergePolicy::Htp,
        }],
    })?;

    let mut engine = DmxTimecodeEngine::new(stack)?;
    let s1 = engine.ingest_timecode(tc30(0, 0, 1, 0)?)?;
    assert_eq!(s1.active_cues.len(), 1);
    assert_eq!(s1.active_cues[0].phase, CuePlaybackPhase::Delaying);

    let s2 = engine.ingest_timecode(tc30(0, 0, 2, 15)?)?;
    assert!(
        s2.active_cues
            .iter()
            .any(|c| c.number == CueNumber::new(3, 0))
    );
    assert_eq!(s2.merged_frame.get(&ch1), Some(&255));
    Ok(())
}

#[test]
fn test_chase_directions_bpm_crossfade_pause_and_manual_step() -> Result<(), DmxCueSpecError> {
    let mut stack = CueStack::new("追光测试台", TimecodeFrameRate::Fps30)?;
    let cue_ch = addr(0, 50)?;
    stack.add_cue(CueNode {
        number: CueNumber::new(1, 0),
        label: String::from("底光"),
        trigger_tc: Some(tc30(0, 0, 0, 0)?),
        timing: CueTiming {
            fade_in_ms: 0,
            fade_out_ms: 0,
            delay_ms: 0,
        },
        link_mode: CueLinkMode::Manual,
        targets: vec![ChannelTarget {
            address: cue_ch,
            value: 50,
            policy: ChannelMergePolicy::Htp,
        }],
    })?;

    let c1 = addr(1, 1)?;
    let c2 = addr(1, 2)?;
    let c3 = addr(1, 3)?;

    let chase = ChaseSpec {
        id: String::from("主舞台追光"),
        direction: ChaseDirection::PingPong,
        timing: ChaseTimingMode::BpmSync {
            bpm_hundredths: 12_000,
            beats_per_step_numerator: 2,
            beats_per_step_denominator: 1,
        },
        crossfade_permille: 500,
        steps: vec![
            ChaseStep {
                label: String::from("左灯"),
                targets: vec![ChannelTarget {
                    address: c1,
                    value: 200,
                    policy: ChannelMergePolicy::Htp,
                }],
            },
            ChaseStep {
                label: String::from("中灯"),
                targets: vec![ChannelTarget {
                    address: c2,
                    value: 200,
                    policy: ChannelMergePolicy::Htp,
                }],
            },
            ChaseStep {
                label: String::from("右灯"),
                targets: vec![ChannelTarget {
                    address: c3,
                    value: 200,
                    policy: ChannelMergePolicy::Htp,
                }],
            },
        ],
    };

    let mut engine = DmxTimecodeEngine::new(stack)?;
    engine.register_chase(chase)?;
    engine.ingest_timecode(tc30(0, 0, 0, 0)?)?;
    engine.start_chase("主舞台追光")?;

    let s1 = engine.ingest_timecode(tc30(0, 0, 1, 0)?)?;
    assert_eq!(s1.chase_states["主舞台追光"].current_step, 1);

    let s1_mid = engine.ingest_timecode(tc30(0, 0, 1, 7)?)?;
    let v_prev = match s1_mid.merged_frame.get(&c1) {
        Some(v) => *v,
        None => 0,
    };
    let v_curr = match s1_mid.merged_frame.get(&c2) {
        Some(v) => *v,
        None => 0,
    };
    assert!(v_prev > 0 && v_prev < 200);
    assert!(v_curr > 0 && v_curr < 200);

    let s2 = engine.ingest_timecode(tc30(0, 0, 2, 0)?)?;
    assert_eq!(s2.chase_states["主舞台追光"].current_step, 2);

    let s3 = engine.ingest_timecode(tc30(0, 0, 3, 0)?)?;
    assert_eq!(s3.chase_states["主舞台追光"].current_step, 1);

    engine.pause_chase("主舞台追光")?;
    let s_paused = engine.ingest_timecode(tc30(0, 0, 5, 0)?)?;
    assert_eq!(
        s_paused.chase_states["主舞台追光"].status,
        ChaseRunStatus::Paused
    );
    assert_eq!(s_paused.chase_states["主舞台追光"].current_step, 1);

    engine.manual_step_chase("主舞台追光", false)?;
    assert_eq!(engine.snapshot().chase_states["主舞台追光"].current_step, 0);

    engine.set_chase_direction("主舞台追光", ChaseDirection::Reverse)?;
    engine.resume_chase("主舞台追光")?;
    let s_rev = engine.ingest_timecode(tc30(0, 0, 6, 0)?)?;
    assert_eq!(s_rev.chase_states["主舞台追光"].current_step, 2);
    Ok(())
}

#[test]
fn test_conflict_channels_rejected_timecode_and_fnv1a_fingerprint() -> Result<(), DmxCueSpecError> {
    let mut stack = CueStack::new("诊断快照测试", TimecodeFrameRate::Fps30)?;
    let shared_ch = addr(0, 5)?;

    stack.add_cue(CueNode {
        number: CueNumber::new(1, 0),
        label: String::from("HTP源"),
        trigger_tc: Some(tc30(0, 0, 1, 0)?),
        timing: CueTiming {
            fade_in_ms: 0,
            fade_out_ms: 0,
            delay_ms: 0,
        },
        link_mode: CueLinkMode::Manual,
        targets: vec![ChannelTarget {
            address: shared_ch,
            value: 180,
            policy: ChannelMergePolicy::Htp,
        }],
    })?;

    let chase = ChaseSpec {
        id: String::from("冲突LTP追光"),
        direction: ChaseDirection::Forward,
        timing: ChaseTimingMode::FixedStepMs {
            step_duration_ms: 500,
        },
        crossfade_permille: 0,
        steps: vec![ChaseStep {
            label: String::from("步骤一"),
            targets: vec![ChannelTarget {
                address: shared_ch,
                value: 90,
                policy: ChannelMergePolicy::Ltp,
            }],
        }],
    };

    let mut engine = DmxTimecodeEngine::new(stack)?;
    engine.register_chase(chase)?;
    let snap_ok = engine.ingest_timecode(tc30(0, 0, 2, 0)?)?;
    engine.start_chase("冲突LTP追光")?;
    assert!(verify_snapshot_fingerprint(&snap_ok));

    let bad_rate =
        engine.ingest_timecode(SmpteTimecode::new(0, 0, 3, 0, TimecodeFrameRate::Fps25)?);
    assert!(matches!(
        bad_rate,
        Err(DmxCueSpecError::FrameRateMismatch { .. })
    ));

    let bad_reg = engine.ingest_timecode(tc30(0, 0, 1, 0)?);
    assert!(matches!(
        bad_reg,
        Err(DmxCueSpecError::TimecodeRegression {
            previous_ms: 2000,
            incoming_ms: 1000
        })
    ));

    let final_snap = engine.snapshot();
    assert_eq!(final_snap.rejected_timecode_count, 2);
    assert!(final_snap.conflict_channels.contains(&shared_ch));
    assert_eq!(final_snap.merged_frame.get(&shared_ch), Some(&90));
    assert!(verify_snapshot_fingerprint(&final_snap));
    assert_eq!(
        compute_fnv1a_64(final_snap.canonical_payload.as_bytes()),
        final_snap.fnv1a_64_fingerprint
    );
    assert!(final_snap.diagnostic_summary_zh.contains("域0通道5"));
    assert!(
        final_snap
            .diagnostic_summary_zh
            .contains("越界或倒退时间码拒绝2次")
    );
    assert!(final_snap.diagnostic_summary_zh.contains("Cue 1.0"));
    assert!(final_snap.diagnostic_summary_zh.contains("冲突LTP追光"));
    assert!(
        final_snap
            .diagnostic_summary_zh
            .contains(&format!("{:016x}", final_snap.fnv1a_64_fingerprint))
    );

    assert_eq!(
        engine.trigger_manual_cue(CueNumber::new(9, 9)),
        Err(DmxCueSpecError::CueNotFound {
            cue: CueNumber::new(9, 9)
        })
    );
    engine.trigger_manual_cue(CueNumber::new(1, 0))?;
    Ok(())
}

#[test]
fn test_error_messages_are_simplified_chinese_and_chase_errors() {
    let bad_chase = ChaseSpec {
        id: String::from(""),
        direction: ChaseDirection::Forward,
        timing: ChaseTimingMode::FixedStepMs {
            step_duration_ms: 0,
        },
        crossfade_permille: 1200,
        steps: vec![],
    };
    assert!(matches!(
        bad_chase.validate(),
        Err(DmxCueSpecError::EmptyChaseId)
    ));

    let errors = vec![
        DmxCueSpecError::EmptyStackId,
        DmxCueSpecError::InvalidUniverse { universe: 99 },
        DmxCueSpecError::InvalidChannel { channel: 0 },
        DmxCueSpecError::DuplicateChannel {
            address: DmxAddress {
                universe: 0,
                channel: 1,
            },
        },
        DmxCueSpecError::InvalidTimecode {
            reason: String::from("测试"),
        },
        DmxCueSpecError::FrameRateMismatch {
            required: TimecodeFrameRate::Fps30,
            actual: TimecodeFrameRate::Fps24,
        },
        DmxCueSpecError::TimecodeRegression {
            previous_ms: 2000,
            incoming_ms: 1000,
        },
        DmxCueSpecError::EmptyCueLabel,
        DmxCueSpecError::NonMonotonicCueNumber {
            previous: CueNumber::new(2, 0),
            incoming: CueNumber::new(1, 0),
        },
        DmxCueSpecError::NonMonotonicCueTimecode {
            previous_ms: 2000,
            incoming_ms: 1000,
        },
        DmxCueSpecError::AutoLinkTimeConflict {
            planned_auto_ms: 3000,
            trigger_ms: 2000,
        },
        DmxCueSpecError::EmptyCueStack,
        DmxCueSpecError::DanglingAutoLink {
            cue: CueNumber::new(1, 0),
        },
        DmxCueSpecError::CueNotFound {
            cue: CueNumber::new(1, 0),
        },
        DmxCueSpecError::InvalidMasterDimmer { permille: 1200 },
        DmxCueSpecError::EmptyChaseId,
        DmxCueSpecError::EmptyChaseStepLabel {
            id: String::from("c1"),
        },
        DmxCueSpecError::DuplicateChaseId {
            id: String::from("c1"),
        },
        DmxCueSpecError::ChaseNotFound {
            id: String::from("c1"),
        },
        DmxCueSpecError::EmptyChaseSteps {
            id: String::from("c1"),
        },
        DmxCueSpecError::InvalidChaseTiming {
            reason: String::from("步长为零"),
        },
        DmxCueSpecError::InvalidCrossfade { permille: 1200 },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
