use super::*;

fn sample_clip(clip_id: u64) -> AudioClipReverseSpec {
    AudioClipReverseSpec {
        clip_id: TimelineClipId(clip_id),
        asset_id: SourceAssetId(10),
        timeline_start_frame: 4800,
        timeline_duration_frames: 1000,
        playback_rate: 1.0,
        orientation: AudioClipPlaybackOrientation::Forward,
        source_range: SourceRangeFrames {
            start_frame: 200,
            end_frame: 1200,
            asset_total_frames: 2000,
        },
        fade_in: FadeSegmentSpec {
            duration_frames: 120,
            curve: FadeCurveKind::Logarithmic,
            shape_curvature: 0.25,
            gain_floor_db: -90.0,
        },
        fade_out: FadeSegmentSpec {
            duration_frames: 300,
            curve: FadeCurveKind::Exponential,
            shape_curvature: -0.4,
            gain_floor_db: -72.0,
        },
        preserve_fade_envelope_shape: true,
        zero_cross_guard: true,
    }
}

#[test]
fn double_reverse_restores_exact_clip_spec() {
    let original = sample_clip(1);
    let (rev_spec, rev_report) = match reverse_clip_spec(&original) {
        Ok(pair) => pair,
        Err(err) => {
            assert!(false, "首次倒放不应失败：{err}");
            return;
        }
    };
    assert_eq!(rev_spec.orientation, AudioClipPlaybackOrientation::Reversed);
    assert_eq!(rev_spec.fade_in.duration_frames, 300);
    assert_eq!(rev_spec.fade_out.duration_frames, 120);
    assert_eq!(rev_spec.fade_in.curve, FadeCurveKind::Logarithmic);
    assert_eq!(rev_spec.fade_out.curve, FadeCurveKind::Exponential);
    assert_eq!(rev_spec.fade_in.shape_curvature, 0.4);
    assert_eq!(rev_spec.fade_out.shape_curvature, -0.25);
    assert_eq!(rev_report.pre_handle_before, 200);
    assert_eq!(rev_report.post_handle_before, 800);
    assert_eq!(rev_report.pre_handle_after, 800);
    assert_eq!(rev_report.post_handle_after, 200);
    assert_eq!(rev_report.mirrored_buffer_range.start_frame, 800);
    assert_eq!(rev_report.mirrored_buffer_range.end_frame, 1800);

    let restored = match reverse_clip_spec(&rev_spec) {
        Ok((spec, _)) => spec,
        Err(err) => {
            assert!(false, "二次倒放不应失败：{err}");
            return;
        }
    };
    assert_eq!(restored, original);
}

#[test]
fn source_frame_mapping_forward_and_reversed_is_exact() {
    let forward = sample_clip(2);
    assert_eq!(map_source_frame(&forward, 0), Ok(200));
    assert_eq!(map_source_frame(&forward, 250), Ok(450));
    assert_eq!(map_source_frame(&forward, 999), Ok(1199));

    let (reversed, _) = match reverse_clip_spec(&forward) {
        Ok(pair) => pair,
        Err(err) => {
            assert!(false, "倒放映射失败：{err}");
            return;
        }
    };
    assert_eq!(map_source_frame(&reversed, 0), Ok(1199));
    assert_eq!(map_source_frame(&reversed, 250), Ok(949));
    assert_eq!(map_source_frame(&reversed, 999), Ok(200));
    assert_eq!(
        map_source_frame(&reversed, 1000),
        Err(ReverseFadeMirrorError::FrameOutOfClipRange {
            frame_offset: 1000,
            clip_duration: 1000,
        })
    );
}

