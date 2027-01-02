use super::{
    AutoPunchConfig, CrossfadeCurve, MonitorMode, MonitorSource, PunchPhase, PunchSpecError,
    RollSwitchTrigger, TrackPunchProfile, apply_manual_stop, build_punch_plan,
    evaluate_frame_states, frames_to_ms, ms_to_frames, resolve_crossfade_gain_bps,
    resolve_monitor_source, resolve_phase, validate_and_compute_window, validate_phase_transition,
};
use std::collections::BTreeMap;

fn base_config() -> AutoPunchConfig {
    AutoPunchConfig {
        sample_rate_hz: 48_000,
        punch_in_frame: 96_000,
        punch_out_frame: 288_000,
        pre_roll_frames: 48_000,
        post_roll_frames: 48_000,
        fade_in_frames: 480,
        fade_out_frames: 480,
        fade_curve: CrossfadeCurve::Linear,
        loop_enabled: false,
        loop_start_frame: None,
        loop_end_frame: None,
        latency_compensation_frames: 128,
        max_pre_roll_frames: 480_000,
        max_post_roll_frames: 480_000,
        min_punch_frames: 4_800,
        max_latency_frames: 8_192,
    }
}

fn armed_tape_track(track_id: u64) -> TrackPunchProfile {
    TrackPunchProfile {
        track_id,
        armed: true,
        monitor_mode: MonitorMode::TapeAuto,
        cue_input_ratio_bps: 5_000,
        safe_mode: false,
    }
}

#[test]
fn computes_valid_window_with_pre_post_roll_and_latency() {
    let cfg = base_config();
    let window = validate_and_compute_window(&cfg);
    assert!(window.is_ok());
    if let Ok(w) = window {
        assert_eq!(w.transport_start_frame, 48_000);
        assert_eq!(w.punch_in_frame, 96_000);
        assert_eq!(w.punch_out_frame, 288_000);
        assert_eq!(w.transport_end_frame, 336_000);
        assert_eq!(w.compensated_in_frame, 95_872);
        assert_eq!(w.compensated_out_frame, 287_872);
        assert_eq!(w.punch_duration_frames, 192_000);
        assert_eq!(w.total_duration_frames, 288_000);
    }
}

#[test]
fn rejects_invalid_sample_rate_and_conversion() {
    let mut cfg = base_config();
    cfg.sample_rate_hz = 0;
    assert_eq!(
        validate_and_compute_window(&cfg),
        Err(PunchSpecError::InvalidSampleRate)
    );
    assert_eq!(
        frames_to_ms(48_000, 0),
        Err(PunchSpecError::InvalidSampleRate)
    );
    assert_eq!(
        ms_to_frames(1_000, 0),
        Err(PunchSpecError::InvalidSampleRate)
    );
    assert_eq!(frames_to_ms(48_000, 48_000), Ok(1_000));
    assert_eq!(ms_to_frames(2_500, 48_000), Ok(120_000));
}

#[test]
fn rejects_inverted_or_short_punch_window() {
    let mut cfg = base_config();
    cfg.punch_out_frame = cfg.punch_in_frame;
    assert_eq!(
        validate_and_compute_window(&cfg),
        Err(PunchSpecError::InvalidPunchWindow {
            punch_in_frame: 96_000,
            punch_out_frame: 96_000,
        })
    );

    let mut short_cfg = base_config();
    short_cfg.punch_out_frame = short_cfg.punch_in_frame + 1_000;
    assert_eq!(
        validate_and_compute_window(&short_cfg),
        Err(PunchSpecError::PunchWindowTooShort {
            actual_frames: 1_000,
            min_frames: 4_800,
        })
    );
}

#[test]
fn rejects_pre_post_roll_limits_and_underflow() {
    let mut over_pre = base_config();
    over_pre.pre_roll_frames = 500_000;
    assert_eq!(
        validate_and_compute_window(&over_pre),
        Err(PunchSpecError::ExcessivePreRoll {
            actual_frames: 500_000,
            max_frames: 480_000,
        })
    );

    let mut over_post = base_config();
    over_post.post_roll_frames = 500_000;
    assert_eq!(
        validate_and_compute_window(&over_post),
        Err(PunchSpecError::ExcessivePostRoll {
            actual_frames: 500_000,
            max_frames: 480_000,
        })
    );

    let mut under = base_config();
    under.punch_in_frame = 20_000;
    under.pre_roll_frames = 48_000;
    assert_eq!(
        validate_and_compute_window(&under),
        Err(PunchSpecError::UnderflowStartFrame {
            punch_in_frame: 20_000,
            pre_roll_frames: 48_000,
        })
    );
}

