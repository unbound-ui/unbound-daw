use super::*;
use std::collections::BTreeSet;

fn sample_port(port_id: &str, debounce_ms: u32, policy: DebouncePolicy) -> HardwarePortProfile {
    HardwarePortProfile {
        port_id: port_id.to_string(),
        device_name: format!("演出现场合成器-{port_id}"),
        min_switch_interval_ms: debounce_ms,
        cc_to_pc_gap_ms: 2,
        send_cc0_msb: true,
        send_cc32_lsb: true,
        deduplicate_identical_patch: true,
        debounce_policy: policy,
    }
}

fn sample_patch(
    port_id: &str,
    channel: u8,
    msb: Option<u8>,
    lsb: Option<u8>,
    pc: u8,
) -> PatchTarget {
    PatchTarget {
        port_id: port_id.to_string(),
        channel,
        bank_msb: msb,
        bank_lsb: lsb,
        program: pc,
        force_resend: false,
    }
}

fn sample_setlist() -> SetlistSpec {
    let sig_4_4 = TimeSignature {
        numerator: 4,
        denominator: 4,
    };
    let sig_3_4 = TimeSignature {
        numerator: 3,
        denominator: 4,
    };

    SetlistSpec {
        id: "tour-2027-night1".to_string(),
        title: "巡演首站现场曲目单".to_string(),
        songs: vec![
            SongSpec {
                id: "song-1".to_string(),
                title: "序曲启航".to_string(),
                key: MusicalKey::new(KeyRoot::C, KeyMode::Major),
                tempo_bpm_milli: 120_000,
                time_signature: sig_4_4,
                sections: vec![
                    SectionSpec {
                        id: "intro".to_string(),
                        name: "前奏".to_string(),
                        start_bar: 1,
                        length_bars: 4,
                        tempo_override_bpm_milli: None,
                        time_signature_override: None,
                        key_override: None,
                        cues: vec![
                            CueSpec {
                                id: "cue-pad".to_string(),
                                label: "铺底音色".to_string(),
                                bar_offset_in_section: 0,
                                beat_offset: 0,
                                boundary: QuantizeBoundary::Immediate,
                                pre_arm_lead_ms: 20,
                                spillover: SpilloverPolicy::default(),
                                patches: vec![sample_patch("keys-a", 1, Some(0), Some(1), 12)],
                            },
                            CueSpec {
                                id: "cue-lead".to_string(),
                                label: "主奏进入".to_string(),
                                bar_offset_in_section: 2,
                                beat_offset: 0,
                                boundary: QuantizeBoundary::NextBar,
                                pre_arm_lead_ms: 50,
                                spillover: SpilloverPolicy {
                                    enabled: true,
                                    timeout_ms: 800,
                                    send_sustain_off: true,
                                    send_all_notes_off: true,
                                },
                                patches: vec![
                                    sample_patch("keys-a", 1, Some(1), Some(4), 35),
                                    sample_patch("guitar-b", 3, Some(0), Some(0), 7),
                                ],
                            },
                        ],
                    },
                    SectionSpec {
                        id: "chorus".to_string(),
                        name: "副歌".to_string(),
                        start_bar: 5,
                        length_bars: 8,
                        tempo_override_bpm_milli: Some(128_000),
                        time_signature_override: None,
                        key_override: Some(MusicalKey::new(KeyRoot::G, KeyMode::Major)),
                        cues: vec![CueSpec {
                            id: "cue-chorus-full".to_string(),
                            label: "副歌全奏".to_string(),
                            bar_offset_in_section: 0,
                            beat_offset: 0,
                            boundary: QuantizeBoundary::EndOfSection,
                            pre_arm_lead_ms: 100,
                            spillover: SpilloverPolicy::default(),
                            patches: vec![sample_patch("keys-a", 1, Some(2), Some(8), 64)],
                        }],
                    },
                ],
            },
            SongSpec {
                id: "song-2".to_string(),
                title: "星夜圆舞".to_string(),
                key: MusicalKey::new(KeyRoot::A, KeyMode::Minor),
                tempo_bpm_milli: 90_000,
                time_signature: sig_3_4,
                sections: vec![SectionSpec {
                    id: "waltz-a".to_string(),
                    name: "圆舞主题".to_string(),
                    start_bar: 1,
                    length_bars: 8,
                    tempo_override_bpm_milli: None,
                    time_signature_override: None,
                    key_override: None,
                    cues: vec![CueSpec {
                        id: "cue-strings".to_string(),
                        label: "弦乐合奏".to_string(),
                        bar_offset_in_section: 0,
                        beat_offset: 0,
                        boundary: QuantizeBoundary::NextBeat,
                        pre_arm_lead_ms: 30,
                        spillover: SpilloverPolicy::default(),
                        patches: vec![sample_patch("keys-a", 1, Some(3), Some(2), 48)],
                    }],
                }],
            },
        ],
    }
}

