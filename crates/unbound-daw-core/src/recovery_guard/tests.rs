use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::snapshot_recovery::{DeltaKey, DeltaOp, compress_bytes, decompress_bytes_with_budget};

#[cfg(unix)]
use super::remove_sandboxed_frame_file;
use super::{
    DEFAULT_MAX_JSON_DEPTH, Lz77Budget, RecoveryGuardError, RecoveryGuardPolicy,
    check_delta_ops_depth, check_frame_section_limits, check_json_bytes_depth,
    check_json_value_depth, read_sandboxed_file_bounded, read_sandboxed_frame_file,
    resolve_sandboxed_path, validate_frame_file_name,
};

static UNIT_TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

struct UnitTempDir {
    path: PathBuf,
}

impl UnitTempDir {
    fn new(label: &str) -> Self {
        let pid = std::process::id();
        let seq = UNIT_TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("unbound_daw_guard_unit_{label}_{pid}_{seq}"));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create unit temp dir");
        Self { path }
    }
}

impl Drop for UnitTempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn build_lz77_bomb(literal_byte: u8, match_tokens: usize, declared_uncompressed: u64) -> Vec<u8> {
    let mut tokens = Vec::with_capacity(2 + match_tokens * 3);
    tokens.push(0x00);
    tokens.push(literal_byte);
    for _ in 0..match_tokens {
        tokens.push(0xFF);
        tokens.extend_from_slice(&1_u16.to_le_bytes());
    }
    let mut out = Vec::with_capacity(21 + tokens.len());
    out.extend_from_slice(b"UDCZ");
    out.push(1);
    out.extend_from_slice(&declared_uncompressed.to_le_bytes());
    out.extend_from_slice(&(tokens.len() as u64).to_le_bytes());
    out.extend_from_slice(&tokens);
    out
}

#[test]
fn frame_file_name_validator_accepts_valid_and_rejects_malicious_names() {
    assert!(validate_frame_file_name("base_00000001.udsnap").is_ok());
    assert!(validate_frame_file_name("delta_00000042.udsnap").is_ok());
    assert!(validate_frame_file_name("base_1234567890.udsnap").is_ok());

    assert!(matches!(
        validate_frame_file_name("../base_00000001.udsnap"),
        Err(RecoveryGuardError::PathTraversal { .. })
    ));
    assert!(matches!(
        validate_frame_file_name("sub/base_00000001.udsnap"),
        Err(RecoveryGuardError::PathTraversal { .. })
    ));
    assert!(matches!(
        validate_frame_file_name("sub\\base_00000001.udsnap"),
        Err(RecoveryGuardError::PathTraversal { .. })
    ));
    assert!(matches!(
        validate_frame_file_name("/etc/passwd"),
        Err(RecoveryGuardError::AbsolutePathRejected { .. })
    ));
    assert!(matches!(
        validate_frame_file_name("C:\\temp\\base_00000001.udsnap"),
        Err(RecoveryGuardError::AbsolutePathRejected { .. })
    ));
    assert!(matches!(
        validate_frame_file_name("base_00000001.udsnap\0.txt"),
        Err(RecoveryGuardError::NullByteInPath { .. })
    ));
    assert!(matches!(
        validate_frame_file_name("base_+0000001.udsnap"),
        Err(RecoveryGuardError::InvalidFrameFileName { .. })
    ));
    assert!(matches!(
        validate_frame_file_name("snapshot_manifest.json"),
        Err(RecoveryGuardError::InvalidFrameFileName { .. })
    ));
}

#[test]
fn path_sandbox_blocks_traversal_absolute_nul_and_outside_symlink() {
    let sandbox = UnitTempDir::new("sandbox");
    let outside = UnitTempDir::new("outside");
    let secret = outside.path.join("secret.txt");
    fs::write(&secret, b"top-secret").expect("write secret");

    assert!(matches!(
        resolve_sandboxed_path(&sandbox.path, "../outside/secret.txt"),
        Err(RecoveryGuardError::PathTraversal { .. })
    ));
    assert!(matches!(
        resolve_sandboxed_path(&sandbox.path, "/etc/passwd"),
        Err(RecoveryGuardError::AbsolutePathRejected { .. })
    ));
    assert!(matches!(
        resolve_sandboxed_path(&sandbox.path, "base_00000001.udsnap\0"),
        Err(RecoveryGuardError::NullByteInPath { .. })
    ));

    let normal_file = sandbox.path.join("base_00000001.udsnap");
    fs::write(&normal_file, b"ok-bytes").expect("write normal file");
    let read_ok =
        read_sandboxed_frame_file(&sandbox.path, "base_00000001.udsnap", 1024).expect("read ok");
    assert_eq!(read_ok, b"ok-bytes");

    let oversized = read_sandboxed_file_bounded(&sandbox.path, "base_00000001.udsnap", 4);
    assert!(matches!(
        oversized,
        Err(RecoveryGuardError::FileSizeLimitExceeded { max_bytes: 4, .. })
    ));

    #[cfg(unix)]
    {
        let link_path = sandbox.path.join("base_00000002.udsnap");
        std::os::unix::fs::symlink(&secret, &link_path).expect("create symlink");
        assert!(matches!(
            resolve_sandboxed_path(&sandbox.path, "base_00000002.udsnap"),
            Err(RecoveryGuardError::SymlinkEscape { .. })
        ));
        assert!(matches!(
            read_sandboxed_frame_file(&sandbox.path, "base_00000002.udsnap", 1024),
            Err(RecoveryGuardError::SymlinkEscape { .. })
        ));
        assert!(matches!(
            remove_sandboxed_frame_file(&sandbox.path, "base_00000002.udsnap"),
            Err(RecoveryGuardError::SymlinkEscape { .. })
        ));
        assert!(secret.exists());
    }
}

