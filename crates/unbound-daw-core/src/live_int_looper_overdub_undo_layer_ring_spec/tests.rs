use super::*;

fn default_engine() -> Result<LooperLayerRingSpec, LooperError> {
    let cfg = LayerStackConfig::default();
    let quant = QuantizeSpec::new(48_000, 12_000, 4, QuantizeGrid::Bar)?;
    LooperLayerRingSpec::new(cfg, quant)
}

#[test]
fn base_record_and_quantize_bar_length() -> Result<(), LooperError> {
    let mut engine = default_engine()?;
    engine.start_base_record()?;
    let id = engine.finish_base_record(95_000, -32, String::from("主旋律"))?;
    assert_eq!(id, 1);
    let sync = engine.sync_state().ok_or(LooperError::NoBaseLoop)?;
    assert_eq!(sync.base_frames, 96_000);
    assert_eq!(sync.effective_frames, 96_000);
    assert_eq!(engine.transport_state(), TransportState::Playing);
    engine.audit_invariants()?;
    Ok(())
}

#[test]
fn overdub_undo_redo_lifecycle() -> Result<(), LooperError> {
    let mut engine = default_engine()?;
    engine.start_base_record()?;
    let base_id = engine.finish_base_record(96_000, -25, String::from("鼓组"))?;
    let eff = engine
        .sync_state()
        .ok_or(LooperError::NoBaseLoop)?
        .effective_frames;

    engine.start_overdub()?;
    let dub_id = engine.commit_overdub(
        LayerRole::Overdub,
        eff,
        -3_000,
        900,
        false,
        -41,
        String::from("贝斯"),
    )?;
    assert_eq!(dub_id, 2);

    let s1 = engine.summary();
    assert_eq!(s1.active_layers, 2);
    assert_eq!(s1.undone_layers, 0);

    let undone = engine.undo()?;
    assert_eq!(undone, UndoEntry::PushLayer { layer_id: dub_id });
    let s2 = engine.summary();
    assert_eq!(s2.active_layers, 1);
    assert_eq!(s2.undone_layers, 1);
    assert_eq!(s2.active_layer_ids, vec![base_id]);

    let redone = engine.redo()?;
    assert_eq!(redone, UndoEntry::PushLayer { layer_id: dub_id });
    let s3 = engine.summary();
    assert_eq!(s3.active_layers, 2);
    assert_eq!(s3.undone_layers, 0);
    engine.audit_invariants()?;
    Ok(())
}

#[test]
fn half_and_double_speed_sync_preserves_phase() -> Result<(), LooperError> {
    let mut engine = default_engine()?;
    engine.start_base_record()?;
    engine.finish_base_record(96_000, -10, String::from("吉他"))?;

    let wraps = engine.advance_playhead(24_000)?;
    assert_eq!(wraps, 0);
    let initial_ppm = engine
        .sync_state()
        .ok_or(LooperError::NoBaseLoop)?
        .quantized_phase_ppm;
    assert_eq!(initial_ppm, 250_000);

    let half = engine.halve_speed()?;
    assert_eq!(half.current_speed, SpeedMode::Half);
    assert_eq!(half.effective_frames, 192_000);
    assert_eq!(half.playhead_frame, 48_000);
    assert_eq!(half.quantized_phase_ppm, 250_000);

    let normal = engine.double_speed()?;
    assert_eq!(normal.current_speed, SpeedMode::Normal);
    assert_eq!(normal.effective_frames, 96_000);
    assert_eq!(normal.playhead_frame, 24_000);

    let dbl = engine.double_speed()?;
    assert_eq!(dbl.current_speed, SpeedMode::Double);
    assert_eq!(dbl.effective_frames, 48_000);
    assert_eq!(dbl.playhead_frame, 12_000);

    engine.undo()?;
    let restored = engine.sync_state().ok_or(LooperError::NoBaseLoop)?;
    assert_eq!(restored.current_speed, SpeedMode::Normal);
    assert_eq!(restored.playhead_frame, 24_000);
    engine.audit_invariants()?;
    Ok(())
}

#[test]
fn multiply_and_divide_loop_length_sync() -> Result<(), LooperError> {
    let mut engine = default_engine()?;
    engine.start_base_record()?;
    engine.finish_base_record(96_000, -18, String::from("和弦"))?;
    engine.advance_playhead(12_000)?;

    let mult = engine.multiply_loop_length(2)?;
    assert_eq!(mult.base_frames, 192_000);
    assert_eq!(mult.effective_frames, 192_000);
    assert_eq!(mult.playhead_frame, 12_000);

    let div = engine.divide_loop_length(2)?;
    assert_eq!(div.base_frames, 96_000);
    assert_eq!(div.effective_frames, 96_000);
    engine.audit_invariants()?;
    Ok(())
}

