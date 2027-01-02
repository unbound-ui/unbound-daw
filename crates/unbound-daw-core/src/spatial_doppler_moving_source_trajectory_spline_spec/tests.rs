use super::{
    Aabb3, AtmosphereConfig, AtmospherePreset, DelayInterpolationMode, DistanceAttenuationCurve,
    DopplerConfig, DopplerState, FractionalDelayLine, ListenerBasis, LoopMode, SplineKind,
    TrajectoryKeyframe, TrajectorySpline, TrajectorySplineError, Vec3,
    create_circular_orbit_spline, create_figure_eight_spline, create_orbit_demo_scene,
    create_passby_scene, create_passby_spline, create_vertical_dive_spline,
};

fn make_four_point_kfs() -> Vec<TrajectoryKeyframe> {
    vec![
        TrajectoryKeyframe::simple(0.0, Vec3::new(0.0, 0.0, 0.0)),
        TrajectoryKeyframe::simple(1.0, Vec3::new(10.0, 4.0, -5.0)),
        TrajectoryKeyframe::simple(2.0, Vec3::new(20.0, 0.0, -10.0)),
        TrajectoryKeyframe::simple(3.0, Vec3::new(30.0, -4.0, -5.0)),
    ]
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

#[test]
fn vec3_basic_operations_and_validation() {
    let a = Vec3::new(3.0, 4.0, 0.0);
    let b = Vec3::new(0.0, 0.0, 5.0);
    assert!((a.norm() - 5.0).abs() < 1.0e-9);
    assert!((a.dot(b)).abs() < 1.0e-9);
    assert!(a.cross(b).approx_eq(Vec3::new(20.0, -15.0, 0.0), 1.0e-9));
    assert!((a.distance_to(Vec3::zero()) - 5.0).abs() < 1.0e-9);

    let angle = a.angle_between(b);
    assert!(angle.is_ok());
    if let Ok(rad) = angle {
        assert!((rad - std::f64::consts::FRAC_PI_2).abs() < 1.0e-9);
    }

    let proj = Vec3::new(3.0, 4.0, 0.0).project_onto(Vec3::new(1.0, 0.0, 0.0));
    assert!(proj.approx_eq(Vec3::new(3.0, 0.0, 0.0), 1.0e-9));

    let clamped = Vec3::new(10.0, 0.0, 0.0).clamp_magnitude(4.0);
    assert!((clamped.norm() - 4.0).abs() < 1.0e-9);

    let mid = Vec3::zero().lerp(Vec3::new(10.0, -2.0, 6.0), 0.5);
    assert!(mid.approx_eq(Vec3::new(5.0, -1.0, 3.0), 1.0e-9));

    assert!(Vec3::zero().normalize("zero_vec").is_err());
    assert!(Vec3::new(f64::NAN, 0.0, 0.0).validate("nan_vec").is_err());
    assert!(
        Vec3::zero()
            .normalize_or_zero()
            .approx_eq(Vec3::zero(), 1.0e-12)
    );
}

#[test]
fn aabb3_bounds_and_containment() {
    let mut box3 = Aabb3::from_point(Vec3::new(-1.0, 2.0, -3.0));
    box3.expand_point(Vec3::new(5.0, -4.0, 7.0));
    assert!(box3.size().approx_eq(Vec3::new(6.0, 6.0, 10.0), 1.0e-9));
    assert!(box3.center().approx_eq(Vec3::new(2.0, -1.0, 2.0), 1.0e-9));
    assert!(box3.diagonal_length() > 10.0);
    assert!(box3.contains(Vec3::new(0.0, 0.0, 0.0)));
    assert!(!box3.contains(Vec3::new(9.0, 0.0, 0.0)));
}

#[test]
fn listener_basis_transform_and_radial_speeds() {
    let basis = ListenerBasis::from_look_at(
        Vec3::zero(),
        Vec3::new(0.0, 0.0, -1.0),
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(10.0, 0.0, 0.0),
    );
    assert!(basis.is_ok());
    if let Ok(lst) = basis {
        let (az, el, dist) = lst.azimuth_elevation_distance(Vec3::new(0.0, 0.0, -10.0));
        assert!(az.abs() < 1.0e-6);
        assert!(el.abs() < 1.0e-6);
        assert!((dist - 10.0).abs() < 1.0e-6);

        let (az_r, _, _) = lst.azimuth_elevation_distance(Vec3::new(10.0, 0.0, 0.0));
        assert!((az_r - 90.0).abs() < 1.0e-6);

        let (src_rad, lst_rad, d) =
            lst.radial_speeds(Vec3::new(100.0, 0.0, 0.0), Vec3::new(-20.0, 0.0, 0.0));
        assert!((d - 100.0).abs() < 1.0e-6);
        assert!((src_rad - 20.0).abs() < 1.0e-6);
        assert!((lst_rad - 10.0).abs() < 1.0e-6);
    }

    let bad = ListenerBasis::from_look_at(
        Vec3::zero(),
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::zero(),
    );
    assert!(bad.is_err());
}

#[test]
fn atmosphere_speed_of_sound_and_iso9613_monotonicity() {
    let cold = AtmosphereConfig::from_preset(AtmospherePreset::ColdDryMountain);
    let std_air = AtmosphereConfig::from_preset(AtmospherePreset::OutdoorStandard);
    let hot = AtmosphereConfig::from_preset(AtmospherePreset::HumidTropical);
    assert!(cold.validate().is_ok());
    assert!(std_air.validate().is_ok());
    assert!(hot.validate().is_ok());
    assert!(cold.speed_of_sound_mps() < std_air.speed_of_sound_mps());
    assert!(std_air.speed_of_sound_mps() < hot.speed_of_sound_mps());

    let a_low = std_air.iso9613_alpha_db_per_meter(250.0);
    let a_mid = std_air.iso9613_alpha_db_per_meter(2000.0);
    let a_high = std_air.iso9613_alpha_db_per_meter(8000.0);
    assert!(a_low < a_mid);
    assert!(a_mid < a_high);

    let g_near = std_air.air_absorption_db(5.0, 8000.0);
    let g_far = std_air.air_absorption_db(100.0, 8000.0);
    assert!(g_far < g_near);
    assert!(std_air.air_absorption_linear_gain(100.0, 8000.0) < 1.0);

    let bands = std_air.evaluate_octave_bands(80.0);
    assert!(bands.hf_to_lf_tilt_db() < 0.0);
    assert!(bands.estimated_lpf_cutoff_hz < 24000.0);
    assert!(bands.band_db(0).is_some());
    assert!(bands.band_db(12).is_none());

    assert!(AtmosphereConfig::new(-120.0, 50.0, 101.325).is_err());
    assert!(AtmosphereConfig::new(20.0, 150.0, 101.325).is_err());
    assert!(AtmosphereConfig::new(20.0, 50.0, 1.0).is_err());
}

#[test]
fn spline_validation_errors_are_chinese() {
    let one = vec![TrajectoryKeyframe::simple(0.0, Vec3::zero())];
    let err_short = TrajectorySpline::new(SplineKind::Linear, LoopMode::Clamp, 0.0, one);
    assert!(matches!(
        err_short,
        Err(TrajectorySplineError::InsufficientKeyframes { .. })
    ));
    if let Err(e) = err_short {
        assert!(contains_cjk(&e.to_string()));
    }

    let dup = vec![
        TrajectoryKeyframe::simple(1.0, Vec3::zero()),
        TrajectoryKeyframe::simple(1.0, Vec3::new(1.0, 0.0, 0.0)),
    ];
    let err_dup = TrajectorySpline::new(SplineKind::Linear, LoopMode::Clamp, 0.0, dup);
    assert!(matches!(
        err_dup,
        Err(TrajectorySplineError::DuplicateOrUnsortedTime { index: 1 })
    ));
    if let Err(e) = err_dup {
        assert!(contains_cjk(&e.to_string()));
    }

    let err_t = TrajectorySpline::new(
        SplineKind::CatmullRomUniform,
        LoopMode::Clamp,
        2.0,
        make_four_point_kfs(),
    );
    assert!(err_t.is_err());
}

#[test]
fn all_spline_kinds_interpolate_control_points() {
    let kinds = [
        SplineKind::Linear,
        SplineKind::CatmullRomUniform,
        SplineKind::CatmullRomCentripetal,
        SplineKind::CatmullRomChordal,
        SplineKind::HermiteCubic,
        SplineKind::NaturalCubic,
    ];
    let kfs = make_four_point_kfs();
    for kind in kinds {
        let sp = TrajectorySpline::new(kind, LoopMode::Clamp, 0.0, kfs.clone());
        assert!(sp.is_ok());
        if let Ok(spline) = sp {
            for kf in &kfs {
                let p = spline.evaluate_position(kf.time_sec);
                assert!(p.is_ok());
                if let Ok(pos) = p {
                    assert!(pos.approx_eq(kf.position, 1.0e-5));
                }
            }
            let mid = spline.evaluate_sample(1.5);
            assert!(mid.is_ok());
            if let Ok(sample) = mid {
                assert!(sample.position.is_finite());
                assert!(sample.velocity.is_finite());
                assert!(sample.acceleration.is_finite());
                assert!(sample.curvature.is_finite());
            }
        }
    }
}

#[test]
fn hermite_tangents_and_natural_cubic_velocity_accuracy() {
    let kfs = vec![
        TrajectoryKeyframe::with_tangents(
            0.0,
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(5.0, 0.0, 0.0),
            Vec3::new(5.0, 0.0, 0.0),
            -6.0,
            "start",
        ),
        TrajectoryKeyframe::with_tangents(
            2.0,
            Vec3::new(10.0, 0.0, 0.0),
            Vec3::new(5.0, 0.0, 0.0),
            Vec3::new(5.0, 0.0, 0.0),
            0.0,
            "end",
        ),
    ];
    let herm = TrajectorySpline::new(SplineKind::HermiteCubic, LoopMode::Clamp, 0.0, kfs);
    assert!(herm.is_ok());
    if let Ok(sp) = herm {
        let v = sp.evaluate_velocity(1.0);
        assert!(v.is_ok());
        if let Ok(vel) = v {
            assert!(vel.approx_eq(Vec3::new(5.0, 0.0, 0.0), 1.0e-6));
        }
        let g = sp.evaluate_gain_db(1.0);
        assert!(g.is_ok());
        if let Ok(gain) = g {
            assert!((gain - (-3.0)).abs() < 1.0e-6);
        }
    }

    let nat = TrajectorySpline::new(
        SplineKind::NaturalCubic,
        LoopMode::Clamp,
        0.0,
        make_four_point_kfs(),
    );
    assert!(nat.is_ok());
    if let Ok(sp) = nat {
        let t = 1.35;
        let eps = 1.0e-5;
        let p_plus = sp.evaluate_position(t + eps);
        let p_minus = sp.evaluate_position(t - eps);
        let vel = sp.evaluate_velocity(t);
        assert!(p_plus.is_ok() && p_minus.is_ok() && vel.is_ok());
        if let (Ok(pp), Ok(pm), Ok(v)) = (p_plus, p_minus, vel) {
            let num_v = pp.sub(pm).scale(1.0 / (2.0 * eps));
            assert!(v.approx_eq(num_v, 1.0e-4));
        }
    }
}

#[test]
fn loop_modes_clamp_repeat_and_ping_pong() {
    let kfs = vec![
        TrajectoryKeyframe::simple(0.0, Vec3::new(0.0, 0.0, 0.0)),
        TrajectoryKeyframe::simple(2.0, Vec3::new(10.0, 0.0, 0.0)),
    ];
    let clamp_sp = TrajectorySpline::new(SplineKind::Linear, LoopMode::Clamp, 0.0, kfs.clone());
    assert!(clamp_sp.is_ok());
    if let Ok(sp) = clamp_sp {
        let p = sp.evaluate_position(5.0);
        assert!(p.is_ok());
        if let Ok(pos) = p {
            assert!(pos.approx_eq(Vec3::new(10.0, 0.0, 0.0), 1.0e-6));
        }
        let v = sp.evaluate_velocity(5.0);
        assert!(v.is_ok());
        if let Ok(vel) = v {
            assert!(vel.approx_eq(Vec3::zero(), 1.0e-9));
        }
    }

    let rep_sp = TrajectorySpline::new(SplineKind::Linear, LoopMode::Repeat, 0.0, kfs.clone());
    assert!(rep_sp.is_ok());
    if let Ok(sp) = rep_sp {
        let p = sp.evaluate_position(2.5);
        assert!(p.is_ok());
        if let Ok(pos) = p {
            assert!(pos.approx_eq(Vec3::new(2.5, 0.0, 0.0), 1.0e-6));
        }
    }

    let pp_sp = TrajectorySpline::new(SplineKind::Linear, LoopMode::PingPong, 0.0, kfs);
    assert!(pp_sp.is_ok());
    if let Ok(sp) = pp_sp {
        let p = sp.evaluate_position(2.5);
        assert!(p.is_ok());
        if let Ok(pos) = p {
            assert!(pos.approx_eq(Vec3::new(7.5, 0.0, 0.0), 1.0e-6));
        }
        let v = sp.evaluate_velocity(2.5);
        assert!(v.is_ok());
        if let Ok(vel) = v {
            assert!(vel.x < 0.0);
        }
    }
}

#[test]
fn arc_length_lut_and_inverse_lookup_accuracy() {
    let kfs = vec![
        TrajectoryKeyframe::simple(0.0, Vec3::new(0.0, 0.0, 0.0)),
        TrajectoryKeyframe::simple(1.0, Vec3::new(3.0, 4.0, 0.0)),
        TrajectoryKeyframe::simple(3.0, Vec3::new(3.0, 14.0, 0.0)),
    ];
    let sp = TrajectorySpline::new(SplineKind::Linear, LoopMode::Clamp, 0.0, kfs);
    assert!(sp.is_ok());
    if let Ok(spline) = sp {
        let lut_res = spline.build_arc_length_lut(16);
        assert!(lut_res.is_ok());
        if let Ok(lut) = lut_res {
            assert!((lut.total_length_m() - 15.0).abs() < 1.0e-6);
            let t_mid = lut.time_at_distance(10.0);
            assert!(t_mid.is_ok());
            if let Ok(tm) = t_mid {
                assert!((tm - 2.0).abs() < 1.0e-5);
            }
            let sample = spline.evaluate_at_arc_length(5.0, &lut);
            assert!(sample.is_ok());
            if let Ok(s) = sample {
                assert!(s.position.approx_eq(Vec3::new(3.0, 4.0, 0.0), 1.0e-5));
            }
            let d_back = lut.distance_at_time(2.0);
            assert!(d_back.is_ok());
            if let Ok(db) = d_back {
                assert!((db - 10.0).abs() < 1.0e-5);
            }
        }
        assert!(spline.build_arc_length_lut(0).is_err());
        let samples = spline.sample_uniform_time(0.5);
        assert!(samples.is_ok());
        if let Ok(list) = samples {
            assert!(list.len() >= 6);
        }
        let aabb = spline.bounding_box(8);
        assert!(aabb.is_ok());
        if let Ok(b) = aabb {
            assert!(b.contains(Vec3::new(3.0, 4.0, 0.0)));
        }
    }
}

#[test]
fn orbit_curvature_and_supersonic_detection() {
    let orbit = create_circular_orbit_spline(Vec3::zero(), 10.0, 4.0, 32);
    assert!(orbit.is_ok());
    if let Ok(sp) = orbit {
        let k = sp.evaluate_curvature(1.0);
        assert!(k.is_ok());
        if let Ok(curv) = k {
            assert!((curv - 0.1).abs() < 0.025);
        }
    }

    let fast = create_passby_spline(-400.0, 400.0, -5.0, 0.0, 2.0);
    assert!(fast.is_ok());
    if let Ok(sp) = fast {
        let warns = sp.check_supersonic_segments(343.2, 0.85, 8);
        assert!(warns.is_ok());
        if let Ok(list) = warns {
            assert!(!list.is_empty());
        }
    }
}

#[test]
fn doppler_ratio_attenuation_and_state_smoothing() {
    let cfg = DopplerConfig::default();
    assert!(cfg.validate().is_ok());

    let (r_zero, c_zero) = cfg.compute_raw_doppler_ratio(0.0, 0.0, 343.2);
    assert!((r_zero - 1.0).abs() < 1.0e-9);
    assert!(!c_zero);

    let (r_app, _) = cfg.compute_raw_doppler_ratio(34.32, 0.0, 343.2);
    assert!(r_app > 1.1);
    let (r_rec, _) = cfg.compute_raw_doppler_ratio(-34.32, 0.0, 343.2);
    assert!(r_rec < 0.92);

    let (_, r_clamped, was_clamped) = cfg.compute_clamped_pitch_ratio(500.0, 0.0, 343.2);
    assert!(was_clamped);
    assert!(r_clamped <= cfg.pitch_ratio_max);
    assert!((DopplerConfig::ratio_to_semitones(2.0) - 12.0).abs() < 1.0e-6);
    assert!((DopplerConfig::ratio_to_cents(2.0) - 1200.0).abs() < 1.0e-4);

    let curves = [
        DistanceAttenuationCurve::None,
        DistanceAttenuationCurve::Inverse,
        DistanceAttenuationCurve::InverseClamped,
        DistanceAttenuationCurve::Linear,
        DistanceAttenuationCurve::Exponential,
        DistanceAttenuationCurve::CustomPower { exponent: 1.5 },
    ];
    for curve in curves {
        let g1 = curve.compute_linear_gain(1.0, 1.0, 100.0, 1.0);
        let g2 = curve.compute_linear_gain(20.0, 1.0, 100.0, 1.0);
        assert!(g1 >= g2);
    }

    let mut state = DopplerState::default();
    state.advance(100.0, 1.0, 0.0, &cfg, false);
    assert!(state.initialized);
    assert!((state.smoothed_delay_samples - 100.0).abs() < 1.0e-9);
    state.advance(500.0, 1.2, 20.0, &cfg, true);
    assert!(state.slew_limited_frame_count == 1);
    assert!(state.clamped_frame_count == 1);
    state.reset();
    assert!(!state.initialized);
}

#[test]
fn fractional_delay_line_all_modes_work() {
    let modes = [
        DelayInterpolationMode::Nearest,
        DelayInterpolationMode::Linear,
        DelayInterpolationMode::CubicHermite,
        DelayInterpolationMode::Lagrange4,
        DelayInterpolationMode::AllpassThiran,
    ];
    for mode in modes {
        let line_res = FractionalDelayLine::new(20.0, 48_000.0, mode);
        assert!(line_res.is_ok());
        if let Ok(mut line) = line_res {
            let mut sum = 0.0;
            for i in 0..64 {
                let input = if i == 0 { 1.0 } else { 0.0 };
                let y = line.process_sample(input, 10.25);
                assert!(y.is_finite());
                sum += y.abs();
            }
            assert!(sum > 0.1);
            assert!(line.peak_abs_output() > 0.0);
            line.clear();
            assert!((line.peak_abs_output()).abs() < 1.0e-12);
        }
    }
    assert!(FractionalDelayLine::new(20.0, 100.0, DelayInterpolationMode::Linear).is_err());
    assert!(FractionalDelayLine::new(0.01, 48_000.0, DelayInterpolationMode::Linear).is_err());
}

#[test]
fn moving_source_scene_orchestration_mute_solo_and_tags() {
    let scene_res = create_orbit_demo_scene(12.0, 8.0, 48_000.0);
    assert!(scene_res.is_ok());
    if let Ok(mut scene) = scene_res {
        assert!(scene.tag_source("orbit_01", "ambient").is_ok());
        assert_eq!(
            scene.sources_with_tag("ambient"),
            vec!["orbit_01".to_string()]
        );

        let frame = scene.evaluate_frame(1.0);
        assert!(frame.is_ok());
        if let Ok(snap) = frame {
            assert_eq!(snap.active_count, 2);
            assert!(snap.closest_source_id.is_some());
            assert!(snap.loudest_source_id.is_some());
            assert!(snap.max_mach_source_id.is_some());
        }

        assert!(scene.set_source_muted("figure8_01", true).is_ok());
        if let Ok(snap) = scene.evaluate_frame(1.0) {
            assert_eq!(snap.active_count, 1);
        }
        assert!(scene.set_source_solo("figure8_01", true).is_ok());
        if let Ok(snap) = scene.evaluate_frame(1.0) {
            assert!(snap.solo_mode_active);
            assert_eq!(snap.active_count, 1);
            assert!(snap.evaluations.contains_key("figure8_01"));
        }

        let summary = scene.to_canonical_summary(1.0);
        assert!(summary.is_ok());
        if let Ok(text) = summary {
            assert!(text.contains("source=figure8_01"));
        }

        let cmp = scene.compare_sources("orbit_01", "figure8_01", 1.0, 16);
        assert!(cmp.is_ok());

        let timeline = scene.evaluate_timeline(0.0, 4.0, 0.5);
        assert!(timeline.is_ok());
        if let Ok(rep) = timeline {
            assert!(rep.frame_count >= 9);
            assert!(rep.max_distance_m >= rep.min_distance_m);
        }

        let removed = scene.remove_source("orbit_01");
        assert!(removed.is_ok());
        assert!(scene.remove_source("orbit_01").is_err());
    }
}

#[test]
fn passby_scene_render_doppler_block_and_audit() {
    let scene_res = create_passby_scene(30.0, 6.0, 48_000.0);
    assert!(scene_res.is_ok());
    if let Ok(mut scene) = scene_res {
        let early = scene.evaluate_source("passby_01", 1.0);
        let mid = scene.evaluate_source("passby_01", 5.0);
        let late = scene.evaluate_source("passby_01", 9.0);
        assert!(early.is_ok() && mid.is_ok() && late.is_ok());
        if let (Ok(e), Ok(m), Ok(l)) = (early, mid, late) {
            assert!(e.pitch_ratio > 1.05);
            assert!((m.pitch_ratio - 1.0).abs() < 0.01);
            assert!(l.pitch_ratio < 0.95);
            assert!(m.distance_m < e.distance_m);
            assert!(m.distance_m < l.distance_m);
        }

        let input: Vec<f64> = (0..256)
            .map(|i| (2.0 * std::f64::consts::PI * 440.0 * (i as f64) / 48_000.0).sin())
            .collect();
        let rendered = scene.render_mono_doppler_block(
            "passby_01",
            &input,
            4.99,
            DelayInterpolationMode::CubicHermite,
        );
        assert!(rendered.is_ok());
        if let Ok(out) = rendered {
            assert_eq!(out.len(), 256);
            assert!(out.iter().all(|v| v.is_finite()));
        }

        let audit = scene.audit_source("passby_01", 16);
        assert!(audit.is_ok());
        if let Ok(rep) = audit {
            assert!(rep.passed);
            assert!(rep.total_arc_length_m > 290.0);
        }
    }

    let dive = create_vertical_dive_spline(2.0, -5.0, 50.0, 1.0, 4.0);
    assert!(dive.is_ok());
    let fig8 = create_figure_eight_spline(Vec3::zero(), 10.0, 6.0, 5.0, 16);
    assert!(fig8.is_ok());
}
