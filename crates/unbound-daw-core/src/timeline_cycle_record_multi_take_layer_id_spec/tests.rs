use super::{
    BoundarySlicePolicy, CycleLoopSpec, CyclePassIndex, CycleSessionId, CycleTakeLayerError,
    CycleTakeLayerRegistry, RawRecordSegment, TakeLayerId, TrackId,
};

fn base_spec() -> CycleLoopSpec {
    CycleLoopSpec {
        loop_start_tick: 960,
        loop_end_tick: 4800,
        pre_roll_ticks: 240,
        post_roll_ticks: 240,
        sample_rate_hz: 48_000,
        tempo_bpm_milli: 120_000,
        ppq: 960,
        max_layers: 16,
        min_slice_ticks: 120,
        boundary_snap_ticks: 16,
        default_handle_ticks: 48,
        policy: BoundarySlicePolicy::SplitAtLoopBoundary,
        protect_pinned_layers: true,
    }
}

fn base_segment(start: u64, end: u64) -> RawRecordSegment {
    RawRecordSegment {
        track_id: TrackId(7),
        session_id: CycleSessionId(3),
        abs_start_tick: start,
        abs_end_tick: end,
        source_asset_id: 1001,
        base_source_offset_frames: 512,
        punch_in_tick: None,
        punch_out_tick: None,
        initial_pass_hint: Some(CyclePassIndex(1)),
        label: String::from("主唱"),
    }
}

#[test]
fn format_layer_code_and_label() {
    let code = TakeLayerId::format_code(TrackId(7), CycleSessionId(3), CyclePassIndex(2), 12);
    assert_eq!(code, "T0007-S0003-P002-L0012");
    assert_eq!(TakeLayerId::format_short_label(5), "Take 005");
}

#[test]
fn spec_validation_reports_chinese_errors() {
    let mut bad = base_spec();
    bad.loop_start_tick = bad.loop_end_tick;
    let err = bad.validate().err();
    assert!(matches!(
        err,
        Some(CycleTakeLayerError::InvalidLoopRange { .. })
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("循环区间无效"));
    }

    let mut zero_rate = base_spec();
    zero_rate.sample_rate_hz = 0;
    assert_eq!(
        zero_rate.validate(),
        Err(CycleTakeLayerError::InvalidSampleRate(0))
    );

    let mut zero_tempo = base_spec();
    zero_tempo.tempo_bpm_milli = 0;
    assert_eq!(
        zero_tempo.validate(),
        Err(CycleTakeLayerError::InvalidTempo(0))
    );

    let mut zero_ppq = base_spec();
    zero_ppq.ppq = 0;
    assert_eq!(zero_ppq.validate(), Err(CycleTakeLayerError::InvalidPpq(0)));

    let mut zero_max = base_spec();
    zero_max.max_layers = 0;
    assert_eq!(
        zero_max.validate(),
        Err(CycleTakeLayerError::InvalidMaxLayers(0))
    );
}

#[test]
fn multi_pass_wrap_around_slices_at_loop_boundaries() {
    let spec = base_spec();
    let mut reg = CycleTakeLayerRegistry::new();
    let seg = base_segment(1920, 10_560);
    let report = reg.ingest_recording_segment(&spec, &seg);
    assert!(report.is_ok());
    let Some(report) = report.ok() else {
        return;
    };

    assert_eq!(report.created_layers.len(), 3);
    assert_eq!(report.created_slices.len(), 3);
    assert_eq!(report.wrapped_boundary_count, 2);
    assert_eq!(report.discarded_short_segments, 0);

    let s0 = reg.slice(report.created_slices[0]);
    let s1 = reg.slice(report.created_slices[1]);
    let s2 = reg.slice(report.created_slices[2]);
    assert!(s0.is_some() && s1.is_some() && s2.is_some());

    if let (Some(a), Some(b), Some(c)) = (s0, s1, s2) {
        assert_eq!(a.cycle_pass, CyclePassIndex(1));
        assert_eq!((a.start_tick, a.end_tick), (1920, 4800));
        assert!(a.is_partial_head);
        assert!(!a.is_partial_tail);
        assert!(a.is_wrapped_seam);
        assert_eq!(a.source_offset_frames, 512);
        assert_eq!(a.pre_handle_frames, 0);
        assert_eq!(a.post_handle_frames, 1200);

        assert_eq!(b.cycle_pass, CyclePassIndex(2));
        assert_eq!((b.start_tick, b.end_tick), (960, 4800));
        assert!(!b.is_partial_head);
        assert!(!b.is_partial_tail);
        assert!(b.is_wrapped_seam);
        assert_eq!(b.source_offset_frames, 512 + 72_000);
        assert_eq!(b.pre_handle_frames, 1200);
        assert_eq!(b.post_handle_frames, 1200);

        assert_eq!(c.cycle_pass, CyclePassIndex(3));
        assert_eq!((c.start_tick, c.end_tick), (960, 2880));
        assert!(!c.is_partial_head);
        assert!(c.is_partial_tail);
        assert!(!c.is_wrapped_seam);
        assert_eq!(c.source_offset_frames, 512 + 168_000);
        assert_eq!(c.pre_handle_frames, 1200);
        assert_eq!(c.post_handle_frames, 0);
    }

    assert_eq!(reg.reserved_layer_count(), 3);
}

