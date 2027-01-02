use super::{
    AccessMode, AuditEventKind, GuardError, MediaSymlinkSandboxGuard, ReadOnlyMount,
    SandboxEntryKind, SandboxNode, SandboxPolicy, VirtualMediaFs, is_within_root,
    normalize_absolute_path,
};

fn build_base_guard() -> Result<MediaSymlinkSandboxGuard, GuardError> {
    let mut policy = SandboxPolicy::new("/proj/media");
    let shared_mount = ReadOnlyMount::new("factory-loops", "/proj/media/shared", "/assets/loops")
        .with_allowed_extensions(vec!["wav".to_string(), "flac".to_string()]);
    policy.register_mount(shared_mount)?;
    MediaSymlinkSandboxGuard::new(policy)
}

#[test]
fn test_direct_file_inside_sandbox_allowed() -> Result<(), GuardError> {
    let mut guard = build_base_guard()?;
    let mut fs = VirtualMediaFs::new();
    fs.insert(
        "/proj/media/audio/kick.wav",
        SandboxNode::regular_file(4096),
    )?;

    let outcome = guard.resolve(&fs, "/proj/media/audio/kick.wav", AccessMode::ReadWrite)?;
    assert_eq!(outcome.resolved_path, "/proj/media/audio/kick.wav");
    assert!(outcome.hops.is_empty());
    assert!(!outcome.read_only);
    assert_eq!(outcome.entry_kind, SandboxEntryKind::RegularFile);
    assert_eq!(guard.audit_summary().allowed_count, 1);
    assert!(guard.audit_summary().is_compliant);
    Ok(())
}

#[test]
fn test_relative_path_inside_sandbox_allowed() -> Result<(), GuardError> {
    let mut guard = build_base_guard()?;
    let mut fs = VirtualMediaFs::new();
    fs.insert(
        "/proj/media/stems/bass.flac",
        SandboxNode::regular_file(8192),
    )?;

    let outcome = guard.resolve(&fs, "stems/bass.flac", AccessMode::ReadOnly)?;
    assert_eq!(outcome.resolved_path, "/proj/media/stems/bass.flac");
    assert_eq!(outcome.entry_kind, SandboxEntryKind::RegularFile);
    Ok(())
}

#[test]
fn test_symlink_chain_within_depth_limit_allowed() -> Result<(), GuardError> {
    let mut guard = build_base_guard()?;
    let mut fs = VirtualMediaFs::new();
    fs.insert("/proj/media/raw/snare.wav", SandboxNode::regular_file(2048))?;
    fs.insert("/proj/media/l1.wav", SandboxNode::symlink("l2.wav"))?;
    fs.insert("/proj/media/l2.wav", SandboxNode::symlink("raw/snare.wav"))?;

    let outcome = guard.resolve(&fs, "/proj/media/l1.wav", AccessMode::ReadOnly)?;
    assert_eq!(outcome.resolved_path, "/proj/media/raw/snare.wav");
    assert_eq!(outcome.hops.len(), 2);
    assert_eq!(guard.audit_summary().max_hops_observed, 2);
    Ok(())
}

#[test]
fn test_symlink_depth_limit_blocks_excessive_hops() -> Result<(), GuardError> {
    let mut policy = SandboxPolicy::new("/proj/media");
    policy.max_symlink_hops = 3;
    let mut guard = MediaSymlinkSandboxGuard::new(policy)?;
    let mut fs = VirtualMediaFs::new();
    fs.insert("/proj/media/target.wav", SandboxNode::regular_file(1024))?;
    fs.insert("/proj/media/h1.wav", SandboxNode::symlink("h2.wav"))?;
    fs.insert("/proj/media/h2.wav", SandboxNode::symlink("h3.wav"))?;
    fs.insert("/proj/media/h3.wav", SandboxNode::symlink("h4.wav"))?;
    fs.insert("/proj/media/h4.wav", SandboxNode::symlink("target.wav"))?;

    let err = guard.resolve(&fs, "/proj/media/h1.wav", AccessMode::ReadOnly);
    assert!(matches!(
        err,
        Err(GuardError::SymlinkDepthExceeded {
            hops: 4,
            limit: 3,
            ..
        })
    ));
    let summary = guard.audit_summary();
    assert_eq!(summary.blocked_count, 1);
    assert!(!summary.is_compliant);
    assert_eq!(
        summary.by_kind.get(&AuditEventKind::BlockedDepthLimit),
        Some(&1)
    );
    Ok(())
}

