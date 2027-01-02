use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const CLAP_REMOTE_SLOT_COUNT: usize = 8;
const MAX_SECTION_DEPTH: usize = 4;
const MAX_LABEL_CHARS: usize = 48;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClapRemoteControlsError {
    DuplicatePageId(u32),
    PageNotFound(u32),
    EmptyPageName,
    PageNameTooLong {
        max: usize,
        actual: usize,
    },
    InvalidSectionPath(String),
    SectionDepthExceeded {
        max: usize,
        actual: usize,
    },
    InvalidSlotIndex(usize),
    DuplicateParamInPage {
        page_id: u32,
        param_id: u32,
    },
    LabelTooLong {
        max: usize,
        actual: usize,
    },
    ParamNotAssigned {
        page_id: u32,
        slot_index: usize,
    },
    HardwareBankOutOfRange {
        page_index: usize,
        total_pages: usize,
    },
}

impl fmt::Display for ClapRemoteControlsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicatePageId(id) => write!(f, "远程控制分页编号重复: {id}"),
            Self::PageNotFound(id) => write!(f, "未找到远程控制分页: {id}"),
            Self::EmptyPageName => write!(f, "远程控制分页名称不能为空"),
            Self::PageNameTooLong { max, actual } => {
                write!(f, "远程控制分页名称超出长度限制: 最大 {max}，实际 {actual}")
            }
            Self::InvalidSectionPath(path) => {
                write!(f, "无效的分区分层路径: {path}")
            }
            Self::SectionDepthExceeded { max, actual } => {
                write!(f, "分区分层深度超出限制: 最大 {max}，实际 {actual}")
            }
            Self::InvalidSlotIndex(idx) => {
                write!(
                    f,
                    "槽位索引越界: {idx}，有效范围为 0..{CLAP_REMOTE_SLOT_COUNT}"
                )
            }
            Self::DuplicateParamInPage { page_id, param_id } => {
                write!(f, "分页 {page_id} 内存在重复参数编号: {param_id}")
            }
            Self::LabelTooLong { max, actual } => {
                write!(f, "槽位自定义标签超出长度限制: 最大 {max}，实际 {actual}")
            }
            Self::ParamNotAssigned {
                page_id,
                slot_index,
            } => {
                write!(f, "分页 {page_id} 的槽位 {slot_index} 尚未绑定参数")
            }
            Self::HardwareBankOutOfRange {
                page_index,
                total_pages,
            } => {
                write!(
                    f,
                    "硬件控制页索引越界: 请求 {page_index}，总页数 {total_pages}"
                )
            }
        }
    }
}

impl std::error::Error for ClapRemoteControlsError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClapRemotePageScope {
    PluginGlobal,
    CurrentPreset,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClapRemoteSlot {
    pub slot_index: usize,
    pub param_id: Option<u32>,
    pub label_override: Option<String>,
    pub is_bipolar: bool,
}

impl ClapRemoteSlot {
    pub fn empty(slot_index: usize) -> Result<Self, ClapRemoteControlsError> {
        if slot_index >= CLAP_REMOTE_SLOT_COUNT {
            return Err(ClapRemoteControlsError::InvalidSlotIndex(slot_index));
        }
        Ok(Self {
            slot_index,
            param_id: None,
            label_override: None,
            is_bipolar: false,
        })
    }

