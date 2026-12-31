use unbound_daw_core::mastering_album::{
    AlbumMetadata, AlbumTimelineLayout, AlbumTrackEntry, CompliancePlatformKind, ComplianceVerdict,
    CrossfadeCurveKind, DEFAULT_ALBUM_SAMPLE_RATE_HZ, DeliveryMedium, MasteringAlbumProjectState,
    MsfTimecode, RED_BOOK_MAX_ALBUM_DURATION_CD_FRAMES, compute_album_layout, ms_to_sample_frames,
    validate_album_isrc_uniqueness, validate_isrc, validate_upc_ean,
};
use unbound_ui::math::Rect;

use crate::views::mastering_delivery_ui::copy::{
    COPY_ERR_CODE_INVALID, COPY_ERR_EMPTY_ALBUM, COPY_ERR_JOB_NOT_FOUND, COPY_ERR_JOB_STATE,
    COPY_ERR_MOVE_BOUND, COPY_LABEL_STATUS_CANCELLED, COPY_LABEL_STATUS_COMPLETED,
    COPY_LABEL_STATUS_ENQUEUED, COPY_LABEL_STATUS_MEDIUM, COPY_LABEL_STATUS_MOVED,
    COPY_LABEL_STATUS_PREGAP, COPY_LABEL_STATUS_READY, COPY_LABEL_STATUS_RETRIED,
    COPY_LABEL_STATUS_THEME, COPY_LABEL_STATUS_XFADE,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const MASTERING_DELIVERY_MAX_PRIMITIVES: usize = 950;
pub const COMBINED_MASTERING_DELIVERY_MAX_PRIMITIVES: usize = 2100;
pub const MAX_VISIBLE_TRACKS: usize = 12;
pub const MAX_VISIBLE_JOBS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeliveryFormat {
    Wav24,
    Flac,
    Mp3,
    Aac,
    Opus,
    DdpImage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeliveryJobStatus {
    Queued,
    Running,
    Completed,
    Failed,
    Cancelled,
    Blocked,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeliveryQueueJob {
    pub job_id: u64,
    pub label: String,
    pub format: DeliveryFormat,
    pub status: DeliveryJobStatus,
    pub progress: f32,
    pub output_spec: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DeliveryQueueSummary {
    pub total: usize,
    pub queued: usize,
    pub running: usize,
    pub completed: usize,
    pub failed: usize,
    pub cancelled: usize,
    pub blocked: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MasteringDeliveryViewTab {
    #[default]
    Tracklist,
    DeliveryQueue,
    Compliance,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MasteringDeliveryAction {
    SetTheme(DawThemeId),
    SwitchTab(MasteringDeliveryViewTab),
    SwitchMedium(DeliveryMedium),
    SelectTrack(usize),
    MoveTrackUp(usize),
    MoveTrackDown(usize),
    SetTrackPreGapMs {
        index: usize,
        pre_gap_ms: u64,
    },
    CycleTrackCrossfade(usize),
    EnqueueJob {
        format: DeliveryFormat,
        label: String,
    },
    CompleteJob(u64),
    FailJob(u64),
    RetryJob(u64),
    CancelJob(u64),
    SetUpcEan(Option<String>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MasteringDeliveryLayoutMetrics {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub summary_rect: Rect,
    pub tracklist_rect: Rect,
    pub queue_rect: Rect,
    pub footer_rect: Rect,
}

impl MasteringDeliveryLayoutMetrics {
    #[must_use]
    pub fn compute(bounds: Rect) -> Self {
        let safe_w = bounds.size.x.max(640.0);
        let safe_h = bounds.size.y.max(420.0);
        let ox = bounds.origin.x;
        let oy = bounds.origin.y;
        let pad = 12.0;
        let gap = 8.0;

        let root_rect = Rect::new(ox, oy, safe_w, safe_h);
        let inner_w = (safe_w - pad * 2.0).max(320.0);
        let header_h = 54.0;
        let summary_h = 60.0;
        let footer_h = 34.0;

        let header_rect = Rect::new(ox + pad, oy + pad, inner_w, header_h);
        let summary_rect = Rect::new(
            ox + pad,
            header_rect.origin.y + header_rect.size.y + gap,
            inner_w,
            summary_h,
        );
        let body_top = summary_rect.origin.y + summary_rect.size.y + gap;
        let body_h = (oy + safe_h - pad - footer_h - gap - body_top).max(160.0);
        let track_w = (inner_w * 0.60).floor();
        let queue_w = (inner_w - track_w - gap).max(200.0);

        let tracklist_rect = Rect::new(ox + pad, body_top, track_w, body_h);
        let queue_rect = Rect::new(
            tracklist_rect.origin.x + tracklist_rect.size.x + gap,
            body_top,
            queue_w,
            body_h,
        );
        let footer_rect = Rect::new(ox + pad, body_top + body_h + gap, inner_w, footer_h);

        Self {
            root_rect,
            header_rect,
            summary_rect,
            tracklist_rect,
            queue_rect,
            footer_rect,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MasteringDeliveryRenderStats {
    pub header_primitives: usize,
    pub summary_primitives: usize,
    pub tracklist_primitives: usize,
    pub queue_primitives: usize,
    pub footer_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MasteringDeliveryState {
    pub theme_id: DawThemeId,
    pub album: MasteringAlbumProjectState,
    pub layout_cache: Option<AlbumTimelineLayout>,
    pub jobs: Vec<DeliveryQueueJob>,
    pub next_job_id: u64,
    pub selected_track_idx: Option<usize>,
    pub selected_job_id: Option<u64>,
    pub active_tab: MasteringDeliveryViewTab,
    pub isrc_valid_flags: Vec<bool>,
    pub isrc_unique_ok: bool,
    pub upc_valid_ok: bool,
    pub platform_verdicts: Vec<(CompliancePlatformKind, ComplianceVerdict)>,
    pub last_error: Option<String>,
    pub status_banner: String,
    pub checksum: u64,
}

impl Default for MasteringDeliveryState {
    fn default() -> Self {
        Self::sample_workbench()
    }
}

impl MasteringDeliveryState {
    #[must_use]
    pub fn empty(theme_id: DawThemeId) -> Self {
        let mut state = Self {
            theme_id,
            album: MasteringAlbumProjectState::default(),
            layout_cache: None,
            jobs: Vec::new(),
            next_job_id: 1,
            selected_track_idx: None,
            selected_job_id: None,
            active_tab: MasteringDeliveryViewTab::Tracklist,
            isrc_valid_flags: Vec::new(),
            isrc_unique_ok: true,
            upc_valid_ok: true,
            platform_verdicts: Vec::new(),
            last_error: None,
            status_banner: COPY_LABEL_STATUS_READY.to_string(),
            checksum: 0,
        };
        state.recompute_validation();
        state
    }

    #[must_use]
    pub fn sample_workbench() -> Self {
        let sr = DEFAULT_ALBUM_SAMPLE_RATE_HZ;
        let pre_gap = ms_to_sample_frames(2_000, sr).unwrap_or(88_200);
        let tracks = vec![
            AlbumTrackEntry {
                slot_id: 1,
                track_number: 1,
                title: "序曲·晨雾".to_string(),
                performer: "独立音乐人".to_string(),
                songwriter: "独立音乐人".to_string(),
                composer: "独立音乐人".to_string(),
                arranger: "母带工作室".to_string(),
                message: String::new(),
                isrc: Some("CNZ012600001".to_string()),
                audio_asset_id: None,
                trim_start_frames: 0,
                trim_end_frames: u64::from(sr) * 214,
                trim_gain_db: 0.0,
                pre_gap_frames: pre_gap,
                crossfade_overlap_frames: 0,
                crossfade_curve: CrossfadeCurveKind::EqualPowerCosine,
            },
            AlbumTrackEntry {
                slot_id: 2,
                track_number: 2,
                title: "潮汐回响".to_string(),
                performer: "独立音乐人".to_string(),
                songwriter: "独立音乐人".to_string(),
                composer: "独立音乐人".to_string(),
                arranger: "母带工作室".to_string(),
                message: String::new(),
                isrc: Some("CNZ012600002".to_string()),
                audio_asset_id: None,
                trim_start_frames: 0,
                trim_end_frames: u64::from(sr) * 248,
                trim_gain_db: -0.5,
                pre_gap_frames: pre_gap,
                crossfade_overlap_frames: 0,
                crossfade_curve: CrossfadeCurveKind::SCurve,
            },
            AlbumTrackEntry {
                slot_id: 3,
                track_number: 3,
                title: "星轨漫游".to_string(),
                performer: "独立音乐人".to_string(),
                songwriter: "独立音乐人".to_string(),
                composer: "独立音乐人".to_string(),
                arranger: "母带工作室".to_string(),
                message: String::new(),
                isrc: Some("CNZ012600003".to_string()),
                audio_asset_id: None,
                trim_start_frames: 0,
                trim_end_frames: u64::from(sr) * 196,
                trim_gain_db: 0.2,
                pre_gap_frames: 0,
                crossfade_overlap_frames: u64::from(sr) * 2,
                crossfade_curve: CrossfadeCurveKind::EqualPowerCosine,
            },
            AlbumTrackEntry {
                slot_id: 4,
                track_number: 4,
                title: "尾声·余温".to_string(),
                performer: "独立音乐人".to_string(),
                songwriter: "独立音乐人".to_string(),
                composer: "独立音乐人".to_string(),
                arranger: "母带工作室".to_string(),
                message: String::new(),
                isrc: Some("CNZ012600004".to_string()),
                audio_asset_id: None,
                trim_start_frames: 0,
                trim_end_frames: u64::from(sr) * 185,
                trim_gain_db: -0.3,
                pre_gap_frames: pre_gap,
                crossfade_overlap_frames: 0,
                crossfade_curve: CrossfadeCurveKind::Linear,
            },
        ];

        let metadata = AlbumMetadata {
            album_title: "静夜巡航".to_string(),
            album_artist: "独立音乐人".to_string(),
            upc_ean: Some("036000291452".to_string()),
            catalog_number: "UBD-2026-001".to_string(),
            genre_code: 1,
            language_code: 0x09,
            copyright_notice: "版权所有".to_string(),
        };

        let album = MasteringAlbumProjectState {
            medium: DeliveryMedium::RedBookCd,
            sample_rate_hz: sr,
            metadata,
            tracks,
            custom_pq_markers: Vec::new(),
            last_qc_report: None,
        };

        let jobs = vec![
            DeliveryQueueJob {
                job_id: 1,
                label: "发行母带主文件".to_string(),
                format: DeliveryFormat::Wav24,
                status: DeliveryJobStatus::Completed,
                progress: 1.0,
                output_spec: "24位 / 44.1千赫".to_string(),
            },
            DeliveryQueueJob {
                job_id: 2,
                label: "光盘压制镜像".to_string(),
                format: DeliveryFormat::DdpImage,
                status: DeliveryJobStatus::Running,
                progress: 0.64,
                output_spec: "红皮书标准镜像".to_string(),
            },
            DeliveryQueueJob {
                job_id: 3,
                label: "无损归档合集".to_string(),
                format: DeliveryFormat::Flac,
                status: DeliveryJobStatus::Queued,
                progress: 0.0,
                output_spec: "八级无损压缩".to_string(),
            },
            DeliveryQueueJob {
                job_id: 4,
                label: "流媒体试听包".to_string(),
                format: DeliveryFormat::Aac,
                status: DeliveryJobStatus::Queued,
                progress: 0.0,
                output_spec: "256千比特每秒".to_string(),
            },
        ];

        let platform_verdicts = vec![
            (CompliancePlatformKind::AppleMusic, ComplianceVerdict::Pass),
            (CompliancePlatformKind::Spotify, ComplianceVerdict::Pass),
            (
                CompliancePlatformKind::YouTubeMusic,
                ComplianceVerdict::Pass,
            ),
            (CompliancePlatformKind::Tidal, ComplianceVerdict::Pass),
            (CompliancePlatformKind::RedBookCd, ComplianceVerdict::Pass),
        ];

        let mut state = Self {
            theme_id: DawThemeId::Dark,
            album,
            layout_cache: None,
            jobs,
            next_job_id: 5,
            selected_track_idx: Some(0),
            selected_job_id: Some(2),
            active_tab: MasteringDeliveryViewTab::Tracklist,
            isrc_valid_flags: Vec::new(),
            isrc_unique_ok: true,
            upc_valid_ok: true,
            platform_verdicts,
            last_error: None,
            status_banner: COPY_LABEL_STATUS_READY.to_string(),
            checksum: 0,
        };
        state.recompute_validation();
        state
    }

    pub fn recompute_validation(&mut self) {
        self.isrc_valid_flags = self
            .album
            .tracks
            .iter()
            .map(|track| match track.isrc.as_deref() {
                Some(raw) => validate_isrc(raw).is_ok(),
                None => false,
            })
            .collect();

        self.isrc_unique_ok = validate_album_isrc_uniqueness(&self.album.tracks).is_ok();
        self.upc_valid_ok = match self.album.metadata.upc_ean.as_deref() {
            Some(raw) => validate_upc_ean(raw).is_ok(),
            None => false,
        };

        if self.album.tracks.is_empty() {
            self.layout_cache = None;
        } else {
            match compute_album_layout(&self.album) {
                Ok(layout) => {
                    self.layout_cache = Some(layout);
                }
                Err(err) => {
                    self.layout_cache = None;
                    self.last_error = Some(err.to_string());
                }
            }
        }
        self.checksum = self.compute_state_checksum();
    }

    #[must_use]
    pub fn total_msf(&self) -> MsfTimecode {
        self.layout_cache
            .as_ref()
            .map(|layout| layout.total_msf)
            .unwrap_or_default()
    }

    #[must_use]
    pub fn red_book_capacity_ratio(&self) -> f32 {
        let Some(layout) = self.layout_cache.as_ref() else {
            return 0.0;
        };
        let ratio = layout.total_cd_frames as f64 / RED_BOOK_MAX_ALBUM_DURATION_CD_FRAMES as f64;
        ratio.clamp(0.0, 1.25) as f32
    }

    #[must_use]
    pub fn exceeds_red_book_limit(&self) -> bool {
        self.layout_cache
            .as_ref()
            .is_some_and(|layout| layout.exceeds_red_book_limit)
    }

    #[must_use]
    pub fn all_codes_valid(&self) -> bool {
        !self.album.tracks.is_empty()
            && self.isrc_valid_flags.iter().all(|ok| *ok)
            && self.isrc_unique_ok
            && self.upc_valid_ok
    }

    #[must_use]
    pub fn queue_summary(&self) -> DeliveryQueueSummary {
        let mut summary = DeliveryQueueSummary {
            total: self.jobs.len(),
            ..DeliveryQueueSummary::default()
        };
        for job in &self.jobs {
            match job.status {
                DeliveryJobStatus::Queued => summary.queued += 1,
                DeliveryJobStatus::Running => summary.running += 1,
                DeliveryJobStatus::Completed => summary.completed += 1,
                DeliveryJobStatus::Failed => summary.failed += 1,
                DeliveryJobStatus::Cancelled => summary.cancelled += 1,
                DeliveryJobStatus::Blocked => summary.blocked += 1,
            }
        }
        summary
    }

    #[must_use]
    pub fn compute_state_checksum(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let feed = |h: &mut u64, byte: u8| {
            *h ^= u64::from(byte);
            *h = h.wrapping_mul(0x0100_0000_01b3);
        };
        let medium_tag = match self.album.medium {
            DeliveryMedium::RedBookCd => 1u8,
            DeliveryMedium::DigitalAlbum => 2u8,
        };
        feed(&mut hash, medium_tag);
        for b in (self.album.tracks.len() as u64).to_le_bytes() {
            feed(&mut hash, b);
        }
        for track in &self.album.tracks {
            for b in track.slot_id.to_le_bytes() {
                feed(&mut hash, b);
            }
            feed(&mut hash, track.track_number);
            for b in track.pre_gap_frames.to_le_bytes() {
                feed(&mut hash, b);
            }
            for b in track.crossfade_overlap_frames.to_le_bytes() {
                feed(&mut hash, b);
            }
        }
        for job in &self.jobs {
            for b in job.job_id.to_le_bytes() {
                feed(&mut hash, b);
            }
            feed(&mut hash, job.status as u8);
        }
        feed(&mut hash, self.isrc_unique_ok as u8);
        feed(&mut hash, self.upc_valid_ok as u8);
        hash
    }

    pub fn apply_action(&mut self, action: MasteringDeliveryAction) -> bool {
        match action {
            MasteringDeliveryAction::SetTheme(theme_id) => {
                self.theme_id = theme_id;
                self.last_error = None;
                self.status_banner = COPY_LABEL_STATUS_THEME.to_string();
                self.checksum = self.compute_state_checksum();
                true
            }
            MasteringDeliveryAction::SwitchTab(tab) => {
                self.active_tab = tab;
                self.checksum = self.compute_state_checksum();
                true
            }
            MasteringDeliveryAction::SwitchMedium(medium) => {
                self.album.medium = medium;
                self.last_error = None;
                self.status_banner = COPY_LABEL_STATUS_MEDIUM.to_string();
                self.recompute_validation();
                true
            }
            MasteringDeliveryAction::SelectTrack(idx) => {
                if idx < self.album.tracks.len() {
                    self.selected_track_idx = Some(idx);
                    self.last_error = None;
                    true
                } else {
                    self.last_error = Some(COPY_ERR_EMPTY_ALBUM.to_string());
                    false
                }
            }
            MasteringDeliveryAction::MoveTrackUp(idx) => {
                if idx == 0 || idx >= self.album.tracks.len() {
                    self.last_error = Some(COPY_ERR_MOVE_BOUND.to_string());
                    return false;
                }
                self.album.tracks.swap(idx, idx - 1);
                self.renumber_tracks();
                self.selected_track_idx = Some(idx - 1);
                self.last_error = None;
                self.status_banner = COPY_LABEL_STATUS_MOVED.to_string();
                self.recompute_validation();
                true
            }
            MasteringDeliveryAction::MoveTrackDown(idx) => {
                if idx + 1 >= self.album.tracks.len() {
                    self.last_error = Some(COPY_ERR_MOVE_BOUND.to_string());
                    return false;
                }
                self.album.tracks.swap(idx, idx + 1);
                self.renumber_tracks();
                self.selected_track_idx = Some(idx + 1);
                self.last_error = None;
                self.status_banner = COPY_LABEL_STATUS_MOVED.to_string();
                self.recompute_validation();
                true
            }
            MasteringDeliveryAction::SetTrackPreGapMs { index, pre_gap_ms } => {
                let Some(track) = self.album.tracks.get_mut(index) else {
                    self.last_error = Some(COPY_ERR_EMPTY_ALBUM.to_string());
                    return false;
                };
                match ms_to_sample_frames(pre_gap_ms, self.album.sample_rate_hz) {
                    Ok(frames) => {
                        track.pre_gap_frames = frames;
                        track.crossfade_overlap_frames = 0;
                        self.last_error = None;
                        self.status_banner = COPY_LABEL_STATUS_PREGAP.to_string();
                        self.recompute_validation();
                        true
                    }
                    Err(err) => {
                        self.last_error = Some(err.to_string());
                        false
                    }
                }
            }
            MasteringDeliveryAction::CycleTrackCrossfade(index) => {
                let Some(track) = self.album.tracks.get_mut(index) else {
                    self.last_error = Some(COPY_ERR_EMPTY_ALBUM.to_string());
                    return false;
                };
                track.crossfade_curve = match track.crossfade_curve {
                    CrossfadeCurveKind::EqualPowerCosine => CrossfadeCurveKind::Linear,
                    CrossfadeCurveKind::Linear => CrossfadeCurveKind::SCurve,
                    CrossfadeCurveKind::SCurve => CrossfadeCurveKind::Logarithmic,
                    CrossfadeCurveKind::Logarithmic => CrossfadeCurveKind::EqualPowerCosine,
                };
                self.last_error = None;
                self.status_banner = COPY_LABEL_STATUS_XFADE.to_string();
                self.recompute_validation();
                true
            }
            MasteringDeliveryAction::EnqueueJob { format, label } => {
                let status = if self.exceeds_red_book_limit()
                    && self.album.medium == DeliveryMedium::RedBookCd
                {
                    DeliveryJobStatus::Blocked
                } else {
                    DeliveryJobStatus::Queued
                };
                let id = self.next_job_id;
                self.next_job_id += 1;
                let spec = match format {
                    DeliveryFormat::Wav24 => "24位 / 44.1千赫".to_string(),
                    DeliveryFormat::Flac => "八级无损压缩".to_string(),
                    DeliveryFormat::Mp3 => "320千比特每秒".to_string(),
                    DeliveryFormat::Aac => "256千比特每秒".to_string(),
                    DeliveryFormat::Opus => "192千比特每秒".to_string(),
                    DeliveryFormat::DdpImage => "红皮书标准镜像".to_string(),
                };
                self.jobs.push(DeliveryQueueJob {
                    job_id: id,
                    label,
                    format,
                    status,
                    progress: 0.0,
                    output_spec: spec,
                });
                self.selected_job_id = Some(id);
                self.last_error = None;
                self.status_banner = COPY_LABEL_STATUS_ENQUEUED.to_string();
                self.checksum = self.compute_state_checksum();
                true
            }
            MasteringDeliveryAction::CompleteJob(job_id) => {
                let Some(job) = self.jobs.iter_mut().find(|item| item.job_id == job_id) else {
                    self.last_error = Some(COPY_ERR_JOB_NOT_FOUND.to_string());
                    return false;
                };
                job.status = DeliveryJobStatus::Completed;
                job.progress = 1.0;
                self.last_error = None;
                self.status_banner = COPY_LABEL_STATUS_COMPLETED.to_string();
                self.checksum = self.compute_state_checksum();
                true
            }
            MasteringDeliveryAction::FailJob(job_id) => {
                let Some(job) = self.jobs.iter_mut().find(|item| item.job_id == job_id) else {
                    self.last_error = Some(COPY_ERR_JOB_NOT_FOUND.to_string());
                    return false;
                };
                job.status = DeliveryJobStatus::Failed;
                self.last_error = None;
                self.checksum = self.compute_state_checksum();
                true
            }
            MasteringDeliveryAction::RetryJob(job_id) => {
                let Some(job) = self.jobs.iter_mut().find(|item| item.job_id == job_id) else {
                    self.last_error = Some(COPY_ERR_JOB_NOT_FOUND.to_string());
                    return false;
                };
                if job.status != DeliveryJobStatus::Failed
                    && job.status != DeliveryJobStatus::Blocked
                    && job.status != DeliveryJobStatus::Cancelled
                {
                    self.last_error = Some(COPY_ERR_JOB_STATE.to_string());
                    return false;
                }
                job.status = DeliveryJobStatus::Queued;
                job.progress = 0.0;
                self.last_error = None;
                self.status_banner = COPY_LABEL_STATUS_RETRIED.to_string();
                self.checksum = self.compute_state_checksum();
                true
            }
            MasteringDeliveryAction::CancelJob(job_id) => {
                let Some(job) = self.jobs.iter_mut().find(|item| item.job_id == job_id) else {
                    self.last_error = Some(COPY_ERR_JOB_NOT_FOUND.to_string());
                    return false;
                };
                if job.status == DeliveryJobStatus::Completed {
                    self.last_error = Some(COPY_ERR_JOB_STATE.to_string());
                    return false;
                }
                job.status = DeliveryJobStatus::Cancelled;
                self.last_error = None;
                self.status_banner = COPY_LABEL_STATUS_CANCELLED.to_string();
                self.checksum = self.compute_state_checksum();
                true
            }
            MasteringDeliveryAction::SetUpcEan(upc) => {
                self.album.metadata.upc_ean = upc;
                self.recompute_validation();
                if !self.upc_valid_ok {
                    self.last_error = Some(COPY_ERR_CODE_INVALID.to_string());
                } else {
                    self.last_error = None;
                }
                true
            }
        }
    }

    fn renumber_tracks(&mut self) {
        for (idx, track) in self.album.tracks.iter_mut().enumerate() {
            track.track_number = (idx + 1).min(99) as u8;
            if idx == 0 {
                track.crossfade_overlap_frames = 0;
            }
        }
    }
}
