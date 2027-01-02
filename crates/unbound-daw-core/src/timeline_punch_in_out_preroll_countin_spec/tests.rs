use super::*;

fn sample_tempo_map_4_4() -> TempoTimeSigMap {
    let ts = match TimeSignature::new(4, 4) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "初始化拍号失败：{}", err);
            fallback_ts_4_4()
        }
    };
    let seg = match TempoSegment::new(0, 120_000, ts) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "初始化速度段失败：{}", err);
            TempoSegment {
                start_bar: 0,
                bpm_millibpm: 120_000,
                time_signature: ts,
            }
        }
    };
    match TempoTimeSigMap::new(48_000, vec![seg]) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "初始化速度映射失败：{}", err);
            TempoTimeSigMap::new(48_000, vec![seg])
                .ok()
                .into_iter()
                .next()
                .map_or_else(
                    || {
                        TempoTimeSigMap::new(48_000, vec![seg])
                            .err()
                            .map_or_else(|| loop {}, |_| loop {})
                    },
                    |v| v,
                )
        }
    }
}

fn fallback_ts_4_4() -> TimeSignature {
    TimeSignature {
        numerator: 4,
        denominator: 4,
    }
}

fn default_armed_track(track_id: u32, mode: MonitoringMode) -> TrackArmState {
    TrackArmState {
        track_id,
        armed: true,
        input_channel: 1,
        monitoring_mode: mode,
        punch_exempt: false,
        solo_safe: false,
    }
}

fn base_request() -> PunchScheduleRequest {
    let tempo_map = sample_tempo_map_4_4();
    let punch_in = tempo_map.bar_to_sample(4);
    let punch_out = tempo_map.bar_to_sample(8);
    PunchScheduleRequest {
        tempo_map,
        punch_range: PunchRange {
            punch_in_sample: punch_in,
            punch_out_sample: punch_out,
            auto_punch_in: true,
            auto_punch_out: true,
        },
        cycle_range: CycleRange {
            start_sample: punch_in,
            end_sample: punch_out,
            enabled: false,
            max_passes: 1,
        },
        cycle_mode: CyclePunchInteractionMode::StrictIntersection,
        roll_config: PreRollPostRollConfig {
            pre_roll_enabled: true,
            pre_roll_duration: RollDuration::Bars(2),
            pre_roll_policy: PreRollBoundaryPolicy::ClampAtZero,
            post_roll_enabled: true,
            post_roll_duration: RollDuration::Bars(1),
        },
        count_in: CountInConfig {
            enabled: true,
            bars: 1,
            only_while_recording: true,
            click_during_preroll: true,
            accent_downbeat: true,
        },
        crossfade: PunchCrossfadeConfig {
            in_samples: 480,
            out_samples: 480,
            curve: CrossfadeCurve::EqualPower,
            pre_boundary_bias_ratio_permille: 500,
        },
        track_states: vec![default_armed_track(1, MonitoringMode::TapeAutoInput)],
    }
}

