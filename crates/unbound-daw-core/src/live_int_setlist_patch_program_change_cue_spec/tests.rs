use super::{
    JumpGuardOutcome, JumpProtectionPolicy, JumpRequest, MidiMessageKind, PatchAddress,
    PatchCueEntry, PatchCueError, PatchCueTarget, PreloadSlotState, SetlistPatchCueEngine,
};

fn sample_cue(
    cue_id: &str,
    song_id: &str,
    section_id: Option<&str>,
    channel: u8,
    bank_msb: u8,
    bank_lsb: u8,
    program: u8,
    tail_remain_ms: u32,
    emergency_protected: bool,
) -> Result<PatchCueEntry, PatchCueError> {
    Ok(PatchCueEntry {
        cue_id: cue_id.to_owned(),
        target: PatchCueTarget {
            song_id: song_id.to_owned(),
            section_id: section_id.map(str::to_owned),
            target_name: format!("音色-{cue_id}"),
        },
        address: PatchAddress::from_raw(channel, bank_msb, bank_lsb, program)?,
        preload_lead_ms: 500,
        tail_remain_ms,
        emergency_protected,
        priority: 100,
    })
}

fn new_default_engine() -> Result<SetlistPatchCueEngine, String> {
    SetlistPatchCueEngine::new(JumpProtectionPolicy::default(), 4).map_err(|e| e.to_string())
}

#[test]
fn midi_bank_select_and_program_change_wire_bytes() -> Result<(), String> {
    let addr = PatchAddress::from_raw(2, 63, 4, 19).map_err(|e| e.to_string())?;
    let msgs = addr.to_midi_messages();
    assert_eq!(msgs[0].channel, 2);
    assert_eq!(
        msgs[0].kind,
        MidiMessageKind::ControlChange {
            controller: 0,
            value: 63
        }
    );
    assert_eq!(
        msgs[1].kind,
        MidiMessageKind::ControlChange {
            controller: 32,
            value: 4
        }
    );
    assert_eq!(msgs[2].kind, MidiMessageKind::ProgramChange { program: 19 });
    assert_eq!(
        msgs[0].to_bytes().map_err(|e| e.to_string())?,
        vec![0xB1, 0, 63]
    );
    assert_eq!(
        msgs[1].to_bytes().map_err(|e| e.to_string())?,
        vec![0xB1, 32, 4]
    );
    assert_eq!(
        msgs[2].to_bytes().map_err(|e| e.to_string())?,
        vec![0xC1, 19]
    );
    Ok(())
}

#[test]
fn invalid_midi_ranges_return_chinese_errors() {
    let ch_err = PatchAddress::from_raw(0, 0, 0, 0).err();
    assert!(ch_err.is_some());
    if let Some(err) = ch_err {
        assert!(err.to_string().contains("MIDI 通道无效"));
    }
    let data_err = PatchAddress::from_raw(1, 128, 0, 0).err();
    assert!(data_err.is_some());
    if let Some(err) = data_err {
        assert!(err.to_string().contains("超出范围"));
    }
}

