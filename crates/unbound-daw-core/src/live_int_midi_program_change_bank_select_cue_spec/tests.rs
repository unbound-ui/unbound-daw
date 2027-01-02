use super::{
    BankAddress, CueDeduplicationPolicy, CuePriority, CueScheduler, CueSpecError, CueTarget,
    DeduplicationDecision, HardwareDeviceProfile, LeadTimeOverride, MidiChannel, MidiData7,
    MidiWireMessage, PatchAddress, ProgramCue, ProgramNumber, SchedulePlan, ScheduleWarningKind,
    SchedulerConfig, TargetHardwareState, TempoContext,
};

fn build_channel(ch: u8) -> Result<MidiChannel, CueSpecError> {
    MidiChannel::new(ch)
}

fn build_program(pc: u8) -> Result<ProgramNumber, CueSpecError> {
    ProgramNumber::new(pc)
}

#[test]
fn midi_primitives_and_chinese_errors() -> Result<(), CueSpecError> {
    let err_ch = MidiChannel::new(0);
    assert!(matches!(
        err_ch,
        Err(CueSpecError::InvalidChannel { channel: 0 })
    ));
    if let Err(e) = err_ch {
        assert!(e.to_string().contains("非法的 MIDI 通道号"));
    }

    let err_data = MidiData7::new("bank_msb", 128);
    assert!(matches!(
        err_data,
        Err(CueSpecError::InvalidDataByte { value: 128, .. })
    ));
    if let Err(e) = err_data {
        assert!(e.to_string().contains("越界"));
    }

    let err_bank = BankAddress::from_14bit(16_384);
    assert!(matches!(
        err_bank,
        Err(CueSpecError::InvalidBank14Bit { value: 16_384 })
    ));

    let bank = BankAddress::from_14bit(0x0123)?;
    assert_eq!(bank.msb().map(MidiData7::get), Some(0x02));
    assert_eq!(bank.lsb().map(MidiData7::get), Some(0x23));
    assert_eq!(bank.to_14bit(), Some(0x0123));

    let ch = build_channel(3)?;
    let pc = ProgramNumber::from_one_based(12)?;
    assert_eq!(pc.wire_value(), 11);
    assert_eq!(pc.display_value(), 12);

    let patch = PatchAddress::new(ch, bank, pc);
    assert_eq!(patch.format_for_display(true), "CH3 MSB:2 LSB:35 PC:12");
    assert_eq!(patch.format_for_display(false), "CH3 MSB:2 LSB:35 PC:11");
    Ok(())
}

#[test]
fn tempo_context_conversions_are_consistent() -> Result<(), CueSpecError> {
    let ctx = TempoContext::new(120_000, 480, 48_000, 4)?;
    let one_beat_us = ctx.ticks_to_us(480);
    assert_eq!(one_beat_us, 500_000);
    assert_eq!(ctx.us_to_ticks(500_000), 480);
    assert_eq!(ctx.us_to_samples(500_000), 24_000);
    assert_eq!(ctx.samples_to_us(24_000), 500_000);
    assert_eq!(ctx.bar_beat_tick_to_us(2, 1, 0)?, 2_000_000);
    assert!(ctx.bar_beat_tick_to_us(1, 5, 0).is_err());
    Ok(())
}

#[test]
fn lookahead_pre_emission_orders_cc0_cc32_pc() -> Result<(), CueSpecError> {
    let mut scheduler = CueScheduler::with_defaults();
    let device = HardwareDeviceProfile::yamaha_style("yamaha-main", "din-port-1")?;
    scheduler.register_device(device)?;

    let target = CueTarget::new("yamaha-main", build_channel(1)?)?;
    let cue = ProgramCue::new(
        "intro-piano",
        "前奏钢琴",
        target,
        BankAddress::msb_lsb(63, 4)?,
        build_program(10)?,
        5_000_000,
    )?;
    scheduler.add_cue(cue)?;

    let plan = scheduler.build_plan()?;
    assert_eq!(plan.audit.total_cues, 1);
    assert_eq!(plan.audit.total_frames, 3);
    assert_eq!(plan.frames[0].wire_bytes, vec![0xB0, 0, 63]);
    assert_eq!(plan.frames[1].wire_bytes, vec![0xB0, 32, 4]);
    assert_eq!(plan.frames[2].wire_bytes, vec![0xC0, 10]);
    assert!(plan.frames[0].emit_us < plan.frames[1].emit_us);
    assert!(plan.frames[1].emit_us < plan.frames[2].emit_us);
    assert!(plan.frames[2].emit_us < 5_000_000);
    assert!(plan.frames[1].used_running_status);
    assert_eq!(plan.audit.running_status_saved_bytes, 1);
    assert_eq!(plan.audit.health_score_bps, 10_000);
    Ok(())
}