#[test]
fn test_count_in_metronome_accents_across_time_signatures() {
    let ts_4_4 = TimeSignature::new(4, 4);
    assert!(ts_4_4.is_ok());
    let ts_6_8 = TimeSignature::new(6, 8);
    assert!(ts_6_8.is_ok());

    if let (Ok(ts0), Ok(ts1)) = (ts_4_4, ts_6_8) {
        assert!(!ts0.is_compound());
        assert!(ts1.is_compound());
        assert_eq!(ts0.beat_accent(0), MetronomeAccent::Downbeat);
        assert_eq!(ts0.beat_accent(2), MetronomeAccent::SecondaryAccent);
        assert_eq!(ts0.beat_accent(1), MetronomeAccent::SubBeat);
        assert_eq!(ts1.beat_accent(0), MetronomeAccent::Downbeat);
        assert_eq!(ts1.beat_accent(3), MetronomeAccent::SecondaryAccent);
        assert_eq!(ts1.beat_accent(4), MetronomeAccent::SubBeat);

        if let (Ok(seg0), Ok(seg1)) = (
            TempoSegment::new(0, 120_000, ts0),
            TempoSegment::new(2, 120_000, ts1),
        ) {
            if let Ok(map) = TempoTimeSigMap::new(48_000, vec![seg0, seg1]) {
                assert_eq!(map.sample_rate(), 48_000);
                let mut req = base_request();
                req.tempo_map = map;
                req.punch_range.punch_in_sample = req.tempo_map.bar_to_sample(3);
                req.punch_range.punch_out_sample = req.tempo_map.bar_to_sample(5);
                req.roll_config.pre_roll_enabled = false;
                req.count_in.bars = 2;

                let result = plan_punch_recording(&req);
                assert!(result.is_ok());
                if let Ok(plan) = result {
                    assert!(plan.count_in_plan.enabled);
                    assert_eq!(plan.count_in_plan.events.len(), 10);
                    assert_eq!(plan.count_in_plan.events[0].bar_index, 1);
                    assert_eq!(
                        plan.count_in_plan.events[0].accent,
                        MetronomeAccent::Downbeat
                    );
                    assert_eq!(plan.count_in_plan.events[4].bar_index, 2);
                    assert_eq!(
                        plan.count_in_plan.events[4].accent,
                        MetronomeAccent::Downbeat
                    );
                    assert_eq!(
                        plan.count_in_plan.events[7].accent,
                        MetronomeAccent::SecondaryAccent
                    );
                    assert!(plan.count_in_plan.events[0].is_audible);
                    assert!(plan.count_in_plan.start_sample < plan.count_in_plan.anchor_sample);
                    assert_eq!(
                        plan.count_in_plan.anchor_sample - plan.count_in_plan.start_sample,
                        plan.count_in_plan.total_samples as i64
                    );
                }
            } else {
                assert!(false, "构建双段速度映射失败");
            }
        }
    }
}

#[test]
fn test_pre_roll_zero_boundary_clamp_allow_negative_and_reject() {
    let mut req = base_request();
    req.count_in.enabled = false;
    req.punch_range.punch_in_sample = req.tempo_map.bar_to_sample(1);
    req.punch_range.punch_out_sample = req.tempo_map.bar_to_sample(3);
    req.roll_config.pre_roll_duration = RollDuration::Bars(2);

    req.roll_config.pre_roll_policy = PreRollBoundaryPolicy::ClampAtZero;
    let clamped = plan_punch_recording(&req);
    assert!(clamped.is_ok());
    if let Ok(plan) = clamped {
        assert!(plan.roll_plan.was_clamped_at_zero);
        assert_eq!(plan.roll_plan.effective_pre_roll_start, 0);
        assert!(plan.roll_plan.nominal_pre_roll_start < 0);
        assert_eq!(
            plan.roll_plan.clamped_samples,
            plan.roll_plan.nominal_pre_roll_start.saturating_neg() as u64
        );
        assert_eq!(
            plan.roll_plan.effective_pre_roll_samples,
            req.punch_range.punch_in_sample as u64
        );
    }

    req.roll_config.pre_roll_policy = PreRollBoundaryPolicy::AllowNegativeLeadIn {
        max_negative_samples: 200_000,
    };
    let negative_ok = plan_punch_recording(&req);
    assert!(negative_ok.is_ok());
    if let Ok(plan) = negative_ok {
        assert!(!plan.roll_plan.was_clamped_at_zero);
        assert_eq!(plan.roll_plan.effective_pre_roll_start, -96_000);
        assert_eq!(plan.transport_start_sample, -96_000);
    }

    req.roll_config.pre_roll_policy = PreRollBoundaryPolicy::AllowNegativeLeadIn {
        max_negative_samples: 10_000,
    };
    let negative_overflow = plan_punch_recording(&req);
    assert!(matches!(
        negative_overflow,
        Err(PunchScheduleError::PreRollExceedsNegativeFloor { .. })
    ));

    req.roll_config.pre_roll_policy = PreRollBoundaryPolicy::RejectBeforeZero;
    let rejected = plan_punch_recording(&req);
    assert!(matches!(
        rejected,
        Err(PunchScheduleError::PreRollCrossesZero { .. })
    ));
}

