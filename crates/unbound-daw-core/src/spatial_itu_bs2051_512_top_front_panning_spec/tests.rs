use super::*;

fn default_panner() -> Result<ItuBs2051_512Panner, Panning512Error> {
    ItuBs2051_512Panner::new(Panning512Config::default())
}

#[test]
fn channel_topology_labels_and_layers_match_itu_bs2051() {
    assert_eq!(Channel512::all().len(), 8);
    assert_eq!(Channel512::main_channels().len(), 7);
    assert_eq!(Channel512::FrontLeft.itu_label(), "M+030");
    assert_eq!(Channel512::FrontRight.itu_label(), "M-030");
    assert_eq!(Channel512::FrontCenter.itu_label(), "M+000");
    assert_eq!(Channel512::Lfe.itu_label(), "LFE1");
    assert_eq!(Channel512::SurroundLeft.itu_label(), "M+110");
    assert_eq!(Channel512::SurroundRight.itu_label(), "M-110");
    assert_eq!(Channel512::TopFrontLeft.itu_label(), "U+030");
    assert_eq!(Channel512::TopFrontRight.itu_label(), "U-030");
    assert!(Channel512::TopFrontLeft.is_height());
    assert!(Channel512::TopFrontRight.is_height());
    assert!(Channel512::Lfe.is_lfe());
    assert!(Channel512::FrontCenter.is_ear_level());
    assert_eq!(Channel512::Lfe.nominal_position_deg(), None);
}

#[test]
fn front_center_ground_and_top_front_energy_conservation() {
    let panner = match default_panner() {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{}", err.message_zh());
            return;
        }
    };

    let ground = SphericalSource512::new(1, 0.0, 0.0, 1.0);
    let g_res = match panner.pan_spherical(&ground) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err.message_zh());
            return;
        }
    };
    assert!((g_res.channel_gain(Channel512::FrontCenter) - 1.0).abs() < 1e-9);
    assert!(g_res.height_layer_energy() < 1e-12);
    assert!(panner.audit_energy(1.0, &g_res).is_conserved);

    let top = SphericalSource512::new(2, 0.0, 45.0, 0.8);
    let t_res = match panner.pan_spherical(&top) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err.message_zh());
            return;
        }
    };
    assert!(t_res.ear_layer_energy() < 1e-12);
    assert!(
        (t_res.channel_gain(Channel512::TopFrontLeft)
            - t_res.channel_gain(Channel512::TopFrontRight))
        .abs()
            < 1e-9
    );
    assert!(panner.audit_energy(0.8, &t_res).is_conserved);
}

#[test]
fn rear_height_folding_policies_behave_deterministically() {
    let source = SphericalSource512::new(10, 150.0, 45.0, 1.0);

    let top_front_cfg = Panning512Config {
        rear_fold_policy: RearHeightFoldPolicy::FoldToTopFront,
        ..Panning512Config::default()
    };
    let ear_cfg = Panning512Config {
        rear_fold_policy: RearHeightFoldPolicy::FoldToEarSurround,
        ..Panning512Config::default()
    };
    let hybrid_cfg = Panning512Config {
        rear_fold_policy: RearHeightFoldPolicy::HybridFrontAndSurround,
        rear_top_front_ratio: 0.4,
        ..Panning512Config::default()
    };

    let (Ok(p_top), Ok(p_ear), Ok(p_hyb)) = (
        ItuBs2051_512Panner::new(top_front_cfg),
        ItuBs2051_512Panner::new(ear_cfg),
        ItuBs2051_512Panner::new(hybrid_cfg),
    ) else {
        assert!(false, "折叠策略初始化失败");
        return;
    };

    let (Ok(r_top), Ok(r_ear), Ok(r_hyb)) = (
        p_top.pan_spherical(&source),
        p_ear.pan_spherical(&source),
        p_hyb.pan_spherical(&source),
    ) else {
        assert!(false, "后方高度折叠计算失败");
        return;
    };

    assert!((r_top.height_layer_energy() - 1.0).abs() < 1e-9);
    assert!(r_top.folded_rear_energy < 1e-12);
    assert!(r_ear.height_layer_energy() < 1e-12);
    assert!((r_ear.folded_rear_energy - 1.0).abs() < 1e-9);
    assert!((r_hyb.height_layer_energy() - 0.4).abs() < 1e-9);
    assert!((r_hyb.ear_layer_energy() - 0.6).abs() < 1e-9);
    assert!(p_top.audit_energy(1.0, &r_top).is_conserved);
    assert!(p_ear.audit_energy(1.0, &r_ear).is_conserved);
    assert!(p_hyb.audit_energy(1.0, &r_hyb).is_conserved);
}