#[test]
fn preload_lifecycle_and_slot_activation() -> Result<(), String> {
    let mut engine = new_default_engine()?;
    let c1 = sample_cue("cue-a", "song-1", Some("verse"), 1, 0, 1, 10, 1200, false)
        .map_err(|e| e.to_string())?;
    let c2 = sample_cue("cue-b", "song-1", Some("chorus"), 1, 0, 2, 24, 1500, false)
        .map_err(|e| e.to_string())?;
    engine.register_cue(c1).map_err(|e| e.to_string())?;
    engine.register_cue(c2).map_err(|e| e.to_string())?;
    assert_eq!(
        engine.registered_cue_ids(),
        vec!["cue-a".to_owned(), "cue-b".to_owned()]
    );

    engine
        .begin_preload(0, "cue-a")
        .map_err(|e| e.to_string())?;
    engine
        .update_preload_progress(0, 450)
        .map_err(|e| e.to_string())?;
    assert_eq!(
        engine.slots()[0].state,
        PreloadSlotState::Preloading {
            cue_id: "cue-a".to_owned(),
            progress_permille: 450
        }
    );
    engine
        .update_preload_progress(0, 1000)
        .map_err(|e| e.to_string())?;
    assert_eq!(
        engine.slots()[0].state,
        PreloadSlotState::Ready {
            cue_id: "cue-a".to_owned()
        }
    );

    let rec = engine.activate_slot(0, true).map_err(|e| e.to_string())?;
    assert_eq!(rec.cue_id, "cue-a");
    assert_eq!(rec.messages.len(), 3);
    assert_eq!(engine.active_cue_id(), Some("cue-a"));
    assert!(engine.last_dispatched_address(1).is_some());

    engine
        .begin_preload(1, "cue-b")
        .map_err(|e| e.to_string())?;
    engine
        .update_preload_progress(1, 1000)
        .map_err(|e| e.to_string())?;
    let _ = engine.activate_slot(1, true).map_err(|e| e.to_string())?;
    assert!(matches!(
        engine.slots()[0].state,
        PreloadSlotState::Cooldown { .. }
    ));
    assert!(matches!(
        engine.slots()[1].state,
        PreloadSlotState::Active { .. }
    ));
    engine.advance_time(300);
    assert_eq!(engine.slots()[0].state, PreloadSlotState::Empty);
    Ok(())
}

#[test]
fn preload_failure_and_guard_errors() -> Result<(), String> {
    let mut engine = new_default_engine()?;
    let c1 = sample_cue("cue-fail", "song-x", None, 3, 0, 0, 5, 500, false)
        .map_err(|e| e.to_string())?;
    engine.register_cue(c1).map_err(|e| e.to_string())?;
    engine
        .begin_preload(2, "cue-fail")
        .map_err(|e| e.to_string())?;
    engine
        .fail_preload(2, "音色文件读取失败")
        .map_err(|e| e.to_string())?;
    assert_eq!(
        engine.slots()[2].state,
        PreloadSlotState::Failed {
            cue_id: "cue-fail".to_owned(),
            reason: "音色文件读取失败".to_owned()
        }
    );
    let err = engine.activate_slot(2, true).err();
    assert!(matches!(
        err,
        Some(PatchCueError::PreloadNotReady { slot_index: 2 })
    ));
    Ok(())
}

#[test]
fn patch_remain_preserves_sustained_tails_across_switch() -> Result<(), String> {
    let mut engine = new_default_engine()?;
    let pad = sample_cue("pad", "song-1", Some("intro"), 1, 1, 0, 88, 2000, false)
        .map_err(|e| e.to_string())?;
    let lead = sample_cue("lead", "song-1", Some("solo"), 1, 2, 0, 80, 400, false)
        .map_err(|e| e.to_string())?;
    engine.register_cue(pad).map_err(|e| e.to_string())?;
    engine.register_cue(lead).map_err(|e| e.to_string())?;

    let _ = engine
        .switch_to_cue("pad", true)
        .map_err(|e| e.to_string())?;
    engine
        .set_sustain_pedal(1, true)
        .map_err(|e| e.to_string())?;
    let v1 = engine
        .trigger_note_on(1, 60, 500)
        .map_err(|e| e.to_string())?;
    let removed = engine.release_note(1, 60).map_err(|e| e.to_string())?;
    assert_eq!(removed, 0);

    let rec = engine
        .switch_to_cue("lead", true)
        .map_err(|e| e.to_string())?;
    assert_eq!(rec.retained_tail_count, 1);
    let voice = engine
        .active_tails()
        .get(&v1)
        .ok_or_else(|| "延音尾音丢失".to_owned())?;
    assert_eq!(voice.source_cue_id, "pad");
    assert_eq!(voice.remaining_tail_ms, 2000);

    engine.advance_time(5000);
    assert_eq!(engine.active_tails().len(), 1);
    engine
        .set_sustain_pedal(1, false)
        .map_err(|e| e.to_string())?;
    engine.advance_time(1999);
    assert_eq!(engine.active_tails().len(), 1);
    engine.advance_time(1);
    assert!(engine.active_tails().is_empty());
    Ok(())
}

