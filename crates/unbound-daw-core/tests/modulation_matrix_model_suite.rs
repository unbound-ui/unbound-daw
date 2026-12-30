#[path = "../src/modulation_matrix_model/mod.rs"]
mod modulation_matrix_model;

use modulation_matrix_model::{
    MAX_MOD_DEPTH, MAX_MOD_SLOTS, MAX_UNDO_HISTORY, MIN_MOD_DEPTH, MOD_MATRIX_EXTRA_FIELD_KEY,
    MOD_MATRIX_SCHEMA_VERSION, ModCurveShape, ModMatrixError, ModPolarity, ModRouteSlot,
    ModSourceKind, ModTargetKind, ModulationMatrixHistory, ModulationMatrixModel,
};
use std::collections::BTreeMap;
use std::error::Error;

fn make_route(
    slot_id: u32,
    source_kind: ModSourceKind,
    source_index: u16,
    target_kind: ModTargetKind,
    target_index: u16,
    target_param_id: &str,
    depth: f32,
) -> ModRouteSlot {
    ModRouteSlot {
        slot_id,
        source_kind,
        source_index,
        target_kind,
        target_index,
        target_param_id: target_param_id.to_string(),
        depth,
        polarity: ModPolarity::Bipolar,
        curve: ModCurveShape::Linear,
        bypassed: false,
        inverted: false,
    }
}

fn make_filter_slot(slot_id: u32, target_param_id: &str, depth: f32) -> ModRouteSlot {
    make_route(
        slot_id,
        ModSourceKind::Lfo,
        0,
        ModTargetKind::FilterCutoff,
        0,
        target_param_id,
        depth,
    )
}

fn assert_error_trait(err: &dyn Error) {
    assert!(!err.to_string().is_empty());
    assert!(err.source().is_none());
}

#[test]
fn slot_capacity_64_full_roundtrip_reuse_and_overflow() -> Result<(), String> {
    let mut model = ModulationMatrixModel::new();
    for i in 0..MAX_MOD_SLOTS {
        let slot_id = ((MAX_MOD_SLOTS - i) as u32) * 10;
        let depth = ((i as f32) / (MAX_MOD_SLOTS as f32)) * 2.0 - 1.0;
        let mut slot = make_filter_slot(slot_id, &format!("param.{slot_id}"), depth);
        slot.source_kind = match i % 7 {
            0 => ModSourceKind::Lfo,
            1 => ModSourceKind::Envelope,
            2 => ModSourceKind::MacroKnob,
            3 => ModSourceKind::Velocity,
            4 => ModSourceKind::Aftertouch,
            5 => ModSourceKind::ModWheel,
            _ => ModSourceKind::SidechainFollower,
        };
        slot.source_index = (i % 4) as u16;
        slot.bypassed = i % 5 == 0;
        slot.inverted = i % 3 == 0;
        let idx = model.upsert_slot(slot).map_err(|e| e.to_string())?;
        assert_eq!(idx, i);
    }
    assert_eq!(model.active_slot_count(), MAX_MOD_SLOTS);

    let overflow_slot = make_filter_slot(9999, "param.overflow", 0.5);
    assert_eq!(
        model.upsert_slot(overflow_slot),
        Err(ModMatrixError::SlotLimitExceeded {
            max: MAX_MOD_SLOTS,
            actual: MAX_MOD_SLOTS + 1,
        })
    );
    assert_eq!(model.active_slot_count(), MAX_MOD_SLOTS);

    let ordered = model.ordered_slots();
    assert_eq!(ordered.len(), MAX_MOD_SLOTS);
    for pair in ordered.windows(2) {
        assert!(pair[0].slot_id < pair[1].slot_id);
    }

    let encoded_full = model.to_json().map_err(|e| e.to_string())?;
    let decoded_full = ModulationMatrixModel::from_json(&encoded_full).map_err(|e| e.to_string())?;
    assert_eq!(decoded_full.ordered_slots(), model.ordered_slots());
    assert_eq!(decoded_full.active_slot_count(), MAX_MOD_SLOTS);

    let updated_idx = model
        .upsert_slot(make_filter_slot(640, "param.updated_640", -0.875))
        .map_err(|e| e.to_string())?;
    assert_eq!(updated_idx, 0);
    assert_eq!(model.active_slot_count(), MAX_MOD_SLOTS);

    let removed_a = model.remove_slot(320).map_err(|e| e.to_string())?;
    assert_eq!(removed_a.slot_id, 320);
    assert!(model.find_slot(320).is_none());
    let removed_b = model.remove_slot(640).map_err(|e| e.to_string())?;
    assert_eq!(removed_b.target_param_id, "param.updated_640");
    assert_eq!(model.active_slot_count(), MAX_MOD_SLOTS - 2);
    assert_eq!(
        model.remove_slot(320),
        Err(ModMatrixError::SlotNotFound { slot_id: 320 })
    );

    let reuse_idx = model
        .upsert_slot(make_filter_slot(7777, "param.reuse", 0.25))
        .map_err(|e| e.to_string())?;
    assert_eq!(reuse_idx, 0);
    assert_eq!(model.active_slot_count(), MAX_MOD_SLOTS - 1);

    let mut slots_json = String::from("{\"schema_version\":1,\"slots\":[");
    for idx in 0..=MAX_MOD_SLOTS {
        if idx > 0 {
            slots_json.push(',');
        }
        slots_json.push_str(&format!(
            "{{\"bypassed\":false,\"curve\":\"linear\",\"depth\":0.1,\"inverted\":false,\"polarity\":\"bipolar\",\"slot_id\":{},\"source_index\":0,\"source_kind\":\"lfo\",\"target_index\":0,\"target_kind\":\"filter_cutoff\",\"target_param_id\":\"p.{idx}\"}}",
            idx + 1
        ));
    }
    slots_json.push_str("]}");
    assert_eq!(
        ModulationMatrixModel::from_json(&slots_json),
        Err(ModMatrixError::SlotLimitExceeded {
            max: MAX_MOD_SLOTS,
            actual: MAX_MOD_SLOTS + 1,
        })
    );
    Ok(())
}

