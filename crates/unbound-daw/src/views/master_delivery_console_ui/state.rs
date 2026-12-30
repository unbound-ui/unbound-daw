use std::collections::BTreeMap;

use crate::views::studio_theme::ssot::DawThemeId;

pub const MASTER_DELIVERY_CONSOLE_MAX_PRIMITIVES: usize = 1150;
pub const MASTER_DELIVERY_MAX_VISIBLE_ROWS: usize = 12;
pub const MASTER_DELIVERY_COMBINED_BUDGET_LIMIT: usize = 2400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MasterDeliveryFormat {
    WavPcm24,
    WavFloat32,
    BwfBroadcast,
    FlacLossless,
    AdmBwfAtmos,
    Mp3Cbr320,
    AacLc256,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QcIssueSeverity {
    Info,
    Warning,
    Blocker,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MasterSignOffState {
    Draft,
    PendingQc,
    ChangesRequired,
    ApprovedForRelease,
    Superseded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QcFilterMode {
    All,
    BlockersOnly,
    WarningsOnly,
    PassedOnly,
}

impl QcFilterMode {
    pub const ALL: [Self; 4] = [
        Self::All,
        Self::BlockersOnly,
        Self::WarningsOnly,
        Self::PassedOnly,
    ];
}

#[derive(Debug, Clone, PartialEq)]
pub struct MasterTrackQcRow {
    pub track_id: String,
    pub track_number: u16,
    pub title: String,
    pub isrc: Option<String>,
    pub format: MasterDeliveryFormat,
    pub sample_rate_hz: u32,
    pub bit_depth: u16,
    pub channel_count: u8,
    pub head_silence_ms: u32,
    pub tail_silence_ms: u32,
    pub integrated_lufs: f32,
    pub true_peak_dbtp: f32,
    pub lra_lu: f32,
    pub dc_offset_abs: f32,
    pub clipped_samples: u64,
    pub severity: QcIssueSeverity,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MasterQcFindingItem {
    pub code: String,
    pub track_id: Option<String>,
    pub severity: QcIssueSeverity,
    pub message_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MasterDeliverySummaryCounts {
    pub total: usize,
    pub passed: usize,
    pub warning: usize,
    pub blocker: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MasterDeliveryAction {
    SelectRow(usize),
    SetFilter(QcFilterMode),
    PrevPage,
    NextPage,
    CycleTheme,
    ToggleDetails,
    Recheck,
    SubmitQc,
    RequestChanges,
    ApproveRelease,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MasterDeliveryEvent {
    NoOp,
    RowSelected(String),
    FilterChanged(QcFilterMode),
    PageChanged(usize),
    ThemeChanged(DawThemeId),
    DetailsToggled(bool),
    Rechecked,
    SignOffTransitioned {
        from: MasterSignOffState,
        to: MasterSignOffState,
    },
    SignOffRejectedByBlockers(usize),
    InvalidTransition {
        from: MasterSignOffState,
        to: MasterSignOffState,
    },
}

#[derive(Debug, Clone)]
pub struct MasterDeliveryConsoleState {
    pub release_title: String,
    pub artist_name: String,
    pub theme_id: DawThemeId,
    pub sign_off_state: MasterSignOffState,
    pub filter_mode: QcFilterMode,
    pub page_index: usize,
    pub selected_track_id: Option<String>,
    pub details_expanded: bool,
    pub rows: Vec<MasterTrackQcRow>,
    pub findings: Vec<MasterQcFindingItem>,
    pub severity_by_track: BTreeMap<String, QcIssueSeverity>,
    pub recheck_count: u32,
}

impl MasterDeliveryConsoleState {
    #[must_use]
    pub fn new(
        release_title: String,
        artist_name: String,
        rows: Vec<MasterTrackQcRow>,
        findings: Vec<MasterQcFindingItem>,
    ) -> Self {
        let mut severity_by_track = BTreeMap::new();
        for row in &rows {
            severity_by_track.insert(row.track_id.clone(), row.severity);
        }
        let selected_track_id = rows.first().map(|r| r.track_id.clone());
        Self {
            release_title,
            artist_name,
            theme_id: DawThemeId::Dark,
            sign_off_state: MasterSignOffState::PendingQc,
            filter_mode: QcFilterMode::All,
            page_index: 0,
            selected_track_id,
            details_expanded: true,
            rows,
            findings,
            severity_by_track,
            recheck_count: 0,
        }
    }

    #[must_use]
    pub fn with_sample_data() -> Self {
        Self::new(
            "星河漫游发行母带".to_owned(),
            "云端工作室".to_owned(),
            build_sample_rows(),
            build_sample_findings(),
        )
    }

    #[must_use]
    pub fn summary_counts(&self) -> MasterDeliverySummaryCounts {
        let mut passed = 0usize;
        let mut warning = 0usize;
        let mut blocker = 0usize;
        for row in &self.rows {
            match row.severity {
                QcIssueSeverity::Blocker => blocker += 1,
                QcIssueSeverity::Warning => warning += 1,
                QcIssueSeverity::Info => {
                    if row.passed {
                        passed += 1;
                    }
                }
            }
        }
        MasterDeliverySummaryCounts {
            total: self.rows.len(),
            passed,
            warning,
            blocker,
        }
    }

    #[must_use]
    pub fn can_approve_release(&self) -> bool {
        let counts = self.summary_counts();
        counts.blocker == 0
            && matches!(
                self.sign_off_state,
                MasterSignOffState::PendingQc | MasterSignOffState::ChangesRequired
            )
    }

    #[must_use]
    pub fn filtered_indices(&self) -> Vec<usize> {
        let mut out = Vec::new();
        for (idx, row) in self.rows.iter().enumerate() {
            let keep = match self.filter_mode {
                QcFilterMode::All => true,
                QcFilterMode::BlockersOnly => row.severity == QcIssueSeverity::Blocker,
                QcFilterMode::WarningsOnly => row.severity == QcIssueSeverity::Warning,
                QcFilterMode::PassedOnly => row.passed && row.severity == QcIssueSeverity::Info,
            };
            if keep {
                out.push(idx);
            }
        }
        out
    }

    #[must_use]
    pub fn total_pages(&self) -> usize {
        let count = self.filtered_indices().len();
        if count == 0 {
            return 1;
        }
        count.div_ceil(MASTER_DELIVERY_MAX_VISIBLE_ROWS)
    }

    #[must_use]
    pub fn visible_rows(&self) -> Vec<&MasterTrackQcRow> {
        let indices = self.filtered_indices();
        let max_page = self.total_pages().saturating_sub(1);
        let safe_page = self.page_index.min(max_page);
        let start = safe_page.saturating_mul(MASTER_DELIVERY_MAX_VISIBLE_ROWS);
        let end = (start + MASTER_DELIVERY_MAX_VISIBLE_ROWS).min(indices.len());
        let mut visible = Vec::with_capacity(end.saturating_sub(start));
        for &row_idx in &indices[start..end] {
            if let Some(row) = self.rows.get(row_idx) {
                visible.push(row);
            }
        }
        visible
    }

    #[must_use]
    pub fn selected_row(&self) -> Option<&MasterTrackQcRow> {
        let target = self.selected_track_id.as_deref()?;
        self.rows.iter().find(|r| r.track_id == target)
    }

    #[must_use]
    pub fn active_finding(&self) -> Option<&MasterQcFindingItem> {
        if let Some(selected) = self.selected_track_id.as_deref()
            && let Some(item) = self
                .findings
                .iter()
                .find(|f| f.track_id.as_deref() == Some(selected))
        {
            return Some(item);
        }
        self.findings
            .iter()
            .find(|f| f.severity == QcIssueSeverity::Blocker)
            .or_else(|| self.findings.first())
    }

    pub fn apply_action(&mut self, action: MasterDeliveryAction) -> MasterDeliveryEvent {
        match action {
            MasterDeliveryAction::SelectRow(visible_idx) => {
                let visible = self.visible_rows();
                if let Some(row) = visible.get(visible_idx) {
                    let id = row.track_id.clone();
                    self.selected_track_id = Some(id.clone());
                    MasterDeliveryEvent::RowSelected(id)
                } else {
                    MasterDeliveryEvent::NoOp
                }
            }
            MasterDeliveryAction::SetFilter(mode) => {
                self.filter_mode = mode;
                self.page_index = 0;
                if let Some(first) = self.visible_rows().first() {
                    self.selected_track_id = Some(first.track_id.clone());
                } else {
                    self.selected_track_id = None;
                }
                MasterDeliveryEvent::FilterChanged(mode)
            }
            MasterDeliveryAction::PrevPage => {
                if self.page_index > 0 {
                    self.page_index -= 1;
                }
                MasterDeliveryEvent::PageChanged(self.page_index)
            }
            MasterDeliveryAction::NextPage => {
                let max_page = self.total_pages().saturating_sub(1);
                if self.page_index < max_page {
                    self.page_index += 1;
                }
                MasterDeliveryEvent::PageChanged(self.page_index)
            }
            MasterDeliveryAction::CycleTheme => {
                let next_idx = (self.theme_id.index() + 1) % DawThemeId::ALL.len();
                self.theme_id = DawThemeId::ALL[next_idx];
                MasterDeliveryEvent::ThemeChanged(self.theme_id)
            }
            MasterDeliveryAction::ToggleDetails => {
                self.details_expanded = !self.details_expanded;
                MasterDeliveryEvent::DetailsToggled(self.details_expanded)
            }
            MasterDeliveryAction::Recheck => {
                self.recheck_count = self.recheck_count.saturating_add(1);
                self.severity_by_track.clear();
                for row in &self.rows {
                    self.severity_by_track
                        .insert(row.track_id.clone(), row.severity);
                }
                MasterDeliveryEvent::Rechecked
            }
            MasterDeliveryAction::SubmitQc => self.transition_state(MasterSignOffState::PendingQc),
            MasterDeliveryAction::RequestChanges => {
                self.transition_state(MasterSignOffState::ChangesRequired)
            }
            MasterDeliveryAction::ApproveRelease => {
                self.transition_state(MasterSignOffState::ApprovedForRelease)
            }
        }
    }

    fn transition_state(&mut self, next: MasterSignOffState) -> MasterDeliveryEvent {
        let from = self.sign_off_state;
        let allowed = matches!(
            (from, next),
            (MasterSignOffState::Draft, MasterSignOffState::PendingQc)
                | (
                    MasterSignOffState::PendingQc,
                    MasterSignOffState::ChangesRequired
                )
                | (
                    MasterSignOffState::PendingQc,
                    MasterSignOffState::ApprovedForRelease
                )
                | (
                    MasterSignOffState::ChangesRequired,
                    MasterSignOffState::PendingQc
                )
                | (
                    MasterSignOffState::ApprovedForRelease,
                    MasterSignOffState::Superseded
                )
        );
        if !allowed {
            return MasterDeliveryEvent::InvalidTransition { from, to: next };
        }
        if next == MasterSignOffState::ApprovedForRelease {
            let blockers = self.summary_counts().blocker;
            if blockers > 0 {
                return MasterDeliveryEvent::SignOffRejectedByBlockers(blockers);
            }
        }
        self.sign_off_state = next;
        MasterDeliveryEvent::SignOffTransitioned { from, to: next }
    }
}

#[must_use]
pub fn build_sample_rows() -> Vec<MasterTrackQcRow> {
    vec![
        MasterTrackQcRow {
            track_id: "trk-01".to_owned(),
            track_number: 1,
            title: "序曲·晨雾".to_owned(),
            isrc: Some("CN-A01-26-00001".to_owned()),
            format: MasterDeliveryFormat::WavPcm24,
            sample_rate_hz: 96_000,
            bit_depth: 24,
            channel_count: 2,
            head_silence_ms: 420,
            tail_silence_ms: 1850,
            integrated_lufs: -14.1,
            true_peak_dbtp: -1.1,
            lra_lu: 7.4,
            dc_offset_abs: 0.0002,
            clipped_samples: 0,
            severity: QcIssueSeverity::Info,
            passed: true,
        },
        MasterTrackQcRow {
            track_id: "trk-02".to_owned(),
            track_number: 2,
            title: "潮汐灯塔".to_owned(),
            isrc: Some("CN-A01-26-00002".to_owned()),
            format: MasterDeliveryFormat::WavFloat32,
            sample_rate_hz: 48_000,
            bit_depth: 32,
            channel_count: 2,
            head_silence_ms: 210,
            tail_silence_ms: 1420,
            integrated_lufs: -13.6,
            true_peak_dbtp: -0.4,
            lra_lu: 6.2,
            dc_offset_abs: 0.0005,
            clipped_samples: 0,
            severity: QcIssueSeverity::Warning,
            passed: false,
        },
        MasterTrackQcRow {
            track_id: "trk-03".to_owned(),
            track_number: 3,
            title: "玻璃城市".to_owned(),
            isrc: Some("CN-A01-26-00003".to_owned()),
            format: MasterDeliveryFormat::FlacLossless,
            sample_rate_hz: 48_000,
            bit_depth: 24,
            channel_count: 2,
            head_silence_ms: 180,
            tail_silence_ms: 950,
            integrated_lufs: -9.8,
            true_peak_dbtp: 0.3,
            lra_lu: 4.1,
            dc_offset_abs: 0.0038,
            clipped_samples: 14,
            severity: QcIssueSeverity::Blocker,
            passed: false,
        },
        MasterTrackQcRow {
            track_id: "trk-04".to_owned(),
            track_number: 4,
            title: "夜行铁道".to_owned(),
            isrc: Some("CN-A01-26-00004".to_owned()),
            format: MasterDeliveryFormat::BwfBroadcast,
            sample_rate_hz: 48_000,
            bit_depth: 24,
            channel_count: 2,
            head_silence_ms: 350,
            tail_silence_ms: 2100,
            integrated_lufs: -14.0,
            true_peak_dbtp: -1.2,
            lra_lu: 8.1,
            dc_offset_abs: 0.0001,
            clipped_samples: 0,
            severity: QcIssueSeverity::Info,
            passed: true,
        },
        MasterTrackQcRow {
            track_id: "trk-05".to_owned(),
            track_number: 5,
            title: "天穹回响".to_owned(),
            isrc: Some("CN-A01-26-00005".to_owned()),
            format: MasterDeliveryFormat::AdmBwfAtmos,
            sample_rate_hz: 48_000,
            bit_depth: 24,
            channel_count: 12,
            head_silence_ms: 500,
            tail_silence_ms: 2400,
            integrated_lufs: -18.2,
            true_peak_dbtp: -1.5,
            lra_lu: 10.5,
            dc_offset_abs: 0.0001,
            clipped_samples: 0,
            severity: QcIssueSeverity::Info,
            passed: true,
        },
        MasterTrackQcRow {
            track_id: "trk-06".to_owned(),
            track_number: 6,
            title: "旧街雨声".to_owned(),
            isrc: None,
            format: MasterDeliveryFormat::Mp3Cbr320,
            sample_rate_hz: 44_100,
            bit_depth: 16,
            channel_count: 2,
            head_silence_ms: 90,
            tail_silence_ms: 680,
            integrated_lufs: -13.9,
            true_peak_dbtp: -0.9,
            lra_lu: 6.9,
            dc_offset_abs: 0.0008,
            clipped_samples: 0,
            severity: QcIssueSeverity::Warning,
            passed: false,
        },
        MasterTrackQcRow {
            track_id: "trk-07".to_owned(),
            track_number: 7,
            title: "琥珀黄昏".to_owned(),
            isrc: Some("CN-A01-26-00007".to_owned()),
            format: MasterDeliveryFormat::AacLc256,
            sample_rate_hz: 44_100,
            bit_depth: 16,
            channel_count: 2,
            head_silence_ms: 300,
            tail_silence_ms: 1700,
            integrated_lufs: -14.2,
            true_peak_dbtp: -1.3,
            lra_lu: 7.2,
            dc_offset_abs: 0.0002,
            clipped_samples: 0,
            severity: QcIssueSeverity::Info,
            passed: true,
        },
        MasterTrackQcRow {
            track_id: "trk-08".to_owned(),
            track_number: 8,
            title: "终章·归航".to_owned(),
            isrc: Some("CN-A01-26-00008".to_owned()),
            format: MasterDeliveryFormat::WavPcm24,
            sample_rate_hz: 96_000,
            bit_depth: 24,
            channel_count: 2,
            head_silence_ms: 480,
            tail_silence_ms: 3100,
            integrated_lufs: -14.4,
            true_peak_dbtp: -1.4,
            lra_lu: 9.0,
            dc_offset_abs: 0.0001,
            clipped_samples: 0,
            severity: QcIssueSeverity::Info,
            passed: true,
        },
    ]
}

#[must_use]
pub fn build_sample_findings() -> Vec<MasterQcFindingItem> {
    vec![
        MasterQcFindingItem {
            code: "QC-CLIP-001".to_owned(),
            track_id: Some("trk-03".to_owned()),
            severity: QcIssueSeverity::Blocker,
            message_zh: "检测到十四处采样削波且真峰值超过零分贝上限，请回调限幅器余量。".to_owned(),
        },
        MasterQcFindingItem {
            code: "QC-PEAK-002".to_owned(),
            track_id: Some("trk-02".to_owned()),
            severity: QcIssueSeverity::Warning,
            message_zh: "真峰值接近上限，建议压低至负一分贝以内以降低转码失真风险。".to_owned(),
        },
        MasterQcFindingItem {
            code: "QC-ISRC-003".to_owned(),
            track_id: Some("trk-06".to_owned()),
            severity: QcIssueSeverity::Warning,
            message_zh: "缺少国际标准录音编码，正式提交发行前建议补齐元数据。".to_owned(),
        },
    ]
}
