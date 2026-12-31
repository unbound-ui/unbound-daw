use std::collections::{BTreeMap, BTreeSet};

use super::mapping::{
    ComplianceVerdictKind, QcIssueSeverityKind, SignOffStateKind, StreamingPlatformTargetKind,
    aggregate_verdict_from_severities, count_severities, severity_to_compliance,
};
use super::{BATCH_MASTER_DELIVERY_CONTRACT_VERSION, DeliveryContractError, MAX_ALBUM_TRACKS};

pub const DDP_VERSION_200: &str = "2.00";
pub const DDP_ID_SIZE: usize = 128;
pub const DDP_MS_RECORD_SIZE: usize = 128;
pub const DDP_PQ_RECORD_SIZE: usize = 64;
pub const DDP_FILE_ID: &str = "DDPID";
pub const DDP_FILE_MS: &str = "DDPMS";
pub const DDP_FILE_PQ: &str = "PQDESCR";
pub const DDP_FILE_CDTEXT: &str = "CDTEXT.BIN";
pub const DDP_FILE_IMAGE: &str = "IMAGE.DAT";

pub const REQUIRED_DDP_FILES: [&str; 5] = [
    DDP_FILE_ID,
    DDP_FILE_MS,
    DDP_FILE_PQ,
    DDP_FILE_CDTEXT,
    DDP_FILE_IMAGE,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DdpHashRole {
    PrimaryCrc32Sha256,
    OptionalLegacyMd5Sidecar,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DdpFileDigestEntry {
    pub file_name: String,
    pub size_bytes: u64,
    pub crc32_hex: String,
    pub sha256_hex: String,
    pub md5_sidecar_hex: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DdpManifestSnapshot {
    pub ddp_version: String,
    pub entries: BTreeMap<String, DdpFileDigestEntry>,
    pub manifest_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchDeliveryTrackBinding {
    pub queue_slot_id: u64,
    pub track_number: u8,
    pub title: String,
    pub isrc: Option<String>,
    pub target_verdicts: BTreeMap<String, String>,
    pub highest_severity: QcIssueSeverityKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchDeliverySealRecord {
    pub contract_version: String,
    pub batch_id: String,
    pub album_title: String,
    pub sign_off_state: SignOffStateKind,
    pub overall_verdict: ComplianceVerdictKind,
    pub track_bindings: Vec<BatchDeliveryTrackBinding>,
    pub ddp_manifest: DdpManifestSnapshot,
    pub payload_fnv1a64_hex: String,
    pub payload_sha256_hex: String,
}

pub fn compute_fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

pub fn fnv1a64_hex(bytes: &[u8]) -> String {
    format!("{:016x}", compute_fnv1a64(bytes))
}

const SHA256_K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

pub fn sha256_hex(input: &[u8]) -> String {
    let mut state: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];

    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(input.len() + 72);
    padded.extend_from_slice(input);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0_u32; 64];
    for chunk in padded.chunks_exact(64) {
        for (i, word) in w.iter_mut().take(16).enumerate() {
            let base = i * 4;
            *word = u32::from_be_bytes([
                chunk[base],
                chunk[base + 1],
                chunk[base + 2],
                chunk[base + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut a = state[0];
        let mut b = state[1];
        let mut c = state[2];
        let mut d = state[3];
        let mut e = state[4];
        let mut f = state[5];
        let mut g = state[6];
        let mut h = state[7];

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    let mut out = String::with_capacity(64);
    for word in state {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

fn is_lower_hex_with_len(value: &str, expected_len: usize) -> bool {
    value.len() == expected_len
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn validate_ddp_manifest(snapshot: &DdpManifestSnapshot) -> Result<(), DeliveryContractError> {
    if snapshot.ddp_version.trim().is_empty() {
        return Err(DeliveryContractError::EmptyRequiredField {
            field: "ddp_version",
        });
    }
    if !is_lower_hex_with_len(&snapshot.manifest_sha256, 64) {
        return Err(DeliveryContractError::InvalidDigestFormat {
            field: "manifest_sha256",
            expected_hex_len: 64,
        });
    }
    for required in REQUIRED_DDP_FILES {
        let Some(entry) = snapshot.entries.get(required) else {
            return Err(DeliveryContractError::MissingRequiredDdpFile {
                file_name: required,
            });
        };
        if !is_lower_hex_with_len(&entry.crc32_hex, 8) {
            return Err(DeliveryContractError::InvalidDigestFormat {
                field: "crc32_hex",
                expected_hex_len: 8,
            });
        }
        if !is_lower_hex_with_len(&entry.sha256_hex, 64) {
            return Err(DeliveryContractError::InvalidDigestFormat {
                field: "sha256_hex",
                expected_hex_len: 64,
            });
        }
        if let Some(md5) = &entry.md5_sidecar_hex
            && !is_lower_hex_with_len(md5, 32)
        {
            return Err(DeliveryContractError::InvalidDigestFormat {
                field: "md5_sidecar_hex",
                expected_hex_len: 32,
            });
        }
    }
    for (key, entry) in &snapshot.entries {
        if key.trim().is_empty() || entry.file_name.trim().is_empty() {
            return Err(DeliveryContractError::EmptyRequiredField { field: "file_name" });
        }
        if !is_lower_hex_with_len(&entry.crc32_hex, 8) {
            return Err(DeliveryContractError::InvalidDigestFormat {
                field: "crc32_hex",
                expected_hex_len: 8,
            });
        }
        if !is_lower_hex_with_len(&entry.sha256_hex, 64) {
            return Err(DeliveryContractError::InvalidDigestFormat {
                field: "sha256_hex",
                expected_hex_len: 64,
            });
        }
        if let Some(md5) = &entry.md5_sidecar_hex
            && !is_lower_hex_with_len(md5, 32)
        {
            return Err(DeliveryContractError::InvalidDigestFormat {
                field: "md5_sidecar_hex",
                expected_hex_len: 32,
            });
        }
    }
    Ok(())
}

fn serialize_canonical_payload(record: &BatchDeliverySealRecord) -> String {
    let mut out = String::new();
    out.push('{');
    push_kv_str(&mut out, "album_title", &record.album_title, true);
    push_kv_str(&mut out, "batch_id", &record.batch_id, false);
    push_kv_str(
        &mut out,
        "contract_version",
        &record.contract_version,
        false,
    );
    out.push_str(",\"ddp_manifest\":");
    push_ddp_manifest_json(&mut out, &record.ddp_manifest);
    push_kv_str(
        &mut out,
        "overall_verdict",
        record.overall_verdict.code(),
        false,
    );
    push_kv_str(
        &mut out,
        "sign_off_state",
        record.sign_off_state.code(),
        false,
    );
    out.push_str(",\"track_bindings\":[");
    for (idx, binding) in record.track_bindings.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        push_track_binding_json(&mut out, binding);
    }
    out.push_str("]}");
    out
}

pub fn compute_record_digests(record: &BatchDeliverySealRecord) -> (String, String) {
    let payload = serialize_canonical_payload(record);
    let bytes = payload.as_bytes();
    (fnv1a64_hex(bytes), sha256_hex(bytes))
}

pub fn build_sealed_record(
    batch_id: String,
    album_title: String,
    sign_off_state: SignOffStateKind,
    mut track_bindings: Vec<BatchDeliveryTrackBinding>,
    ddp_manifest: DdpManifestSnapshot,
) -> Result<BatchDeliverySealRecord, DeliveryContractError> {
    track_bindings.sort_by_key(|b| (b.track_number, b.queue_slot_id));
    let severities: Vec<QcIssueSeverityKind> =
        track_bindings.iter().map(|b| b.highest_severity).collect();
    let overall_verdict = aggregate_verdict_from_severities(&severities);
    let mut record = BatchDeliverySealRecord {
        contract_version: BATCH_MASTER_DELIVERY_CONTRACT_VERSION.to_owned(),
        batch_id,
        album_title,
        sign_off_state,
        overall_verdict,
        track_bindings,
        ddp_manifest,
        payload_fnv1a64_hex: String::new(),
        payload_sha256_hex: String::new(),
    };
    let (fnv_hex, sha_hex) = compute_record_digests(&record);
    record.payload_fnv1a64_hex = fnv_hex;
    record.payload_sha256_hex = sha_hex;
    validate_seal_record(&record)?;
    Ok(record)
}

pub fn validate_seal_record(record: &BatchDeliverySealRecord) -> Result<(), DeliveryContractError> {
    if record.contract_version != BATCH_MASTER_DELIVERY_CONTRACT_VERSION {
        return Err(DeliveryContractError::UnsupportedContractVersion {
            version: record.contract_version.clone(),
        });
    }
    if record.batch_id.trim().is_empty() {
        return Err(DeliveryContractError::EmptyRequiredField { field: "batch_id" });
    }
    if record.album_title.trim().is_empty() {
        return Err(DeliveryContractError::EmptyRequiredField {
            field: "album_title",
        });
    }
    if record.track_bindings.is_empty() || record.track_bindings.len() > MAX_ALBUM_TRACKS {
        return Err(DeliveryContractError::TrackCountOutOfRange {
            count: record.track_bindings.len(),
        });
    }

    let mut seen_slots = BTreeSet::new();
    let mut seen_tracks = BTreeSet::new();
    let mut severities = Vec::with_capacity(record.track_bindings.len());

    for binding in &record.track_bindings {
        if binding.track_number == 0 || usize::from(binding.track_number) > MAX_ALBUM_TRACKS {
            return Err(DeliveryContractError::InvalidTrackNumber {
                track_number: binding.track_number,
            });
        }
        if !seen_slots.insert(binding.queue_slot_id) {
            return Err(DeliveryContractError::DuplicateTrackSlotId {
                slot_id: binding.queue_slot_id,
            });
        }
        if !seen_tracks.insert(binding.track_number) {
            return Err(DeliveryContractError::DuplicateTrackNumber {
                track_number: binding.track_number,
            });
        }
        if binding.title.trim().is_empty() {
            return Err(DeliveryContractError::EmptyRequiredField { field: "title" });
        }
        for (target_code, verdict_code) in &binding.target_verdicts {
            StreamingPlatformTargetKind::from_code(target_code)?;
            ComplianceVerdictKind::from_code(verdict_code)?;
        }
        severities.push(binding.highest_severity);
    }

    let (_, _, blocker_count) = count_severities(&severities);
    if record.sign_off_state == SignOffStateKind::ApprovedForRelease && blocker_count > 0 {
        return Err(DeliveryContractError::BlockedByQcIssues { blocker_count });
    }

    let expected_overall = aggregate_verdict_from_severities(&severities);
    if record.overall_verdict != expected_overall
        && severity_to_compliance(QcIssueSeverityKind::Blocker) != record.overall_verdict
    {
        return Err(DeliveryContractError::DigestMismatch {
            field: "overall_verdict",
            expected: expected_overall.code().to_owned(),
            actual: record.overall_verdict.code().to_owned(),
        });
    }

    validate_ddp_manifest(&record.ddp_manifest)?;

    if !is_lower_hex_with_len(&record.payload_fnv1a64_hex, 16) {
        return Err(DeliveryContractError::InvalidDigestFormat {
            field: "payload_fnv1a64_hex",
            expected_hex_len: 16,
        });
    }
    if !is_lower_hex_with_len(&record.payload_sha256_hex, 64) {
        return Err(DeliveryContractError::InvalidDigestFormat {
            field: "payload_sha256_hex",
            expected_hex_len: 64,
        });
    }

    let (expected_fnv, expected_sha) = compute_record_digests(record);
    if record.payload_fnv1a64_hex != expected_fnv {
        return Err(DeliveryContractError::DigestMismatch {
            field: "payload_fnv1a64_hex",
            expected: expected_fnv,
            actual: record.payload_fnv1a64_hex.clone(),
        });
    }
    if record.payload_sha256_hex != expected_sha {
        return Err(DeliveryContractError::DigestMismatch {
            field: "payload_sha256_hex",
            expected: expected_sha,
            actual: record.payload_sha256_hex.clone(),
        });
    }
    Ok(())
}

pub fn to_canonical_json(record: &BatchDeliverySealRecord) -> String {
    let mut out = String::new();
    out.push('{');
    push_kv_str(&mut out, "album_title", &record.album_title, true);
    push_kv_str(&mut out, "batch_id", &record.batch_id, false);
    push_kv_str(
        &mut out,
        "contract_version",
        &record.contract_version,
        false,
    );
    out.push_str(",\"ddp_manifest\":");
    push_ddp_manifest_json(&mut out, &record.ddp_manifest);
    push_kv_str(
        &mut out,
        "overall_verdict",
        record.overall_verdict.code(),
        false,
    );
    push_kv_str(
        &mut out,
        "payload_fnv1a64_hex",
        &record.payload_fnv1a64_hex,
        false,
    );
    push_kv_str(
        &mut out,
        "payload_sha256_hex",
        &record.payload_sha256_hex,
        false,
    );
    push_kv_str(
        &mut out,
        "sign_off_state",
        record.sign_off_state.code(),
        false,
    );
    out.push_str(",\"track_bindings\":[");
    for (idx, binding) in record.track_bindings.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        push_track_binding_json(&mut out, binding);
    }
    out.push_str("]}");
    out
}

fn push_escaped_str(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_kv_str(out: &mut String, key: &str, value: &str, first: bool) {
    if !first {
        out.push(',');
    }
    push_escaped_str(out, key);
    out.push(':');
    push_escaped_str(out, value);
}

fn push_kv_opt_str(out: &mut String, key: &str, value: Option<&str>, first: bool) {
    if !first {
        out.push(',');
    }
    push_escaped_str(out, key);
    out.push(':');
    match value {
        Some(v) => push_escaped_str(out, v),
        None => out.push_str("null"),
    }
}

fn push_kv_u64(out: &mut String, key: &str, value: u64, first: bool) {
    if !first {
        out.push(',');
    }
    push_escaped_str(out, key);
    out.push(':');
    out.push_str(&value.to_string());
}

fn push_ddp_manifest_json(out: &mut String, manifest: &DdpManifestSnapshot) {
    out.push('{');
    push_kv_str(out, "ddp_version", &manifest.ddp_version, true);
    out.push_str(",\"entries\":{");
    for (idx, (key, entry)) in manifest.entries.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        push_escaped_str(out, key);
        out.push_str(":{");
        push_kv_str(out, "crc32_hex", &entry.crc32_hex, true);
        push_kv_str(out, "file_name", &entry.file_name, false);
        push_kv_opt_str(
            out,
            "md5_sidecar_hex",
            entry.md5_sidecar_hex.as_deref(),
            false,
        );
        push_kv_str(out, "sha256_hex", &entry.sha256_hex, false);
        push_kv_u64(out, "size_bytes", entry.size_bytes, false);
        out.push('}');
    }
    out.push('}');
    push_kv_str(out, "manifest_sha256", &manifest.manifest_sha256, false);
    out.push('}');
}

fn push_track_binding_json(out: &mut String, binding: &BatchDeliveryTrackBinding) {
    out.push('{');
    push_kv_str(
        out,
        "highest_severity",
        binding.highest_severity.code(),
        true,
    );
    push_kv_opt_str(out, "isrc", binding.isrc.as_deref(), false);
    push_kv_u64(out, "queue_slot_id", binding.queue_slot_id, false);
    out.push_str(",\"target_verdicts\":{");
    for (idx, (k, v)) in binding.target_verdicts.iter().enumerate() {
        push_kv_str(out, k, v, idx == 0);
    }
    out.push('}');
    push_kv_str(out, "title", &binding.title, false);
    push_kv_u64(out, "track_number", u64::from(binding.track_number), false);
    out.push('}');
}

#[derive(Debug, Clone)]
enum JsonVal {
    Null,
    Str(String),
    Num(u64),
    Arr(Vec<JsonVal>),
    Obj(BTreeMap<String, JsonVal>),
}

struct JsonParser<'a> {
    input: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            input: text.as_bytes(),
            pos: 0,
        }
    }

    fn err(reason: &str) -> DeliveryContractError {
        DeliveryContractError::JsonFormatError {
            reason: reason.to_owned(),
        }
    }

    fn skip_ws(&mut self) {
        while let Some(&b) = self.input.get(self.pos) {
            if matches!(b, b' ' | b'\n' | b'\r' | b'\t') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.input.get(self.pos).copied()
    }

    fn expect_byte(&mut self, expected: u8) -> Result<(), DeliveryContractError> {
        self.skip_ws();
        match self.peek() {
            Some(b) if b == expected => {
                self.pos += 1;
                Ok(())
            }
            _ => Err(Self::err("缺少预期分隔符")),
        }
    }

    fn parse_val(&mut self) -> Result<JsonVal, DeliveryContractError> {
        self.skip_ws();
        match self.peek() {
            Some(b'"') => self.parse_str().map(JsonVal::Str),
            Some(b'{') => self.parse_obj().map(JsonVal::Obj),
            Some(b'[') => self.parse_arr().map(JsonVal::Arr),
            Some(b'n') => self.parse_null(),
            Some(b) if b.is_ascii_digit() => self.parse_u64().map(JsonVal::Num),
            _ => Err(Self::err("遇到非法 JSON 值")),
        }
    }

    fn parse_null(&mut self) -> Result<JsonVal, DeliveryContractError> {
        let slice = self
            .input
            .get(self.pos..self.pos + 4)
            .ok_or_else(|| Self::err("null 字面量不完整"))?;
        if slice == b"null" {
            self.pos += 4;
            Ok(JsonVal::Null)
        } else {
            Err(Self::err("非法的 null 字面量"))
        }
    }

    fn parse_u64(&mut self) -> Result<u64, DeliveryContractError> {
        let start = self.pos;
        while let Some(&b) = self.input.get(self.pos) {
            if b.is_ascii_digit() {
                self.pos += 1;
            } else {
                break;
            }
        }
        let slice = self
            .input
            .get(start..self.pos)
            .ok_or_else(|| Self::err("整数范围无效"))?;
        let s = std::str::from_utf8(slice).map_err(|_| Self::err("整数不是合法 UTF-8"))?;
        s.parse::<u64>()
            .map_err(|_| Self::err("整数解析失败或超出范围"))
    }

    fn parse_str(&mut self) -> Result<String, DeliveryContractError> {
        self.expect_byte(b'"')?;
        let mut out = String::new();
        while self.pos < self.input.len() {
            let b = self.input[self.pos];
            self.pos += 1;
            if b == b'"' {
                return Ok(out);
            }
            if b == b'\\' {
                let esc = self
                    .input
                    .get(self.pos)
                    .copied()
                    .ok_or_else(|| Self::err("转义序列不完整"))?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let hex_slice = self
                            .input
                            .get(self.pos..self.pos + 4)
                            .ok_or_else(|| Self::err("unicode 转义序列长度不足"))?;
                        self.pos += 4;
                        let hex_str = std::str::from_utf8(hex_slice)
                            .map_err(|_| Self::err("unicode 转义字符编码非法"))?;
                        let code = u32::from_str_radix(hex_str, 16)
                            .map_err(|_| Self::err("unicode 十六进制值非法"))?;
                        let ch =
                            char::from_u32(code).ok_or_else(|| Self::err("unicode 标量值非法"))?;
                        out.push(ch);
                    }
                    _ => return Err(Self::err("不支持的转义字符")),
                }
            } else {
                self.pos -= 1;
                let rest = self
                    .input
                    .get(self.pos..)
                    .ok_or_else(|| Self::err("字符串读取越界"))?;
                let s = std::str::from_utf8(rest)
                    .map_err(|_| Self::err("字符串包含非法 UTF-8 字节"))?;
                let ch = s.chars().next().ok_or_else(|| Self::err("字符串未闭合"))?;
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        Err(Self::err("字符串缺少闭合引号"))
    }

    fn parse_arr(&mut self) -> Result<Vec<JsonVal>, DeliveryContractError> {
        self.expect_byte(b'[')?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(items);
        }
        loop {
            items.push(self.parse_val()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(items);
                }
                _ => return Err(Self::err("数组缺少逗号或闭合方括号")),
            }
        }
    }

    fn parse_obj(&mut self) -> Result<BTreeMap<String, JsonVal>, DeliveryContractError> {
        self.expect_byte(b'{')?;
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(map);
        }
        loop {
            self.skip_ws();
            let key = self.parse_str()?;
            self.expect_byte(b':')?;
            let val = self.parse_val()?;
            map.insert(key, val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(map);
                }
                _ => return Err(Self::err("对象缺少逗号或闭合花括号")),
            }
        }
    }
}

fn take_str(obj: &BTreeMap<String, JsonVal>, key: &str) -> Result<String, DeliveryContractError> {
    match obj.get(key) {
        Some(JsonVal::Str(s)) => Ok(s.clone()),
        _ => Err(JsonParser::err("缺少必需字符串字段")),
    }
}

fn take_opt_str(
    obj: &BTreeMap<String, JsonVal>,
    key: &str,
) -> Result<Option<String>, DeliveryContractError> {
    match obj.get(key) {
        Some(JsonVal::Str(s)) => Ok(Some(s.clone())),
        Some(JsonVal::Null) | None => Ok(None),
        _ => Err(JsonParser::err("可选字符串字段类型非法")),
    }
}

fn take_u64(obj: &BTreeMap<String, JsonVal>, key: &str) -> Result<u64, DeliveryContractError> {
    match obj.get(key) {
        Some(JsonVal::Num(n)) => Ok(*n),
        _ => Err(JsonParser::err("缺少必需整数字段")),
    }
}

fn take_obj<'a>(
    obj: &'a BTreeMap<String, JsonVal>,
    key: &str,
) -> Result<&'a BTreeMap<String, JsonVal>, DeliveryContractError> {
    match obj.get(key) {
        Some(JsonVal::Obj(m)) => Ok(m),
        _ => Err(JsonParser::err("缺少必需对象字段")),
    }
}

fn take_arr<'a>(
    obj: &'a BTreeMap<String, JsonVal>,
    key: &str,
) -> Result<&'a Vec<JsonVal>, DeliveryContractError> {
    match obj.get(key) {
        Some(JsonVal::Arr(a)) => Ok(a),
        _ => Err(JsonParser::err("缺少必需数组字段")),
    }
}

