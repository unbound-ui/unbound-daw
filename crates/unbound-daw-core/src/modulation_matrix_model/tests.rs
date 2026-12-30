use std::collections::BTreeMap;

use super::{
    MAX_MOD_DEPTH, MAX_MOD_SLOTS, MAX_UNDO_HISTORY, MIN_MOD_DEPTH, MOD_MATRIX_EXTRA_FIELD_KEY,
    MOD_MATRIX_SCHEMA_VERSION, ModCurveShape, ModMatrixError, ModPolarity, ModRouteSlot,
    ModSourceKind, ModTargetKind, ModulationMatrixHistory, ModulationMatrixModel,
};

fn make_slot(slot_id: u32, target_param_id: &str, depth: f32) -> ModRouteSlot {
    ModRouteSlot {
        slot_id,
        source_kind: ModSourceKind::Lfo,
        source_index: 0,
        target_kind: ModTargetKind::FilterCutoff,
        target_index: 0,
        target_param_id: target_param_id.to_string(),
        depth,
        polarity: ModPolarity::Bipolar,
        curve: ModCurveShape::Linear,
        bypassed: false,
        inverted: false,
    }
}

#[test]
fn empty_matrix_validate_and_json_roundtrip() -> Result<(), String> {
    let model = ModulationMatrixModel::default();
    assert_eq!(model.schema_version, MOD_MATRIX_SCHEMA_VERSION);
    assert_eq!(model.active_slot_count(), 0);
    model.validate().map_err(|e| e.to_string())?;

    let encoded = model.to_json().map_err(|e| e.to_string())?;
    assert_eq!(encoded, "{\"schema_version\":1,\"slots\":[]}");
    let decoded = ModulationMatrixModel::from_json(&encoded).map_err(|e| e.to_string())?;
    assert_eq!(decoded, model);
    Ok(())
}

#[test]
fn enum_keys_and_chinese_display_names_cover_all_variants() -> Result<(), String> {
    let sources = [
        ModSourceKind::Lfo,
        ModSourceKind::Envelope,
        ModSourceKind::MacroKnob,
        ModSourceKind::Velocity,
        ModSourceKind::Aftertouch,
        ModSourceKind::ModWheel,
        ModSourceKind::SidechainFollower,
    ];
    for src in sources {
        let parsed = ModSourceKind::from_str_key(src.as_str()).map_err(|e| e.to_string())?;
        assert_eq!(parsed, src);
        assert!(!src.display_name_zh().is_empty());
    }
    assert!(matches!(
        ModSourceKind::from_str_key("invalid_src"),
        Err(ModMatrixError::UnknownSourceKind(_))
    ));

    let targets = [
        ModTargetKind::FilterCutoff,
        ModTargetKind::FilterResonance,
        ModTargetKind::OscPitch,
        ModTargetKind::OscDetune,
        ModTargetKind::OscMix,
        ModTargetKind::AmpGain,
        ModTargetKind::Pan,
        ModTargetKind::LfoRate,
        ModTargetKind::LfoDepth,
        ModTargetKind::EnvelopeDecay,
        ModTargetKind::EffectMix,
        ModTargetKind::CustomParam,
    ];
    for tgt in targets {
        let parsed = ModTargetKind::from_str_key(tgt.as_str()).map_err(|e| e.to_string())?;
        assert_eq!(parsed, tgt);
        assert!(!tgt.display_name_zh().is_empty());
    }
    assert!(matches!(
        ModTargetKind::from_str_key("invalid_tgt"),
        Err(ModMatrixError::UnknownTargetKind(_))
    ));

    for pol in [ModPolarity::Unipolar, ModPolarity::Bipolar] {
        let parsed = ModPolarity::from_str_key(pol.as_str()).map_err(|e| e.to_string())?;
        assert_eq!(parsed, pol);
    }
    assert!(matches!(
        ModPolarity::from_str_key("tripolar"),
        Err(ModMatrixError::UnknownPolarity(_))
    ));

    let curves = [
        ModCurveShape::Linear,
        ModCurveShape::Exponential,
        ModCurveShape::Logarithmic,
        ModCurveShape::SCurve,
        ModCurveShape::Stepped,
    ];
    for curve in curves {
        let parsed = ModCurveShape::from_str_key(curve.as_str()).map_err(|e| e.to_string())?;
        assert_eq!(parsed, curve);
        let mid = curve.shape_unit(0.5);
        assert!(mid.is_finite());
        assert!((0.0..=1.0).contains(&mid));
    }
    assert!(matches!(
        ModCurveShape::from_str_key("cubic_unknown"),
        Err(ModMatrixError::UnknownCurveShape(_))
    ));
    Ok(())
}

