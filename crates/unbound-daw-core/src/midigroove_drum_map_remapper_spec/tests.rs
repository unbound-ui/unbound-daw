use super::{
    ChannelForwardRule, ChokeMode, DrumMapRemapper, DrumMapStandard, MidiNoteEvent,
    NoteMappingRule, NoteOffReason, RemapAction, RemapError, UnmappedPolicy, build_custom_profile,
    build_gm_drum_profile, build_xg_drum_profile,
};

#[test]
fn gm_and_xg_profiles_validate_and_export_choke_groups() {
    let gm = build_gm_drum_profile();
    assert_eq!(gm.standard, DrumMapStandard::Gm);
    let gm_remapper = DrumMapRemapper::new(gm);
    assert!(gm_remapper.is_ok());

    let xg = build_xg_drum_profile();
    assert_eq!(xg.standard, DrumMapStandard::Xg);
    let xg_remapper = DrumMapRemapper::new(xg);
    assert!(xg_remapper.is_ok());

    if let Ok(remapper) = xg_remapper {
        let groups = remapper.export_choke_groups();
        let hh = groups.get(&1);
        assert!(hh.is_some());
        if let Some(set) = hh {
            assert!(set.contains(&42));
            assert!(set.contains(&44));
            assert!(set.contains(&46));
        }
        let triangle = groups.get(&5);
        assert!(triangle.is_some());
        if let Some(set) = triangle {
            assert!(set.contains(&80));
            assert!(set.contains(&81));
        }
        let surdo = groups.get(&6);
        assert!(surdo.is_some());
        if let Some(set) = surdo {
            assert!(set.contains(&86));
            assert!(set.contains(&87));
        }
    }
}

#[test]
fn choke_group_cuts_open_hihat_on_closed_hihat() {
    let mut remapper = match DrumMapRemapper::new(build_gm_drum_profile()) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    let open_evt = MidiNoteEvent {
        channel: 9,
        note: 46,
        velocity: 110,
        tick: 0,
        is_note_on: true,
    };
    let closed_evt = MidiNoteEvent {
        channel: 9,
        note: 42,
        velocity: 95,
        tick: 120,
        is_note_on: true,
    };

    let first = remapper.process_event(open_evt);
    assert!(first.is_ok());
    assert_eq!(remapper.active_voice_count(), 1);
    assert_eq!(remapper.active_in_choke_group(1), vec![(9, 46)]);

    let second = remapper.process_event(closed_evt);
    assert!(second.is_ok());
    if let Ok(actions) = second {
        assert_eq!(
            actions,
            vec![
                RemapAction::Choked {
                    channel: 9,
                    note: 46,
                    tick: 120,
                    choke_group: 1,
                    triggered_by: 42,
                    mode: ChokeMode::HardCut,
                },
                RemapAction::NoteOff {
                    channel: 9,
                    note: 46,
                    tick: 120,
                    reason: NoteOffReason::ChokeCut,
                },
                RemapAction::NoteOn {
                    channel: 9,
                    note: 42,
                    velocity: 95,
                    tick: 120,
                    source_note: 42,
                    choke_group: Some(1),
                },
            ]
        );
    }

    assert_eq!(remapper.active_voice_count(), 1);
    assert_eq!(remapper.active_in_choke_group(1), vec![(9, 42)]);
    assert_eq!(remapper.stats().choke_cuts, 1);
}

