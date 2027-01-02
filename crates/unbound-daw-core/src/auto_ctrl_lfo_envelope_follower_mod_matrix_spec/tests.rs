use std::collections::BTreeMap;

use super::{
    AudioStereoBlock, AudioTapPoint, AudioTriggerTap, BeatDivision, ChannelExtractMode,
    CycleResolutionPolicy, EnvelopeCurve, EnvelopeDetectMode, EnvelopeFollowerConfig, LfoRateMode,
    LfoSourceConfig, LfoWaveform, ModMatrixConfig, ModMatrixEngine, ModMatrixError, ModRouteId,
    ModRouteSpec, ModSourceId, ModSourceKind, ModSourceParamKind, ModSourceSpec, ModSummationMode,
    ModTargetId, ModTargetSpec, ModTransferCurve, ParamScaling, RandomDistribution,
    RetriggerPolicy, RoutePolarity, SampleAndHoldConfig, SampleHoldClock, SidechainFilterBand,
    SourcePolarity, TargetClampPolicy, TimeSignature, TransportClockSnapshot, TriggerEvent,
};

fn clk(sample_pos: u64, beat_pos: f64, started: bool) -> TransportClockSnapshot {
    TransportClockSnapshot {
        sample_rate_hz: 48_000.0,
        bpm: 120.0,
        time_signature: TimeSignature::four_four(),
        sample_position: sample_pos,
        beat_position: beat_pos,
        block_frames: 480,
        is_playing: true,
        transport_just_started: started,
    }
}

fn lfo(id: u32, cfg: LfoSourceConfig) -> ModSourceSpec {
    ModSourceSpec {
        id: ModSourceId(id),
        label: format!("低频振荡器{}", id),
        kind: ModSourceKind::Lfo(cfg),
        enabled: true,
    }
}

fn env_src(id: u32, cfg: EnvelopeFollowerConfig) -> ModSourceSpec {
    ModSourceSpec {
        id: ModSourceId(id),
        label: format!("包络跟随器{}", id),
        kind: ModSourceKind::EnvelopeFollower(cfg),
        enabled: true,
    }
}

fn sh_src(id: u32, cfg: SampleAndHoldConfig) -> ModSourceSpec {
    ModSourceSpec {
        id: ModSourceId(id),
        label: format!("采样保持{}", id),
        kind: ModSourceKind::SampleAndHold(cfg),
        enabled: true,
    }
}

fn engine_with(cfg: ModMatrixConfig) -> ModMatrixEngine {
    match ModMatrixEngine::new(cfg) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            loop {}
        }
    }
}

fn route_plug(
    eng: &mut ModMatrixEngine,
    rid: u32,
    sid: u32,
    tid: ModTargetId,
    pol: RoutePolarity,
    depth: f64,
) {
    let r = ModRouteSpec::to_plugin(ModRouteId(rid), ModSourceId(sid), tid, pol, depth);
    assert!(eng.add_route(r).is_ok());
}

fn route_src(
    eng: &mut ModMatrixEngine,
    rid: u32,
    sid: u32,
    tsid: u32,
    param: ModSourceParamKind,
    pol: RoutePolarity,
    depth: f64,
) -> Result<super::TopologyValidationReport, ModMatrixError> {
    let r = ModRouteSpec::to_source_param(
        ModRouteId(rid),
        ModSourceId(sid),
        ModSourceId(tsid),
        param,
        pol,
        depth,
    );
    eng.add_route(r)
}

#[test]
fn tempo_sync_lfo_phase_advance_and_waveform_accuracy() {
    let mut eng = engine_with(ModMatrixConfig::default());
    let cfg = LfoSourceConfig {
        waveform: LfoWaveform::Sine,
        rate_mode: LfoRateMode::TempoSync(BeatDivision::Quarter),
        phase_offset_norm: 0.25,
        polarity: SourcePolarity::Bipolar,
        ..LfoSourceConfig::default()
    };
    assert!(eng.register_source(lfo(1, cfg)).is_ok());
    let tid = ModTargetId::new(1, 0, 10);
    assert!(
        eng.register_target(ModTargetSpec::normalized_default(tid, "截止频率", 0.5))
            .is_ok()
    );
    route_plug(&mut eng, 1, 1, tid, RoutePolarity::Bipolar, 0.4);

    let rep = match eng.process_block(&clk(0, 0.0, true), &BTreeMap::new(), &[]) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "块处理失败：{}", e);
            return;
        }
    };
    assert!((rep.source_outputs[&ModSourceId(1)] - 1.0).abs() < 1e-6);
    assert!((rep.target_outputs[&tid].final_value - 0.9).abs() < 1e-6);
    assert!(!rep.target_outputs[&tid].was_clamped);
}

