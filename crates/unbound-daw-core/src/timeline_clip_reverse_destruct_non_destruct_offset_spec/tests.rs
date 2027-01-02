use super::*;

fn sample_asset(asset_id: &str, total_frames: u64) -> SourceAssetRef {
    SourceAssetRef {
        asset_id: asset_id.to_owned(),
        total_frames,
        channels: 2,
        sample_rate_hz: 48_000,
        content_checksum: 0x1234_5678_9abc_def0,
    }
}

fn sample_fades() -> ClipFades {
    let fade_in = FadeEnvelope::new(120, FadeShape::Exponential, 2500, FadeDirection::FadeIn)
        .unwrap_or(FadeEnvelope {
            length_frames: 0,
            shape: FadeShape::Linear,
            curvature_bps: 0,
            direction: FadeDirection::FadeIn,
        });
    let fade_out = FadeEnvelope::new(340, FadeShape::EqualPower, -1500, FadeDirection::FadeOut)
        .unwrap_or(FadeEnvelope {
            length_frames: 0,
            shape: FadeShape::Linear,
            curvature_bps: 0,
            direction: FadeDirection::FadeOut,
        });
    ClipFades::new(fade_in, fade_out).unwrap_or(ClipFades {
        fade_in: FadeEnvelope {
            length_frames: 0,
            shape: FadeShape::Linear,
            curvature_bps: 0,
            direction: FadeDirection::FadeIn,
        },
        fade_out: FadeEnvelope {
            length_frames: 0,
            shape: FadeShape::Linear,
            curvature_bps: 0,
            direction: FadeDirection::FadeOut,
        },
    })
}

fn sample_clip(clip_id: &str, asset_id: &str) -> ClipWindowSpec {
    ClipWindowSpec {
        clip_id: clip_id.to_owned(),
        asset_id: asset_id.to_owned(),
        timeline_start_frame: 2000,
        source_offset_frames: 1000,
        length_frames: 4000,
        anchor_offset_frames: 800,
        reverse_mode: ClipReverseMode::Forward,
        fades: sample_fades(),
    }
}

#[test]
fn test_mirrored_offset_involution_and_frame_mapping() -> Result<(), ReverseClipError> {
    let map = MirroredOffsetMap::compute(
        "clip-a",
        10_000,
        1_000,
        4_000,
        800,
        MirrorBoundaryPolicy::StrictReject,
    )?;
    assert_eq!(map.forward_source_start, 1_000);
    assert_eq!(map.forward_source_end, 5_000);
    assert_eq!(map.mirrored_source_offset, 5_000);
    assert_eq!(map.mirrored_anchor_offset, 3_200);

    let back = MirroredOffsetMap::compute(
        "clip-a",
        10_000,
        map.mirrored_source_offset,
        4_000,
        map.mirrored_anchor_offset,
        MirrorBoundaryPolicy::StrictReject,
    )?;
    assert_eq!(back.mirrored_source_offset, 1_000);
    assert_eq!(back.mirrored_anchor_offset, 800);

    assert_eq!(
        map.map_clip_frame_to_source(0, ClipReverseMode::Forward)?,
        1_000
    );
    assert_eq!(
        map.map_clip_frame_to_source(0, ClipReverseMode::NonDestructiveReverse)?,
        4_999
    );
    assert_eq!(
        map.map_clip_frame_to_source(3_999, ClipReverseMode::NonDestructiveReverse)?,
        1_000
    );
    assert_eq!(
        map.map_source_frame_to_clip(4_999, ClipReverseMode::NonDestructiveReverse)?,
        0
    );
    assert_eq!(
        map.map_source_frame_to_clip(1_000, ClipReverseMode::NonDestructiveReverse)?,
        3_999
    );
    Ok(())
}