#[test]
fn custom_remap_velocity_scaling_and_channel_forward() {
    let profile = match build_custom_profile("自定义鼓组", 9, UnmappedPolicy::Drop) {
        Ok(p) => p,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let mut remapper = match DrumMapRemapper::new(profile) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    let forward_res = remapper.set_channel_forward(ChannelForwardRule {
        source_channel: 0,
        target_channel: 9,
        preserve_non_drum: false,
        active: true,
    });
    assert!(forward_res.is_ok());

    let mut rule = NoteMappingRule::simple(60, 36, "中音转底鼓");
    rule.velocity_scale_bps = 12_500;
    rule.velocity_offset = -5;
    assert!(remapper.set_rule(rule).is_ok());

    let actions = remapper.process_batch(&[
        MidiNoteEvent {
            channel: 0,
            note: 60,
            velocity: 80,
            tick: 10,
            is_note_on: true,
        },
        MidiNoteEvent {
            channel: 0,
            note: 65,
            velocity: 100,
            tick: 20,
            is_note_on: true,
        },
        MidiNoteEvent {
            channel: 0,
            note: 60,
            velocity: 0,
            tick: 50,
            is_note_on: true,
        },
    ]);
    assert!(actions.is_ok());
    if let Ok(list) = actions {
        assert_eq!(
            list,
            vec![
                RemapAction::NoteOn {
                    channel: 9,
                    note: 36,
                    velocity: 95,
                    tick: 10,
                    source_note: 60,
                    choke_group: None,
                },
                RemapAction::NoteOff {
                    channel: 9,
                    note: 36,
                    tick: 50,
                    reason: NoteOffReason::SourceOff,
                },
            ]
        );
    }

    assert_eq!(remapper.stats().channel_forwards, 2);
    assert_eq!(remapper.stats().notes_dropped, 1);
    assert_eq!(remapper.active_voice_count(), 0);
}

#[test]
fn rule_output_channel_overrides_forward_and_mute_skips_note() {
    let profile = match build_custom_profile("覆写通道鼓组", 9, UnmappedPolicy::RemapTo(38)) {
        Ok(p) => p,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let mut remapper = match DrumMapRemapper::new(profile) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    assert!(
        remapper
            .set_channel_forward(ChannelForwardRule {
                source_channel: 0,
                target_channel: 9,
                preserve_non_drum: false,
                active: true,
            })
            .is_ok()
    );

    let mut override_rule = NoteMappingRule::simple(40, 49, "电军鼓转吊镲");
    override_rule.output_channel = Some(10);
    assert!(remapper.set_rule(override_rule).is_ok());

    let mut muted_rule = NoteMappingRule::simple(41, 41, "静音通鼓");
    muted_rule.muted = true;
    assert!(remapper.set_rule(muted_rule).is_ok());

    let out_override = remapper.process_event(MidiNoteEvent {
        channel: 0,
        note: 40,
        velocity: 100,
        tick: 0,
        is_note_on: true,
    });
    assert_eq!(
        out_override,
        Ok(vec![RemapAction::NoteOn {
            channel: 10,
            note: 49,
            velocity: 100,
            tick: 0,
            source_note: 40,
            choke_group: None,
        }])
    );

    let out_muted = remapper.process_event(MidiNoteEvent {
        channel: 0,
        note: 41,
        velocity: 100,
        tick: 5,
        is_note_on: true,
    });
    assert_eq!(out_muted, Ok(Vec::new()));
    assert_eq!(remapper.stats().notes_muted, 1);

    let out_fallback = remapper.process_event(MidiNoteEvent {
        channel: 0,
        note: 99,
        velocity: 64,
        tick: 10,
        is_note_on: true,
    });
    assert_eq!(
        out_fallback,
        Ok(vec![RemapAction::NoteOn {
            channel: 9,
            note: 38,
            velocity: 64,
            tick: 10,
            source_note: 99,
            choke_group: None,
        }])
    );
}

#[test]
fn panic_clears_all_active_voices_and_choke_groups() {
    let mut remapper = match DrumMapRemapper::new(build_gm_drum_profile()) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    assert!(
        remapper
            .process_event(MidiNoteEvent {
                channel: 9,
                note: 36,
                velocity: 100,
                tick: 0,
                is_note_on: true,
            })
            .is_ok()
    );
    assert!(
        remapper
            .process_event(MidiNoteEvent {
                channel: 9,
                note: 46,
                velocity: 90,
                tick: 10,
                is_note_on: true,
            })
            .is_ok()
    );
    assert_eq!(remapper.active_voice_count(), 2);

    let panic_actions = remapper.panic_all_notes_off(200);
    assert_eq!(panic_actions.len(), 2);
    assert_eq!(remapper.active_voice_count(), 0);
    assert!(remapper.active_in_choke_group(1).is_empty());
    assert!(panic_actions.iter().all(|action| matches!(
        action,
        RemapAction::NoteOff {
            reason: NoteOffReason::ManualPanic,
            tick: 200,
            ..
        }
    )));
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let mut remapper = match DrumMapRemapper::new(build_gm_drum_profile()) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    let bad_ch = remapper.process_event(MidiNoteEvent {
        channel: 16,
        note: 36,
        velocity: 100,
        tick: 0,
        is_note_on: true,
    });
    assert_eq!(bad_ch, Err(RemapError::InvalidChannel(16)));
    if let Err(err) = bad_ch {
        assert!(err.to_string().contains("通道索引无效"));
    }

    let bad_note = remapper.process_event(MidiNoteEvent {
        channel: 9,
        note: 128,
        velocity: 100,
        tick: 0,
        is_note_on: true,
    });
    assert_eq!(bad_note, Err(RemapError::InvalidNote(128)));
    if let Err(err) = bad_note {
        assert!(err.to_string().contains("音高值无效"));
    }

    let bad_vel = remapper.process_event(MidiNoteEvent {
        channel: 9,
        note: 36,
        velocity: 128,
        tick: 0,
        is_note_on: true,
    });
    assert_eq!(bad_vel, Err(RemapError::InvalidVelocity(128)));
    if let Err(err) = bad_vel {
        assert!(err.to_string().contains("力度值无效"));
    }

    let bad_group = remapper.set_rule(NoteMappingRule::with_choke(
        55,
        55,
        "无效止音组",
        0,
        ChokeMode::HardCut,
    ));
    assert_eq!(bad_group, Err(RemapError::InvalidChokeGroup(0)));
    if let Err(err) = bad_group {
        assert!(err.to_string().contains("止音组编号无效"));
    }

    let empty_name = build_custom_profile("   ", 9, UnmappedPolicy::PassThrough);
    assert_eq!(empty_name, Err(RemapError::EmptyRuleName));
    if let Err(err) = empty_name {
        assert!(err.to_string().contains("不能为空"));
    }

    let note_map = remapper.export_note_map();
    assert_eq!(note_map.get(&36), Some(&36));
    assert!(remapper.remove_rule(36).is_some());
    assert!(!remapper.export_note_map().contains_key(&36));
}
