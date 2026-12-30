use std::collections::BTreeSet;

use super::{
    AcousticPlacementSpec, DECAY_SPECTRUM_BANDS, DEFAULT_BLOCK_SIZE, DEFAULT_FFT_SIZE,
    EarlyReflectionSpec, FdnTailSpec, RoomGeometrySpec, SPEED_OF_SOUND_M_S, WallMaterialSpec,
    compute_decay_spectrum_slices, prepare_uniform_partitions, shape_and_trim_ir,
    synthesize_spatial_ir, trace_image_source_rays,
};

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("spatial_room_ir_synthesizer");
    let entries = std::fs::read_dir(&module_dir);
    assert!(entries.is_ok());
    let Ok(entries) = entries else {
        return;
    };

    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let kw_u = concat!("un", "safe");
    let kw_e = concat!("ex", "tern");
    let kw_hm = concat!("Hash", "Map");
    let kw_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let macro_p = concat!("pa", "nic!");
    let macro_t = concat!("to", "do!");
    let macro_ui = concat!("unimple", "mented!");

    let mut checked = BTreeSet::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        checked.insert(name.to_owned());
        let is_tests = name == "tests.rs";
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        assert!(!content.contains(slash_slash), "line comment in {:?}", path);
        assert!(!content.contains(slash_star), "block comment in {:?}", path);
        assert!(!content.contains(kw_u), "forbidden kw_u in {:?}", path);
        assert!(!content.contains(kw_e), "forbidden kw_e in {:?}", path);
        assert!(!content.contains(kw_hm), "forbidden kw_hm in {:?}", path);
        assert!(!content.contains(kw_hs), "forbidden kw_hs in {:?}", path);
        if !is_tests {
            assert!(
                !content.contains(call_uw),
                "forbidden call_uw in {:?}",
                path
            );
            assert!(
                !content.contains(call_ex),
                "forbidden call_ex in {:?}",
                path
            );
            assert!(
                !content.contains(macro_p),
                "forbidden macro_p in {:?}",
                path
            );
            assert!(
                !content.contains(macro_t),
                "forbidden macro_t in {:?}",
                path
            );
            assert!(
                !content.contains(macro_ui),
                "forbidden macro_ui in {:?}",
                path
            );
        }
    }

    assert!(checked.len() >= 8);
}

#[test]
fn deterministic_ir_synthesis_exact_match() {
    let room = RoomGeometrySpec::default();
    let placement = AcousticPlacementSpec::default();
    let early = EarlyReflectionSpec::default();

    let first = synthesize_spatial_ir(&room, &placement, &early, 48_000, 0xDEAD_BEEF_CAFE_1234);
    let second = synthesize_spatial_ir(&room, &placement, &early, 48_000, 0xDEAD_BEEF_CAFE_1234);
    assert!(first.is_ok());
    assert!(second.is_ok());
    let (Ok(a), Ok(b)) = (first, second) else {
        return;
    };

    assert_eq!(a.frame_count, b.frame_count);
    assert_eq!(a.direct_delay_frames, b.direct_delay_frames);
    assert_eq!(a.rays, b.rays);

    let mut max_abs_diff = 0.0_f32;
    for i in 0..a.frame_count {
        max_abs_diff = max_abs_diff
            .max((a.left[i] - b.left[i]).abs())
            .max((a.right[i] - b.right[i]).abs());
    }
    assert_eq!(max_abs_diff, 0.0);
}

