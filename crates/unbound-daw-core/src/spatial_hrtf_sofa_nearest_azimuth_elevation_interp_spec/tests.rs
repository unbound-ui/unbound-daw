use super::{
    EarPairIr, HrtfGridNode, HrtfSofaInterpError, PhaseAlignmentConfig, PhaseAlignmentMode,
    SofaHrtfGrid, SphericalCoord, compute_spherical_barycentric, estimate_cross_correlation_lag,
    interpolate_and_align, lagrange4_fractional_shift, run_spec_audit, select_best_triangle,
    woodworth_itd_samples,
};

fn build_impulse_ir(ir_len: usize, base_peak: usize, itd_samples: f64, fs: f64) -> EarPairIr {
    let mut base = vec![0.0f64; ir_len];
    if base_peak < ir_len {
        base[base_peak] = 1.0;
    }
    let (dl, dr) = if itd_samples >= 0.0 {
        (itd_samples, 0.0)
    } else {
        (0.0, -itd_samples)
    };
    let left = match lagrange4_fractional_shift(&base, dl) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "构建左耳脉冲失败: {}", err.message_zh());
            vec![0.0; ir_len]
        }
    };
    let right = match lagrange4_fractional_shift(&base, dr) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "构建右耳脉冲失败: {}", err.message_zh());
            vec![0.0; ir_len]
        }
    };
    match EarPairIr::new(left, right, fs) {
        Ok(ir) => ir,
        Err(err) => {
            assert!(false, "创建脉冲对失败: {}", err.message_zh());
            EarPairIr {
                left: vec![0.0; ir_len],
                right: vec![0.0; ir_len],
                sample_rate_hz: fs,
            }
        }
    }
}

fn build_synthetic_grid(fs: f64, ir_len: usize, head_radius_m: f64) -> SofaHrtfGrid {
    let mut grid = match SofaHrtfGrid::new(fs, ir_len, head_radius_m) {
        Ok(g) => g,
        Err(err) => {
            assert!(false, "创建网格失败: {}", err.message_zh());
            return SofaHrtfGrid::new(48000.0, 64, 0.0875)
                .ok()
                .unwrap_or_else(|| loop {});
        }
    };
    let azimuths = [-120.0, -60.0, 0.0, 60.0, 120.0, -180.0];
    let elevations = [-30.0, 0.0, 30.0, 60.0];
    let mut id = 1u32;
    for &el in &elevations {
        for &az in &azimuths {
            let coord = match SphericalCoord::new(az, el, 1.5) {
                Ok(c) => c,
                Err(err) => {
                    assert!(false, "创建球面坐标失败: {}", err.message_zh());
                    continue;
                }
            };
            let itd = match woodworth_itd_samples(az, el, head_radius_m, fs) {
                Ok(v) => v,
                Err(err) => {
                    assert!(false, "计算 ITD 失败: {}", err.message_zh());
                    continue;
                }
            };
            let ir = build_impulse_ir(ir_len, 16, itd, fs);
            let node = match HrtfGridNode::new(id, coord, ir, itd) {
                Ok(n) => n,
                Err(err) => {
                    assert!(false, "创建网格节点失败: {}", err.message_zh());
                    continue;
                }
            };
            assert!(grid.insert_node(node).is_ok());
            id += 1;
        }
    }
    grid
}

#[test]
fn spherical_coord_validation_and_angle() {
    let bad_el = SphericalCoord::new(0.0, 95.0, 1.0);
    assert!(matches!(
        bad_el,
        Err(HrtfSofaInterpError::InvalidElevationRange { .. })
    ));
    let bad_dist = SphericalCoord::new(0.0, 0.0, -1.0);
    assert!(matches!(
        bad_dist,
        Err(HrtfSofaInterpError::InvalidDistance { .. })
    ));
    let bad_nan = SphericalCoord::new(f64::NAN, 0.0, 1.0);
    assert!(matches!(
        bad_nan,
        Err(HrtfSofaInterpError::NonFiniteInput { .. })
    ));

    let a = match SphericalCoord::new(0.0, 0.0, 1.0) {
        Ok(v) => v,
        Err(_) => return assert!(false, "合法坐标应成功"),
    };
    let b = match SphericalCoord::new(90.0, 0.0, 1.0) {
        Ok(v) => v,
        Err(_) => return assert!(false, "合法坐标应成功"),
    };
    let angle = a.great_circle_angle_rad(&b);
    assert!((angle - core::f64::consts::FRAC_PI_2).abs() < 1.0e-12);
}

#[test]
fn barycentric_inside_triangle_and_weights_sum_to_one() {
    let fs = 48000.0;
    let radius = 0.0875;
    let grid = build_synthetic_grid(fs, 96, radius);
    let target = match SphericalCoord::new(25.0, 15.0, 1.5) {
        Ok(v) => v,
        Err(_) => return assert!(false, "合法目标坐标应成功"),
    };
    let weights = match select_best_triangle(&grid, &target, 8) {
        Ok(w) => w,
        Err(err) => return assert!(false, "选择三角形失败: {}", err.message_zh()),
    };
    assert!(weights.is_inside);
    assert!((weights.sum() - 1.0).abs() < 1.0e-10);
    assert!(weights.residual_angle_rad < 0.05);
}