#[test]
fn fixed_64_slots_capacity_update_and_remove() -> Result<(), String> {
    let mut model = ModulationMatrixModel::new();
    for i in 0..MAX_MOD_SLOTS {
        let slot_id = (i as u32) + 1;
        let idx = model
            .upsert_slot(make_slot(slot_id, &format!("synth.param.{slot_id}"), 0.25))
            .map_err(|e| e.to_string())?;
        assert_eq!(idx, i);
    }
    assert_eq!(model.active_slot_count(), MAX_MOD_SLOTS);

    let overflow = model.upsert_slot(make_slot(999, "synth.param.overflow", 0.5));
    assert_eq!(
        overflow,
        Err(ModMatrixError::SlotLimitExceeded {
            max: MAX_MOD_SLOTS,
            actual: MAX_MOD_SLOTS + 1,
        })
    );
    assert_eq!(model.active_slot_count(), MAX_MOD_SLOTS);

    let updated_idx = model
        .upsert_slot(make_slot(1, "synth.param.updated", -0.75))
        .map_err(|e| e.to_string())?;
    assert_eq!(updated_idx, 0);
    assert_eq!(model.active_slot_count(), MAX_MOD_SLOTS);

    let removed = model.remove_slot(1).map_err(|e| e.to_string())?;
    assert_eq!(removed.target_param_id, "synth.param.updated");
    assert_eq!(model.active_slot_count(), MAX_MOD_SLOTS - 1);

    let reinserted_idx = model
        .upsert_slot(make_slot(999, "synth.param.reused", 0.5))
        .map_err(|e| e.to_string())?;
    assert_eq!(reinserted_idx, 0);
    assert_eq!(model.active_slot_count(), MAX_MOD_SLOTS);
    Ok(())
}

#[test]
fn depth_clamping_and_is_finite_validation() -> Result<(), String> {
    assert_eq!(ModRouteSlot::clamp_depth(2.5), Ok(MAX_MOD_DEPTH));
    assert_eq!(ModRouteSlot::clamp_depth(-3.2), Ok(MIN_MOD_DEPTH));
    assert_eq!(ModRouteSlot::clamp_depth(-0.0), Ok(0.0));
    assert_eq!(
        ModRouteSlot::clamp_depth(f32::NAN),
        Err(ModMatrixError::NonFiniteDepth)
    );
    assert_eq!(
        ModRouteSlot::clamp_depth(f32::INFINITY),
        Err(ModMatrixError::NonFiniteDepth)
    );
    assert_eq!(
        ModRouteSlot::clamp_depth(f32::NEG_INFINITY),
        Err(ModMatrixError::NonFiniteDepth)
    );

    let mut model = ModulationMatrixModel::new();
    model
        .upsert_slot_clamped(make_slot(1, "filter.cutoff", 4.2))
        .map_err(|e| e.to_string())?;
    let (_, slot) = model
        .find_slot(1)
        .ok_or_else(|| "槽位 1 应当存在".to_string())?;
    assert_eq!(slot.depth, 1.0);

    let clamped = model
        .set_depth_clamped(1, -9.0)
        .map_err(|e| e.to_string())?;
    assert_eq!(clamped, -1.0);

    assert_eq!(
        model.set_depth_clamped(1, f32::NAN),
        Err(ModMatrixError::NonFiniteDepth)
    );
    assert_eq!(
        model.set_depth_strict(1, 1.25),
        Err(ModMatrixError::DepthOutOfRange {
            slot_id: 1,
            depth: 1.25,
        })
    );
    model.set_depth_strict(1, -0.5).map_err(|e| e.to_string())?;
    let (_, slot_after) = model
        .find_slot(1)
        .ok_or_else(|| "槽位 1 应当存在".to_string())?;
    assert_eq!(slot_after.depth, -0.5);
    Ok(())
}

#[test]
fn empty_target_param_and_duplicate_slot_id_rejected() {
    let mut model = ModulationMatrixModel::new();
    let empty_err = model.upsert_slot(make_slot(10, "   ", 0.5));
    assert_eq!(
        empty_err,
        Err(ModMatrixError::EmptyTargetParamId { slot_id: 10 })
    );

    model.slots[0] = Some(make_slot(7, "filter.cutoff", 0.3));
    model.slots[1] = Some(make_slot(7, "filter.resonance", 0.4));
    assert_eq!(
        model.validate(),
        Err(ModMatrixError::DuplicateSlotId { slot_id: 7 })
    );
}

