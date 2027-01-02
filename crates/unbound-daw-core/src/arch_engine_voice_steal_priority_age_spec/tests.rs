use super::{
    ChannelId, NoteNumber, ProtectionMode, StealFadeCurve, StealStrategy, VoiceAllocator,
    VoiceGroupId, VoiceRequest, VoiceRole, VoiceStage, VoiceStealError, ambient_pad_policy,
    compute_fade_gain, live_low_latency_policy, percussion_tight_policy, studio_balanced_policy,
};

fn make_req(
    channel: u8,
    note: u8,
    velocity: u8,
    role: VoiceRole,
    priority_bias: i32,
) -> VoiceRequest {
    VoiceRequest {
        channel: ChannelId(channel),
        note: NoteNumber(note),
        velocity,
        role,
        group: VoiceGroupId(1),
        priority_bias,
        sustain_pedal: false,
        pan_abs: 0.25,
        protection: ProtectionMode::None,
    }
}

#[test]
fn presets_validate_and_convert_clock_units() {
    let p1 = studio_balanced_policy(48_000);
    let p2 = live_low_latency_policy(44_100);
    let p3 = ambient_pad_policy(96_000);
    let p4 = percussion_tight_policy(48_000);
    assert!(p1.is_ok());
    assert!(p2.is_ok());
    assert!(p3.is_ok());
    assert!(p4.is_ok());
    if let Ok(pol) = p1 {
        assert_eq!(pol.frames_to_micros(48_000), 1_000_000);
        assert_eq!(pol.frames_for_ms(10), 480);
    }
    let bad = studio_balanced_policy(1000);
    assert!(matches!(bad, Err(VoiceStealError::InvalidSampleRate(1000))));
    if let Err(err) = bad {
        assert!(err.message_zh().contains("无效的采样率"));
    }
}

#[test]
fn fade_curves_are_monotonic_and_bounded() {
    let curves = [
        StealFadeCurve::Linear,
        StealFadeCurve::EqualPower,
        StealFadeCurve::Exponential,
        StealFadeCurve::RaisedCosine,
    ];
    for curve in curves {
        let g0 = compute_fade_gain(curve, 0.0).ok();
        let g5 = compute_fade_gain(curve, 0.5).ok();
        let g1 = compute_fade_gain(curve, 1.0).ok();
        assert!(g0.is_some() && g5.is_some() && g1.is_some());
        if let (Some(a), Some(b), Some(c)) = (g0, g5, g1) {
            assert!((a - 1.0).abs() < 1e-9);
            assert!(c.abs() < 1e-9);
            assert!(a >= b && b >= c);
        }
    }
    let invalid = compute_fade_gain(StealFadeCurve::Linear, 1.5);
    assert!(invalid.is_err());
    if let Err(err) = invalid {
        assert!(err.message_zh().contains("淡出进度"));
    }
}

#[test]
fn steals_release_stage_and_low_priority_voice_first() {
    let Ok(mut pol) = studio_balanced_policy(48_000) else {
        assert!(false, "策略初始化失败");
        return;
    };
    pol.max_polyphony = 3;
    pol.reserved_high_priority_slots = 1;
    pol.steal_strategy = StealStrategy::LowestPriorityWeighted;
    let Ok(mut alloc) = VoiceAllocator::new(pol) else {
        assert!(false, "分配器初始化失败");
        return;
    };

    let v_lead = alloc
        .allocate_voice(make_req(0, 60, 110, VoiceRole::Lead, 0))
        .ok();
    let v_pad = alloc
        .allocate_voice(make_req(0, 64, 70, VoiceRole::Pad, 0))
        .ok();
    let _ = alloc.advance_frames(4_800);
    let _ = alloc
        .allocate_voice(make_req(0, 67, 100, VoiceRole::Vocal, 0))
        .ok();
    if let Some(pad_out) = &v_pad {
        assert!(alloc.trigger_release(pad_out.assigned_voice_id).is_ok());
        assert!(
            alloc
                .update_energy(pad_out.assigned_voice_id, -48.0)
                .is_ok()
        );
    }
    let _ = alloc.advance_frames(4_800);
    let newcomer = alloc.allocate_voice(make_req(0, 72, 120, VoiceRole::Vocal, 50));
    assert!(newcomer.is_ok());
    if let (Ok(out), Some(pad_out), Some(lead_out)) = (newcomer, v_pad, v_lead) {
        assert_eq!(out.stolen_voice_id, Some(pad_out.assigned_voice_id));
        assert!(out.used_reserved_slot);
        let pad_state = alloc.voice(pad_out.assigned_voice_id);
        assert_eq!(
            pad_state.map(|v| v.stage),
            Some(VoiceStage::StealingFadeOut)
        );
        let lead_state = alloc.voice(lead_out.assigned_voice_id);
        assert_eq!(lead_state.map(|v| v.stage), Some(VoiceStage::Attack));
    }
    assert_eq!(alloc.steal_history().len(), 1);
}

