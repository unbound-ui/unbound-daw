use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::model::{BusKind, Project};
use crate::persistence::write_bytes_atomic;

use super::commercial::{
    build_commercial_template_project, commercial_template_catalog, commercial_template_descriptor,
};
use super::sanitize::sanitize_project_for_template;
use super::types::{
    CommercialTemplateId, LoudnessScenario, MusicalKey, MusicalScale, SanitizeOptions,
    SanitizeReport, TEMPLATE_FILE_EXTENSION, TEMPLATE_INDEX_FILE_NAME,
    TEMPLATE_STUDIO_SCHEMA_VERSION_V1, TemplateCategory, TemplateFilterQuery, TemplateLoadWarning,
    TemplateMetadata, TemplateStudioError, UserTemplateRecord, normalize_tags, slugify_template_id,
    validate_template_id,
};

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TemplateStoreIndex {
    pub schema_version: u32,
    pub default_startup_template_id: Option<String>,
    #[serde(default)]
    pub builtin_favorites: BTreeSet<String>,
    #[serde(default)]
    pub builtin_pinned: BTreeSet<String>,
}

impl TemplateStoreIndex {
    fn v1() -> Self {
        Self {
            schema_version: TEMPLATE_STUDIO_SCHEMA_VERSION_V1,
            default_startup_template_id: None,
            builtin_favorites: BTreeSet::new(),
            builtin_pinned: BTreeSet::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct UserTemplateLibrary {
    root_dir: PathBuf,
    index: TemplateStoreIndex,
    user_records: BTreeMap<String, UserTemplateRecord>,
    load_warnings: Vec<TemplateLoadWarning>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveTemplateRequest<'a> {
    pub name: &'a str,
    pub category: TemplateCategory,
    pub description: &'a str,
    pub author: &'a str,
    pub tags: Vec<String>,
}

impl UserTemplateLibrary {
    pub fn open(root_dir: impl Into<PathBuf>) -> Result<Self, TemplateStudioError> {
        let root_dir = root_dir.into();
        fs::create_dir_all(&root_dir).map_err(|err| TemplateStudioError::Io {
            path: root_dir.clone(),
            message: err.to_string(),
        })?;

        let mut load_warnings = Vec::new();
        let index = load_index_or_degrade(&root_dir, &mut load_warnings);
        let user_records = load_user_records_or_degrade(&root_dir, &mut load_warnings);

        Ok(Self {
            root_dir,
            index,
            user_records,
            load_warnings,
        })
    }

    pub fn root_dir(&self) -> &Path {
        &self.root_dir
    }

    pub fn load_warnings(&self) -> &[TemplateLoadWarning] {
        &self.load_warnings
    }

    pub fn default_startup_template_id(&self) -> Option<&str> {
        self.index.default_startup_template_id.as_deref()
    }

    pub fn user_template_count(&self) -> usize {
        self.user_records.len()
    }

    pub fn get_user_record(&self, id: &str) -> Option<&UserTemplateRecord> {
        self.user_records.get(id)
    }

    pub fn save_from_project(
        &mut self,
        source: &Project,
        request: SaveTemplateRequest<'_>,
        options: &SanitizeOptions,
    ) -> Result<(TemplateMetadata, SanitizeReport), TemplateStudioError> {
        let (sanitized, report) = sanitize_project_for_template(source, request.name, options)?;
        let now = current_unix_secs();
        let id = self.allocate_unique_id(request.name, now);
        let sig = sanitized.timebase.time_signature();

        let (group_bus_count, return_bus_count) = count_bus_kinds(&sanitized);
        let metadata = TemplateMetadata {
            id: id.clone(),
            name: request.name.trim().to_owned(),
            category: request.category,
            description: request.description.trim().to_owned(),
            author: if request.author.trim().is_empty() {
                "本地制作人".to_owned()
            } else {
                request.author.trim().to_owned()
            },
            tags: normalize_tags(request.tags),
            bpm_milli: sanitized.timebase.bpm_milli().get(),
            time_sig_numerator: sig.numerator(),
            time_sig_denominator: sig.beat_unit().denominator(),
            musical_key: MusicalKey::default(),
            musical_scale: MusicalScale::default(),
            loudness_scenario: LoudnessScenario::default(),
            track_count: sanitized.tracks.len(),
            group_bus_count,
            return_bus_count,
            has_master_fx: sanitized.master_fx.is_some(),
            is_builtin: false,
            favorite: false,
            pinned: false,
            created_at_unix_secs: now,
            updated_at_unix_secs: now,
        };

        let record = UserTemplateRecord {
            schema_version: TEMPLATE_STUDIO_SCHEMA_VERSION_V1,
            metadata: metadata.clone(),
            project: sanitized,
            extra_fields: BTreeMap::new(),
        };
        self.persist_user_record(&record)?;
        self.user_records.insert(id, record);
        Ok((metadata, report))
    }

    pub fn save_record(
        &mut self,
        mut record: UserTemplateRecord,
    ) -> Result<TemplateMetadata, TemplateStudioError> {
        if record.schema_version != TEMPLATE_STUDIO_SCHEMA_VERSION_V1 {
            return Err(TemplateStudioError::UnsupportedSchemaVersion {
                found: Some(record.schema_version),
                expected: TEMPLATE_STUDIO_SCHEMA_VERSION_V1,
            });
        }
        if record.metadata.name.trim().is_empty() {
            return Err(TemplateStudioError::EmptyTemplateName);
        }
        validate_template_id(&record.metadata.id)?;
        record.metadata.is_builtin = false;
        record.metadata.tags = normalize_tags(record.metadata.tags);
        record.metadata.updated_at_unix_secs = current_unix_secs();

        self.persist_user_record(&record)?;
        let meta = record.metadata.clone();
        self.user_records.insert(meta.id.clone(), record);
        Ok(meta)
    }

    pub fn delete_user_template(&mut self, id: &str) -> Result<bool, TemplateStudioError> {
        if self.user_records.remove(id).is_none() {
            return Ok(false);
        }
        let path = self.record_file_path(id);
        if path.exists() {
            fs::remove_file(&path).map_err(|err| TemplateStudioError::Io {
                path,
                message: err.to_string(),
            })?;
        }
        if self.index.default_startup_template_id.as_deref() == Some(id) {
            self.index.default_startup_template_id = None;
            self.persist_index()?;
        }
        Ok(true)
    }

    pub fn toggle_favorite(&mut self, id: &str) -> Result<bool, TemplateStudioError> {
        if CommercialTemplateId::from_id_str(id).is_some() {
            let now_fav = if self.index.builtin_favorites.contains(id) {
                self.index.builtin_favorites.remove(id);
                false
            } else {
                self.index.builtin_favorites.insert(id.to_owned());
                true
            };
            self.persist_index()?;
            return Ok(now_fav);
        }

        let record = self
            .user_records
            .get_mut(id)
            .ok_or_else(|| TemplateStudioError::TemplateNotFound(id.to_owned()))?;
        record.metadata.favorite = !record.metadata.favorite;
        record.metadata.updated_at_unix_secs = current_unix_secs();
        let next = record.metadata.favorite;
        let snapshot = record.clone();
        self.persist_user_record(&snapshot)?;
        Ok(next)
    }

    pub fn toggle_pinned(&mut self, id: &str) -> Result<bool, TemplateStudioError> {
        if CommercialTemplateId::from_id_str(id).is_some() {
            let now_pinned = if self.index.builtin_pinned.contains(id) {
                self.index.builtin_pinned.remove(id);
                false
            } else {
                self.index.builtin_pinned.insert(id.to_owned());
                true
            };
            self.persist_index()?;
            return Ok(now_pinned);
        }

        let record = self
            .user_records
            .get_mut(id)
            .ok_or_else(|| TemplateStudioError::TemplateNotFound(id.to_owned()))?;
        record.metadata.pinned = !record.metadata.pinned;
        record.metadata.updated_at_unix_secs = current_unix_secs();
        let next = record.metadata.pinned;
        let snapshot = record.clone();
        self.persist_user_record(&snapshot)?;
        Ok(next)
    }

    pub fn set_default_startup_template(
        &mut self,
        id: Option<&str>,
    ) -> Result<(), TemplateStudioError> {
        if let Some(target_id) = id {
            let exists = CommercialTemplateId::from_id_str(target_id).is_some()
                || self.user_records.contains_key(target_id);
            if !exists {
                return Err(TemplateStudioError::TemplateNotFound(target_id.to_owned()));
            }
            self.index.default_startup_template_id = Some(target_id.to_owned());
        } else {
            self.index.default_startup_template_id = None;
        }
        self.persist_index()
    }

    pub fn instantiate_template(&self, id: &str) -> Result<Project, TemplateStudioError> {
        if let Some(commercial_id) = CommercialTemplateId::from_id_str(id) {
            return build_commercial_template_project(commercial_id);
        }
        let record = self
            .user_records
            .get(id)
            .ok_or_else(|| TemplateStudioError::TemplateNotFound(id.to_owned()))?;
        Ok(record.project.clone())
    }

    pub fn list_all_metadata(&self) -> Vec<TemplateMetadata> {
        let mut items =
            Vec::with_capacity(commercial_template_catalog().len() + self.user_records.len());
        for desc in commercial_template_catalog() {
            let id_str = desc.id.as_str().to_owned();
            items.push(TemplateMetadata {
                id: id_str.clone(),
                name: desc.name.to_owned(),
                category: desc.category,
                description: desc.summary.to_owned(),
                author: "官方商业模板包".to_owned(),
                tags: desc.tags.iter().map(|t| (*t).to_owned()).collect(),
                bpm_milli: desc.default_bpm_milli,
                time_sig_numerator: desc.time_sig_numerator,
                time_sig_denominator: desc.time_sig_denominator,
                musical_key: desc.musical_key,
                musical_scale: desc.musical_scale,
                loudness_scenario: desc.loudness_scenario,
                track_count: desc.tracks.len(),
                group_bus_count: desc.group_buses.len(),
                return_bus_count: desc.return_buses.len(),
                has_master_fx: true,
                is_builtin: true,
                favorite: self.index.builtin_favorites.contains(&id_str),
                pinned: self.index.builtin_pinned.contains(&id_str),
                created_at_unix_secs: 0,
                updated_at_unix_secs: 0,
            });
        }
        for record in self.user_records.values() {
            items.push(record.metadata.clone());
        }
        sort_metadata(&mut items, self.default_startup_template_id());
        items
    }

    pub fn list_filtered(&self, query: &TemplateFilterQuery) -> Vec<TemplateMetadata> {
        let kw = query.keyword.trim().to_lowercase();
        let tag_filter = query
            .tag
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_lowercase);

        self.list_all_metadata()
            .into_iter()
            .filter(|item| query.category.is_none_or(|cat| item.category == cat))
            .filter(|item| !query.favorites_only || item.favorite)
            .filter(|item| {
                tag_filter
                    .as_ref()
                    .is_none_or(|needle| item.tags.iter().any(|tag| tag.to_lowercase() == *needle))
            })
            .filter(|item| {
                if kw.is_empty() {
                    return true;
                }
                item.name.to_lowercase().contains(&kw)
                    || item.description.to_lowercase().contains(&kw)
                    || item.category.label_zh().to_lowercase().contains(&kw)
                    || item.tags.iter().any(|t| t.to_lowercase().contains(&kw))
            })
            .collect()
    }

    pub fn all_tags(&self) -> Vec<String> {
        let mut set = BTreeSet::new();
        for item in self.list_all_metadata() {
            for tag in item.tags {
                set.insert(tag);
            }
        }
        set.into_iter().collect()
    }

    pub fn export_template_json(&self, id: &str) -> Result<String, TemplateStudioError> {
        let record = if let Some(commercial_id) = CommercialTemplateId::from_id_str(id) {
            let desc = commercial_template_descriptor(commercial_id);
            let project = build_commercial_template_project(commercial_id)?;
            UserTemplateRecord {
                schema_version: TEMPLATE_STUDIO_SCHEMA_VERSION_V1,
                metadata: TemplateMetadata {
                    id: desc.id.as_str().to_owned(),
                    name: desc.name.to_owned(),
                    category: desc.category,
                    description: desc.summary.to_owned(),
                    author: "官方商业模板包".to_owned(),
                    tags: desc.tags.iter().map(|t| (*t).to_owned()).collect(),
                    bpm_milli: desc.default_bpm_milli,
                    time_sig_numerator: desc.time_sig_numerator,
                    time_sig_denominator: desc.time_sig_denominator,
                    musical_key: desc.musical_key,
                    musical_scale: desc.musical_scale,
                    loudness_scenario: desc.loudness_scenario,
                    track_count: desc.tracks.len(),
                    group_bus_count: desc.group_buses.len(),
                    return_bus_count: desc.return_buses.len(),
                    has_master_fx: true,
                    is_builtin: false,
                    favorite: false,
                    pinned: false,
                    created_at_unix_secs: current_unix_secs(),
                    updated_at_unix_secs: current_unix_secs(),
                },
                project,
                extra_fields: BTreeMap::new(),
            }
        } else {
            self.user_records
                .get(id)
                .ok_or_else(|| TemplateStudioError::TemplateNotFound(id.to_owned()))?
                .clone()
        };

        let mut payload = serde_json::to_string_pretty(&record)
            .map_err(|err| TemplateStudioError::Serialization(err.to_string()))?;
        payload.push('\n');
        Ok(payload)
    }

    pub fn export_template_to_file(
        &self,
        id: &str,
        dest: &Path,
    ) -> Result<(), TemplateStudioError> {
        let payload = self.export_template_json(id)?;
        if let Some(parent) = dest.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|err| TemplateStudioError::Io {
                path: parent.to_path_buf(),
                message: err.to_string(),
            })?;
        }
        write_bytes_atomic(dest, payload.as_bytes()).map_err(|err| TemplateStudioError::Io {
            path: dest.to_path_buf(),
            message: err.to_string(),
        })
    }

