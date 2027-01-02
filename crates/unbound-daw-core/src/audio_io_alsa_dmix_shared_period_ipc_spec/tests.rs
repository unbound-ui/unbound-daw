use std::collections::{BTreeMap, BTreeSet};

use super::{
    AlsaDmixSharedConfig, AlsaDmixSpecError, AlsaIpcPermissionSpec, AlsaPeriodAlignmentSpec,
    AlsaResampleSpec, AlsaResamplerProfile, AlsaSampleFormat, AlsaSharedPluginKind,
    audit_shared_ipc_configs, validate_alsa_dmix_shared_config,
};

fn base_dmix_config() -> AlsaDmixSharedConfig {
    let mut bindings = BTreeMap::new();
    bindings.insert(0, 0);
    bindings.insert(1, 1);

    let mut enabled_flags = BTreeSet::new();
    enabled_flags.insert("slowptr".to_string());
    enabled_flags.insert("hw_ptr_alignment".to_string());

    AlsaDmixSharedConfig {
        profile_id: "dmix_main".to_string(),
        plugin_kind: AlsaSharedPluginKind::Dmix,
        slave_pcm: "hw:0,0".to_string(),
        ipc: AlsaIpcPermissionSpec {
            ipc_key: 1024,
            ipc_perm_octal: 0o660,
            ipc_gid: Some(29),
            ipc_key_add_uid: true,
            require_gid_for_group_access: true,
        },
        period: AlsaPeriodAlignmentSpec {
            period_size_frames: 256,
            buffer_size_frames: 1024,
            period_time_us: Some(5333),
            period_time_tolerance_us: 100,
            channels: 2,
            sample_format: AlsaSampleFormat::S32Le,
            hw_alignment_frames: 64,
        },
        resample: AlsaResampleSpec {
            client_rate_hz: 48_000,
            slave_rate_hz: 48_000,
            enable_rate_conversion: true,
            converter_profile: AlsaResamplerProfile::SpeexRate,
            max_ratio_permille: 4_000,
            allow_non_integer_ratio: true,
        },
        bindings,
        enabled_flags,
    }
}

#[test]
fn valid_dmix_profile_passes() -> Result<(), String> {
    let cfg = base_dmix_config();
    let report = validate_alsa_dmix_shared_config(&cfg, 1000).map_err(|e| e.to_string())?;
    assert_eq!(report.plugin_kind, AlsaSharedPluginKind::Dmix);
    assert_eq!(report.effective_ipc_key, 2024);
    assert_eq!(report.period_count, 4);
    assert_eq!(report.period_bytes, 256 * 2 * 4);
    assert_eq!(report.buffer_bytes, 1024 * 2 * 4);
    assert_eq!(report.nominal_period_us, 5333);
    assert_eq!(report.nominal_buffer_latency_us, 21_333);
    assert_eq!(report.ratio_reduced, (1, 1));
    assert!(!report.requires_resampling);
    assert!(!report.non_integer_resampling);
    assert_eq!(report.binding_count, 2);
    assert!(report.warnings.is_empty());
    Ok(())
}

#[test]
fn valid_dsnoop_with_integer_resample_passes() -> Result<(), String> {
    let mut cfg = base_dmix_config();
    cfg.profile_id = "dsnoop_capture".to_string();
    cfg.plugin_kind = AlsaSharedPluginKind::Dsnoop;
    cfg.resample.client_rate_hz = 96_000;
    cfg.resample.slave_rate_hz = 48_000;
    cfg.resample.converter_profile = AlsaResamplerProfile::SamplerateMedium;
    let report = validate_alsa_dmix_shared_config(&cfg, 500).map_err(|e| e.to_string())?;
    assert!(report.plugin_kind.is_capture());
    assert!(!report.plugin_kind.is_playback());
    assert_eq!(report.ratio_reduced, (2, 1));
    assert_eq!(report.ratio_factor_permille, 2_000);
    assert!(report.requires_resampling);
    assert!(!report.non_integer_resampling);
    Ok(())
}

#[test]
fn rejects_invalid_ipc_permissions_and_keys() {
    let mut bad_key = base_dmix_config();
    bad_key.ipc.ipc_key = 0;
    assert_eq!(
        validate_alsa_dmix_shared_config(&bad_key, 1000),
        Err(AlsaDmixSpecError::InvalidIpcKey { key: 0 })
    );

    let mut world_write = base_dmix_config();
    world_write.ipc.ipc_perm_octal = 0o666;
    assert_eq!(
        validate_alsa_dmix_shared_config(&world_write, 1000),
        Err(AlsaDmixSpecError::WorldWritableIpcPermission { perm_octal: 0o666 })
    );

    let mut no_owner_rw = base_dmix_config();
    no_owner_rw.ipc.ipc_perm_octal = 0o440;
    assert_eq!(
        validate_alsa_dmix_shared_config(&no_owner_rw, 1000),
        Err(AlsaDmixSpecError::MissingOwnerReadWrite { perm_octal: 0o440 })
    );

    let mut missing_gid = base_dmix_config();
    missing_gid.ipc.ipc_gid = None;
    assert_eq!(
        validate_alsa_dmix_shared_config(&missing_gid, 1000),
        Err(AlsaDmixSpecError::MissingGroupIdForGroupPermission { perm_octal: 0o660 })
    );

    let mut overflow = base_dmix_config();
    overflow.ipc.ipc_key = i32::MAX;
    overflow.ipc.ipc_key_add_uid = true;
    assert_eq!(
        validate_alsa_dmix_shared_config(&overflow, 10),
        Err(AlsaDmixSpecError::IpcKeyUidOverflow {
            base_key: i32::MAX,
            uid: 10,
        })
    );
}