    pub fn is_assigned(&self) -> bool {
        self.param_id.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClapRemoteControlsPage {
    pub page_id: u32,
    pub section_name: String,
    pub page_name: String,
    pub scope: ClapRemotePageScope,
    pub slots: Vec<ClapRemoteSlot>,
}

impl ClapRemoteControlsPage {
    pub fn new(
        page_id: u32,
        section_name: impl Into<String>,
        page_name: impl Into<String>,
        scope: ClapRemotePageScope,
    ) -> Result<Self, ClapRemoteControlsError> {
        let section_raw = section_name.into();
        let section_clean = validate_section_path(&section_raw)?;
        let name_raw = page_name.into();
        let name_clean = validate_page_name(&name_raw)?;
        let mut slots = Vec::with_capacity(CLAP_REMOTE_SLOT_COUNT);
        for idx in 0..CLAP_REMOTE_SLOT_COUNT {
            slots.push(ClapRemoteSlot {
                slot_index: idx,
                param_id: None,
                label_override: None,
                is_bipolar: false,
            });
        }
        Ok(Self {
            page_id,
            section_name: section_clean,
            page_name: name_clean,
            scope,
            slots,
        })
    }

    pub fn assigned_count(&self) -> usize {
        self.slots.iter().filter(|s| s.param_id.is_some()).count()
    }

    pub fn empty_count(&self) -> usize {
        CLAP_REMOTE_SLOT_COUNT.saturating_sub(self.assigned_count())
    }

    pub fn section_segments(&self) -> Vec<&str> {
        if self.section_name.is_empty() {
            return Vec::new();
        }
        self.section_name.split('/').collect()
    }

    pub fn assigned_param_ids(&self) -> BTreeSet<u32> {
        let mut ids = BTreeSet::new();
        for slot in &self.slots {
            if let Some(pid) = slot.param_id {
                ids.insert(pid);
            }
        }
        ids
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClapRemoteBindingReport {
    pub total_pages: usize,
    pub total_assigned_slots: usize,
    pub total_empty_slots: usize,
    pub orphan_bindings: BTreeMap<u32, Vec<u32>>,
    pub unmapped_params: BTreeSet<u32>,
}

impl ClapRemoteBindingReport {
    pub fn is_clean(&self) -> bool {
        self.orphan_bindings.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClapSectionSummary {
    pub section_name: String,
    pub page_count: usize,
    pub assigned_slots: usize,
    pub empty_slots: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClapHardwareBankView {
    pub page_id: u32,
    pub page_name: String,
    pub section_name: String,
    pub scope: ClapRemotePageScope,
    pub encoder_slots: Vec<ClapRemoteSlot>,
}

#[derive(Debug, Clone, Default)]
pub struct ClapRemotePageRegistry {
    pages: BTreeMap<u32, ClapRemoteControlsPage>,
    param_to_pages: BTreeMap<u32, BTreeSet<u32>>,
}

impl ClapRemotePageRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn slot_capacity(&self) -> usize {
        CLAP_REMOTE_SLOT_COUNT
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    pub fn register_page(
        &mut self,
        page: ClapRemoteControlsPage,
    ) -> Result<(), ClapRemoteControlsError> {
        if self.pages.contains_key(&page.page_id) {
            return Err(ClapRemoteControlsError::DuplicatePageId(page.page_id));
        }
        let section_clean = validate_section_path(&page.section_name)?;
        let name_clean = validate_page_name(&page.page_name)?;
        if page.slots.len() != CLAP_REMOTE_SLOT_COUNT {
            return Err(ClapRemoteControlsError::InvalidSlotIndex(page.slots.len()));
        }

        let mut seen_params = BTreeSet::new();
        for (expected_idx, slot) in page.slots.iter().enumerate() {
            if slot.slot_index != expected_idx {
                return Err(ClapRemoteControlsError::InvalidSlotIndex(slot.slot_index));
            }
            if let Some(label) = &slot.label_override {
                validate_label(label)?;
            }
            if let Some(pid) = slot.param_id
                && !seen_params.insert(pid)
            {
                return Err(ClapRemoteControlsError::DuplicateParamInPage {
                    page_id: page.page_id,
                    param_id: pid,
                });
            }
        }

        let mut normalized = page;
        normalized.section_name = section_clean;
        normalized.page_name = name_clean;

        for pid in &seen_params {
            self.param_to_pages
                .entry(*pid)
                .or_default()
                .insert(normalized.page_id);
        }
        self.pages.insert(normalized.page_id, normalized);
        Ok(())
    }

    pub fn remove_page(
        &mut self,
        page_id: u32,
    ) -> Result<ClapRemoteControlsPage, ClapRemoteControlsError> {
        let removed = self
            .pages
            .remove(&page_id)
            .ok_or(ClapRemoteControlsError::PageNotFound(page_id))?;
        for slot in &removed.slots {
            if let Some(pid) = slot.param_id
                && let Some(set) = self.param_to_pages.get_mut(&pid)
            {
                set.remove(&page_id);
                if set.is_empty() {
                    self.param_to_pages.remove(&pid);
                }
            }
        }
        Ok(removed)
    }

    pub fn get_page(&self, page_id: u32) -> Option<&ClapRemoteControlsPage> {
        self.pages.get(&page_id)
    }

    pub fn assign_slot(
        &mut self,
        page_id: u32,
        slot_index: usize,
        param_id: u32,
        label_override: Option<String>,
        is_bipolar: bool,
    ) -> Result<(), ClapRemoteControlsError> {
        if slot_index >= CLAP_REMOTE_SLOT_COUNT {
            return Err(ClapRemoteControlsError::InvalidSlotIndex(slot_index));
        }
        let clean_label = match label_override {
            Some(raw) => Some(validate_label(&raw)?),
            None => None,
        };

        let page = self
            .pages
            .get_mut(&page_id)
            .ok_or(ClapRemoteControlsError::PageNotFound(page_id))?;

        for slot in &page.slots {
            if slot.slot_index != slot_index && slot.param_id == Some(param_id) {
                return Err(ClapRemoteControlsError::DuplicateParamInPage { page_id, param_id });
            }
        }

        let previous = page.slots[slot_index].param_id;
        page.slots[slot_index].param_id = Some(param_id);
        page.slots[slot_index].label_override = clean_label;
        page.slots[slot_index].is_bipolar = is_bipolar;

        if let Some(old_pid) = previous
            && old_pid != param_id
            && let Some(set) = self.param_to_pages.get_mut(&old_pid)
        {
            set.remove(&page_id);
            if set.is_empty() {
                self.param_to_pages.remove(&old_pid);
            }
        }
        self.param_to_pages
            .entry(param_id)
            .or_default()
            .insert(page_id);
        Ok(())
    }

    pub fn clear_slot(
        &mut self,
        page_id: u32,
        slot_index: usize,
    ) -> Result<Option<u32>, ClapRemoteControlsError> {
        if slot_index >= CLAP_REMOTE_SLOT_COUNT {
            return Err(ClapRemoteControlsError::InvalidSlotIndex(slot_index));
        }
        let page = self
            .pages
            .get_mut(&page_id)
            .ok_or(ClapRemoteControlsError::PageNotFound(page_id))?;
        let old_pid = page.slots[slot_index].param_id.take();
        page.slots[slot_index].label_override = None;
        page.slots[slot_index].is_bipolar = false;

        if let Some(pid) = old_pid
            && let Some(set) = self.param_to_pages.get_mut(&pid)
        {
            set.remove(&page_id);
            if set.is_empty() {
                self.param_to_pages.remove(&pid);
            }
        }
        Ok(old_pid)
    }

    pub fn swap_slots(
        &mut self,
        page_id: u32,
        slot_a: usize,
        slot_b: usize,
    ) -> Result<(), ClapRemoteControlsError> {
        if slot_a >= CLAP_REMOTE_SLOT_COUNT {
            return Err(ClapRemoteControlsError::InvalidSlotIndex(slot_a));
        }
        if slot_b >= CLAP_REMOTE_SLOT_COUNT {
            return Err(ClapRemoteControlsError::InvalidSlotIndex(slot_b));
        }
        let page = self
            .pages
            .get_mut(&page_id)
            .ok_or(ClapRemoteControlsError::PageNotFound(page_id))?;
        if slot_a == slot_b {
            return Ok(());
        }
        page.slots.swap(slot_a, slot_b);
        page.slots[slot_a].slot_index = slot_a;
        page.slots[slot_b].slot_index = slot_b;
        Ok(())
    }

    pub fn slot_param_id(
        &self,
        page_id: u32,
        slot_index: usize,
    ) -> Result<u32, ClapRemoteControlsError> {
        if slot_index >= CLAP_REMOTE_SLOT_COUNT {
            return Err(ClapRemoteControlsError::InvalidSlotIndex(slot_index));
        }
        let page = self
            .pages
            .get(&page_id)
            .ok_or(ClapRemoteControlsError::PageNotFound(page_id))?;
        page.slots[slot_index]
            .param_id
            .ok_or(ClapRemoteControlsError::ParamNotAssigned {
                page_id,
                slot_index,
            })
    }

    pub fn find_pages_for_param(&self, param_id: u32) -> BTreeSet<u32> {
        self.param_to_pages
            .get(&param_id)
            .cloned()
            .unwrap_or_default()
    }

    pub fn pages_by_section(&self) -> BTreeMap<String, Vec<u32>> {
        let mut grouped: BTreeMap<String, Vec<u32>> = BTreeMap::new();
        for page in self.pages.values() {
            grouped
                .entry(page.section_name.clone())
                .or_default()
                .push(page.page_id);
        }
        grouped
    }

    pub fn pages_for_scope(&self, scope: ClapRemotePageScope) -> Vec<u32> {
        self.pages
            .values()
            .filter(|p| p.scope == scope)
            .map(|p| p.page_id)
            .collect()
    }

    pub fn build_navigation_order(&self, prefer_preset_pages: bool) -> Vec<u32> {
        let mut items: Vec<&ClapRemoteControlsPage> = self.pages.values().collect();
        items.sort_by(|a, b| {
            let scope_rank_a = match a.scope {
                ClapRemotePageScope::CurrentPreset if prefer_preset_pages => 0u8,
                ClapRemotePageScope::PluginGlobal if prefer_preset_pages => 1u8,
                ClapRemotePageScope::PluginGlobal => 0u8,
                ClapRemotePageScope::CurrentPreset => 1u8,
            };
            let scope_rank_b = match b.scope {
                ClapRemotePageScope::CurrentPreset if prefer_preset_pages => 0u8,
                ClapRemotePageScope::PluginGlobal if prefer_preset_pages => 1u8,
                ClapRemotePageScope::PluginGlobal => 0u8,
                ClapRemotePageScope::CurrentPreset => 1u8,
            };
            scope_rank_a
                .cmp(&scope_rank_b)
                .then_with(|| a.section_name.cmp(&b.section_name))
                .then_with(|| a.page_id.cmp(&b.page_id))
        });
        items.into_iter().map(|p| p.page_id).collect()
    }

    pub fn hardware_bank_view(
        &self,
        page_index: usize,
        prefer_preset_pages: bool,
    ) -> Result<ClapHardwareBankView, ClapRemoteControlsError> {
        let order = self.build_navigation_order(prefer_preset_pages);
        let total_pages = order.len();
        let page_id =
            *order
                .get(page_index)
                .ok_or(ClapRemoteControlsError::HardwareBankOutOfRange {
                    page_index,
                    total_pages,
                })?;
        let page = self
            .pages
            .get(&page_id)
            .ok_or(ClapRemoteControlsError::PageNotFound(page_id))?;
        Ok(ClapHardwareBankView {
            page_id: page.page_id,
            page_name: page.page_name.clone(),
            section_name: page.section_name.clone(),
            scope: page.scope,
            encoder_slots: page.slots.clone(),
        })
    }

    pub fn validate_binding(&self, known_params: &BTreeSet<u32>) -> ClapRemoteBindingReport {
        let mut total_assigned_slots = 0usize;
        let mut total_empty_slots = 0usize;
        let mut orphan_bindings: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        let mut mapped_known: BTreeSet<u32> = BTreeSet::new();

        for page in self.pages.values() {
            for slot in &page.slots {
                match slot.param_id {
                    Some(pid) => {
                        total_assigned_slots += 1;
                        if known_params.contains(&pid) {
                            mapped_known.insert(pid);
                        } else {
                            orphan_bindings.entry(page.page_id).or_default().push(pid);
                        }
                    }
                    None => {
                        total_empty_slots += 1;
                    }
                }
            }
        }

        let unmapped_params: BTreeSet<u32> = known_params
            .iter()
            .filter(|pid| !mapped_known.contains(pid))
            .copied()
            .collect();

        ClapRemoteBindingReport {
            total_pages: self.pages.len(),
            total_assigned_slots,
            total_empty_slots,
            orphan_bindings,
            unmapped_params,
        }
    }

    pub fn export_section_summaries(&self) -> Vec<ClapSectionSummary> {
        let mut map: BTreeMap<String, ClapSectionSummary> = BTreeMap::new();
        for page in self.pages.values() {
            let entry =
                map.entry(page.section_name.clone())
                    .or_insert_with(|| ClapSectionSummary {
                        section_name: page.section_name.clone(),
                        page_count: 0,
                        assigned_slots: 0,
                        empty_slots: 0,
                    });
            entry.page_count += 1;
            entry.assigned_slots += page.assigned_count();
            entry.empty_slots += page.empty_count();
        }
        map.into_values().collect()
    }
}

fn validate_page_name(raw: &str) -> Result<String, ClapRemoteControlsError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ClapRemoteControlsError::EmptyPageName);
    }
    let len = trimmed.chars().count();
    if len > MAX_LABEL_CHARS {
        return Err(ClapRemoteControlsError::PageNameTooLong {
            max: MAX_LABEL_CHARS,
            actual: len,
        });
    }
    Ok(trimmed.to_string())
}

fn validate_label(raw: &str) -> Result<String, ClapRemoteControlsError> {
    let trimmed = raw.trim();
    let len = trimmed.chars().count();
    if len > MAX_LABEL_CHARS {
        return Err(ClapRemoteControlsError::LabelTooLong {
            max: MAX_LABEL_CHARS,
            actual: len,
        });
    }
    Ok(trimmed.to_string())
}

fn validate_section_path(raw: &str) -> Result<String, ClapRemoteControlsError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if trimmed.starts_with('/') || trimmed.ends_with('/') {
        return Err(ClapRemoteControlsError::InvalidSectionPath(
            trimmed.to_string(),
        ));
    }
    let segments: Vec<&str> = trimmed.split('/').collect();
    if segments.len() > MAX_SECTION_DEPTH {
        return Err(ClapRemoteControlsError::SectionDepthExceeded {
            max: MAX_SECTION_DEPTH,
            actual: segments.len(),
        });
    }
    let mut clean_segments = Vec::with_capacity(segments.len());
    for seg in segments {
        let s = seg.trim();
        if s.is_empty() {
            return Err(ClapRemoteControlsError::InvalidSectionPath(
                trimmed.to_string(),
            ));
        }
        clean_segments.push(s);
    }
    Ok(clean_segments.join("/"))
}

#[cfg(test)]
mod tests;