    pub fn import_template_json(
        &mut self,
        raw_json: &str,
    ) -> Result<TemplateMetadata, TemplateStudioError> {
        let mut record = parse_template_record_str(raw_json)?;
        record.metadata.is_builtin = false;
        let now = current_unix_secs();
        if CommercialTemplateId::from_id_str(&record.metadata.id).is_some()
            || self.user_records.contains_key(&record.metadata.id)
        {
            record.metadata.id = self.allocate_unique_id(&record.metadata.name, now);
        }
        record.metadata.updated_at_unix_secs = now;
        self.save_record(record)
    }

    pub fn import_template_from_file(
        &mut self,
        src: &Path,
    ) -> Result<TemplateMetadata, TemplateStudioError> {
        let content = fs::read_to_string(src).map_err(|err| TemplateStudioError::Io {
            path: src.to_path_buf(),
            message: err.to_string(),
        })?;
        self.import_template_json(&content)
    }

    fn record_file_path(&self, id: &str) -> PathBuf {
        self.root_dir.join(format!("{id}{TEMPLATE_FILE_EXTENSION}"))
    }

    fn persist_user_record(&self, record: &UserTemplateRecord) -> Result<(), TemplateStudioError> {
        let path = self.record_file_path(&record.metadata.id);
        let mut payload = serde_json::to_string_pretty(record)
            .map_err(|err| TemplateStudioError::Serialization(err.to_string()))?;
        payload.push('\n');
        write_bytes_atomic(&path, payload.as_bytes()).map_err(|err| TemplateStudioError::Io {
            path,
            message: err.to_string(),
        })
    }

