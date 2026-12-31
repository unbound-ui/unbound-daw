use super::{
    AERO_ARRAY_MODEL_EXTRA_KEY, AERO_ARRAY_SCHEMA_VERSION, AcousticScanPoint, AeroArrayModelError,
    AeroMicElement, AeroWindtunnelArrayModel, MAX_AERO_MIC_CHANNELS, MAX_SCAN_GRID_POINTS,
    compute_convected_propagation_delay_s, fnv1a_64, ideal_air_sound_speed_m_s,
    solve_convected_steering_table,
};
use std::fs;
use std::path::Path;

fn is_ident_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn contains_standalone_word(haystack: &str, needle: &str) -> bool {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.is_empty() || h.len() < n.len() {
        return false;
    }
    let mut i = 0usize;
    while i + n.len() <= h.len() {
        if &h[i..i + n.len()] == n {
            let left_ok = i == 0 || !is_ident_char(h[i - 1]);
            let right_ok = i + n.len() == h.len() || !is_ident_char(h[i + n.len()]);
            if left_ok && right_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

#[test]
fn ideal_sound_speed_and_convected_delay() {
    let speed_res = ideal_air_sound_speed_m_s(293.15);
    assert!(speed_res.is_ok());
    let Ok(speed) = speed_res else {
        return;
    };
    assert!((speed - 343.24).abs() <= 0.05);

    let source = [0.2, -0.3, 1.5];
    let mic = [-0.4, 0.5, 0.0];
    let delay_res = compute_convected_propagation_delay_s(source, mic, 0.0, speed);
    assert!(delay_res.is_ok());
    let Ok((tau, atten)) = delay_res else {
        return;
    };
    let dx = mic[0] - source[0];
    let dy = mic[1] - source[1];
    let dz = mic[2] - source[2];
    let euclidean = (dx * dx + dy * dy + dz * dz).sqrt();
    let expected_tau = euclidean / speed;
    assert!((tau - expected_tau).abs() <= 1.0e-9);
    assert!((atten - 1.0 / euclidean).abs() <= 1.0e-9);

    assert_eq!(
        ideal_air_sound_speed_m_s(179.9),
        Err(AeroArrayModelError::InvalidFlowOrGeometry)
    );
    assert_eq!(
        ideal_air_sound_speed_m_s(380.1),
        Err(AeroArrayModelError::InvalidFlowOrGeometry)
    );
    assert_eq!(
        compute_convected_propagation_delay_s(source, source, 0.0, speed),
        Err(AeroArrayModelError::InvalidFlowOrGeometry)
    );
}

#[test]
fn mach_asymmetry_upstream_downstream() {
    let speed_res = ideal_air_sound_speed_m_s(293.15);
    assert!(speed_res.is_ok());
    let Ok(speed) = speed_res else {
        return;
    };
    let mach = 0.3;
    let dist = 2.0;
    let source = [0.0, 0.0, 0.0];
    let downstream_mic = [dist, 0.0, 0.0];
    let upstream_mic = [-dist, 0.0, 0.0];

    let down_res = compute_convected_propagation_delay_s(source, downstream_mic, mach, speed);
    let up_res = compute_convected_propagation_delay_s(source, upstream_mic, mach, speed);
    assert!(down_res.is_ok());
    assert!(up_res.is_ok());
    let (Ok((tau_down, atten_down)), Ok((tau_up, atten_up))) = (down_res, up_res) else {
        return;
    };

    let expected_down = dist / (speed * (1.0 + mach));
    let expected_up = dist / (speed * (1.0 - mach));
    assert!((tau_down - expected_down).abs() <= 1.0e-12);
    assert!((tau_up - expected_up).abs() <= 1.0e-12);
    assert!(tau_up > tau_down);
    let expected_diff = 2.0 * mach * dist / (speed * (1.0 - mach * mach));
    assert!(((tau_up - tau_down) - expected_diff).abs() <= 1.0e-12);
    assert!((atten_down - 1.0 / dist).abs() <= 1.0e-12);
    assert!((atten_up - 1.0 / dist).abs() <= 1.0e-12);

    let mut model = AeroWindtunnelArrayModel::default_underbrink_16ch();
    model.flow.mach_number = mach;
    model.disabled_channels.insert(3);
    if let Some(mic) = model.elements.get_mut(&7) {
        mic.enabled = false;
    }
    let target = AcousticScanPoint {
        point_id: 1,
        target_x_m: 0.0,
        target_y_m: 0.0,
        target_z_m: 1.5,
    };
    let steering_res = solve_convected_steering_table(&model, target);
    assert!(steering_res.is_ok());
    let Ok(steering) = steering_res else {
        return;
    };
    assert_eq!(steering.point_id, 1);
    assert!((steering.beta_squared - (1.0 - mach * mach)).abs() <= 1.0e-12);
    assert_eq!(steering.channel_delays_s.len(), 14);
    assert!(!steering.channel_delays_s.contains_key(&3));
    assert!(!steering.channel_delays_s.contains_key(&7));
    assert!(
        steering
            .channel_delays_s
            .values()
            .any(|&delay| delay <= 1.0e-12)
    );
    assert!(
        steering
            .channel_delays_s
            .values()
            .all(|&delay| delay.is_finite() && delay >= 0.0)
    );
    assert!(
        steering
            .propagation_atten_factors
            .values()
            .all(|&factor| factor.is_finite() && factor > 0.0)
    );
}

#[test]
fn invalid_mach_and_mic_capacity_errors() {
    let mut empty_name = AeroWindtunnelArrayModel::default_underbrink_16ch();
    empty_name.campaign_name_zh = String::from("   ");
    assert_eq!(
        empty_name.validate(),
        Err(AeroArrayModelError::EmptyCampaignName)
    );

    let mut high_mach = AeroWindtunnelArrayModel::default_underbrink_16ch();
    high_mach.flow.mach_number = 0.85;
    assert_eq!(
        high_mach.validate(),
        Err(AeroArrayModelError::InvalidMachNumber)
    );

    let mut neg_mach = AeroWindtunnelArrayModel::default_underbrink_16ch();
    neg_mach.flow.mach_number = -0.05;
    assert_eq!(
        neg_mach.validate(),
        Err(AeroArrayModelError::InvalidMachNumber)
    );

    let mut nan_mach = AeroWindtunnelArrayModel::default_underbrink_16ch();
    nan_mach.flow.mach_number = f64::NAN;
    assert_eq!(
        nan_mach.validate(),
        Err(AeroArrayModelError::InvalidMachNumber)
    );

    assert_eq!(
        compute_convected_propagation_delay_s([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 0.85, 343.0),
        Err(AeroArrayModelError::InvalidMachNumber)
    );

    let mut too_many_mics = AeroWindtunnelArrayModel::default_underbrink_16ch();
    for idx in 16..=(MAX_AERO_MIC_CHANNELS as u16) {
        too_many_mics.elements.insert(
            idx,
            AeroMicElement {
                channel_id: idx,
                pos_x_m: f64::from(idx) * 0.01,
                pos_y_m: 0.0,
                pos_z_m: 0.0,
                sensitivity_mv_per_pa: 12.5,
                shading_weight: 0.01,
                enabled: true,
            },
        );
    }
    assert_eq!(
        too_many_mics.validate(),
        Err(AeroArrayModelError::MicCapacityExceeded)
    );

    let mut too_few_active = AeroWindtunnelArrayModel::default_underbrink_16ch();
    for idx in 3..16_u16 {
        too_few_active.disabled_channels.insert(idx);
    }
    assert_eq!(
        too_few_active.validate(),
        Err(AeroArrayModelError::InsufficientActiveMics)
    );

    let mut too_many_points = AeroWindtunnelArrayModel::default_underbrink_16ch();
    for idx in 0..=(MAX_SCAN_GRID_POINTS as u16) {
        too_many_points.scan_points.push(AcousticScanPoint {
            point_id: idx,
            target_x_m: 0.0,
            target_y_m: 0.0,
            target_z_m: 1.5,
        });
    }
    assert_eq!(
        too_many_points.validate(),
        Err(AeroArrayModelError::ScanGridCapacityExceeded)
    );

    let mut bad_pressure = AeroWindtunnelArrayModel::default_underbrink_16ch();
    bad_pressure.flow.static_pressure_pa = 0.0;
    assert_eq!(
        bad_pressure.validate(),
        Err(AeroArrayModelError::InvalidFlowOrGeometry)
    );
}

#[test]
fn fnv1a_64_extra_fields_roundtrip_and_tamper() {
    assert_eq!(AERO_ARRAY_MODEL_EXTRA_KEY, "aero_windtunnel_array_model_v1");
    assert_eq!(AERO_ARRAY_SCHEMA_VERSION, 1);
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    assert_ne!(fnv1a_64(b"aero-a"), fnv1a_64(b"aero-b"));

    let mut model = AeroWindtunnelArrayModel::default_underbrink_16ch();
    model.scan_points.push(AcousticScanPoint {
        point_id: 10,
        target_x_m: 0.1,
        target_y_m: -0.2,
        target_z_m: 1.4,
    });
    let digest_res = model.recompute_checksum();
    assert!(digest_res.is_ok());
    let Ok(digest) = digest_res else {
        return;
    };
    assert_eq!(model.checksum_fnv1a_64, digest);
    assert!(model.verify_checksum().is_ok());

    let encoded_res = model.to_extra_field_json();
    assert!(encoded_res.is_ok());
    let Ok(encoded) = encoded_res else {
        return;
    };

    let decoded_res = AeroWindtunnelArrayModel::from_extra_field_json(&encoded);
    assert!(decoded_res.is_ok(), "{decoded_res:?}");
    if let Ok(decoded) = decoded_res {
        assert_eq!(decoded, model);
    }

    let tampered = encoded.replacen("0.2", "0.3", 1);
    assert_ne!(tampered, encoded);
    let tamper_res = AeroWindtunnelArrayModel::from_extra_field_json(&tampered);
    assert!(matches!(
        tamper_res,
        Err(AeroArrayModelError::ChecksumMismatch { .. })
    ));
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("aero_windtunnel_array_model");
    let entries_res = fs::read_dir(&dir);
    assert!(entries_res.is_ok());
    let Ok(entries) = entries_res else {
        return;
    };

    let line_comment = ["/", "/"].concat();
    let block_open = ["/", "*"].concat();
    let block_close = ["*", "/"].concat();
    let banned_tokens = [
        line_comment,
        block_open,
        block_close,
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["un", "wrap("].concat(),
        ["ex", "pect("].concat(),
        ["pan", "ic!"].concat(),
        ["to", "do!"].concat(),
        ["unimple", "mented!"].concat(),
        ["Draw2dColor", "::Rgba"].concat(),
    ];
    let banned_word = ["g", "en"].concat();

    let mut checked_files = 0usize;
    for entry_res in entries {
        assert!(entry_res.is_ok());
        let Ok(entry) = entry_res else {
            continue;
        };
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let content_res = fs::read_to_string(&path);
        assert!(content_res.is_ok());
        let Ok(content) = content_res else {
            continue;
        };
        for token in &banned_tokens {
            assert!(
                !content.contains(token.as_str()),
                "文件 {} 命中禁用标记 {}",
                path.display(),
                token
            );
        }
        assert!(
            !contains_standalone_word(&content, &banned_word),
            "文件 {} 命中保留字标识符 {}",
            path.display(),
            banned_word
        );
        checked_files += 1;
    }
    assert_eq!(checked_files, 5);
}
