use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_daw_core::podcast_studio::{
    EpisodeChapterMarker, MAX_DUGAN_WEIGHT, MAX_PODCAST_CHAPTERS, MAX_SILENCE_THRESHOLD_DBFS,
    MIN_DUGAN_WEIGHT, MIN_SILENCE_THRESHOLD_DBFS, NonDestructiveEditList,
    PodcastLoudnessComplianceReport, PodcastStudioDocument, PodcastStudioError, SilenceCutWindow,
    SilenceTrimRule, SpeakerRole, build_edit_list_from_cuts, evaluate_loudness_compliance,
    generate_podcasting20_chapters_json, generate_rss_episode_xml, remap_chapters_with_edit_list,
    validate_chapters,
};

pub const MIN_DUCK_DEPTH_DB: f64 = -48.0;
pub const MAX_DUCK_DEPTH_DB: f64 = 0.0;
pub const MIN_DUCK_ATTACK_MS: u16 = 1;
pub const MAX_DUCK_ATTACK_MS: u16 = 500;
pub const MIN_DUCK_RELEASE_MS: u16 = 10;
pub const MAX_DUCK_RELEASE_MS: u16 = 2000;
pub const MIN_MUSIC_EXTRA_DUCK_DB: f64 = -24.0;
pub const MAX_MUSIC_EXTRA_DUCK_DB: f64 = 0.0;
pub const DEFAULT_MAX_HISTORY_DEPTH: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PodcastStudioBridgeError {
    #[error(transparent)]
    Core(#[from] PodcastStudioError),
    #[error("未找到说话人轨道：{track_id}")]
    SpeakerNotFound { track_id: String },
    #[error("未找到章节标记：{chapter_id}")]
    ChapterNotFound { chapter_id: String },
    #[error("阈值参数 {field} 无效：{reason}")]
    InvalidThreshold { field: &'static str, reason: String },
    #[error("当前没有可{action}的编辑操作")]
    EmptyHistory { action: &'static str },
    #[error("章节数量已达上限 {max}")]
    ChapterLimitExceeded { max: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PodcastDuckingSyncConfig {
    pub sidechain_threshold_dbfs: f64,
    pub duck_depth_db: f64,
    pub attack_ms: u16,
    pub release_ms: u16,
    pub music_bed_extra_duck_db: f64,
}

impl Default for PodcastDuckingSyncConfig {
    fn default() -> Self {
        Self {
            sidechain_threshold_dbfs: -32.0,
            duck_depth_db: -12.0,
            attack_ms: 15,
            release_ms: 250,
            music_bed_extra_duck_db: -4.0,
        }
    }
}

impl PodcastDuckingSyncConfig {
    pub fn validate(&self) -> Result<(), PodcastStudioBridgeError> {
        if !self.sidechain_threshold_dbfs.is_finite()
            || !(MIN_SILENCE_THRESHOLD_DBFS..=MAX_SILENCE_THRESHOLD_DBFS)
                .contains(&self.sidechain_threshold_dbfs)
        {
            return Err(PodcastStudioBridgeError::InvalidThreshold {
                field: "sidechain_threshold_dbfs",
                reason: format!(
                    "侧链闪避门限需在 {MIN_SILENCE_THRESHOLD_DBFS}..={MAX_SILENCE_THRESHOLD_DBFS} dBFS 范围内"
                ),
            });
        }
        if !self.duck_depth_db.is_finite()
            || !(MIN_DUCK_DEPTH_DB..=MAX_DUCK_DEPTH_DB).contains(&self.duck_depth_db)
        {
            return Err(PodcastStudioBridgeError::InvalidThreshold {
                field: "duck_depth_db",
                reason: format!("闪避深度需在 {MIN_DUCK_DEPTH_DB}..={MAX_DUCK_DEPTH_DB} dB 范围内"),
            });
        }
        if !(MIN_DUCK_ATTACK_MS..=MAX_DUCK_ATTACK_MS).contains(&self.attack_ms) {
            return Err(PodcastStudioBridgeError::InvalidThreshold {
                field: "attack_ms",
                reason: format!(
                    "起音时间需在 {MIN_DUCK_ATTACK_MS}..={MAX_DUCK_ATTACK_MS} 毫秒范围内"
                ),
            });
        }
        if !(MIN_DUCK_RELEASE_MS..=MAX_DUCK_RELEASE_MS).contains(&self.release_ms) {
            return Err(PodcastStudioBridgeError::InvalidThreshold {
                field: "release_ms",
                reason: format!(
                    "释放时间需在 {MIN_DUCK_RELEASE_MS}..={MAX_DUCK_RELEASE_MS} 毫秒范围内"
                ),
            });
        }
        if !self.music_bed_extra_duck_db.is_finite()
            || !(MIN_MUSIC_EXTRA_DUCK_DB..=MAX_MUSIC_EXTRA_DUCK_DB)
                .contains(&self.music_bed_extra_duck_db)
        {
            return Err(PodcastStudioBridgeError::InvalidThreshold {
                field: "music_bed_extra_duck_db",
                reason: format!(
                    "背景配乐额外闪避深度需在 {MIN_MUSIC_EXTRA_DUCK_DB}..={MAX_MUSIC_EXTRA_DUCK_DB} dB 范围内"
                ),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpeakerDuckingState {
    pub track_id: String,
    pub display_name: String,
    pub role: SpeakerRole,
    pub target_lufs: f64,
    pub dugan_weight: f64,
    pub ducking_threshold_dbfs: f64,
    pub ducking_depth_db: f64,
    pub exempt_from_silence_trim: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PodcastDuckingSyncSnapshot {
    pub generation: u64,
    pub config: PodcastDuckingSyncConfig,
    pub speaker_states: Vec<SpeakerDuckingState>,
    pub active_dialogue_count: usize,
    pub music_bed_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PodcastAtomicSyncSnapshot {
    pub generation: u64,
    pub ducking_threshold_dbfs: f32,
    pub duck_depth_db: f32,
    pub silence_threshold_dbfs: f32,
    pub active_chapter_count: usize,
    pub saved_duration_ms: u64,
}

#[derive(Debug)]
pub struct PodcastStudioAtomicSync {
    generation: AtomicU64,
    ducking_threshold_bits: AtomicU32,
    duck_depth_bits: AtomicU32,
    silence_threshold_bits: AtomicU32,
    active_chapter_count: AtomicUsize,
    saved_duration_ms: AtomicU64,
    pending_undo_count: AtomicU64,
    pending_redo_count: AtomicU64,
}

impl Default for PodcastStudioAtomicSync {
    fn default() -> Self {
        Self::new()
    }
}

impl PodcastStudioAtomicSync {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            generation: AtomicU64::new(0),
            ducking_threshold_bits: AtomicU32::new((-32.0_f32).to_bits()),
            duck_depth_bits: AtomicU32::new((-12.0_f32).to_bits()),
            silence_threshold_bits: AtomicU32::new((-42.0_f32).to_bits()),
            active_chapter_count: AtomicUsize::new(0),
            saved_duration_ms: AtomicU64::new(0),
            pending_undo_count: AtomicU64::new(0),
            pending_redo_count: AtomicU64::new(0),
        }
    }

    pub fn publish_snapshot(
        &self,
        ducking_threshold_dbfs: f32,
        duck_depth_db: f32,
        silence_threshold_dbfs: f32,
        active_chapter_count: usize,
        saved_duration_ms: u64,
    ) {
        self.ducking_threshold_bits.store(
            sanitize_f32(ducking_threshold_dbfs).to_bits(),
            Ordering::Relaxed,
        );
        self.duck_depth_bits
            .store(sanitize_f32(duck_depth_db).to_bits(), Ordering::Relaxed);
        self.silence_threshold_bits.store(
            sanitize_f32(silence_threshold_dbfs).to_bits(),
            Ordering::Relaxed,
        );
        self.active_chapter_count
            .store(active_chapter_count, Ordering::Relaxed);
        self.saved_duration_ms
            .store(saved_duration_ms, Ordering::Relaxed);
        self.generation.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn read_snapshot(&self) -> PodcastAtomicSyncSnapshot {
        let generation = self.generation.load(Ordering::Acquire);
        PodcastAtomicSyncSnapshot {
            generation,
            ducking_threshold_dbfs: f32::from_bits(
                self.ducking_threshold_bits.load(Ordering::Relaxed),
            ),
            duck_depth_db: f32::from_bits(self.duck_depth_bits.load(Ordering::Relaxed)),
            silence_threshold_dbfs: f32::from_bits(
                self.silence_threshold_bits.load(Ordering::Relaxed),
            ),
            active_chapter_count: self.active_chapter_count.load(Ordering::Relaxed),
            saved_duration_ms: self.saved_duration_ms.load(Ordering::Relaxed),
        }
    }

    pub fn request_undo(&self) {
        self.pending_undo_count.fetch_add(1, Ordering::Release);
    }

    pub fn request_redo(&self) {
        self.pending_redo_count.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn take_pending_undo_count(&self) -> u64 {
        self.pending_undo_count.swap(0, Ordering::AcqRel)
    }

    #[must_use]
    pub fn take_pending_redo_count(&self) -> u64 {
        self.pending_redo_count.swap(0, Ordering::AcqRel)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SilenceTrimPreview {
    pub rule: SilenceTrimRule,
    pub candidate_cuts: Vec<SilenceCutWindow>,
    pub preview_edit_list: NonDestructiveEditList,
    pub remapped_chapters: Vec<EpisodeChapterMarker>,
    pub source_duration_ms: u64,
    pub edited_duration_ms: u64,
    pub saved_duration_ms: u64,
    pub saved_ratio_percent: f64,
    pub active_cut_count: usize,
    pub exempt_cut_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
struct PodcastHistorySnapshot {
    document: PodcastStudioDocument,
    ducking_config: PodcastDuckingSyncConfig,
    label_zh: String,
}

#[derive(Debug)]
pub struct PodcastStudioBridge {
    document: PodcastStudioDocument,
    ducking_config: PodcastDuckingSyncConfig,
    undo_stack: Vec<PodcastHistorySnapshot>,
    redo_stack: Vec<PodcastHistorySnapshot>,
    max_history: usize,
    revision: u64,
    atomic_sync: PodcastStudioAtomicSync,
}

impl PodcastStudioBridge {
    pub fn new(document: PodcastStudioDocument) -> Result<Self, PodcastStudioBridgeError> {
        Self::with_config(
            document,
            PodcastDuckingSyncConfig::default(),
            DEFAULT_MAX_HISTORY_DEPTH,
        )
    }

    pub fn with_config(
        document: PodcastStudioDocument,
        ducking_config: PodcastDuckingSyncConfig,
        max_history: usize,
    ) -> Result<Self, PodcastStudioBridgeError> {
        document.validate()?;
        ducking_config.validate()?;
        let bridge = Self {
            document,
            ducking_config,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history: max_history.clamp(1, 512),
            revision: 0,
            atomic_sync: PodcastStudioAtomicSync::new(),
        };
        bridge.publish_atomic_state();
        Ok(bridge)
    }

    #[must_use]
    pub const fn document(&self) -> &PodcastStudioDocument {
        &self.document
    }

    #[must_use]
    pub const fn ducking_config(&self) -> PodcastDuckingSyncConfig {
        self.ducking_config
    }

    #[must_use]
    pub const fn atomic_sync(&self) -> &PodcastStudioAtomicSync {
        &self.atomic_sync
    }

    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    #[must_use]
    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    #[must_use]
    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    #[must_use]
    pub fn list_chapters(&self) -> &[EpisodeChapterMarker] {
        &self.document.chapters
    }

    #[must_use]
    pub fn get_chapter(&self, chapter_id: &str) -> Option<&EpisodeChapterMarker> {
        self.document
            .chapters
            .iter()
            .find(|chapter| chapter.id == chapter_id)
    }

    #[must_use]
    pub fn effective_chapters(&self) -> Vec<EpisodeChapterMarker> {
        self.document.effective_chapters()
    }

    pub fn sync_speaker_ducking(
        &mut self,
        config: PodcastDuckingSyncConfig,
        speaker_weights: &BTreeMap<String, f64>,
    ) -> Result<PodcastDuckingSyncSnapshot, PodcastStudioBridgeError> {
        config.validate()?;
        let mut next_doc = self.document.clone();
        for (track_id, weight) in speaker_weights {
            if !weight.is_finite() || !(MIN_DUGAN_WEIGHT..=MAX_DUGAN_WEIGHT).contains(weight) {
                return Err(PodcastStudioBridgeError::InvalidThreshold {
                    field: "dugan_weight",
                    reason: format!(
                        "说话人 {track_id} 的自动混音权重需在 {MIN_DUGAN_WEIGHT}..={MAX_DUGAN_WEIGHT} 范围内"
                    ),
                });
            }
            let Some(speaker) = next_doc
                .speakers
                .iter_mut()
                .find(|item| item.track_id == *track_id)
            else {
                return Err(PodcastStudioBridgeError::SpeakerNotFound {
                    track_id: track_id.clone(),
                });
            };
            speaker.dugan_weight = *weight;
        }
        next_doc.validate()?;
        self.commit_state(next_doc, config, "同步多说话人闪避阈值");
        Ok(self.speaker_ducking_snapshot())
    }

    #[must_use]
    pub fn speaker_ducking_snapshot(&self) -> PodcastDuckingSyncSnapshot {
        let mut speaker_states = Vec::with_capacity(self.document.speakers.len());
        let mut active_dialogue_count = 0_usize;
        let mut music_bed_count = 0_usize;

        for speaker in &self.document.speakers {
            let weight_bias_db = (speaker.dugan_weight.max(MIN_DUGAN_WEIGHT).log2()) * 3.0;
            let ducking_threshold_dbfs = (self.ducking_config.sidechain_threshold_dbfs
                - weight_bias_db)
                .clamp(MIN_SILENCE_THRESHOLD_DBFS, MAX_SILENCE_THRESHOLD_DBFS);
            let ducking_depth_db = if speaker.role == SpeakerRole::MusicBed {
                music_bed_count = music_bed_count.saturating_add(1);
                (self.ducking_config.duck_depth_db + self.ducking_config.music_bed_extra_duck_db)
                    .clamp(MIN_DUCK_DEPTH_DB, MAX_DUCK_DEPTH_DB)
            } else {
                if speaker.role.is_dialogue_role() {
                    active_dialogue_count = active_dialogue_count.saturating_add(1);
                }
                self.ducking_config.duck_depth_db
            };

            speaker_states.push(SpeakerDuckingState {
                track_id: speaker.track_id.clone(),
                display_name: speaker.display_name.clone(),
                role: speaker.role,
                target_lufs: speaker.target_lufs,
                dugan_weight: speaker.dugan_weight,
                ducking_threshold_dbfs,
                ducking_depth_db,
                exempt_from_silence_trim: speaker.exempt_from_silence_trim,
            });
        }

        PodcastDuckingSyncSnapshot {
            generation: self.revision,
            config: self.ducking_config,
            speaker_states,
            active_dialogue_count,
            music_bed_count,
        }
    }

    pub fn update_silence_trim_rule(
        &mut self,
        rule: SilenceTrimRule,
    ) -> Result<(), PodcastStudioBridgeError> {
        rule.validate()?;
        let mut next_doc = self.document.clone();
        next_doc.trim_rule = rule;
        next_doc.validate()?;
        self.commit_state(next_doc, self.ducking_config, "更新静音修剪规则");
        Ok(())
    }

    pub fn preview_silence_trim(
        &self,
        cuts: &[SilenceCutWindow],
        override_rule: Option<SilenceTrimRule>,
    ) -> Result<SilenceTrimPreview, PodcastStudioBridgeError> {
        let rule = override_rule.unwrap_or(self.document.trim_rule);
        rule.validate()?;
        let source_duration_ms = if self.document.edit_list.source_duration_ms > 0 {
            self.document.edit_list.source_duration_ms
        } else {
            self.document
                .chapters
                .iter()
                .map(|chapter| chapter.end_ms)
                .max()
                .unwrap_or(0)
        };
        let preview_edit_list =
            build_edit_list_from_cuts(source_duration_ms, cuts, rule.crossfade_ms)?;
        let remapped_chapters =
            remap_chapters_with_edit_list(&self.document.chapters, &preview_edit_list);
        let saved_duration_ms = preview_edit_list.saved_duration_ms();
        let saved_ratio_percent = if source_duration_ms > 0 {
            (saved_duration_ms as f64) * 100.0 / (source_duration_ms as f64)
        } else {
            0.0
        };
        let active_cut_count = cuts.iter().filter(|window| !window.exempt).count();
        let exempt_cut_count = cuts.len().saturating_sub(active_cut_count);

        Ok(SilenceTrimPreview {
            rule,
            candidate_cuts: cuts.to_vec(),
            edited_duration_ms: preview_edit_list.edited_duration_ms,
            preview_edit_list,
            remapped_chapters,
            source_duration_ms,
            saved_duration_ms,
            saved_ratio_percent,
            active_cut_count,
            exempt_cut_count,
        })
    }

    pub fn apply_silence_trim_preview(
        &mut self,
        preview: &SilenceTrimPreview,
    ) -> Result<NonDestructiveEditList, PodcastStudioBridgeError> {
        preview.rule.validate()?;
        preview.preview_edit_list.validate()?;
        let mut next_doc = self.document.clone();
        next_doc.trim_rule = preview.rule;
        let applied = next_doc.apply_silence_trim_plan(&preview.candidate_cuts)?;
        next_doc.validate()?;
        self.commit_state(next_doc, self.ducking_config, "应用静音修剪方案");
        Ok(applied)
    }

    pub fn add_chapter(
        &mut self,
        marker: EpisodeChapterMarker,
    ) -> Result<usize, PodcastStudioBridgeError> {
        if self.document.chapters.len() >= MAX_PODCAST_CHAPTERS {
            return Err(PodcastStudioBridgeError::ChapterLimitExceeded {
                max: MAX_PODCAST_CHAPTERS,
            });
        }
        let mut next_doc = self.document.clone();
        let insert_idx = next_doc
            .chapters
            .iter()
            .position(|existing| marker.start_ms < existing.start_ms)
            .unwrap_or(next_doc.chapters.len());
        next_doc.chapters.insert(insert_idx, marker);
        validate_chapters(&next_doc.chapters, &next_doc.cover_catalog)?;
        next_doc.validate()?;
        self.commit_state(next_doc, self.ducking_config, "新增章节标记");
        Ok(insert_idx)
    }

    pub fn update_chapter(
        &mut self,
        chapter_id: &str,
        updated: EpisodeChapterMarker,
    ) -> Result<(), PodcastStudioBridgeError> {
        let mut next_doc = self.document.clone();
        let Some(index) = next_doc
            .chapters
            .iter()
            .position(|existing| existing.id == chapter_id)
        else {
            return Err(PodcastStudioBridgeError::ChapterNotFound {
                chapter_id: chapter_id.to_string(),
            });
        };
        next_doc.chapters[index] = updated;
        next_doc.chapters.sort_by_key(|chapter| chapter.start_ms);
        validate_chapters(&next_doc.chapters, &next_doc.cover_catalog)?;
        next_doc.validate()?;
        self.commit_state(next_doc, self.ducking_config, "更新章节标记");
        Ok(())
    }

    pub fn remove_chapter(
        &mut self,
        chapter_id: &str,
    ) -> Result<EpisodeChapterMarker, PodcastStudioBridgeError> {
        let mut next_doc = self.document.clone();
        let Some(index) = next_doc
            .chapters
            .iter()
            .position(|existing| existing.id == chapter_id)
        else {
            return Err(PodcastStudioBridgeError::ChapterNotFound {
                chapter_id: chapter_id.to_string(),
            });
        };
        let removed = next_doc.chapters.remove(index);
        next_doc.validate()?;
        self.commit_state(next_doc, self.ducking_config, "删除章节标记");
        Ok(removed)
    }

    pub fn undo(&mut self) -> Result<String, PodcastStudioBridgeError> {
        let Some(previous) = self.undo_stack.pop() else {
            return Err(PodcastStudioBridgeError::EmptyHistory { action: "撤销" });
        };
        let current = PodcastHistorySnapshot {
            document: self.document.clone(),
            ducking_config: self.ducking_config,
            label_zh: previous.label_zh.clone(),
        };
        self.redo_stack.push(current);
        self.document = previous.document;
        self.ducking_config = previous.ducking_config;
        self.revision = self.revision.saturating_add(1);
        self.publish_atomic_state();
        Ok(previous.label_zh)
    }

    pub fn redo(&mut self) -> Result<String, PodcastStudioBridgeError> {
        let Some(next) = self.redo_stack.pop() else {
            return Err(PodcastStudioBridgeError::EmptyHistory { action: "重做" });
        };
        let current = PodcastHistorySnapshot {
            document: self.document.clone(),
            ducking_config: self.ducking_config,
            label_zh: next.label_zh.clone(),
        };
        self.undo_stack.push(current);
        self.document = next.document;
        self.ducking_config = next.ducking_config;
        self.revision = self.revision.saturating_add(1);
        self.publish_atomic_state();
        Ok(next.label_zh)
    }

    pub fn drain_atomic_history_requests(&mut self) -> (usize, usize) {
        let undo_reqs = self.atomic_sync.take_pending_undo_count();
        let redo_reqs = self.atomic_sync.take_pending_redo_count();
        let mut applied_undos = 0_usize;
        let mut applied_redos = 0_usize;

        for _ in 0..undo_reqs {
            if self.undo().is_ok() {
                applied_undos = applied_undos.saturating_add(1);
            } else {
                break;
            }
        }
        for _ in 0..redo_reqs {
            if self.redo().is_ok() {
                applied_redos = applied_redos.saturating_add(1);
            } else {
                break;
            }
        }
        (applied_undos, applied_redos)
    }

    pub fn export_chapters_json(&self) -> Result<String, PodcastStudioBridgeError> {
        Ok(generate_podcasting20_chapters_json(&self.document)?)
    }

    pub fn export_rss_xml(
        &self,
        audio_url: &str,
        chapters_json_url: Option<&str>,
    ) -> Result<String, PodcastStudioBridgeError> {
        Ok(generate_rss_episode_xml(
            &self.document,
            audio_url,
            chapters_json_url,
        )?)
    }

    pub fn evaluate_delivery_loudness(
        &self,
        measured_lufs: f64,
        measured_true_peak_dbtp: f64,
    ) -> Result<PodcastLoudnessComplianceReport, PodcastStudioBridgeError> {
        Ok(evaluate_loudness_compliance(
            self.document.delivery_standard,
            measured_lufs,
            measured_true_peak_dbtp,
        )?)
    }

    fn commit_state(
        &mut self,
        next_doc: PodcastStudioDocument,
        next_ducking: PodcastDuckingSyncConfig,
        label_zh: &'static str,
    ) {
        let snapshot = PodcastHistorySnapshot {
            document: self.document.clone(),
            ducking_config: self.ducking_config,
            label_zh: label_zh.to_string(),
        };
        if self.undo_stack.len() >= self.max_history {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snapshot);
        self.redo_stack.clear();
        self.document = next_doc;
        self.ducking_config = next_ducking;
        self.revision = self.revision.saturating_add(1);
        self.publish_atomic_state();
    }

    fn publish_atomic_state(&self) {
        self.atomic_sync.publish_snapshot(
            self.ducking_config.sidechain_threshold_dbfs as f32,
            self.ducking_config.duck_depth_db as f32,
            self.document.trim_rule.threshold_dbfs as f32,
            self.document.chapters.len(),
            self.document.edit_list.saved_duration_ms(),
        );
    }
}

#[inline]
fn sanitize_f32(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use unbound_daw_core::podcast_studio::{
        CoverAssetRef, PodcastDeliveryStandard, SpeakerRoleTrack,
    };

    fn sample_document() -> PodcastStudioDocument {
        let mut cover_catalog = BTreeMap::new();
        cover_catalog.insert(
            1,
            CoverAssetRef {
                asset_uri: "https://example.com/cover-1.jpg".to_string(),
                mime_type: "image/jpeg".to_string(),
                width_px: 1400,
                height_px: 1400,
                alt_text: "封面图一".to_string(),
            },
        );
        PodcastStudioDocument {
            show_title: "技术夜话".to_string(),
            episode_title: "第十二期：播客自动化工作流".to_string(),
            author: "彭嘉旭".to_string(),
            language_tag: "zh-CN".to_string(),
            delivery_standard: PodcastDeliveryStandard::ApplePodcastsStereo,
            speakers: vec![
                SpeakerRoleTrack {
                    track_id: "host".to_string(),
                    display_name: "主持人".to_string(),
                    role: SpeakerRole::Host,
                    color_slot: 0,
                    target_lufs: -16.0,
                    dugan_weight: 1.0,
                    exempt_from_silence_trim: false,
                },
                SpeakerRoleTrack {
                    track_id: "guest".to_string(),
                    display_name: "嘉宾".to_string(),
                    role: SpeakerRole::Guest,
                    color_slot: 1,
                    target_lufs: -16.0,
                    dugan_weight: 1.0,
                    exempt_from_silence_trim: false,
                },
                SpeakerRoleTrack {
                    track_id: "bgm".to_string(),
                    display_name: "背景配乐".to_string(),
                    role: SpeakerRole::MusicBed,
                    color_slot: 2,
                    target_lufs: -24.0,
                    dugan_weight: 0.5,
                    exempt_from_silence_trim: true,
                },
            ],
            chapters: vec![
                EpisodeChapterMarker {
                    id: "ch1".to_string(),
                    title: "开场导语".to_string(),
                    summary: "介绍本期话题".to_string(),
                    cover_index: Some(1),
                    start_ms: 0,
                    end_ms: 10_000,
                    link_url: None,
                    show_in_toc: true,
                },
                EpisodeChapterMarker {
                    id: "ch2".to_string(),
                    title: "核心讨论".to_string(),
                    summary: "深入拆解播客自动化管线".to_string(),
                    cover_index: None,
                    start_ms: 10_000,
                    end_ms: 30_000,
                    link_url: Some("https://example.com/topic".to_string()),
                    show_in_toc: true,
                },
            ],
            trim_rule: SilenceTrimRule::default(),
            edit_list: NonDestructiveEditList::identity(30_000),
            cover_catalog,
        }
    }

    #[test]
    fn default_bridge_initializes_cleanly() -> Result<(), PodcastStudioBridgeError> {
        let bridge = PodcastStudioBridge::new(sample_document())?;
        assert_eq!(bridge.revision(), 0);
        assert!(!bridge.can_undo());
        assert!(!bridge.can_redo());
        let snap = bridge.atomic_sync().read_snapshot();
        assert_eq!(snap.active_chapter_count, 2);
        assert_eq!(snap.saved_duration_ms, 0);
        assert!((snap.ducking_threshold_dbfs - (-32.0)).abs() < 1e-4);
        Ok(())
    }

    #[test]
    fn ducking_threshold_sync_updates_speakers_and_atomic_state()
    -> Result<(), PodcastStudioBridgeError> {
        let mut bridge = PodcastStudioBridge::new(sample_document())?;
        let config = PodcastDuckingSyncConfig {
            sidechain_threshold_dbfs: -28.0,
            duck_depth_db: -10.0,
            attack_ms: 12,
            release_ms: 300,
            music_bed_extra_duck_db: -6.0,
        };
        let mut weights = BTreeMap::new();
        weights.insert("host".to_string(), 2.0);
        weights.insert("bgm".to_string(), 0.5);

        let synced = bridge.sync_speaker_ducking(config, &weights)?;
        assert_eq!(synced.active_dialogue_count, 2);
        assert_eq!(synced.music_bed_count, 1);
        assert!((synced.speaker_states[0].ducking_threshold_dbfs - (-31.0)).abs() < 1e-6);
        assert!((synced.speaker_states[2].ducking_depth_db - (-16.0)).abs() < 1e-6);
        assert!(bridge.can_undo());
        let atomic = bridge.atomic_sync().read_snapshot();
        assert!((atomic.ducking_threshold_dbfs - (-28.0)).abs() < 1e-4);
        assert!((atomic.duck_depth_db - (-10.0)).abs() < 1e-4);
        Ok(())
    }

    #[test]
    fn ducking_threshold_sync_rejects_invalid_and_rolls_back_atomically()
    -> Result<(), PodcastStudioBridgeError> {
        let mut bridge = PodcastStudioBridge::new(sample_document())?;
        let bad_config = PodcastDuckingSyncConfig {
            sidechain_threshold_dbfs: 2.0,
            ..PodcastDuckingSyncConfig::default()
        };
        let err = bridge.sync_speaker_ducking(bad_config, &BTreeMap::new());
        assert!(err.is_err());
        assert_eq!(bridge.revision(), 0);
        assert!(!bridge.can_undo());

        let mut missing_speaker = BTreeMap::new();
        missing_speaker.insert("ghost".to_string(), 1.0);
        let err_missing =
            bridge.sync_speaker_ducking(PodcastDuckingSyncConfig::default(), &missing_speaker);
        assert!(matches!(
            err_missing,
            Err(PodcastStudioBridgeError::SpeakerNotFound { .. })
        ));
        assert_eq!(bridge.revision(), 0);
        Ok(())
    }

    #[test]
    fn silence_trim_preview_is_non_destructive_and_calculates_savings()
    -> Result<(), PodcastStudioBridgeError> {
        let bridge = PodcastStudioBridge::new(sample_document())?;
        let cuts = vec![
            SilenceCutWindow {
                start_ms: 2_000,
                end_ms: 5_000,
                exempt: false,
            },
            SilenceCutWindow {
                start_ms: 12_000,
                end_ms: 15_000,
                exempt: true,
            },
        ];
        let preview = bridge.preview_silence_trim(&cuts, None)?;
        assert_eq!(preview.source_duration_ms, 30_000);
        assert_eq!(preview.edited_duration_ms, 27_000);
        assert_eq!(preview.saved_duration_ms, 3_000);
        assert!((preview.saved_ratio_percent - 10.0).abs() < 1e-6);
        assert_eq!(preview.active_cut_count, 1);
        assert_eq!(preview.exempt_cut_count, 1);
        assert_eq!(preview.remapped_chapters[0].end_ms, 7_000);
        assert_eq!(preview.remapped_chapters[1].start_ms, 7_000);
        assert_eq!(preview.remapped_chapters[1].end_ms, 27_000);
        assert_eq!(bridge.revision(), 0);
        assert_eq!(bridge.document().edit_list.edited_duration_ms, 30_000);
        Ok(())
    }

    #[test]
    fn apply_silence_trim_preview_updates_edit_list_and_remaps_chapters()
    -> Result<(), PodcastStudioBridgeError> {
        let mut bridge = PodcastStudioBridge::new(sample_document())?;
        let cuts = vec![SilenceCutWindow {
            start_ms: 2_000,
            end_ms: 6_000,
            exempt: false,
        }];
        let preview = bridge.preview_silence_trim(&cuts, None)?;
        let applied = bridge.apply_silence_trim_preview(&preview)?;
        assert_eq!(applied.edited_duration_ms, 26_000);
        assert_eq!(
            bridge.atomic_sync().read_snapshot().saved_duration_ms,
            4_000
        );
        let eff = bridge.effective_chapters();
        assert_eq!(eff[0].end_ms, 6_000);
        assert_eq!(eff[1].start_ms, 6_000);
        assert_eq!(eff[1].end_ms, 26_000);
        Ok(())
    }

    #[test]
    fn chapter_crud_add_update_remove_and_sorted_insertion() -> Result<(), PodcastStudioBridgeError>
    {
        let mut bridge = PodcastStudioBridge::new(sample_document())?;
        let ch3 = EpisodeChapterMarker {
            id: "ch3".to_string(),
            title: "总结与问答".to_string(),
            summary: "收尾回顾".to_string(),
            cover_index: None,
            start_ms: 30_000,
            end_ms: 40_000,
            link_url: None,
            show_in_toc: true,
        };
        let idx = bridge.add_chapter(ch3)?;
        assert_eq!(idx, 2);
        assert_eq!(bridge.list_chapters().len(), 3);

        let updated = EpisodeChapterMarker {
            id: "ch3".to_string(),
            title: "观众问答精选".to_string(),
            summary: "精选三个问题".to_string(),
            cover_index: Some(1),
            start_ms: 30_000,
            end_ms: 42_000,
            link_url: None,
            show_in_toc: false,
        };
        bridge.update_chapter("ch3", updated)?;
        let fetched = bridge.get_chapter("ch3");
        assert_eq!(fetched.map(|c| c.title.as_str()), Some("观众问答精选"));

        let removed = bridge.remove_chapter("ch3")?;
        assert_eq!(removed.id, "ch3");
        assert_eq!(bridge.list_chapters().len(), 2);
        assert_eq!(bridge.atomic_sync().read_snapshot().active_chapter_count, 2);
        Ok(())
    }

    #[test]
    fn chapter_crud_rejects_overlap_duplicate_and_missing_cover_atomically()
    -> Result<(), PodcastStudioBridgeError> {
        let mut bridge = PodcastStudioBridge::new(sample_document())?;
        let overlap = EpisodeChapterMarker {
            id: "ch_overlap".to_string(),
            title: "重叠章节".to_string(),
            summary: String::new(),
            cover_index: None,
            start_ms: 5_000,
            end_ms: 12_000,
            link_url: None,
            show_in_toc: true,
        };
        assert!(bridge.add_chapter(overlap).is_err());

        let duplicate = EpisodeChapterMarker {
            id: "ch1".to_string(),
            title: "重复标识".to_string(),
            summary: String::new(),
            cover_index: None,
            start_ms: 30_000,
            end_ms: 35_000,
            link_url: None,
            show_in_toc: true,
        };
        assert!(bridge.add_chapter(duplicate).is_err());

        let missing_cover = EpisodeChapterMarker {
            id: "ch_cover".to_string(),
            title: "缺失封面".to_string(),
            summary: String::new(),
            cover_index: Some(99),
            start_ms: 30_000,
            end_ms: 35_000,
            link_url: None,
            show_in_toc: true,
        };
        assert!(bridge.add_chapter(missing_cover).is_err());
        assert_eq!(bridge.list_chapters().len(), 2);
        assert_eq!(bridge.revision(), 0);
        assert!(!bridge.can_undo());
        Ok(())
    }

    #[test]
    fn undo_redo_restores_chapters_ducking_and_edit_list_atomically()
    -> Result<(), PodcastStudioBridgeError> {
        let mut bridge = PodcastStudioBridge::new(sample_document())?;
        let ch3 = EpisodeChapterMarker {
            id: "ch3".to_string(),
            title: "附录".to_string(),
            summary: String::new(),
            cover_index: None,
            start_ms: 30_000,
            end_ms: 35_000,
            link_url: None,
            show_in_toc: true,
        };
        bridge.add_chapter(ch3)?;

        let new_duck = PodcastDuckingSyncConfig {
            sidechain_threshold_dbfs: -26.0,
            ..PodcastDuckingSyncConfig::default()
        };
        bridge.sync_speaker_ducking(new_duck, &BTreeMap::new())?;

        let cuts = vec![SilenceCutWindow {
            start_ms: 1_000,
            end_ms: 3_000,
            exempt: false,
        }];
        let preview = bridge.preview_silence_trim(&cuts, None)?;
        bridge.apply_silence_trim_preview(&preview)?;

        assert_eq!(bridge.undo_depth(), 3);
        assert_eq!(bridge.undo()?, "应用静音修剪方案");
        assert_eq!(bridge.document().edit_list.saved_duration_ms(), 0);
        assert_eq!(bridge.undo()?, "同步多说话人闪避阈值");
        assert!((bridge.ducking_config().sidechain_threshold_dbfs - (-32.0)).abs() < 1e-6);
        assert_eq!(bridge.undo()?, "新增章节标记");
        assert_eq!(bridge.list_chapters().len(), 2);

        assert_eq!(bridge.redo()?, "新增章节标记");
        assert_eq!(bridge.list_chapters().len(), 3);
        assert_eq!(bridge.redo()?, "同步多说话人闪避阈值");
        assert!((bridge.ducking_config().sidechain_threshold_dbfs - (-26.0)).abs() < 1e-6);
        assert_eq!(bridge.redo()?, "应用静音修剪方案");
        assert_eq!(bridge.document().edit_list.saved_duration_ms(), 2_000);
        Ok(())
    }

    #[test]
    fn new_mutation_clears_redo_stack_and_respects_history_cap()
    -> Result<(), PodcastStudioBridgeError> {
        let mut bridge = PodcastStudioBridge::with_config(
            sample_document(),
            PodcastDuckingSyncConfig::default(),
            2,
        )?;
        for idx in 0..3_u64 {
            let marker = EpisodeChapterMarker {
                id: format!("c_{idx}"),
                title: format!("章节 {idx}"),
                summary: String::new(),
                cover_index: None,
                start_ms: 30_000 + idx * 5_000,
                end_ms: 35_000 + idx * 5_000,
                link_url: None,
                show_in_toc: true,
            };
            bridge.add_chapter(marker)?;
        }
        assert_eq!(bridge.undo_depth(), 2);
        bridge.undo()?;
        assert_eq!(bridge.redo_depth(), 1);
        bridge.update_silence_trim_rule(SilenceTrimRule {
            threshold_dbfs: -38.0,
            ..SilenceTrimRule::default()
        })?;
        assert_eq!(bridge.redo_depth(), 0);
        Ok(())
    }

    #[test]
    fn atomic_history_requests_drain_and_apply_safely() -> Result<(), PodcastStudioBridgeError> {
        let mut bridge = PodcastStudioBridge::new(sample_document())?;
        bridge.update_silence_trim_rule(SilenceTrimRule {
            threshold_dbfs: -40.0,
            ..SilenceTrimRule::default()
        })?;
        bridge.atomic_sync().request_undo();
        bridge.atomic_sync().request_undo();
        let (undos, redos) = bridge.drain_atomic_history_requests();
        assert_eq!(undos, 1);
        assert_eq!(redos, 0);
        assert!((bridge.document().trim_rule.threshold_dbfs - (-42.0)).abs() < 1e-6);

        bridge.atomic_sync().request_redo();
        let (undos2, redos2) = bridge.drain_atomic_history_requests();
        assert_eq!(undos2, 0);
        assert_eq!(redos2, 1);
        assert!((bridge.document().trim_rule.threshold_dbfs - (-40.0)).abs() < 1e-6);
        Ok(())
    }

    #[test]
    fn export_chapters_json_rss_and_loudness_evaluation() -> Result<(), PodcastStudioBridgeError> {
        let bridge = PodcastStudioBridge::new(sample_document())?;
        let json = bridge.export_chapters_json()?;
        assert!(json.contains("开场导语"));
        assert!(json.contains("核心讨论"));

        let rss = bridge.export_rss_xml(
            "https://example.com/episode-12.mp3",
            Some("https://example.com/chapters.json"),
        )?;
        assert!(rss.contains("技术夜话"));
        assert!(rss.contains("podcast:chapters"));

        let report = bridge.evaluate_delivery_loudness(-16.2, -1.5)?;
        assert!(report.overall_compliant);
        Ok(())
    }
}
