use super::{
    AudioPortMatrix, BindingResolutionKind, BusLayout, ChannelRole, PORT_MATRIX_SCHEMA_VERSION_V1,
    PhysicalPort, PortDirection, PortMatrixError, apply_persisted_renames, clear_port_rename,
    compute_matrix_digest_hex, decode_and_verify_envelope, encode_envelope, matrix_canonical_json,
    pair_bus_sequentially, recover_missing_device, rename_port, resolve_matrix, sha256_hex,
    validate_matrix,
};

fn check(cond: bool, msg: &str) -> Result<(), String> {
    if cond { Ok(()) } else { Err(msg.to_string()) }
}

fn check_eq<T: PartialEq + std::fmt::Debug>(left: T, right: T, label: &str) -> Result<(), String> {
    if left == right {
        Ok(())
    } else {
        Err(format!("{label}: 期望 {right:?}，实际 {left:?}"))
    }
}

fn make_port(
    device_id: &str,
    fp: &str,
    direction: PortDirection,
    index: u32,
    hw_name: &str,
    sample_rate_hz: u32,
    is_available: bool,
) -> PhysicalPort {
    PhysicalPort {
        device_id: device_id.to_string(),
        device_fingerprint: fp.to_string(),
        direction,
        hardware_index: index,
        hardware_name: hw_name.to_string(),
        custom_label: None,
        sample_rate_hz,
        is_available,
    }
}

fn make_studio_inventory() -> Vec<PhysicalPort> {
    let mut ports = Vec::new();
    for i in 0..4u32 {
        ports.push(make_port(
            "dev-main",
            "fp-main-usb-01",
            PortDirection::Input,
            i,
            &format!("Input {}", i + 1),
            48000,
            true,
        ));
    }
    for i in 0..16u32 {
        ports.push(make_port(
            "dev-main",
            "fp-main-usb-01",
            PortDirection::Output,
            i,
            &format!("Output {}", i + 1),
            48000,
            true,
        ));
    }
    ports
}

fn build_sample_matrix() -> Result<AudioPortMatrix, String> {
    let ports = make_studio_inventory();
    let mono_in = pair_bus_sequentially(
        "in-vocal",
        "人声话筒",
        PortDirection::Input,
        BusLayout::Mono,
        &ports,
        0,
        "dev-main",
    )
    .map_err(|e| e.to_string())?;
    let stereo_out = pair_bus_sequentially(
        "out-main",
        "主立体声输出",
        PortDirection::Output,
        BusLayout::Stereo,
        &ports,
        0,
        "dev-main",
    )
    .map_err(|e| e.to_string())?;
    let surround_51 = pair_bus_sequentially(
        "out-51",
        "5.1 环绕总线",
        PortDirection::Output,
        BusLayout::Surround51,
        &ports,
        2,
        "dev-main",
    )
    .map_err(|e| e.to_string())?;
    let atmos_714 = pair_bus_sequentially(
        "out-714",
        "7.1.4 全景声监听",
        PortDirection::Output,
        BusLayout::Atmos714,
        &ports,
        0,
        "dev-main",
    )
    .map_err(|e| e.to_string())?;

    let mut inactive_atmos = atmos_714;
    inactive_atmos.is_active = false;

    Ok(AudioPortMatrix {
        profile_name: "棚内主控配置".to_string(),
        sample_rate_hz: 48000,
        auto_fallback: true,
        ports,
        buses: vec![mono_in, stereo_out, surround_51, inactive_atmos],
        renames: Vec::new(),
    })
}