#[test]
fn test_fade_symmetric_flip_preserves_gain_profile() -> Result<(), ReverseClipError> {
    let fades = sample_fades();
    let flipped = fades.symmetric_flip();

    assert_eq!(flipped.fade_in.length_frames, 340);
    assert_eq!(flipped.fade_in.shape, FadeShape::EqualPower);
    assert_eq!(flipped.fade_in.curvature_bps, 1500);
    assert_eq!(flipped.fade_out.length_frames, 120);
    assert_eq!(flipped.fade_out.shape, FadeShape::Exponential);
    assert_eq!(flipped.fade_out.curvature_bps, -2500);

    let restored = flipped.symmetric_flip();
    assert_eq!(restored, fades);

    let clip_len = 4_000_u64;
    for frame in [0_u64, 50, 119, 2_000, 3_660, 3_800, 3_999] {
        let g_fwd = fades.gain_at_clip_frame(frame, clip_len)?;
        let g_rev = flipped.gain_at_clip_frame(clip_len - 1 - frame, clip_len)?;
        let diff = (g_fwd - g_rev).abs();
        assert!(diff < 1e-12, "frame={frame} fwd={g_fwd} rev={g_rev}");
    }
    Ok(())
}

#[test]
fn test_registry_toggle_double_involution_and_undo_redo() -> Result<(), ReverseClipError> {
    let mut reg = ReverseClipRegistry::new();
    reg.register_asset(sample_asset("asset-1", 10_000))?;
    let initial = sample_clip("clip-1", "asset-1");
    reg.register_clip(initial.clone())?;

    let first_map =
        reg.toggle_non_destructive_reverse("clip-1", MirrorBoundaryPolicy::StrictReject)?;
    assert_eq!(first_map.mirrored_source_offset, 5_000);
    assert!(reg.reversed_clip_ids().contains("clip-1"));

    let rev = reg.get_clip("clip-1")?;
    assert_eq!(rev.reverse_mode, ClipReverseMode::NonDestructiveReverse);
    assert_eq!(rev.source_offset_frames, 5_000);
    assert_eq!(rev.anchor_offset_frames, 3_200);
    assert_eq!(rev.fades, initial.fades.symmetric_flip());
    assert_eq!(rev.map_clip_frame_to_source(0, 10_000)?, 4_999);
    assert_eq!(rev.map_clip_frame_to_source(3_999, 10_000)?, 1_000);

    let counts = reg.summary_counts_by_mode();
    assert_eq!(counts.get("非破坏性倒放").copied(), Some(1));
    assert_eq!(counts.get("正向播放").copied(), Some(0));

    let undo_rec = reg.undo()?;
    assert_eq!(undo_rec.next_mode, ClipReverseMode::Forward);
    assert_eq!(reg.get_clip("clip-1")?, &initial);
    assert!(!reg.reversed_clip_ids().contains("clip-1"));

    let redo_rec = reg.redo()?;
    assert_eq!(redo_rec.next_mode, ClipReverseMode::NonDestructiveReverse);
    assert_eq!(reg.get_clip("clip-1")?.source_offset_frames, 5_000);

    let second_map =
        reg.toggle_non_destructive_reverse("clip-1", MirrorBoundaryPolicy::StrictReject)?;
    assert_eq!(second_map.mirrored_source_offset, 1_000);
    assert_eq!(reg.get_clip("clip-1")?, &initial);
    assert_eq!(reg.audit_log().len(), 4);
    Ok(())
}

#[test]
fn test_trim_in_reverse_mode_keeps_audio_content_aligned() -> Result<(), ReverseClipError> {
    let mut reg = ReverseClipRegistry::new();
    reg.register_asset(sample_asset("asset-2", 10_000))?;
    reg.register_clip(sample_clip("clip-2", "asset-2"))?;
    reg.toggle_non_destructive_reverse("clip-2", MirrorBoundaryPolicy::StrictReject)?;

    let before = reg.get_clip("clip-2")?.clone();
    assert_eq!(before.map_clip_frame_to_source(0, 10_000)?, 4_999);
    assert_eq!(before.map_clip_frame_to_source(500, 10_000)?, 4_499);
    assert_eq!(before.map_clip_frame_to_source(3_999, 10_000)?, 1_000);

    let trimmed_start = reg.trim_clip_start("clip-2", 500)?;
    assert_eq!(trimmed_start.timeline_start_frame, 2_500);
    assert_eq!(trimmed_start.length_frames, 3_500);
    assert_eq!(trimmed_start.source_offset_frames, 5_500);
    assert_eq!(trimmed_start.map_clip_frame_to_source(0, 10_000)?, 4_499);
    assert_eq!(
        trimmed_start.map_clip_frame_to_source(3_499, 10_000)?,
        1_000
    );

    let trimmed_end = reg.trim_clip_end("clip-2", 300)?;
    assert_eq!(trimmed_end.length_frames, 3_200);
    assert_eq!(trimmed_end.source_offset_frames, 5_500);
    assert_eq!(trimmed_end.map_clip_frame_to_source(0, 10_000)?, 4_499);
    assert_eq!(trimmed_end.map_clip_frame_to_source(3_199, 10_000)?, 1_300);
    Ok(())
}

