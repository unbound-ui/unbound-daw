use super::{
    CoordinateSystem, InterpolationMode, ObjectTrajectory, TrajectoryError, TrajectoryKeyframe,
    Vec3,
};

fn build_linear_pair() -> Result<ObjectTrajectory, TrajectoryError> {
    let mut trajectory =
        ObjectTrajectory::new("obj-lead".to_string(), CoordinateSystem::Cartesian, 1000)?;
    trajectory.add_keyframe(TrajectoryKeyframe::new(
        0,
        Vec3::new(-1.0, 0.0, 0.0)?,
        0.2,
        InterpolationMode::Linear,
    )?)?;
    trajectory.add_keyframe(TrajectoryKeyframe::new(
        1000,
        Vec3::new(1.0, 0.5, -0.5)?,
        0.8,
        InterpolationMode::Linear,
    )?)?;
    Ok(trajectory)
}

#[test]
fn vec3_validation_and_spherical_conversion() -> Result<(), TrajectoryError> {
    assert_eq!(
        Vec3::new(f64::NAN, 0.0, 0.0),
        Err(TrajectoryError::NonFiniteValue { field: "x" })
    );
    assert_eq!(
        Vec3::new(0.0, 1.5, 0.0),
        Err(TrajectoryError::CoordinateOutOfRange {
            field: "y",
            value: 1.5
        })
    );
    let front = Vec3::new(0.0, 1.0, 0.0)?;
    let (az, el, radius) = front.to_spherical_degrees();
    assert!((az - 0.0).abs() < 1e-9);
    assert!((el - 0.0).abs() < 1e-9);
    assert!((radius - 1.0).abs() < 1e-9);
    let origin = Vec3::new(0.0, 0.0, 0.0)?;
    assert_eq!(origin.to_spherical_degrees(), (0.0, 0.0, 0.0));
    Ok(())
}

#[test]
fn keyframe_ordering_duplicate_and_removal() -> Result<(), TrajectoryError> {
    let mut trajectory =
        ObjectTrajectory::new("obj-pad".to_string(), CoordinateSystem::Spherical, 2000)?;
    trajectory.add_keyframe(TrajectoryKeyframe::new(
        1000,
        Vec3::new(0.2, 0.2, 0.2)?,
        0.5,
        InterpolationMode::Linear,
    )?)?;
    trajectory.add_keyframe(TrajectoryKeyframe::new(
        200,
        Vec3::new(0.0, 0.0, 0.0)?,
        0.1,
        InterpolationMode::Hold,
    )?)?;
    assert_eq!(trajectory.keyframes()[0].time_ms, 200);
    assert_eq!(trajectory.keyframes()[1].time_ms, 1000);
    assert_eq!(
        trajectory.add_keyframe(TrajectoryKeyframe::new(
            200,
            Vec3::new(0.1, 0.1, 0.1)?,
            0.2,
            InterpolationMode::Linear,
        )?),
        Err(TrajectoryError::DuplicateTimestamp { time_ms: 200 })
    );
    let removed = trajectory.remove_keyframe_at(200)?;
    assert_eq!(removed.time_ms, 200);
    assert_eq!(
        trajectory.remove_keyframe_at(200),
        Err(TrajectoryError::KeyframeNotFound { time_ms: 200 })
    );
    Ok(())
}

#[test]
fn linear_hold_and_easing_sampling() -> Result<(), TrajectoryError> {
    let linear = build_linear_pair()?;
    let mid = linear.sample_at(500)?;
    assert!((mid.position.x - 0.0).abs() < 1e-9);
    assert!((mid.position.y - 0.25).abs() < 1e-9);
    assert!((mid.position.z - (-0.25)).abs() < 1e-9);
    assert!((mid.size - 0.5).abs() < 1e-9);

    let mut hold =
        ObjectTrajectory::new("obj-hold".to_string(), CoordinateSystem::Cartesian, 1000)?;
    hold.add_keyframe(TrajectoryKeyframe::new(
        100,
        Vec3::new(-0.5, 0.0, 0.0)?,
        0.2,
        InterpolationMode::Hold,
    )?)?;
    hold.add_keyframe(TrajectoryKeyframe::new(
        900,
        Vec3::new(0.5, 0.0, 0.0)?,
        0.9,
        InterpolationMode::Linear,
    )?)?;
    assert_eq!(hold.sample_at(0)?.position.x, -0.5);
    assert_eq!(hold.sample_at(899)?.position.x, -0.5);
    assert_eq!(hold.sample_at(1000)?.position.x, 0.5);

    let mut eased =
        ObjectTrajectory::new("obj-ease".to_string(), CoordinateSystem::Cartesian, 1000)?;
    eased.add_keyframe(TrajectoryKeyframe::new(
        0,
        Vec3::new(0.0, 0.0, 0.0)?,
        0.0,
        InterpolationMode::EaseIn,
    )?)?;
    eased.add_keyframe(TrajectoryKeyframe::new(
        1000,
        Vec3::new(1.0, 0.0, 0.0)?,
        1.0,
        InterpolationMode::EaseOut,
    )?)?;
    assert!((eased.sample_at(500)?.position.x - 0.25).abs() < 1e-9);
    Ok(())
}