#[test]
fn pairing_layouts_mono_stereo_51_714() -> Result<(), String> {
    let ports = make_studio_inventory();

    let mono = pair_bus_sequentially(
        "b-mono",
        "单声道",
        PortDirection::Input,
        BusLayout::Mono,
        &ports,
        0,
        "dev-main",
    )
    .map_err(|e| e.to_string())?;
    check_eq(mono.bindings.len(), 1, "单声道通道数")?;
    check_eq(mono.bindings[0].role, ChannelRole::Mono, "单声道角色")?;

    let stereo = pair_bus_sequentially(
        "b-stereo",
        "立体声",
        PortDirection::Output,
        BusLayout::Stereo,
        &ports,
        0,
        "dev-main",
    )
    .map_err(|e| e.to_string())?;
    check_eq(stereo.bindings.len(), 2, "立体声通道数")?;
    check_eq(stereo.bindings[0].role, ChannelRole::Left, "左声道")?;
    check_eq(stereo.bindings[1].role, ChannelRole::Right, "右声道")?;

    let s51 = pair_bus_sequentially(
        "b-51",
        "5.1 输出",
        PortDirection::Output,
        BusLayout::Surround51,
        &ports,
        2,
        "dev-main",
    )
    .map_err(|e| e.to_string())?;
    check_eq(s51.bindings.len(), 6, "5.1 通道数")?;
    check_eq(s51.bindings[2].role, ChannelRole::Center, "中置声道")?;
    check_eq(s51.bindings[3].role, ChannelRole::Lfe, "低频效果声道")?;

    let a714 = pair_bus_sequentially(
        "b-714",
        "7.1.4 输出",
        PortDirection::Output,
        BusLayout::Atmos714,
        &ports,
        4,
        "dev-main",
    )
    .map_err(|e| e.to_string())?;
    check_eq(a714.bindings.len(), 12, "7.1.4 通道数")?;
    check_eq(a714.bindings[8].role, ChannelRole::TopFrontLeft, "顶前左")?;
    check_eq(a714.bindings[11].role, ChannelRole::TopRearRight, "顶后右")?;

    let missing_err = pair_bus_sequentially(
        "b-overflow",
        "超范围",
        PortDirection::Output,
        BusLayout::Atmos714,
        &ports,
        10,
        "dev-main",
    );
    check(
        matches!(missing_err, Err(PortMatrixError::PortNotFound { .. })),
        "超出物理通道数应返回 PortNotFound",
    )
}

#[test]
fn validation_rejects_conflicts_and_mismatches() -> Result<(), String> {
    let mut matrix = build_sample_matrix()?;
    validate_matrix(&matrix).map_err(|e| e.to_string())?;

    if let Some(bus) = matrix.buses.get_mut(3) {
        bus.is_active = true;
    }
    let dup_claim = validate_matrix(&matrix);
    check(
        matches!(
            dup_claim,
            Err(PortMatrixError::DuplicatePhysicalPortClaim { .. })
        ),
        "重复占用物理端口应失败",
    )?;
    if let Some(bus) = matrix.buses.get_mut(3) {
        bus.is_active = false;
    }

    let mut dup_bus = matrix.buses[0].clone();
    dup_bus.bindings[0].port = None;
    matrix.buses.push(dup_bus);
    let dup_id_res = validate_matrix(&matrix);
    check(
        matches!(dup_id_res, Err(PortMatrixError::DuplicateBusId { .. })),
        "重复总线标识应失败",
    )?;
    matrix.buses.pop();

    if let Some(sel) = matrix.buses[0].bindings[0].port.as_mut() {
        sel.direction = PortDirection::Output;
    }
    let dir_res = validate_matrix(&matrix);
    check(
        matches!(dir_res, Err(PortMatrixError::PortDirectionMismatch { .. })),
        "方向不匹配应失败",
    )?;
    if let Some(sel) = matrix.buses[0].bindings[0].port.as_mut() {
        sel.direction = PortDirection::Input;
    }

    matrix.buses[1].bindings.swap(0, 1);
    let role_res = validate_matrix(&matrix);
    check(
        matches!(role_res, Err(PortMatrixError::LayoutRoleMismatch { .. })),
        "声道角色顺序错误应失败",
    )?;
    matrix.buses[1].bindings.swap(0, 1);

    matrix.buses[1].bindings.pop();
    let count_res = validate_matrix(&matrix);
    check(
        matches!(
            count_res,
            Err(PortMatrixError::InvalidLayoutBindingCount { .. })
        ),
        "通道数不匹配应失败",
    )?;

    let mut bad_rate = build_sample_matrix()?;
    bad_rate.sample_rate_hz = 0;
    check(
        matches!(
            validate_matrix(&bad_rate),
            Err(PortMatrixError::InvalidSampleRate { .. })
        ),
        "零采样率应失败",
    )?;

    let mut ctrl_name = build_sample_matrix()?;
    ctrl_name.profile_name = "bad\nname".to_string();
    check(
        matches!(
            validate_matrix(&ctrl_name),
            Err(PortMatrixError::InvalidControlCharacter { .. })
        ),
        "控制字符应被拒绝",
    )
}