#[test]
fn bipolar_depth_clamping_normalization_and_curve_eval() -> Result<(), String> {
    assert_eq!(ModRouteSlot::clamp_depth(1.0001), Ok(MAX_MOD_DEPTH));
    assert_eq!(ModRouteSlot::clamp_depth(f32::MAX), Ok(MAX_MOD_DEPTH));
    assert_eq!(ModRouteSlot::clamp_depth(-1.0001), Ok(MIN_MOD_DEPTH));
    assert_eq!(ModRouteSlot::clamp_depth(f32::MIN), Ok(MIN_MOD_DEPTH));
    assert_eq!(ModRouteSlot::clamp_depth(1.0), Ok(1.0));
    assert_eq!(ModRouteSlot::clamp_depth(-1.0), Ok(-1.0));

    let norm_zero = ModRouteSlot::clamp_depth(-0.0).map_err(|e| e.to_string())?;
    assert_eq!(norm_zero.to_bits(), 0.0f32.to_bits());

    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(
            ModRouteSlot::clamp_depth(bad),
            Err(ModMatrixError::NonFiniteDepth)
        );
    }

    let mut model = ModulationMatrixModel::new();
    model
        .upsert_slot_clamped(make_filter_slot(1, "osc.pitch", 9.75))
        .map_err(|e| e.to_string())?;
    let (_, slot) = model
        .find_slot(1)
        .ok_or_else(|| "槽位 1 应当存在".to_string())?;
    assert_eq!(slot.depth, MAX_MOD_DEPTH);

    assert_eq!(
        model.set_depth_clamped(1, f32::INFINITY),
        Err(ModMatrixError::NonFiniteDepth)
    );
    assert_eq!(
        model.set_depth_strict(1, -1.01),
        Err(ModMatrixError::DepthOutOfRange {
            slot_id: 1,
            depth: -1.01,
        })
    );
    assert_eq!(
        model.set_depth_strict(1, f32::NEG_INFINITY),
        Err(ModMatrixError::NonFiniteDepth)
    );
    assert_eq!(
        model.set_depth_strict(404, 0.25),
        Err(ModMatrixError::SlotNotFound { slot_id: 404 })
    );
    assert_eq!(
        model.set_depth_clamped(404, 0.25),
        Err(ModMatrixError::SlotNotFound { slot_id: 404 })
    );

    model.set_depth_strict(1, -0.0).map_err(|e| e.to_string())?;
    let (_, zero_slot) = model
        .find_slot(1)
        .ok_or_else(|| "槽位 1 应当存在".to_string())?;
    assert_eq!(zero_slot.depth.to_bits(), 0.0f32.to_bits());

    let clamped_neg = model
        .set_depth_clamped(1, -2.5)
        .map_err(|e| e.to_string())?;
    assert_eq!(clamped_neg, MIN_MOD_DEPTH);

    let mut eval_slot = make_filter_slot(2, "filter.cutoff", 0.8);
    let curves = [
        (ModCurveShape::Linear, 0.5f32),
        (ModCurveShape::Exponential, 0.25f32),
        (ModCurveShape::Logarithmic, 0.5f32.sqrt()),
        (ModCurveShape::SCurve, 0.5f32),
        (ModCurveShape::Stepped, 0.5f32),
    ];
    for (curve, expected_unit) in curves {
        eval_slot.curve = curve;
        eval_slot.polarity = ModPolarity::Unipolar;
        eval_slot.inverted = false;
        eval_slot.bypassed = false;
        let uni = eval_slot
            .evaluate_modulation(0.5)
            .map_err(|e| e.to_string())?;
        assert!((uni - expected_unit * 0.8).abs() < 1e-5);

        eval_slot.polarity = ModPolarity::Bipolar;
        let neg_bi = eval_slot
            .evaluate_modulation(-0.5)
            .map_err(|e| e.to_string())?;
        assert!((neg_bi - (-expected_unit * 0.8)).abs() < 1e-5);
        assert!(eval_slot.evaluate_modulation(4.0).map_err(|e| e.to_string())? <= MAX_MOD_DEPTH);
        assert!(eval_slot.evaluate_modulation(-4.0).map_err(|e| e.to_string())? >= MIN_MOD_DEPTH);
    }

    eval_slot.inverted = true;
    let inv_out = eval_slot
        .evaluate_modulation(1.0)
        .map_err(|e| e.to_string())?;
    assert!((inv_out - (-0.8)).abs() < 1e-5);

    eval_slot.bypassed = true;
    assert_eq!(
        eval_slot
            .evaluate_modulation(-1.0)
            .map_err(|e| e.to_string())?,
        0.0
    );
    assert_eq!(
        eval_slot.evaluate_modulation(f32::NAN),
        Err(ModMatrixError::NonFiniteSourceValue)
    );
    assert_eq!(
        eval_slot.evaluate_modulation(f32::INFINITY),
        Err(ModMatrixError::NonFiniteSourceValue)
    );
    Ok(())
}