#[test]
fn elevation_laws_all_conserve_energy_across_sweep() {
    let laws = [
        ElevationPanningLaw::ConstantPowerSineCosine,
        ElevationPanningLaw::TangentVector,
        ElevationPanningLaw::LinearAmplitudeNormalized,
    ];
    for law in laws {
        let cfg = Panning512Config {
            elevation_law: law,
            ..Panning512Config::default()
        };
        let Ok(panner) = ItuBs2051_512Panner::new(cfg) else {
            assert!(false, "仰角平移律初始化失败");
            return;
        };
        let Ok(sweep) = panner.sweep_elevation_profile(-30.0, 19) else {
            assert!(false, "仰角扫描失败");
            return;
        };
        assert_eq!(sweep.len(), 19);
        for (_, _, report) in sweep {
            assert!(report.is_conserved);
            assert!(report.energy_error <= 1e-9);
        }
    }
}

#[test]
fn cartesian_and_spherical_produce_matching_gains() {
    let Ok(panner) = default_panner() else {
        assert!(false, "默认平移器初始化失败");
        return;
    };
    let cart = CartesianSource512 {
        source_id: 7,
        x: 0.5,
        y: 0.5 * 3.0_f64.sqrt(),
        z: 1.0,
        gain: 0.75,
        spread: 0.1,
        lfe_send: 0.2,
    };
    let sph = SphericalSource512 {
        source_id: 7,
        azimuth_deg: 30.0,
        elevation_deg: 45.0,
        gain: 0.75,
        spread: 0.1,
        lfe_send: 0.2,
    };
    let (Ok(rc), Ok(rs)) = (panner.pan_cartesian(&cart), panner.pan_spherical(&sph)) else {
        assert!(false, "笛卡尔与球面转换平移失败");
        return;
    };
    for ch in Channel512::all() {
        assert!((rc.channel_gain(ch) - rs.channel_gain(ch)).abs() < 1e-9);
    }
    assert!((rc.channel_gain(Channel512::Lfe) - 0.15).abs() < 1e-9);
}

#[test]
fn batch_fingerprint_is_deterministic_and_rejects_invalid_inputs() {
    let Ok(panner) = default_panner() else {
        assert!(false, "默认平移器初始化失败");
        return;
    };
    let sources = vec![
        SphericalSource512::new(1, -30.0, 15.0, 0.9),
        SphericalSource512::new(2, 135.0, 40.0, 0.6),
        SphericalSource512::new(3, 0.0, 60.0, 0.5),
    ];
    let (Ok((_, s1)), Ok((_, s2))) = (panner.pan_batch(&sources), panner.pan_batch(&sources))
    else {
        assert!(false, "批处理平移失败");
        return;
    };
    assert_eq!(s1.fingerprint_fnv1a64, s2.fingerprint_fnv1a64);
    assert_eq!(s1.source_count, 3);
    assert_eq!(s1.folded_source_count, 1);
    assert!(s1.all_conserved);

    assert!(matches!(
        panner.pan_batch(&[]),
        Err(Panning512Error::EmptyBatch)
    ));
    let nan_source = SphericalSource512::new(9, f64::NAN, 10.0, 1.0);
    let err = panner.pan_spherical(&nan_source);
    assert!(matches!(
        err,
        Err(Panning512Error::NonFiniteInput {
            field: "azimuth_deg"
        })
    ));
    if let Err(e) = err {
        assert_eq!(e.message_zh(), "输入参数包含非法数值（NaN 或无穷大）");
    }
    assert!(matches!(
        panner.pan_spherical(&SphericalSource512::new(10, 200.0, 10.0, 1.0)),
        Err(Panning512Error::AzimuthOutOfRange { .. })
    ));
    assert!(matches!(
        panner.pan_spherical(&SphericalSource512::new(11, 0.0, -5.0, 1.0)),
        Err(Panning512Error::ElevationOutOfRange { .. })
    ));
}
