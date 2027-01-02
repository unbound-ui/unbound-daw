use super::*;
use std::error::Error;

fn make_base_spec() -> Result<PunchPrerollCountInSpec, Box<dyn Error>> {
    let punch = TimelineSpan::new(3840, 7680)?;
    let meter = TimeSignature {
        numerator: 4,
        denominator: 4,
    };
    let pre_roll = PreRollConfig::fixed_bars(1);
    let count_in = CountInConfig::record_bars(1);
    let loop_cfg = LoopOverwriteConfig::single_take_lane(punch.duration_ticks());
    Ok(PunchPrerollCountInSpec::new(
        480, 120_000, meter, punch, pre_roll, count_in, loop_cfg,
    ))
}

#[test]
fn resolve_schedule_fixed_preroll_and_countin_4_4() -> Result<(), Box<dyn Error>> {
    let mut spec = make_base_spec()?;
    spec.post_roll_bars = 1;
    let schedule = spec.resolve_schedule(true)?;
    assert_eq!(schedule.transport_start_tick, 1920);
    assert_eq!(schedule.effective_pre_roll_bars, 1);
    assert!(!schedule.pre_roll_clamped_to_zero);
    assert_eq!(schedule.pre_roll_span, Some(TimelineSpan::new(1920, 3840)?));
    assert_eq!(
        schedule.post_roll_span,
        Some(TimelineSpan::new(7680, 9600)?)
    );
    assert_eq!(schedule.total_window_span, TimelineSpan::new(1920, 9600)?);
    assert_eq!(schedule.count_in_cues.len(), 4);
    assert_eq!(schedule.count_in_total_ticks, 1920);
    assert_eq!(schedule.count_in_total_ms, 2000);
    assert!(schedule.count_in_cues[0].is_downbeat);
    assert_eq!(schedule.count_in_cues[0].gain_permille, 800);
    assert!(!schedule.count_in_cues[1].is_downbeat);
    assert_eq!(schedule.count_in_cues[1].gain_permille, 600);
    Ok(())
}

#[test]
fn resolve_schedule_clamps_preroll_to_zero() -> Result<(), Box<dyn Error>> {
    let punch = TimelineSpan::new(960, 2880)?;
    let meter = TimeSignature {
        numerator: 4,
        denominator: 4,
    };
    let spec = PunchPrerollCountInSpec::new(
        480,
        120_000,
        meter,
        punch,
        PreRollConfig::fixed_bars(2),
        CountInConfig {
            mode: CountInMode::Disabled,
            unit: CountInUnit::Bars,
            amount: 0,
            accent_downbeat: false,
            click_gain_permille: 0,
            silent_visual_only: true,
        },
        LoopOverwriteConfig::single_take_lane(punch.duration_ticks()),
    );
    let schedule = spec.resolve_schedule(true)?;
    assert_eq!(schedule.transport_start_tick, 0);
    assert!(schedule.pre_roll_clamped_to_zero);
    assert_eq!(schedule.effective_pre_roll_bars, 0);
    assert!(schedule.count_in_cues.is_empty());
    let report = spec.audit()?;
    assert!(report.spec_valid);
    assert!(!report.warnings.is_empty());
    Ok(())
}

#[test]
fn countin_record_only_skipped_during_playback() -> Result<(), Box<dyn Error>> {
    let spec = make_base_spec()?;
    let playback = spec.resolve_schedule(false)?;
    assert!(playback.count_in_cues.is_empty());
    assert_eq!(playback.count_in_total_ticks, 0);
    Ok(())
}

#[test]
fn auto_lead_in_rounds_up_to_bars() -> Result<(), Box<dyn Error>> {
    let mut spec = make_base_spec()?;
    spec.pre_roll = PreRollConfig {
        mode: PreRollMode::AutoLeadIn,
        bars: 0,
        min_lead_in_ticks: 2100,
        max_bars: 4,
    };
    let schedule = spec.resolve_schedule(true)?;
    assert_eq!(schedule.effective_pre_roll_bars, 2);
    assert_eq!(schedule.transport_start_tick, 0);
    Ok(())
}

#[test]
fn phase_transitions_follow_schedule() -> Result<(), Box<dyn Error>> {
    let mut spec = make_base_spec()?;
    spec.post_roll_bars = 1;
    assert_eq!(spec.phase_at_tick(0, true, 480)?, PunchPhase::CountIn);
    assert_eq!(spec.phase_at_tick(1000, true, 0)?, PunchPhase::Idle);
    assert_eq!(spec.phase_at_tick(2000, true, 0)?, PunchPhase::PreRoll);
    assert_eq!(spec.phase_at_tick(4000, true, 0)?, PunchPhase::Recording);
    assert_eq!(spec.phase_at_tick(4000, false, 0)?, PunchPhase::PreRoll);
    assert_eq!(spec.phase_at_tick(8000, true, 0)?, PunchPhase::PostRoll);
    assert_eq!(spec.phase_at_tick(9600, true, 0)?, PunchPhase::Completed);
    Ok(())
}

