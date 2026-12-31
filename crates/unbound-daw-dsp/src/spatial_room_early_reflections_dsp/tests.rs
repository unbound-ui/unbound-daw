use super::{
    EarlyReflectionsConfig, EarlyReflectionsError, EarlyReflectionsProcessor, Point3D,
    RoomGeometry, WallAbsorption,
};

#[test]
fn validates_config_boundaries_with_zh_errors() {
    let mut cfg = EarlyReflectionsConfig::default_studio(48_000.0);
    cfg.sample_rate_hz = 1_000.0;
    let err = EarlyReflectionsProcessor::new(cfg).err();
    assert_eq!(err, Some(EarlyReflectionsError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(!e.message_zh().is_empty());
    }

    let mut cfg = EarlyReflectionsConfig::default_studio(48_000.0);
    cfg.speed_of_sound_mps = 100.0;
    assert_eq!(
        EarlyReflectionsProcessor::new(cfg).err(),
        Some(EarlyReflectionsError::InvalidSpeedOfSound)
    );

    let mut cfg = EarlyReflectionsConfig::default_studio(48_000.0);
    cfg.room = RoomGeometry {
        width_m: 0.5,
        depth_m: 6.0,
        height_m: 3.0,
    };
    assert_eq!(
        EarlyReflectionsProcessor::new(cfg).err(),
        Some(EarlyReflectionsError::InvalidRoomDimension)
    );

    let mut cfg = EarlyReflectionsConfig::default_studio(48_000.0);
    cfg.absorption = WallAbsorption::uniform(1.2);
    assert_eq!(
        EarlyReflectionsProcessor::new(cfg).err(),
        Some(EarlyReflectionsError::InvalidAbsorption)
    );

    let mut cfg = EarlyReflectionsConfig::default_studio(48_000.0);
    cfg.source = Point3D {
        x: 6.5,
        y: 2.0,
        z: 1.5,
    };
    assert_eq!(
        EarlyReflectionsProcessor::new(cfg).err(),
        Some(EarlyReflectionsError::SourceOutsideRoom)
    );

    let mut cfg = EarlyReflectionsConfig::default_studio(48_000.0);
    cfg.listener = Point3D {
        x: 2.0,
        y: 2.0,
        z: -0.2,
    };
    assert_eq!(
        EarlyReflectionsProcessor::new(cfg).err(),
        Some(EarlyReflectionsError::ListenerOutsideRoom)
    );

    let mut cfg = EarlyReflectionsConfig::default_studio(48_000.0);
    cfg.reflection_order = 0;
    assert_eq!(
        EarlyReflectionsProcessor::new(cfg).err(),
        Some(EarlyReflectionsError::InvalidReflectionOrder)
    );

    let mut cfg = EarlyReflectionsConfig::default_studio(48_000.0);
    cfg.wet_mix = f32::NAN;
    assert_eq!(
        EarlyReflectionsProcessor::new(cfg).err(),
        Some(EarlyReflectionsError::InvalidParameter)
    );
}

#[test]
fn reflection_order_produces_expected_tap_counts_and_sorted_delays() {
    let mut cfg = EarlyReflectionsConfig::default_studio(48_000.0);
    cfg.reflection_order = 1;
    let proc1 = EarlyReflectionsProcessor::new(cfg);
    assert!(proc1.is_ok());
    if let Ok(p) = proc1 {
        assert_eq!(p.active_tap_count(), 6);
        let mut prev = 0.0f32;
        for i in 0..p.active_tap_count() {
            if let Some(tap) = p.tap(i) {
                assert!(tap.delay_samples >= prev);
                assert_eq!(tap.order, 1);
                prev = tap.delay_samples;
            }
        }
    }

    cfg.reflection_order = 2;
    let proc2 = EarlyReflectionsProcessor::new(cfg);
    assert!(proc2.is_ok());
    if let Ok(p) = proc2 {
        assert_eq!(p.active_tap_count(), 18);
    }

    cfg.reflection_order = 3;
    let proc3 = EarlyReflectionsProcessor::new(cfg);
    assert!(proc3.is_ok());
    if let Ok(p) = proc3 {
        assert_eq!(p.active_tap_count(), EarlyReflectionsProcessor::max_taps());
    }
}

#[test]
fn symmetric_room_balances_left_right_reflection_energy() {
    let cfg = EarlyReflectionsConfig {
        sample_rate_hz: 48_000.0,
        speed_of_sound_mps: 343.0,
        room: RoomGeometry {
            width_m: 6.0,
            depth_m: 8.0,
            height_m: 3.0,
        },
        absorption: WallAbsorption::uniform(0.3),
        source: Point3D {
            x: 3.0,
            y: 5.5,
            z: 1.5,
        },
        listener: Point3D {
            x: 3.0,
            y: 2.5,
            z: 1.5,
        },
        head_yaw_rad: 0.0,
        air_damping: 0.1,
        dry_mix: 0.0,
        wet_mix: 1.0,
        reflection_order: 2,
    };
    let res = EarlyReflectionsProcessor::new(cfg);
    assert!(res.is_ok());
    if let Ok(mut p) = res {
        let mut energy_l = 0.0f32;
        let mut energy_r = 0.0f32;
        for n in 0..4096 {
            let x = if n == 0 { 1.0 } else { 0.0 };
            let (l, r) = p.process_sample(x);
            energy_l += l * l;
            energy_r += r * r;
        }
        assert!(energy_l > 0.01);
        assert!((energy_l - energy_r).abs() < 1.0e-3);
    }
}

#[test]
fn asymmetric_source_favors_nearer_ear() {
    let cfg = EarlyReflectionsConfig {
        sample_rate_hz: 48_000.0,
        speed_of_sound_mps: 343.0,
        room: RoomGeometry {
            width_m: 6.0,
            depth_m: 8.0,
            height_m: 3.0,
        },
        absorption: WallAbsorption::uniform(0.25),
        source: Point3D {
            x: 5.2,
            y: 4.5,
            z: 1.5,
        },
        listener: Point3D {
            x: 3.0,
            y: 2.5,
            z: 1.5,
        },
        head_yaw_rad: 0.0,
        air_damping: 0.1,
        dry_mix: 0.0,
        wet_mix: 1.0,
        reflection_order: 1,
    };
    let res = EarlyReflectionsProcessor::new(cfg);
    assert!(res.is_ok());
    if let Ok(mut p) = res {
        let mut energy_l = 0.0f32;
        let mut energy_r = 0.0f32;
        for n in 0..4096 {
            let x = if n == 0 { 1.0 } else { 0.0 };
            let (l, r) = p.process_sample(x);
            energy_l += l * l;
            energy_r += r * r;
        }
        assert!(energy_r > energy_l);
    }
}

#[test]
fn nan_inf_and_denormal_inputs_are_sanitized_cleanly() {
    let cfg = EarlyReflectionsConfig::default_studio(48_000.0);
    let res = EarlyReflectionsProcessor::new(cfg);
    assert!(res.is_ok());
    if let Ok(mut p) = res {
        let inputs = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0e-30, 0.5];
        let mut out_l = [0.0f32; 5];
        let mut out_r = [0.0f32; 5];
        let err = p.process_block(&inputs, &mut out_l, &mut out_r);
        assert!(err.is_ok());
        for i in 0..5 {
            assert!(out_l[i].is_finite());
            assert!(out_r[i].is_finite());
        }
        let snap = p.snapshot();
        assert!(snap.sanitized_count >= 3);
        assert_eq!(snap.processed_frames, 5);
    }
}