#[test]
fn cycle_detection_self_multi_hop_update_and_diamond_dag() -> Result<(), String> {
    let mut model = ModulationMatrixModel::new();

    let self_lfo = make_route(
        1,
        ModSourceKind::Lfo,
        3,
        ModTargetKind::LfoRate,
        3,
        "lfo.3.rate",
        0.3,
    );
    assert_eq!(
        model.upsert_slot(self_lfo),
        Err(ModMatrixError::CycleDetected {
            node: "lfo:3".to_string(),
        })
    );
    assert_eq!(model.active_slot_count(), 0);

    let self_env = make_route(
        2,
        ModSourceKind::Envelope,
        1,
        ModTargetKind::EnvelopeDecay,
        1,
        "env.1.decay",
        0.4,
    );
    assert_eq!(
        model.upsert_slot(self_env),
        Err(ModMatrixError::CycleDetected {
            node: "envelope:1".to_string(),
        })
    );

    model
        .upsert_slot(make_route(
            10,
            ModSourceKind::Lfo,
            0,
            ModTargetKind::LfoRate,
            1,
            "lfo.1.rate",
            0.5,
        ))
        .map_err(|e| e.to_string())?;
    model
        .upsert_slot(make_route(
            11,
            ModSourceKind::Lfo,
            1,
            ModTargetKind::LfoDepth,
            2,
            "lfo.2.depth",
            0.5,
        ))
        .map_err(|e| e.to_string())?;
    model
        .upsert_slot(make_route(
            12,
            ModSourceKind::Lfo,
            0,
            ModTargetKind::LfoDepth,
            3,
            "lfo.3.depth",
            0.25,
        ))
        .map_err(|e| e.to_string())?;
    model
        .upsert_slot(make_route(
            13,
            ModSourceKind::Lfo,
            3,
            ModTargetKind::LfoRate,
            2,
            "lfo.2.rate",
            0.25,
        ))
        .map_err(|e| e.to_string())?;
    assert_eq!(model.active_slot_count(), 4);

    let three_hop_close = make_route(
        14,
        ModSourceKind::Lfo,
        2,
        ModTargetKind::LfoRate,
        0,
        "lfo.0.rate",
        0.6,
    );
    assert!(matches!(
        model.upsert_slot(three_hop_close.clone()),
        Err(ModMatrixError::CycleDetected { .. })
    ));
    assert_eq!(model.active_slot_count(), 4);

    let update_into_cycle = make_route(
        13,
        ModSourceKind::Lfo,
        2,
        ModTargetKind::LfoRate,
        0,
        "lfo.0.rate",
        0.6,
    );
    assert!(matches!(
        model.upsert_slot(update_into_cycle),
        Err(ModMatrixError::CycleDetected { .. })
    ));
    let (_, kept) = model
        .find_slot(13)
        .ok_or_else(|| "槽位 13 应当保持原状".to_string())?;
    assert_eq!(kept.source_index, 3);
    assert_eq!(kept.target_index, 2);

    model.remove_slot(11).map_err(|e| e.to_string())?;
    model.remove_slot(13).map_err(|e| e.to_string())?;
    model
        .upsert_slot(three_hop_close)
        .map_err(|e| e.to_string())?;
    assert_eq!(model.active_slot_count(), 3);

    let cycle_json = concat!(
        "{\"schema_version\":1,\"slots\":[",
        "{\"bypassed\":false,\"curve\":\"linear\",\"depth\":0.5,\"inverted\":false,",
        "\"polarity\":\"bipolar\",\"slot_id\":1,\"source_index\":0,\"source_kind\":\"lfo\",",
        "\"target_index\":1,\"target_kind\":\"lfo_rate\",\"target_param_id\":\"lfo.1.rate\"},",
        "{\"bypassed\":false,\"curve\":\"linear\",\"depth\":0.5,\"inverted\":false,",
        "\"polarity\":\"bipolar\",\"slot_id\":2,\"source_index\":1,\"source_kind\":\"lfo\",",
        "\"target_index\":0,\"target_kind\":\"lfo_depth\",\"target_param_id\":\"lfo.0.depth\"}",
        "]}"
    );
    assert!(matches!(
        ModulationMatrixModel::from_json(cycle_json),
        Err(ModMatrixError::CycleDetected { .. })
    ));
    Ok(())
}