#[test]
fn test_reverse_interleaved_frames_preserves_stereo_order() -> Result<(), ReverseClipError> {
    let samples = [1.0_f32, 2.0, 3.0, 4.0, 5.0, 6.0];
    let reversed = reverse_interleaved_frames(&samples, 2)?;
    assert_eq!(reversed, vec![5.0, 6.0, 3.0, 4.0, 1.0, 2.0]);
    let checksum_a = compute_samples_fnv1a(&samples);
    let checksum_b = compute_samples_fnv1a(&reversed);
    assert_ne!(checksum_a, checksum_b);

    let err = reverse_interleaved_frames(&[1.0, 2.0, 3.0], 2);
    assert!(matches!(
        err,
        Err(ReverseClipError::InvalidInterleavedBuffer { .. })
    ));
    Ok(())
}

#[test]
fn test_destructive_bounce_plan_and_batch_toggle() -> Result<(), ReverseClipError> {
    let mut reg = ReverseClipRegistry::new();
    reg.register_asset(sample_asset("asset-3", 12_000))?;
    reg.register_clip(sample_clip("c-one", "asset-3"))?;
    let mut second = sample_clip("c-two", "asset-3");
    second.source_offset_frames = 2_000;
    reg.register_clip(second)?;

    let batch =
        reg.batch_toggle_reverse(&["c-one", "c-two"], MirrorBoundaryPolicy::ClampToSource)?;
    assert_eq!(batch.len(), 2);
    assert_eq!(
        batch.get("c-one").map(|m| m.mirrored_source_offset),
        Some(7_000)
    );
    assert_eq!(
        batch.get("c-two").map(|m| m.mirrored_source_offset),
        Some(6_000)
    );

    let plan = reg.plan_destructive_bounce("c-one")?;
    assert_eq!(plan.original_asset_id, "asset-3");
    assert_eq!(plan.bounced_total_frames, 4_000);
    assert_eq!(plan.source_slice_start, 1_000);
    assert_eq!(plan.source_slice_end, 5_000);
    assert_eq!(plan.estimated_f32_bytes, 4_000 * 2 * 4);
    assert!(plan.bounced_asset_id.starts_with("asset-3_rev_"));
    Ok(())
}

#[test]
fn test_boundary_errors_are_simplified_chinese() {
    let err_bounds = MirroredOffsetMap::compute(
        "clip-err",
        1_000,
        900,
        200,
        0,
        MirrorBoundaryPolicy::StrictReject,
    );
    assert!(err_bounds.is_err());
    if let Err(err) = err_bounds {
        let msg = err.to_string();
        assert!(msg.contains("超出允许上限"));
    }

    let clamped = MirroredOffsetMap::compute(
        "clip-clamp",
        1_000,
        900,
        200,
        999,
        MirrorBoundaryPolicy::ClampToSource,
    );
    assert!(clamped.is_ok());
    if let Ok(m) = clamped {
        assert_eq!(m.forward_source_start, 800);
        assert_eq!(m.mirrored_source_offset, 0);
        assert_eq!(m.mirrored_anchor_offset, 0);
    }

    let err_fade = FadeEnvelope::new(100, FadeShape::Linear, 20_000, FadeDirection::FadeIn);
    if let Err(err) = err_fade {
        assert!(err.to_string().contains("合法范围"));
    }

    let err_empty = ReverseClipRegistry::new().undo();
    if let Err(err) = err_empty {
        assert!(err.to_string().contains("没有可撤销"));
    }
}