#[test]
fn deduplication_skips_unchanged_bank_and_entire_cue() -> Result<(), CueSpecError> {
    let mut scheduler = CueScheduler::with_defaults();
    let device = HardwareDeviceProfile::yamaha_style("keys-a", "usb-1")?;
    scheduler.register_device(device)?;

    let ch = build_channel(2)?;
    let target = CueTarget::new("keys-a", ch)?;

    scheduler.add_cue(ProgramCue::new(
        "cue-1",
        "主歌电钢",
        target.clone(),
        BankAddress::msb_lsb(10, 5)?,
        build_program(1)?,
        2_000_000,
    )?)?;
    scheduler.add_cue(ProgramCue::new(
        "cue-2",
        "同库换音色",
        target.clone(),
        BankAddress::msb_lsb(10, 5)?,
        build_program(2)?,
        4_000_000,
    )?)?;
    scheduler.add_cue(ProgramCue::new(
        "cue-3",
        "重复音色跳过",
        target.clone(),
        BankAddress::msb_lsb(10, 5)?,
        build_program(2)?,
        6_000_000,
    )?)?;

    let mut force_cue = ProgramCue::new(
        "cue-4",
        "强制重发",
        target,
        BankAddress::msb_lsb(10, 5)?,
        build_program(2)?,
        8_000_000,
    )?;
    force_cue.dedup_policy = CueDeduplicationPolicy::ForceResendAll;
    scheduler.add_cue(force_cue)?;

    let plan = scheduler.build_plan()?;
    assert_eq!(plan.audit.total_cues, 4);
    assert_eq!(plan.audit.emitted_cues, 3);
    assert_eq!(plan.audit.skipped_cues, 1);
    assert_eq!(plan.audit.total_frames, 7);
    assert!(plan.audit.saved_bytes >= 14);
    assert!(
        plan.resolutions[2]
            .decisions
            .contains(&DeduplicationDecision::SkippedEntireCue)
    );
    assert!(
        plan.resolutions[3]
            .decisions
            .contains(&DeduplicationDecision::ForcedResend)
    );
    Ok(())
}

#[test]
fn roland_quirk_forces_bank_before_pc_even_when_cached() -> Result<(), CueSpecError> {
    let mut scheduler = CueScheduler::with_defaults();
    let roland = HardwareDeviceProfile::roland_style("roland-synth", "din-2")?;
    scheduler.register_device(roland)?;

    let target = CueTarget::new("roland-synth", build_channel(4)?)?;
    let mut seeded = TargetHardwareState::default();
    seeded.last_msb = Some(MidiData7::new("msb", 87)?);
    seeded.last_lsb = Some(MidiData7::new("lsb", 64)?);
    seeded.last_program = Some(build_program(3)?);
    seeded.confirmed = true;
    scheduler.seed_target_state(target.clone(), seeded);

    scheduler.add_cue(ProgramCue::new(
        "roland-next",
        "副歌Lead",
        target,
        BankAddress::msb_lsb(87, 64)?,
        build_program(4)?,
        3_000_000,
    )?)?;

    let plan = scheduler.build_plan()?;
    assert_eq!(plan.audit.total_frames, 3);
    assert_eq!(plan.frames[0].wire_bytes, vec![0xB3, 0, 87]);
    assert_eq!(plan.frames[1].wire_bytes, vec![0xB3, 32, 64]);
    assert_eq!(plan.frames[2].wire_bytes, vec![0xC3, 4]);
    Ok(())
}

