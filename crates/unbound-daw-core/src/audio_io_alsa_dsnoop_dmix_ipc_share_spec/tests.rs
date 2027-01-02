use super::*;
use std::collections::BTreeSet;

fn make_client(id: &str, pid: u32, uid: u32, gid: u32, mode: AlsaShareMode) -> ShareClientSpec {
    ShareClientSpec {
        client_id: id.to_string(),
        pid,
        uid,
        gid,
        supplementary_gids: BTreeSet::new(),
        mode,
        sample_rate_hz: 48_000,
        channels: 2,
        format: AlsaSampleFormat::S32Le,
        period_size_frames: 256,
        buffer_size_frames: 1024,
        requested_ipc_key: 1024,
        nonblock: true,
        mmap_requested: true,
        is_slowptr_enabled: false,
    }
}

#[test]
fn valid_dmix_session_passes() {
    let policy = default_daw_policy();
    let ipc = default_ipc_spec(1024, 29, 1000);
    let slave = match default_slave_spec(48_000, 2, AlsaSampleFormat::S32Le, 256, 4) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut c2 = make_client("plugin-host", 2002, 1001, 1001, AlsaShareMode::Dmix);
    c2.supplementary_gids.insert(29);
    let clients = vec![
        make_client("daw-engine", 2001, 1000, 1000, AlsaShareMode::Dmix),
        c2,
    ];
    let report = match validate_share_session(AlsaShareMode::Dmix, &ipc, &slave, &clients, &policy)
    {
        Ok(r) => r,
        Err(issues) => {
            assert!(false, "{issues:?}");
            return;
        }
    };
    assert!(report.valid);
    assert_eq!(report.mode, AlsaShareMode::Dmix);
    assert_eq!(report.ipc_key_effective, 1024);
    assert_eq!(report.ipc_perm_octal, "0660");
    assert_eq!(report.authorized_clients.len(), 2);
    assert!(report.rejected_clients.is_empty());
    assert_eq!(report.mode_counts.get(&AlsaShareMode::Dmix), Some(&2));
    assert!(report.metrics.is_some());
    if let Some(m) = report.metrics {
        assert_eq!(m.frame_bytes, 8);
        assert_eq!(m.period_bytes, 2048);
        assert_eq!(m.buffer_bytes, 8192);
        assert_eq!(m.periods, 4);
    }
}

#[test]
fn valid_dsnoop_session_passes() {
    let policy = default_daw_policy();
    let ipc = default_ipc_spec(2048, 29, 1000);
    let slave = match default_slave_spec(48_000, 2, AlsaSampleFormat::S32Le, 256, 4) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut c1 = make_client("capture-a", 3001, 1002, 29, AlsaShareMode::Dsnoop);
    c1.requested_ipc_key = 2048;
    let report = evaluate_share_session(AlsaShareMode::Dsnoop, &ipc, &slave, &[c1], &policy);
    assert!(report.valid);
    assert_eq!(report.mode.to_string(), "dsnoop");
    assert_eq!(report.authorized_clients.len(), 1);
}

#[test]
fn ipc_permission_rejects_unsafe_modes() {
    let mut ipc = default_ipc_spec(0, 29, 1000);
    ipc.ipc_perm = 0o777;
    ipc.ipc_gid = None;
    ipc.ipc_key_add_uid = true;
    let issues = validate_ipc_permissions(&ipc);
    let codes: BTreeSet<IssueCode> = issues.iter().map(|i| i.code).collect();
    assert!(codes.contains(&IssueCode::InvalidIpcKey));
    assert!(codes.contains(&IssueCode::WorldWritableForbidden));
    assert!(codes.contains(&IssueCode::WorldReadableForbidden));
    assert!(codes.contains(&IssueCode::ExecBitForbidden));
    assert!(codes.contains(&IssueCode::MissingSharedGroupId));
    assert!(codes.contains(&IssueCode::IpcKeyAddUidBreaksSharing));
}