#[test]
fn overwrite_policy_respects_locks_and_max_takes() -> Result<(), Box<dyn Error>> {
    let mut spec = make_base_spec()?;
    spec.loop_overwrite = LoopOverwriteConfig {
        cycle_enabled: true,
        cycle_span: Some(TimelineSpan::new(1920, 9600)?),
        overwrite_policy: OverwritePolicy::ReplaceWithinPunch,
        boundary_action: LoopBoundaryAction::ContinueNextTake,
        max_takes: 3,
        crossfade_ticks: 0,
        min_take_ticks: 120,
    };
    spec.set_track_lock("lead_vocal", TrackLockState::SoftProtected);
    spec.set_track_lock("master_bus", TrackLockState::HardLocked);

    let soft = spec.evaluate_overwrite("lead_vocal", 1, true)?;
    assert!(soft.allow_record);
    assert!(soft.create_take_lane);
    assert!(!soft.replace_existing);
    assert_eq!(soft.policy_applied, OverwritePolicy::CreateNewTakeLane);

    let hard = spec.evaluate_overwrite("master_bus", 0, true)?;
    assert!(!hard.allow_record);
    assert_eq!(hard.take_number, 0);

    let maxed = spec.evaluate_overwrite("guitar", 3, true)?;
    assert!(!maxed.allow_record);

    let normal = spec.evaluate_overwrite("guitar", 1, true)?;
    assert!(normal.allow_record);
    assert!(normal.replace_existing);
    assert_eq!(normal.take_number, 2);
    Ok(())
}

#[test]
fn crossfade_boundary_and_reject_if_locked() -> Result<(), Box<dyn Error>> {
    let mut spec = make_base_spec()?;
    spec.loop_overwrite = LoopOverwriteConfig {
        cycle_enabled: false,
        cycle_span: None,
        overwrite_policy: OverwritePolicy::CrossfadeBoundary,
        boundary_action: LoopBoundaryAction::StopAfterSinglePass,
        max_takes: 2,
        crossfade_ticks: 120,
        min_take_ticks: 120,
    };
    let decision = spec.evaluate_overwrite("synth", 0, true)?;
    assert!(decision.allow_record);
    assert_eq!(decision.crossfade_in_ticks, 120);
    assert_eq!(decision.crossfade_out_ticks, 120);

    spec.loop_overwrite.overwrite_policy = OverwritePolicy::RejectIfLocked;
    spec.loop_overwrite.crossfade_ticks = 0;
    spec.set_track_lock("drums", TrackLockState::SoftProtected);
    let rejected = spec.evaluate_overwrite("drums", 0, true)?;
    assert!(!rejected.allow_record);
    Ok(())
}

#[test]
fn loop_boundary_advancement_and_audit() -> Result<(), Box<dyn Error>> {
    let mut spec = make_base_spec()?;
    spec.loop_overwrite = LoopOverwriteConfig {
        cycle_enabled: true,
        cycle_span: Some(TimelineSpan::new(1920, 9600)?),
        overwrite_policy: OverwritePolicy::KeepOldAndMute,
        boundary_action: LoopBoundaryAction::ContinueNextTake,
        max_takes: 2,
        crossfade_ticks: 0,
        min_take_ticks: 120,
    };
    spec.add_protected_range(TimelineSpan::new(5000, 6000)?);
    spec.set_track_lock("ref_track", TrackLockState::HardLocked);

    let pass1 = spec.advance_after_loop_pass(1, true)?;
    assert!(pass1.keep_armed);
    assert_eq!(pass1.next_take_number, Some(2));
    assert_eq!(pass1.next_transport_tick, 1920);
    assert_eq!(pass1.next_phase, PunchPhase::PreRoll);

    let pass2 = spec.advance_after_loop_pass(2, true)?;
    assert!(!pass2.keep_armed);
    assert_eq!(pass2.next_phase, PunchPhase::Completed);

    let report = spec.audit()?;
    assert!(report.spec_valid);
    assert_eq!(report.total_tracks, 1);
    assert_eq!(report.protected_range_overlaps.len(), 1);
    assert!(report.hard_locked_tracks.contains("ref_track"));
    Ok(())
}

#[test]
fn validation_rejects_invalid_configs_with_chinese_errors() -> Result<(), Box<dyn Error>> {
    let mut spec = make_base_spec()?;
    spec.tempo_bpm_milli = 10_000;
    let err = match spec.validate() {
        Ok(()) => return Err("预期速度越界失败".into()),
        Err(e) => e,
    };
    assert!(err.to_string().contains("无效速度配置"));

    let mut spec2 = make_base_spec()?;
    spec2.loop_overwrite.cycle_enabled = true;
    spec2.loop_overwrite.cycle_span = Some(TimelineSpan::new(4000, 7000)?);
    let err2 = match spec2.validate() {
        Ok(()) => return Err("预期循环区间未包住穿插区间失败".into()),
        Err(e) => e,
    };
    assert!(
        err2.to_string()
            .contains("循环区间必须完整包含穿插录音区间")
    );
    Ok(())
}