#[test]
fn custom_cubic_bezier_mirror_is_exact_involution() {
    let seg = FadeSegmentSpec {
        duration_frames: 200,
        curve: FadeCurveKind::CustomCubic {
            cp1_x: 0.2,
            cp1_y: 0.85,
            cp2_x: 0.7,
            cp2_y: 0.15,
        },
        shape_curvature: 0.0,
        gain_floor_db: -96.0,
    };
    let mirrored = mirror_fade_segment(&seg, true);
    let twice = mirror_fade_segment(&mirrored, true);
    if let FadeCurveKind::CustomCubic {
        cp1_x,
        cp1_y,
        cp2_x,
        cp2_y,
    } = twice.curve
    {
        assert!((cp1_x - 0.2).abs() <= 1e-12);
        assert!((cp1_y - 0.85).abs() <= 1e-12);
        assert!((cp2_x - 0.7).abs() <= 1e-12);
        assert!((cp2_y - 0.15).abs() <= 1e-12);
    } else {
        assert!(false, "二次镜像后曲线类型必须保持为自定义三次贝塞尔");
    }

    let audit = match audit_fade_mirror_symmetry(&seg, &mirrored, 129, 1e-12) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "贝塞尔对称审计失败：{err}");
            return;
        }
    };
    assert!(audit.is_symmetric_within_tolerance);
    assert!(audit.max_mirror_error <= 1e-12);
}

#[test]
fn all_curve_kinds_satisfy_mirror_symmetry() {
    let curves = [
        FadeCurveKind::Linear,
        FadeCurveKind::EqualPower,
        FadeCurveKind::Logarithmic,
        FadeCurveKind::Exponential,
        FadeCurveKind::SCurve,
        FadeCurveKind::CustomCubic {
            cp1_x: 0.1,
            cp1_y: 0.6,
            cp2_x: 0.9,
            cp2_y: 0.3,
        },
    ];
    for curve in curves {
        let seg = FadeSegmentSpec {
            duration_frames: 256,
            curve,
            shape_curvature: 0.0,
            gain_floor_db: -96.0,
        };
        let mirrored = mirror_fade_segment(&seg, true);
        let audit = match audit_fade_mirror_symmetry(&seg, &mirrored, 257, 1e-12) {
            Ok(a) => a,
            Err(err) => {
                assert!(false, "曲线 {} 对称审计失败：{err}", curve.label_zh());
                return;
            }
        };
        assert!(
            audit.is_symmetric_within_tolerance,
            "曲线 {} 最大误差 {}",
            curve.label_zh(),
            audit.max_mirror_error
        );
    }
}