#[test]
fn test_auto_punch_crossfade_curves_and_overlap_clamping() {
    let lin_mid = evaluate_fade_in_ppm(500_000, CrossfadeCurve::Linear);
    assert_eq!(lin_mid.existing_track_ppm, 500_000);
    assert_eq!(lin_mid.recorded_input_ppm, 500_000);

    let ep_mid = evaluate_fade_in_ppm(500_000, CrossfadeCurve::EqualPower);
    assert!(ep_mid.recorded_input_ppm > 700_000 && ep_mid.recorded_input_ppm < 715_000);
    assert!(ep_mid.existing_track_ppm > 700_000 && ep_mid.existing_track_ppm < 715_000);

    let sc_start = evaluate_fade_in_ppm(0, CrossfadeCurve::SCurve);
    let sc_end = evaluate_fade_in_ppm(1_000_000, CrossfadeCurve::SCurve);
    assert_eq!(sc_start.existing_track_ppm, 1_000_000);
    assert_eq!(sc_start.recorded_input_ppm, 0);
    assert_eq!(sc_end.existing_track_ppm, 0);
    assert_eq!(sc_end.recorded_input_ppm, 1_000_000);

    let out_start = evaluate_fade_out_ppm(0, CrossfadeCurve::Linear);
    let out_end = evaluate_fade_out_ppm(1_000_000, CrossfadeCurve::Linear);
    assert_eq!(out_start.recorded_input_ppm, 1_000_000);
    assert_eq!(out_end.existing_track_ppm, 1_000_000);

    let mut req = base_request();
    req.punch_range.punch_in_sample = 10_000;
    req.punch_range.punch_out_sample = 10_200;
    req.crossfade = PunchCrossfadeConfig {
        in_samples: 600,
        out_samples: 600,
        curve: CrossfadeCurve::SCurve,
        pre_boundary_bias_ratio_permille: 500,
    };

    let res = plan_punch_recording(&req);
    assert!(res.is_ok());
    if let Ok(plan) = res {
        assert!(plan.crossfade_plan.was_shortened_for_overlap);
        assert!(
            plan.crossfade_plan.punch_in_window.end_sample
                <= plan.crossfade_plan.punch_out_window.start_sample
        );
        let before_gain = plan.crossfade_gains_at(plan.transport_start_sample);
        assert_eq!(before_gain.existing_track_ppm, 1_000_000);
        assert_eq!(before_gain.recorded_input_ppm, 0);
        let mid_in = plan.crossfade_plan.punch_in_window.start_sample + 100;
        let in_gain = plan.crossfade_gains_at(mid_in);
        assert!(in_gain.recorded_input_ppm > 0 && in_gain.existing_track_ppm > 0);
        let mid_out = plan.crossfade_plan.punch_out_window.start_sample + 100;
        let out_gain = plan.crossfade_gains_at(mid_out);
        assert!(out_gain.recorded_input_ppm > 0 && out_gain.existing_track_ppm > 0);
    }
}