#[test]
fn json_codec_escaping_whitespace_ordering_and_extra_field() -> Result<(), String> {
    let mut slot_high = make_route(
        30,
        ModSourceKind::SidechainFollower,
        2,
        ModTargetKind::CustomParam,
        0,
        "synth/\"滤波器\"\\line\n\t\r\u{0007}",
        -0.0,
    );
    slot_high.curve = ModCurveShape::Stepped;
    slot_high.polarity = ModPolarity::Unipolar;
    slot_high.bypassed = true;

    let mut slot_low = make_route(
        5,
        ModSourceKind::ModWheel,
        0,
        ModTargetKind::Pan,
        1,
        "mixer.pan.1",
        0.625,
    );
    slot_low.curve = ModCurveShape::Logarithmic;
    slot_low.inverted = true;

    let mut model_a = ModulationMatrixModel::new();
    model_a
        .upsert_slot(slot_high.clone())
        .map_err(|e| e.to_string())?;
    model_a
        .upsert_slot(slot_low.clone())
        .map_err(|e| e.to_string())?;

    let mut model_b = ModulationMatrixModel::new();
    model_b.upsert_slot(slot_low).map_err(|e| e.to_string())?;
    model_b.upsert_slot(slot_high).map_err(|e| e.to_string())?;

    let json_a = model_a.to_json().map_err(|e| e.to_string())?;
    let json_b = model_b.to_json().map_err(|e| e.to_string())?;
    assert_eq!(json_a, json_b);
    assert!(json_a.contains("\"depth\":0.0"));
    assert!(!json_a.contains("-0.0"));
    assert!(json_a.contains("\\u0007"));

    let spaced = format!("  \n\t {json_a} \r\n ");
    let parsed_spaced = ModulationMatrixModel::from_json(&spaced).map_err(|e| e.to_string())?;
    assert_eq!(parsed_spaced.ordered_slots(), model_a.ordered_slots());

    let mut extra = BTreeMap::new();
    extra.insert("unrelated_key".to_string(), "keep_me".to_string());
    assert_eq!(
        ModulationMatrixModel::read_extra_field(&extra).map_err(|e| e.to_string())?,
        None
    );

    model_a
        .write_extra_field(&mut extra)
        .map_err(|e| e.to_string())?;
    assert_eq!(extra.get("unrelated_key").map(String::as_str), Some("keep_me"));
    assert_eq!(
        extra.get(MOD_MATRIX_EXTRA_FIELD_KEY).map(String::as_str),
        Some(json_a.as_str())
    );

    let restored = ModulationMatrixModel::read_extra_field(&extra)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "扩展字段应当包含矩阵模型".to_string())?;
    assert_eq!(restored.ordered_slots(), model_a.ordered_slots());

    extra.insert(MOD_MATRIX_EXTRA_FIELD_KEY.to_string(), "{bad".to_string());
    assert!(matches!(
        ModulationMatrixModel::read_extra_field(&extra),
        Err(ModMatrixError::CodecError(_))
    ));
    Ok(())
}

