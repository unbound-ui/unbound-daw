use std::collections::VecDeque;

use crate::spectral_repair::error::SpectralRepairError;
use crate::spectral_repair::operations::validate_document;
use crate::spectral_repair::types::{MAX_HISTORY_SNAPSHOTS, SpectralRepairDocument};

#[derive(Debug, Clone, PartialEq)]
pub struct HistoryEntry {
    pub label_zh: String,
    pub snapshot: SpectralRepairDocument,
}

#[derive(Debug, Clone)]
pub struct SpectralRepairHistoryStack {
    entries: VecDeque<HistoryEntry>,
    cursor: usize,
}

impl SpectralRepairHistoryStack {
    pub fn new(initial: SpectralRepairDocument) -> Result<Self, SpectralRepairError> {
        validate_document(&initial)?;
        let mut entries = VecDeque::with_capacity(MAX_HISTORY_SNAPSHOTS);
        entries.push_back(HistoryEntry {
            label_zh: "初始状态".to_owned(),
            snapshot: initial,
        });
        Ok(Self { entries, cursor: 0 })
    }

    pub fn commit(
        &mut self,
        label_zh: impl Into<String>,
        next: SpectralRepairDocument,
    ) -> Result<(), SpectralRepairError> {
        let label_zh = label_zh.into();
        if label_zh.trim().is_empty() {
            return Err(SpectralRepairError::EmptyHistoryLabel);
        }
        validate_document(&next)?;

        let keep_len = self.cursor.saturating_add(1);
        self.entries.truncate(keep_len);

        if self.entries.len() >= MAX_HISTORY_SNAPSHOTS {
            self.entries.pop_front();
            self.cursor = self.cursor.saturating_sub(1);
        }

        self.entries.push_back(HistoryEntry {
            label_zh,
            snapshot: next,
        });
        self.cursor = self.entries.len().saturating_sub(1);
        Ok(())
    }

    pub fn undo(&mut self) -> Option<&SpectralRepairDocument> {
        if !self.can_undo() {
            return None;
        }
        self.cursor -= 1;
        self.entries.get(self.cursor).map(|entry| &entry.snapshot)
    }

    pub fn redo(&mut self) -> Option<&SpectralRepairDocument> {
        if !self.can_redo() {
            return None;
        }
        self.cursor += 1;
        self.entries.get(self.cursor).map(|entry| &entry.snapshot)
    }

    #[must_use]
    pub fn current(&self) -> Option<&SpectralRepairDocument> {
        self.entries.get(self.cursor).map(|entry| &entry.snapshot)
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.cursor > 0
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.cursor + 1 < self.entries.len()
    }

    #[must_use]
    pub fn entries(&self) -> &VecDeque<HistoryEntry> {
        &self.entries
    }

    pub fn jump_to(
        &mut self,
        index: usize,
    ) -> Result<&SpectralRepairDocument, SpectralRepairError> {
        let len = self.entries.len();
        if index >= len {
            return Err(SpectralRepairError::HistoryIndexOutOfBounds { index, len });
        }
        self.cursor = index;
        self.entries
            .get(self.cursor)
            .map(|entry| &entry.snapshot)
            .ok_or(SpectralRepairError::HistoryIndexOutOfBounds { index, len })
    }
}
