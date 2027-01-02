use std::collections::BTreeSet;

use super::{
    AutomationCurveShape, AutomationEngineConfig, AutomationErrorCode, AutomationMode,
    AutomationPoint, AutomationStateMachine, GlideBackConfig, LaneWriteState, ParamSpec,
    TrimSubMode, WriteStopFallback,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

fn make_spec(param_id: u64, mode: AutomationMode, glide_back_ticks: u64) -> ParamSpec {
    ParamSpec {
        param_id,
        name: format!("推子{}", param_id),
        min_value: 0.0,
        max_value: 1.0,
        default_value: 0.5,
        glide_back_ticks,
        mode,
        trim_sub_mode: TrimSubMode::TouchTrim,
    }
}

fn make_engine() -> Result<AutomationStateMachine, super::AutomationError> {
    AutomationStateMachine::new(AutomationEngineConfig::default())
}

#[test]
fn mode_labels_and_capabilities() {
    assert_eq!(AutomationMode::Read.label_zh(), "读取");
    assert_eq!(AutomationMode::Touch.label_zh(), "触控");
    assert_eq!(AutomationMode::Latch.label_zh(), "锁存");
    assert_eq!(AutomationMode::Write.label_zh(), "覆写");
    assert_eq!(AutomationMode::Trim.label_zh(), "微调");
    assert!(!AutomationMode::Read.is_writing_capable());
    assert!(AutomationMode::Touch.is_writing_capable());
    assert!(AutomationMode::Latch.is_writing_capable());
    assert!(AutomationMode::Write.is_writing_capable());
    assert!(AutomationMode::Trim.is_writing_capable());
}

#[test]
fn read_mode_ignores_touch_and_follows_baseline() -> Result<(), super::AutomationError> {
    let mut sm = make_engine()?;
    sm.register_param(
        make_spec(1, AutomationMode::Read, 240),
        vec![
            AutomationPoint::new(0, 0.2, AutomationCurveShape::Linear)?,
            AutomationPoint::new(1000, 0.8, AutomationCurveShape::Linear)?,
        ],
    )?;
    sm.start_transport(0)?;
    let out = sm.advance_to(500)?;
    assert!(approx_eq(out[&1], 0.5, 1e-6));
    let touched = sm.touch_param(1, 500, 0.95)?;
    assert!(approx_eq(touched, 0.5, 1e-6));
    let moved = sm.move_param(1, 750, 0.1)?;
    assert!(approx_eq(moved, 0.65, 1e-6));
    let released = sm.release_param(1, 750)?;
    assert!(approx_eq(released, 0.65, 1e-6));
    let report = sm.stop_transport(1000)?;
    assert_eq!(report.committed_points, 0);
    assert_eq!(report.flushed_segments, 0);
    Ok(())
}

#[test]
fn touch_mode_glide_back_and_retouch_interrupt() -> Result<(), super::AutomationError> {
    let mut sm = make_engine()?;
    sm.register_param(
        make_spec(2, AutomationMode::Touch, 200),
        vec![
            AutomationPoint::new(0, 0.2, AutomationCurveShape::Linear)?,
            AutomationPoint::new(1000, 0.2, AutomationCurveShape::Linear)?,
        ],
    )?;
    sm.start_transport(0)?;
    let val = sm.touch_param(2, 100, 0.8)?;
    assert!(approx_eq(val, 0.8, 1e-6));
    let released = sm.release_param(2, 200)?;
    assert!(approx_eq(released, 0.8, 1e-6));
    let mid = sm.advance_to(300)?;
    assert!(approx_eq(mid[&2], 0.5, 1e-6));
    let interrupted = sm.touch_param(2, 300, 0.9)?;
    assert!(approx_eq(interrupted, 0.9, 1e-6));
    let rel2 = sm.release_param(2, 400)?;
    assert!(approx_eq(rel2, 0.9, 1e-6));
    let done = sm.advance_to(600)?;
    assert!(approx_eq(done[&2], 0.2, 1e-6));
    let lane = sm.lane(2).ok_or_else(|| {
        super::AutomationError::new(AutomationErrorCode::ParamNotFound, "参数缺失")
    })?;
    assert!(matches!(lane.state, LaneWriteState::Armed));
    let report = sm.stop_transport(700)?;
    assert_eq!(report.flushed_segments, 0);
    let pts = sm.committed_points(2)?;
    assert!(pts.len() >= 4);
    Ok(())
}

#[test]
fn touch_zero_glide_snaps_immediately() -> Result<(), super::AutomationError> {
    let mut sm = make_engine()?;
    sm.register_param(
        make_spec(3, AutomationMode::Touch, 0),
        vec![AutomationPoint::new(0, 0.3, AutomationCurveShape::Hold)?],
    )?;
    sm.start_transport(0)?;
    sm.touch_param(3, 100, 0.9)?;
    let snapped = sm.release_param(3, 200)?;
    assert!(approx_eq(snapped, 0.3, 1e-6));
    let lane = sm.lane(3).ok_or_else(|| {
        super::AutomationError::new(AutomationErrorCode::ParamNotFound, "参数缺失")
    })?;
    assert!(matches!(lane.state, LaneWriteState::Armed));
    Ok(())
}

#[test]
fn latch_holds_after_release_and_commits_on_stop() -> Result<(), super::AutomationError> {
    let mut sm = make_engine()?;
    sm.register_param(
        make_spec(4, AutomationMode::Latch, 240),
        vec![AutomationPoint::new(0, 0.1, AutomationCurveShape::Linear)?],
    )?;
    sm.start_transport(0)?;
    sm.touch_param(4, 100, 0.75)?;
    let held = sm.release_param(4, 200)?;
    assert!(approx_eq(held, 0.75, 1e-6));
    let out = sm.advance_to(600)?;
    assert!(approx_eq(out[&4], 0.75, 1e-6));
    let lane = sm.lane(4).ok_or_else(|| {
        super::AutomationError::new(AutomationErrorCode::ParamNotFound, "参数缺失")
    })?;
    assert!(matches!(lane.state, LaneWriteState::Latched { .. }));
    let report = sm.stop_transport(800)?;
    assert!(report.committed_params.contains(&4));
    assert!(approx_eq(lane_baseline(&sm, 4, 600), 0.75, 1e-6));
    Ok(())
}

fn lane_baseline(sm: &AutomationStateMachine, id: u64, tick: u64) -> f64 {
    match sm.lane(id) {
        Some(l) => l.evaluate_baseline(tick),
        None => -1.0,
    }
}

#[test]
fn latch_unlatch_returns_to_baseline() -> Result<(), super::AutomationError> {
    let mut sm = make_engine()?;
    sm.register_param(
        make_spec(5, AutomationMode::Latch, 240),
        vec![AutomationPoint::new(0, 0.25, AutomationCurveShape::Linear)?],
    )?;
    sm.start_transport(0)?;
    sm.touch_param(5, 100, 0.85)?;
    sm.release_param(5, 150)?;
    let returned = sm.unlatch_param(5, 300)?;
    assert!(approx_eq(returned, 0.25, 1e-6));
    let err = sm.set_mode(5, AutomationMode::Read);
    assert!(err.is_ok());
    let unlatch_err = sm.unlatch_param(5, 350);
    assert!(matches!(
        unlatch_err,
        Err(e) if e.code == AutomationErrorCode::ModeMismatch
    ));
    Ok(())
}

#[test]
fn write_mode_records_and_falls_back_on_stop() -> Result<(), super::AutomationError> {
    let cfg = AutomationEngineConfig {
        write_stop_fallback: WriteStopFallback::ToTouch,
        ..AutomationEngineConfig::default()
    };
    let mut sm = AutomationStateMachine::new(cfg)?;
    sm.register_param(
        make_spec(6, AutomationMode::Write, 240),
        vec![AutomationPoint::new(0, 0.4, AutomationCurveShape::Linear)?],
    )?;
    sm.start_transport(0)?;
    sm.move_param(6, 200, 0.9)?;
    sm.release_param(6, 300)?;
    let out = sm.advance_to(500)?;
    assert!(approx_eq(out[&6], 0.9, 1e-6));
    let report = sm.stop_transport(600)?;
    assert!(report.committed_params.contains(&6));
    assert!(report.fallback_params.contains(&6));
    let lane = sm.lane(6).ok_or_else(|| {
        super::AutomationError::new(AutomationErrorCode::ParamNotFound, "参数缺失")
    })?;
    assert_eq!(lane.spec.mode, AutomationMode::Touch);
    assert!(!sm.transition_log().is_empty());
    Ok(())
}

#[test]
fn write_mode_fallback_to_read_and_stay_write() -> Result<(), super::AutomationError> {
    let cfg_read = AutomationEngineConfig {
        write_stop_fallback: WriteStopFallback::ToRead,
        ..AutomationEngineConfig::default()
    };
    let mut sm_read = AutomationStateMachine::new(cfg_read)?;
    sm_read.register_param(make_spec(7, AutomationMode::Write, 100), vec![])?;
    sm_read.start_transport(0)?;
    let report_read = sm_read.stop_transport(100)?;
    assert!(report_read.fallback_params.contains(&7));
    assert_eq!(
        sm_read.lane(7).map(|l| l.spec.mode),
        Some(AutomationMode::Read)
    );

    let cfg_stay = AutomationEngineConfig {
        write_stop_fallback: WriteStopFallback::StayWrite,
        ..AutomationEngineConfig::default()
    };
    let mut sm_stay = AutomationStateMachine::new(cfg_stay)?;
    sm_stay.register_param(make_spec(8, AutomationMode::Write, 100), vec![])?;
    sm_stay.start_transport(0)?;
    let report_stay = sm_stay.stop_transport(100)?;
    assert!(report_stay.fallback_params.is_empty());
    assert_eq!(
        sm_stay.lane(8).map(|l| l.spec.mode),
        Some(AutomationMode::Write)
    );
    Ok(())
}

#[test]
fn trim_mode_touch_and_latch_sub_modes() -> Result<(), super::AutomationError> {
    let mut sm = make_engine()?;
    sm.register_param(
        make_spec(9, AutomationMode::Trim, 200),
        vec![
            AutomationPoint::new(0, 0.2, AutomationCurveShape::Linear)?,
            AutomationPoint::new(1000, 0.6, AutomationCurveShape::Linear)?,
        ],
    )?;
    sm.set_trim_sub_mode(9, TrimSubMode::LatchTrim)?;
    sm.start_transport(0)?;
    let v0 = sm.touch_param(9, 0, 0.4)?;
    assert!(approx_eq(v0, 0.4, 1e-6));
    sm.release_param(9, 0)?;
    let out = sm.advance_to(500)?;
    assert!(approx_eq(out[&9], 0.6, 1e-6));
    let out_clamped = sm.advance_to(1000)?;
    assert!(approx_eq(out_clamped[&9], 0.8, 1e-6));
    sm.set_trim_sub_mode(9, TrimSubMode::TouchTrim)?;
    let rel = sm.release_param(9, 1000)?;
    assert!(approx_eq(rel, 0.8, 1e-6));
    let end = sm.advance_to(1200)?;
    assert!(approx_eq(end[&9], 0.6, 1e-6));
    Ok(())
}

#[test]
fn latch_preview_commit_selected_and_discard() -> Result<(), super::AutomationError> {
    let mut sm = make_engine()?;
    sm.register_param(
        make_spec(10, AutomationMode::Latch, 240),
        vec![AutomationPoint::new(0, 0.2, AutomationCurveShape::Linear)?],
    )?;
    sm.register_param(
        make_spec(11, AutomationMode::Latch, 240),
        vec![AutomationPoint::new(0, 0.3, AutomationCurveShape::Linear)?],
    )?;
    sm.start_transport(0)?;
    sm.begin_preview(100)?;
    sm.touch_param(10, 100, 0.85)?;
    sm.touch_param(11, 100, 0.15)?;
    assert!(approx_eq(lane_baseline(&sm, 10, 100), 0.2, 1e-6));
    assert!(approx_eq(lane_baseline(&sm, 11, 100), 0.3, 1e-6));
    assert!(sm.preview_entry(10).is_some());
    assert!(sm.preview_entry(11).is_some());

    let mut sel = BTreeSet::new();
    sel.insert(10);
    let report = sm.commit_preview_selected(&sel, 500)?;
    assert!(report.committed_params.contains(&10));
    assert!(!report.committed_params.contains(&11));
    assert!(approx_eq(lane_baseline(&sm, 10, 300), 0.85, 1e-6));
    assert!(approx_eq(lane_baseline(&sm, 11, 300), 0.3, 1e-6));
    assert!(sm.transport().preview_active);

    let discarded = sm.discard_preview_all()?;
    assert_eq!(discarded, 1);
    assert!(!sm.transport().preview_active);
    assert!(approx_eq(lane_baseline(&sm, 11, 300), 0.3, 1e-6));
    Ok(())
}

#[test]
fn preview_trim_commit_all_merges_delta() -> Result<(), super::AutomationError> {
    let mut sm = make_engine()?;
    sm.register_param(
        make_spec(12, AutomationMode::Trim, 200),
        vec![
            AutomationPoint::new(0, 0.2, AutomationCurveShape::Linear)?,
            AutomationPoint::new(1000, 0.6, AutomationCurveShape::Linear)?,
        ],
    )?;
    sm.start_transport(0)?;
    sm.begin_preview(0)?;
    sm.touch_param(12, 0, 0.4)?;
    let report = sm.commit_preview_all(1000)?;
    assert!(report.committed_params.contains(&12));
    assert!(approx_eq(lane_baseline(&sm, 12, 0), 0.4, 1e-6));
    assert!(approx_eq(lane_baseline(&sm, 12, 1000), 0.8, 1e-6));
    Ok(())
}

#[test]
fn error_paths_and_chinese_messages() -> Result<(), super::AutomationError> {
    let bad_cfg = AutomationEngineConfig {
        sample_rate_hz: 0,
        ..AutomationEngineConfig::default()
    };
    let err = AutomationStateMachine::new(bad_cfg);
    assert!(
        matches!(err, Err(e) if e.code == AutomationErrorCode::InvalidConfig && !e.message.is_empty())
    );

    let bad_glide = GlideBackConfig {
        default_glide_ticks: 500,
        glide_curve: AutomationCurveShape::Linear,
        min_glide_ticks: 100,
        max_glide_ticks: 300,
    };
    assert!(matches!(
        bad_glide.validate(),
        Err(e) if e.code == AutomationErrorCode::InvalidGlideTime
    ));

    let mut sm = make_engine()?;
    let spec = make_spec(20, AutomationMode::Touch, 240);
    sm.register_param(spec.clone(), vec![])?;
    assert!(matches!(
        sm.register_param(spec, vec![]),
        Err(e) if e.code == AutomationErrorCode::ParamAlreadyRegistered
    ));
    assert!(matches!(
        sm.advance_to(100),
        Err(e) if e.code == AutomationErrorCode::TransportNotPlaying
    ));
    assert!(matches!(
        sm.touch_param(20, 100, 0.5),
        Err(e) if e.code == AutomationErrorCode::TransportNotPlaying
    ));
    assert!(matches!(
        sm.commit_preview_all(100),
        Err(e) if e.code == AutomationErrorCode::PreviewNotActive
    ));
    assert!(matches!(
        sm.discard_preview_all(),
        Err(e) if e.code == AutomationErrorCode::PreviewNotActive
    ));
    sm.start_transport(200)?;
    assert!(matches!(
        sm.advance_to(100),
        Err(e) if e.code == AutomationErrorCode::InvalidTickOrder
    ));
    assert!(matches!(
        sm.touch_param(20, 200, f64::NAN),
        Err(e) if e.code == AutomationErrorCode::NonFiniteValue
    ));
    assert!(matches!(
        sm.touch_param(999, 200, 0.5),
        Err(e) if e.code == AutomationErrorCode::ParamNotFound
    ));
    assert!(matches!(
        sm.set_glide_back_ms(20, -10.0),
        Err(e) if e.code == AutomationErrorCode::InvalidGlideTime
    ));
    sm.begin_preview(200)?;
    assert!(matches!(
        sm.begin_preview(210),
        Err(e) if e.code == AutomationErrorCode::PreviewAlreadyActive
    ));
    let empty = BTreeSet::new();
    assert!(matches!(
        sm.commit_preview_selected(&empty, 250),
        Err(e) if e.code == AutomationErrorCode::EmptySelection
    ));
    assert!(matches!(
        sm.discard_preview_selected(&empty),
        Err(e) if e.code == AutomationErrorCode::EmptySelection
    ));
    Ok(())
}

#[test]
fn glide_time_ms_tick_conversion_and_smoothstep() -> Result<(), super::AutomationError> {
    let cfg = AutomationEngineConfig {
        bpm: 120.0,
        ppq: 960,
        glide_config: GlideBackConfig {
            default_glide_ticks: 480,
            glide_curve: AutomationCurveShape::SmoothStep,
            min_glide_ticks: 0,
            max_glide_ticks: 9600,
        },
        ..AutomationEngineConfig::default()
    };
    let ticks = cfg.ms_to_ticks(500.0)?;
    assert_eq!(ticks, 960);
    let ms = cfg.ticks_to_ms(ticks)?;
    assert!(approx_eq(ms, 500.0, 1e-6));

    let mut sm = AutomationStateMachine::new(cfg)?;
    sm.register_param(
        make_spec(30, AutomationMode::Touch, 400),
        vec![AutomationPoint::new(0, 0.0, AutomationCurveShape::Linear)?],
    )?;
    sm.start_transport(0)?;
    sm.set_glide_back_ms(30, 500.0)?;
    sm.touch_param(30, 0, 1.0)?;
    sm.release_param(30, 0)?;
    let mid = sm.advance_to(480)?;
    assert!(approx_eq(mid[&30], 0.5, 1e-6));
    let end = sm.advance_to(960)?;
    assert!(approx_eq(end[&30], 0.0, 1e-6));
    let report = sm.stop_transport(1000)?;
    assert_eq!(report.stop_tick, 1000);
    Ok(())
}

#[test]
fn stop_transport_can_discard_active_preview() -> Result<(), super::AutomationError> {
    let cfg = AutomationEngineConfig {
        auto_discard_preview_on_stop: true,
        ..AutomationEngineConfig::default()
    };
    let mut sm = AutomationStateMachine::new(cfg)?;
    sm.register_param(make_spec(40, AutomationMode::Latch, 200), vec![])?;
    sm.start_transport(0)?;
    sm.begin_preview(100)?;
    sm.touch_param(40, 100, 0.9)?;
    let report = sm.stop_transport(300)?;
    assert_eq!(report.discarded_previews, 1);
    assert!(!sm.transport().preview_active);
    assert!(sm.active_param_ids().is_empty());
    Ok(())
}