#[test]
fn json_decoder_rejects_malformed_and_invalid_payloads() {
    let codec_invalid_cases = [
        "[]",
        "123",
        "\"text\"",
        "null",
        "{\"schema_version\":1}",
        "{\"slots\":[]}",
        "{\"schema_version\":1,\"slots\":{},\"extra\":1}",
        "{\"schema_version\":1,\"slots\":[],\"extra\":true}",
        "{\"schema_version\":1,\"schema_version\":1,\"slots\":[]}",
        "{\"schema_version\":1,\"slots\":[]} junk",
        "{\"schema_version\":1,\"slots\":[42]}",
        "{\"schema_version\":1,\"slots\":[{\"bypassed\":false,\"curve\":\"linear\",\"depth\":0.1,\"inverted\":false,\"polarity\":\"bipolar\",\"slot_id\":1,\"source_index\":0,\"source_kind\":\"lfo\",\"target_index\":0,\"target_kind\":\"filter_cutoff\",\"target_param_id\":\"p\",\"unknown\":1}]}",
        "{\"schema_version\":1,\"slots\":[{\"bypassed\":false,\"curve\":\"linear\",\"depth\":01,\"inverted\":false,\"polarity\":\"bipolar\",\"slot_id\":1,\"source_index\":0,\"source_kind\":\"lfo\",\"target_index\":0,\"target_kind\":\"filter_cutoff\",\"target_param_id\":\"p\"}]}",
        "{\"schema_version\":1,\"slots\":[{\"bypassed\":false,\"curve\":\"linear\",\"depth\":1.,\"inverted\":false,\"polarity\":\"bipolar\",\"slot_id\":1,\"source_index\":0,\"source_kind\":\"lfo\",\"target_index\":0,\"target_kind\":\"filter_cutoff\",\"target_param_id\":\"p\"}]}",
        "{\"schema_version\":1,\"slots\":[{\"bypassed\":false,\"curve\":\"linear\",\"depth\":1e,\"inverted\":false,\"polarity\":\"bipolar\",\"slot_id\":1,\"source_index\":0,\"source_kind\":\"lfo\",\"target_index\":0,\"target_kind\":\"filter_cutoff\",\"target_param_id\":\"p\"}]}",
        "{\"schema_version\":1,\"slots\":[{\"bypassed\":false,\"curve\":\"linear\",\"depth\":0.5,\"inverted\":false,\"polarity\":\"bipolar\",\"slot_id\":1,\"source_index\":0,\"source_kind\":\"lfo\",\"target_index\":0,\"target_kind\":\"filter_cutoff\",\"target_param_id\":\"\\u12zz\"}]}",
        "{\"schema_version\":1,\"slots\":[{\"bypassed\":false,\"curve\":\"linear\",\"depth\":0.5,\"inverted\":false,\"polarity\":\"bipolar\",\"slot_id\":1,\"source_index\":0,\"source_kind\":\"lfo\",\"target_index\":0,\"target_kind\":\"filter_cutoff\",\"target_param_id\":\"raw\nchar\"}]}",
    ];
    for payload in codec_invalid_cases {
        assert!(matches!(
            ModulationMatrixModel::from_json(payload),
            Err(ModMatrixError::CodecError(_))
        ));
    }

    assert_eq!(
        ModulationMatrixModel::from_json("{\"schema_version\":0,\"slots\":[]}"),
        Err(ModMatrixError::UnsupportedSchemaVersion {
            expected: MOD_MATRIX_SCHEMA_VERSION,
            found: 0,
        })
    );
    assert_eq!(
        ModulationMatrixModel::from_json(
            "{\"schema_version\":1,\"slots\":[{\"bypassed\":false,\"curve\":\"linear\",\"depth\":1.5,\"inverted\":false,\"polarity\":\"bipolar\",\"slot_id\":1,\"source_index\":0,\"source_kind\":\"lfo\",\"target_index\":0,\"target_kind\":\"filter_cutoff\",\"target_param_id\":\"p\"}]}"
        ),
        Err(ModMatrixError::DepthOutOfRange {
            slot_id: 1,
            depth: 1.5,
        })
    );
    assert_eq!(
        ModulationMatrixModel::from_json(
            "{\"schema_version\":1,\"slots\":[{\"bypassed\":false,\"curve\":\"linear\",\"depth\":1e40,\"inverted\":false,\"polarity\":\"bipolar\",\"slot_id\":1,\"source_index\":0,\"source_kind\":\"lfo\",\"target_index\":0,\"target_kind\":\"filter_cutoff\",\"target_param_id\":\"p\"}]}"
        ),
        Err(ModMatrixError::NonFiniteDepth)
    );
    assert_eq!(
        ModulationMatrixModel::from_json(
            "{\"schema_version\":1,\"slots\":[{\"bypassed\":false,\"curve\":\"linear\",\"depth\":0.2,\"inverted\":false,\"polarity\":\"bipolar\",\"slot_id\":9,\"source_index\":0,\"source_kind\":\"lfo\",\"target_index\":0,\"target_kind\":\"filter_cutoff\",\"target_param_id\":\"   \"}]}"
        ),
        Err(ModMatrixError::EmptyTargetParamId { slot_id: 9 })
    );
    assert_eq!(
        ModulationMatrixModel::from_json(
            "{\"schema_version\":1,\"slots\":[{\"bypassed\":false,\"curve\":\"linear\",\"depth\":0.2,\"inverted\":false,\"polarity\":\"bipolar\",\"slot_id\":7,\"source_index\":0,\"source_kind\":\"lfo\",\"target_index\":0,\"target_kind\":\"filter_cutoff\",\"target_param_id\":\"a\"},{\"bypassed\":false,\"curve\":\"linear\",\"depth\":0.3,\"inverted\":false,\"polarity\":\"bipolar\",\"slot_id\":7,\"source_index\":0,\"source_kind\":\"lfo\",\"target_index\":0,\"target_kind\":\"filter_resonance\",\"target_param_id\":\"b\"}]}"
        ),
        Err(ModMatrixError::DuplicateSlotId { slot_id: 7 })
    );
    assert!(matches!(
        ModulationMatrixModel::from_json(
            "{\"schema_version\":1,\"slots\":[{\"bypassed\":false,\"curve\":\"linear\",\"depth\":0.2,\"inverted\":false,\"polarity\":\"bipolar\",\"slot_id\":1,\"source_index\":0,\"source_kind\":\"bogus\",\"target_index\":0,\"target_kind\":\"filter_cutoff\",\"target_param_id\":\"a\"}]}"
        ),
        Err(ModMatrixError::UnknownSourceKind(_))
    ));
    assert!(matches!(
        ModulationMatrixModel::from_json(
            "{\"schema_version\":1,\"slots\":[{\"bypassed\":false,\"curve\":\"linear\",\"depth\":0.2,\"inverted\":false,\"polarity\":\"bipolar\",\"slot_id\":1,\"source_index\":0,\"source_kind\":\"lfo\",\"target_index\":0,\"target_kind\":\"bogus\",\"target_param_id\":\"a\"}]}"
        ),
        Err(ModMatrixError::UnknownTargetKind(_))
    ));
    assert!(matches!(
        ModulationMatrixModel::from_json(
            "{\"schema_version\":1,\"slots\":[{\"bypassed\":false,\"curve\":\"linear\",\"depth\":0.2,\"inverted\":false,\"polarity\":\"bogus\",\"slot_id\":1,\"source_index\":0,\"source_kind\":\"lfo\",\"target_index\":0,\"target_kind\":\"filter_cutoff\",\"target_param_id\":\"a\"}]}"
        ),
        Err(ModMatrixError::UnknownPolarity(_))
    ));
    assert!(matches!(
        ModulationMatrixModel::from_json(
            "{\"schema_version\":1,\"slots\":[{\"bypassed\":false,\"curve\":\"bogus\",\"depth\":0.2,\"inverted\":false,\"polarity\":\"bipolar\",\"slot_id\":1,\"source_index\":0,\"source_kind\":\"lfo\",\"target_index\":0,\"target_kind\":\"filter_cutoff\",\"target_param_id\":\"a\"}]}"
        ),
        Err(ModMatrixError::UnknownCurveShape(_))
    );
}

#[test]
fn undo_redo_lifecycle_atomic_rollback_and_fifo_eviction() -> Result<(), String> {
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

    let mut history = ModulationMatrixHistory::with_default_capacity(ModulationMatrixModel::new())
        .map_err(|e| e.to_string())?;
    let mut snapshots = Vec::new();
    snapshots.push(history.current().to_json().map_err(|e| e.to_string())?);

    history
        .upsert_slot(make_route(
            1,
            ModSourceKind::Lfo,
            0,
            ModTargetKind::LfoRate,
            1,
            "lfo.1.rate",
            0.5,
        ))
        .map_err(|e| e.to_string())?;
    snapshots.push(history.current().to_json().map_err(|e| e.to_string())?);

    history
        .upsert_slot_clamped(make_filter_slot(2, "filter.cutoff", -3.0))
        .map_err(|e| e.to_string())?;
    snapshots.push(history.current().to_json().map_err(|e| e.to_string())?);

    history
        .set_depth_clamped(2, 2.5)
        .map_err(|e| e.to_string())?;
    snapshots.push(history.current().to_json().map_err(|e| e.to_string())?);

    history.set_bypass(2, true).map_err(|e| e.to_string())?;
    snapshots.push(history.current().to_json().map_err(|e| e.to_string())?);

    history.remove_slot(2).map_err(|e| e.to_string())?;
    snapshots.push(history.current().to_json().map_err(|e| e.to_string())?);

    let before_failures = history.current().to_json().map_err(|e| e.to_string())?;
    assert!(matches!(
        history.upsert_slot(make_route(
            99,
            ModSourceKind::Lfo,
            1,
            ModTargetKind::LfoDepth,
            0,
            "lfo.0.depth",
            0.4,
        )),
        Err(ModMatrixError::CycleDetected { .. })
    ));
    assert_eq!(
        history.apply_atomic(|model| {
            model.schema_version = 99;
            Ok(())
        }),
        Err(ModMatrixError::UnsupportedSchemaVersion {
            expected: MOD_MATRIX_SCHEMA_VERSION,
            found: 99,
        })
    );
    assert_eq!(
        history.current().to_json().map_err(|e| e.to_string())?,
        before_failures
    );
    assert_eq!(history.undo_len(), 5);
    assert_eq!(history.redo_len(), 0);

    for step in (0..5).rev() {
        history.undo().map_err(|e| e.to_string())?;
        assert_eq!(
            history.current().to_json().map_err(|e| e.to_string())?,
            snapshots[step]
        );
    }
    assert_eq!(history.undo(), Err(ModMatrixError::UndoHistoryEmpty));

    for step in 1..=5 {
        history.redo().map_err(|e| e.to_string())?;
        assert_eq!(
            history.current().to_json().map_err(|e| e.to_string())?,
            snapshots[step]
        );
    }
    assert_eq!(history.redo(), Err(ModMatrixError::RedoHistoryEmpty));

    history.undo().map_err(|e| e.to_string())?;
    assert!(history.can_redo());
    history
        .upsert_slot(make_filter_slot(50, "amp.gain", 0.75))
        .map_err(|e| e.to_string())?;
    assert!(!history.can_redo());
    assert_eq!(history.redo_len(), 0);

    let after_branch = history.current().to_json().map_err(|e| e.to_string())?;
    history.clear_history();
    assert!(!history.can_undo());
    assert!(!history.can_redo());
    assert_eq!(
        history.current().to_json().map_err(|e| e.to_string())?,
        after_branch
    );

    let mut bounded =
        ModulationMatrixHistory::new(ModulationMatrixModel::new(), 4).map_err(|e| e.to_string())?;
    for id in 1..=7u32 {
        bounded
            .upsert_slot(make_filter_slot(id, &format!("p.{id}"), 0.2))
            .map_err(|e| e.to_string())?;
    }
    assert_eq!(bounded.undo_len(), 4);
    assert_eq!(bounded.current().active_slot_count(), 7);
    for _ in 0..4 {
        bounded.undo().map_err(|e| e.to_string())?;
    }
    assert_eq!(bounded.current().active_slot_count(), 3);
    assert_eq!(bounded.undo(), Err(ModMatrixError::UndoHistoryEmpty));
    Ok(())
}

#[test]
fn error_localization_and_enum_display_names() -> Result<(), String> {
    let errors = [
        ModMatrixError::UnsupportedSchemaVersion {
            expected: 1,
            found: 2,
        },
        ModMatrixError::SlotLimitExceeded {
            max: 64,
            actual: 65,
        },
        ModMatrixError::DuplicateSlotId { slot_id: 11 },
        ModMatrixError::SlotNotFound { slot_id: 12 },
        ModMatrixError::EmptyTargetParamId { slot_id: 13 },
        ModMatrixError::NonFiniteDepth,
        ModMatrixError::NonFiniteSourceValue,
        ModMatrixError::DepthOutOfRange {
            slot_id: 14,
            depth: 1.5,
        },
        ModMatrixError::CycleDetected {
            node: "lfo:0".to_string(),
        },
        ModMatrixError::UnknownSourceKind("src".to_string()),
        ModMatrixError::UnknownTargetKind("tgt".to_string()),
        ModMatrixError::UnknownPolarity("pol".to_string()),
        ModMatrixError::UnknownCurveShape("crv".to_string()),
        ModMatrixError::InvalidHistoryCapacity { actual: 0, max: 64 },
        ModMatrixError::UndoHistoryEmpty,
        ModMatrixError::RedoHistoryEmpty,
        ModMatrixError::CodecError("编码失败".to_string()),
    ];
    for err in &errors {
        assert_error_trait(err);
        let msg = err.to_string();
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }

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
        assert_eq!(
            ModSourceKind::from_str_key(src.as_str()).map_err(|e| e.to_string())?,
            src
        );
        assert!(
            src.display_name_zh()
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );
    }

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
        assert_eq!(
            ModTargetKind::from_str_key(tgt.as_str()).map_err(|e| e.to_string())?,
            tgt
        );
        assert!(
            tgt.display_name_zh()
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );
    }
    Ok(())
}