#[test]
fn test_cycle_punch_interaction_modes_and_take_lanes() {
    let mut req = base_request();
    req.punch_range.punch_in_sample = 100_000;
    req.punch_range.punch_out_sample = 300_000;
    req.cycle_range = CycleRange {
        start_sample: 150_000,
        end_sample: 350_000,
        enabled: true,
        max_passes: 3,
    };
    req.cycle_mode = CyclePunchInteractionMode::PerPassPunchWithTakeLanes;

    let res = plan_punch_recording(&req);
    assert!(res.is_ok());
    if let Ok(plan) = res {
        assert_eq!(plan.active_punch_in_sample, 150_000);
        assert_eq!(plan.active_punch_out_sample, 300_000);
        assert_eq!(plan.cycle_passes.len(), 3);
        assert!(plan.cycle_passes[0].has_count_in);
        assert!(plan.cycle_passes[0].has_pre_roll);
        assert!(!plan.cycle_passes[0].has_post_roll);
        assert!(!plan.cycle_passes[1].has_count_in);
        assert!(!plan.cycle_passes[1].has_pre_roll);
        assert!(!plan.cycle_passes[1].has_post_roll);
        assert!(plan.cycle_passes[2].has_post_roll);
        assert_eq!(plan.cycle_passes[2].take_lane_id, 3);
    }

    req.cycle_mode = CyclePunchInteractionMode::PunchOnFirstPassThenLoop;
    let first_pass_mode = plan_punch_recording(&req);
    assert!(first_pass_mode.is_ok());
    if let Ok(plan) = first_pass_mode {
        assert!(plan.cycle_passes[0].punch_active);
        assert_eq!(plan.cycle_passes[0].record_end_sample, 300_000);
        assert!(!plan.cycle_passes[1].punch_active);
        assert_eq!(plan.cycle_passes[1].record_start_sample, 150_000);
        assert_eq!(plan.cycle_passes[1].record_end_sample, 350_000);
    }

    req.cycle_range.start_sample = 400_000;
    req.cycle_range.end_sample = 500_000;
    req.cycle_mode = CyclePunchInteractionMode::StrictIntersection;
    let disjoint = plan_punch_recording(&req);
    assert!(matches!(
        disjoint,
        Err(PunchScheduleError::DisjointCycleAndPunch { .. })
    ));
}

#[test]
fn test_auto_input_monitoring_state_machine_and_transitions() {
    let req = base_request();
    let res = plan_punch_recording(&req);
    assert!(res.is_ok());
    if let Ok(plan) = res {
        let count_in_sample = plan.count_in_plan.start_sample + 10;
        assert_eq!(
            plan.phase_at_sample(count_in_sample),
            TransportPhase::CountIn
        );
        assert_eq!(
            plan.monitoring_source_at(1, count_in_sample),
            Ok(MonitoringSource::ExistingTrackPlayback)
        );

        let pre_roll_sample = plan.roll_plan.effective_pre_roll_start + 10;
        assert_eq!(
            plan.phase_at_sample(pre_roll_sample),
            TransportPhase::PreRoll
        );
        assert_eq!(
            plan.monitoring_source_at(1, pre_roll_sample),
            Ok(MonitoringSource::ExistingTrackPlayback)
        );

        let fade_in_sample = plan.crossfade_plan.punch_in_window.start_sample + 10;
        assert_eq!(
            plan.phase_at_sample(fade_in_sample),
            TransportPhase::PunchInCrossfade
        );
        assert_eq!(
            plan.monitoring_source_at(1, fade_in_sample),
            Ok(MonitoringSource::CrossfadeBlend)
        );

        let active_rec_sample = (plan.active_punch_in_sample + plan.active_punch_out_sample) / 2;
        assert_eq!(
            plan.phase_at_sample(active_rec_sample),
            TransportPhase::RecordingActive
        );
        assert_eq!(
            plan.monitoring_source_at(1, active_rec_sample),
            Ok(MonitoringSource::LiveInput)
        );
        let active_gains = plan.crossfade_gains_at(active_rec_sample);
        assert_eq!(active_gains.recorded_input_ppm, 1_000_000);
        assert_eq!(active_gains.existing_track_ppm, 0);

        let fade_out_sample = plan.crossfade_plan.punch_out_window.start_sample + 10;
        assert_eq!(
            plan.phase_at_sample(fade_out_sample),
            TransportPhase::PunchOutCrossfade
        );
        assert_eq!(
            plan.monitoring_source_at(1, fade_out_sample),
            Ok(MonitoringSource::CrossfadeBlend)
        );

        let post_roll_sample = plan.roll_plan.post_roll_end_sample - 10;
        assert_eq!(
            plan.phase_at_sample(post_roll_sample),
            TransportPhase::PostRoll
        );
        assert_eq!(
            plan.monitoring_source_at(1, post_roll_sample),
            Ok(MonitoringSource::ExistingTrackPlayback)
        );

        assert_eq!(
            plan.phase_at_sample(plan.transport_end_sample),
            TransportPhase::Stopped
        );
        assert_eq!(
            plan.monitoring_source_at(1, plan.transport_end_sample),
            Ok(MonitoringSource::Silent)
        );

        let transitions = plan.track_monitoring_transitions(1);
        assert!(transitions.is_ok());
        if let Ok(list) = transitions {
            assert_eq!(list.len(), 6);
            assert_eq!(list[0].to_source, MonitoringSource::ExistingTrackPlayback);
            assert_eq!(list[1].to_source, MonitoringSource::CrossfadeBlend);
            assert_eq!(list[2].to_source, MonitoringSource::LiveInput);
            assert_eq!(list[3].to_source, MonitoringSource::CrossfadeBlend);
            assert_eq!(list[4].to_source, MonitoringSource::ExistingTrackPlayback);
            assert_eq!(list[5].to_source, MonitoringSource::Silent);
        }
    }
}