#[test]
fn rename_persistence_and_reindex_restore() -> Result<(), String> {
    let mut matrix = build_sample_matrix()?;
    rename_port(
        &mut matrix,
        "dev-main",
        PortDirection::Output,
        0,
        "主监听 L",
        1,
    )
    .map_err(|e| e.to_string())?;
    rename_port(
        &mut matrix,
        "dev-main",
        PortDirection::Output,
        1,
        "主监听 R",
        2,
    )
    .map_err(|e| e.to_string())?;
    check_eq(matrix.renames.len(), 2, "重命名记录数量")?;

    let mut reordered_inventory = vec![
        make_port(
            "dev-main",
            "fp-main-usb-01",
            PortDirection::Output,
            10,
            "Output 1",
            48000,
            true,
        ),
        make_port(
            "dev-main",
            "fp-main-usb-01",
            PortDirection::Output,
            1,
            "Output 2",
            48000,
            true,
        ),
    ];

    let restored = apply_persisted_renames(&mut reordered_inventory, &matrix.renames);
    check_eq(restored, 2, "重命名恢复数量")?;
    check_eq(
        reordered_inventory[0].effective_name(),
        "主监听 L",
        "按硬件名称恢复重命名",
    )?;
    check_eq(
        reordered_inventory[1].effective_name(),
        "主监听 R",
        "按硬件索引恢复重命名",
    )?;

    clear_port_rename(&mut matrix, "dev-main", PortDirection::Output, 0)
        .map_err(|e| e.to_string())?;
    check_eq(matrix.renames.len(), 1, "清除后重命名记录数量")?;
    check_eq(
        matrix.ports[4].effective_name(),
        "Output 1",
        "清除后回退到硬件名称",
    )
}

#[test]
fn missing_device_degradation_and_recovery_matching() -> Result<(), String> {
    let mut matrix = build_sample_matrix()?;
    rename_port(
        &mut matrix,
        "dev-main",
        PortDirection::Output,
        0,
        "监听左",
        10,
    )
    .map_err(|e| e.to_string())?;

    let fallback_inventory = vec![
        make_port(
            "dev-backup",
            "fp-backup-99",
            PortDirection::Input,
            0,
            "内置麦克风",
            48000,
            true,
        ),
        make_port(
            "dev-backup",
            "fp-backup-99",
            PortDirection::Output,
            0,
            "笔记本扬声器 L",
            48000,
            true,
        ),
        make_port(
            "dev-backup",
            "fp-backup-99",
            PortDirection::Output,
            1,
            "笔记本扬声器 R",
            48000,
            true,
        ),
    ];

    let report_fb = resolve_matrix(&matrix, &fallback_inventory);
    check_eq(
        report_fb.missing_devices,
        vec!["dev-main".to_string()],
        "缺失设备列表",
    )?;
    check(report_fb.degraded_count > 0, "降级计数应大于零")?;
    let stereo_l = report_fb
        .resolved
        .iter()
        .find(|r| r.bus_id == "out-main" && r.role == ChannelRole::Left)
        .ok_or_else(|| "缺少 out-main L 解析结果".to_string())?;
    check_eq(
        stereo_l.resolution,
        BindingResolutionKind::DegradedRemappedFallback,
        "启用自动降级时应回退到备用设备",
    )?;

    matrix.auto_fallback = false;
    let report_no_fb = resolve_matrix(&matrix, &fallback_inventory);
    let stereo_l_no_fb = report_no_fb
        .resolved
        .iter()
        .find(|r| r.bus_id == "out-main" && r.role == ChannelRole::Left)
        .ok_or_else(|| "缺少无降级 out-main L 解析结果".to_string())?;
    check_eq(
        stereo_l_no_fb.resolution,
        BindingResolutionKind::DegradedUnassigned,
        "禁用自动降级时应保持未分配",
    )?;

    let mut alias_inventory = Vec::new();
    for i in 0..4u32 {
        alias_inventory.push(make_port(
            "dev-main-usb2",
            "fp-main-usb-01",
            PortDirection::Input,
            i,
            &format!("Input {}", i + 1),
            48000,
            true,
        ));
    }
    for i in 0..16u32 {
        alias_inventory.push(make_port(
            "dev-main-usb2",
            "fp-main-usb-01",
            PortDirection::Output,
            i,
            &format!("Output {}", i + 1),
            48000,
            true,
        ));
    }

    let alias_report = resolve_matrix(&matrix, &alias_inventory);
    check(
        alias_report
            .resolved
            .iter()
            .any(|r| r.resolution == BindingResolutionKind::AliasByFingerprint),
        "设备指纹一致时应识别为 AliasByFingerprint",
    )?;

    let summary = recover_missing_device(&mut matrix, "dev-main", &alias_inventory);
    check_eq(
        summary.matched_device_id,
        Some("dev-main-usb2".to_string()),
        "恢复匹配的新设备标识",
    )?;
    check(summary.rebound_channels > 0, "恢复后重绑通道数应大于零")?;
    let post_report = resolve_matrix(&matrix, &alias_inventory);
    check_eq(post_report.degraded_count, 0, "恢复后不应存在降级通道")?;
    check(
        post_report.missing_devices.is_empty(),
        "恢复后缺失设备列表应为空",
    )
}