#[test]
fn test_validation_errors_are_simplified_chinese() {
    let bad_channel = sample_patch("keys-a", 0, Some(0), Some(0), 10).validate();
    let Err(err_ch) = bad_channel else {
        assert!(false, "非法通道 0 必须报错");
        return;
    };
    assert!(err_ch.to_string().contains("MIDI 通道 0 非法"));

    let bad_channel_hi = sample_patch("keys-a", 17, Some(0), Some(0), 10).validate();
    let Err(err_ch_hi) = bad_channel_hi else {
        assert!(false, "非法通道 17 必须报错");
        return;
    };
    assert!(err_ch_hi.to_string().contains("合法范围为 1 至 16"));

    let bad_msb = sample_patch("keys-a", 1, Some(128), Some(0), 10).validate();
    let Err(err_msb) = bad_msb else {
        assert!(false, "非法 Bank MSB 128 必须报错");
        return;
    };
    assert!(err_msb.to_string().contains("Bank Select MSB（CC0）"));

    let bad_lsb = sample_patch("keys-a", 1, Some(0), Some(200), 10).validate();
    let Err(err_lsb) = bad_lsb else {
        assert!(false, "非法 Bank LSB 200 必须报错");
        return;
    };
    assert!(err_lsb.to_string().contains("Bank Select LSB（CC32）"));

    let bad_pc = sample_patch("keys-a", 1, Some(0), Some(0), 128).validate();
    let Err(err_pc) = bad_pc else {
        assert!(false, "非法音色号 128 必须报错");
        return;
    };
    assert!(err_pc.to_string().contains("Program Change 音色号 128"));

    let bad_sig = TimeSignature::new(4, 3);
    let Err(err_sig) = bad_sig else {
        assert!(false, "非法拍号 4/3 必须报错");
        return;
    };
    assert!(err_sig.to_string().contains("拍号 4/3 非法"));

    let bad_tempo = validate_tempo_bpm_milli(10_000);
    let Err(err_tempo) = bad_tempo else {
        assert!(false, "过低速度必须报错");
        return;
    };
    assert!(err_tempo.to_string().contains("速度值 10000"));
}