#[test]
fn block_mismatch_and_reset_work_deterministically() {
    let cfg = EarlyReflectionsConfig::default_studio(48_000.0);
    let res = EarlyReflectionsProcessor::new(cfg);
    assert!(res.is_ok());
    if let Ok(mut p) = res {
        let input = [1.0f32, 0.0, 0.0, 0.0];
        let mut out_l = [0.0f32; 3];
        let mut out_r = [0.0f32; 4];
        assert_eq!(
            p.process_block(&input, &mut out_l, &mut out_r),
            Err(EarlyReflectionsError::BufferLengthMismatch)
        );

        let mut full_l1 = [0.0f32; 64];
        let mut full_r1 = [0.0f32; 64];
        let mut pulse = [0.0f32; 64];
        pulse[0] = 1.0;
        assert!(p.process_block(&pulse, &mut full_l1, &mut full_r1).is_ok());

        p.reset();
        let mut full_l2 = [0.0f32; 64];
        let mut full_r2 = [0.0f32; 64];
        assert!(p.process_block(&pulse, &mut full_l2, &mut full_r2).is_ok());
        assert_eq!(full_l1, full_l2);
        assert_eq!(full_r1, full_r2);
    }
}

#[test]
fn higher_absorption_reduces_total_reflection_energy() {
    let mut cfg = EarlyReflectionsConfig::default_studio(48_000.0);
    cfg.absorption = WallAbsorption::uniform(0.1);
    let reflective = EarlyReflectionsProcessor::new(cfg);

    cfg.absorption = WallAbsorption::uniform(0.8);
    let damped = EarlyReflectionsProcessor::new(cfg);

    assert!(reflective.is_ok() && damped.is_ok());
    if let (Ok(r), Ok(d)) = (reflective, damped) {
        assert!(r.snapshot().total_energy_ratio > d.snapshot().total_energy_ratio);
    }
}