#[test]
fn preserve_shape_false_swaps_slots_without_flipping_curve() {
    let mut clip = sample_clip(3);
    clip.preserve_fade_envelope_shape = false;
    let (reversed, _) = match reverse_clip_spec(&clip) {
        Ok(pair) => pair,
        Err(err) => {
            assert!(false, "不保留包络形状倒放失败：{err}");
            return;
        }
    };
    assert_eq!(reversed.fade_in.curve, FadeCurveKind::Exponential);
    assert_eq!(reversed.fade_in.shape_curvature, -0.4);
    assert_eq!(reversed.fade_out.curve, FadeCurveKind::Logarithmic);
    assert_eq!(reversed.fade_out.shape_curvature, 0.25);
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_errors() {
    let mut bad = sample_clip(4);
    bad.timeline_duration_frames = 0;
    let err = validate_clip_spec(&bad);
    assert_eq!(err, Err(ReverseFadeMirrorError::EmptyClipDuration));
    if let Err(e) = err {
        assert!(e.to_string().contains("大于零"));
    }

    let mut bad_fade = sample_clip(5);
    bad_fade.fade_in.duration_frames = 600;
    bad_fade.fade_out.duration_frames = 500;
    assert_eq!(
        validate_clip_spec(&bad_fade),
        Err(ReverseFadeMirrorError::FadeOverlapOverflow {
            fade_in_frames: 600,
            fade_out_frames: 500,
            clip_duration: 1000,
        })
    );

    let mut bad_rate = sample_clip(6);
    bad_rate.playback_rate = f64::NAN;
    assert_eq!(
        validate_clip_spec(&bad_rate),
        Err(ReverseFadeMirrorError::InvalidPlaybackRate)
    );

    let mut bad_curve = sample_clip(7);
    bad_curve.fade_in.curve = FadeCurveKind::CustomCubic {
        cp1_x: -0.1,
        cp1_y: 0.5,
        cp2_x: 0.5,
        cp2_y: 0.5,
    };
    assert_eq!(
        validate_clip_spec(&bad_curve),
        Err(ReverseFadeMirrorError::InvalidCustomCubicControlPoint)
    );
}

#[test]
fn registry_batch_toggle_undo_redo_roundtrip() {
    let mut reg = match ReverseClipRegistry::new(16) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "创建注册表失败：{err}");
            return;
        }
    };
    let c1 = sample_clip(11);
    let c2 = sample_clip(12);
    assert_eq!(reg.insert_clip(c1.clone()), Ok(()));
    assert_eq!(reg.insert_clip(c2.clone()), Ok(()));
    assert_eq!(reg.clip_count(), 2);
    assert_eq!(reg.select_clip(TimelineClipId(11)), Ok(()));
    assert_eq!(reg.selected_count(), 1);
    assert_eq!(
        reg.insert_clip(c1.clone()),
        Err(ReverseFadeMirrorError::DuplicateClipId(11))
    );

    let reports = match reg.toggle_reverse_batch(&[TimelineClipId(11), TimelineClipId(12)]) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "批量倒放失败：{err}");
            return;
        }
    };
    assert_eq!(reports.len(), 2);
    assert_eq!(reg.undo_depth(), 1);
    assert_eq!(reg.redo_depth(), 0);
    assert_eq!(
        reg.get_clip(TimelineClipId(11)).map(|c| c.orientation),
        Some(AudioClipPlaybackOrientation::Reversed)
    );
    assert_eq!(
        reg.get_clip(TimelineClipId(12)).map(|c| c.orientation),
        Some(AudioClipPlaybackOrientation::Reversed)
    );

    let audit = reg.audit_reversed_fade_symmetry(TimelineClipId(11), 65, 1e-10);
    assert!(audit.is_ok());

    let undone = reg.undo();
    assert!(undone.is_ok());
    assert_eq!(reg.undo_depth(), 0);
    assert_eq!(reg.redo_depth(), 1);
    assert_eq!(reg.get_clip(TimelineClipId(11)), Some(&c1));
    assert_eq!(reg.get_clip(TimelineClipId(12)), Some(&c2));

    let redone = reg.redo();
    assert!(redone.is_ok());
    assert_eq!(reg.undo_depth(), 1);
    assert_eq!(reg.redo_depth(), 0);
    assert_eq!(
        reg.get_clip(TimelineClipId(11)).map(|c| c.orientation),
        Some(AudioClipPlaybackOrientation::Reversed)
    );

    let single = reg.toggle_reverse_clip(TimelineClipId(11));
    assert!(single.is_ok());
    assert_eq!(reg.get_clip(TimelineClipId(11)), Some(&c1));
}

#[test]
fn clip_fade_envelope_and_labels_are_consistent() {
    let clip = sample_clip(20);
    assert_eq!(evaluate_clip_fade_envelope_at(&clip, 0), Ok(0.0));
    assert_eq!(evaluate_clip_fade_envelope_at(&clip, 500), Ok(1.0));
    let near_end = evaluate_clip_fade_envelope_at(&clip, 999);
    assert!(matches!(near_end, Ok(v) if (0.0..0.05).contains(&v)));
    assert_eq!(AudioClipPlaybackOrientation::Forward.label_zh(), "正放");
    assert_eq!(AudioClipPlaybackOrientation::Reversed.label_zh(), "倒放");
    assert_eq!(FadeDirection::FadeIn.label_zh(), "淡入");
    assert_eq!(FadeDirection::FadeOut.label_zh(), "淡出");
}