#[test]
fn test_symlink_direct_and_indirect_loop_detected() -> Result<(), GuardError> {
    let mut guard = build_base_guard()?;
    let mut fs = VirtualMediaFs::new();
    fs.insert(
        "/proj/media/self_loop.wav",
        SandboxNode::symlink("self_loop.wav"),
    )?;
    fs.insert("/proj/media/a.wav", SandboxNode::symlink("b.wav"))?;
    fs.insert("/proj/media/b.wav", SandboxNode::symlink("a.wav"))?;

    let self_err = guard.resolve(&fs, "/proj/media/self_loop.wav", AccessMode::ReadOnly);
    assert!(matches!(
        self_err,
        Err(GuardError::SymlinkLoopDetected { .. })
    ));

    let cycle_err = guard.resolve(&fs, "/proj/media/a.wav", AccessMode::ReadOnly);
    assert!(matches!(
        cycle_err,
        Err(GuardError::SymlinkLoopDetected { .. })
    ));
    assert_eq!(
        guard
            .audit_summary()
            .by_kind
            .get(&AuditEventKind::BlockedLoop),
        Some(&2)
    );
    Ok(())
}

#[test]
fn test_symlink_inode_alias_loop_detected() -> Result<(), GuardError> {
    let mut guard = build_base_guard()?;
    let mut fs = VirtualMediaFs::new();
    fs.insert(
        "/proj/media/alias_1.wav",
        SandboxNode::symlink_with_inode("alias_2.wav", 9001),
    )?;
    fs.insert(
        "/proj/media/alias_2.wav",
        SandboxNode::symlink_with_inode("alias_1.wav", 9001),
    )?;

    let err = guard.resolve(&fs, "/proj/media/alias_1.wav", AccessMode::ReadOnly);
    assert!(matches!(err, Err(GuardError::SymlinkLoopDetected { .. })));
    Ok(())
}

#[test]
fn test_sandbox_escape_via_parent_traversal_and_symlink_blocked() -> Result<(), GuardError> {
    let mut guard = build_base_guard()?;
    let mut fs = VirtualMediaFs::new();
    fs.insert("/etc/passwd", SandboxNode::regular_file(512))?;
    fs.insert(
        "/proj/media/escape_rel.wav",
        SandboxNode::symlink("../../etc/passwd"),
    )?;
    fs.insert(
        "/proj/media/escape_abs.wav",
        SandboxNode::symlink("/etc/passwd"),
    )?;

    let rel_err = guard.resolve(&fs, "../secret.wav", AccessMode::ReadOnly);
    assert!(matches!(rel_err, Err(GuardError::SandboxEscape { .. })));

    let link_rel_err = guard.resolve(&fs, "/proj/media/escape_rel.wav", AccessMode::ReadOnly);
    assert!(matches!(
        link_rel_err,
        Err(GuardError::SandboxEscape { .. })
    ));

    let link_abs_err = guard.resolve(&fs, "/proj/media/escape_abs.wav", AccessMode::ReadOnly);
    assert!(matches!(
        link_abs_err,
        Err(GuardError::SandboxEscape { .. })
    ));

    assert_eq!(
        guard
            .audit_summary()
            .by_kind
            .get(&AuditEventKind::BlockedEscape),
        Some(&3)
    );
    Ok(())
}

