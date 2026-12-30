use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use crate::preset_library::builtins::build_builtin_presets;
use crate::preset_library::codec::{
    canonicalize_preset_envelope, export_bundle_json, export_preset_json, import_bundle_json,
    import_preset_json,
};
use crate::preset_library::factory_fx_chains::build_factory_fx_chain_presets;
use crate::preset_library::factory_instruments::build_factory_instrument_presets;
use crate::preset_library::types::{
    BatchImportOutcome, ImportAction, ImportConflictPolicy, ImportedPresetRecord, PresetEnvelopeV1,
    PresetId, PresetLibraryError, PresetQuery, PresetSortOrder, PresetSummary, TagMatchMode,
};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PresetCatalog {
    presets: BTreeMap<PresetId, PresetEnvelopeV1>,
}

impl PresetCatalog {
    pub fn new() -> Self {
        Self {
            presets: BTreeMap::new(),
        }
    }

    pub fn with_builtins() -> Result<Self, PresetLibraryError> {
        let mut catalog = Self::new();
        for preset in build_builtin_presets()? {
            catalog.insert(preset, ImportConflictPolicy::Reject)?;
        }
        Ok(catalog)
    }

    pub fn with_factory_m7() -> Result<Self, PresetLibraryError> {
        let mut catalog = Self::with_builtins()?;
        for preset in build_factory_instrument_presets()? {
            catalog.insert(preset, ImportConflictPolicy::Reject)?;
        }
        for preset in build_factory_fx_chain_presets()? {
            catalog.insert(preset, ImportConflictPolicy::Reject)?;
        }
        Ok(catalog)
    }

    pub fn len(&self) -> usize {
        self.presets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.presets.is_empty()
    }

    pub fn get(&self, id: &PresetId) -> Option<&PresetEnvelopeV1> {
        self.presets.get(id)
    }

    pub fn contains(&self, id: &PresetId) -> bool {
        self.presets.contains_key(id)
    }

    pub fn list_all(&self) -> Vec<PresetSummary> {
        self.search(&PresetQuery::default())
    }

    pub fn insert(
        &mut self,
        envelope: PresetEnvelopeV1,
        conflict_policy: ImportConflictPolicy,
    ) -> Result<ImportedPresetRecord, PresetLibraryError> {
        let canonical = canonicalize_preset_envelope(&envelope)?;
        let (final_envelope, record) =
            resolve_insert_against(&self.presets, canonical, conflict_policy)?;
        self.presets
            .insert(final_envelope.metadata.id.clone(), final_envelope);
        Ok(record)
    }

    pub fn insert_batch(
        &mut self,
        envelopes: Vec<PresetEnvelopeV1>,
        conflict_policy: ImportConflictPolicy,
    ) -> Result<BatchImportOutcome, PresetLibraryError> {
        if envelopes.is_empty() {
            return Err(PresetLibraryError::EmptyBatch);
        }
        let mut canonical_list = Vec::with_capacity(envelopes.len());
        let mut seen_in_batch = BTreeSet::new();
        for envelope in &envelopes {
            let canonical = canonicalize_preset_envelope(envelope)?;
            if !seen_in_batch.insert(canonical.metadata.id.clone()) {
                return Err(PresetLibraryError::DuplicateIdInBatch {
                    id: canonical.metadata.id,
                });
            }
            canonical_list.push(canonical);
        }
        let mut staged = self.presets.clone();
        let mut records = Vec::with_capacity(canonical_list.len());
        for canonical in canonical_list {
            let (final_envelope, record) =
                resolve_insert_against(&staged, canonical, conflict_policy)?;
            staged.insert(final_envelope.metadata.id.clone(), final_envelope);
            records.push(record);
        }
        self.presets = staged;
        Ok(BatchImportOutcome { records })
    }

