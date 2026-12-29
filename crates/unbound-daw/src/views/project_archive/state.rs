use std::collections::BTreeMap;

use unbound_daw_core::id::AudioAssetId;
use unbound_daw_core::project_archive::{
    ArchiveLoadResult, ArchiveSummary, MissingAssetDescriptor, ProjectArchiveMetadata,
    RelocationResolution, RelocationScanReport,
};
use unbound_ui::theme::ThemeKind;

use crate::views::project_archive::copy::{
    COPY_CONFIRM_SAVING, COPY_META_SAVED_STATUS, COPY_RELOC_DECISION_MANUAL,
    COPY_RELOC_DECISION_SELECTED, COPY_RELOC_DECISION_SILENT, COPY_STATUS_READY,
};
use crate::views::project_archive::types::{
    ArchiveConfirmModel, ArchiveDialogTab, MetadataEditorModel, MissingAssetRowUi,
    ProjectArchiveAction, RelocationCandidateUi, RelocationRowDecision,
};

#[derive(Debug, Clone)]
pub struct ProjectArchiveViewState {
    pub active_tab: ArchiveDialogTab,
    pub theme: ThemeKind,
    pub confirm: ArchiveConfirmModel,
    pub metadata: MetadataEditorModel,
    pub missing_rows: Vec<MissingAssetRowUi>,
    pub scanned_file_count: usize,
    pub status_message: String,
    pub archive_save_requested: bool,
    pub metadata_save_requested: bool,
    pub scan_requested: bool,
    pub batch_relocate_requested: bool,
    pub placeholder_open_requested: bool,
}

impl Default for ProjectArchiveViewState {
    fn default() -> Self {
        Self {
            active_tab: ArchiveDialogTab::ArchiveConfirm,
            theme: ThemeKind::Dark,
            confirm: ArchiveConfirmModel::default(),
            metadata: MetadataEditorModel::default(),
            missing_rows: Vec::new(),
            scanned_file_count: 0,
            status_message: COPY_STATUS_READY.to_owned(),
            archive_save_requested: false,
            metadata_save_requested: false,
            scan_requested: false,
            batch_relocate_requested: false,
            placeholder_open_requested: false,
        }
    }
}

impl ProjectArchiveViewState {
    pub fn sync_from_summary(&mut self, summary: &ArchiveSummary) {
        self.confirm.total_asset_refs = summary.total_asset_refs;
        self.confirm.unique_content_blocks = summary.unique_content_blocks;
        self.confirm.deduplicated_refs = summary.deduplicated_refs;
        self.confirm.total_logical_bytes = summary.total_logical_bytes;
        self.confirm.total_stored_bytes = summary.total_stored_bytes;
        self.confirm.saved_bytes = summary.saved_bytes;
        self.confirm.is_saving = false;
    }

    pub fn sync_from_metadata(&mut self, meta: &ProjectArchiveMetadata) {
        self.metadata = MetadataEditorModel {
            title: meta.title.clone(),
            author: meta.author.clone(),
            producer: meta.producer.clone(),
            key_signature: meta.key_signature.clone(),
            bpm_summary: meta.bpm_summary.clone(),
            copyright: meta.copyright.clone(),
            isrc: meta.isrc.clone(),
            custom_tags: meta.custom_tags.clone(),
            production_notes: meta.production_notes.clone(),
            dirty: false,
        };
    }

    pub fn to_core_metadata(&self) -> ProjectArchiveMetadata {
        ProjectArchiveMetadata {
            title: self.metadata.title.clone(),
            author: self.metadata.author.clone(),
            producer: self.metadata.producer.clone(),
            key_signature: self.metadata.key_signature.clone(),
            bpm_summary: self.metadata.bpm_summary.clone(),
            copyright: self.metadata.copyright.clone(),
            isrc: self.metadata.isrc.clone(),
            custom_tags: self.metadata.custom_tags.clone(),
            production_notes: self.metadata.production_notes.clone(),
            archived_at_unix_secs: None,
            extra_fields: BTreeMap::new(),
        }
    }

    pub fn sync_from_missing_descriptors(&mut self, missing: &[MissingAssetDescriptor]) {
        self.missing_rows = missing
            .iter()
            .map(|d| MissingAssetRowUi {
                asset_id: d.asset_id,
                original_name: d.original_name.clone(),
                expected_path: d.expected_bundle_rel_path.clone(),
                expected_duration_ms: d.expected_duration_ms,
                expected_sample_rate_hz: d.expected_sample_rate_hz,
                referencing_track_names: d.referencing_track_names.clone(),
                reason: d.reason.clone(),
                candidates: Vec::new(),
                has_conflict: false,
                decision: RelocationRowDecision::AutoBest,
            })
            .collect();
        if !self.missing_rows.is_empty() {
            self.active_tab = ArchiveDialogTab::MissingAssetRelocator;
        }
    }

    pub fn sync_from_load_result(&mut self, loaded: &ArchiveLoadResult) {
        self.confirm.source_format = loaded.source_format;
        self.sync_from_summary(&loaded.summary);
        self.sync_from_metadata(&loaded.metadata);
        self.sync_from_missing_descriptors(&loaded.missing_assets);
    }