#[test]
fn ease_in_out_and_catmull_rom_sampling() -> Result<(), TrajectoryError> {
    let mut trajectory =
        ObjectTrajectory::new("obj-spline".to_string(), CoordinateSystem::Cartesian, 3000)?;
    trajectory.add_keyframe(TrajectoryKeyframe::new(
        0,
        Vec3::new(-1.0, 0.0, 0.0)?,
        0.0,
        InterpolationMode::CatmullRom,
    )?)?;
    trajectory.add_keyframe(TrajectoryKeyframe::new(
        1000,
        Vec3::new(-0.2, 0.5, 0.0)?,
        0.5,
        InterpolationMode::CatmullRom,
    )?)?;
    trajectory.add_keyframe(TrajectoryKeyframe::new(
        2000,
        Vec3::new(0.4, -0.5, 0.2)?,
        0.7,
        InterpolationMode::EaseInOut,
    )?)?;
    trajectory.add_keyframe(TrajectoryKeyframe::new(
        3000,
        Vec3::new(1.0, 0.0, 0.0)?,
        1.0,
        InterpolationMode::Linear,
    )?)?;
    let spline_mid = trajectory.sample_at(1500)?;
    spline_mid.position.validate()?;
    let ease_mid = trajectory.sample_at(2500)?;
    assert!((ease_mid.position.x - 0.7).abs() < 1e-9);
    assert!((ease_mid.size - 0.85).abs() < 1e-9);
    Ok(())
}

#[test]
fn path_length_and_segment_speed() -> Result<(), TrajectoryError> {
    let mut trajectory =
        ObjectTrajectory::new("obj-speed".to_string(), CoordinateSystem::Cartesian, 2000)?;
    trajectory.add_keyframe(TrajectoryKeyframe::new(
        0,
        Vec3::new(0.0, 0.0, 0.0)?,
        0.1,
        InterpolationMode::Linear,
    )?)?;
    trajectory.add_keyframe(TrajectoryKeyframe::new(
        1000,
        Vec3::new(1.0, 0.0, 0.0)?,
        0.1,
        InterpolationMode::Linear,
    )?)?;
    trajectory.add_keyframe(TrajectoryKeyframe::new(
        2000,
        Vec3::new(1.0, 0.5, 0.0)?,
        0.1,
        InterpolationMode::Linear,
    )?)?;
    let length = trajectory.total_path_length(100)?;
    assert!((length - 1.5).abs() < 1e-9);
    let speed = trajectory.max_segment_speed()?;
    assert!((speed - 1.0).abs() < 1e-9);
    assert_eq!(
        trajectory.total_path_length(0),
        Err(TrajectoryError::InvalidStep { step_ms: 0 })
    );
    Ok(())
}

#[test]
fn encode_decode_roundtrip_and_errors() -> Result<(), TrajectoryError> {
    let original = build_linear_pair()?;
    let encoded = original.encode_text()?;
    let decoded = ObjectTrajectory::decode_text(&encoded)?;
    assert_eq!(decoded.object_id(), original.object_id());
    assert_eq!(decoded.coordinate_system(), original.coordinate_system());
    assert_eq!(decoded.duration_ms(), original.duration_ms());
    assert_eq!(decoded.keyframes().len(), original.keyframes().len());
    assert_eq!(decoded.keyframes()[1].time_ms, 1000);

    let err = ObjectTrajectory::decode_text("BAD_HEADER\n");
    assert_eq!(
        err,
        Err(TrajectoryError::InvalidFormat {
            line: 1,
            detail: "轨迹头格式无效"
        })
    );
    let display = TrajectoryError::EmptyObjectId.to_string();
    assert!(display.contains("对象标识"));
    Ok(())
}

#[test]
fn validation_rejects_invalid_inputs() -> Result<(), TrajectoryError> {
    assert_eq!(
        ObjectTrajectory::new(String::new(), CoordinateSystem::Cartesian, 1000),
        Err(TrajectoryError::EmptyObjectId)
    );
    assert_eq!(
        ObjectTrajectory::new("a|b".to_string(), CoordinateSystem::Cartesian, 1000),
        Err(TrajectoryError::InvalidObjectIdChar)
    );
    assert_eq!(
        ObjectTrajectory::new("obj".to_string(), CoordinateSystem::Cartesian, 0),
        Err(TrajectoryError::InvalidDuration)
    );
    let empty = ObjectTrajectory::new("obj".to_string(), CoordinateSystem::Cartesian, 1000)?;
    assert_eq!(empty.validate(), Err(TrajectoryError::EmptyKeyframes));
    assert_eq!(empty.sample_at(0), Err(TrajectoryError::EmptyKeyframes));
    assert_eq!(
        TrajectoryKeyframe::new(0, Vec3::new(0.0, 0.0, 0.0)?, 1.2, InterpolationMode::Linear,),
        Err(TrajectoryError::SizeOutOfRange { value: 1.2 })
    );
    Ok(())
}
