use super::*;

fn assert_approx(actual: f64, target: f64, tol: f64, label: &str) -> Result<(), String> {
    if (actual - target).abs() > tol {
        return Err(format!(
            "{label} 误差超限：实际 {actual:.8}，目标 {target:.8}，容差 {tol:.8}"
        ));
    }
    Ok(())
}

#[test]
fn spherical_and_unit_vec_bijection_roundtrip() -> Result<(), String> {
    let samples = [
        (0.0, 0.0),
        (30.0, 0.0),
        (-30.0, 0.0),
        (90.0, 0.0),
        (-90.0, 0.0),
        (180.0, 0.0),
        (45.0, 35.0),
        (-135.0, -40.0),
        (120.0, 75.0),
    ];
    for (az, el) in samples {
        let dir = SphericalDirection::new(az, el).map_err(|e| e.to_string())?;
        let vec = dir.to_unit_vec().map_err(|e| e.to_string())?;
        let norm = (vec.x * vec.x + vec.y * vec.y + vec.z * vec.z).sqrt();
        assert_approx(norm, 1.0, 1e-12, "单位向量模长")?;
        let back = vec.to_spherical();
        assert_approx(back.azimuth_deg, dir.azimuth_deg, 1e-9, "方位角往返")?;
        assert_approx(back.elevation_deg, dir.elevation_deg, 1e-9, "仰角往返")?;
    }

    let front = SphericalDirection::new(0.0, 0.0)
        .map_err(|e| e.to_string())?
        .to_unit_vec()
        .map_err(|e| e.to_string())?;
    assert_approx(front.x, 0.0, 1e-12, "正前方 X")?;
    assert_approx(front.y, 1.0, 1e-12, "正前方 Y")?;
    assert_approx(front.z, 0.0, 1e-12, "正前方 Z")?;

    let zenith = SphericalDirection::new(42.0, 90.0)
        .map_err(|e| e.to_string())?
        .to_unit_vec()
        .map_err(|e| e.to_string())?;
    assert_approx(zenith.z, 1.0, 1e-12, "天顶 Z")?;
    assert_approx(zenith.to_spherical().elevation_deg, 90.0, 1e-9, "天顶仰角")?;
    Ok(())
}

#[test]
fn invalid_inputs_return_chinese_errors() -> Result<(), String> {
    let err_nan = SphericalDirection::new(f64::NAN, 0.0);
    match err_nan {
        Err(err) => {
            let msg = err.to_string();
            if !msg.contains("方位角") {
                return Err(format!("错误文案未包含预期中文说明：{msg}"));
            }
        }
        Ok(_) => return Err("非有限方位角应当报错".to_string()),
    }

    let err_el = SphericalDirection::new(0.0, 95.0);
    match err_el {
        Err(VbapSpecError::ElevationOutOfRange) => {}
        other => return Err(format!("越界仰角返回异常结果：{other:?}")),
    }

    let err_zero = UnitVec3::from_components(0.0, 0.0, 0.0);
    match err_zero {
        Err(VbapSpecError::ZeroLengthVector) => {}
        other => return Err(format!("零向量返回异常结果：{other:?}")),
    }

    let err_spread = MdapConfig::with_spread(1.2);
    match err_spread {
        Err(VbapSpecError::SpreadOutOfRange) => {}
        other => return Err(format!("越界扩散度返回异常结果：{other:?}")),
    }
    Ok(())
}