#[test]
fn voice_pool_steals_oldest_when_full() -> Result<(), String> {
    let policy = JumpProtectionPolicy {
        max_retained_tails: 2,
        ..JumpProtectionPolicy::default()
    };
    let mut engine = SetlistPatchCueEngine::new(policy, 2).map_err(|e| e.to_string())?;
    let _ = engine
        .trigger_note_on(1, 60, 1000)
        .map_err(|e| e.to_string())?;
    let _ = engine
        .trigger_note_on(1, 64, 1000)
        .map_err(|e| e.to_string())?;
    let _ = engine
        .trigger_note_on(1, 67, 1000)
        .map_err(|e| e.to_string())?;
    assert_eq!(engine.active_tails().len(), 2);
    assert_eq!(engine.stolen_tail_count(), 1);
    Ok(())
}

#[test]
fn emergency_jump_protection_cooldown_and_override() -> Result<(), String> {
    let mut engine = new_default_engine()?;
    let safe = sample_cue("safe", "song-1", Some("outro"), 1, 0, 0, 1, 800, false)
        .map_err(|e| e.to_string())?;
    let guarded = sample_cue("guarded", "song-2", Some("climax"), 1, 0, 0, 42, 1200, true)
        .map_err(|e| e.to_string())?;
    engine.register_cue(safe).map_err(|e| e.to_string())?;
    engine.register_cue(guarded).map_err(|e| e.to_string())?;

    let _ = engine
        .switch_to_cue("safe", true)
        .map_err(|e| e.to_string())?;

    let blocked = engine
        .evaluate_jump_guard(&JumpRequest {
            target_cue_id: "guarded".to_owned(),
            force_override: false,
            preserve_tails: true,
            operator_confirmed: false,
        })
        .map_err(|e| e.to_string())?;
    assert!(matches!(
        blocked,
        JumpGuardOutcome::BlockedRequiresConfirmation { .. }
    ));

    let confirmed = engine
        .request_emergency_jump(JumpRequest {
            target_cue_id: "guarded".to_owned(),
            force_override: false,
            preserve_tails: true,
            operator_confirmed: true,
        })
        .map_err(|e| e.to_string())?;
    assert!(confirmed.was_emergency_jump);
    assert_eq!(engine.emergency_audits().len(), 1);

    let cooldown = engine
        .evaluate_jump_guard(&JumpRequest {
            target_cue_id: "safe".to_owned(),
            force_override: false,
            preserve_tails: true,
            operator_confirmed: true,
        })
        .map_err(|e| e.to_string())?;
    assert!(matches!(
        cooldown,
        JumpGuardOutcome::BlockedByCooldown { remaining_ms: 250 }
    ));

    let forced = engine
        .request_emergency_jump(JumpRequest {
            target_cue_id: "safe".to_owned(),
            force_override: true,
            preserve_tails: false,
            operator_confirmed: false,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(forced.cue_id, "safe");
    assert_eq!(forced.retained_tail_count, 0);
    assert_eq!(engine.emergency_audits().len(), 2);

    let summary = engine.export_summary();
    assert_eq!(summary.registered_cue_count, 2);
    assert_eq!(summary.active_cue_id.as_deref(), Some("safe"));
    assert_eq!(summary.emergency_jump_count, 2);
    assert_eq!(summary.total_dispatches, 3);
    assert!(!engine.dispatch_history().is_empty());
    assert!(engine.get_cue("safe").is_some());
    Ok(())
}
