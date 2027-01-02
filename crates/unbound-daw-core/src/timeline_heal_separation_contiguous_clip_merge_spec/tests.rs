use super::{
    ClipFade, ClipProcessingParams, FadeCurve, HealSeparationError, RemovedFadeSide, TimelineClip,
    TrackClipTimeline,
};

fn base_params() -> ClipProcessingParams {
    ClipProcessingParams {
        gain_millidb: 0,
        pitch_shift_cents: 0,
        playback_rate_ppm: 1_000_000,
    }
}

fn make_clip(
    clip_id: u64,
    source_media_id: u64,
    timeline_start_samples: u64,
    length_samples: u64,
    source_offset_samples: u64,
    fade_in: Option<ClipFade>,
    fade_out: Option<ClipFade>,
) -> TimelineClip {
    TimelineClip {
        clip_id,
        source_media_id,
        timeline_start_samples,
        length_samples,
        source_offset_samples,
        params: base_params(),
        fade_in,
        fade_out,
    }
}

fn build_three_contiguous_clips() -> TrackClipTimeline {
    let mut timeline = TrackClipTimeline::new();
    let fade_outer_in = ClipFade {
        length_samples: 128,
        curve: FadeCurve::EqualPower,
    };
    let fade_cut_1_out = ClipFade {
        length_samples: 64,
        curve: FadeCurve::Linear,
    };
    let fade_cut_1_in = ClipFade {
        length_samples: 64,
        curve: FadeCurve::Linear,
    };
    let fade_cut_2_out = ClipFade {
        length_samples: 96,
        curve: FadeCurve::Logarithmic,
    };
    let fade_cut_2_in = ClipFade {
        length_samples: 96,
        curve: FadeCurve::SCurve,
    };
    let fade_outer_out = ClipFade {
        length_samples: 256,
        curve: FadeCurve::EqualPower,
    };

    assert!(
        timeline
            .insert_clip(make_clip(
                10,
                900,
                1_000,
                2_000,
                5_000,
                Some(fade_outer_in),
                Some(fade_cut_1_out),
            ))
            .is_ok()
    );
    assert!(
        timeline
            .insert_clip(make_clip(
                20,
                900,
                3_000,
                1_500,
                7_000,
                Some(fade_cut_1_in),
                Some(fade_cut_2_out),
            ))
            .is_ok()
    );
    assert!(
        timeline
            .insert_clip(make_clip(
                30,
                900,
                4_500,
                2_500,
                8_500,
                Some(fade_cut_2_in),
                Some(fade_outer_out),
            ))
            .is_ok()
    );
    timeline
}

#[test]
fn heal_three_contiguous_clips_removes_internal_fades_and_keeps_outer_fades() {
    let mut timeline = build_three_contiguous_clips();
    let outcome = match timeline.heal_separation(&[30, 10, 20], 99) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败：{err}");
            return;
        }
    };

    assert_eq!(timeline.clip_count(), 1);
    assert_eq!(outcome.healed_clip.clip_id, 99);
    assert_eq!(outcome.healed_clip.source_media_id, 900);
    assert_eq!(outcome.healed_clip.timeline_start_samples, 1_000);
    assert_eq!(outcome.healed_clip.length_samples, 6_000);
    assert_eq!(outcome.healed_clip.source_offset_samples, 5_000);
    assert_eq!(
        outcome.healed_clip.fade_in,
        Some(ClipFade {
            length_samples: 128,
            curve: FadeCurve::EqualPower,
        })
    );
    assert_eq!(
        outcome.healed_clip.fade_out,
        Some(ClipFade {
            length_samples: 256,
            curve: FadeCurve::EqualPower,
        })
    );

    assert_eq!(outcome.removed_internal_fades.len(), 4);
    assert_eq!(outcome.removed_internal_fades[0].clip_id, 10);
    assert_eq!(
        outcome.removed_internal_fades[0].side,
        RemovedFadeSide::FadeOut
    );
    assert_eq!(outcome.removed_internal_fades[1].clip_id, 20);
    assert_eq!(
        outcome.removed_internal_fades[1].side,
        RemovedFadeSide::FadeIn
    );
    assert_eq!(outcome.removed_internal_fades[2].clip_id, 20);
    assert_eq!(
        outcome.removed_internal_fades[2].side,
        RemovedFadeSide::FadeOut
    );
    assert_eq!(outcome.removed_internal_fades[3].clip_id, 30);
    assert_eq!(
        outcome.removed_internal_fades[3].side,
        RemovedFadeSide::FadeIn
    );
}