#[test]
fn keep_with_handles_populates_both_ends() {
    let mut spec = base_spec();
    spec.policy = BoundarySlicePolicy::KeepWithHandles;
    let mut reg = CycleTakeLayerRegistry::new();
    let seg = base_segment(960, 2880);
    let report = reg.ingest_recording_segment(&spec, &seg);
    assert!(report.is_ok());
    if let Ok(r) = report
        && let Some(slice) = reg.slice(r.created_slices[0])
    {
        assert_eq!(slice.pre_handle_frames, 1200);
        assert_eq!(slice.post_handle_frames, 1200);
    }
}

#[test]
fn discard_below_min_ticks_filters_short_tail() {
    let mut spec = base_spec();
    spec.policy = BoundarySlicePolicy::DiscardBelowMinTicks;
    spec.min_slice_ticks = 200;
    let mut reg = CycleTakeLayerRegistry::new();
    let seg = base_segment(960, 4860);
    let report = reg.ingest_recording_segment(&spec, &seg);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.created_layers.len(), 1);
        assert_eq!(r.discarded_short_segments, 1);
    }

    let too_short = base_segment(960, 1050);
    let err = reg.ingest_recording_segment(&spec, &too_short);
    assert_eq!(err, Err(CycleTakeLayerError::EmptyEffectiveSegment));
}

#[test]
fn punch_in_out_clamping_and_validation() {
    let spec = base_spec();
    let mut reg = CycleTakeLayerRegistry::new();
    let mut seg = base_segment(960, 4800);
    seg.punch_in_tick = Some(1920);
    seg.punch_out_tick = Some(3840);
    let report = reg.ingest_recording_segment(&spec, &seg);
    assert!(report.is_ok());
    if let Ok(r) = report
        && let Some(slice) = reg.slice(r.created_slices[0])
    {
        assert_eq!((slice.start_tick, slice.end_tick), (1920, 3840));
    }

    let mut bad_punch = base_segment(960, 4800);
    bad_punch.punch_in_tick = Some(3000);
    bad_punch.punch_out_tick = Some(2000);
    assert!(matches!(
        reg.ingest_recording_segment(&spec, &bad_punch),
        Err(CycleTakeLayerError::InvalidPunchRange { .. })
    ));
}

#[test]
fn boundary_snap_adjusts_near_loop_edges() {
    let spec = base_spec();
    let mut reg = CycleTakeLayerRegistry::new();
    let seg = base_segment(970, 4790);
    let report = reg.ingest_recording_segment(&spec, &seg);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.snapped_boundary_count, 2);
        if let Some(slice) = reg.slice(r.created_slices[0]) {
            assert_eq!((slice.start_tick, slice.end_tick), (960, 4800));
        }
    }
}

#[test]
fn pin_soft_delete_restore_and_comping_promotion() {
    let spec = base_spec();
    let mut reg = CycleTakeLayerRegistry::new();
    let report = reg.ingest_recording_segment(&spec, &base_segment(960, 4800));
    assert!(report.is_ok());
    let Ok(r) = report else {
        return;
    };
    let layer_id = r.created_layers[0];

    assert!(reg.pin_layer(layer_id).is_ok());
    assert!(matches!(
        reg.soft_delete_layer(layer_id, true),
        Err(CycleTakeLayerError::LayerPinnedCannotDelete { .. })
    ));

    assert!(reg.unpin_layer(layer_id).is_ok());
    assert!(reg.soft_delete_layer(layer_id, true).is_ok());
    assert!(reg.active_layers_for_track(TrackId(7)).is_empty());
    assert!(reg.active_slices_at_tick(TrackId(7), 2000).is_empty());
    assert!(matches!(
        reg.promote_layer_for_comping(layer_id),
        Err(CycleTakeLayerError::LayerDeletedCannotPromote { .. })
    ));

    assert!(reg.restore_layer(layer_id).is_ok());
    assert_eq!(reg.active_layers_for_track(TrackId(7)).len(), 1);
    assert_eq!(reg.active_slices_at_tick(TrackId(7), 2000).len(), 1);
    let promo = reg.promote_layer_for_comping(layer_id);
    assert!(promo.is_ok());
    if let Ok(summary) = promo {
        assert_eq!(summary.covered_ticks, 3840);
        assert_eq!(summary.active_slice_count, 1);
    }
}

#[test]
fn max_layers_and_deterministic_fingerprint() {
    let mut spec = base_spec();
    spec.max_layers = 2;
    let mut reg_a = CycleTakeLayerRegistry::new();
    let mut reg_b = CycleTakeLayerRegistry::new();
    let seg = base_segment(960, 4800);

    assert!(reg_a.ingest_recording_segment(&spec, &seg).is_ok());
    assert!(reg_a.ingest_recording_segment(&spec, &seg).is_ok());
    assert!(matches!(
        reg_a.ingest_recording_segment(&spec, &seg),
        Err(CycleTakeLayerError::MaxLayersExceeded {
            track_id: 7,
            limit: 2
        })
    ));

    assert!(reg_b.ingest_recording_segment(&spec, &seg).is_ok());
    assert!(reg_b.ingest_recording_segment(&spec, &seg).is_ok());
    assert_eq!(reg_a.fnv1a_fingerprint(), reg_b.fnv1a_fingerprint());
}