#[test]
fn test_multi_track_arm_snapshot_and_monitoring_modes() {
    let mut req = base_request();
    req.track_states = vec![
        TrackArmState {
            track_id: 10,
            armed: true,
            input_channel: 1,
            monitoring_mode: MonitoringMode::TapeAutoInput,
            punch_exempt: false,
            solo_safe: false,
        },
        TrackArmState {
            track_id: 20,
            armed: true,
            input_channel: 2,
            monitoring_mode: MonitoringMode::TapeAutoInput,
            punch_exempt: true,
            solo_safe: true,
        },
        TrackArmState {
            track_id: 30,
            armed: true,
            input_channel: 3,
            monitoring_mode: MonitoringMode::InputAlways,
            punch_exempt: false,
            solo_safe: false,
        },
        TrackArmState {
            track_id: 40,
            armed: false,
            input_channel: 4,
            monitoring_mode: MonitoringMode::InputAlways,
            punch_exempt: false,
            solo_safe: false,
        },
        TrackArmState {
            track_id: 50,
            armed: false,
            input_channel: 5,
            monitoring_mode: MonitoringMode::Off,
            punch_exempt: false,
            solo_safe: false,
        },
        TrackArmState {
            track_id: 60,
            armed: true,
            input_channel: 6,
            monitoring_mode: MonitoringMode::PlaybackOnly,
            punch_exempt: false,
            solo_safe: false,
        },
    ];

    let res = plan_punch_recording(&req);
    assert!(res.is_ok());
    if let Ok(plan) = res {
        assert_eq!(plan.arm_snapshot.armed_track_ids.len(), 4);
        assert_eq!(plan.arm_snapshot.punch_active_track_ids.len(), 3);
        assert!(plan.arm_snapshot.exempt_track_ids.contains(&20));

        let mid_rec = (plan.active_punch_in_sample + plan.active_punch_out_sample) / 2;
        assert_eq!(
            plan.monitoring_source_at(10, mid_rec),
            Ok(MonitoringSource::LiveInput)
        );
        assert_eq!(
            plan.monitoring_source_at(20, mid_rec),
            Ok(MonitoringSource::ExistingTrackPlayback)
        );
        assert_eq!(
            plan.monitoring_source_at(30, plan.roll_plan.effective_pre_roll_start + 1),
            Ok(MonitoringSource::LiveInput)
        );
        assert_eq!(
            plan.monitoring_source_at(40, mid_rec),
            Ok(MonitoringSource::ExistingTrackPlayback)
        );
        assert_eq!(
            plan.monitoring_source_at(50, mid_rec),
            Ok(MonitoringSource::Silent)
        );
        assert_eq!(
            plan.monitoring_source_at(60, mid_rec),
            Ok(MonitoringSource::ExistingTrackPlayback)
        );
        assert!(matches!(
            plan.monitoring_source_at(999, mid_rec),
            Err(PunchScheduleError::TrackNotFound { track_id: 999 })
        ));
        assert!(matches!(
            plan.track_monitoring_transitions(999),
            Err(PunchScheduleError::TrackNotFound { track_id: 999 })
        ));
    }
}