#[test]
fn rejects_crossfade_and_latency_conflicts() {
    let mut fade_win = base_config();
    fade_win.fade_in_frames = 100_000;
    fade_win.fade_out_frames = 100_000;
    assert_eq!(
        validate_and_compute_window(&fade_win),
        Err(PunchSpecError::CrossfadeExceedsWindow {
            fade_in_frames: 100_000,
            fade_out_frames: 100_000,
            window_frames: 192_000,
        })
    );

    let mut fade_pre = base_config();
    fade_pre.fade_in_frames = 50_000;
    assert_eq!(
        validate_and_compute_window(&fade_pre),
        Err(PunchSpecError::CrossfadeExceedsPreRoll {
            fade_in_frames: 50_000,
            pre_roll_frames: 48_000,
        })
    );

    let mut lat = base_config();
    lat.latency_compensation_frames = 9_000;
    assert_eq!(
        validate_and_compute_window(&lat),
        Err(PunchSpecError::InvalidLatencyCompensation {
            frames: 9_000,
            max_frames: 8_192,
        })
    );
}

#[test]
fn validates_loop_boundaries_and_plan_events() {
    let mut cfg = base_config();
    cfg.loop_enabled = true;
    cfg.loop_start_frame = Some(60_000);
    cfg.loop_end_frame = Some(336_000);
    assert!(matches!(
        validate_and_compute_window(&cfg),
        Err(PunchSpecError::LoopBoundaryConflict { .. })
    ));

    cfg.loop_start_frame = Some(48_000);
    cfg.loop_end_frame = Some(340_000);
    let tracks = vec![armed_tape_track(1)];
    let plan = build_punch_plan(&cfg, &tracks);
    assert!(plan.is_ok());
    if let Ok(report) = plan {
        assert!(
            report
                .events
                .iter()
                .any(|e| e.trigger == RollSwitchTrigger::LoopWrap && e.at_frame == 340_000)
        );
        assert_eq!(report.total_duration_ms, 6_000);
    }
}

#[test]
fn resolves_phases_and_transitions_strictly() {
    let cfg = base_config();
    if let Ok(w) = validate_and_compute_window(&cfg) {
        assert_eq!(resolve_phase(&w, 0), PunchPhase::Idle);
        assert_eq!(resolve_phase(&w, 48_000), PunchPhase::PreRoll);
        assert_eq!(resolve_phase(&w, 96_000), PunchPhase::PunchIn);
        assert_eq!(resolve_phase(&w, 288_000), PunchPhase::PostRoll);
        assert_eq!(resolve_phase(&w, 336_000), PunchPhase::Completed);
    }

    assert!(validate_phase_transition(PunchPhase::Idle, PunchPhase::PreRoll).is_ok());
    assert!(validate_phase_transition(PunchPhase::PreRoll, PunchPhase::PunchIn).is_ok());
    assert!(validate_phase_transition(PunchPhase::PunchIn, PunchPhase::PostRoll).is_ok());
    assert!(validate_phase_transition(PunchPhase::PostRoll, PunchPhase::Completed).is_ok());
    assert_eq!(
        validate_phase_transition(PunchPhase::Idle, PunchPhase::PostRoll),
        Err(PunchSpecError::InvalidTransition {
            from: PunchPhase::Idle,
            to: PunchPhase::PostRoll,
        })
    );
}