#[test]
fn cycle_detection_blocks_direct_and_multi_hop_feedback() -> Result<(), String> {
    let mut model = ModulationMatrixModel::new();
    let self_loop = ModRouteSlot {
        slot_id: 1,
        source_kind: ModSourceKind::Lfo,
        source_index: 2,
        target_kind: ModTargetKind::LfoRate,
        target_index: 2,
        target_param_id: "lfo.2.rate".to_string(),
        depth: 0.5,
        polarity: ModPolarity::Bipolar,
        curve: ModCurveShape::Linear,
        bypassed: false,
        inverted: false,
    };
    assert_eq!(
        model.upsert_slot(self_loop),
        Err(ModMatrixError::CycleDetected {
            node: "lfo:2".to_string(),
        })
    );
    assert_eq!(model.active_slot_count(), 0);

    let hop_a = ModRouteSlot {
        slot_id: 1,
        source_kind: ModSourceKind::Lfo,
        source_index: 0,
        target_kind: ModTargetKind::LfoDepth,
        target_index: 1,
        target_param_id: "lfo.1.depth".to_string(),
        depth: 0.4,
        polarity: ModPolarity::Bipolar,
        curve: ModCurveShape::Linear,
        bypassed: false,
        inverted: false,
    };
    let hop_b = ModRouteSlot {
        slot_id: 2,
        source_kind: ModSourceKind::Lfo,
        source_index: 1,
        target_kind: ModTargetKind::LfoRate,
        target_index: 0,
        target_param_id: "lfo.0.rate".to_string(),
        depth: 0.4,
        polarity: ModPolarity::Bipolar,
        curve: ModCurveShape::Linear,
        bypassed: false,
        inverted: false,
    };
    model.upsert_slot(hop_a).map_err(|e| e.to_string())?;
    assert!(matches!(
        model.upsert_slot(hop_b),
        Err(ModMatrixError::CycleDetected { .. })
    ));
    assert_eq!(model.active_slot_count(), 1);

    let env_self = ModRouteSlot {
        slot_id: 3,
        source_kind: ModSourceKind::Envelope,
        source_index: 0,
        target_kind: ModTargetKind::EnvelopeDecay,
        target_index: 0,
        target_param_id: "env.0.decay".to_string(),
        depth: 0.2,
        polarity: ModPolarity::Unipolar,
        curve: ModCurveShape::Linear,
        bypassed: false,
        inverted: false,
    };
    assert_eq!(
        model.upsert_slot(env_self),
        Err(ModMatrixError::CycleDetected {
            node: "envelope:0".to_string(),
        })
    );
    Ok(())
}

#[test]
fn modulation_evaluation_bypass_invert_and_curves() -> Result<(), String> {
    let mut slot = make_slot(1, "osc.pitch", 0.5);
    assert_eq!(slot.effective_depth(), 0.5);
    let out = slot.evaluate_modulation(-0.5).map_err(|e| e.to_string())?;
    assert!((out - (-0.25)).abs() < 1e-6);

    slot.inverted = true;
    assert_eq!(slot.effective_depth(), -0.5);
    let out_inv = slot.evaluate_modulation(-0.5).map_err(|e| e.to_string())?;
    assert!((out_inv - 0.25).abs() < 1e-6);

    slot.bypassed = true;
    assert_eq!(slot.effective_depth(), 0.0);
    let out_byp = slot.evaluate_modulation(1.0).map_err(|e| e.to_string())?;
    assert_eq!(out_byp, 0.0);

    slot.bypassed = false;
    slot.inverted = false;
    slot.polarity = ModPolarity::Unipolar;
    slot.curve = ModCurveShape::Exponential;
    let out_uni = slot.evaluate_modulation(0.5).map_err(|e| e.to_string())?;
    assert!((out_uni - 0.125).abs() < 1e-6);

    assert_eq!(
        slot.evaluate_modulation(f32::NAN),
        Err(ModMatrixError::NonFiniteSourceValue)
    );
    Ok(())
}