#[test]
fn direct_delay_and_room_scaling_physics() {
    let room_small = RoomGeometrySpec {
        length_m: 10.0,
        width_m: 8.0,
        height_m: 4.0,
        wall_splay_deg: 0.0,
        wall_materials: [WallMaterialSpec::default(); 6],
    };
    let placement_small = AcousticPlacementSpec {
        source_pos_m: [7.0, 4.0, 1.5],
        listener_pos_m: [3.0, 4.0, 1.5],
        listener_yaw_deg: 0.0,
        ear_spacing_m: 0.175,
        binaural_mode: false,
    };
    let early = EarlyReflectionSpec {
        max_order: 2,
        early_window_ms: 200.0,
        pre_delay_ms: 0.0,
        air_absorption_scale: 1.0,
        early_level_db: 0.0,
    };

    let sample_rate = 48_000u32;
    let synth_small = synthesize_spatial_ir(&room_small, &placement_small, &early, sample_rate, 42);
    assert!(synth_small.is_ok());
    let Ok(ir_small) = synth_small else {
        return;
    };

    let expected_direct_frames = (4.0 / SPEED_OF_SOUND_M_S) * f64::from(sample_rate);
    assert!((ir_small.direct_delay_frames as f64 - expected_direct_frames).abs() <= 1.0);

    let peak_idx = ir_small
        .left
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
        .map(|(idx, _)| idx)
        .unwrap_or(0);
    assert!((peak_idx as f64 - expected_direct_frames).abs() <= 1.0);

    let room_large = RoomGeometrySpec {
        length_m: room_small.length_m * 2.0,
        width_m: room_small.width_m * 2.0,
        height_m: room_small.height_m * 2.0,
        wall_splay_deg: 0.0,
        wall_materials: [WallMaterialSpec::default(); 6],
    };
    let placement_large = AcousticPlacementSpec {
        source_pos_m: [
            placement_small.source_pos_m[0] * 2.0,
            placement_small.source_pos_m[1] * 2.0,
            placement_small.source_pos_m[2] * 2.0,
        ],
        listener_pos_m: [
            placement_small.listener_pos_m[0] * 2.0,
            placement_small.listener_pos_m[1] * 2.0,
            placement_small.listener_pos_m[2] * 2.0,
        ],
        listener_yaw_deg: 0.0,
        ear_spacing_m: 0.175,
        binaural_mode: false,
    };

    let rays_small = trace_image_source_rays(&room_small, &placement_small, &early);
    let rays_large = trace_image_source_rays(&room_large, &placement_large, &early);
    assert!(rays_small.is_ok());
    assert!(rays_large.is_ok());
    let (Ok(rs), Ok(rl)) = (rays_small, rays_large) else {
        return;
    };

    let first_order_small: Vec<f64> = rs
        .iter()
        .filter(|r| r.order == 1)
        .map(|r| r.delay_ms)
        .collect();
    let first_order_large: Vec<f64> = rl
        .iter()
        .filter(|r| r.order == 1)
        .map(|r| r.delay_ms)
        .collect();
    assert_eq!(first_order_small.len(), 6);
    assert_eq!(first_order_large.len(), 6);
    for (s_ms, l_ms) in first_order_small.iter().zip(first_order_large.iter()) {
        assert!(*l_ms > *s_ms * 1.9);
    }
}

#[test]
fn wall_absorption_monotonic_energy_decay() {
    let placement = AcousticPlacementSpec::default();
    let early = EarlyReflectionSpec {
        max_order: 3,
        early_window_ms: 180.0,
        pre_delay_ms: 0.0,
        air_absorption_scale: 1.0,
        early_level_db: 0.0,
    };

    let levels = [0.10, 0.45, 0.85];
    let mut energies = Vec::with_capacity(levels.len());
    for &alpha in &levels {
        let mat = WallMaterialSpec {
            absorption_bands: [alpha, alpha, alpha, alpha],
            scattering: 0.2,
        };
        let room = RoomGeometrySpec {
            wall_materials: [mat; 6],
            ..RoomGeometrySpec::default()
        };
        let res = synthesize_spatial_ir(&room, &placement, &early, 48_000, 100);
        assert!(res.is_ok());
        let Ok(ir) = res else {
            return;
        };
        let start = (ir.direct_delay_frames + 12).min(ir.frame_count);
        let refl_energy: f64 = ir.left[start..]
            .iter()
            .zip(ir.right[start..].iter())
            .map(|(&l, &r)| f64::from(l) * f64::from(l) + f64::from(r) * f64::from(r))
            .sum();
        energies.push(refl_energy);
    }

    assert!(energies[0] > energies[1]);
    assert!(energies[1] > energies[2]);
}

