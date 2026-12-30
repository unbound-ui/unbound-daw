use std::collections::BTreeSet;

use super::hash::{GENESIS_ENTRY_HASH, canonicalize_json_value, compute_entry_hash};
use super::types::{
    AiJournalEntry, ChainVerificationReport, CheckpointTarget, JournalEntryInput, JournalError,
};

#[derive(Debug, Clone)]
pub struct AiSessionJournal {
    session_id: String,
    entries: Vec<AiJournalEntry>,
    checkpoint_ids: BTreeSet<String>,
}

impl AiSessionJournal {
    pub fn new(session_id: impl Into<String>) -> Result<Self, JournalError> {
        let session_id = session_id.into();
        if session_id.trim().is_empty() {
            return Err(JournalError::EmptySessionId);
        }
        Ok(Self {
            session_id,
            entries: Vec::new(),
            checkpoint_ids: BTreeSet::new(),
        })
    }

    pub fn from_verified_entries(
        session_id: impl Into<String>,
        entries: Vec<AiJournalEntry>,
    ) -> Result<Self, JournalError> {
        let mut journal = Self::new(session_id)?;
        for entry in &entries {
            if let Some(cp) = &entry.checkpoint_id
                && !journal.checkpoint_ids.insert(cp.clone())
            {
                return Err(JournalError::DuplicateCheckpointId(cp.clone()));
            }
        }
        journal.entries = entries;
        journal.verify_chain()?;
        Ok(journal)
    }

    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    pub fn entries(&self) -> &[AiJournalEntry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn head_hash(&self) -> &str {
        self.entries
            .last()
            .map(|entry| entry.entry_hash.as_str())
            .unwrap_or(GENESIS_ENTRY_HASH)
    }

    pub fn record_entry(
        &mut self,
        input: JournalEntryInput,
    ) -> Result<&AiJournalEntry, JournalError> {
        if input.tool_name.trim().is_empty() {
            return Err(JournalError::EmptyToolName);
        }
        if let Some(cp) = &input.checkpoint_id
            && self.checkpoint_ids.contains(cp)
        {
            return Err(JournalError::DuplicateCheckpointId(cp.clone()));
        }

        let seq = (self.entries.len() as u64) + 1;
        let prev_entry_hash = self.head_hash().to_string();
        let canonical_params_json = canonicalize_json_value(&input.params)?;

        let mut entry = AiJournalEntry {
            seq,
            session_id: self.session_id.clone(),
            checkpoint_id: input.checkpoint_id.clone(),
            actor: input.actor,
            tool_name: input.tool_name,
            canonical_params_json,
            base_revision: input.base_revision,
            post_revision: input.post_revision,
            pre_snapshot_hash: input.pre_snapshot_hash,
            post_snapshot_hash: input.post_snapshot_hash,
            committed_commands: input.committed_commands,
            hunk_decisions: input.hunk_decisions,
            acoustic_delta: input.acoustic_delta,
            prev_entry_hash,
            entry_hash: String::new(),
        };
        entry.entry_hash = compute_entry_hash(&entry)?;

        if let Some(cp) = input.checkpoint_id {
            self.checkpoint_ids.insert(cp);
        }
        self.entries.push(entry);
        self.entries
            .last()
            .ok_or(JournalError::SequenceNotFound(seq))
    }

    pub fn find_checkpoint(&self, checkpoint_id: &str) -> Option<&AiJournalEntry> {
        self.entries
            .iter()
            .find(|entry| entry.checkpoint_id.as_deref() == Some(checkpoint_id))
    }

    pub fn find_by_seq(&self, seq: u64) -> Option<&AiJournalEntry> {
        self.entries.iter().find(|entry| entry.seq == seq)
    }

    pub fn resolve_target(
        &self,
        target: &CheckpointTarget,
    ) -> Result<&AiJournalEntry, JournalError> {
        match target {
            CheckpointTarget::ByCheckpointId(id) => self
                .find_checkpoint(id)
                .ok_or_else(|| JournalError::CheckpointNotFound(id.clone())),
            CheckpointTarget::BySeq(seq) => self
                .find_by_seq(*seq)
                .ok_or(JournalError::SequenceNotFound(*seq)),
        }
    }

    pub fn verify_chain(&self) -> Result<ChainVerificationReport, JournalError> {
        verify_entries_chain(&self.entries)
    }
}

pub(crate) fn verify_entries_chain(
    entries: &[AiJournalEntry],
) -> Result<ChainVerificationReport, JournalError> {
    let mut expected_prev = GENESIS_ENTRY_HASH.to_string();
    for (idx, entry) in entries.iter().enumerate() {
        let expected_seq = (idx as u64) + 1;
        if entry.seq != expected_seq {
            return Err(JournalError::SequenceDiscontinuity {
                expected_seq,
                actual_seq: entry.seq,
            });
        }
        if entry.prev_entry_hash != expected_prev {
            return Err(JournalError::ChainBroken {
                seq: entry.seq,
                expected_prev_hash: expected_prev,
                actual_prev_hash: entry.prev_entry_hash.clone(),
            });
        }
        let recomputed = compute_entry_hash(entry)?;
        if entry.entry_hash != recomputed {
            return Err(JournalError::EntryHashMismatch {
                seq: entry.seq,
                expected_hash: recomputed,
                actual_hash: entry.entry_hash.clone(),
            });
        }
        expected_prev = entry.entry_hash.clone();
    }
    Ok(ChainVerificationReport {
        verified_count: entries.len(),
        head_hash: expected_prev,
    })
}