#[test]
fn deterministic_json_and_extra_field_roundtrip() -> Result<(), String> {
    let mut slot_a = make_slot(20, "filter.cutoff\"quote\\path", 0.75);
    slot_a.source_kind = ModSourceKind::Envelope;
    slot_a.target_kind = ModTargetKind::CustomParam;
    slot_a.curve = ModCurveShape::SCurve;

    let mut slot_b = make_slot(5, "amp.gain", -0.25);
    slot_b.source_kind = ModSourceKind::MacroKnob;
    slot_b.target_kind = ModTargetKind::AmpGain;
    slot_b.polarity = ModPolarity::Unipolar;
    slot_b.inverted = true;

    let mut model_one = ModulationMatrixModel::new();
    model_one
        .upsert_slot(slot_a.clone())
        .map_err(|e| e.to_string())?;
    model_one
        .upsert_slot(slot_b.clone())
        .map_err(|e| e.to_string())?;

    let mut model_two = ModulationMatrixModel::new();
    model_two.upsert_slot(slot_b).map_err(|e| e.to_string())?;
    model_two.upsert_slot(slot_a).map_err(|e| e.to_string())?;

    let json_one = model_one.to_json().map_err(|e| e.to_string())?;
    let json_two = model_two.to_json().map_err(|e| e.to_string())?;
    assert_eq!(json_one, json_two);

    let mut extra = BTreeMap::new();
    assert_eq!(
        ModulationMatrixModel::read_extra_field(&extra).map_err(|e| e.to_string())?,
        None
    );
    model_one
        .write_extra_field(&mut extra)
        .map_err(|e| e.to_string())?;
    assert!(extra.contains_key(MOD_MATRIX_EXTRA_FIELD_KEY));

    let restored = ModulationMatrixModel::read_extra_field(&extra)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "扩展字段读取结果不应为空".to_string())?;
    assert_eq!(restored.ordered_slots(), model_one.ordered_slots());
    Ok(())
}

#[test]
fn json_decoder_rejects_invalid_payloads() {
    assert!(matches!(
        ModulationMatrixModel::from_json("{\"schema_version\":2,\"slots\":[]}"),
        Err(ModMatrixError::UnsupportedSchemaVersion {
            expected: 1,
            found: 2,
        })
    ));
    assert!(matches!(
        ModulationMatrixModel::from_json("{\"schema_version\":1,\"slots\":[],\"extra\":true}"),
        Err(ModMatrixError::CodecError(_))
    ));
    assert!(matches!(
        ModulationMatrixModel::from_json(
            "{\"schema_version\":1,\"schema_version\":1,\"slots\":[]}"
        ),
        Err(ModMatrixError::CodecError(_))
    ));
    assert!(matches!(
        ModulationMatrixModel::from_json("{\"schema_version\":1,\"slots\":[]} trailing"),
        Err(ModMatrixError::CodecError(_))
    ));
    let overflow_depth = concat!(
        "{\"schema_version\":1,\"slots\":[{\"bypassed\":false,\"curve\":\"linear\",",
        "\"depth\":1e40,\"inverted\":false,\"polarity\":\"bipolar\",\"slot_id\":1,",
        "\"source_index\":0,\"source_kind\":\"lfo\",\"target_index\":0,",
        "\"target_kind\":\"filter_cutoff\",\"target_param_id\":\"filter.cutoff\"}]}"
    );
    assert_eq!(
        ModulationMatrixModel::from_json(overflow_depth),
        Err(ModMatrixError::NonFiniteDepth)
    );
}

#[test]
fn atomic_undo_redo_and_rollback_on_failure() -> Result<(), String> {
    let mut history = ModulationMatrixHistory::with_default_capacity(ModulationMatrixModel::new())
        .map_err(|e| e.to_string())?;
    assert!(!history.can_undo());
    assert!(!history.can_redo());
    assert_eq!(history.undo(), Err(ModMatrixError::UndoHistoryEmpty));
    assert_eq!(history.redo(), Err(ModMatrixError::RedoHistoryEmpty));

    history
        .upsert_slot(make_slot(1, "filter.cutoff", 0.5))
        .map_err(|e| e.to_string())?;
    history
        .set_depth_clamped(1, 2.0)
        .map_err(|e| e.to_string())?;
    history.set_bypass(1, true).map_err(|e| e.to_string())?;
    assert_eq!(history.undo_len(), 3);
    assert_eq!(history.redo_len(), 0);

    let failed = history.set_depth_clamped(1, f32::NAN);
    assert_eq!(failed, Err(ModMatrixError::NonFiniteDepth));
    assert_eq!(history.undo_len(), 3);
    let (_, slot_still_bypassed) = history
        .current()
        .find_slot(1)
        .ok_or_else(|| "槽位 1 应当保持不变".to_string())?;
    assert!(slot_still_bypassed.bypassed);
    assert_eq!(slot_still_bypassed.depth, 1.0);

    history.undo().map_err(|e| e.to_string())?;
    let (_, slot_unbypassed) = history
        .current()
        .find_slot(1)
        .ok_or_else(|| "撤销后槽位 1 应当存在".to_string())?;
    assert!(!slot_unbypassed.bypassed);
    assert_eq!(history.redo_len(), 1);

    history.redo().map_err(|e| e.to_string())?;
    let (_, slot_redone) = history
        .current()
        .find_slot(1)
        .ok_or_else(|| "重做后槽位 1 应当存在".to_string())?;
    assert!(slot_redone.bypassed);
    assert_eq!(history.redo_len(), 0);

    history.undo().map_err(|e| e.to_string())?;
    history
        .upsert_slot_clamped(make_slot(2, "pan.pos", -2.5))
        .map_err(|e| e.to_string())?;
    assert!(!history.can_redo());
    assert_eq!(history.current().active_slot_count(), 2);

    history.remove_slot(2).map_err(|e| e.to_string())?;
    assert_eq!(history.current().active_slot_count(), 1);

    history.clear_history();
    assert!(!history.can_undo());
    assert!(!history.can_redo());
    Ok(())
}