#[test]
fn hard_lock_and_reserved_slot_block_low_priority_steal() {
    let Ok(mut pol) = studio_balanced_policy(48_000) else {
        assert!(false, "策略初始化失败");
        return;
    };
    pol.max_polyphony = 2;
    pol.reserved_high_priority_slots = 1;
    let Ok(mut alloc) = VoiceAllocator::new(pol) else {
        assert!(false, "分配器初始化失败");
        return;
    };

    let v1 = alloc
        .allocate_voice(make_req(0, 60, 100, VoiceRole::Pad, 0))
        .ok();
    if let Some(out) = v1 {
        assert!(
            alloc
                .set_protection(out.assigned_voice_id, ProtectionMode::HardLock)
                .is_ok()
        );
    }
    let blocked = alloc.allocate_voice(make_req(0, 62, 40, VoiceRole::SubLayer, 0));
    assert!(matches!(
        blocked,
        Err(VoiceStealError::ReservedSlotBlocked { .. })
    ));

    let v2 = alloc
        .allocate_voice(make_req(0, 64, 120, VoiceRole::Lead, 0))
        .ok();
    if let Some(out) = v2 {
        assert!(
            alloc
                .set_protection(out.assigned_voice_id, ProtectionMode::HardLock)
                .is_ok()
        );
    }
    let _ = alloc.advance_frames(4_800);
    let no_victim = alloc.allocate_voice(make_req(0, 67, 120, VoiceRole::Vocal, 100));
    assert!(matches!(
        no_victim,
        Err(VoiceStealError::NoStealableVoiceAvailable { .. })
    ));
}

#[test]
fn same_note_retrigger_limit_and_fade_completion() {
    let Ok(mut pol) = percussion_tight_policy(48_000) else {
        assert!(false, "策略初始化失败");
        return;
    };
    pol.max_polyphony = 8;
    pol.same_note_retrigger_limit = 1;
    let fade_frames = pol.steal_fade_frames;
    let Ok(mut alloc) = VoiceAllocator::new(pol) else {
        assert!(false, "分配器初始化失败");
        return;
    };

    let first = alloc.allocate_voice(make_req(9, 36, 110, VoiceRole::Percussion, 0));
    assert!(first.is_ok());
    let first_id = first.ok().map(|o| o.assigned_voice_id);
    let _ = alloc.advance_frames(1_000);
    let second = alloc.allocate_voice(make_req(9, 36, 115, VoiceRole::Percussion, 0));
    assert!(second.is_ok());
    if let (Ok(out), Some(fid)) = (second, first_id) {
        assert!(out.retriggered_same_note);
        assert_eq!(out.stolen_voice_id, Some(fid));
        let reclaimed = alloc.advance_frames(fade_frames);
        assert!(reclaimed.is_ok());
        if let Ok(list) = reclaimed {
            assert!(list.contains(&fid));
        }
        assert_eq!(alloc.voice(fid).map(|v| v.stage), Some(VoiceStage::Idle));
    }
}

#[test]
fn age_expiration_reclaims_voices_and_integrity_report_is_deterministic() {
    let Ok(mut pol) = live_low_latency_policy(48_000) else {
        assert!(false, "策略初始化失败");
        return;
    };
    pol.max_voice_age_frames = 48_000;
    let Ok(mut alloc) = VoiceAllocator::new(pol) else {
        assert!(false, "分配器初始化失败");
        return;
    };
    let v1 = alloc
        .allocate_voice(make_req(1, 55, 90, VoiceRole::Chord, 0))
        .ok();
    assert!(alloc.set_sustain_pedal(ChannelId(1), true).is_ok());
    let fp1 = alloc.compute_fingerprint();
    let fp2 = alloc.compute_fingerprint();
    assert_eq!(fp1, fp2);

    let snaps = alloc.snapshot_ages();
    assert_eq!(snaps.len(), 1);
    assert!(!snaps[0].expired);

    let reclaimed = alloc.advance_frames(50_000);
    assert!(reclaimed.is_ok());
    if let (Ok(list), Some(out)) = (reclaimed, v1) {
        assert_eq!(list, vec![out.assigned_voice_id]);
    }
    assert_eq!(alloc.age_reclaim_history().len(), 1);
    let report = alloc.audit_integrity();
    assert!(report.is_clean());
    assert_eq!(report.active_voices, 0);
}

#[test]
fn validation_errors_are_simplified_chinese() {
    assert!(ChannelId::new(16).is_err());
    assert!(NoteNumber::new(128).is_err());
    let bad_req = make_req(0, 60, 0, VoiceRole::Bass, 0);
    assert!(bad_req.validate().is_err());
    if let Err(err) = bad_req.validate() {
        assert!(err.message_zh().contains("力度值"));
    }
    let mut bad_pan = make_req(0, 60, 90, VoiceRole::Bass, 0);
    bad_pan.pan_abs = 1.5;
    assert!(bad_pan.validate().is_err());
    if let Err(err) = bad_pan.validate() {
        assert!(err.message_zh().contains("声像"));
    }
}