#[test]
fn mute_toggle_and_mix_weights() -> Result<(), LooperError> {
    let mut engine = default_engine()?;
    engine.start_base_record()?;
    let base_id = engine.finish_base_record(96_000, -12, String::from("底鼓"))?;
    let eff = engine
        .sync_state()
        .ok_or(LooperError::NoBaseLoop)?
        .effective_frames;

    engine.start_overdub()?;
    let dub_id = engine.commit_overdub(
        LayerRole::ReverseOverdub,
        eff,
        -6_000,
        800,
        true,
        -24,
        String::from("反转铺底"),
    )?;

    let weights = engine.compute_layer_mix_weights();
    assert_eq!(weights.len(), 2);
    let w_base = weights.get(&base_id).copied().unwrap_or(0.0);
    let w_dub = weights.get(&dub_id).copied().unwrap_or(0.0);
    assert!((w_base - 1.0).abs() < 1e-6);
    assert!((w_dub - 0.501_187).abs() < 1e-4);

    let state = engine.toggle_layer_mute(dub_id)?;
    assert_eq!(state, LayerState::Muted);
    assert_eq!(engine.compute_layer_mix_weights().len(), 1);
    assert_eq!(engine.summary().muted_layers, 1);

    engine.undo()?;
    assert_eq!(engine.summary().muted_layers, 0);
    assert_eq!(engine.compute_layer_mix_weights().len(), 2);
    engine.audit_invariants()?;
    Ok(())
}

#[test]
fn snapshot_save_and_restore_roundtrip() -> Result<(), LooperError> {
    let mut engine = default_engine()?;
    engine.start_base_record()?;
    engine.finish_base_record(96_000, -20, String::from("主律动"))?;
    let eff = engine
        .sync_state()
        .ok_or(LooperError::NoBaseLoop)?
        .effective_frames;
    engine.start_overdub()?;
    engine.commit_overdub(
        LayerRole::Overdub,
        eff,
        0,
        1_000,
        false,
        -15,
        String::from("合成器"),
    )?;

    let snap_id = engine.save_snapshot(String::from("副歌前"));
    engine.clear();
    assert_eq!(engine.transport_state(), TransportState::Cleared);
    assert_eq!(engine.summary().total_layers, 0);

    engine.restore_snapshot(snap_id)?;
    assert_eq!(engine.transport_state(), TransportState::Playing);
    assert_eq!(engine.summary().total_layers, 2);
    assert_eq!(engine.summary().active_layers, 2);
    engine.audit_invariants()?;
    Ok(())
}

#[test]
fn error_guards_and_chinese_messages() -> Result<(), LooperError> {
    let mut engine = default_engine()?;
    let err_no_base = engine
        .start_overdub()
        .err()
        .ok_or(LooperError::NoBaseLoop)?;
    assert!(err_no_base.to_string().contains("基础循环层"));

    let err_undo = engine.undo().err().ok_or(LooperError::NothingToUndo)?;
    assert!(err_undo.to_string().contains("撤销"));

    let err_redo = engine.redo().err().ok_or(LooperError::NothingToRedo)?;
    assert!(err_redo.to_string().contains("重做"));

    let err_ratio = SpeedMode::from_ratio(3, 2)
        .err()
        .ok_or(LooperError::RateRatioOutOfBounds { num: 3, den: 2 })?;
    assert!(err_ratio.to_string().contains("比例"));

    engine.start_base_record()?;
    engine.finish_base_record(96_000, -10, String::from("基准"))?;
    engine.start_overdub()?;
    let err_len = engine
        .commit_overdub(
            LayerRole::Overdub,
            12_345,
            0,
            1_000,
            false,
            -10,
            String::from("错误长度"),
        )
        .err()
        .ok_or(LooperError::LengthMismatch {
            expected: 96_000,
            actual: 12_345,
        })?;
    assert!(err_len.to_string().contains("帧长度不匹配"));
    Ok(())
}

#[test]
fn playhead_advance_wraps_and_tracks_cycles() -> Result<(), LooperError> {
    let mut engine = default_engine()?;
    engine.start_base_record()?;
    engine.finish_base_record(96_000, -12, String::from("循环"))?;
    let wraps = engine.advance_playhead(250_000)?;
    assert_eq!(wraps, 2);
    let sync = engine.sync_state().ok_or(LooperError::NoBaseLoop)?;
    assert_eq!(sync.playhead_frame, 58_000);
    engine.stop()?;
    assert_eq!(engine.transport_state(), TransportState::Stopped);
    engine.play()?;
    assert_eq!(engine.transport_state(), TransportState::Playing);
    engine.audit_invariants()?;
    Ok(())
}
