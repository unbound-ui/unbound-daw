use super::{
    ActiveClipState, BoundaryAlignMode, ClipLaunchQuantizeError, ClipLaunchSpec,
    GlobalLaunchGridConfig, LaunchGridPlanner, LaunchMode, LaunchQuantization, LegatoConfig,
    QuantizeSource, TimeSignature, TrackLaunchSpec,
};

fn make_clip(
    clip_id: u64,
    track_id: u64,
    q_override: Option<LaunchQuantization>,
    legato_enabled: bool,
    clip_length_ticks: u64,
) -> ClipLaunchSpec {
    ClipLaunchSpec {
        clip_id,
        track_id,
        quantization_override: q_override,
        launch_mode: LaunchMode::Trigger,
        legato: LegatoConfig {
            enabled: legato_enabled,
            preserve_offset: true,
            wrap_to_loop: true,
        },
        loop_start_ticks: 0,
        loop_end_ticks: clip_length_ticks,
        clip_length_ticks,
    }
}

#[test]
fn presets_cover_sixteenth_through_eight_bars() {
    let sig = TimeSignature::four_four();
    let ppq = 960;
    let steps: Vec<u64> = LaunchQuantization::all_presets()
        .iter()
        .map(|q| match q.step_ticks(ppq, sig) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "意外错误：{err}");
                0
            }
        })
        .collect();
    assert_eq!(
        steps,
        vec![0, 240, 480, 960, 1920, 3840, 7680, 15_360, 30_720]
    );
    assert!(LaunchQuantization::None.is_immediate());
    assert!(!LaunchQuantization::Bar8.is_immediate());
    assert_eq!(LaunchQuantization::Sixteenth.label_zh(), "1/16 音符");
    assert_eq!(LaunchQuantization::Bar8.label_zh(), "8 小节");
}

#[test]
fn priority_clip_override_beats_track_and_global() {
    let config = GlobalLaunchGridConfig {
        global_quantization: LaunchQuantization::Bar4,
        ..GlobalLaunchGridConfig::default()
    };
    let mut planner = match LaunchGridPlanner::new(config) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "构造规划器失败：{err}");
            return;
        }
    };

    assert!(
        planner
            .register_track(TrackLaunchSpec {
                track_id: 1,
                quantization_override: None,
                legato_override: None,
            })
            .is_ok()
    );
    assert!(
        planner
            .register_track(TrackLaunchSpec {
                track_id: 2,
                quantization_override: Some(LaunchQuantization::Quarter),
                legato_override: Some(true),
            })
            .is_ok()
    );

    assert!(
        planner
            .register_clip(make_clip(10, 1, None, false, 3840))
            .is_ok()
    );
    assert!(
        planner
            .register_clip(make_clip(20, 2, None, false, 3840))
            .is_ok()
    );
    assert!(
        planner
            .register_clip(make_clip(
                30,
                2,
                Some(LaunchQuantization::Sixteenth),
                false,
                3840
            ))
            .is_ok()
    );

    let r_global = match planner.resolve_quantization(10) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "解析全局优先级失败：{err}");
            return;
        }
    };
    assert_eq!(r_global.source, QuantizeSource::GlobalDefault);
    assert_eq!(r_global.quantization, LaunchQuantization::Bar4);
    assert_eq!(r_global.step_ticks, 15_360);
    assert!(!r_global.legato_enabled);

    let r_track = match planner.resolve_quantization(20) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "解析音轨覆盖失败：{err}");
            return;
        }
    };
    assert_eq!(r_track.source, QuantizeSource::TrackOverride);
    assert_eq!(r_track.quantization, LaunchQuantization::Quarter);
    assert_eq!(r_track.step_ticks, 960);
    assert!(r_track.legato_enabled);

    let r_clip = match planner.resolve_quantization(30) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "解析片段覆盖失败：{err}");
            return;
        }
    };
    assert_eq!(r_clip.source, QuantizeSource::ClipOverride);
    assert_eq!(r_clip.quantization, LaunchQuantization::Sixteenth);
    assert_eq!(r_clip.step_ticks, 240);
    assert!(r_clip.legato_enabled);
}

