use crate::crash_telemetry_bundle::bundle::CrashTelemetryBundle;

const CRC32C_POLY_REVERSED: u32 = 0x82F6_3B78;
const FNV64_OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
const FNV64_PRIME: u64 = 0x0000_0100_0000_01B3;

const fn build_crc32c_table() -> [u32; 256] {
    let mut table = [0_u32; 256];
    let mut i = 0_usize;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0_usize;
        while bit < 8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ CRC32C_POLY_REVERSED;
            } else {
                crc >>= 1;
            }
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
}

const CRC32C_TABLE: [u32; 256] = build_crc32c_table();

pub fn crc32c(data: &[u8]) -> u32 {
    crc32c_update(0, data)
}

pub fn crc32c_update(seed: u32, data: &[u8]) -> u32 {
    let mut crc = !seed;
    for &byte in data {
        let index = ((crc ^ u32::from(byte)) & 0xFF) as usize;
        crc = (crc >> 8) ^ CRC32C_TABLE[index];
    }
    !crc
}

pub fn fnv1a_64(data: &[u8]) -> u64 {
    fnv1a_64_update(FNV64_OFFSET_BASIS, data)
}

pub fn fnv1a_64_update(seed: u64, data: &[u8]) -> u64 {
    let mut hash = seed;
    for &byte in data {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV64_PRIME);
    }
    hash
}

fn push_len_prefixed(buf: &mut Vec<u8>, bytes: &[u8]) {
    buf.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
    buf.extend_from_slice(bytes);
}

pub(crate) fn canonical_bundle_payload(bundle: &CrashTelemetryBundle, include_id: bool) -> Vec<u8> {
    let mut buf = Vec::with_capacity(512);
    if include_id {
        push_len_prefixed(&mut buf, bundle.bundle_id.as_bytes());
    }
    push_len_prefixed(&mut buf, bundle.app_version.as_bytes());
    push_len_prefixed(&mut buf, bundle.platform_label.as_bytes());
    push_len_prefixed(&mut buf, bundle.error_class.as_bytes());
    buf.extend_from_slice(&(bundle.breadcrumbs.len() as u64).to_le_bytes());
    for event in &bundle.breadcrumbs {
        buf.extend_from_slice(&event.seq.to_le_bytes());
        buf.extend_from_slice(&event.elapsed_ms.to_le_bytes());
        push_len_prefixed(&mut buf, event.subsystem.as_bytes());
        push_len_prefixed(&mut buf, event.action_code.as_bytes());
        push_len_prefixed(&mut buf, event.detail_redacted.as_bytes());
    }
    buf.extend_from_slice(&(bundle.dsp_digest.len() as u64).to_le_bytes());
    for (k, v) in &bundle.dsp_digest {
        push_len_prefixed(&mut buf, k.as_bytes());
        push_len_prefixed(&mut buf, v.as_bytes());
    }
    buf.extend_from_slice(&(bundle.ui_digest.len() as u64).to_le_bytes());
    for (k, v) in &bundle.ui_digest {
        push_len_prefixed(&mut buf, k.as_bytes());
        push_len_prefixed(&mut buf, v.as_bytes());
    }
    buf.extend_from_slice(&bundle.redaction_audit.paths_scrubbed.to_le_bytes());
    buf.extend_from_slice(&bundle.redaction_audit.usernames_scrubbed.to_le_bytes());
    buf.extend_from_slice(&bundle.redaction_audit.secrets_scrubbed.to_le_bytes());
    buf.extend_from_slice(&bundle.redaction_audit.media_names_scrubbed.to_le_bytes());
    buf
}

pub(crate) fn compute_bundle_checksums(bundle: &CrashTelemetryBundle) -> (u32, u64) {
    let payload = canonical_bundle_payload(bundle, true);
    (crc32c(&payload), fnv1a_64(&payload))
}

pub(crate) fn derive_bundle_id(bundle: &CrashTelemetryBundle) -> String {
    let payload = canonical_bundle_payload(bundle, false);
    let c = crc32c(&payload);
    let f = fnv1a_64(&payload);
    format!("ctb-{c:08x}-{f:016x}")
}

pub fn verify_bundle_integrity(bundle: &CrashTelemetryBundle) -> bool {
    let (expected_crc, expected_fnv) = compute_bundle_checksums(bundle);
    bundle.crc32c_checksum == expected_crc && bundle.fnv64_checksum == expected_fnv
}