#[test]
fn bipolar_unipolar_summation_and_clamp_policies() {
    let mut eng = engine_with(ModMatrixConfig::default());
    let sq = LfoSourceConfig {
        waveform: LfoWaveform::Square,
        rate_mode: LfoRateMode::FreeHz(1.0),
        polarity: SourcePolarity::Bipolar,
        ..LfoSourceConfig::default()
    };
    assert!(eng.register_source(lfo(1, sq.clone())).is_ok());
    assert!(eng.register_source(lfo(2, sq)).is_ok());

    let hard = ModTargetId::new(1, 0, 1);
    let fold = ModTargetId::new(1, 0, 2);
    let wrap = ModTargetId::new(1, 0, 3);
    let bounded = ModTargetId::new(1, 0, 4);

    for (tid, label, cp, sm) in [
        (
            hard,
            "硬钳位",
            TargetClampPolicy::HardClamp,
            ModSummationMode::Additive,
        ),
        (
            fold,
            "折叠限幅",
            TargetClampPolicy::FoldBack,
            ModSummationMode::Additive,
        ),
        (
            wrap,
            "环绕限幅",
            TargetClampPolicy::WrapAround,
            ModSummationMode::Additive,
        ),
        (
            bounded,
            "有界累加",
            TargetClampPolicy::HardClamp,
            ModSummationMode::BoundedSum {
                max_total_delta: 0.25,
            },
        ),
    ] {
        let spec = ModTargetSpec {
            clamp_policy: cp,
            summation_mode: sm,
            scaling: ParamScaling::Linear,
            ..ModTargetSpec::normalized_default(tid, label, 0.5)
        };
        assert!(eng.register_target(spec).is_ok());
    }

    route_plug(&mut eng, 1, 1, hard, RoutePolarity::Bipolar, 0.4);
    route_plug(&mut eng, 2, 2, hard, RoutePolarity::Unipolar, 0.5);
    route_plug(&mut eng, 3, 1, fold, RoutePolarity::Bipolar, 0.7);
    route_plug(&mut eng, 4, 1, wrap, RoutePolarity::Bipolar, 0.7);
    route_plug(&mut eng, 5, 1, bounded, RoutePolarity::Bipolar, 0.4);
    route_plug(&mut eng, 6, 2, bounded, RoutePolarity::Bipolar, 0.4);

    let rep = match eng.process_block(&clk(0, 0.0, false), &BTreeMap::new(), &[]) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "处理失败：{}", e);
            return;
        }
    };
    assert!((rep.target_outputs[&hard].final_value - 1.0).abs() < 1e-6);
    assert!(rep.target_outputs[&hard].was_clamped);
    assert!((rep.target_outputs[&fold].final_value - 0.8).abs() < 1e-6);
    assert!((rep.target_outputs[&wrap].final_value - 0.2).abs() < 1e-6);
    assert!((rep.target_outputs[&bounded].final_value - 0.75).abs() < 1e-6);
    assert_eq!(rep.clamped_target_count, 3);
}

#[test]
fn average_and_max_abs_summation_modes() {
    let mut eng = engine_with(ModMatrixConfig::default());
    let sq = LfoSourceConfig {
        waveform: LfoWaveform::Square,
        rate_mode: LfoRateMode::FreeHz(1.0),
        polarity: SourcePolarity::Bipolar,
        ..LfoSourceConfig::default()
    };
    assert!(eng.register_source(lfo(1, sq.clone())).is_ok());
    assert!(eng.register_source(lfo(2, sq)).is_ok());

    let avg_id = ModTargetId::new(1, 0, 11);
    let max_id = ModTargetId::new(1, 0, 12);
    assert!(
        eng.register_target(ModTargetSpec {
            summation_mode: ModSummationMode::Average,
            ..ModTargetSpec::normalized_default(avg_id, "均分目标", 0.5)
        })
        .is_ok()
    );
    assert!(
        eng.register_target(ModTargetSpec {
            summation_mode: ModSummationMode::MaxAbs,
            ..ModTargetSpec::normalized_default(max_id, "最大绝对值目标", 0.5)
        })
        .is_ok()
    );

    route_plug(&mut eng, 1, 1, avg_id, RoutePolarity::Bipolar, 0.2);
    route_plug(&mut eng, 2, 2, avg_id, RoutePolarity::Bipolar, 0.4);
    route_plug(&mut eng, 3, 1, max_id, RoutePolarity::Bipolar, 0.15);
    route_plug(&mut eng, 4, 2, max_id, RoutePolarity::Bipolar, -0.35);

    let rep = match eng.process_block(&clk(0, 0.0, false), &BTreeMap::new(), &[]) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "处理失败：{}", e);
            return;
        }
    };
    assert!((rep.target_outputs[&avg_id].final_value - 0.8).abs() < 1e-6);
    assert!((rep.target_outputs[&max_id].final_value - 0.15).abs() < 1e-6);
}