#[test]
fn test_setlist_navigation_jump_rewind_and_interlude() {
    let Ok(mut nav) = SetlistNavigator::new(sample_setlist()) else {
        assert!(false, "合法曲目单初始化不应失败");
        return;
    };

    assert_eq!(nav.mode(), NavigationMode::MainSetlist);
    assert_eq!(nav.current_song().id, "song-1");
    assert_eq!(nav.current_section().id, "intro");
    assert_eq!(nav.current_cue().map(|c| c.id.as_str()), Some("cue-pad"));
    assert_eq!(nav.current_song().key.display_label(), "C大调");

    let Ok(pos1) = nav.step_next() else {
        assert!(false, "步进到下一切换点不应失败");
        return;
    };
    assert_eq!(pos1.cue_index, Some(1));
    assert_eq!(nav.current_cue().map(|c| c.id.as_str()), Some("cue-lead"));

    let Ok(pos2) = nav.step_next() else {
        assert!(false, "步进到副歌段落不应失败");
        return;
    };
    assert_eq!(pos2.section_index, 1);
    assert_eq!(nav.current_song().effective_tempo_bpm_milli(1), 128_000);
    assert_eq!(nav.current_song().effective_key(1).display_label(), "G大调");

    let Ok(pos3) = nav.jump_to_song("song-2") else {
        assert!(false, "跳转到 song-2 不应失败");
        return;
    };
    assert_eq!(pos3.song_index, 1);
    assert_eq!(nav.current_song().title, "星夜圆舞");

    let interlude = SongSpec {
        id: "ad-hoc-encore".to_string(),
        title: "现场即兴安可".to_string(),
        key: MusicalKey::new(KeyRoot::D, KeyMode::Mixolydian),
        tempo_bpm_milli: 110_000,
        time_signature: TimeSignature {
            numerator: 4,
            denominator: 4,
        },
        sections: vec![SectionSpec {
            id: "jam".to_string(),
            name: "即兴段".to_string(),
            start_bar: 1,
            length_bars: 4,
            tempo_override_bpm_milli: None,
            time_signature_override: None,
            key_override: None,
            cues: vec![],
        }],
    };
    assert!(nav.start_interlude(interlude).is_ok());
    assert_eq!(nav.mode(), NavigationMode::AdHocInterlude);
    assert_eq!(nav.current_song().id, "ad-hoc-encore");

    let Ok(restored) = nav.return_from_interlude() else {
        assert!(false, "从临时插曲返回主曲目单不应失败");
        return;
    };
    assert_eq!(nav.mode(), NavigationMode::MainSetlist);
    assert_eq!(restored.song_index, 1);
    assert_eq!(nav.current_song().id, "song-2");

    let Ok(rewound) = nav.step_previous() else {
        assert!(false, "回退至历史位置不应失败");
        return;
    };
    assert_eq!(rewound.song_index, 0);
    assert_eq!(rewound.section_index, 1);
}

#[test]
fn test_midi_bank_select_sequence_deduplication_and_debounce() {
    let mut router = MidiBankProgramRouter::new();
    assert!(
        router
            .register_port(sample_port("keys-a", 40, DebouncePolicy::Defer))
            .is_ok()
    );
    assert!(
        router
            .register_port(sample_port("guitar-b", 60, DebouncePolicy::Reject))
            .is_ok()
    );

    let first_batch = vec![sample_patch("keys-a", 1, Some(2), Some(5), 42)];
    let Ok(out1) = router.plan_and_commit_patches(&first_batch, 1000) else {
        assert!(false, "首次派发音色切换不应失败");
        return;
    };
    assert_eq!(out1.applied_targets, 1);
    assert_eq!(out1.deduplicated_targets, 0);
    assert_eq!(out1.events.len(), 3);
    assert_eq!(out1.events[0].reason, MidiEventReason::BankSelectMsb);
    assert_eq!(out1.events[0].timestamp_ms, 1000);
    assert_eq!(out1.events[0].message.to_raw_bytes(), vec![0xB0, 0, 2]);
    assert_eq!(out1.events[1].reason, MidiEventReason::BankSelectLsb);
    assert_eq!(out1.events[1].timestamp_ms, 1002);
    assert_eq!(out1.events[1].message.to_raw_bytes(), vec![0xB0, 32, 5]);
    assert_eq!(out1.events[2].reason, MidiEventReason::ProgramChange);
    assert_eq!(out1.events[2].timestamp_ms, 1004);
    assert_eq!(out1.events[2].message.to_raw_bytes(), vec![0xC0, 42]);

    let Ok(out_dup) = router.plan_and_commit_patches(&first_batch, 1100) else {
        assert!(false, "重复音色去重不应失败");
        return;
    };
    assert_eq!(out_dup.applied_targets, 0);
    assert_eq!(out_dup.deduplicated_targets, 1);
    assert!(out_dup.events.is_empty());

    let second_batch = vec![sample_patch("keys-a", 1, Some(2), Some(6), 43)];
    let Ok(out_defer) = router.plan_and_commit_patches(&second_batch, 1020) else {
        assert!(false, "延迟防抖模式不应报错");
        return;
    };
    assert!(out_defer.deferred_ports.contains("keys-a"));
    assert_eq!(out_defer.events[0].timestamp_ms, 1044);

    let g1 = vec![sample_patch("guitar-b", 3, Some(0), Some(0), 1)];
    assert!(router.plan_and_commit_patches(&g1, 2000).is_ok());
    let g2 = vec![sample_patch("guitar-b", 3, Some(0), Some(0), 2)];
    let Err(debounce_err) = router.plan_and_commit_patches(&g2, 2030) else {
        assert!(false, "拒绝防抖模式在间隔不足时必须报错");
        return;
    };
    assert!(debounce_err.to_string().contains("硬件切换防抖保护"));
}