#[test]
fn heal_separated_clips_with_matching_gap_succeeds() {
    let mut timeline = TrackClipTimeline::new();
    assert!(
        timeline
            .insert_clip(make_clip(1, 77, 10_000, 1_000, 2_000, None, None))
            .is_ok()
    );
    assert!(
        timeline
            .insert_clip(make_clip(2, 77, 12_500, 1_500, 4_500, None, None))
            .is_ok()
    );

    let outcome = match timeline.heal_separation(&[1, 2], 3) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败：{err}");
            return;
        }
    };

    assert_eq!(outcome.healed_clip.timeline_start_samples, 10_000);
    assert_eq!(outcome.healed_clip.length_samples, 4_000);
    assert_eq!(outcome.healed_clip.source_offset_samples, 2_000);
}

#[test]
fn undo_and_redo_restore_exact_original_clips() {
    let mut timeline = build_three_contiguous_clips();
    let before = timeline.clips_in_order();

    let outcome = match timeline.heal_separation(&[10, 20, 30], 100) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败：{err}");
            return;
        }
    };

    let restored = match timeline.undo_heal_separation(&outcome.undo_snapshot) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "撤销失败：{err}");
            return;
        }
    };
    assert_eq!(restored, before);
    assert_eq!(timeline.clips_in_order(), before);

    let redone = match timeline.redo_heal_separation(&outcome.undo_snapshot) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "重做失败：{err}");
            return;
        }
    };
    assert_eq!(redone.healed_clip, outcome.healed_clip);
    assert_eq!(timeline.clip_count(), 1);
}

#[test]
fn reject_different_source_media() {
    let mut timeline = TrackClipTimeline::new();
    assert!(
        timeline
            .insert_clip(make_clip(1, 100, 0, 1_000, 0, None, None))
            .is_ok()
    );
    assert!(
        timeline
            .insert_clip(make_clip(2, 200, 1_000, 1_000, 1_000, None, None))
            .is_ok()
    );

    assert_eq!(
        timeline.heal_separation(&[1, 2], 3),
        Err(HealSeparationError::DifferentSourceMedia {
            anchor_clip_id: 1,
            anchor_source_id: 100,
            actual_clip_id: 2,
            actual_source_id: 200,
        })
    );
}