    pub fn remove(&mut self, id: &PresetId) -> Result<PresetEnvelopeV1, PresetLibraryError> {
        match self.presets.get(id) {
            None => Err(PresetLibraryError::PresetNotFound { id: id.clone() }),
            Some(existing) if existing.metadata.builtin_readonly => {
                Err(PresetLibraryError::ReadonlyBuiltinPreset { id: id.clone() })
            }
            Some(_) => self
                .presets
                .remove(id)
                .ok_or_else(|| PresetLibraryError::PresetNotFound { id: id.clone() }),
        }
    }

    pub fn search(&self, query: &PresetQuery) -> Vec<PresetSummary> {
        let keyword = query
            .keyword
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_ascii_lowercase);

        let mut matches: Vec<&PresetEnvelopeV1> = self
            .presets
            .values()
            .filter(|preset| matches_query(preset, query, keyword.as_deref()))
            .collect();

        matches.sort_by(|a, b| compare_presets(a, b, query.sort_order));
        matches.into_iter().map(PresetEnvelopeV1::summary).collect()
    }

    pub fn export_preset_json(&self, id: &PresetId) -> Result<String, PresetLibraryError> {
        let preset = self
            .presets
            .get(id)
            .ok_or_else(|| PresetLibraryError::PresetNotFound { id: id.clone() })?;
        export_preset_json(preset)
    }

    pub fn export_all_json(&self) -> Result<String, PresetLibraryError> {
        let all: Vec<PresetEnvelopeV1> = self.presets.values().cloned().collect();
        export_bundle_json(&all)
    }

    pub fn export_query_json(&self, query: &PresetQuery) -> Result<String, PresetLibraryError> {
        let summaries = self.search(query);
        let mut selected = Vec::with_capacity(summaries.len());
        for summary in summaries {
            if let Some(preset) = self.presets.get(&summary.id) {
                selected.push(preset.clone());
            }
        }
        export_bundle_json(&selected)
    }

    pub fn import_preset_json(
        &mut self,
        input: &str,
        conflict_policy: ImportConflictPolicy,
    ) -> Result<ImportedPresetRecord, PresetLibraryError> {
        let envelope = import_preset_json(input)?;
        self.insert(envelope, conflict_policy)
    }

    pub fn import_bundle_json(
        &mut self,
        input: &str,
        conflict_policy: ImportConflictPolicy,
    ) -> Result<BatchImportOutcome, PresetLibraryError> {
        let bundle = import_bundle_json(input)?;
        self.insert_batch(bundle.presets, conflict_policy)
    }
}

fn resolve_insert_against(
    existing_map: &BTreeMap<PresetId, PresetEnvelopeV1>,
    mut candidate: PresetEnvelopeV1,
    conflict_policy: ImportConflictPolicy,
) -> Result<(PresetEnvelopeV1, ImportedPresetRecord), PresetLibraryError> {
    let original_id = candidate.metadata.id.clone();
    match existing_map.get(&original_id) {
        None => {
            let record = ImportedPresetRecord {
                original_id: original_id.clone(),
                final_id: original_id,
                action: ImportAction::Inserted,
            };
            Ok((candidate, record))
        }
        Some(existing) => match conflict_policy {
            ImportConflictPolicy::Reject => {
                Err(PresetLibraryError::DuplicatePresetId { id: original_id })
            }
            ImportConflictPolicy::Overwrite => {
                if existing.metadata.builtin_readonly {
                    return Err(PresetLibraryError::ReadonlyBuiltinPreset { id: original_id });
                }
                let record = ImportedPresetRecord {
                    original_id: original_id.clone(),
                    final_id: original_id,
                    action: ImportAction::Overwritten,
                };
                Ok((candidate, record))
            }
            ImportConflictPolicy::RenameCopy => {
                let assigned_id = allocate_renamed_id(existing_map, &original_id)?;
                candidate.metadata.id = assigned_id.clone();
                candidate.metadata.builtin_readonly = false;
                let record = ImportedPresetRecord {
                    original_id: original_id.clone(),
                    final_id: assigned_id.clone(),
                    action: ImportAction::Renamed {
                        original_id,
                        assigned_id,
                    },
                };
                Ok((candidate, record))
            }
        },
    }
}