#[test]
fn test_quantize_boundaries_and_pre_arm_lead_time() {
    let sig = TimeSignature {
        numerator: 4,
        denominator: 4,
    };
    let section = SectionSpec {
        id: "verse".to_string(),
        name: "主歌".to_string(),
        start_bar: 1,
        length_bars: 4,
        tempo_override_bpm_milli: None,
        time_signature_override: None,
        key_override: None,
        cues: vec![],
    };
    let clock = TransportClockPosition {
        bar: 2,
        beat: 3,
        tick_in_beat: 240,
        ppq: 480,
        now_ms: 10_000,
    };

    let Ok(res_beat) = resolve_quantize_boundary(
        clock,
        &section,
        120_000,
        sig,
        QuantizeBoundary::NextBeat,
        100,
    ) else {
        assert!(false, "NextBeat 量化计算不应失败");
        return;
    };
    assert_eq!(res_beat.target_bar, 2);
    assert_eq!(res_beat.target_beat, 4);
    assert_eq!(res_beat.boundary_ms, 10_250);
    assert_eq!(res_beat.pre_arm_dispatch_ms, 10_150);
    assert!(!res_beat.pre_arm_clamped);

    let Ok(res_bar) =
        resolve_quantize_boundary(clock, &section, 120_000, sig, QuantizeBoundary::NextBar, 50)
    else {
        assert!(false, "NextBar 量化计算不应失败");
        return;
    };
    assert_eq!(res_bar.target_bar, 3);
    assert_eq!(res_bar.target_beat, 1);
    assert_eq!(res_bar.boundary_ms, 10_750);
    assert_eq!(res_bar.pre_arm_dispatch_ms, 10_700);

    let Ok(res_end) = resolve_quantize_boundary(
        clock,
        &section,
        120_000,
        sig,
        QuantizeBoundary::EndOfSection,
        100,
    ) else {
        assert!(false, "EndOfSection 量化计算不应失败");
        return;
    };
    assert_eq!(res_end.target_bar, 5);
    assert_eq!(res_end.target_beat, 1);
    assert_eq!(res_end.boundary_ms, 14_750);
    assert_eq!(res_end.pre_arm_dispatch_ms, 14_650);

    let Ok(res_clamped) = resolve_quantize_boundary(
        clock,
        &section,
        120_000,
        sig,
        QuantizeBoundary::NextBeat,
        500,
    ) else {
        assert!(false, "预加载提前量裁剪不应失败");
        return;
    };
    assert_eq!(res_clamped.pre_arm_dispatch_ms, 10_000);
    assert!(res_clamped.pre_arm_clamped);
}