#[test]
fn audio_envelope_follower_ducking_and_transient_retrigger() {
    let mut eng = engine_with(ModMatrixConfig::default());
    let tap = AudioTriggerTap::new(
        2,
        AudioTapPoint::SidechainBus(1),
        ChannelExtractMode::MaxPeak,
    );
    let env_cfg = EnvelopeFollowerConfig {
        audio_tap: tap,
        detect_mode: EnvelopeDetectMode::Peak,
        sidechain_filter: SidechainFilterBand::FullBand,
        threshold_db: -20.0,
        attack_ms: 1.0,
        hold_ms: 5.0,
        release_ms: 40.0,
        transient_delta_threshold: 0.15,
        curve: EnvelopeCurve::Linear,
        polarity: SourcePolarity::Unipolar,
        ..EnvelopeFollowerConfig::default()
    };
    assert!(eng.register_source(env_src(10, env_cfg)).is_ok());

    let lfo_cfg = LfoSourceConfig {
        waveform: LfoWaveform::SawUp,
        rate_mode: LfoRateMode::FreeHz(2.0),
        retrigger: RetriggerPolicy::AudioTransient {
            trigger_source_id: ModSourceId(10),
            holdoff_ms: 30.0,
        },
        polarity: SourcePolarity::Unipolar,
        ..LfoSourceConfig::default()
    };
    assert!(eng.register_source(lfo(11, lfo_cfg)).is_ok());

    let tid = ModTargetId::new(1, 0, 7);
    assert!(
        eng.register_target(ModTargetSpec::normalized_default(tid, "闪避增益", 1.0))
            .is_ok()
    );
    route_plug(&mut eng, 10, 10, tid, RoutePolarity::Unipolar, -0.6);

    assert!(
        eng.process_block(&clk(0, 0.0, false), &BTreeMap::new(), &[])
            .is_ok()
    );
    let mut audio = BTreeMap::new();
    audio.insert(tap, AudioStereoBlock::mono(vec![0.85; 480]));
    let r1 = match eng.process_block(&clk(480, 0.02, false), &audio, &[]) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "侧链块处理失败：{}", e);
            return;
        }
    };
    assert!(r1.transient_triggers.contains(&ModSourceId(10)));
    assert_eq!(r1.retrigger_events.len(), 1);
    assert_eq!(r1.retrigger_events[0].source_id, ModSourceId(11));
    assert!(r1.target_outputs[&tid].final_value < 0.65);
}