#[test]
fn device_compatibility_and_conflict_checks() -> Result<(), CueSpecError> {
    let mut scheduler = CueScheduler::with_defaults();
    let fx = HardwareDeviceProfile::guitar_multi_fx("pedal-board", "din-fx")?;
    scheduler.register_device(fx)?;

    let target = CueTarget::new("pedal-board", build_channel(5)?)?;
    let bad_mode = ProgramCue::new(
        "bad-bank",
        "错误库模式",
        target.clone(),
        BankAddress::msb_lsb(1, 2)?,
        build_program(0)?,
        2_000_000,
    )?;
    assert!(matches!(
        scheduler.add_cue(bad_mode),
        Err(CueSpecError::IncompatibleBankMode { .. })
    ));

    scheduler.add_cue(ProgramCue::new(
        "ok-1",
        "清音预设",
        target.clone(),
        BankAddress::msb_only(1)?,
        build_program(1)?,
        2_000_000,
    )?)?;
    let conflict = ProgramCue::new(
        "ok-2",
        "同时间冲突",
        target,
        BankAddress::msb_only(1)?,
        build_program(2)?,
        2_000_000,
    )?;
    assert!(matches!(
        scheduler.add_cue(conflict),
        Err(CueSpecError::ConflictingCueTargetTime { .. })
    ));
    Ok(())
}

#[test]
fn port_collision_clamp_and_note_guard_warnings() -> Result<(), CueSpecError> {
    let mut scheduler = CueScheduler::new(SchedulerConfig {
        jitter_guard_us: 2_000,
        max_cues_per_plan: 64,
        strict_lead_time: false,
        strict_note_guard: false,
        enable_port_serialization: true,
    });
    scheduler.register_device(HardwareDeviceProfile::generic_gm("synth-a", "shared-din")?)?;
    scheduler.register_device(HardwareDeviceProfile::generic_gm("synth-b", "shared-din")?)?;

    let mut early = ProgramCue::new(
        "early-clamp",
        "过早钳制",
        CueTarget::new("synth-a", build_channel(1)?)?,
        BankAddress::msb_lsb(0, 0)?,
        build_program(5)?,
        5_000,
    )?;
    early.priority = CuePriority::Critical;
    scheduler.add_cue(early)?;

    let mut guarded = ProgramCue::new(
        "guarded-b",
        "延音保护",
        CueTarget::new("synth-b", build_channel(2)?)?,
        BankAddress::msb_lsb(0, 0)?,
        build_program(6)?,
        1_000_000,
    )?;
    guarded.note_guard_until_us = Some(995_000);
    guarded.lead_override = LeadTimeOverride::AdditionalMarginUs(5_000);
    scheduler.add_cue(guarded)?;

    let plan = scheduler.build_plan()?;
    assert!(
        plan.warnings
            .iter()
            .any(|w| w.kind == ScheduleWarningKind::LeadTimeClampedToZero)
    );
    assert!(
        plan.warnings
            .iter()
            .any(|w| w.kind == ScheduleWarningKind::NoteGuardTightenedLead)
    );
    Ok(())
}

#[test]
fn resync_commit_and_manifest_integrity() -> Result<(), CueSpecError> {
    let mut scheduler = CueScheduler::with_defaults();
    scheduler.register_device(HardwareDeviceProfile::nord_style("nord-stage", "nord-usb")?)?;
    let target = CueTarget::new("nord-stage", build_channel(1)?)?;

    scheduler.add_cue(ProgramCue::new(
        "song1-verse",
        "歌曲1主歌",
        target.clone(),
        BankAddress::lsb_only(3)?,
        build_program(7)?,
        4_000_000,
    )?)?;
    let plan = scheduler.build_plan()?;
    let committed = scheduler.commit_window(&plan, 0, 5_000_000)?;
    assert_eq!(committed, 2);

    let resync = scheduler.build_resync_frames("nord-stage", 6_000_000)?;
    assert_eq!(resync.len(), 2);
    assert_eq!(resync[0].decision, DeduplicationDecision::ForcedResend);

    let manifest = plan.export_manifest();
    let checksum = SchedulePlan::verify_manifest_integrity(&manifest)?;
    assert_ne!(checksum, 0);

    let tampered = manifest.replace("HEALTH_BPS=10000", "HEALTH_BPS=9999");
    assert!(matches!(
        SchedulePlan::verify_manifest_integrity(&tampered),
        Err(CueSpecError::ManifestChecksumMismatch { .. })
    ));

    let msg = MidiWireMessage::program_change(build_channel(1)?, build_program(7)?);
    assert_eq!(msg.to_bytes(), vec![0xC0, 7]);
    Ok(())
}
