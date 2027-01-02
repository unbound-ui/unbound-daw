use super::*;

#[test]
fn euler_matrix_orthogonality_and_determinant() {
    let angles = match EulerAngles::from_degrees(37.5, -24.0, 62.25) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let policy = OrthogonalityPolicy::default();
    for order in [
        RotationOrder::YawPitchRoll,
        RotationOrder::PitchYawRoll,
        RotationOrder::YawRollPitch,
        RotationOrder::RollPitchYaw,
    ] {
        let mat = match RotationMatrix3::from_euler(angles, order) {
            Ok(m) => m,
            Err(e) => return assert!(false, "{e}"),
        };
        let report = match mat.validate_proper_rotation(policy) {
            Ok(r) => r,
            Err(e) => return assert!(false, "{e}"),
        };
        assert!(report.is_orthogonal);
        assert!(report.is_proper_rotation);
        assert!(!report.is_reflection);
        assert!(report.determinant_error < 1.0e-12);
    }
}

#[test]
fn matrix_rejects_reflection_and_non_orthogonal_drift() {
    let policy = OrthogonalityPolicy::default();
    let reflection =
        match RotationMatrix3::from_rows([[-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]) {
            Ok(m) => m,
            Err(e) => return assert!(false, "{e}"),
        };
    assert!(matches!(
        reflection.validate_proper_rotation(policy),
        Err(AmbisonicsRotationError::ImproperRotation { .. })
    ));

    let drifted =
        match RotationMatrix3::from_rows([[1.0, 0.02, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]) {
            Ok(m) => m,
            Err(e) => return assert!(false, "{e}"),
        };
    assert!(matches!(
        drifted.validate_proper_rotation(policy),
        Err(AmbisonicsRotationError::NonOrthogonalMatrix { .. })
    ));

    let repaired = match drifted.reorthogonalize_gram_schmidt() {
        Ok(m) => m,
        Err(e) => return assert!(false, "{e}"),
    };
    let report = match repaired.validate_proper_rotation(policy) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(report.is_proper_rotation);
    assert!(report.max_error() < 1.0e-12);
}

#[test]
fn gimbal_lock_detection_and_avoidance_strategies() {
    let angles = match EulerAngles::from_degrees(45.0, 89.8, -15.0) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let ortho = OrthogonalityPolicy::default();

    let reject_policy = match GimbalLockPolicy::new(80.0, 88.5, 2.0, AvoidanceStrategy::Reject) {
        Ok(p) => p,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(matches!(
        resolve_rotation(angles, RotationOrder::YawPitchRoll, reject_policy, ortho),
        Err(AmbisonicsRotationError::GimbalLockRejected { .. })
    ));

    let fallback_policy =
        match GimbalLockPolicy::new(80.0, 88.5, 2.0, AvoidanceStrategy::QuaternionFallback) {
            Ok(p) => p,
            Err(e) => return assert!(false, "{e}"),
        };
    let resolved_fb =
        match resolve_rotation(angles, RotationOrder::YawPitchRoll, fallback_policy, ortho) {
            Ok(r) => r,
            Err(e) => return assert!(false, "{e}"),
        };
    assert_eq!(resolved_fb.gimbal_report.status, GimbalLockStatus::Locked);
    assert!(resolved_fb.used_quaternion_fallback);
    assert!(!resolved_fb.applied_clamping);
    assert!(resolved_fb.orthogonality_report.is_proper_rotation);

    let clamp_policy = match GimbalLockPolicy::new(80.0, 88.5, 3.0, AvoidanceStrategy::ClampPitch) {
        Ok(p) => p,
        Err(e) => return assert!(false, "{e}"),
    };
    let resolved_cl =
        match resolve_rotation(angles, RotationOrder::YawPitchRoll, clamp_policy, ortho) {
            Ok(r) => r,
            Err(e) => return assert!(false, "{e}"),
        };
    assert!(resolved_cl.applied_clamping);
    assert!((resolved_cl.effective_angles.pitch_rad().to_degrees() - 87.0).abs() < 1.0e-9);
}

#[test]
fn quaternion_euler_equivalence_and_slerp() {
    let angles = match EulerAngles::from_degrees(-120.0, 31.0, 18.0) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let m_euler = match RotationMatrix3::from_euler(angles, RotationOrder::YawPitchRoll) {
        Ok(m) => m,
        Err(e) => return assert!(false, "{e}"),
    };
    let q = match UnitQuaternion::from_euler(angles, RotationOrder::YawPitchRoll) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(q.norm_error() < 1.0e-12);
    let m_quat = q.to_matrix();
    for i in 0..3 {
        for j in 0..3 {
            assert!((m_euler.rows()[i][j] - m_quat.rows()[i][j]).abs() < 1.0e-12);
        }
    }

    let q_end = match UnitQuaternion::from_axis_angle([0.0, 0.0, 1.0], PI * 0.5) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let q_mid = match UnitQuaternion::identity().slerp(&q_end, 0.5) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(q_mid.norm_error() < 1.0e-12);
    assert!((q_mid.to_matrix().rotation_angle_rad() - PI * 0.25).abs() < 1.0e-9);
    assert!(matches!(
        q_end.slerp(&q_mid, 1.5),
        Err(AmbisonicsRotationError::InvalidInterpolation { .. })
    ));
}

#[test]
fn foa_rotation_preserves_energy_and_omni_channel() {
    let angles = match EulerAngles::from_degrees(90.0, 0.0, 0.0) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let mat = match RotationMatrix3::from_euler(angles, RotationOrder::YawPitchRoll) {
        Ok(m) => m,
        Err(e) => return assert!(false, "{e}"),
    };
    let input = [0.7071, 0.0, 0.25, 0.65];
    let output = rotate_foa_acn_sn3d(&mat, input);
    assert!((output[0] - input[0]).abs() < 1.0e-12);
    assert!(energy_conservation_error(input, output) < 1.0e-12);
    assert!((output[1] - input[3]).abs() < 1.0e-12);
    assert!((output[3] + input[1]).abs() < 1.0e-12);
}

#[test]
fn registry_locking_validation_and_deterministic_fingerprint() {
    let mut reg = AmbisonicsRotationRegistry::default();
    let mut tags = BTreeSet::new();
    tags.insert("stage-front".to_owned());
    let a = match EulerAngles::from_degrees(15.0, 5.0, 0.0) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let b = match EulerAngles::from_degrees(0.0, 89.2, 10.0) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(
        reg.register(RotationPreset {
            id: "preset-a".to_owned(),
            order: 3,
            channel_order: AmbisonicsChannelOrder::Acn,
            channel_norm: AmbisonicsChannelNorm::Sn3d,
            rotation_order: RotationOrder::YawPitchRoll,
            angles: a,
            tags: tags.clone(),
        })
        .is_ok()
    );
    assert!(
        reg.register(RotationPreset {
            id: "preset-b".to_owned(),
            order: 1,
            channel_order: AmbisonicsChannelOrder::Acn,
            channel_norm: AmbisonicsChannelNorm::N3d,
            rotation_order: RotationOrder::YawPitchRoll,
            angles: b,
            tags,
        })
        .is_ok()
    );
    assert!(reg.lock_preset("preset-a").is_ok());
    assert!(matches!(
        reg.update_angles("preset-a", b),
        Err(AmbisonicsRotationError::PresetLocked { .. })
    ));
    assert!(matches!(
        reg.remove_preset("preset-a"),
        Err(AmbisonicsRotationError::PresetLocked { .. })
    ));
    let summary = match reg.validate_all() {
        Ok(s) => s,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(summary.total_presets, 2);
    assert_eq!(summary.clear_count, 1);
    assert_eq!(summary.locked_count, 1);
    assert_eq!(summary.fallback_count, 1);
    assert!(summary.max_orthogonality_error < 1.0e-12);
    assert_eq!(summary.fingerprint, reg.snapshot_fingerprint());
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let err = AmbisonicsRotationError::InvalidAmbisonicsOrder { order: 9 };
    let msg = err.to_string();
    assert!(msg.contains("Ambisonics"));
    assert!(msg.contains("阶数"));
    assert!(validate_ambisonics_order(3).is_ok());
    assert_eq!(validate_ambisonics_order(3), Ok(16));
    assert!(validate_ambisonics_order(8).is_err());
}