#[test]
fn layout_presets_and_coplanar_validation() -> Result<(), String> {
    let stereo =
        SpeakerLayout::from_preset(SpeakerLayoutPreset::Stereo).map_err(|e| e.to_string())?;
    if stereo.speakers().len() != 2 || !stereo.is_coplanar_with_origin() {
        return Err("立体声预设校验失败".to_string());
    }

    let surround51 =
        SpeakerLayout::from_preset(SpeakerLayoutPreset::Surround51).map_err(|e| e.to_string())?;
    if surround51.speakers().len() != 5 || !surround51.is_coplanar_with_origin() {
        return Err("5.1 预设校验失败".to_string());
    }

    let surround71 =
        SpeakerLayout::from_preset(SpeakerLayoutPreset::Surround71).map_err(|e| e.to_string())?;
    if surround71.speakers().len() != 7 || !surround71.is_coplanar_with_origin() {
        return Err("7.1 预设校验失败".to_string());
    }

    let dome714 =
        SpeakerLayout::from_preset(SpeakerLayoutPreset::Dome714).map_err(|e| e.to_string())?;
    if dome714.speakers().len() != 11 || dome714.is_coplanar_with_origin() {
        return Err("7.1.4 穹顶预设校验失败".to_string());
    }

    let coplanar_3d = Vbap3dPanner::from_layout(&surround51);
    match coplanar_3d {
        Err(VbapSpecError::SingularOrCoplanarLayout) => {}
        other => return Err(format!("共面阵列构建三维声像器应当失败：{other:?}")),
    }

    let non_planar_2d = Vbap2dPanner::from_layout(&dome714);
    match non_planar_2d {
        Err(VbapSpecError::SpeakerElevationNotPlanar(_)) => {}
        other => return Err(format!("含天空声道阵列构建二维声像器应当失败：{other:?}")),
    }

    let dup_id_speakers = vec![
        SpeakerSpec::new(1, "L", 30.0, 0.0).map_err(|e| e.to_string())?,
        SpeakerSpec::new(1, "R", -30.0, 0.0).map_err(|e| e.to_string())?,
    ];
    match SpeakerLayout::new(dup_id_speakers) {
        Err(VbapSpecError::DuplicateSpeakerId(1)) => {}
        other => return Err(format!("重复扬声器编号校验失败：{other:?}")),
    }

    let dup_dir_speakers = vec![
        SpeakerSpec::new(0, "A", 30.0, 0.0).map_err(|e| e.to_string())?,
        SpeakerSpec::new(1, "B", 30.2, 0.0).map_err(|e| e.to_string())?,
    ];
    match SpeakerLayout::new(dup_dir_speakers) {
        Err(VbapSpecError::DuplicateSpeakerDirection { .. }) => {}
        other => return Err(format!("方向重合扬声器校验失败：{other:?}")),
    }
    Ok(())
}

