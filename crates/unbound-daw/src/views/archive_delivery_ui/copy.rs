use crate::views::archive_delivery_ui::state::{DeliveryWizardStep, PassphraseStrengthLevel};

pub const COPY_WIZARD_TITLE: &str = "加密项目归档与 Stem 分发向导";
pub const COPY_WIZARD_SUBTITLE: &str =
    "商业交付级 AEAD 认证加密 · 确定性 Merkle 清单校验 · 离线分轨打包";

pub const COPY_ACC_ROOT: &str = "加密项目归档与 Stem 分发向导主面板";
pub const COPY_ACC_CANVAS: &str =
    "分轨勾选列表、加密口令强度配置、Merkle Root 校验卡片与导出进度画布";

pub const COPY_STEP_SELECT_STEMS: &str = "选择 Stem 与格式";
pub const COPY_STEP_CONFIGURE_CRYPTO: &str = "配置加密参数";
pub const COPY_STEP_VERIFY_MANIFEST: &str = "清单校验与封包";
pub const COPY_STEP_RECEIPT: &str = "交付收据与归档";

pub const COPY_SECTION_STEMS: &str = "待分发分轨 Stem 列表";
pub const COPY_SECTION_STEMS_HINT: &str = "勾选需要纳入归档包的音轨，最多支持同屏显示 16 条分轨";
pub const COPY_COL_CHECK: &str = "选择";
pub const COPY_COL_NAME: &str = "分轨名称";
pub const COPY_COL_ROLE: &str = "角色分类";
pub const COPY_COL_LOUDNESS: &str = "响度 / 真峰值";
pub const COPY_COL_DIGEST: &str = "SHA-256 摘要";
pub const COPY_EMPTY_STEMS: &str = "当前暂无可用分轨，请先导出或刷新工程 Stem 列表";

pub const COPY_SECTION_CRYPTO: &str = "端到端加密与密钥派生";
pub const COPY_SECTION_CRYPTO_HINT: &str =
    "使用纯 Rust AEAD 认证加密容器保护版权敏感工程与分轨素材";
pub const COPY_LABEL_ENCRYPTION_ENABLE: &str = "启用容器加密保护";
pub const COPY_LABEL_ENCRYPTION_ON: &str = "已开启";
pub const COPY_LABEL_ENCRYPTION_OFF: &str = "未开启（仅明文归档）";
pub const COPY_LABEL_KDF_MODE: &str = "高安全 KDF 派生模式";
pub const COPY_LABEL_KDF_HIGH: &str = "高安全（PBKDF2 强化轮次）";
pub const COPY_LABEL_KDF_STANDARD: &str = "标准模式（PBKDF2 均衡轮次）";
pub const COPY_LABEL_PASSPHRASE_STRENGTH: &str = "归档口令强度评估";
pub const COPY_STRENGTH_TOO_SHORT: &str = "过短（已阻断加密封包）";
pub const COPY_STRENGTH_FAIR: &str = "一般（建议继续增强）";
pub const COPY_STRENGTH_STRONG: &str = "强（满足常规协作）";
pub const COPY_STRENGTH_COMMERCIAL: &str = "商业级（符合母带交付标准）";
pub const COPY_CRYPTO_GATE_BLOCKED: &str = "提示：启用加密且口令过短时禁止启动封包";
pub const COPY_CRYPTO_GATE_OK: &str = "加密与口令强度检查通过，可进入清单校验";

pub const COPY_SECTION_MANIFEST: &str = "确定性清单与 Merkle Root 预检";
pub const COPY_SECTION_MANIFEST_HINT: &str = "同一工程与勾选集合在任意顺序下生成一致的根哈希摘要";
pub const COPY_LABEL_PROJECT: &str = "项目名称";
pub const COPY_LABEL_CLIENT_CODE: &str = "客户引用编号";
pub const COPY_LABEL_SELECTED_COUNT: &str = "已选分轨数量";
pub const COPY_LABEL_MERKLE_ROOT: &str = "Merkle Root 校验根";
pub const COPY_LABEL_ENCRYPTION_STATUS: &str = "加密保护状态";
pub const COPY_LABEL_VERIFY_TIP: &str = "可随时校验既有加密归档容器的完整性与认证标签";
pub const COPY_LABEL_NO_STEM_BLOCKED: &str = "阻断：请至少勾选 1 条分轨后再开始封包";
pub const COPY_LABEL_MERKLE_EMPTY: &str = "待生成确定性根哈希";

pub const COPY_SECTION_RECEIPT: &str = "归档封包完成收据";
pub const COPY_SECTION_RECEIPT_HINT: &str =
    "请妥善保存客户引用编号与 Merkle Root 摘要以便接收方离线验签";
pub const COPY_LABEL_RECEIPT_DONE: &str = "交付包已就绪";
pub const COPY_LABEL_RECEIPT_ERROR: &str = "归档校验存在异常";
pub const COPY_LABEL_PROGRESS: &str = "处理进度";
pub const COPY_LABEL_STATUS: &str = "当前状态";

