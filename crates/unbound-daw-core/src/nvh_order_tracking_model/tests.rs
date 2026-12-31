use super::{
    DriveSweepMode, MAX_RESONANCE_MODES, MAX_RPM_SAMPLES, MAX_TRACKED_ORDERS,
    NVH_ORDER_MODEL_EXTRA_KEY, NVH_ORDER_SCHEMA_VERSION, NvhOrderModelError, NvhOrderTrackingModel,
    OrderExcitationKind, StructuralResonanceMode, TrackedOrderSpec, find_order_resonance_crossings,
    fnv1a_64, is_within_resonance_band, order_freq_hz,
};
use std::fs;
use std::path::Path;

fn contains_identifier_token(source: &str, keyword: &str) -> bool {
    let mut start = 0;
    while let Some(pos) = source[start..].find(keyword) {
        let abs_start = start + pos;
        let abs_end = abs_start + keyword.len();
        let prev_is_ident = source[..abs_start]
            .chars()
            .next_back()
            .is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_');
        let next_is_ident = source[abs_end..]
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_');
        if !prev_is_ident && !next_is_ident {
            return true;
        }
        start = abs_end;
    }
    false
}

#[test]
fn order_frequency_exactness() -> Result<(), NvhOrderModelError> {
    let freq_24x = order_freq_hz(6_000.0, 24.0)?;
    assert!((freq_24x - 2_400.0).abs() <= 1.0e-9);

    let freq_48x = order_freq_hz(12_000.0, 48.0)?;
    assert!((freq_48x - 9_600.0).abs() <= 1.0e-9);

    let freq_zero_rpm = order_freq_hz(0.0, 24.0)?;
    assert!((freq_zero_rpm - 0.0).abs() <= 1.0e-12);

    assert_eq!(
        order_freq_hz(-100.0, 24.0),
        Err(NvhOrderModelError::InvalidRpmRange)
    );
    assert_eq!(
        order_freq_hz(f64::NAN, 24.0),
        Err(NvhOrderModelError::InvalidRpmRange)
    );
    assert_eq!(
        order_freq_hz(f64::INFINITY, 24.0),
        Err(NvhOrderModelError::InvalidRpmRange)
    );
    assert_eq!(
        order_freq_hz(3_000.0, 0.0),
        Err(NvhOrderModelError::InvalidOrderRatio)
    );
    assert_eq!(
        order_freq_hz(3_000.0, -8.0),
        Err(NvhOrderModelError::InvalidOrderRatio)
    );
    assert_eq!(
        order_freq_hz(3_000.0, f64::NAN),
        Err(NvhOrderModelError::InvalidOrderRatio)
    );
    Ok(())
}

#[test]
fn resonance_crossing_detection() -> Result<(), NvhOrderModelError> {
    let mut model = NvhOrderTrackingModel::default_edrive_bench();
    model.resonances.insert(
        10,
        StructuralResonanceMode {
            mode_id: 10,
            natural_freq_hz: 2_400.0,
            bandwidth_hz: 120.0,
            component_zh: String::from("电机定子壳体二阶椭圆模态"),
        },
    );
    model.resonances.insert(
        11,
        StructuralResonanceMode {
            mode_id: 11,
            natural_freq_hz: 9_600.0,
            bandwidth_hz: 200.0,
            component_zh: String::from("减速器端盖高频局部模态"),
        },
    );
    model.orders.insert(
        3,
        TrackedOrderSpec {
            order_id: 3,
            order_ratio: 21.0,
            label_zh: String::from("主动齿轮二十一阶啮合"),
            kind: OrderExcitationKind::GearMeshFundamental,
            whine_limit_db: 55.0,
        },
    );

    let crossings = find_order_resonance_crossings(&model)?;
    assert_eq!(crossings.len(), 3);

    assert_eq!(crossings[0].order_id, 1);
    assert_eq!(crossings[0].mode_id, 10);
    assert!((crossings[0].crossing_rpm - 6_000.0).abs() <= 1.0e-6);
    assert!((crossings[0].target_freq_hz - 2_400.0).abs() <= 1.0e-9);

    assert_eq!(crossings[1].order_id, 2);
    assert_eq!(crossings[1].mode_id, 10);
    assert!((crossings[1].crossing_rpm - 3_000.0).abs() <= 1.0e-6);

    assert_eq!(crossings[2].order_id, 2);
    assert_eq!(crossings[2].mode_id, 11);
    assert!((crossings[2].crossing_rpm - 12_000.0).abs() <= 1.0e-6);

    if let Some(mode) = model.resonances.get(&10) {
        assert!(is_within_resonance_band(2_450.0, mode));
        assert!(!is_within_resonance_band(2_500.0, mode));
    }
    Ok(())
}