    pub fn sync_from_scan_report(&mut self, report: &RelocationScanReport) {
        self.scanned_file_count = report.scanned_file_count;
        self.missing_rows = report
            .entries
            .iter()
            .map(|entry| {
                let candidates = entry
                    .candidates
                    .iter()
                    .enumerate()
                    .map(|(idx, cand)| RelocationCandidateUi {
                        candidate_index: idx,
                        file_name: cand.file_name.clone(),
                        display_path: cand.path.display().to_string(),
                        match_kind: cand.match_kind,
                        score: cand.score,
                        byte_len: cand.byte_len,
                    })
                    .collect();
                let decision = match entry.recommended_index {
                    Some(idx) => RelocationRowDecision::SelectedCandidate(idx),
                    None => RelocationRowDecision::AutoBest,
                };
                MissingAssetRowUi {
                    asset_id: entry.descriptor.asset_id,
                    original_name: entry.descriptor.original_name.clone(),
                    expected_path: entry.descriptor.expected_bundle_rel_path.clone(),
                    expected_duration_ms: entry.descriptor.expected_duration_ms,
                    expected_sample_rate_hz: entry.descriptor.expected_sample_rate_hz,
                    referencing_track_names: entry.descriptor.referencing_track_names.clone(),
                    reason: entry.descriptor.reason.clone(),
                    candidates,
                    has_conflict: entry.has_conflict,
                    decision,
                }
            })
            .collect();
    }

    pub fn to_resolutions_map(&self) -> BTreeMap<AudioAssetId, RelocationResolution> {
        let mut map = BTreeMap::new();
        for row in &self.missing_rows {
            let resolution = match &row.decision {
                RelocationRowDecision::AutoBest => RelocationResolution::AutoBest,
                RelocationRowDecision::SelectedCandidate(idx) => {
                    RelocationResolution::CandidateIndex(*idx)
                }
                RelocationRowDecision::ManualReplace(path) => {
                    RelocationResolution::ManualReplace(path.clone())
                }
                RelocationRowDecision::SilentPlaceholder => RelocationResolution::SilentPlaceholder,
            };
            map.insert(row.asset_id, resolution);
        }
        map
    }
}

pub fn apply_project_archive_action(
    state: &mut ProjectArchiveViewState,
    action: &ProjectArchiveAction,
) -> bool {
    match action {
        ProjectArchiveAction::SelectTab(tab) => {
            if state.active_tab == *tab {
                return false;
            }
            state.active_tab = *tab;
            true
        }
        ProjectArchiveAction::ToggleLegacyCompat => {
            state.confirm.write_legacy_compat = !state.confirm.write_legacy_compat;
            true
        }
        ProjectArchiveAction::ConfirmArchiveSave => {
            state.confirm.is_saving = true;
            state.archive_save_requested = true;
            state.status_message = COPY_CONFIRM_SAVING.to_owned();
            true
        }
        ProjectArchiveAction::SetMetadataField { field, value } => {
            match field.as_str() {
                "title" => state.metadata.title = value.clone(),
                "author" => state.metadata.author = value.clone(),
                "producer" => state.metadata.producer = value.clone(),
                "key_signature" => state.metadata.key_signature = value.clone(),
                "bpm_summary" => state.metadata.bpm_summary = value.clone(),
                "copyright" => state.metadata.copyright = value.clone(),
                "isrc" => state.metadata.isrc = value.clone(),
                "production_notes" => state.metadata.production_notes = value.clone(),
                "custom_tags" => {
                    state.metadata.custom_tags = value
                        .split(',')
                        .map(|s| s.trim().to_owned())
                        .filter(|s| !s.is_empty())
                        .collect();
                }
                _ => return false,
            }
            state.metadata.dirty = true;
            true
        }
        ProjectArchiveAction::SaveMetadata => {
            state.metadata.dirty = false;
            state.metadata_save_requested = true;
            state.status_message = COPY_META_SAVED_STATUS.to_owned();
            true
        }
        ProjectArchiveAction::TriggerScanSearchDirs => {
            state.scan_requested = true;
            true
        }
        ProjectArchiveAction::SelectCandidate {
            asset_id,
            candidate_index,
        } => {
            if let Some(row) = state
                .missing_rows
                .iter_mut()
                .find(|r| r.asset_id == *asset_id)
            {
                row.decision = RelocationRowDecision::SelectedCandidate(*candidate_index);
                state.status_message = COPY_RELOC_DECISION_SELECTED.to_owned();
                return true;
            }
            false
        }
        ProjectArchiveAction::RequestManualReplace {
            asset_id,
            replacement_path,
        } => {
            if let Some(row) = state
                .missing_rows
                .iter_mut()
                .find(|r| r.asset_id == *asset_id)
            {
                if let Some(path) = replacement_path {
                    row.decision = RelocationRowDecision::ManualReplace(path.clone());
                }
                state.status_message = COPY_RELOC_DECISION_MANUAL.to_owned();
                return true;
            }
            false
        }
        ProjectArchiveAction::MarkSilentPlaceholder { asset_id } => {
            if let Some(row) = state
                .missing_rows
                .iter_mut()
                .find(|r| r.asset_id == *asset_id)
            {
                row.decision = RelocationRowDecision::SilentPlaceholder;
                state.status_message = COPY_RELOC_DECISION_SILENT.to_owned();
                return true;
            }
            false
        }
        ProjectArchiveAction::ApplyBatchRelocation => {
            state.batch_relocate_requested = true;
            true
        }
        ProjectArchiveAction::OpenAllWithSilentPlaceholders => {
            for row in &mut state.missing_rows {
                row.decision = RelocationRowDecision::SilentPlaceholder;
            }
            state.placeholder_open_requested = true;
            state.status_message = COPY_RELOC_DECISION_SILENT.to_owned();
            true
        }
    }
}
