use std::collections::BTreeMap;

use unbound_daw_core::encrypted_archive_stem::{
    ArchiveCryptoError, ArchiveEntry, DeterministicStemManifest, EncryptedArchiveEngine,
    EncryptedContainerHeader, KdfProfile, MIN_KDF_ITERATIONS, MIN_PASSPHRASE_LEN, StemDescriptor,
    StemRole,
};

pub const DEFAULT_CHUNK_SIZE_BYTES: u32 = 65_536;
pub const DEFAULT_STANDARD_KDF_ITERATIONS: u32 = 100_000;
pub const DEFAULT_HIGH_SECURITY_KDF_ITERATIONS: u32 = 300_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryWizardStep {
    SelectStemsAndFormat,
    ConfigureEncryption,
    VerifyManifestAndSeal,
    CompletedReceipt,
}

impl DeliveryWizardStep {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::SelectStemsAndFormat => "选择分轨与格式",
            Self::ConfigureEncryption => "配置加密参数",
            Self::VerifyManifestAndSeal => "校验清单并封包",
            Self::CompletedReceipt => "交付回执完成",
        }
    }

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::SelectStemsAndFormat => 0,
            Self::ConfigureEncryption => 1,
            Self::VerifyManifestAndSeal => 2,
            Self::CompletedReceipt => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PassphraseStrengthLevel {
    TooShort,
    Fair,
    Strong,
    CommercialGrade,
}

impl PassphraseStrengthLevel {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::TooShort => "口令过短（已阻断封包）",
            Self::Fair => "强度一般",
            Self::Strong => "强度良好",
            Self::CommercialGrade => "商业交付级",
        }
    }

    #[must_use]
    pub const fn blocks_seal(self) -> bool {
        matches!(self, Self::TooShort)
    }
}

#[must_use]
pub fn evaluate_passphrase_strength(passphrase: &[u8]) -> PassphraseStrengthLevel {
    if passphrase.len() < MIN_PASSPHRASE_LEN {
        return PassphraseStrengthLevel::TooShort;
    }

    let mut has_lower = false;
    let mut has_upper = false;
    let mut has_digit = false;
    let mut has_symbol = false;

    for &byte in passphrase {
        if byte.is_ascii_lowercase() {
            has_lower = true;
        } else if byte.is_ascii_uppercase() {
            has_upper = true;
        } else if byte.is_ascii_digit() {
            has_digit = true;
        } else {
            has_symbol = true;
        }
    }

    let classes =
        u8::from(has_lower) + u8::from(has_upper) + u8::from(has_digit) + u8::from(has_symbol);

    if passphrase.len() >= 16 && classes >= 3 {
        PassphraseStrengthLevel::CommercialGrade
    } else if passphrase.len() >= 12 && classes >= 2 {
        PassphraseStrengthLevel::Strong
    } else {
        PassphraseStrengthLevel::Fair
    }
}

#[must_use]
pub const fn stem_role_label_zh(role: StemRole) -> &'static str {
    match role {
        StemRole::Drums => "鼓组",
        StemRole::Bass => "贝斯",
        StemRole::Music => "配乐",
        StemRole::LeadVocal => "主唱人声",
        StemRole::BackingVocal => "和声人声",
        StemRole::FxAndSfx => "效果与音效",
        StemRole::Dialogue => "对白",
        StemRole::FullMixReference => "完整混音参考",
        StemRole::Custom(_) => "自定义分轨",
    }
}