#[test]
fn test_zero_crossfade_and_beats_samples_roll_durations() {
    let mut req = base_request();
    req.count_in.enabled = false;
    req.roll_config.pre_roll_duration = RollDuration::Beats(2);
    req.roll_config.post_roll_duration = RollDuration::Samples(12_000);
    req.crossfade = PunchCrossfadeConfig {
        in_samples: 0,
        out_samples: 0,
        curve: CrossfadeCurve::Linear,
        pre_boundary_bias_ratio_permille: 500,
    };

    let res = plan_punch_recording(&req);
    assert!(res.is_ok());
    if let Ok(plan) = res {
        assert_eq!(plan.roll_plan.effective_pre_roll_samples, 48_000);
        assert_eq!(plan.roll_plan.effective_post_roll_samples, 12_000);
        assert_eq!(plan.crossfade_plan.punch_in_window.length_samples, 0);
        assert_eq!(plan.crossfade_plan.punch_out_window.length_samples, 0);
        assert_eq!(
            plan.phase_at_sample(plan.active_punch_in_sample - 1),
            TransportPhase::PreRoll
        );
        assert_eq!(
            plan.phase_at_sample(plan.active_punch_in_sample),
            TransportPhase::RecordingActive
        );
        assert_eq!(
            plan.phase_at_sample(plan.active_punch_out_sample),
            TransportPhase::PostRoll
        );
    }
}

#[test]
fn test_invalid_configurations_return_chinese_errors() {
    let mut err_list: Vec<PunchScheduleError> = Vec::new();

    if let Err(e) = TimeSignature::new(0, 4) {
        err_list.push(e);
    }
    if let Err(e) = TimeSignature::new(4, 3) {
        err_list.push(e);
    }
    if let Ok(ts) = TimeSignature::new(4, 4) {
        if let Err(e) = TempoSegment::new(0, 5_000, ts) {
            err_list.push(e);
        }
        if let Ok(seg1) = TempoSegment::new(1, 120_000, ts) {
            if let Err(e) = TempoTimeSigMap::new(0, vec![seg1]) {
                err_list.push(e);
            }
            if let Err(e) = TempoTimeSigMap::new(48_000, Vec::new()) {
                err_list.push(e);
            }
            if let Err(e) = TempoTimeSigMap::new(48_000, vec![seg1]) {
                err_list.push(e);
            }
        }
    }

    let mut bad_punch = base_request();
    bad_punch.punch_range.punch_out_sample = bad_punch.punch_range.punch_in_sample;
    if let Err(e) = plan_punch_recording(&bad_punch) {
        err_list.push(e);
    }

    let mut bad_bias = base_request();
    bad_bias.crossfade.pre_boundary_bias_ratio_permille = 1_001;
    if let Err(e) = plan_punch_recording(&bad_bias) {
        err_list.push(e);
    }

    let mut bad_count_in = base_request();
    bad_count_in.count_in.bars = 0;
    if let Err(e) = plan_punch_recording(&bad_count_in) {
        err_list.push(e);
    }

    let mut bad_cycle = base_request();
    bad_cycle.cycle_range.enabled = true;
    bad_cycle.cycle_range.start_sample = 500;
    bad_cycle.cycle_range.end_sample = 400;
    if let Err(e) = plan_punch_recording(&bad_cycle) {
        err_list.push(e);
    }

    let mut bad_passes = base_request();
    bad_passes.cycle_range.enabled = true;
    bad_passes.cycle_range.max_passes = 0;
    if let Err(e) = plan_punch_recording(&bad_passes) {
        err_list.push(e);
    }

    let mut no_armed = base_request();
    no_armed.track_states = vec![TrackArmState {
        track_id: 1,
        armed: false,
        input_channel: 1,
        monitoring_mode: MonitoringMode::TapeAutoInput,
        punch_exempt: false,
        solo_safe: false,
    }];
    if let Err(e) = plan_punch_recording(&no_armed) {
        err_list.push(e);
    }

    assert_eq!(err_list.len(), 12);
    for err in err_list {
        let msg = format!("{}", err);
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