#[test]
fn test_prefix_confusion_escape_blocked() -> Result<(), GuardError> {
    let mut guard = build_base_guard()?;
    let mut fs = VirtualMediaFs::new();
    fs.insert("/proj/media2/leak.wav", SandboxNode::regular_file(128))?;
    assert!(!is_within_root("/proj/media2/leak.wav", "/proj/media"));
    assert!(is_within_root("/proj/media/sub/ok.wav", "/proj/media"));

    let err = guard.resolve(&fs, "/proj/media2/leak.wav", AccessMode::ReadOnly);
    assert!(matches!(err, Err(GuardError::SandboxEscape { .. })));
    Ok(())
}

#[test]
fn test_readonly_allowlist_mount_allows_read_and_blocks_write() -> Result<(), GuardError> {
    let mut guard = build_base_guard()?;
    let mut fs = VirtualMediaFs::new();
    fs.insert("/assets/loops/drum.wav", SandboxNode::regular_file(16384))?;
    fs.insert("/assets/loops/script.sh", SandboxNode::regular_file(256))?;

    let read_ok = guard.resolve(&fs, "/proj/media/shared/drum.wav", AccessMode::ReadOnly)?;
    assert_eq!(read_ok.resolved_path, "/assets/loops/drum.wav");
    assert!(read_ok.read_only);
    assert_eq!(read_ok.mount_id.as_deref(), Some("factory-loops"));

    let write_err = guard.resolve(&fs, "/proj/media/shared/drum.wav", AccessMode::ReadWrite);
    assert!(matches!(
        write_err,
        Err(GuardError::WriteToReadOnlyMount { .. })
    ));

    let ext_err = guard.resolve(&fs, "/proj/media/shared/script.sh", AccessMode::ReadOnly);
    assert!(matches!(
        ext_err,
        Err(GuardError::ExtensionNotAllowed { .. })
    ));

    let summary = guard.audit_summary();
    assert_eq!(summary.by_mount.get("factory-loops"), Some(&3));
    Ok(())
}

#[test]
fn test_readonly_mount_nested_symlink_blocked_when_disabled() -> Result<(), GuardError> {
    let mut guard = build_base_guard()?;
    let mut fs = VirtualMediaFs::new();
    fs.insert("/assets/loops/real.wav", SandboxNode::regular_file(2048))?;
    fs.insert("/assets/loops/link.wav", SandboxNode::symlink("real.wav"))?;

    let err = guard.resolve(&fs, "/proj/media/shared/link.wav", AccessMode::ReadOnly);
    assert!(matches!(
        err,
        Err(GuardError::SymlinkDisabledInMount { .. })
    ));
    Ok(())
}

#[test]
fn test_readonly_mount_nested_symlink_allowed_with_own_depth_limit() -> Result<(), GuardError> {
    let mut policy = SandboxPolicy::new("/proj/media");
    let mount = ReadOnlyMount::new("packs", "/proj/media/packs", "/assets/packs")
        .with_allowed_extensions(vec!["wav".to_string()])
        .with_nested_symlinks(true, 1);
    policy.register_mount(mount)?;
    let mut guard = MediaSymlinkSandboxGuard::new(policy)?;
    let mut fs = VirtualMediaFs::new();
    fs.insert("/assets/packs/real.wav", SandboxNode::regular_file(1024))?;
    fs.insert("/assets/packs/one.wav", SandboxNode::symlink("real.wav"))?;
    fs.insert("/assets/packs/two.wav", SandboxNode::symlink("one.wav"))?;

    let ok = guard.resolve(&fs, "/proj/media/packs/one.wav", AccessMode::ReadOnly)?;
    assert_eq!(ok.resolved_path, "/assets/packs/real.wav");
    assert_eq!(ok.hops.len(), 1);

    let err = guard.resolve(&fs, "/proj/media/packs/two.wav", AccessMode::ReadOnly);
    assert!(matches!(
        err,
        Err(GuardError::SymlinkDepthExceeded {
            hops: 2,
            limit: 1,
            ..
        })
    ));
    Ok(())
}