#[test]
fn reject_mismatched_gain_pitch_and_rate() {
    let mut gain_tl = TrackClipTimeline::new();
    assert!(
        gain_tl
            .insert_clip(make_clip(1, 10, 0, 500, 0, None, None))
            .is_ok()
    );
    let mut diff_gain = make_clip(2, 10, 500, 500, 500, None, None);
    diff_gain.params.gain_millidb = -150;
    assert!(gain_tl.insert_clip(diff_gain).is_ok());
    assert_eq!(
        gain_tl.heal_separation(&[1, 2], 3),
        Err(HealSeparationError::MismatchedGain {
            anchor_clip_id: 1,
            anchor_millidb: 0,
            actual_clip_id: 2,
            actual_millidb: -150,
        })
    );

    let mut pitch_tl = TrackClipTimeline::new();
    assert!(
        pitch_tl
            .insert_clip(make_clip(1, 10, 0, 500, 0, None, None))
            .is_ok()
    );
    let mut diff_pitch = make_clip(2, 10, 500, 500, 500, None, None);
    diff_pitch.params.pitch_shift_cents = 100;
    assert!(pitch_tl.insert_clip(diff_pitch).is_ok());
    assert_eq!(
        pitch_tl.heal_separation(&[1, 2], 3),
        Err(HealSeparationError::MismatchedPitchShift {
            anchor_clip_id: 1,
            anchor_cents: 0,
            actual_clip_id: 2,
            actual_cents: 100,
        })
    );

    let mut rate_tl = TrackClipTimeline::new();
    assert!(
        rate_tl
            .insert_clip(make_clip(1, 10, 0, 500, 0, None, None))
            .is_ok()
    );
    let mut diff_rate = make_clip(2, 10, 500, 500, 500, None, None);
    diff_rate.params.playback_rate_ppm = 1_250_000;
    assert!(rate_tl.insert_clip(diff_rate).is_ok());
    assert_eq!(
        rate_tl.heal_separation(&[1, 2], 3),
        Err(HealSeparationError::MismatchedPlaybackRate {
            anchor_clip_id: 1,
            anchor_ppm: 1_000_000,
            actual_clip_id: 2,
            actual_ppm: 1_250_000,
        })
    );
}

#[test]
fn reject_non_contiguous_source_offset_delta() {
    let mut timeline = TrackClipTimeline::new();
    assert!(
        timeline
            .insert_clip(make_clip(1, 10, 1_000, 1_000, 500, None, None))
            .is_ok()
    );
    assert!(
        timeline
            .insert_clip(make_clip(2, 10, 2_000, 1_000, 1_501, None, None))
            .is_ok()
    );

    assert_eq!(
        timeline.heal_separation(&[1, 2], 3),
        Err(HealSeparationError::NonContiguousTiming {
            prev_clip_id: 1,
            next_clip_id: 2,
            timeline_delta: 1_000,
            source_delta: 1_001,
        })
    );
}

#[test]
fn reject_blocking_foreign_clip_in_gap() {
    let mut timeline = TrackClipTimeline::new();
    assert!(
        timeline
            .insert_clip(make_clip(1, 10, 1_000, 1_000, 0, None, None))
            .is_ok()
    );
    assert!(
        timeline
            .insert_clip(make_clip(99, 555, 2_100, 300, 0, None, None))
            .is_ok()
    );
    assert!(
        timeline
            .insert_clip(make_clip(2, 10, 3_000, 1_000, 2_000, None, None))
            .is_ok()
    );

    assert_eq!(
        timeline.heal_separation(&[1, 2], 3),
        Err(HealSeparationError::BlockingForeignClip {
            blocking_clip_id: 99,
            blocking_source_id: 555,
            range_start: 1_000,
            range_end: 4_000,
        })
    );
}

#[test]
fn reject_insufficient_duplicate_and_missing_clips() {
    let mut timeline = TrackClipTimeline::new();
    assert!(
        timeline
            .insert_clip(make_clip(1, 10, 0, 500, 0, None, None))
            .is_ok()
    );

    assert_eq!(
        timeline.heal_separation(&[1], 2),
        Err(HealSeparationError::InsufficientClips { count: 1 })
    );
    assert_eq!(
        timeline.heal_separation(&[1, 1], 2),
        Err(HealSeparationError::DuplicateClipId { clip_id: 1 })
    );
    assert_eq!(
        timeline.heal_separation(&[1, 2], 3),
        Err(HealSeparationError::ClipNotFound { clip_id: 2 })
    );
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let err = HealSeparationError::NonContiguousTiming {
        prev_clip_id: 1,
        next_clip_id: 2,
        timeline_delta: 100,
        source_delta: 101,
    };
    let text = err.to_string();
    assert!(text.contains("不满足连续性"));
    assert!(text.contains("时间轴差值"));
}