#[test]
fn cycle_detection_reject_bypass_and_delay_policies() {
    let mut strict = engine_with(ModMatrixConfig {
        cycle_policy: CycleResolutionPolicy::Reject,
        ..ModMatrixConfig::default()
    });
    assert!(
        strict
            .register_source(lfo(1, LfoSourceConfig::default()))
            .is_ok()
    );
    assert!(
        strict
            .register_source(lfo(2, LfoSourceConfig::default()))
            .is_ok()
    );
    assert!(
        route_src(
            &mut strict,
            1,
            1,
            2,
            ModSourceParamKind::RateScale,
            RoutePolarity::Bipolar,
            0.5
        )
        .is_ok()
    );
    let err = route_src(
        &mut strict,
        2,
        2,
        1,
        ModSourceParamKind::RateScale,
        RoutePolarity::Bipolar,
        0.5,
    );
    assert!(matches!(
        err,
        Err(ModMatrixError::ModulationCycleDetected { .. })
    ));
    assert_eq!(strict.route_count(), 1);

    let mut bypass = engine_with(ModMatrixConfig {
        cycle_policy: CycleResolutionPolicy::BypassCycleEdges,
        ..ModMatrixConfig::default()
    });
    assert!(
        bypass
            .register_source(lfo(1, LfoSourceConfig::default()))
            .is_ok()
    );
    assert!(
        bypass
            .register_source(lfo(2, LfoSourceConfig::default()))
            .is_ok()
    );
    assert!(
        route_src(
            &mut bypass,
            1,
            1,
            2,
            ModSourceParamKind::RateScale,
            RoutePolarity::Bipolar,
            0.5
        )
        .is_ok()
    );
    if let Ok(rep) = route_src(
        &mut bypass,
        2,
        2,
        1,
        ModSourceParamKind::RateScale,
        RoutePolarity::Bipolar,
        0.5,
    ) {
        assert!(!rep.is_acyclic);
        assert!(rep.bypassed_cycle_routes.contains(&ModRouteId(2)));
    } else {
        assert!(false, "旁路策略不应报错");
    }

    let mut delayed = engine_with(ModMatrixConfig {
        cycle_policy: CycleResolutionPolicy::DelayByOneBlock,
        delayed_feedback_gain_limit: 0.75,
        ..ModMatrixConfig::default()
    });
    assert!(
        delayed
            .register_source(lfo(1, LfoSourceConfig::default()))
            .is_ok()
    );
    assert!(
        delayed
            .register_source(lfo(2, LfoSourceConfig::default()))
            .is_ok()
    );
    assert!(
        route_src(
            &mut delayed,
            1,
            1,
            2,
            ModSourceParamKind::RateScale,
            RoutePolarity::Bipolar,
            0.5
        )
        .is_ok()
    );
    if let Ok(rep) = route_src(
        &mut delayed,
        2,
        2,
        1,
        ModSourceParamKind::RateScale,
        RoutePolarity::Bipolar,
        0.5,
    ) {
        assert!(rep.delayed_feedback_routes.contains(&ModRouteId(2)));
    } else {
        assert!(false, "延迟策略不应报错");
    }
    assert!(
        delayed
            .process_block(&clk(0, 0.0, true), &BTreeMap::new(), &[])
            .is_ok()
    );
}

#[test]
fn audio_track_feedback_conflict_blocked_or_warned() {
    let tap = AudioTriggerTap::new(5, AudioTapPoint::PostFader, ChannelExtractMode::MonoSum);
    let env_cfg = EnvelopeFollowerConfig {
        audio_tap: tap,
        ..EnvelopeFollowerConfig::default()
    };
    let same_tid = ModTargetId::new(5, 0, 2);

    let mut strict = engine_with(ModMatrixConfig {
        reject_audio_track_feedback: true,
        ..ModMatrixConfig::default()
    });
    assert!(strict.register_source(env_src(1, env_cfg.clone())).is_ok());
    assert!(
        strict
            .register_target(ModTargetSpec::normalized_default(same_tid, "同轨增益", 0.5))
            .is_ok()
    );
    let r = ModRouteSpec::to_plugin(
        ModRouteId(1),
        ModSourceId(1),
        same_tid,
        RoutePolarity::Unipolar,
        0.5,
    );
    assert!(matches!(
        strict.add_route(r.clone()),
        Err(ModMatrixError::AudioTrackFeedbackLoop { track_id: 5, .. })
    ));

    let mut warn_only = engine_with(ModMatrixConfig {
        reject_audio_track_feedback: false,
        ..ModMatrixConfig::default()
    });
    assert!(warn_only.register_source(env_src(1, env_cfg)).is_ok());
    assert!(
        warn_only
            .register_target(ModTargetSpec::normalized_default(same_tid, "同轨增益", 0.5))
            .is_ok()
    );
    if let Ok(rep) = warn_only.add_route(r) {
        assert_eq!(rep.audio_feedback_conflicts.len(), 1);
        assert_eq!(rep.audio_feedback_conflicts[0].track_id, 5);
    } else {
        assert!(false, "告警模式不应拒绝");
    }
}