#[test]
fn vbap_2d_stereo_and_surround51_gains() -> Result<(), String> {
    let stereo =
        SpeakerLayout::from_preset(SpeakerLayoutPreset::Stereo).map_err(|e| e.to_string())?;
    let panner = Vbap2dPanner::from_layout(&stereo).map_err(|e| e.to_string())?;
    if panner.pairs().len() != 1 {
        return Err(format!(
            "立体声有效配对数量应为 1，实际为 {}",
            panner.pairs().len()
        ));
    }

    let center = panner
        .pan_direction(SphericalDirection::new(0.0, 0.0).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert_approx(center.power_sum(), 1.0, 1e-12, "立体声正中恒功率")?;
    assert_approx(
        center.gain_for(0),
        (0.5_f64).sqrt(),
        1e-9,
        "立体声左声道居中增益",
    )?;
    assert_approx(
        center.gain_for(1),
        (0.5_f64).sqrt(),
        1e-9,
        "立体声右声道居中增益",
    )?;
    if center.fallback_used {
        return Err("立体声正中不应触发回退".to_string());
    }

    let hard_left = panner
        .pan_direction(SphericalDirection::new(30.0, 0.0).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert_approx(hard_left.gain_for(0), 1.0, 1e-9, "立体声纯左声道")?;
    assert_approx(hard_left.gain_for(1), 0.0, 1e-9, "立体声纯左时右声道")?;

    let rear_gap = panner
        .pan_direction(SphericalDirection::new(150.0, 0.0).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    if !rear_gap.fallback_used {
        return Err("立体声后方盲区应当触发回退".to_string());
    }
    assert_approx(rear_gap.power_sum(), 1.0, 1e-12, "立体声后方回退恒功率")?;

    let zenith_fallback = panner
        .pan_direction(SphericalDirection::new(0.0, 90.0).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    if !zenith_fallback.fallback_used {
        return Err("二维声像器遇到正天顶方向应当触发回退".to_string());
    }
    assert_approx(
        zenith_fallback.power_sum(),
        1.0,
        1e-12,
        "二维天顶回退恒功率",
    )?;

    let surround51 =
        SpeakerLayout::from_preset(SpeakerLayoutPreset::Surround51).map_err(|e| e.to_string())?;
    let panner51 = Vbap2dPanner::from_layout(&surround51).map_err(|e| e.to_string())?;
    if panner51.pairs().len() != 5 {
        return Err(format!(
            "5.1 有效配对数量应为 5，实际为 {}",
            panner51.pairs().len()
        ));
    }
    for deg in (-180..=180).step_by(15) {
        let dir = SphericalDirection::new(deg as f64, 0.0).map_err(|e| e.to_string())?;
        let gains = panner51.pan_direction(dir).map_err(|e| e.to_string())?;
        if gains.fallback_used {
            return Err(format!("5.1 完整环绕在 {deg} 度不应触发回退"));
        }
        assert_approx(gains.power_sum(), 1.0, 1e-11, "5.1 恒功率归一化")?;
        if gains.active_count() == 0 || gains.active_count() > 2 {
            return Err(format!(
                "5.1 在 {deg} 度激活扬声器数量异常：{}",
                gains.active_count()
            ));
        }
        for (_, g) in &gains.gains_by_speaker {
            if *g < 0.0 {
                return Err("二维增益不得出现负值".to_string());
            }
        }
    }
    Ok(())
}

#[test]
fn vbap_3d_octahedron_and_dome714_triangulation_and_fallback() -> Result<(), String> {
    let oct =
        SpeakerLayout::from_preset(SpeakerLayoutPreset::Octahedron3D).map_err(|e| e.to_string())?;
    let oct_panner = Vbap3dPanner::from_layout(&oct).map_err(|e| e.to_string())?;
    if oct_panner.triplets().len() != 8 {
        return Err(format!(
            "正八面体三维三元组数量应为 8，实际为 {}",
            oct_panner.triplets().len()
        ));
    }

    for az in (-165..=180).step_by(30) {
        for el in [-60, -25, 0, 25, 60] {
            let dir = SphericalDirection::new(az as f64, el as f64).map_err(|e| e.to_string())?;
            let gains = oct_panner
                .pan_direction(dir, ElevationFallbackMode::ClampToElevationBounds)
                .map_err(|e| e.to_string())?;
            if gains.fallback_used {
                return Err(format!("全包络正八面体在 ({az}, {el}) 不应触发回退"));
            }
            assert_approx(gains.power_sum(), 1.0, 1e-11, "正八面体恒功率")?;
            if gains.active_count() == 0 || gains.active_count() > 3 {
                return Err(format!(
                    "三维单点声源激活扬声器数量超出三元组上限：{}",
                    gains.active_count()
                ));
            }
        }
    }

    let dome =
        SpeakerLayout::from_preset(SpeakerLayoutPreset::Dome714).map_err(|e| e.to_string())?;
    let dome_panner = Vbap3dPanner::from_layout(&dome).map_err(|e| e.to_string())?;
    if dome_panner.triplets().len() < 12 {
        return Err(format!(
            "7.1.4 穹顶有效三元组数量不足：{}",
            dome_panner.triplets().len()
        ));
    }
    let (min_el, max_el) = dome_panner.elevation_bounds_deg();
    assert_approx(min_el, 0.0, 1e-9, "7.1.4 最低仰角")?;
    assert_approx(max_el, 45.0, 1e-9, "7.1.4 最高仰角")?;

    let upper_mid = dome_panner
        .pan_direction(
            SphericalDirection::new(20.0, 22.5).map_err(|e| e.to_string())?,
            ElevationFallbackMode::ClampToElevationBounds,
        )
        .map_err(|e| e.to_string())?;
    if upper_mid.fallback_used {
        return Err("7.1.4 穹顶内部方向不应触发回退".to_string());
    }
    assert_approx(upper_mid.power_sum(), 1.0, 1e-11, "7.1.4 穹顶内部恒功率")?;

    let exact_height = dome_panner
        .pan_direction(
            SphericalDirection::new(45.0, 45.0).map_err(|e| e.to_string())?,
            ElevationFallbackMode::ClampToElevationBounds,
        )
        .map_err(|e| e.to_string())?;
    assert_approx(exact_height.gain_for(7), 1.0, 1e-9, "精确命中左前天空声道")?;

    let below_equator_clamped = dome_panner
        .pan_direction(
            SphericalDirection::new(15.0, -35.0).map_err(|e| e.to_string())?,
            ElevationFallbackMode::ClampToElevationBounds,
        )
        .map_err(|e| e.to_string())?;
    if !below_equator_clamped.fallback_used {
        return Err("7.1.4 负仰角越界应当触发仰角钳位回退".to_string());
    }
    assert_approx(
        below_equator_clamped.power_sum(),
        1.0,
        1e-11,
        "7.1.4 负仰角钳位回退恒功率",
    )?;

    let below_equator_proj = dome_panner
        .pan_direction(
            SphericalDirection::new(15.0, -35.0).map_err(|e| e.to_string())?,
            ElevationFallbackMode::ProjectToNearestEdgeOrSpeaker,
        )
        .map_err(|e| e.to_string())?;
    if !below_equator_proj.fallback_used {
        return Err("7.1.4 负仰角越界应当触发边缘投影回退".to_string());
    }
    assert_approx(
        below_equator_proj.power_sum(),
        1.0,
        1e-11,
        "7.1.4 边缘投影回退恒功率",
    )?;
    Ok(())
}

#[test]
fn vbap_3d_custom_single_triplet_front_array() -> Result<(), String> {
    let speakers = vec![
        SpeakerSpec::new(10, "FL", 30.0, 0.0).map_err(|e| e.to_string())?,
        SpeakerSpec::new(20, "FR", -30.0, 0.0).map_err(|e| e.to_string())?,
        SpeakerSpec::new(30, "TC", 0.0, 45.0).map_err(|e| e.to_string())?,
    ];
    let layout = SpeakerLayout::new(speakers).map_err(|e| e.to_string())?;
    let panner = Vbap3dPanner::from_layout(&layout).map_err(|e| e.to_string())?;
    if panner.triplets().len() != 1 {
        return Err(format!(
            "三只非共面扬声器应生成 1 个三元组，实际为 {}",
            panner.triplets().len()
        ));
    }
    let interior = panner
        .pan_direction(
            SphericalDirection::new(0.0, 15.0).map_err(|e| e.to_string())?,
            ElevationFallbackMode::ClampToElevationBounds,
        )
        .map_err(|e| e.to_string())?;
    if interior.fallback_used || interior.active_count() != 3 {
        return Err("自定义三元组内部声源应无回退且激活全部三只扬声器".to_string());
    }
    assert_approx(interior.power_sum(), 1.0, 1e-11, "自定义三元组恒功率")?;
    assert_approx(
        interior.gain_for(10),
        interior.gain_for(20),
        1e-9,
        "对称声源左右增益相等",
    )?;
    Ok(())
}

#[test]
fn mdap_2d_and_3d_spread_broadening_and_power_conservation() -> Result<(), String> {
    let surround71 =
        SpeakerLayout::from_preset(SpeakerLayoutPreset::Surround71).map_err(|e| e.to_string())?;
    let panner2d = Vbap2dPanner::from_layout(&surround71).map_err(|e| e.to_string())?;
    let target_dir = SphericalDirection::new(0.0, 0.0).map_err(|e| e.to_string())?;

    let zero_spread = panner2d
        .pan_mdap(
            target_dir,
            MdapConfig::new(0.0, 8, 1).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
    let mid_spread = panner2d
        .pan_mdap(
            target_dir,
            MdapConfig::new(0.45, 12, 1).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
    let full_spread = panner2d
        .pan_mdap(
            target_dir,
            MdapConfig::new(1.0, 16, 1).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;

    assert_approx(
        zero_spread.gains.power_sum(),
        1.0,
        1e-11,
        "2D MDAP 零扩散恒功率",
    )?;
    assert_approx(
        mid_spread.gains.power_sum(),
        1.0,
        1e-11,
        "2D MDAP 中等扩散恒功率",
    )?;
    assert_approx(
        full_spread.gains.power_sum(),
        1.0,
        1e-11,
        "2D MDAP 全扩散恒功率",
    )?;

    if zero_spread.virtual_directions.len() != 1 {
        return Err("零扩散应仅生成 1 个中心虚拟点".to_string());
    }
    if full_spread.virtual_directions.len() != 16 {
        return Err("全扩散虚拟点数量与配置不符".to_string());
    }
    if !(zero_spread.gains.participation_ratio() < mid_spread.gains.participation_ratio()
        && mid_spread.gains.participation_ratio() < full_spread.gains.participation_ratio())
    {
        return Err(format!(
            "2D MDAP 参与度未随扩散度单调递增：{:.3} -> {:.3} -> {:.3}",
            zero_spread.gains.participation_ratio(),
            mid_spread.gains.participation_ratio(),
            full_spread.gains.participation_ratio()
        ));
    }

    let oct =
        SpeakerLayout::from_preset(SpeakerLayoutPreset::Octahedron3D).map_err(|e| e.to_string())?;
    let panner3d = Vbap3dPanner::from_layout(&oct).map_err(|e| e.to_string())?;

    let mdap3d_zero = panner3d
        .pan_mdap(
            target_dir,
            MdapConfig::new(0.0, 8, 2).map_err(|e| e.to_string())?,
            ElevationFallbackMode::ClampToElevationBounds,
        )
        .map_err(|e| e.to_string())?;
    let mdap3d_half = panner3d
        .pan_mdap(
            target_dir,
            MdapConfig::new(0.5, 8, 2).map_err(|e| e.to_string())?,
            ElevationFallbackMode::ClampToElevationBounds,
        )
        .map_err(|e| e.to_string())?;
    let mdap3d_full = panner3d
        .pan_mdap(
            target_dir,
            MdapConfig::new(1.0, 8, 2).map_err(|e| e.to_string())?,
            ElevationFallbackMode::ClampToElevationBounds,
        )
        .map_err(|e| e.to_string())?;

    assert_approx(
        mdap3d_zero.gains.power_sum(),
        1.0,
        1e-11,
        "3D MDAP 零扩散恒功率",
    )?;
    assert_approx(
        mdap3d_half.gains.power_sum(),
        1.0,
        1e-11,
        "3D MDAP 半扩散恒功率",
    )?;
    assert_approx(
        mdap3d_full.gains.power_sum(),
        1.0,
        1e-11,
        "3D MDAP 全扩散恒功率",
    )?;

    if mdap3d_half.virtual_directions.len() != 17 {
        return Err(format!(
            "3D MDAP 虚拟点数量应为 17，实际为 {}",
            mdap3d_half.virtual_directions.len()
        ));
    }
    if !(mdap3d_zero.gains.participation_ratio() < mdap3d_half.gains.participation_ratio()
        && mdap3d_half.gains.participation_ratio() < mdap3d_full.gains.participation_ratio())
    {
        return Err(format!(
            "3D MDAP 参与度未随扩散度单调递增：{:.3} -> {:.3} -> {:.3}",
            mdap3d_zero.gains.participation_ratio(),
            mdap3d_half.gains.participation_ratio(),
            mdap3d_full.gains.participation_ratio()
        ));
    }
    Ok(())
}