#[test]
fn invalid_rpm_and_drivetrain_errors() {
    let base = NvhOrderTrackingModel::default_edrive_bench();
    assert!(base.validate().is_ok());
    assert_eq!(NVH_ORDER_MODEL_EXTRA_KEY, "nvh_order_tracking_model_v1");
    assert_eq!(NVH_ORDER_SCHEMA_VERSION, 1);
    assert_eq!(MAX_RPM_SAMPLES, 512);

    let mut empty_program = base.clone();
    empty_program.vehicle_program = String::from("   ");
    assert_eq!(
        empty_program.validate(),
        Err(NvhOrderModelError::EmptyVehicleProgram)
    );

    let mut zero_poles = base.clone();
    zero_poles.pole_pair_count = 0;
    assert_eq!(
        zero_poles.validate(),
        Err(NvhOrderModelError::InvalidDrivetrainGeometry)
    );

    let mut zero_pinion = base.clone();
    zero_pinion.gear_pinion_teeth = 0;
    assert_eq!(
        zero_pinion.validate(),
        Err(NvhOrderModelError::InvalidDrivetrainGeometry)
    );

    let mut zero_wheel = base.clone();
    zero_wheel.gear_wheel_teeth = 0;
    assert_eq!(
        zero_wheel.validate(),
        Err(NvhOrderModelError::InvalidDrivetrainGeometry)
    );

    let mut inverted_rpm = base.clone();
    inverted_rpm.min_rpm = 8_000.0;
    inverted_rpm.max_rpm = 8_000.0;
    assert_eq!(
        inverted_rpm.validate(),
        Err(NvhOrderModelError::InvalidRpmRange)
    );

    let mut negative_rpm = base.clone();
    negative_rpm.min_rpm = -10.0;
    assert_eq!(
        negative_rpm.validate(),
        Err(NvhOrderModelError::InvalidRpmRange)
    );

    let mut nan_rpm = base.clone();
    nan_rpm.max_rpm = f64::NAN;
    assert_eq!(nan_rpm.validate(), Err(NvhOrderModelError::InvalidRpmRange));

    let mut bad_order = base.clone();
    if let Some(order) = bad_order.orders.get_mut(&1) {
        order.order_ratio = 0.0;
    }
    assert_eq!(
        bad_order.validate(),
        Err(NvhOrderModelError::InvalidOrderRatio)
    );

    let mut too_many_orders = base.clone();
    for idx in 1..=(MAX_TRACKED_ORDERS as u16 + 1) {
        too_many_orders.orders.insert(
            idx,
            TrackedOrderSpec {
                order_id: idx,
                order_ratio: f64::from(idx),
                label_zh: String::from("测试阶次"),
                kind: OrderExcitationKind::RotorUnbalance,
                whine_limit_db: 60.0,
            },
        );
    }
    assert_eq!(
        too_many_orders.validate(),
        Err(NvhOrderModelError::OrderCapacityExceeded)
    );

    let mut too_many_modes = base.clone();
    for idx in 1..=(MAX_RESONANCE_MODES as u16 + 1) {
        too_many_modes.resonances.insert(
            idx,
            StructuralResonanceMode {
                mode_id: idx,
                natural_freq_hz: 500.0 + f64::from(idx) * 10.0,
                bandwidth_hz: 30.0,
                component_zh: String::from("副车架模态"),
            },
        );
    }
    assert_eq!(
        too_many_modes.validate(),
        Err(NvhOrderModelError::ResonanceCapacityExceeded)
    );

    let all_errors = [
        NvhOrderModelError::EmptyVehicleProgram,
        NvhOrderModelError::InvalidRpmRange,
        NvhOrderModelError::InvalidOrderRatio,
        NvhOrderModelError::OrderCapacityExceeded,
        NvhOrderModelError::ResonanceCapacityExceeded,
        NvhOrderModelError::InvalidDrivetrainGeometry,
        NvhOrderModelError::ChecksumMismatch {
            expected: 1,
            actual: 2,
        },
        NvhOrderModelError::CodecFailed(String::from("格式错误")),
    ];
    for err in all_errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(!text.is_ascii());
    }
}

#[test]
fn fnv1a_64_extra_fields_roundtrip_and_tamper() -> Result<(), NvhOrderModelError> {
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(
        fnv1a_64(b"nvh_order_tracking_model_v1"),
        fnv1a_64(b"nvh_order_tracking_model_v1")
    );

    let mut model = NvhOrderTrackingModel::default_edrive_bench();
    model.sweep_mode = DriveSweepMode::RegenCoastDown;
    model.resonances.insert(
        1,
        StructuralResonanceMode {
            mode_id: 1,
            natural_freq_hz: 3_600.0,
            bandwidth_hz: 80.0,
            component_zh: String::from("逆变器壳体共振"),
        },
    );

    let digest = model.recompute_checksum()?;
    assert_ne!(digest, 0);
    assert_eq!(model.checksum_fnv1a_64, digest);
    model.verify_checksum()?;

    let payload = model.to_extra_field_json()?;
    let restored = NvhOrderTrackingModel::from_extra_field_json(&payload)?;
    assert_eq!(restored, model);

    let tampered = payload.replacen("16000.0", "16001.0", 1);
    assert_ne!(tampered, payload);
    let err = NvhOrderTrackingModel::from_extra_field_json(&tampered);
    assert!(matches!(
        err,
        Err(NvhOrderModelError::ChecksumMismatch { .. })
    ));

    let invalid_json = NvhOrderTrackingModel::from_extra_field_json("{invalid");
    assert!(matches!(
        invalid_json,
        Err(NvhOrderModelError::CodecFailed(_))
    ));
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("nvh_order_tracking_model");
    let forbidden_tokens = [
        concat!("/", "/"),
        concat!("/", "/", "/"),
        concat!("/", "/", "!"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ext", "ern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("exp", "ect("),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimp", "lemented!"),
        concat!("Draw2dColor::", "Rgba"),
    ];
    let reserved_kw = concat!("g", "en");

    let mut checked_files = 0usize;
    for entry in fs::read_dir(&dir)? {
        let path = entry?.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let content = fs::read_to_string(&path)?;
        for token in forbidden_tokens {
            assert!(
                !content.contains(token),
                "发现禁用片段 {token} 于文件 {}",
                path.display()
            );
        }
        assert!(
            !contains_identifier_token(&content, reserved_kw),
            "发现保留关键字标识符 {reserved_kw} 于文件 {}",
            path.display()
        );
    }
    assert_eq!(checked_files, 5);
    Ok(())
}