#[test]
fn bar_downbeat_grid_and_midi_retrigger_policies() {
    let mut eng = engine_with(ModMatrixConfig::default());
    let bar_lfo = LfoSourceConfig {
        waveform: LfoWaveform::SawUp,
        rate_mode: LfoRateMode::FreeHz(0.75),
        phase_offset_norm: 0.1,
        retrigger: RetriggerPolicy::BarDownbeat,
        polarity: SourcePolarity::Unipolar,
        ..LfoSourceConfig::default()
    };
    let grid_lfo = LfoSourceConfig {
        waveform: LfoWaveform::Triangle,
        rate_mode: LfoRateMode::FreeHz(1.2),
        retrigger: RetriggerPolicy::BeatGrid(BeatDivision::Quarter),
        ..LfoSourceConfig::default()
    };
    let midi_lfo = LfoSourceConfig {
        waveform: LfoWaveform::SawDown,
        rate_mode: LfoRateMode::FreeHz(1.5),
        retrigger: RetriggerPolicy::MidiNoteOn {
            track_id: Some(3),
            min_velocity: 40,
        },
        ..LfoSourceConfig::default()
    };
    assert!(eng.register_source(lfo(1, bar_lfo)).is_ok());
    assert!(eng.register_source(lfo(2, grid_lfo)).is_ok());
    assert!(eng.register_source(lfo(3, midi_lfo)).is_ok());

    if let Ok(r1) = eng.process_block(&clk(0, 0.0, true), &BTreeMap::new(), &[]) {
        assert_eq!(r1.retrigger_events.len(), 2);
    } else {
        assert!(false, "第1块失败");
    }

    let evs = vec![TriggerEvent::MidiNoteOn {
        track_id: 3,
        note: 60,
        velocity: 100,
    }];
    if let Ok(r2) = eng.process_block(&clk(480, 4.01, false), &BTreeMap::new(), &evs) {
        assert_eq!(r2.retrigger_events.len(), 3);
    } else {
        assert!(false, "第2块失败");
    }
    assert_eq!(eng.retrigger_history().len(), 5);
}

#[test]
fn sample_and_hold_deterministic_seed_and_via_modulation() {
    let build = || {
        let mut eng = engine_with(ModMatrixConfig::default());
        let sh_cfg = SampleAndHoldConfig {
            seed: 42_024,
            distribution: RandomDistribution::QuantizedSteps(5),
            clock: SampleHoldClock::RateMode(LfoRateMode::FreeHz(50.0)),
            glide_ms: 0.0,
            polarity: SourcePolarity::Bipolar,
            retrigger_seed_on_transport_start: true,
        };
        let via_lfo = LfoSourceConfig {
            waveform: LfoWaveform::Square,
            rate_mode: LfoRateMode::FreeHz(1.0),
            polarity: SourcePolarity::Unipolar,
            ..LfoSourceConfig::default()
        };
        assert!(eng.register_source(sh_src(1, sh_cfg)).is_ok());
        assert!(eng.register_source(lfo(2, via_lfo)).is_ok());
        let tid = ModTargetId::new(1, 1, 99);
        assert!(
            eng.register_target(ModTargetSpec::normalized_default(tid, "共振", 0.5))
                .is_ok()
        );
        let mut r = ModRouteSpec::to_plugin(
            ModRouteId(1),
            ModSourceId(1),
            tid,
            RoutePolarity::Bipolar,
            0.3,
        );
        r.via_source_id = Some(ModSourceId(2));
        r.via_depth = 0.5;
        r.curve = ModTransferCurve::Deadzone { radius: 0.05 };
        assert!(eng.add_route(r).is_ok());
        eng
    };

    let mut e1 = build();
    let mut e2 = build();
    for step in 0..8u64 {
        let c = clk(step * 480, (step as f64) * 0.02, step == 0);
        if let (Ok(r1), Ok(r2)) = (
            e1.process_block(&c, &BTreeMap::new(), &[]),
            e2.process_block(&c, &BTreeMap::new(), &[]),
        ) {
            assert_eq!(r1.state_fingerprint, r2.state_fingerprint);
        } else {
            assert!(false, "确定性重放块处理失败");
        }
    }
}

#[test]
fn non_finite_sidechain_audio_is_sanitized() {
    let mut eng = engine_with(ModMatrixConfig::default());
    let tap = AudioTriggerTap::new(9, AudioTapPoint::PreFader, ChannelExtractMode::MonoSum);
    let env_cfg = EnvelopeFollowerConfig {
        audio_tap: tap,
        sidechain_filter: SidechainFilterBand::BandPass {
            low_hz: 120.0,
            high_hz: 4_000.0,
        },
        detect_mode: EnvelopeDetectMode::Rms,
        ..EnvelopeFollowerConfig::default()
    };
    assert!(eng.register_source(env_src(1, env_cfg)).is_ok());

    let mut samples = vec![0.2; 480];
    samples[10] = f64::NAN;
    samples[20] = f64::INFINITY;
    let mut audio = BTreeMap::new();
    audio.insert(tap, AudioStereoBlock::mono(samples));

    if let Ok(rep) = eng.process_block(&clk(0, 0.0, false), &audio, &[]) {
        assert!(rep.non_finite_sanitized_count >= 4);
        assert!(rep.source_outputs[&ModSourceId(1)].is_finite());
    } else {
        assert!(false, "非有限采样不应报错");
    }
}