    fn persist_index(&self) -> Result<(), TemplateStudioError> {
        let path = self.root_dir.join(TEMPLATE_INDEX_FILE_NAME);
        let mut payload = serde_json::to_string_pretty(&self.index)
            .map_err(|err| TemplateStudioError::Serialization(err.to_string()))?;
        payload.push('\n');
        write_bytes_atomic(&path, payload.as_bytes()).map_err(|err| TemplateStudioError::Io {
            path,
            message: err.to_string(),
        })
    }

    fn allocate_unique_id(&self, name: &str, seed: u64) -> String {
        let mut seq = seed;
        loop {
            let candidate = slugify_template_id(name, seq);
            if !self.user_records.contains_key(&candidate)
                && CommercialTemplateId::from_id_str(&candidate).is_none()
            {
                return candidate;
            }
            seq = seq.saturating_add(1);
        }
    }
}

fn load_index_or_degrade(
    root_dir: &Path,
    warnings: &mut Vec<TemplateLoadWarning>,
) -> TemplateStoreIndex {
    let index_path = root_dir.join(TEMPLATE_INDEX_FILE_NAME);
    if !index_path.exists() {
        return TemplateStoreIndex::v1();
    }
    match fs::read_to_string(&index_path) {
        Ok(content) => match serde_json::from_str::<TemplateStoreIndex>(&content) {
            Ok(parsed) if parsed.schema_version == TEMPLATE_STUDIO_SCHEMA_VERSION_V1 => parsed,
            _ => {
                warnings.push(TemplateLoadWarning {
                    file_name: TEMPLATE_INDEX_FILE_NAME.to_owned(),
                    message_zh: "模板库索引文件已损坏或版本不兼容，已自动恢复为默认配置。"
                        .to_owned(),
                });
                TemplateStoreIndex::v1()
            }
        },
        Err(_) => {
            warnings.push(TemplateLoadWarning {
                file_name: TEMPLATE_INDEX_FILE_NAME.to_owned(),
                message_zh: "无法读取模板库索引文件，已自动使用默认配置继续加载。".to_owned(),
            });
            TemplateStoreIndex::v1()
        }
    }
}