#[test]
fn binaural_right_source_itd_ild_cues() {
    let room = RoomGeometrySpec {
        length_m: 14.0,
        width_m: 14.0,
        height_m: 6.0,
        wall_splay_deg: 0.0,
        wall_materials: [WallMaterialSpec::default(); 6],
    };
    let placement = AcousticPlacementSpec {
        source_pos_m: [7.0, 9.0, 1.5],
        listener_pos_m: [7.0, 7.0, 1.5],
        listener_yaw_deg: 0.0,
        ear_spacing_m: 0.175,
        binaural_mode: true,
    };
    let early = EarlyReflectionSpec {
        max_order: 2,
        early_window_ms: 120.0,
        pre_delay_ms: 0.0,
        air_absorption_scale: 1.0,
        early_level_db: 0.0,
    };

    let res = synthesize_spatial_ir(&room, &placement, &early, 48_000, 7);
    assert!(res.is_ok());
    let Ok(ir) = res else {
        return;
    };

    let direct_ray = ir.rays.iter().find(|r| r.order == 0);
    assert!(direct_ray.is_some());
    if let Some(ray) = direct_ray {
        assert!((ray.azimuth_deg - 90.0).abs() < 1.0);
    }

    let search_end = (ir.direct_delay_frames + 48).min(ir.frame_count);
    let left_peak = ir.left[..search_end]
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
        .unwrap_or((0, &0.0));
    let right_peak = ir.right[..search_end]
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
        .unwrap_or((0, &0.0));

    assert!(right_peak.0 < left_peak.0);
    assert!(right_peak.1.abs() > left_peak.1.abs());
}

#[test]
fn shape_trim_and_uniform_partition_prep() {
    let room = RoomGeometrySpec::default();
    let placement = AcousticPlacementSpec::default();
    let early = EarlyReflectionSpec::default();

    let raw_res = synthesize_spatial_ir(&room, &placement, &early, 48_000, 99);
    assert!(raw_res.is_ok());
    let Ok(raw) = raw_res else {
        return;
    };

    let shaped_res = shape_and_trim_ir(&raw, 1.5, 8.0, 90.0);
    assert!(shaped_res.is_ok());
    let Ok(shaped) = shaped_res else {
        return;
    };

    let max_expected_frames = ((90.0 / 1000.0) * 48_000.0_f64).round() as usize;
    assert!(shaped.frame_count <= max_expected_frames);
    assert!(shaped.frame_count > 0);
    assert!(shaped.left.iter().all(|v| v.is_finite()));
    assert!(shaped.right.iter().all(|v| v.is_finite()));

    let part_res = prepare_uniform_partitions(&shaped, DEFAULT_BLOCK_SIZE);
    assert!(part_res.is_ok());
    let Ok(parts) = part_res else {
        return;
    };

    assert_eq!(parts.block_size, DEFAULT_BLOCK_SIZE);
    assert_eq!(parts.fft_size, DEFAULT_FFT_SIZE);
    let expected_len = parts.partition_count * (parts.fft_size / 2 + 1);
    assert_eq!(parts.bins_l_re.len(), expected_len);
    assert_eq!(parts.bins_l_im.len(), expected_len);
    assert_eq!(parts.bins_r_re.len(), expected_len);
    assert_eq!(parts.bins_r_im.len(), expected_len);
    assert!(parts.bins_l_re.iter().all(|v| v.is_finite()));
    assert!(parts.bins_l_im.iter().all(|v| v.is_finite()));
    assert!(parts.bins_r_re.iter().all(|v| v.is_finite()));
    assert!(parts.bins_r_im.iter().all(|v| v.is_finite()));

    let first_block_end = DEFAULT_BLOCK_SIZE.min(shaped.frame_count);
    let dc_l_expected: f32 = shaped.left[..first_block_end].iter().sum();
    assert!((parts.bins_l_re[0] - dc_l_expected).abs() < 1e-4);
}

#[test]
fn decay_spectrum_slices_monotonic_and_bounded() {
    let room = RoomGeometrySpec::default();
    let placement = AcousticPlacementSpec::default();
    let early = EarlyReflectionSpec::default();
    let tail = FdnTailSpec::default();

    let ir_res = synthesize_spatial_ir(&room, &placement, &early, 48_000, 123);
    assert!(ir_res.is_ok());
    let Ok(ir) = ir_res else {
        return;
    };

    let slices = compute_decay_spectrum_slices(&ir, &tail, 16);
    assert_eq!(slices.len(), 16);

    for i in 1..slices.len() {
        assert!(slices[i].time_ms > slices[i - 1].time_ms);
    }
    for slice in &slices {
        assert!(slice.time_ms.is_finite());
        assert_eq!(slice.band_db.len(), DECAY_SPECTRUM_BANDS);
        for &db in &slice.band_db {
            assert!(db.is_finite());
            assert!((-120.0..=6.0).contains(&db));
        }
    }

    let early_mean: f32 = slices[0].band_db.iter().sum::<f32>() / (DECAY_SPECTRUM_BANDS as f32);
    let late_mean: f32 = slices[15].band_db.iter().sum::<f32>() / (DECAY_SPECTRUM_BANDS as f32);
    assert!(late_mean < early_mean);
}