#[test]
fn transfer_curves_and_meta_modulation_ordering() {
    let mut eng = engine_with(ModMatrixConfig::default());
    let lfo1 = LfoSourceConfig {
        waveform: LfoWaveform::Square,
        rate_mode: LfoRateMode::FreeHz(1.0),
        polarity: SourcePolarity::Unipolar,
        ..LfoSourceConfig::default()
    };
    let lfo2 = LfoSourceConfig {
        waveform: LfoWaveform::Sine,
        rate_mode: LfoRateMode::FreeHz(2.0),
        phase_offset_norm: 0.25,
        polarity: SourcePolarity::Bipolar,
        ..LfoSourceConfig::default()
    };
    assert!(eng.register_source(lfo(1, lfo1)).is_ok());
    assert!(eng.register_source(lfo(2, lfo2)).is_ok());

    let tid = ModTargetId::new(1, 0, 5);
    assert!(
        eng.register_target(ModTargetSpec::normalized_default(tid, "驱动量", 0.5))
            .is_ok()
    );
    assert!(
        route_src(
            &mut eng,
            1,
            1,
            2,
            ModSourceParamKind::DepthScale,
            RoutePolarity::Unipolar,
            -0.5
        )
        .is_ok()
    );

    let mut r = ModRouteSpec::to_plugin(
        ModRouteId(2),
        ModSourceId(2),
        tid,
        RoutePolarity::Bipolar,
        0.4,
    );
    r.curve = ModTransferCurve::SCurve(3.0);
    if let Ok(topo) = eng.add_route(r) {
        assert!(topo.is_acyclic);
        assert_eq!(topo.evaluation_order, vec![ModSourceId(1), ModSourceId(2)]);
    } else {
        assert!(false, "互调路由添加失败");
    }

    if let Ok(rep) = eng.process_block(&clk(0, 0.0, false), &BTreeMap::new(), &[]) {
        assert!((rep.source_outputs[&ModSourceId(2)] - 0.5).abs() < 1e-6);
    } else {
        assert!(false, "处理失败");
    }
}

#[test]
fn remove_source_cleans_stale_routes_and_updates_counts() {
    let mut eng = engine_with(ModMatrixConfig::default());
    assert!(
        eng.register_source(lfo(1, LfoSourceConfig::default()))
            .is_ok()
    );
    let tid = ModTargetId::new(1, 0, 1);
    assert!(
        eng.register_target(ModTargetSpec::normalized_default(tid, "声像", 0.5))
            .is_ok()
    );
    route_plug(&mut eng, 1, 1, tid, RoutePolarity::Bipolar, 0.25);
    assert_eq!(eng.route_count(), 1);
    assert!(eng.remove_source(ModSourceId(1)).is_ok());
    assert_eq!(eng.source_count(), 0);
    assert_eq!(eng.route_count(), 0);
}

#[test]
fn simplified_chinese_errors_and_summary_output() {
    let mut eng = engine_with(ModMatrixConfig::default());
    let bad_lfo = LfoSourceConfig {
        rate_mode: LfoRateMode::FreeHz(999.0),
        ..LfoSourceConfig::default()
    };
    match eng.register_source(lfo(1, bad_lfo)) {
        Err(e) => assert!(e.to_string().contains("自由频率")),
        Ok(()) => assert!(false, "应拒绝超范围频率"),
    }

    let bad_clk = TransportClockSnapshot {
        sample_rate_hz: 1_000.0,
        ..clk(0, 0.0, false)
    };
    match eng.process_block(&bad_clk, &BTreeMap::new(), &[]) {
        Err(e) => assert!(e.to_string().contains("无效采样率")),
        Ok(_) => assert!(false, "应拒绝无效采样率"),
    }

    let summary = eng.summary_zh();
    assert!(summary.contains("调制矩阵摘要"));
    assert!(summary.contains("无环拓扑正常"));
}