#[test]
fn deterministic_json_roundtrip_and_digest_verification() -> Result<(), String> {
    check_eq(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855".to_string(),
        "SHA-256 空串向量",
    )?;
    check_eq(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".to_string(),
        "SHA-256 abc 向量",
    )?;

    let mut m1 = build_sample_matrix()?;
    rename_port(
        &mut m1,
        "dev-main",
        PortDirection::Output,
        0,
        "主监听 \"L\"",
        7,
    )
    .map_err(|e| e.to_string())?;
    let mut m2 = m1.clone();
    m2.ports.reverse();
    m2.buses.reverse();

    check_eq(
        matrix_canonical_json(&m1),
        matrix_canonical_json(&m2),
        "规范化 JSON 必须与输入顺序无关",
    )?;
    check_eq(
        compute_matrix_digest_hex(&m1),
        compute_matrix_digest_hex(&m2),
        "规范化摘要必须与输入顺序无关",
    )?;

    let encoded = encode_envelope(&m1).map_err(|e| e.to_string())?;
    let decoded = decode_and_verify_envelope(&encoded).map_err(|e| e.to_string())?;
    check_eq(
        decoded.schema_version,
        PORT_MATRIX_SCHEMA_VERSION_V1,
        "规格版本一致",
    )?;
    check_eq(
        decoded.digest_hex,
        compute_matrix_digest_hex(&m1),
        "往返摘要一致",
    )?;
    let reencoded = encode_envelope(&decoded.matrix).map_err(|e| e.to_string())?;
    check_eq(
        reencoded.as_str(),
        encoded.as_str(),
        "二次序列化应逐字节确定性一致",
    )?;

    let tampered = encoded.replace("棚内主控配置", "被篡改配置");
    let tamper_err = decode_and_verify_envelope(&tampered);
    check(
        matches!(tamper_err, Err(PortMatrixError::DigestMismatch { .. })),
        "篡改内容应触发摘要校验失败",
    )?;

    let bad_ver = encoded.replace("\"schema_version\":1", "\"schema_version\":99");
    let ver_err = decode_and_verify_envelope(&bad_ver);
    check(
        matches!(
            ver_err,
            Err(PortMatrixError::UnsupportedSchemaVersion { version: 99 })
        ),
        "未知版本号应被拒绝",
    )?;

    let syntax_err = decode_and_verify_envelope("{broken");
    check(
        matches!(syntax_err, Err(PortMatrixError::JsonSyntax { .. })),
        "非法 JSON 语法应返回 JsonSyntax",
    )
}

#[test]
fn error_messages_are_simplified_chinese() -> Result<(), String> {
    let errors = vec![
        PortMatrixError::EmptyField { field: "bus_id" },
        PortMatrixError::UnsupportedSchemaVersion { version: 2 },
        PortMatrixError::InvalidSampleRate { sample_rate_hz: 0 },
        PortMatrixError::DigestMismatch {
            expected: "aaa".to_string(),
            actual: "bbb".to_string(),
        },
        PortMatrixError::PortDirectionMismatch {
            bus_id: "b1".to_string(),
            bus_direction: PortDirection::Input,
            port_direction: PortDirection::Output,
        },
    ];
    for err in errors {
        let msg = err.to_string();
        check(
            msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
            &format!("错误文案必须包含简体中文: {msg}"),
        )?;
    }
    Ok(())
}
