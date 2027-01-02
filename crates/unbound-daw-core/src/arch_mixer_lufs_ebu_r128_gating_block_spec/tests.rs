use super::{
    ChannelRole, GatingAuditError, GatingBlock, GatingBlockSpec, audit_integrated_loudness,
    block_and_hop_samples, energy_to_lufs, lufs_to_energy, validate_spec,
};
use std::collections::BTreeMap;

fn stereo_block(
    index: u64,
    lufs_target: f64,
    spec: &GatingBlockSpec,
) -> Result<GatingBlock, String> {
    let (block_samples, hop_samples) =
        block_and_hop_samples(spec).map_err(|err| err.to_string())?;
    let total_energy =
        lufs_to_energy(lufs_target).ok_or_else(|| "无法将目标 LUFS 转换为能量".to_string())?;
    let mut channel_energy = BTreeMap::new();
    channel_energy.insert(ChannelRole::Left, total_energy * 0.5);
    channel_energy.insert(ChannelRole::Right, total_energy * 0.5);
    Ok(GatingBlock {
        block_index: index,
        start_sample: index * hop_samples,
        duration_samples: block_samples,
        channel_energy,
    })
}

#[test]
fn default_spec_is_valid_and_matches_48k_ebu_r128() -> Result<(), String> {
    let spec = GatingBlockSpec::default();
    validate_spec(&spec).map_err(|err| err.to_string())?;
    let (block_samples, hop_samples) =
        block_and_hop_samples(&spec).map_err(|err| err.to_string())?;
    assert_eq!(block_samples, 19_200);
    assert_eq!(hop_samples, 4_800);
    Ok(())
}

#[test]
fn roundtrip_energy_and_lufs() -> Result<(), String> {
    let targets = [-70.0, -33.0, -23.0, -14.0, -1.0];
    for target in targets {
        let energy = lufs_to_energy(target).ok_or_else(|| "能量转换失败".to_string())?;
        let recovered = energy_to_lufs(energy).ok_or_else(|| "响度转换失败".to_string())?;
        assert!((recovered - target).abs() < 1e-9);
    }
    assert_eq!(energy_to_lufs(0.0), None);
    assert_eq!(energy_to_lufs(-1.0), None);
    assert_eq!(energy_to_lufs(f64::NAN), None);
    Ok(())
}

#[test]
fn two_stage_gating_filters_abs_and_rel_blocks() -> Result<(), String> {
    let spec = GatingBlockSpec::default();
    let blocks = vec![
        stereo_block(0, -75.0, &spec)?,
        stereo_block(1, -40.0, &spec)?,
        stereo_block(2, -23.0, &spec)?,
        stereo_block(3, -23.0, &spec)?,
        stereo_block(4, -23.0, &spec)?,
    ];
    let report = audit_integrated_loudness(&spec, &blocks).map_err(|err| err.to_string())?;
    assert_eq!(report.total_blocks, 5);
    assert_eq!(report.absolute_gated_blocks, 1);
    assert_eq!(report.relative_gated_blocks, 1);
    assert!((report.integrated_lufs - (-23.0)).abs() < 1e-6);
    assert!(report.compliant_with_target);
    assert!(!report.block_assessments[0].passed_absolute_gate);
    assert!(report.block_assessments[1].passed_absolute_gate);
    assert!(!report.block_assessments[1].passed_relative_gate);
    assert!(report.block_assessments[2].included_in_integrated);
    Ok(())
}

#[test]
fn lfe_is_excluded_and_surround_uses_weighted_gain() -> Result<(), String> {
    let spec = GatingBlockSpec::default();
    let (block_samples, _) = block_and_hop_samples(&spec).map_err(|err| err.to_string())?;
    let mut channel_energy = BTreeMap::new();
    channel_energy.insert(ChannelRole::Lfe, 100.0);
    channel_energy.insert(ChannelRole::LeftSurround, 0.01);
    let block = GatingBlock {
        block_index: 0,
        start_sample: 0,
        duration_samples: block_samples,
        channel_energy,
    };
    let report = audit_integrated_loudness(&spec, &[block]).map_err(|err| err.to_string())?;
    let target_energy = 1.41 * 0.01;
    let target_lufs = energy_to_lufs(target_energy).ok_or_else(|| "目标响度无效".to_string())?;
    assert!((report.integrated_lufs - target_lufs).abs() < 1e-9);
    assert!(report.active_roles.contains(&ChannelRole::Lfe));
    assert!(report.active_roles.contains(&ChannelRole::LeftSurround));
    Ok(())
}

#[test]
fn all_blocks_below_absolute_gate_returns_error() -> Result<(), String> {
    let spec = GatingBlockSpec::default();
    let blocks = vec![
        stereo_block(0, -70.0, &spec)?,
        stereo_block(1, -80.0, &spec)?,
    ];
    let err = audit_integrated_loudness(&spec, &blocks);
    assert_eq!(err, Err(GatingAuditError::NoBlocksAboveAbsoluteGate));
    Ok(())
}

#[test]
fn rejects_non_monotonic_index_and_bad_start_sample() -> Result<(), String> {
    let spec = GatingBlockSpec::default();
    let b0 = stereo_block(0, -23.0, &spec)?;
    let mut b1 = stereo_block(1, -23.0, &spec)?;
    b1.start_sample += 10;
    let err_start = audit_integrated_loudness(&spec, &[b0.clone(), b1]);
    assert!(matches!(
        err_start,
        Err(GatingAuditError::InvalidBlockStartSample { block_index: 1, .. })
    ));

    let dup_b0 = stereo_block(0, -23.0, &spec)?;
    let err_idx = audit_integrated_loudness(&spec, &[b0, dup_b0]);
    assert!(matches!(
        err_idx,
        Err(GatingAuditError::NonMonotonicBlockIndex {
            previous: 0,
            current: 0
        })
    ));
    Ok(())
}

#[test]
fn rejects_invalid_spec_and_negative_energy() -> Result<(), String> {
    let bad_spec = GatingBlockSpec {
        block_duration_ms: 200,
        ..GatingBlockSpec::default()
    };
    assert!(matches!(
        validate_spec(&bad_spec),
        Err(GatingAuditError::InvalidBlockDuration { duration_ms: 200 })
    ));

    let spec = GatingBlockSpec::default();
    let (block_samples, _) = block_and_hop_samples(&spec).map_err(|err| err.to_string())?;
    let mut channel_energy = BTreeMap::new();
    channel_energy.insert(ChannelRole::Left, -0.5);
    let block = GatingBlock {
        block_index: 0,
        start_sample: 0,
        duration_samples: block_samples,
        channel_energy,
    };
    let err = audit_integrated_loudness(&spec, &[block]);
    assert!(matches!(
        err,
        Err(GatingAuditError::InvalidChannelEnergy {
            block_index: 0,
            role: ChannelRole::Left,
            ..
        })
    ));
    Ok(())
}

#[test]
fn error_messages_are_chinese() {
    let msg = GatingAuditError::NoBlocksAboveAbsoluteGate.to_string();
    assert!(msg.contains("绝对门限"));
    let msg_rel = GatingAuditError::NoBlocksAboveRelativeGate.to_string();
    assert!(msg_rel.contains("相对门限"));
}