#[test]
fn rejects_period_alignment_and_time_mismatch() {
    let mut unaligned = base_dmix_config();
    unaligned.period.period_size_frames = 250;
    assert_eq!(
        validate_alsa_dmix_shared_config(&unaligned, 1000),
        Err(AlsaDmixSpecError::PeriodNotAligned {
            period_size_frames: 250,
            hw_alignment_frames: 64,
        })
    );

    let mut bad_buf = base_dmix_config();
    bad_buf.period.buffer_size_frames = 900;
    assert_eq!(
        validate_alsa_dmix_shared_config(&bad_buf, 1000),
        Err(AlsaDmixSpecError::InvalidBufferSize {
            buffer_size_frames: 900,
            period_size_frames: 256,
        })
    );

    let mut too_many_periods = base_dmix_config();
    too_many_periods.period.period_size_frames = 64;
    too_many_periods.period.buffer_size_frames = 64 * 65;
    assert_eq!(
        validate_alsa_dmix_shared_config(&too_many_periods, 1000),
        Err(AlsaDmixSpecError::InvalidPeriodCount { period_count: 65 })
    );

    let mut bad_time = base_dmix_config();
    bad_time.period.period_time_us = Some(6_000);
    assert_eq!(
        validate_alsa_dmix_shared_config(&bad_time, 1000),
        Err(AlsaDmixSpecError::PeriodTimeMismatch {
            configured_us: 6_000,
            nominal_us: 5333,
            tolerance_us: 100,
        })
    );
}

#[test]
fn rejects_invalid_resampling_and_warns_non_integer() -> Result<(), String> {
    let mut disabled = base_dmix_config();
    disabled.resample.client_rate_hz = 44_100;
    disabled.resample.enable_rate_conversion = false;
    assert_eq!(
        validate_alsa_dmix_shared_config(&disabled, 1000),
        Err(AlsaDmixSpecError::RateConversionDisabled {
            client_rate_hz: 44_100,
            slave_rate_hz: 48_000,
        })
    );

    let mut no_profile = base_dmix_config();
    no_profile.resample.client_rate_hz = 44_100;
    no_profile.resample.converter_profile = AlsaResamplerProfile::None;
    assert_eq!(
        validate_alsa_dmix_shared_config(&no_profile, 1000),
        Err(AlsaDmixSpecError::MissingResamplerProfile {
            client_rate_hz: 44_100,
            slave_rate_hz: 48_000,
        })
    );

    let mut ratio_too_high = base_dmix_config();
    ratio_too_high.resample.client_rate_hz = 384_000;
    ratio_too_high.resample.max_ratio_permille = 4_000;
    assert_eq!(
        validate_alsa_dmix_shared_config(&ratio_too_high, 1000),
        Err(AlsaDmixSpecError::ResampleRatioExceeded {
            actual_permille: 8_000,
            max_permille: 4_000,
        })
    );

    let mut disallow_non_int = base_dmix_config();
    disallow_non_int.resample.client_rate_hz = 44_100;
    disallow_non_int.resample.allow_non_integer_ratio = false;
    assert_eq!(
        validate_alsa_dmix_shared_config(&disallow_non_int, 1000),
        Err(AlsaDmixSpecError::NonIntegerRatioDisallowed { num: 147, den: 160 })
    );

    let mut allow_non_int = base_dmix_config();
    allow_non_int.resample.client_rate_hz = 44_100;
    let report =
        validate_alsa_dmix_shared_config(&allow_non_int, 1000).map_err(|e| e.to_string())?;
    assert!(report.non_integer_resampling);
    assert_eq!(report.ratio_reduced, (147, 160));
    assert_eq!(report.warnings.len(), 1);
    Ok(())
}

#[test]
fn rejects_duplicate_channel_bindings_and_unknown_flags() {
    let mut dup_binding = base_dmix_config();
    dup_binding.bindings.insert(1, 0);
    assert_eq!(
        validate_alsa_dmix_shared_config(&dup_binding, 1000),
        Err(AlsaDmixSpecError::DuplicateSlaveChannelBinding { slave_ch: 0 })
    );

    let mut bad_flag = base_dmix_config();
    bad_flag.enabled_flags.insert("unknown_flag".to_string());
    assert_eq!(
        validate_alsa_dmix_shared_config(&bad_flag, 1000),
        Err(AlsaDmixSpecError::UnsupportedFlag {
            flag: "unknown_flag".to_string(),
        })
    );
}

#[test]
fn audits_batch_ipc_conflicts_and_invalid_entries() {
    let dmix = base_dmix_config();

    let mut conflict_dsnoop = base_dmix_config();
    conflict_dsnoop.profile_id = "dsnoop_conflict".to_string();
    conflict_dsnoop.plugin_kind = AlsaSharedPluginKind::Dsnoop;
    conflict_dsnoop.period.period_size_frames = 512;
    conflict_dsnoop.period.buffer_size_frames = 2048;
    conflict_dsnoop.period.period_time_us = Some(10_666);

    let mut invalid = base_dmix_config();
    invalid.profile_id = "broken_ipc".to_string();
    invalid.ipc.ipc_perm_octal = 0o777;

    let audit = audit_shared_ipc_configs(&[dmix, conflict_dsnoop, invalid], 1000);
    assert_eq!(audit.valid_reports.len(), 2);
    assert_eq!(audit.invalid_profiles.len(), 1);
    assert!(audit.invalid_profiles.contains_key("broken_ipc"));
    assert_eq!(audit.conflicts.len(), 1);
    assert_eq!(audit.conflicts[0].effective_ipc_key, 2024);
    assert!(audit.conflicts[0].reason.contains("dmix 与 dsnoop"));
    assert!(audit.conflicts[0].reason.contains("周期帧数不一致"));
}