#[test]
fn test_intermediate_directory_symlink_escape_blocked() -> Result<(), GuardError> {
    let mut guard = build_base_guard()?;
    let mut fs = VirtualMediaFs::new();
    fs.insert("/proj/media/dir_link", SandboxNode::symlink("/outside/dir"))?;
    fs.insert("/outside/dir/voice.wav", SandboxNode::regular_file(4096))?;

    let err = guard.resolve(&fs, "/proj/media/dir_link/voice.wav", AccessMode::ReadOnly);
    assert!(matches!(err, Err(GuardError::SandboxEscape { .. })));
    Ok(())
}

#[test]
fn test_absolute_symlink_policy_toggle() -> Result<(), GuardError> {
    let mut policy = SandboxPolicy::new("/proj/media");
    policy.allow_absolute_symlinks_inside_root = false;
    let mut guard = MediaSymlinkSandboxGuard::new(policy)?;
    let mut fs = VirtualMediaFs::new();
    fs.insert("/proj/media/real.wav", SandboxNode::regular_file(1024))?;
    fs.insert(
        "/proj/media/abs_link.wav",
        SandboxNode::symlink("/proj/media/real.wav"),
    )?;

    let err = guard.resolve(&fs, "/proj/media/abs_link.wav", AccessMode::ReadOnly);
    assert!(matches!(err, Err(GuardError::AbsoluteSymlinkDenied { .. })));
    Ok(())
}

#[test]
fn test_null_byte_and_control_char_rejected() -> Result<(), GuardError> {
    let mut guard = build_base_guard()?;
    let fs = VirtualMediaFs::new();

    let nul_err = guard.resolve(&fs, "/proj/media/a\0b.wav", AccessMode::ReadOnly);
    assert!(matches!(nul_err, Err(GuardError::InvalidPath { .. })));

    let ctrl_err = guard.resolve(&fs, "/proj/media/a\nb.wav", AccessMode::ReadOnly);
    assert!(matches!(ctrl_err, Err(GuardError::InvalidPath { .. })));

    let norm = normalize_absolute_path(r"\proj\media\.\audio\kick.wav")?;
    assert_eq!(norm, "/proj/media/audio/kick.wav");
    Ok(())
}

#[test]
fn test_audit_export_rows_and_chinese_messages() -> Result<(), GuardError> {
    let mut guard = build_base_guard()?;
    let mut fs = VirtualMediaFs::new();
    fs.insert("/proj/media/ok.wav", SandboxNode::regular_file(512))?;

    let requests = [
        ("/proj/media/ok.wav", AccessMode::ReadOnly),
        ("/etc/shadow", AccessMode::ReadOnly),
    ];
    let results = guard.audit_batch(&fs, &requests);
    assert_eq!(results.len(), 2);
    assert!(results[0].is_ok());
    assert!(results[1].is_err());

    let summary = guard.audit_summary();
    assert_eq!(summary.total_checks, 2);
    assert_eq!(summary.allowed_count, 1);
    assert_eq!(summary.blocked_count, 1);
    assert_eq!(summary.compliance_score_bps, 5000);

    let rows = guard.export_audit_rows();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].get("审计结果").map(String::as_str), Some("放行"));
    assert_eq!(
        rows[1].get("审计结果").map(String::as_str),
        Some("拦截沙箱逃逸")
    );
    Ok(())
}

#[test]
fn test_mount_conflict_and_policy_validation() -> Result<(), GuardError> {
    let mut policy = SandboxPolicy::new("/proj/media");
    let m1 = ReadOnlyMount::new("m1", "/proj/media/shared", "/assets/one");
    let m2 = ReadOnlyMount::new("m2", "/proj/media/shared/sub", "/assets/two");
    policy.register_mount(m1)?;
    let overlap_err = policy.register_mount(m2);
    assert!(matches!(overlap_err, Err(GuardError::MountConflict { .. })));

    let mut bad_policy = SandboxPolicy::new("/");
    assert!(matches!(
        bad_policy.validate(),
        Err(GuardError::InvalidPolicy { .. })
    ));
    bad_policy.sandbox_root = "/proj/media".to_string();
    bad_policy.max_symlink_hops = 0;
    assert!(matches!(
        bad_policy.validate(),
        Err(GuardError::InvalidPolicy { .. })
    ));
    Ok(())
}