#[test]
fn lz77_guard_rejects_declared_size_bomb_and_high_expansion_ratio_bomb() {
    let huge_declared = build_lz77_bomb(b'A', 10, 4 * 1024 * 1024 * 1024_u64);
    let err = decompress_bytes_with_budget(&huge_declared, Lz77Budget::default()).unwrap_err();
    assert!(matches!(
        err,
        crate::snapshot_recovery::SnapshotRecoveryError::SecurityGuard(
            RecoveryGuardError::DecompressionSizeLimitExceeded { .. }
        )
    ));

    let match_tokens = 1_000;
    let total_out = (1 + match_tokens * 130) as u64;
    let ratio_bomb = build_lz77_bomb(b'Z', match_tokens, total_out);
    let err = decompress_bytes_with_budget(&ratio_bomb, Lz77Budget::default()).unwrap_err();
    assert!(matches!(
        err,
        crate::snapshot_recovery::SnapshotRecoveryError::SecurityGuard(
            RecoveryGuardError::ExpansionRatioExceeded { .. }
        )
    ));

    let healthy_payload = b"{\"schema_version\":1,\"tracks\":[1,2,3,4,5]}";
    let compressed = compress_bytes(healthy_payload);
    let decompressed = decompress_bytes_with_budget(&compressed, Lz77Budget::default())
        .expect("healthy payload decompresses");
    assert_eq!(decompressed, healthy_payload);

    let policy = RecoveryGuardPolicy::default();
    assert!(matches!(
        check_frame_section_limits(policy.max_header_bytes + 1, 16, policy),
        Err(RecoveryGuardError::HeaderSizeLimitExceeded { .. })
    ));
    assert!(matches!(
        check_frame_section_limits(16, policy.max_compressed_frame_bytes + 1, policy),
        Err(RecoveryGuardError::CompressedSizeLimitExceeded { .. })
    ));
}

#[test]
fn depth_guard_rejects_deep_json_and_deep_delta_without_false_positives_on_strings() {
    let mut deep_json = String::new();
    for _ in 0..1_000 {
        deep_json.push('[');
    }
    deep_json.push('1');
    for _ in 0..1_000 {
        deep_json.push(']');
    }
    let err = check_json_bytes_depth(deep_json.as_bytes(), DEFAULT_MAX_JSON_DEPTH).unwrap_err();
    assert!(matches!(
        err,
        RecoveryGuardError::JsonDepthExceeded {
            depth: 65,
            max_depth: 64
        }
    ));

    let string_with_brackets = format!(
        "{{\"note\":\"{}\\\"{}\"}}",
        "[".repeat(200),
        "]".repeat(200)
    );
    let depth = check_json_bytes_depth(string_with_brackets.as_bytes(), DEFAULT_MAX_JSON_DEPTH)
        .expect("string contents must not count as nesting");
    assert_eq!(depth, 1);

    let deep_path: Vec<DeltaKey> = (0..100).map(|i| DeltaKey::Key(format!("k{i}"))).collect();
    let ops = vec![DeltaOp::Remove { path: deep_path }];
    assert!(matches!(
        check_delta_ops_depth(&ops, DEFAULT_MAX_JSON_DEPTH),
        Err(RecoveryGuardError::DeltaDepthExceeded {
            depth: 100,
            max_depth: 64
        })
    ));

    let mut deep_val = serde_json::json!(1);
    for _ in 0..70 {
        deep_val = serde_json::json!([deep_val]);
    }
    assert!(matches!(
        check_json_value_depth(&deep_val, DEFAULT_MAX_JSON_DEPTH),
        Err(RecoveryGuardError::JsonDepthExceeded { .. })
    ));
}