fn allocate_renamed_id(
    existing_map: &BTreeMap<PresetId, PresetEnvelopeV1>,
    base_id: &PresetId,
) -> Result<PresetId, PresetLibraryError> {
    for suffix in 1u32..=10_000 {
        let candidate_raw = format!("{}_copy_{suffix}", base_id.as_str());
        if let Ok(candidate_id) = PresetId::new(&candidate_raw)
            && !existing_map.contains_key(&candidate_id)
        {
            return Ok(candidate_id);
        }
    }
    Err(PresetLibraryError::RenameAllocationExhausted {
        id: base_id.clone(),
    })
}

fn matches_query(
    preset: &PresetEnvelopeV1,
    query: &PresetQuery,
    keyword_lower: Option<&str>,
) -> bool {
    let meta = &preset.metadata;
    if meta.builtin_readonly && !query.include_builtin {
        return false;
    }
    if !meta.builtin_readonly && !query.include_user {
        return false;
    }
    if let Some(expected_kind) = query.kind
        && meta.kind != expected_kind
    {
        return false;
    }
    if let Some(prefix) = &query.category_prefix
        && !meta.category.matches_prefix(prefix)
    {
        return false;
    }
    if !query.tags.is_empty() {
        let tag_ok = match query.tag_match {
            TagMatchMode::All => query.tags.iter().all(|t| meta.tags.contains(t)),
            TagMatchMode::Any => query.tags.iter().any(|t| meta.tags.contains(t)),
        };
        if !tag_ok {
            return false;
        }
    }
    if let Some(kw) = keyword_lower {
        let in_id = meta.id.as_str().to_ascii_lowercase().contains(kw);
        let in_name = meta.name.as_str().to_ascii_lowercase().contains(kw);
        let in_category = meta.category.as_str().to_ascii_lowercase().contains(kw);
        let in_author = meta.author.as_str().to_ascii_lowercase().contains(kw);
        let in_source = meta.source.as_str().to_ascii_lowercase().contains(kw);
        let in_description = meta
            .description
            .as_deref()
            .is_some_and(|d| d.to_ascii_lowercase().contains(kw));
        let in_tags = meta.tags.iter().any(|t| t.as_str().contains(kw));
        if !(in_id || in_name || in_category || in_author || in_source || in_description || in_tags)
        {
            return false;
        }
    }
    true
}

fn compare_name_then_id(a: &PresetEnvelopeV1, b: &PresetEnvelopeV1) -> Ordering {
    let a_lower = a.metadata.name.as_str().to_ascii_lowercase();
    let b_lower = b.metadata.name.as_str().to_ascii_lowercase();
    a_lower
        .cmp(&b_lower)
        .then_with(|| a.metadata.name.as_str().cmp(b.metadata.name.as_str()))
        .then_with(|| a.metadata.id.cmp(&b.metadata.id))
}

fn compare_presets(a: &PresetEnvelopeV1, b: &PresetEnvelopeV1, order: PresetSortOrder) -> Ordering {
    match order {
        PresetSortOrder::NameAscIdAsc => compare_name_then_id(a, b),
        PresetSortOrder::IdAsc => a.metadata.id.cmp(&b.metadata.id),
        PresetSortOrder::CategoryAscNameAsc => a
            .metadata
            .category
            .cmp(&b.metadata.category)
            .then_with(|| compare_name_then_id(a, b)),
        PresetSortOrder::KindAscCategoryAscNameAsc => a
            .metadata
            .kind
            .cmp(&b.metadata.kind)
            .then_with(|| a.metadata.category.cmp(&b.metadata.category))
            .then_with(|| compare_name_then_id(a, b)),
    }
}