#[test]
fn history_capacity_bounds_and_fifo_eviction() -> Result<(), String> {
    assert_eq!(
        ModulationMatrixHistory::new(ModulationMatrixModel::new(), 0),
        Err(ModMatrixError::InvalidHistoryCapacity {
            actual: 0,
            max: MAX_UNDO_HISTORY,
        })
    );
    assert_eq!(
        ModulationMatrixHistory::new(ModulationMatrixModel::new(), MAX_UNDO_HISTORY + 1),
        Err(ModMatrixError::InvalidHistoryCapacity {
            actual: MAX_UNDO_HISTORY + 1,
            max: MAX_UNDO_HISTORY,
        })
    );

    let mut history =
        ModulationMatrixHistory::new(ModulationMatrixModel::new(), 3).map_err(|e| e.to_string())?;
    for id in 1..=5u32 {
        history
            .upsert_slot(make_slot(id, &format!("param.{id}"), 0.2))
            .map_err(|e| e.to_string())?;
    }
    assert_eq!(history.undo_len(), 3);
    assert_eq!(history.current().active_slot_count(), 5);

    history.undo().map_err(|e| e.to_string())?;
    history.undo().map_err(|e| e.to_string())?;
    history.undo().map_err(|e| e.to_string())?;
    assert_eq!(history.current().active_slot_count(), 2);
    assert_eq!(history.undo(), Err(ModMatrixError::UndoHistoryEmpty));
    Ok(())
}

#[test]
fn set_inverted_and_chinese_error_messages_verified() -> Result<(), String> {
    let mut model = ModulationMatrixModel::new();
    model
        .upsert_slot(make_slot(1, "effect.mix", 0.6))
        .map_err(|e| e.to_string())?;
    model.set_inverted(1, true).map_err(|e| e.to_string())?;
    let (_, slot) = model
        .find_slot(1)
        .ok_or_else(|| "槽位 1 应当存在".to_string())?;
    assert!(slot.inverted);
    assert_eq!(
        model.set_inverted(99, false),
        Err(ModMatrixError::SlotNotFound { slot_id: 99 })
    );

    let errors = [
        ModMatrixError::UnsupportedSchemaVersion {
            expected: 1,
            found: 9,
        },
        ModMatrixError::SlotLimitExceeded {
            max: 64,
            actual: 65,
        },
        ModMatrixError::DuplicateSlotId { slot_id: 1 },
        ModMatrixError::SlotNotFound { slot_id: 2 },
        ModMatrixError::EmptyTargetParamId { slot_id: 3 },
        ModMatrixError::NonFiniteDepth,
        ModMatrixError::NonFiniteSourceValue,
        ModMatrixError::DepthOutOfRange {
            slot_id: 4,
            depth: 2.0,
        },
        ModMatrixError::CycleDetected {
            node: "lfo:0".to_string(),
        },
        ModMatrixError::UnknownSourceKind("x".to_string()),
        ModMatrixError::UnknownTargetKind("y".to_string()),
        ModMatrixError::UnknownPolarity("z".to_string()),
        ModMatrixError::UnknownCurveShape("w".to_string()),
        ModMatrixError::InvalidHistoryCapacity { actual: 0, max: 64 },
        ModMatrixError::UndoHistoryEmpty,
        ModMatrixError::RedoHistoryEmpty,
        ModMatrixError::CodecError("格式错误".to_string()),
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
    Ok(())
}