pub const COPY_BTN_START_SEAL: &str = "开始加密封包";
pub const COPY_BTN_VERIFY_ARCHIVE: &str = "校验现有归档";
pub const COPY_BTN_RESET_WIZARD: &str = "重置向导";
pub const COPY_BTN_PREV_STEP: &str = "上一步";
pub const COPY_BTN_NEXT_STEP: &str = "下一步";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_WIZARD_TITLE,
    COPY_WIZARD_SUBTITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_STEP_SELECT_STEMS,
    COPY_STEP_CONFIGURE_CRYPTO,
    COPY_STEP_VERIFY_MANIFEST,
    COPY_STEP_RECEIPT,
    COPY_SECTION_STEMS,
    COPY_SECTION_STEMS_HINT,
    COPY_COL_CHECK,
    COPY_COL_NAME,
    COPY_COL_ROLE,
    COPY_COL_LOUDNESS,
    COPY_COL_DIGEST,
    COPY_EMPTY_STEMS,
    COPY_SECTION_CRYPTO,
    COPY_SECTION_CRYPTO_HINT,
    COPY_LABEL_ENCRYPTION_ENABLE,
    COPY_LABEL_ENCRYPTION_ON,
    COPY_LABEL_ENCRYPTION_OFF,
    COPY_LABEL_KDF_MODE,
    COPY_LABEL_KDF_HIGH,
    COPY_LABEL_KDF_STANDARD,
    COPY_LABEL_PASSPHRASE_STRENGTH,
    COPY_STRENGTH_TOO_SHORT,
    COPY_STRENGTH_FAIR,
    COPY_STRENGTH_STRONG,
    COPY_STRENGTH_COMMERCIAL,
    COPY_CRYPTO_GATE_BLOCKED,
    COPY_CRYPTO_GATE_OK,
    COPY_SECTION_MANIFEST,
    COPY_SECTION_MANIFEST_HINT,
    COPY_LABEL_PROJECT,
    COPY_LABEL_CLIENT_CODE,
    COPY_LABEL_SELECTED_COUNT,
    COPY_LABEL_MERKLE_ROOT,
    COPY_LABEL_ENCRYPTION_STATUS,
    COPY_LABEL_VERIFY_TIP,
    COPY_LABEL_NO_STEM_BLOCKED,
    COPY_LABEL_MERKLE_EMPTY,
    COPY_SECTION_RECEIPT,
    COPY_SECTION_RECEIPT_HINT,
    COPY_LABEL_RECEIPT_DONE,
    COPY_LABEL_RECEIPT_ERROR,
    COPY_LABEL_PROGRESS,
    COPY_LABEL_STATUS,
    COPY_BTN_START_SEAL,
    COPY_BTN_VERIFY_ARCHIVE,
    COPY_BTN_RESET_WIZARD,
    COPY_BTN_PREV_STEP,
    COPY_BTN_NEXT_STEP,
];

#[must_use]
pub const fn wizard_step_label(step: DeliveryWizardStep) -> &'static str {
    match step {
        DeliveryWizardStep::SelectStemsAndFormat => COPY_STEP_SELECT_STEMS,
        DeliveryWizardStep::ConfigureEncryption => COPY_STEP_CONFIGURE_CRYPTO,
        DeliveryWizardStep::VerifyManifestAndSeal => COPY_STEP_VERIFY_MANIFEST,
        DeliveryWizardStep::CompletedReceipt => COPY_STEP_RECEIPT,
    }
}

#[must_use]
pub const fn passphrase_strength_label(level: PassphraseStrengthLevel) -> &'static str {
    match level {
        PassphraseStrengthLevel::TooShort => COPY_STRENGTH_TOO_SHORT,
        PassphraseStrengthLevel::Fair => COPY_STRENGTH_FAIR,
        PassphraseStrengthLevel::Strong => COPY_STRENGTH_STRONG,
        PassphraseStrengthLevel::CommercialGrade => COPY_STRENGTH_COMMERCIAL,
    }
}

#[must_use]
pub fn format_stem_loudness_pair(integrated_lufs: f32, true_peak_dbtp: f32) -> String {
    let lufs = if integrated_lufs.is_finite() {
        integrated_lufs.clamp(-70.0, 6.0)
    } else {
        -14.0
    };
    let dbtp = if true_peak_dbtp.is_finite() {
        true_peak_dbtp.clamp(-60.0, 12.0)
    } else {
        -1.0
    };
    format!("{lufs:.1} LUFS / {dbtp:.2} dBTP")
}

#[must_use]
pub fn format_progress_percent(ratio: f32) -> String {
    let clamped = if ratio.is_finite() {
        ratio.clamp(0.0, 1.0)
    } else {
        0.0
    };
    format!("{:.0}%", clamped * 100.0)
}

#[must_use]
pub fn format_selected_count(selected: usize, total: usize) -> String {
    format!("{selected} / {total} 条")
}