#[test]
fn degenerate_triangle_rejected() {
    let fs = 48000.0;
    let ir = build_impulse_ir(64, 16, 0.0, fs);
    let make_node = |id: u32, az: f64| {
        let c = SphericalCoord::new(az, 0.0, 1.0);
        match c {
            Ok(coord) => HrtfGridNode::new(id, coord, ir.clone(), 0.0),
            Err(err) => Err(err),
        }
    };
    let n0 = match make_node(1, 0.0) {
        Ok(v) => v,
        Err(_) => return assert!(false, "节点 1 构建失败"),
    };
    let n1 = match make_node(2, 30.0) {
        Ok(v) => v,
        Err(_) => return assert!(false, "节点 2 构建失败"),
    };
    let n2 = match make_node(3, 60.0) {
        Ok(v) => v,
        Err(_) => return assert!(false, "节点 3 构建失败"),
    };
    let target = match SphericalCoord::new(15.0, 0.0, 1.0) {
        Ok(v) => v,
        Err(_) => return assert!(false, "目标坐标构建失败"),
    };
    let res = compute_spherical_barycentric(&target, &n0, &n1, &n2);
    assert!(matches!(res, Err(HrtfSofaInterpError::DegenerateTriangle)));
}

#[test]
fn woodworth_itd_symmetry_and_lagrange_shift() {
    let fs = 48000.0;
    let radius = 0.0875;
    let pos = match woodworth_itd_samples(45.0, 0.0, radius, fs) {
        Ok(v) => v,
        Err(_) => return assert!(false, "ITD 正向计算失败"),
    };
    let neg = match woodworth_itd_samples(-45.0, 0.0, radius, fs) {
        Ok(v) => v,
        Err(_) => return assert!(false, "ITD 负向计算失败"),
    };
    assert!(pos > 0.0);
    assert!((pos + neg).abs() < 1.0e-12);

    let mut pulse = vec![0.0f64; 64];
    pulse[20] = 1.0;
    let shifted = match lagrange4_fractional_shift(&pulse, 3.0) {
        Ok(v) => v,
        Err(_) => return assert!(false, "Lagrange 位移失败"),
    };
    assert!((shifted[23] - 1.0).abs() < 1.0e-12);
    let lag = estimate_cross_correlation_lag(&shifted, &pulse, 12);
    assert!((lag - 3.0).abs() < 1.0e-12);
}

#[test]
fn interpolate_and_align_determinism_and_modes() {
    let fs = 48000.0;
    let radius = 0.0875;
    let grid = build_synthetic_grid(fs, 96, radius);
    let target = match SphericalCoord::new(32.0, 12.0, 1.5) {
        Ok(v) => v,
        Err(_) => return assert!(false, "目标坐标构建失败"),
    };
    let cfg = match PhaseAlignmentConfig::default_for_sample_rate(fs, radius) {
        Ok(v) => v,
        Err(_) => return assert!(false, "对齐配置构建失败"),
    };
    let r1 = match interpolate_and_align(&grid, &target, &cfg) {
        Ok(v) => v,
        Err(err) => return assert!(false, "插值失败: {}", err.message_zh()),
    };
    let r2 = match interpolate_and_align(&grid, &target, &cfg) {
        Ok(v) => v,
        Err(err) => return assert!(false, "重复插值失败: {}", err.message_zh()),
    };
    assert_eq!(r1.fingerprint_fnv1a64, r2.fingerprint_fnv1a64);
    assert!(r1.alignment.applied_itd_samples > 0.0);

    let mut xcorr_cfg = cfg;
    xcorr_cfg.mode = PhaseAlignmentMode::CrossCorrelationPeak;
    assert!(interpolate_and_align(&grid, &target, &xcorr_cfg).is_ok());

    let mut onset_cfg = cfg;
    onset_cfg.mode = PhaseAlignmentMode::OnsetThreshold { ratio: 0.25 };
    assert!(interpolate_and_align(&grid, &target, &onset_cfg).is_ok());
}

#[test]
fn spec_audit_passes_for_interior_queries() {
    let fs = 48000.0;
    let radius = 0.0875;
    let grid = build_synthetic_grid(fs, 96, radius);
    let cfg = match PhaseAlignmentConfig::default_for_sample_rate(fs, radius) {
        Ok(v) => v,
        Err(_) => return assert!(false, "对齐配置构建失败"),
    };
    let query_angles = [
        (15.0, 10.0),
        (-25.0, 12.0),
        (40.0, 20.0),
        (-80.0, -10.0),
        (90.0, 40.0),
    ];
    let mut targets = Vec::new();
    for (az, el) in query_angles {
        match SphericalCoord::new(az, el, 1.5) {
            Ok(c) => targets.push(c),
            Err(_) => return assert!(false, "查询坐标构建失败"),
        }
    }
    let report = match run_spec_audit(&grid, &targets, &cfg, 1.0e-6, 10.0) {
        Ok(r) => r,
        Err(err) => return assert!(false, "规范审计失败: {}", err.message_zh()),
    };
    assert!(report.passed, "{}", report.summary_zh);
    assert_eq!(report.total_queries, 5);
    assert!(report.summary_zh.contains("校验通过"));
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errs = [
        HrtfSofaInterpError::EmptyGrid,
        HrtfSofaInterpError::DegenerateTriangle,
        HrtfSofaInterpError::NonFiniteInput { field: "x" },
        HrtfSofaInterpError::InvalidSampleRate {
            sample_rate_hz: -1.0,
        },
        HrtfSofaInterpError::InvalidHeadRadius { radius_m: 0.0 },
    ];
    for err in errs {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
    }
}