pub fn from_canonical_json(input: &str) -> Result<BatchDeliverySealRecord, DeliveryContractError> {
    let mut parser = JsonParser::new(input);
    let root = match parser.parse_val()? {
        JsonVal::Obj(m) => m,
        _ => return Err(JsonParser::err("根节点必须为 JSON 对象")),
    };
    parser.skip_ws();
    if parser.pos != parser.input.len() {
        return Err(JsonParser::err("JSON 末尾存在多余字符"));
    }

    let contract_version = take_str(&root, "contract_version")?;
    let batch_id = take_str(&root, "batch_id")?;
    let album_title = take_str(&root, "album_title")?;
    let sign_off_state = SignOffStateKind::from_code(&take_str(&root, "sign_off_state")?)?;
    let overall_verdict = ComplianceVerdictKind::from_code(&take_str(&root, "overall_verdict")?)?;
    let payload_fnv1a64_hex = take_str(&root, "payload_fnv1a64_hex")?;
    let payload_sha256_hex = take_str(&root, "payload_sha256_hex")?;

    let ddp_obj = take_obj(&root, "ddp_manifest")?;
    let ddp_version = take_str(ddp_obj, "ddp_version")?;
    let manifest_sha256 = take_str(ddp_obj, "manifest_sha256")?;
    let entries_obj = take_obj(ddp_obj, "entries")?;
    let mut entries = BTreeMap::new();
    for (key, val) in entries_obj {
        let entry_obj = match val {
            JsonVal::Obj(m) => m,
            _ => return Err(JsonParser::err("DDP 清单条目必须为对象")),
        };
        entries.insert(
            key.clone(),
            DdpFileDigestEntry {
                file_name: take_str(entry_obj, "file_name")?,
                size_bytes: take_u64(entry_obj, "size_bytes")?,
                crc32_hex: take_str(entry_obj, "crc32_hex")?,
                sha256_hex: take_str(entry_obj, "sha256_hex")?,
                md5_sidecar_hex: take_opt_str(entry_obj, "md5_sidecar_hex")?,
            },
        );
    }

    let bindings_arr = take_arr(&root, "track_bindings")?;
    let mut track_bindings = Vec::with_capacity(bindings_arr.len());
    for item in bindings_arr {
        let obj = match item {
            JsonVal::Obj(m) => m,
            _ => return Err(JsonParser::err("曲目绑定条目必须为对象")),
        };
        let track_num_u64 = take_u64(obj, "track_number")?;
        let track_number = u8::try_from(track_num_u64)
            .map_err(|_| DeliveryContractError::InvalidTrackNumber { track_number: 255 })?;
        let verdicts_obj = take_obj(obj, "target_verdicts")?;
        let mut target_verdicts = BTreeMap::new();
        for (k, v) in verdicts_obj {
            let s = match v {
                JsonVal::Str(s) => s.clone(),
                _ => return Err(JsonParser::err("平台裁决值必须为字符串")),
            };
            target_verdicts.insert(k.clone(), s);
        }
        let highest_severity = QcIssueSeverityKind::from_code(&take_str(obj, "highest_severity")?)?;
        track_bindings.push(BatchDeliveryTrackBinding {
            queue_slot_id: take_u64(obj, "queue_slot_id")?,
            track_number,
            title: take_str(obj, "title")?,
            isrc: take_opt_str(obj, "isrc")?,
            target_verdicts,
            highest_severity,
        });
    }

    let record = BatchDeliverySealRecord {
        contract_version,
        batch_id,
        album_title,
        sign_off_state,
        overall_verdict,
        track_bindings,
        ddp_manifest: DdpManifestSnapshot {
            ddp_version,
            entries,
            manifest_sha256,
        },
        payload_fnv1a64_hex,
        payload_sha256_hex,
    };
    validate_seal_record(&record)?;
    Ok(record)
}
