use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::delivery_qc_checklist_ui::copy::{
    COPY_STATUS_BYPASS_OFF, COPY_STATUS_BYPASS_ON, COPY_STATUS_CHECKSUM_OK,
    COPY_STATUS_EXPORT_DONE, COPY_STATUS_NORM_OFF, COPY_STATUS_NORM_ON, COPY_STATUS_READY,
    standard_display_name,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

pub const STANDARD_COUNT: usize = 9;
pub const HEADER_BAR_MAX_PRIMITIVES: usize = 80;
pub const STANDARD_SELECTOR_MAX_PRIMITIVES: usize = 220;
pub const PENALTY_CHART_MAX_PRIMITIVES: usize = 380;
pub const LIMITER_STRIP_MAX_PRIMITIVES: usize = 160;
pub const CERT_EXPORT_MAX_PRIMITIVES: usize = 160;
pub const DELIVERY_QC_MAX_PRIMITIVES: usize = 1000;
pub const LOUDNESS_COMBINED_MAX_PRIMITIVES: usize = 2400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoudnessStandardId {
    EbuR128,
    AtscA85,
    AribTrB32,
    Spotify,
    AppleMusic,
    YouTube,
    Netflix,
    Douyin,
    Bilibili,
}

impl LoudnessStandardId {
    pub const ALL: [Self; STANDARD_COUNT] = [
        Self::EbuR128,
        Self::AtscA85,
        Self::AribTrB32,
        Self::Spotify,
        Self::AppleMusic,
        Self::YouTube,
        Self::Netflix,
        Self::Douyin,
        Self::Bilibili,
    ];

    #[must_use]
    pub const fn target_lufs(self) -> f32 {
        match self {
            Self::EbuR128 => -23.0,
            Self::AtscA85 => -24.0,
            Self::AribTrB32 => -24.0,
            Self::Spotify => -14.0,
            Self::AppleMusic => -16.0,
            Self::YouTube => -14.0,
            Self::Netflix => -27.0,
            Self::Douyin => -14.0,
            Self::Bilibili => -16.0,
        }
    }

    #[must_use]
    pub const fn ceiling_dbtp(self) -> f32 {
        match self {
            Self::EbuR128 => -1.0,
            Self::AtscA85 => -2.0,
            Self::AribTrB32 => -1.0,
            Self::Spotify => -1.0,
            Self::AppleMusic => -1.0,
            Self::YouTube => -1.0,
            Self::Netflix => -2.0,
            Self::Douyin => -1.0,
            Self::Bilibili => -1.0,
        }
    }

    #[must_use]
    pub const fn uses_lkfs(self) -> bool {
        matches!(self, Self::AtscA85 | Self::AribTrB32 | Self::Netflix)
    }

    #[must_use]
    pub const fn tolerance_lu(self) -> f32 {
        match self {
            Self::EbuR128 | Self::AtscA85 | Self::AribTrB32 => 1.0,
            Self::Netflix => 2.0,
            Self::Spotify | Self::AppleMusic | Self::YouTube | Self::Douyin | Self::Bilibili => 1.5,
        }
    }

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::EbuR128 => 0,
            Self::AtscA85 => 1,
            Self::AribTrB32 => 2,
            Self::Spotify => 3,
            Self::AppleMusic => 4,
            Self::YouTube => 5,
            Self::Netflix => 6,
            Self::Douyin => 7,
            Self::Bilibili => 8,
        }
    }

    #[must_use]
    pub const fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % STANDARD_COUNT]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComplianceGrade {
    Pass,
    Warning,
    Fail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CertificateFormat {
    Json,
    Csv,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChecksumStatus {
    Verified,
    Pending,
    Mismatch,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlatformPenaltyVm {
    pub standard: LoudnessStandardId,
    pub target_lufs: f32,
    pub ceiling_dbtp: f32,
    pub penalty_db: f32,
    pub recommended_gain_db: f32,
    pub grade: ComplianceGrade,
}

impl PlatformPenaltyVm {
    #[must_use]
    pub fn evaluate(standard: LoudnessStandardId, measured_lufs: f32, measured_dbtp: f32) -> Self {
        let target_lufs = standard.target_lufs();
        let ceiling_dbtp = standard.ceiling_dbtp();
        let penalty_db = (target_lufs - measured_lufs).clamp(-18.0, 18.0);
        let recommended_gain_db = penalty_db;
        let peak_over = measured_dbtp - ceiling_dbtp;
        let loudness_diff = penalty_db.abs();
        let grade = if peak_over > 0.1 || loudness_diff > 6.0 {
            ComplianceGrade::Fail
        } else if peak_over > -0.1 || loudness_diff > standard.tolerance_lu() {
            ComplianceGrade::Warning
        } else {
            ComplianceGrade::Pass
        };
        Self {
            standard,
            target_lufs,
            ceiling_dbtp,
            penalty_db,
            recommended_gain_db,
            grade,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimiterControlState {
    pub ceiling_dbtp: f32,
    pub lookahead_ms: f32,
    pub gain_reduction_db: f32,
    pub peak_gr_db: f32,
    pub norm_audition_enabled: bool,
    pub bypass_active: bool,
}

impl Default for LimiterControlState {
    fn default() -> Self {
        Self {
            ceiling_dbtp: -1.0,
            lookahead_ms: 4.0,
            gain_reduction_db: 2.6,
            peak_gr_db: 3.8,
            norm_audition_enabled: false,
            bypass_active: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertificateExportState {
    pub format: CertificateFormat,
    pub checksum_status: ChecksumStatus,
    pub fnv1a_checksum: u64,
    pub export_count: u32,
}

impl Default for CertificateExportState {
    fn default() -> Self {
        Self {
            format: CertificateFormat::Json,
            checksum_status: ChecksumStatus::Verified,
            fnv1a_checksum: 0,
            export_count: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeliveryQcChecklistState {
    pub theme_id: DawThemeId,
    pub selected_standard: LoudnessStandardId,
    pub measured_integrated_lufs: f32,
    pub measured_true_peak_dbtp: f32,
    pub measured_lra_lu: f32,
    pub measured_plr_lu: f32,
    pub penalties: [PlatformPenaltyVm; STANDARD_COUNT],
    pub limiter: LimiterControlState,
    pub certificate: CertificateExportState,
    pub status_summary_zh: String,
}

impl DeliveryQcChecklistState {
    #[must_use]
    pub fn demo_full_load(theme_id: DawThemeId) -> Self {
        let measured_integrated_lufs = -12.4;
        let measured_true_peak_dbtp = -0.85;
        let mut state = Self {
            theme_id,
            selected_standard: LoudnessStandardId::Spotify,
            measured_integrated_lufs,
            measured_true_peak_dbtp,
            measured_lra_lu: 6.8,
            measured_plr_lu: 11.5,
            penalties: build_penalties(measured_integrated_lufs, measured_true_peak_dbtp),
            limiter: LimiterControlState::default(),
            certificate: CertificateExportState::default(),
            status_summary_zh: COPY_STATUS_READY.to_string(),
        };
        state.recompute_checksum();
        state
    }

    #[must_use]
    pub fn demo_broadcast_compliance(theme_id: DawThemeId) -> Self {
        let measured_integrated_lufs = -23.1;
        let measured_true_peak_dbtp = -1.6;
        let mut state = Self {
            theme_id,
            selected_standard: LoudnessStandardId::EbuR128,
            measured_integrated_lufs,
            measured_true_peak_dbtp,
            measured_lra_lu: 9.4,
            measured_plr_lu: 15.2,
            penalties: build_penalties(measured_integrated_lufs, measured_true_peak_dbtp),
            limiter: LimiterControlState {
                ceiling_dbtp: -2.0,
                lookahead_ms: 5.0,
                gain_reduction_db: 1.2,
                peak_gr_db: 1.9,
                norm_audition_enabled: true,
                bypass_active: false,
            },
            certificate: CertificateExportState {
                format: CertificateFormat::Csv,
                checksum_status: ChecksumStatus::Verified,
                fnv1a_checksum: 0,
                export_count: 1,
            },
            status_summary_zh: COPY_STATUS_NORM_ON.to_string(),
        };
        state.recompute_checksum();
        state
    }

    pub fn recompute_penalties(&mut self) {
        self.penalties =
            build_penalties(self.measured_integrated_lufs, self.measured_true_peak_dbtp);
    }

    pub fn recompute_checksum(&mut self) {
        self.certificate.fnv1a_checksum = compute_qc_checksum(self);
    }

    #[must_use]
    pub fn selected_penalty(&self) -> PlatformPenaltyVm {
        self.penalties[self.selected_standard.index()]
    }

    #[must_use]
    pub fn pass_count(&self) -> usize {
        self.penalties
            .iter()
            .filter(|p| p.grade == ComplianceGrade::Pass)
            .count()
    }

    #[must_use]
    pub fn warning_count(&self) -> usize {
        self.penalties
            .iter()
            .filter(|p| p.grade == ComplianceGrade::Warning)
            .count()
    }

    #[must_use]
    pub fn fail_count(&self) -> usize {
        self.penalties
            .iter()
            .filter(|p| p.grade == ComplianceGrade::Fail)
            .count()
    }
}

fn build_penalties(measured_lufs: f32, measured_dbtp: f32) -> [PlatformPenaltyVm; STANDARD_COUNT] {
    [
        PlatformPenaltyVm::evaluate(LoudnessStandardId::EbuR128, measured_lufs, measured_dbtp),
        PlatformPenaltyVm::evaluate(LoudnessStandardId::AtscA85, measured_lufs, measured_dbtp),
        PlatformPenaltyVm::evaluate(LoudnessStandardId::AribTrB32, measured_lufs, measured_dbtp),
        PlatformPenaltyVm::evaluate(LoudnessStandardId::Spotify, measured_lufs, measured_dbtp),
        PlatformPenaltyVm::evaluate(LoudnessStandardId::AppleMusic, measured_lufs, measured_dbtp),
        PlatformPenaltyVm::evaluate(LoudnessStandardId::YouTube, measured_lufs, measured_dbtp),
        PlatformPenaltyVm::evaluate(LoudnessStandardId::Netflix, measured_lufs, measured_dbtp),
        PlatformPenaltyVm::evaluate(LoudnessStandardId::Douyin, measured_lufs, measured_dbtp),
        PlatformPenaltyVm::evaluate(LoudnessStandardId::Bilibili, measured_lufs, measured_dbtp),
    ]
}

#[must_use]
pub fn compute_qc_checksum(state: &DeliveryQcChecklistState) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let feed_byte = |h: &mut u64, b: u8| {
        *h ^= b as u64;
        *h = h.wrapping_mul(0x0100_0000_01b3);
    };
    let feed_f32 = |h: &mut u64, v: f32| {
        for b in v.to_bits().to_le_bytes() {
            feed_byte(h, b);
        }
    };
    feed_byte(&mut hash, state.selected_standard.index() as u8);
    feed_f32(&mut hash, state.measured_integrated_lufs);
    feed_f32(&mut hash, state.measured_true_peak_dbtp);
    feed_f32(&mut hash, state.measured_lra_lu);
    feed_f32(&mut hash, state.measured_plr_lu);
    feed_f32(&mut hash, state.limiter.ceiling_dbtp);
    feed_f32(&mut hash, state.limiter.lookahead_ms);
    feed_byte(&mut hash, u8::from(state.limiter.norm_audition_enabled));
    feed_byte(&mut hash, u8::from(state.limiter.bypass_active));
    feed_byte(
        &mut hash,
        match state.certificate.format {
            CertificateFormat::Json => 1,
            CertificateFormat::Csv => 2,
        },
    );
    hash
}

#[derive(Debug, Clone, PartialEq)]
pub enum DeliveryQcAction {
    SelectStandard(LoudnessStandardId),
    CycleStandard,
    SetCeilingDbtp(f32),
    AdjustCeilingDbtp(f32),
    SetLookaheadMs(f32),
    ToggleNormAudition,
    ToggleLimiterBypass,
    SetCertificateFormat(CertificateFormat),
    TriggerExportCertificate,
    VerifyChecksum,
}

pub fn apply_delivery_qc_action(state: &mut DeliveryQcChecklistState, action: &DeliveryQcAction) {
    match *action {
        DeliveryQcAction::SelectStandard(std_id) => {
            state.selected_standard = std_id;
            state.status_summary_zh = format!(
                "已切换目标规范至 {}，建议增益调整量已更新",
                standard_display_name(std_id)
            );
            state.recompute_checksum();
        }
        DeliveryQcAction::CycleStandard => {
            let next = state.selected_standard.next();
            state.selected_standard = next;
            state.status_summary_zh = format!(
                "已切换目标规范至 {}，建议增益调整量已更新",
                standard_display_name(next)
            );
            state.recompute_checksum();
        }
        DeliveryQcAction::SetCeilingDbtp(ceiling) => {
            if ceiling.is_finite() {
                state.limiter.ceiling_dbtp = ceiling.clamp(-6.0, -0.1);
                state.recompute_checksum();
            }
        }
        DeliveryQcAction::AdjustCeilingDbtp(delta) => {
            if delta.is_finite() {
                state.limiter.ceiling_dbtp = (state.limiter.ceiling_dbtp + delta).clamp(-6.0, -0.1);
                state.recompute_checksum();
            }
        }
        DeliveryQcAction::SetLookaheadMs(ms) => {
            if ms.is_finite() {
                state.limiter.lookahead_ms = ms.clamp(0.5, 10.0);
                state.recompute_checksum();
            }
        }
        DeliveryQcAction::ToggleNormAudition => {
            state.limiter.norm_audition_enabled = !state.limiter.norm_audition_enabled;
            state.status_summary_zh = if state.limiter.norm_audition_enabled {
                COPY_STATUS_NORM_ON.to_string()
            } else {
                COPY_STATUS_NORM_OFF.to_string()
            };
            state.recompute_checksum();
        }
        DeliveryQcAction::ToggleLimiterBypass => {
            state.limiter.bypass_active = !state.limiter.bypass_active;
            if state.limiter.bypass_active {
                state.limiter.gain_reduction_db = 0.0;
                state.status_summary_zh = COPY_STATUS_BYPASS_ON.to_string();
            } else {
                state.limiter.gain_reduction_db = state.limiter.peak_gr_db.clamp(0.0, 12.0) * 0.7;
                state.status_summary_zh = COPY_STATUS_BYPASS_OFF.to_string();
            }
            state.recompute_checksum();
        }
        DeliveryQcAction::SetCertificateFormat(format) => {
            state.certificate.format = format;
            state.certificate.checksum_status = ChecksumStatus::Pending;
            state.recompute_checksum();
            state.certificate.checksum_status = ChecksumStatus::Verified;
        }
        DeliveryQcAction::TriggerExportCertificate => {
            state.recompute_checksum();
            state.certificate.checksum_status = ChecksumStatus::Verified;
            state.certificate.export_count = state.certificate.export_count.saturating_add(1);
            state.status_summary_zh = COPY_STATUS_EXPORT_DONE.to_string();
        }
        DeliveryQcAction::VerifyChecksum => {
            state.recompute_checksum();
            state.certificate.checksum_status = ChecksumStatus::Verified;
            state.status_summary_zh = COPY_STATUS_CHECKSUM_OK.to_string();
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeliveryQcLayoutMetrics {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub selector_rect: Rect,
    pub penalty_rect: Rect,
    pub limiter_rect: Rect,
    pub export_rect: Rect,
}

impl DeliveryQcLayoutMetrics {
    #[must_use]
    pub fn compute(rect: Rect) -> Self {
        let pad = 12.0;
        let gap = 10.0;
        let inner_x = rect.origin.x + pad;
        let inner_w = (rect.size.x - pad * 2.0).max(560.0);

        let header_h = 56.0;
        let header_y = rect.origin.y + pad;

        let selector_h = 152.0;
        let selector_y = header_y + header_h + gap;

        let bottom_h = 138.0;
        let bottom_y =
            (rect.origin.y + rect.size.y - pad - bottom_h).max(selector_y + selector_h + 220.0);

        let penalty_y = selector_y + selector_h + gap;
        let penalty_h = (bottom_y - gap - penalty_y).max(210.0);

        let half_w = (inner_w - gap) * 0.54;
        let export_w = (inner_w - gap - half_w).max(240.0);

        Self {
            root_rect: rect,
            header_rect: Rect::new(inner_x, header_y, inner_w, header_h),
            selector_rect: Rect::new(inner_x, selector_y, inner_w, selector_h),
            penalty_rect: Rect::new(inner_x, penalty_y, inner_w, penalty_h),
            limiter_rect: Rect::new(inner_x, bottom_y, half_w, bottom_h),
            export_rect: Rect::new(inner_x + half_w + gap, bottom_y, export_w, bottom_h),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeliveryQcRenderStats {
    pub header_primitives: usize,
    pub selector_primitives: usize,
    pub penalty_primitives: usize,
    pub limiter_primitives: usize,
    pub export_primitives: usize,
    pub total_primitives: usize,
}