#[test]
fn boundary_alignment_modes_behave_accurately() {
    let exact_cfg = GlobalLaunchGridConfig {
        global_quantization: LaunchQuantization::Bar1,
        align_mode: BoundaryAlignMode::ExactOrNext,
        ..GlobalLaunchGridConfig::default()
    };
    let mut exact_planner = match LaunchGridPlanner::new(exact_cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "构造 ExactOrNext 规划器失败：{err}");
            return;
        }
    };
    assert!(
        exact_planner
            .register_track(TrackLaunchSpec {
                track_id: 1,
                quantization_override: None,
                legato_override: None,
            })
            .is_ok()
    );
    assert!(
        exact_planner
            .register_clip(make_clip(1, 1, None, false, 3840))
            .is_ok()
    );

    let hit = match exact_planner.schedule_launch(1, 3840) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "边界对齐计算失败：{err}");
            return;
        }
    };
    assert_eq!(hit.scheduled_tick, 3840);
    assert!(hit.exact_boundary_hit);
    assert_eq!(hit.wait_ticks, 0);
    assert_eq!(hit.bar_index, 1);
    assert_eq!(hit.beat_in_bar, 0);

    let next_cfg = GlobalLaunchGridConfig {
        global_quantization: LaunchQuantization::Bar1,
        align_mode: BoundaryAlignMode::NextBoundary,
        ..GlobalLaunchGridConfig::default()
    };
    let mut next_planner = match LaunchGridPlanner::new(next_cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "构造 NextBoundary 规划器失败：{err}");
            return;
        }
    };
    assert!(
        next_planner
            .register_track(TrackLaunchSpec {
                track_id: 1,
                quantization_override: None,
                legato_override: None,
            })
            .is_ok()
    );
    assert!(
        next_planner
            .register_clip(make_clip(1, 1, None, false, 3840))
            .is_ok()
    );
    let delayed = match next_planner.schedule_launch(1, 3840) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "下一边界对齐计算失败：{err}");
            return;
        }
    };
    assert_eq!(delayed.scheduled_tick, 7680);
    assert_eq!(delayed.wait_ticks, 3840);
    assert!((delayed.wait_seconds - 2.0).abs() < 1e-9);

    let tol_cfg = GlobalLaunchGridConfig {
        global_quantization: LaunchQuantization::Quarter,
        align_mode: BoundaryAlignMode::SnapWithEarlyTolerance,
        early_tolerance_ticks: 80,
        ..GlobalLaunchGridConfig::default()
    };
    let mut tol_planner = match LaunchGridPlanner::new(tol_cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "构造容差规划器失败：{err}");
            return;
        }
    };
    assert!(
        tol_planner
            .register_track(TrackLaunchSpec {
                track_id: 1,
                quantization_override: None,
                legato_override: None,
            })
            .is_ok()
    );
    assert!(
        tol_planner
            .register_clip(make_clip(1, 1, None, false, 3840))
            .is_ok()
    );

    let early = match tol_planner.schedule_launch(1, 1980) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "容差吸附计算失败：{err}");
            return;
        }
    };
    assert_eq!(early.scheduled_tick, 1920);
    assert!(early.snapped_early);
    assert_eq!(early.wait_ticks, 0);

    let late = match tol_planner.schedule_launch(1, 2050) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "超容差顺延计算失败：{err}");
            return;
        }
    };
    assert_eq!(late.scheduled_tick, 2880);
    assert!(!late.snapped_early);
    assert_eq!(late.wait_ticks, 830);
}

#[test]
fn legato_preserves_and_wraps_phase_offset() {
    let config = GlobalLaunchGridConfig {
        global_quantization: LaunchQuantization::Quarter,
        align_mode: BoundaryAlignMode::ExactOrNext,
        ..GlobalLaunchGridConfig::default()
    };
    let mut planner = match LaunchGridPlanner::new(config) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "构造 Legato 规划器失败：{err}");
            return;
        }
    };
    assert!(
        planner
            .register_track(TrackLaunchSpec {
                track_id: 7,
                quantization_override: None,
                legato_override: None,
            })
            .is_ok()
    );
    assert!(
        planner
            .register_clip(make_clip(100, 7, None, true, 3840))
            .is_ok()
    );
    assert!(
        planner
            .register_clip(ClipLaunchSpec {
                clip_id: 101,
                track_id: 7,
                quantization_override: None,
                launch_mode: LaunchMode::Trigger,
                legato: LegatoConfig {
                    enabled: true,
                    preserve_offset: true,
                    wrap_to_loop: true,
                },
                loop_start_ticks: 480,
                loop_end_ticks: 2400,
                clip_length_ticks: 3840,
            })
            .is_ok()
    );
    assert!(
        planner
            .set_active_clip(ActiveClipState {
                clip_id: 100,
                track_id: 7,
                started_at_tick: 0,
                initial_phase_ticks: 0,
                loop_start_ticks: 0,
                loop_end_ticks: 3840,
                clip_length_ticks: 3840,
            })
            .is_ok()
    );

    let scheduled = match planner.schedule_and_commit(101, 2000) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "Legato 提交失败：{err}");
            return;
        }
    };
    assert_eq!(scheduled.scheduled_tick, 2880);
    assert!(scheduled.legato_applied);
    assert_eq!(scheduled.phase_preserved_from_clip_id, Some(100));
    assert_eq!(scheduled.start_offset_ticks, 480 + (2880 % 1920));

    let active = match planner.active_clip(7) {
        Some(a) => a,
        None => {
            assert!(false, "提交后应存在活动片段");
            return;
        }
    };
    assert_eq!(active.clip_id, 101);
    assert_eq!(active.initial_phase_ticks, 1440);
}