#[test]
fn evaluates_monitor_modes_safe_mode_and_crossfade_curves() {
    let tape = armed_tape_track(1);
    assert_eq!(
        resolve_monitor_source(&tape, PunchPhase::PreRoll),
        (MonitorSource::Playback, false)
    );
    assert_eq!(
        resolve_monitor_source(&tape, PunchPhase::PunchIn),
        (MonitorSource::LiveInput, true)
    );
    assert_eq!(
        resolve_monitor_source(&tape, PunchPhase::PostRoll),
        (MonitorSource::Playback, false)
    );

    let safe_track = TrackPunchProfile {
        track_id: 2,
        armed: true,
        monitor_mode: MonitorMode::TapeAuto,
        cue_input_ratio_bps: 5_000,
        safe_mode: true,
    };
    assert_eq!(
        resolve_monitor_source(&safe_track, PunchPhase::PunchIn),
        (MonitorSource::Playback, false)
    );

    let blend_track = TrackPunchProfile {
        track_id: 3,
        armed: true,
        monitor_mode: MonitorMode::CueMixBlend,
        cue_input_ratio_bps: 6_000,
        safe_mode: false,
    };
    assert_eq!(
        resolve_monitor_source(&blend_track, PunchPhase::PunchIn),
        (
            MonitorSource::Blended {
                input_ratio_bps: 6_000
            },
            true
        )
    );

    let off_track = TrackPunchProfile {
        track_id: 4,
        armed: true,
        monitor_mode: MonitorMode::Off,
        cue_input_ratio_bps: 0,
        safe_mode: false,
    };
    assert_eq!(
        resolve_monitor_source(&off_track, PunchPhase::PunchIn),
        (MonitorSource::Muted, true)
    );

    assert_eq!(
        resolve_crossfade_gain_bps(CrossfadeCurve::Linear, 5_000),
        5_000
    );
    assert_eq!(
        resolve_crossfade_gain_bps(CrossfadeCurve::EqualPower, 2_500),
        5_000
    );
    assert_eq!(
        resolve_crossfade_gain_bps(CrossfadeCurve::SCurve, 5_000),
        5_000
    );
    assert_eq!(
        resolve_crossfade_gain_bps(CrossfadeCurve::SCurve, 10_000),
        10_000
    );
}

#[test]
fn builds_multi_track_plan_evaluates_fade_and_manual_stop() {
    let cfg = base_config();
    let tracks = vec![
        armed_tape_track(10),
        TrackPunchProfile {
            track_id: 20,
            armed: true,
            monitor_mode: MonitorMode::AlwaysInput,
            cue_input_ratio_bps: 0,
            safe_mode: true,
        },
    ];
    let plan = build_punch_plan(&cfg, &tracks);
    assert!(plan.is_ok());
    if let Ok(report) = plan {
        assert!(report.armed_tracks.contains(&10));
        assert!(report.safe_blocked_tracks.contains(&20));
        assert_eq!(report.track_event_counts.get(&10), Some(&4));
        assert_eq!(report.track_event_counts.get(&20), Some(&4));

        let mut map = BTreeMap::new();
        for t in &tracks {
            map.insert(t.track_id, t.clone());
        }
        let mid_fade = evaluate_frame_states(&cfg, &report.window, &map, 96_240);
        assert_eq!(mid_fade.get(&10).map(|s| s.input_gain_bps), Some(5_000));
        assert_eq!(mid_fade.get(&10).map(|s| s.playback_gain_bps), Some(5_000));
        assert_eq!(mid_fade.get(&10).map(|s| s.recording_active), Some(true));
        assert_eq!(mid_fade.get(&20).map(|s| s.recording_active), Some(false));

        let stops = apply_manual_stop(150_000, &map);
        assert_eq!(stops.len(), 2);
        assert!(
            stops
                .iter()
                .all(|e| e.trigger == RollSwitchTrigger::ManualStop && !e.recording_active)
        );
    }
}

#[test]
fn error_display_is_simplified_chinese_and_rejects_bad_tracks() {
    let cfg = base_config();
    assert_eq!(
        build_punch_plan(&cfg, &[]),
        Err(PunchSpecError::EmptyTrackSet)
    );
    let dup = vec![armed_tape_track(7), armed_tape_track(7)];
    assert_eq!(
        build_punch_plan(&cfg, &dup),
        Err(PunchSpecError::DuplicateTrack { track_id: 7 })
    );
    let mut bad_ratio = armed_tape_track(9);
    bad_ratio.cue_input_ratio_bps = 12_000;
    assert_eq!(
        build_punch_plan(&cfg, &[bad_ratio]),
        Err(PunchSpecError::InvalidBlendRatio { bps: 12_000 })
    );
    let msg = format!("{}", PunchSpecError::InvalidSampleRate);
    assert!(msg.contains("采样率"));
}
