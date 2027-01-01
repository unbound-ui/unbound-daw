use std::collections::BTreeMap;

use super::{
    CombineMode, MappingCurve, MatrixConfig, ModMatrixError, ModulationMatrix, ModulationRoute,
    Polarity, ViaControl, WeightNormMode,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

fn make_route(
    slot_id: u32,
    source_id: u32,
    target_id: u32,
    amount: f64,
    source_polarity: Polarity,
    target_polarity: Polarity,
) -> ModulationRoute {
    ModulationRoute {
        slot_id,
        source_id,
        source_name: format!("调制源{slot_id}"),
        target_id,
        target_name: format!("调制目标{slot_id}"),
        source_polarity,
        target_polarity,
        curve: MappingCurve::Linear,
        amount,
        inverted: false,
        enabled: true,
        via: None,
        priority: 0,
    }
}

#[test]
fn polarity_and_curve_mapping() {
    assert!(approx_eq(
        Polarity::Unipolar.map_value(0.25, false),
        0.25,
        1e-9
    ));
    assert!(approx_eq(
        Polarity::Unipolar.map_value(0.25, true),
        0.75,
        1e-9
    ));
    assert!(approx_eq(
        Polarity::Bipolar.map_value(-0.5, false),
        -0.5,
        1e-9
    ));
    assert!(approx_eq(
        Polarity::Bipolar.map_value(-0.5, true),
        0.5,
        1e-9
    ));
    assert!(approx_eq(Polarity::Unipolar.to_bipolar(0.5), 0.0, 1e-9));
    assert!(approx_eq(Polarity::Bipolar.to_unipolar(0.0), 0.5, 1e-9));
    assert!(approx_eq(
        Polarity::Unipolar.convert_to(1.0, Polarity::Bipolar),
        1.0,
        1e-9
    ));
    assert!(approx_eq(
        Polarity::Bipolar.convert_to(-1.0, Polarity::Unipolar),
        0.0,
        1e-9
    ));
    assert!(approx_eq(
        Polarity::Bipolar.convert_to(0.5, Polarity::Bipolar),
        0.5,
        1e-9
    ));
    assert!(approx_eq(
        Polarity::Unipolar.convert_to(0.3, Polarity::Unipolar),
        0.3,
        1e-9
    ));
    assert!(approx_eq(MappingCurve::Linear.apply(0.5), 0.5, 1e-9));
    assert!(approx_eq(MappingCurve::Exponential.apply(0.5), 0.25, 1e-9));
    assert!(approx_eq(MappingCurve::Logarithmic.apply(0.25), 0.5, 1e-9));
    assert!(approx_eq(MappingCurve::SCurve.apply(0.5), 0.5, 1e-9));
    assert!(approx_eq(
        MappingCurve::Exponential.apply(-0.5),
        -0.25,
        1e-9
    ));
}

#[test]
fn route_crud_and_validation_errors_zh() -> Result<(), ModMatrixError> {
    let bad_cfg = MatrixConfig {
        max_slots: 0,
        ..MatrixConfig::default()
    };
    let err_cap = ModulationMatrix::new(bad_cfg);
    assert!(matches!(err_cap, Err(ModMatrixError::InvalidCapacity(0))));

    let bad_depth = MatrixConfig {
        max_chain_depth: 0,
        ..MatrixConfig::default()
    };
    assert!(matches!(
        ModulationMatrix::new(bad_depth),
        Err(ModMatrixError::InvalidDepthLimit(0))
    ));

    let bad_tol = MatrixConfig {
        zero_tolerance: -1.0,
        ..MatrixConfig::default()
    };
    assert!(matches!(
        ModulationMatrix::new(bad_tol),
        Err(ModMatrixError::InvalidTolerance(_))
    ));

    let cfg = MatrixConfig {
        max_slots: 2,
        ..MatrixConfig::default()
    };
    let mut matrix = ModulationMatrix::new(cfg)?;
    assert_eq!(matrix.config().max_slots, 2);

    let r1 = make_route(1, 10, 20, 0.5, Polarity::Unipolar, Polarity::Unipolar);
    matrix.add_route(r1.clone())?;
    assert_eq!(matrix.route_count(), 1);
    assert_eq!(matrix.routes().len(), 1);

    let dup_err = matrix.add_route(r1);
    assert!(matches!(dup_err, Err(ModMatrixError::DuplicateSlotId(1))));

    let mut self_loop = make_route(2, 10, 10, 0.5, Polarity::Unipolar, Polarity::Unipolar);
    assert!(matches!(
        matrix.add_route(self_loop.clone()),
        Err(ModMatrixError::SelfLoopDetected { node_id: 10 })
    ));

    self_loop.target_id = 30;
    self_loop.source_name = String::from("   ");
    assert!(matches!(
        matrix.add_route(self_loop.clone()),
        Err(ModMatrixError::EmptySourceName(2))
    ));

    self_loop.source_name = String::from("低频振荡器");
    self_loop.target_name = String::new();
    assert!(matches!(
        matrix.add_route(self_loop.clone()),
        Err(ModMatrixError::EmptyTargetName(2))
    ));

    self_loop.target_name = String::from("滤波器截止频率");
    self_loop.amount = 1.5;
    assert!(matches!(
        matrix.add_route(self_loop.clone()),
        Err(ModMatrixError::InvalidAmount { slot_id: 2, .. })
    ));

    self_loop.amount = 0.5;
    self_loop.via = Some(ViaControl {
        source_id: 30,
        polarity: Polarity::Unipolar,
        depth: 0.5,
        inverted: false,
    });
    assert!(matches!(
        matrix.add_route(self_loop.clone()),
        Err(ModMatrixError::ViaCycleDetected {
            slot_id: 2,
            via_node: 30
        })
    ));

    self_loop.via = Some(ViaControl {
        source_id: 40,
        polarity: Polarity::Unipolar,
        depth: 1.2,
        inverted: false,
    });
    assert!(matches!(
        matrix.add_route(self_loop.clone()),
        Err(ModMatrixError::InvalidViaDepth { slot_id: 2, .. })
    ));

    self_loop.via = None;
    matrix.add_route(self_loop)?;
    let r3 = make_route(3, 11, 21, 0.2, Polarity::Unipolar, Polarity::Unipolar);
    assert!(matches!(
        matrix.add_route(r3),
        Err(ModMatrixError::CapacityExceeded { max_slots: 2 })
    ));

    matrix.set_enabled(1, false)?;
    assert!(matches!(
        matrix.set_enabled(99, true),
        Err(ModMatrixError::SlotNotFound(99))
    ));
    let removed = matrix.remove_route(1)?;
    assert_eq!(removed.slot_id, 1);
    assert!(matches!(
        matrix.remove_route(1),
        Err(ModMatrixError::SlotNotFound(1))
    ));

    let sample_errors = [
        ModMatrixError::InvalidCapacity(0),
        ModMatrixError::InvalidDepthLimit(0),
        ModMatrixError::InvalidTolerance(f64::NAN),
        ModMatrixError::InvalidAmount {
            slot_id: 1,
            value: 2.0,
        },
        ModMatrixError::InvalidViaDepth {
            slot_id: 1,
            value: -0.1,
        },
        ModMatrixError::InvalidNodeValue {
            node_id: 1,
            value: f64::INFINITY,
        },
        ModMatrixError::InvalidBaseValue {
            node_id: 2,
            value: f64::NEG_INFINITY,
        },
        ModMatrixError::DuplicateSlotId(1),
        ModMatrixError::SlotNotFound(1),
        ModMatrixError::CapacityExceeded { max_slots: 4 },
        ModMatrixError::SelfLoopDetected { node_id: 1 },
        ModMatrixError::ViaCycleDetected {
            slot_id: 1,
            via_node: 2,
        },
        ModMatrixError::CycleDetected {
            cycle_nodes: vec![1, 2, 1],
        },
        ModMatrixError::ChainDepthExceeded {
            max_depth: 2,
            actual: 3,
        },
        ModMatrixError::EmptySourceName(1),
        ModMatrixError::EmptyTargetName(1),
    ];
    for err in sample_errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert_eq!(text, err.message_zh());
        assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
    Ok(())
}

#[test]
fn cycle_detection_and_chain_depth() -> Result<(), ModMatrixError> {
    let mut matrix = ModulationMatrix::new(MatrixConfig::default())?;
    matrix.add_route(make_route(
        1,
        1,
        2,
        0.5,
        Polarity::Unipolar,
        Polarity::Unipolar,
    ))?;
    matrix.add_route(make_route(
        2,
        2,
        3,
        0.5,
        Polarity::Unipolar,
        Polarity::Unipolar,
    ))?;
    matrix.add_route(make_route(
        3,
        3,
        1,
        0.5,
        Polarity::Unipolar,
        Polarity::Unipolar,
    ))?;

    let err = matrix.detect_cycle_and_sort();
    assert!(matches!(err, Err(ModMatrixError::CycleDetected { .. })));

    matrix.set_enabled(3, false)?;
    let order = matrix.detect_cycle_and_sort()?;
    assert_eq!(order, vec![1, 2, 3]);

    let shallow_cfg = MatrixConfig {
        max_chain_depth: 1,
        ..MatrixConfig::default()
    };
    let mut shallow = ModulationMatrix::new(shallow_cfg)?;
    shallow.add_route(make_route(
        1,
        1,
        2,
        0.5,
        Polarity::Unipolar,
        Polarity::Unipolar,
    ))?;
    shallow.add_route(make_route(
        2,
        2,
        3,
        0.5,
        Polarity::Unipolar,
        Polarity::Unipolar,
    ))?;
    assert!(matches!(
        shallow.detect_cycle_and_sort(),
        Err(ModMatrixError::ChainDepthExceeded {
            max_depth: 1,
            actual: 2
        })
    ));
    Ok(())
}

#[test]
fn via_attenuation_and_deterministic_evaluation() -> Result<(), ModMatrixError> {
    let mut matrix = ModulationMatrix::new(MatrixConfig::default())?;
    let mut r1 = make_route(1, 10, 20, 0.8, Polarity::Unipolar, Polarity::Unipolar);
    r1.via = Some(ViaControl {
        source_id: 99,
        polarity: Polarity::Unipolar,
        depth: 0.75,
        inverted: false,
    });
    r1.priority = 10;

    let mut r2 = make_route(2, 20, 30, 0.5, Polarity::Unipolar, Polarity::Bipolar);
    r2.curve = MappingCurve::Linear;
    matrix.add_route(r1)?;
    matrix.add_route(r2)?;

    let mut initial = BTreeMap::new();
    initial.insert(10, 1.0);
    initial.insert(99, 0.0);

    let mut base_targets = BTreeMap::new();
    base_targets.insert(20, 0.1);
    base_targets.insert(30, 0.0);

    let report_closed = matrix.evaluate(&initial, &base_targets)?;
    let t20_closed = report_closed.targets.get(&20);
    assert!(matches!(t20_closed, Some(t) if approx_eq(t.final_value, 0.3, 1e-9)));

    initial.insert(99, 1.0);
    let report_open = matrix.evaluate(&initial, &base_targets)?;
    let t20_open = report_open.targets.get(&20);
    assert!(matches!(t20_open, Some(t) if approx_eq(t.final_value, 0.9, 1e-9)));

    let report_repeat = matrix.evaluate(&initial, &base_targets)?;
    assert_eq!(report_open.digest_fnv1a64, report_repeat.digest_fnv1a64);
    assert_eq!(report_open.topo_order, report_repeat.topo_order);
    assert_ne!(report_closed.digest_fnv1a64, report_open.digest_fnv1a64);

    let mut bad_init = BTreeMap::new();
    bad_init.insert(10, f64::NAN);
    assert!(matches!(
        matrix.evaluate(&bad_init, &base_targets),
        Err(ModMatrixError::InvalidNodeValue { node_id: 10, .. })
    ));

    let mut bad_base = BTreeMap::new();
    bad_base.insert(20, f64::INFINITY);
    assert!(matches!(
        matrix.evaluate(&initial, &bad_base),
        Err(ModMatrixError::InvalidBaseValue { node_id: 20, .. })
    ));
    Ok(())
}

#[test]
fn weight_normalization_and_combine_modes() -> Result<(), ModMatrixError> {
    let modes = [
        WeightNormMode::None,
        WeightNormMode::SumAbsoluteClamp,
        WeightNormMode::SumAbsoluteUnit,
        WeightNormMode::MaxAbsoluteClamp,
        WeightNormMode::EqualSplit,
    ];
    let expected_scales = [1.0, 0.625, 0.625, 1.0, 0.5];

    for (mode, expected) in modes.into_iter().zip(expected_scales) {
        let cfg = MatrixConfig {
            norm_mode: mode,
            combine_mode: CombineMode::Additive,
            ..MatrixConfig::default()
        };
        let mut matrix = ModulationMatrix::new(cfg)?;
        matrix.add_route(make_route(
            1,
            1,
            10,
            0.8,
            Polarity::Unipolar,
            Polarity::Unipolar,
        ))?;
        matrix.add_route(make_route(
            2,
            2,
            10,
            0.8,
            Polarity::Unipolar,
            Polarity::Unipolar,
        ))?;
        let scales = matrix.compute_weight_scales();
        let actual = scales.get(&10).copied().unwrap_or(-1.0);
        assert!(approx_eq(actual, expected, 1e-9));
    }

    for combine in [
        CombineMode::Additive,
        CombineMode::Multiplicative,
        CombineMode::MinValue,
        CombineMode::MaxValue,
    ] {
        let cfg = MatrixConfig {
            norm_mode: WeightNormMode::None,
            combine_mode: combine,
            clamp_output: false,
            ..MatrixConfig::default()
        };
        let mut matrix = ModulationMatrix::new(cfg)?;
        matrix.add_route(make_route(
            1,
            1,
            10,
            0.5,
            Polarity::Unipolar,
            Polarity::Unipolar,
        ))?;
        matrix.add_route(make_route(
            2,
            2,
            10,
            0.8,
            Polarity::Unipolar,
            Polarity::Unipolar,
        ))?;
        let mut initial = BTreeMap::new();
        initial.insert(1, 1.0);
        initial.insert(2, 1.0);
        let mut base = BTreeMap::new();
        base.insert(10, 1.0);
        let report = matrix.evaluate(&initial, &base)?;
        let out = report
            .targets
            .get(&10)
            .map(|t| t.final_value)
            .unwrap_or(-1.0);
        let expected = match combine {
            CombineMode::Additive => 2.3,
            CombineMode::Multiplicative => 0.4,
            CombineMode::MinValue => 0.5,
            CombineMode::MaxValue => 1.0,
        };
        assert!(approx_eq(out, expected, 1e-9));
    }
    Ok(())
}