#[test]
fn odd_time_signature_and_grid_enumeration() {
    let sig = match TimeSignature::new(7, 8) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "7/8 拍号构造失败：{err}");
            return;
        }
    };
    assert_eq!(sig.beat_ticks(960), Ok(480));
    assert_eq!(sig.bar_ticks(960), Ok(3360));

    let cfg = GlobalLaunchGridConfig {
        time_signature: sig,
        global_quantization: LaunchQuantization::Bar1,
        ..GlobalLaunchGridConfig::default()
    };
    let planner = match LaunchGridPlanner::new(cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "7/8 规划器构造失败：{err}");
            return;
        }
    };
    let points = match planner.grid_boundaries_in_range(100, 10_200, LaunchQuantization::Bar1) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "网格枚举失败：{err}");
            return;
        }
    };
    assert_eq!(points, vec![3360, 6720, 10_080]);
    assert_eq!(
        planner.grid_boundaries_in_range(0, 1000, LaunchQuantization::None),
        Ok(Vec::new())
    );
}

#[test]
fn validation_errors_emit_simplified_chinese_messages() {
    let err_ppq = match LaunchGridPlanner::new(GlobalLaunchGridConfig {
        ppq: 2,
        ..GlobalLaunchGridConfig::default()
    }) {
        Ok(_) => {
            assert!(false, "非法 PPQ 应返回错误");
            return;
        }
        Err(e) => e,
    };
    assert_eq!(err_ppq, ClipLaunchQuantizeError::InvalidPpq(2));
    assert!(err_ppq.message_zh().contains("每拍分辨率无效"));

    let err_sig = match TimeSignature::new(4, 3) {
        Ok(_) => {
            assert!(false, "非法分母应返回错误");
            return;
        }
        Err(e) => e,
    };
    assert!(err_sig.message_zh().contains("拍号无效"));

    let err_tol = match LaunchGridPlanner::new(GlobalLaunchGridConfig {
        global_quantization: LaunchQuantization::Sixteenth,
        early_tolerance_ticks: 200,
        ..GlobalLaunchGridConfig::default()
    }) {
        Ok(_) => {
            assert!(false, "过大提前容差应返回错误");
            return;
        }
        Err(e) => e,
    };
    assert!(err_tol.message_zh().contains("提前容差窗无效"));

    let mut planner = match LaunchGridPlanner::new(GlobalLaunchGridConfig::default()) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "默认规划器构造失败：{err}");
            return;
        }
    };
    let err_track = planner.register_clip(make_clip(1, 99, None, false, 3840));
    assert!(matches!(
        err_track,
        Err(ClipLaunchQuantizeError::TrackNotFound(99))
    ));
    if let Err(e) = err_track {
        assert!(e.to_string().contains("未找到指定音轨"));
    }
}

#[test]
fn digest_is_deterministic_across_insertion_order() {
    let cfg = GlobalLaunchGridConfig::default();
    let mut p1 = match LaunchGridPlanner::new(cfg.clone()) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "构造 p1 失败：{err}");
            return;
        }
    };
    let mut p2 = match LaunchGridPlanner::new(cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "构造 p2 失败：{err}");
            return;
        }
    };

    assert!(
        p1.register_track(TrackLaunchSpec {
            track_id: 1,
            quantization_override: Some(LaunchQuantization::Bar2),
            legato_override: None,
        })
        .is_ok()
    );
    assert!(
        p1.register_track(TrackLaunchSpec {
            track_id: 2,
            quantization_override: None,
            legato_override: Some(true),
        })
        .is_ok()
    );
    assert!(
        p1.register_clip(make_clip(11, 1, None, false, 3840))
            .is_ok()
    );
    assert!(p1.register_clip(make_clip(22, 2, None, true, 7680)).is_ok());

    assert!(
        p2.register_track(TrackLaunchSpec {
            track_id: 2,
            quantization_override: None,
            legato_override: Some(true),
        })
        .is_ok()
    );
    assert!(
        p2.register_track(TrackLaunchSpec {
            track_id: 1,
            quantization_override: Some(LaunchQuantization::Bar2),
            legato_override: None,
        })
        .is_ok()
    );
    assert!(p2.register_clip(make_clip(22, 2, None, true, 7680)).is_ok());
    assert!(
        p2.register_clip(make_clip(11, 1, None, false, 3840))
            .is_ok()
    );

    assert_eq!(p1.digest_fnv1a64(), p2.digest_fnv1a64());

    assert!(p2.set_global_quantization(LaunchQuantization::Bar2).is_ok());
    assert_ne!(p1.digest_fnv1a64(), p2.digest_fnv1a64());
}