fn load_user_records_or_degrade(
    root_dir: &Path,
    warnings: &mut Vec<TemplateLoadWarning>,
) -> BTreeMap<String, UserTemplateRecord> {
    let mut records = BTreeMap::new();
    let entries = match fs::read_dir(root_dir) {
        Ok(iter) => iter,
        Err(_) => return records,
    };

    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| {
                    name.ends_with(TEMPLATE_FILE_EXTENSION) && !name.starts_with('.')
                })
        })
        .collect();
    paths.sort();

    for path in paths {
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("未知模板文件")
            .to_owned();
        let content = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(_) => {
                warnings.push(TemplateLoadWarning {
                    file_name: file_name.clone(),
                    message_zh: format!("模板文件“{file_name}”无法读取，已自动跳过。"),
                });
                continue;
            }
        };
        match parse_template_record_str(&content) {
            Ok(mut record) => {
                record.metadata.is_builtin = false;
                records.insert(record.metadata.id.clone(), record);
            }
            Err(_) => {
                warnings.push(TemplateLoadWarning {
                    file_name: file_name.clone(),
                    message_zh: format!(
                        "模板文件“{file_name}”内容损坏或格式不受支持，已自动跳过。"
                    ),
                });
            }
        }
    }

    records
}

fn parse_template_record_str(input: &str) -> Result<UserTemplateRecord, TemplateStudioError> {
    let raw: serde_json::Value = serde_json::from_str(input)
        .map_err(|err| TemplateStudioError::Serialization(err.to_string()))?;
    let version = raw
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .and_then(|v| u32::try_from(v).ok());
    if version != Some(TEMPLATE_STUDIO_SCHEMA_VERSION_V1) {
        return Err(TemplateStudioError::UnsupportedSchemaVersion {
            found: version,
            expected: TEMPLATE_STUDIO_SCHEMA_VERSION_V1,
        });
    }
    let record: UserTemplateRecord = serde_json::from_value(raw)
        .map_err(|err| TemplateStudioError::Serialization(err.to_string()))?;
    if record.metadata.name.trim().is_empty() {
        return Err(TemplateStudioError::EmptyTemplateName);
    }
    validate_template_id(&record.metadata.id)?;
    Ok(record)
}

fn sort_metadata(items: &mut [TemplateMetadata], default_id: Option<&str>) {
    items.sort_by(|a, b| {
        let a_default = default_id == Some(a.id.as_str());
        let b_default = default_id == Some(b.id.as_str());
        b.pinned
            .cmp(&a.pinned)
            .then_with(|| b_default.cmp(&a_default))
            .then_with(|| b.favorite.cmp(&a.favorite))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.id.cmp(&b.id))
    });
}

fn count_bus_kinds(project: &Project) -> (usize, usize) {
    let mut group_count = 0;
    let mut return_count = 0;
    for bus in project.buses.values() {
        match bus.kind {
            BusKind::Group => group_count += 1,
            BusKind::Return => return_count += 1,
        }
    }
    (group_count, return_count)
}

fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