#[test]
fn test_live_engine_pre_arm_queue_and_spillover_reclaim() {
    let ports = vec![
        sample_port("keys-a", 30, DebouncePolicy::Defer),
        sample_port("guitar-b", 30, DebouncePolicy::Defer),
    ];
    let Ok(mut engine) = LiveSetlistEngine::new(sample_setlist(), ports) else {
        assert!(false, "演出现场引擎初始化不应失败");
        return;
    };

    let empty_sustain = BTreeSet::new();
    let clock_start = TransportClockPosition {
        bar: 1,
        beat: 1,
        tick_in_beat: 0,
        ppq: 480,
        now_ms: 1000,
    };
    let Ok(t1) =
        engine.arm_cue_transition("song-1", "intro", "cue-pad", clock_start, &empty_sustain)
    else {
        assert!(false, "首次预加载 cue-pad 不应失败");
        return;
    };
    assert_eq!(t1.resolution.boundary_ms, 1000);
    let ev1 = engine.poll_events(1010);
    assert_eq!(ev1.len(), 3);
    assert!(engine.pending_transition().is_none());

    let mut held = BTreeSet::new();
    held.insert(("keys-a".to_string(), 1u8));
    let clock_mid = TransportClockPosition {
        bar: 2,
        beat: 4,
        tick_in_beat: 0,
        ppq: 480,
        now_ms: 4000,
    };
    let Ok(t2) = engine.arm_cue_transition("song-1", "intro", "cue-lead", clock_mid, &held) else {
        assert!(false, "预加载 cue-lead 不应失败");
        return;
    };
    assert_eq!(t2.resolution.target_bar, 3);
    assert_eq!(t2.resolution.boundary_ms, 4500);
    assert_eq!(t2.resolution.pre_arm_dispatch_ms, 4450);
    assert_eq!(engine.spillover().active_slots().len(), 1);

    let early = engine.poll_events(4440);
    assert!(early.is_empty());

    let pre_arm_fired = engine.poll_events(4460);
    assert_eq!(pre_arm_fired.len(), 6);
    assert!(engine.pending_transition().is_some());

    let at_boundary = engine.poll_events(4500);
    assert!(at_boundary.is_empty());
    assert!(engine.pending_transition().is_none());
    assert_eq!(
        engine.navigator().current_cue().map(|c| c.id.as_str()),
        Some("cue-lead")
    );
    assert_eq!(engine.spillover().active_slots().len(), 1);

    let after_timeout = engine.poll_events(5300);
    assert_eq!(after_timeout.len(), 2);
    assert_eq!(
        after_timeout[0].reason,
        MidiEventReason::SpilloverSustainOff
    );
    assert_eq!(after_timeout[0].message.to_raw_bytes(), vec![0xB0, 64, 0]);
    assert_eq!(
        after_timeout[1].reason,
        MidiEventReason::SpilloverAllNotesOff
    );
    assert_eq!(after_timeout[1].message.to_raw_bytes(), vec![0xB0, 123, 0]);
    assert!(engine.spillover().active_slots().is_empty());
}

#[test]
fn test_cancel_pending_transition_clears_queue() {
    let ports = vec![
        sample_port("keys-a", 30, DebouncePolicy::Defer),
        sample_port("guitar-b", 30, DebouncePolicy::Defer),
    ];
    let Ok(mut engine) = LiveSetlistEngine::new(sample_setlist(), ports) else {
        assert!(false, "初始化引擎不应失败");
        return;
    };
    let held = BTreeSet::new();
    let clock = TransportClockPosition {
        bar: 1,
        beat: 2,
        tick_in_beat: 0,
        ppq: 480,
        now_ms: 2000,
    };
    assert!(
        engine
            .arm_cue_transition("song-1", "intro", "cue-lead", clock, &held)
            .is_ok()
    );
    assert!(engine.cancel_pending_transition().is_ok());
    assert!(engine.pending_transition().is_none());
    assert!(engine.poll_events(10_000).is_empty());
    assert!(engine.cancel_pending_transition().is_err());
}