#[test]
fn slave_geometry_rejects_unaligned_buffer_and_drift() {
    let policy = default_daw_policy();
    let slave = SlaveHardwareSpec {
        sample_rate_hz: 48_000,
        channels: 2,
        format: AlsaSampleFormat::S24_3Le,
        period_size_frames: 250,
        buffer_size_frames: 600,
        period_time_us: Some(12_000),
        buffer_time_us: Some(25_000),
        mmap_aligned_bytes: 64,
        rate_convert_disabled: false,
    };
    let Err(issues) = validate_slave_geometry(&slave, &policy) else {
        assert!(false, "预期几何校验失败");
        return;
    };
    let codes: BTreeSet<IssueCode> = issues.iter().map(|i| i.code).collect();
    assert!(codes.contains(&IssueCode::PeriodNotPowerOfTwo));
    assert!(codes.contains(&IssueCode::BufferNotMultipleOfPeriod));
    assert!(codes.contains(&IssueCode::PeriodBytesUnaligned));
    assert!(codes.contains(&IssueCode::PeriodTimeDriftExceeded));
    assert!(codes.contains(&IssueCode::BufferTimeDriftExceeded));
    assert!(codes.contains(&IssueCode::ImplicitResamplingWarning));
}

#[test]
fn client_access_and_alignment_checks_work() {
    let policy = default_daw_policy();
    let ipc = default_ipc_spec(1024, 29, 1000);
    let slave = match default_slave_spec(48_000, 2, AlsaSampleFormat::S32Le, 256, 4) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut bad = make_client("rogue", 4001, 2000, 2000, AlsaShareMode::Dsnoop);
    bad.sample_rate_hz = 44_100;
    bad.channels = 4;
    bad.format = AlsaSampleFormat::Float32Le;
    bad.period_size_frames = 512;
    bad.buffer_size_frames = 2048;
    bad.requested_ipc_key = 9999;
    bad.is_slowptr_enabled = true;

    let report = evaluate_share_session(AlsaShareMode::Dmix, &ipc, &slave, &[bad], &policy);
    assert!(!report.valid);
    assert!(report.authorized_clients.is_empty());
    let Some(codes) = report.rejected_clients.get("rogue") else {
        assert!(false, "预期存在被拒绝的客户端");
        return;
    };
    assert!(codes.contains(&IssueCode::ClientModeMismatch));
    assert!(codes.contains(&IssueCode::ClientIpcKeyMismatch));
    assert!(codes.contains(&IssueCode::ClientPermissionDenied));
    assert!(codes.contains(&IssueCode::ClientSampleRateMismatch));
    assert!(codes.contains(&IssueCode::ClientChannelMismatch));
    assert!(codes.contains(&IssueCode::ClientFormatMismatch));
    assert!(codes.contains(&IssueCode::ClientPeriodMismatch));
    assert!(codes.contains(&IssueCode::ClientBufferMismatch));
    assert!(codes.contains(&IssueCode::SlowptrForbidden));
}

#[test]
fn compute_aligned_period_frames_works() {
    assert_eq!(compute_aligned_period_frames(48_000, 5_000, true), Ok(256));
    assert_eq!(compute_aligned_period_frames(48_000, 5_000, false), Ok(240));
    assert!(compute_aligned_period_frames(0, 5_000, true).is_err());
    assert!(compute_aligned_period_frames(48_000, 0, true).is_err());
}

#[test]
fn format_and_display_helpers_work() {
    assert_eq!(format_ipc_perm_octal(0o660), "0660");
    assert_eq!(AlsaShareMode::Dmix.to_string(), "dmix");
    assert_eq!(AlsaSampleFormat::Float64Le.bytes_per_sample(), 8);
    assert_eq!(AlsaSampleFormat::S16Le.to_string(), "S16_LE");
    assert_eq!(derive_effective_ipc_key(100, 1000, true), 1100);
    assert_eq!(derive_effective_ipc_key(100, 1000, false), 100);
}