#[must_use]
pub fn encode_hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(char::from(HEX[usize::from(b >> 4)]));
        out.push(char::from(HEX[usize::from(b & 0x0f)]));
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemSelectionEntry {
    pub descriptor: StemDescriptor,
    pub role_label_zh: String,
    pub selected: bool,
    pub sha256_short_hex: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkEncryptionProgress {
    pub completed_chunks: u32,
    pub total_chunks: u32,
    pub processed_bytes: u64,
    pub total_bytes: u64,
}

impl Default for ChunkEncryptionProgress {
    fn default() -> Self {
        Self {
            completed_chunks: 0,
            total_chunks: 0,
            processed_bytes: 0,
            total_bytes: 0,
        }
    }
}

impl ChunkEncryptionProgress {
    #[must_use]
    pub fn ratio(self) -> f32 {
        if self.total_chunks == 0 {
            return 0.0;
        }
        (self.completed_chunks as f32 / self.total_chunks as f32).clamp(0.0, 1.0)
    }

    #[must_use]
    pub fn status_label_zh(self) -> String {
        if self.total_chunks == 0 {
            return "等待开始分片加密".to_owned();
        }
        if self.completed_chunks >= self.total_chunks {
            return format!(
                "分片加密完成（{}/{}，共 {} 字节）",
                self.completed_chunks, self.total_chunks, self.total_bytes
            );
        }
        format!(
            "正在分片加密（{}/{}，已处理 {} / {} 字节）",
            self.completed_chunks, self.total_chunks, self.processed_bytes, self.total_bytes
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfflineMerkleVerificationResult {
    pub manifest_merkle_root_hex: String,
    pub merkle_root_valid: bool,
    pub per_stem_valid: BTreeMap<String, bool>,
    pub passed_count: usize,
    pub failed_count: usize,
    pub summary_zh: String,
}

impl OfflineMerkleVerificationResult {
    #[must_use]
    pub fn all_passed(&self) -> bool {
        self.merkle_root_valid && self.failed_count == 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EncryptedArchiveBridgeError {
    NoStemSelected,
    PassphraseTooShort { min_len: usize, actual_len: usize },
    InvalidChunkSize(u32),
    MissingStemPayload(String),
    CoreError(ArchiveCryptoError),
}

impl EncryptedArchiveBridgeError {
    #[must_use]
    pub fn message_zh(&self) -> String {
        match self {
            Self::NoStemSelected => "请至少选择一个待交付分轨后再继续操作".to_owned(),
            Self::PassphraseTooShort {
                min_len,
                actual_len,
            } => format!(
                "加密口令长度不足：当前 {actual_len} 字节，至少需要 {min_len} 字节，已阻断封包"
            ),
            Self::InvalidChunkSize(size) => {
                format!("分片大小无效（{size} 字节），必须大于 0")
            }
            Self::MissingStemPayload(stem_id) => {
                format!("缺少分轨音频负载数据：{stem_id}")
            }
            Self::CoreError(err) => match err {
                ArchiveCryptoError::InvalidMagic => "归档容器魔数校验失败".to_owned(),
                ArchiveCryptoError::UnsupportedFormatVersion(ver) => {
                    format!("不支持的归档容器版本：{ver}")
                }
                ArchiveCryptoError::AuthenticationTagMismatch => {
                    "认证标签校验失败：口令错误或密文已被篡改".to_owned()
                }
                ArchiveCryptoError::TruncatedContainer => "归档容器数据不完整或已截断".to_owned(),
                ArchiveCryptoError::InvalidPathTraversal(path) => {
                    format!("检测到非法路径穿越：{path}")
                }
                ArchiveCryptoError::DuplicateLogicalPath(path) => {
                    format!("检测到重复的逻辑路径：{path}")
                }
                ArchiveCryptoError::MerkleRootMismatch => {
                    "离线清单 Merkle 根哈希校验不匹配".to_owned()
                }
                ArchiveCryptoError::WeakPassphrase {
                    min_len,
                    actual_len,
                } => format!("加密口令长度不足：当前 {actual_len} 字节，至少需要 {min_len} 字节"),
                ArchiveCryptoError::InvalidKdfIterations(iter) => {
                    format!("密钥派生迭代次数超出允许范围：{iter}")
                }
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EncryptedArchiveBridgeSnapshot {
    pub step: DeliveryWizardStep,
    pub project_title: String,
    pub client_reference_code: String,
    pub encryption_enabled: bool,
    pub high_security_kdf: bool,
    pub kdf_iterations: u32,
    pub passphrase_strength: PassphraseStrengthLevel,
    pub chunk_size_bytes: u32,
    pub selected_stem_count: usize,
    pub total_stem_count: usize,
    pub stems: Vec<StemSelectionEntry>,
    pub progress: ChunkEncryptionProgress,
    pub merkle_root_hex: String,
    pub last_verification: Option<OfflineMerkleVerificationResult>,
    pub can_start_seal: bool,
    pub status_message_zh: String,
    pub has_error: bool,
}

#[derive(Debug, Clone)]
pub struct EncryptedArchiveBridge {
    step: DeliveryWizardStep,
    project_title: String,
    client_reference_code: String,
    encryption_enabled: bool,
    high_security_kdf: bool,
    kdf_iterations: u32,
    passphrase_strength: PassphraseStrengthLevel,
    chunk_size_bytes: u32,
    stems: BTreeMap<String, StemSelectionEntry>,
    progress: ChunkEncryptionProgress,
    merkle_root_hex: String,
    last_verification: Option<OfflineMerkleVerificationResult>,
    status_message_zh: String,
    has_error: bool,
}

impl EncryptedArchiveBridge {
    #[must_use]
    pub fn new(project_title: String, client_reference_code: String) -> Self {
        Self {
            step: DeliveryWizardStep::SelectStemsAndFormat,
            project_title,
            client_reference_code,
            encryption_enabled: true,
            high_security_kdf: false,
            kdf_iterations: DEFAULT_STANDARD_KDF_ITERATIONS,
            passphrase_strength: PassphraseStrengthLevel::TooShort,
            chunk_size_bytes: DEFAULT_CHUNK_SIZE_BYTES,
            stems: BTreeMap::new(),
            progress: ChunkEncryptionProgress::default(),
            merkle_root_hex: String::new(),
            last_verification: None,
            status_message_zh: "请选择要打包交付的分轨清单".to_owned(),
            has_error: false,
        }
    }

    pub fn register_stem(&mut self, descriptor: StemDescriptor, selected: bool) {
        let short_hex = encode_hex_lower(&descriptor.payload_sha256[..6]);
        let role_label_zh = stem_role_label_zh(descriptor.role).to_owned();
        let stem_id = descriptor.stem_id.clone();
        self.stems.insert(
            stem_id,
            StemSelectionEntry {
                descriptor,
                role_label_zh,
                selected,
                sha256_short_hex: short_hex,
            },
        );
    }

    pub fn toggle_stem_selection(&mut self, stem_id: &str) -> bool {
        if let Some(entry) = self.stems.get_mut(stem_id) {
            entry.selected = !entry.selected;
            let count = self.selected_stem_count();
            self.status_message_zh = format!("已选择 {count} 条分轨用于归档交付");
            self.has_error = false;
            return true;
        }
        false
    }

    #[must_use]
    pub fn selected_stem_count(&self) -> usize {
        self.stems.values().filter(|entry| entry.selected).count()
    }

    pub fn set_encryption_enabled(&mut self, enabled: bool) {
        self.encryption_enabled = enabled;
        self.has_error = false;
        self.status_message_zh = if enabled {
            "已启用商业级认证加密归档".to_owned()
        } else {
            "已关闭容器加密，仅生成离线校验清单".to_owned()
        };
    }

    pub fn set_high_security_kdf(&mut self, high_security: bool, iterations: u32) {
        self.high_security_kdf = high_security;
        self.kdf_iterations = iterations.max(MIN_KDF_ITERATIONS);
        self.has_error = false;
        self.status_message_zh = if high_security {
            format!("已切换至高安全密钥派生（{} 次迭代）", self.kdf_iterations)
        } else {
            format!("已切换至标准密钥派生（{} 次迭代）", self.kdf_iterations)
        };
    }

    pub fn set_chunk_size_bytes(
        &mut self,
        chunk_size_bytes: u32,
    ) -> Result<(), EncryptedArchiveBridgeError> {
        if chunk_size_bytes == 0 {
            let err = EncryptedArchiveBridgeError::InvalidChunkSize(chunk_size_bytes);
            self.status_message_zh = err.message_zh();
            self.has_error = true;
            return Err(err);
        }
        self.chunk_size_bytes = chunk_size_bytes;
        self.has_error = false;
        self.status_message_zh = format!("已更新分片加密大小：{chunk_size_bytes} 字节");
        Ok(())
    }

    pub fn update_passphrase_strength(&mut self, passphrase: &[u8]) -> PassphraseStrengthLevel {
        let level = evaluate_passphrase_strength(passphrase);
        self.passphrase_strength = level;
        self.has_error = self.encryption_enabled && level.blocks_seal();
        self.status_message_zh = format!("口令强度评估：{}", level.label_zh());
        level
    }

    pub fn go_to_step(
        &mut self,
        target: DeliveryWizardStep,
    ) -> Result<(), EncryptedArchiveBridgeError> {
        if target.index() > DeliveryWizardStep::SelectStemsAndFormat.index()
            && self.selected_stem_count() == 0
        {
            let err = EncryptedArchiveBridgeError::NoStemSelected;
            self.status_message_zh = err.message_zh();
            self.has_error = true;
            return Err(err);
        }

        if target.index() >= DeliveryWizardStep::VerifyManifestAndSeal.index()
            && self.encryption_enabled
            && self.passphrase_strength.blocks_seal()
        {
            let err = EncryptedArchiveBridgeError::PassphraseTooShort {
                min_len: MIN_PASSPHRASE_LEN,
                actual_len: 0,
            };
            self.status_message_zh = err.message_zh();
            self.has_error = true;
            return Err(err);
        }

        self.step = target;
        self.has_error = false;
        self.status_message_zh = format!("当前步骤：{}", target.label_zh());
        Ok(())
    }

    #[must_use]
    pub fn can_start_seal(&self) -> bool {
        if self.selected_stem_count() == 0 {
            return false;
        }
        if self.encryption_enabled && self.passphrase_strength.blocks_seal() {
            return false;
        }
        self.chunk_size_bytes > 0
    }

    pub fn build_selected_manifest(
        &mut self,
        delivery_timestamp_unix_s: u64,
        extra_metadata: BTreeMap<String, String>,
    ) -> Result<DeterministicStemManifest, EncryptedArchiveBridgeError> {
        let selected: Vec<StemDescriptor> = self
            .stems
            .values()
            .filter(|entry| entry.selected)
            .map(|entry| entry.descriptor.clone())
            .collect();

        if selected.is_empty() {
            let err = EncryptedArchiveBridgeError::NoStemSelected;
            self.status_message_zh = err.message_zh();
            self.has_error = true;
            return Err(err);
        }

        let manifest = EncryptedArchiveEngine::build_deterministic_stem_manifest(
            &self.project_title,
            &self.client_reference_code,
            delivery_timestamp_unix_s,
            selected,
            extra_metadata,
        )
        .map_err(|core_err| {
            let err = EncryptedArchiveBridgeError::CoreError(core_err);
            self.status_message_zh = err.message_zh();
            self.has_error = true;
            err
        })?;

        self.merkle_root_hex = encode_hex_lower(&manifest.manifest_merkle_root);
        self.has_error = false;
        self.status_message_zh =
            format!("已生成确定性分轨清单（共 {} 条分轨）", manifest.stems.len());
        Ok(manifest)
    }

    pub fn seal_selected_stems(
        &mut self,
        payloads: &BTreeMap<String, Vec<u8>>,
        passphrase: &[u8],
        salt: [u8; 16],
        base_nonce: [u8; 12],
    ) -> Result<(EncryptedContainerHeader, Vec<u8>), EncryptedArchiveBridgeError> {
        if self.selected_stem_count() == 0 {
            let err = EncryptedArchiveBridgeError::NoStemSelected;
            self.status_message_zh = err.message_zh();
            self.has_error = true;
            return Err(err);
        }

        let strength = evaluate_passphrase_strength(passphrase);
        self.passphrase_strength = strength;
        if strength.blocks_seal() {
            let err = EncryptedArchiveBridgeError::PassphraseTooShort {
                min_len: MIN_PASSPHRASE_LEN,
                actual_len: passphrase.len(),
            };
            self.status_message_zh = err.message_zh();
            self.has_error = true;
            return Err(err);
        }

        if self.chunk_size_bytes == 0 {
            let err = EncryptedArchiveBridgeError::InvalidChunkSize(0);
            self.status_message_zh = err.message_zh();
            self.has_error = true;
            return Err(err);
        }

        let mut entries = Vec::new();
        let mut total_bytes: u64 = 0;

        for (stem_id, stem) in &self.stems {
            if !stem.selected {
                continue;
            }
            let Some(bytes) = payloads.get(stem_id) else {
                let err = EncryptedArchiveBridgeError::MissingStemPayload(stem_id.clone());
                self.status_message_zh = err.message_zh();
                self.has_error = true;
                return Err(err);
            };
            total_bytes = total_bytes.saturating_add(bytes.len() as u64);
            entries.push(ArchiveEntry {
                logical_path: stem.descriptor.relative_path.clone(),
                payload: bytes.clone(),
            });
        }

        let chunk_size = u64::from(self.chunk_size_bytes);
        let total_chunks = if total_bytes == 0 {
            1
        } else {
            total_bytes.div_ceil(chunk_size) as u32
        };

        self.progress = ChunkEncryptionProgress {
            completed_chunks: 0,
            total_chunks,
            processed_bytes: 0,
            total_bytes,
        };

        let kdf = if self.high_security_kdf {
            KdfProfile::Pbkdf2HmacSha256HighSecurity {
                iterations: self.kdf_iterations,
            }
        } else {
            KdfProfile::Pbkdf2HmacSha256Standard {
                iterations: self.kdf_iterations,
            }
        };

        let (header, blob) = EncryptedArchiveEngine::seal_container(
            &entries,
            passphrase,
            salt,
            base_nonce,
            kdf,
            self.chunk_size_bytes,
        )
        .map_err(|core_err| {
            let err = EncryptedArchiveBridgeError::CoreError(core_err);
            self.status_message_zh = err.message_zh();
            self.has_error = true;
            err
        })?;

        self.progress = ChunkEncryptionProgress {
            completed_chunks: total_chunks,
            total_chunks,
            processed_bytes: total_bytes,
            total_bytes,
        };
        self.merkle_root_hex = encode_hex_lower(&header.plaintext_merkle_root);
        self.step = DeliveryWizardStep::CompletedReceipt;
        self.has_error = false;
        self.status_message_zh = format!(
            "加密归档封包完成：{} 条分轨，密文 {} 字节",
            header.entry_count,
            blob.len()
        );
        Ok((header, blob))
    }

    pub fn verify_offline_manifest(
        &mut self,
        manifest: &DeterministicStemManifest,
        payloads: &BTreeMap<String, Vec<u8>>,
    ) -> OfflineMerkleVerificationResult {
        let root_hex = encode_hex_lower(&manifest.manifest_merkle_root);
        let result = match EncryptedArchiveEngine::verify_stem_bundle(manifest, payloads) {
            Ok(per_stem_valid) => {
                let passed_count = per_stem_valid.values().filter(|&&ok| ok).count();
                let failed_count = per_stem_valid.len().saturating_sub(passed_count);
                let summary_zh = if failed_count == 0 {
                    format!("离线清单校验通过：{passed_count} 条分轨完整一致")
                } else {
                    format!(
                        "离线清单校验异常：{passed_count} 条通过，{failed_count} 条缺失或被篡改"
                    )
                };
                self.has_error = failed_count > 0;
                OfflineMerkleVerificationResult {
                    manifest_merkle_root_hex: root_hex,
                    merkle_root_valid: true,
                    per_stem_valid,
                    passed_count,
                    failed_count,
                    summary_zh,
                }
            }
            Err(err) => {
                let bridge_err = EncryptedArchiveBridgeError::CoreError(err);
                self.has_error = true;
                OfflineMerkleVerificationResult {
                    manifest_merkle_root_hex: root_hex,
                    merkle_root_valid: false,
                    per_stem_valid: BTreeMap::new(),
                    passed_count: 0,
                    failed_count: manifest.stems.len(),
                    summary_zh: bridge_err.message_zh(),
                }
            }
        };

        self.merkle_root_hex = result.manifest_merkle_root_hex.clone();
        self.status_message_zh = result.summary_zh.clone();
        self.last_verification = Some(result.clone());
        result
    }

    pub fn reset_wizard(&mut self) {
        self.step = DeliveryWizardStep::SelectStemsAndFormat;
        self.encryption_enabled = true;
        self.high_security_kdf = false;
        self.kdf_iterations = DEFAULT_STANDARD_KDF_ITERATIONS;
        self.passphrase_strength = PassphraseStrengthLevel::TooShort;
        self.chunk_size_bytes = DEFAULT_CHUNK_SIZE_BYTES;
        self.progress = ChunkEncryptionProgress::default();
        self.merkle_root_hex.clear();
        self.last_verification = None;
        self.status_message_zh = "已重置交付向导，请重新选择分轨清单".to_owned();
        self.has_error = false;
    }

    #[must_use]
    pub fn snapshot(&self) -> EncryptedArchiveBridgeSnapshot {
        let stems: Vec<StemSelectionEntry> = self.stems.values().cloned().collect();
        let selected_stem_count = self.selected_stem_count();
        EncryptedArchiveBridgeSnapshot {
            step: self.step,
            project_title: self.project_title.clone(),
            client_reference_code: self.client_reference_code.clone(),
            encryption_enabled: self.encryption_enabled,
            high_security_kdf: self.high_security_kdf,
            kdf_iterations: self.kdf_iterations,
            passphrase_strength: self.passphrase_strength,
            chunk_size_bytes: self.chunk_size_bytes,
            selected_stem_count,
            total_stem_count: stems.len(),
            stems,
            progress: self.progress,
            merkle_root_hex: self.merkle_root_hex.clone(),
            last_verification: self.last_verification.clone(),
            can_start_seal: self.can_start_seal(),
            status_message_zh: self.status_message_zh.clone(),
            has_error: self.has_error,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_salt() -> [u8; 16] {
        [
            0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee,
            0xff, 0x01,
        ]
    }

    fn test_nonce() -> [u8; 12] {
        [
            0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b,
        ]
    }

    fn sample_stem(id: &str, path: &str, role: StemRole, payload: &[u8]) -> StemDescriptor {
        StemDescriptor {
            stem_id: id.to_owned(),
            display_name: format!("分轨-{id}"),
            role,
            relative_path: path.to_owned(),
            sample_rate_hz: 48_000,
            bit_depth: 24,
            channel_count: 2,
            duration_frames: 48_000,
            integrated_lufs: -14.0,
            true_peak_dbtp: -1.0,
            payload_sha256: EncryptedArchiveEngine::sha256_digest(payload),
            payload_byte_len: payload.len() as u64,
        }
    }

    fn make_bridge_with_two_stems() -> (EncryptedArchiveBridge, BTreeMap<String, Vec<u8>>) {
        let mut bridge =
            EncryptedArchiveBridge::new("商业母带项目".to_owned(), "REF-1026".to_owned());
        let drums = vec![0x3au8; 200];
        let vocal = vec![0x7fu8; 150];
        bridge.register_stem(
            sample_stem("drums", "stems/01_drums.wav", StemRole::Drums, &drums),
            true,
        );
        bridge.register_stem(
            sample_stem("vocal", "stems/02_vocal.wav", StemRole::LeadVocal, &vocal),
            true,
        );
        let mut payloads = BTreeMap::new();
        payloads.insert("drums".to_owned(), drums);
        payloads.insert("vocal".to_owned(), vocal);
        (bridge, payloads)
    }

    #[test]
    fn wizard_default_state_and_chinese_labels() {
        let bridge = EncryptedArchiveBridge::new("专辑交付".to_owned(), "CLI-01".to_owned());
        let snap = bridge.snapshot();
        assert_eq!(snap.step, DeliveryWizardStep::SelectStemsAndFormat);
        assert_eq!(snap.step.label_zh(), "选择分轨与格式");
        assert!(snap.encryption_enabled);
        assert_eq!(snap.passphrase_strength, PassphraseStrengthLevel::TooShort);
        assert!(!snap.can_start_seal);
        assert_eq!(stem_role_label_zh(StemRole::Drums), "鼓组");
        assert_eq!(
            stem_role_label_zh(StemRole::FullMixReference),
            "完整混音参考"
        );
    }

    #[test]
    fn passphrase_strength_evaluation_levels() {
        assert_eq!(
            evaluate_passphrase_strength(b"short"),
            PassphraseStrengthLevel::TooShort
        );
        assert!(PassphraseStrengthLevel::TooShort.blocks_seal());
        assert_eq!(
            evaluate_passphrase_strength(b"abcdefgh"),
            PassphraseStrengthLevel::Fair
        );
        assert_eq!(
            evaluate_passphrase_strength(b"StudioKey2026"),
            PassphraseStrengthLevel::Strong
        );
        assert_eq!(
            evaluate_passphrase_strength(b"StudioKey#2026!Pro"),
            PassphraseStrengthLevel::CommercialGrade
        );
    }

    #[test]
    fn passphrase_too_short_blocks_seal() {
        let (mut bridge, payloads) = make_bridge_with_two_stems();
        bridge.set_high_security_kdf(false, 1_000);
        let level = bridge.update_passphrase_strength(b"12345");
        assert_eq!(level, PassphraseStrengthLevel::TooShort);
        assert!(!bridge.can_start_seal());
        assert!(matches!(
            bridge.go_to_step(DeliveryWizardStep::VerifyManifestAndSeal),
            Err(EncryptedArchiveBridgeError::PassphraseTooShort { .. })
        ));
        let res = bridge.seal_selected_stems(&payloads, b"12345", test_salt(), test_nonce());
        assert!(matches!(
            res,
            Err(EncryptedArchiveBridgeError::PassphraseTooShort { .. })
        ));
        assert!(bridge.snapshot().has_error);
    }

    #[test]
    fn no_stem_selected_blocks_seal() {
        let (mut bridge, payloads) = make_bridge_with_two_stems();
        bridge.toggle_stem_selection("drums");
        bridge.toggle_stem_selection("vocal");
        assert_eq!(bridge.selected_stem_count(), 0);
        bridge.update_passphrase_strength(b"CommercialPass#2026");
        assert!(!bridge.can_start_seal());
        assert!(matches!(
            bridge.seal_selected_stems(
                &payloads,
                b"CommercialPass#2026",
                test_salt(),
                test_nonce()
            ),
            Err(EncryptedArchiveBridgeError::NoStemSelected)
        ));
    }

    #[test]
    fn toggle_stem_selection_updates_counts_and_snapshot() {
        let (mut bridge, _) = make_bridge_with_two_stems();
        assert_eq!(bridge.selected_stem_count(), 2);
        assert!(bridge.toggle_stem_selection("drums"));
        assert_eq!(bridge.selected_stem_count(), 1);
        assert!(!bridge.toggle_stem_selection("missing"));
        let snap = bridge.snapshot();
        assert_eq!(snap.selected_stem_count, 1);
        assert_eq!(snap.total_stem_count, 2);
    }

    #[test]
    fn seal_selected_stems_roundtrip_and_progress() {
        let (mut bridge, payloads) = make_bridge_with_two_stems();
        bridge.set_high_security_kdf(false, 1_000);
        let chunk_res = bridge.set_chunk_size_bytes(100);
        assert!(chunk_res.is_ok());
        bridge.update_passphrase_strength(b"CommercialPass#2026");
        assert!(bridge.can_start_seal());

        let sealed = bridge.seal_selected_stems(
            &payloads,
            b"CommercialPass#2026",
            test_salt(),
            test_nonce(),
        );
        assert!(sealed.is_ok());
        if let Ok((header, blob)) = sealed {
            assert_eq!(header.entry_count, 2);
            let snap = bridge.snapshot();
            assert_eq!(snap.step, DeliveryWizardStep::CompletedReceipt);
            assert_eq!(snap.progress.total_chunks, 4);
            assert_eq!(snap.progress.completed_chunks, 4);
            assert!((snap.progress.ratio() - 1.0).abs() < f32::EPSILON);
            assert!(snap.progress.status_label_zh().contains("分片加密完成"));
            assert!(!snap.has_error);
            let opened = EncryptedArchiveEngine::open_container(&blob, b"CommercialPass#2026");
            assert!(opened.is_ok());
        }
    }

    #[test]
    fn missing_stem_payload_returns_error() {
        let (mut bridge, mut payloads) = make_bridge_with_two_stems();
        bridge.set_high_security_kdf(false, 1_000);
        payloads.remove("vocal");
        let res = bridge.seal_selected_stems(
            &payloads,
            b"CommercialPass#2026",
            test_salt(),
            test_nonce(),
        );
        assert!(matches!(
            res,
            Err(EncryptedArchiveBridgeError::MissingStemPayload(ref id)) if id == "vocal"
        ));
    }

    #[test]
    fn build_selected_manifest_merkle_root_deterministic() {
        let (mut bridge_a, _) = make_bridge_with_two_stems();
        let (mut bridge_b, _) = make_bridge_with_two_stems();
        let m1 = bridge_a.build_selected_manifest(1_798_000_000, BTreeMap::new());
        let m2 = bridge_b.build_selected_manifest(1_798_000_000, BTreeMap::new());
        assert!(m1.is_ok());
        assert_eq!(m1, m2);
        assert_eq!(
            bridge_a.snapshot().merkle_root_hex,
            bridge_b.snapshot().merkle_root_hex
        );
    }

    #[test]
    fn verify_offline_manifest_detects_valid_and_corrupted() {
        let (mut bridge, mut payloads) = make_bridge_with_two_stems();
        let manifest = bridge.build_selected_manifest(1_798_000_000, BTreeMap::new());
        assert!(manifest.is_ok());
        if let Ok(m) = manifest {
            let ok_res = bridge.verify_offline_manifest(&m, &payloads);
            assert!(ok_res.all_passed());
            assert_eq!(ok_res.passed_count, 2);
            assert_eq!(ok_res.failed_count, 0);

            payloads.insert("drums".to_owned(), vec![0x00u8; 200]);
            let bad_res = bridge.verify_offline_manifest(&m, &payloads);
            assert!(!bad_res.all_passed());
            assert_eq!(bad_res.passed_count, 1);
            assert_eq!(bad_res.failed_count, 1);
            assert!(bridge.snapshot().has_error);
        }
    }

    #[test]
    fn verify_offline_manifest_detects_tampered_merkle_root() {
        let (mut bridge, payloads) = make_bridge_with_two_stems();
        let manifest = bridge.build_selected_manifest(1_798_000_000, BTreeMap::new());
        assert!(manifest.is_ok());
        if let Ok(mut m) = manifest {
            m.manifest_merkle_root[0] ^= 0xff;
            let res = bridge.verify_offline_manifest(&m, &payloads);
            assert!(!res.merkle_root_valid);
            assert!(!res.all_passed());
            assert!(res.summary_zh.contains("Merkle"));
        }
    }

    #[test]
    fn step_navigation_and_reset_wizard() {
        let (mut bridge, _) = make_bridge_with_two_stems();
        assert!(
            bridge
                .go_to_step(DeliveryWizardStep::ConfigureEncryption)
                .is_ok()
        );
        bridge.update_passphrase_strength(b"CommercialPass#2026");
        assert!(
            bridge
                .go_to_step(DeliveryWizardStep::VerifyManifestAndSeal)
                .is_ok()
        );
        assert_eq!(
            bridge.snapshot().step,
            DeliveryWizardStep::VerifyManifestAndSeal
        );
        bridge.reset_wizard();
        let snap = bridge.snapshot();
        assert_eq!(snap.step, DeliveryWizardStep::SelectStemsAndFormat);
        assert_eq!(snap.passphrase_strength, PassphraseStrengthLevel::TooShort);
        assert!(snap.merkle_root_hex.is_empty());
        assert!(!snap.has_error);
    }

    #[test]
    fn high_security_kdf_and_invalid_chunk_size_handled() {
        let (mut bridge, _) = make_bridge_with_two_stems();
        bridge.set_high_security_kdf(true, 10);
        let snap = bridge.snapshot();
        assert!(snap.high_security_kdf);
        assert_eq!(snap.kdf_iterations, MIN_KDF_ITERATIONS);
        assert!(matches!(
            bridge.set_chunk_size_bytes(0),
            Err(EncryptedArchiveBridgeError::InvalidChunkSize(0))
        ));
    }
}
