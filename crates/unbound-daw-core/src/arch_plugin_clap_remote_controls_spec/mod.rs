use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const REMOTE_CONTROL_SLOT_COUNT: usize = 8;
const INVALID_PARAM_ID: u32 = u32::MAX;
const DEFAULT_MAX_SECTION_DEPTH: usize = 6;
const MAX_SEGMENT_LEN: usize = 48;
const MAX_PAGE_NAME_LEN: usize = 64;
const MAX_SECTION_PATH_LEN: usize = 192;

pub fn slot_count() -> usize {
    REMOTE_CONTROL_SLOT_COUNT
}

pub fn invalid_param_id() -> u32 {
    INVALID_PARAM_ID
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteControlError {
    InvalidPageId {
        page_id: u32,
    },
    DuplicatePageId {
        page_id: u32,
    },
    EmptyPageName,
    PageNameTooLong {
        len: usize,
        max: usize,
    },
    PageNameHasWhitespaceEdges,
    PageNameContainsForbiddenChar {
        ch: char,
    },
    SectionPathTooLong {
        len: usize,
        max: usize,
    },
    SectionPathHasLeadingSlash,
    SectionPathHasTrailingSlash,
    SectionPathHasEmptySegment,
    SectionPathHasBackslash,
    SectionPathHasControlChar {
        ch: char,
    },
    SectionSegmentHasWhitespaceEdges {
        segment: String,
    },
    SectionSegmentTooLong {
        segment: String,
        len: usize,
        max: usize,
    },
    SectionSegmentReserved {
        segment: String,
    },
    SectionDepthExceeded {
        depth: usize,
        max: usize,
    },
    EmptyPageNotAllowed {
        page_id: u32,
    },
    DuplicateParamInPage {
        page_id: u32,
        param_id: u32,
    },
    DuplicateParamAcrossPages {
        param_id: u32,
        first_page_id: u32,
        second_page_id: u32,
    },
    UnknownParamId {
        page_id: u32,
        slot: usize,
        param_id: u32,
    },
    DuplicatePageIdentity {
        section_name: String,
        page_name: String,
        is_for_preset: bool,
        existing_page_id: u32,
    },
}

impl fmt::Display for RemoteControlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPageId { page_id } => {
                write!(f, "参数映射页标识无效：{page_id}")
            }
            Self::DuplicatePageId { page_id } => {
                write!(f, "参数映射页标识重复：{page_id}")
            }
            Self::EmptyPageName => write!(f, "参数映射页名称不能为空"),
            Self::PageNameTooLong { len, max } => {
                write!(f, "参数映射页名称长度超出上限：{len} > {max}")
            }
            Self::PageNameHasWhitespaceEdges => {
                write!(f, "参数映射页名称首尾不能包含空白字符")
            }
            Self::PageNameContainsForbiddenChar { ch } => {
                write!(f, "参数映射页名称包含非法字符：{ch:?}")
            }
            Self::SectionPathTooLong { len, max } => {
                write!(f, "层级路径长度超出上限：{len} > {max}")
            }
            Self::SectionPathHasLeadingSlash => {
                write!(f, "层级路径不能以斜杠开头")
            }
            Self::SectionPathHasTrailingSlash => {
                write!(f, "层级路径不能以斜杠结尾")
            }
            Self::SectionPathHasEmptySegment => {
                write!(f, "层级路径不能包含空段或连续斜杠")
            }
            Self::SectionPathHasBackslash => {
                write!(f, "层级路径不能包含反斜杠")
            }
            Self::SectionPathHasControlChar { ch } => {
                write!(f, "层级路径包含控制字符：{ch:?}")
            }
            Self::SectionSegmentHasWhitespaceEdges { segment } => {
                write!(f, "层级路径段首尾不能包含空白字符：{segment}")
            }
            Self::SectionSegmentTooLong { segment, len, max } => {
                write!(f, "层级路径段 {segment} 长度超出上限：{len} > {max}")
            }
            Self::SectionSegmentReserved { segment } => {
                write!(f, "层级路径段不能使用保留名：{segment}")
            }
            Self::SectionDepthExceeded { depth, max } => {
                write!(f, "层级路径深度超出上限：{depth} > {max}")
            }
            Self::EmptyPageNotAllowed { page_id } => {
                write!(f, "不允许注册空白参数映射页：{page_id}")
            }
            Self::DuplicateParamInPage { page_id, param_id } => {
                write!(f, "参数映射页 {page_id} 内存在重复参数标识：{param_id}")
            }
            Self::DuplicateParamAcrossPages {
                param_id,
                first_page_id,
                second_page_id,
            } => {
                write!(
                    f,
                    "参数标识 {param_id} 在映射页 {first_page_id} 与 {second_page_id} 之间重复映射"
                )
            }
            Self::UnknownParamId {
                page_id,
                slot,
                param_id,
            } => {
                write!(
                    f,
                    "参数映射页 {page_id} 第 {slot} 槽位引用了未登记参数标识：{param_id}"
                )
            }
            Self::DuplicatePageIdentity {
                section_name,
                page_name,
                is_for_preset,
                existing_page_id,
            } => {
                let scope = if *is_for_preset {
                    "预设级"
                } else {
                    "插件级"
                };
                write!(
                    f,
                    "层级 {section_name} 下已存在同名{scope}映射页 {page_name}（现有标识：{existing_page_id}）"
                )
            }
        }
    }
}

impl core::error::Error for RemoteControlError {}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RemoteSectionPath {
    raw: String,
    segments: Vec<String>,
}

impl RemoteSectionPath {
    pub fn parse(raw: &str) -> Result<Self, RemoteControlError> {
        Self::parse_with_max_depth(raw, DEFAULT_MAX_SECTION_DEPTH)
    }

    pub fn parse_with_max_depth(raw: &str, max_depth: usize) -> Result<Self, RemoteControlError> {
        if raw.is_empty() {
            return Ok(Self {
                raw: String::new(),
                segments: Vec::new(),
            });
        }
        let path_len = raw.chars().count();
        if path_len > MAX_SECTION_PATH_LEN {
            return Err(RemoteControlError::SectionPathTooLong {
                len: path_len,
                max: MAX_SECTION_PATH_LEN,
            });
        }
        if raw.contains('\\') {
            return Err(RemoteControlError::SectionPathHasBackslash);
        }
        if let Some(ch) = raw.chars().find(|c| c.is_control()) {
            return Err(RemoteControlError::SectionPathHasControlChar { ch });
        }
        if raw.starts_with('/') {
            return Err(RemoteControlError::SectionPathHasLeadingSlash);
        }
        if raw.ends_with('/') {
            return Err(RemoteControlError::SectionPathHasTrailingSlash);
        }

        let mut segments = Vec::new();
        for segment in raw.split('/') {
            if segment.is_empty() {
                return Err(RemoteControlError::SectionPathHasEmptySegment);
            }
            if segment.trim() != segment {
                return Err(RemoteControlError::SectionSegmentHasWhitespaceEdges {
                    segment: segment.to_owned(),
                });
            }
            if segment == "." || segment == ".." {
                return Err(RemoteControlError::SectionSegmentReserved {
                    segment: segment.to_owned(),
                });
            }
            let seg_len = segment.chars().count();
            if seg_len > MAX_SEGMENT_LEN {
                return Err(RemoteControlError::SectionSegmentTooLong {
                    segment: segment.to_owned(),
                    len: seg_len,
                    max: MAX_SEGMENT_LEN,
                });
            }
            segments.push(segment.to_owned());
        }

        if segments.len() > max_depth {
            return Err(RemoteControlError::SectionDepthExceeded {
                depth: segments.len(),
                max: max_depth,
            });
        }

        Ok(Self {
            raw: raw.to_owned(),
            segments,
        })
    }

    pub fn is_root(&self) -> bool {
        self.segments.is_empty()
    }

    pub fn depth(&self) -> usize {
        self.segments.len()
    }

    pub fn segments(&self) -> &[String] {
        &self.segments
    }

    pub fn as_str(&self) -> &str {
        &self.raw
    }

    pub fn parent(&self) -> Option<String> {
        if self.segments.len() <= 1 {
            return None;
        }
        let end = self.segments.len() - 1;
        Some(self.segments[..end].join("/"))
    }
}

pub fn validate_page_name(name: &str) -> Result<(), RemoteControlError> {
    if name.is_empty() {
        return Err(RemoteControlError::EmptyPageName);
    }
    if name.trim() != name {
        return Err(RemoteControlError::PageNameHasWhitespaceEdges);
    }
    let len = name.chars().count();
    if len > MAX_PAGE_NAME_LEN {
        return Err(RemoteControlError::PageNameTooLong {
            len,
            max: MAX_PAGE_NAME_LEN,
        });
    }
    if let Some(ch) = name
        .chars()
        .find(|c| c.is_control() || *c == '/' || *c == '\\')
    {
        return Err(RemoteControlError::PageNameContainsForbiddenChar { ch });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteControlsPolicy {
    pub allow_empty_pages: bool,
    pub allow_duplicate_params_in_page: bool,
    pub allow_duplicate_params_across_pages: bool,
    pub require_known_params: bool,
    pub max_section_depth: usize,
}

impl Default for RemoteControlsPolicy {
    fn default() -> Self {
        Self {
            allow_empty_pages: false,
            allow_duplicate_params_in_page: false,
            allow_duplicate_params_across_pages: true,
            require_known_params: false,
            max_section_depth: DEFAULT_MAX_SECTION_DEPTH,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteControlPage {
    pub page_id: u32,
    pub section_name: String,
    pub page_name: String,
    pub param_ids: [u32; REMOTE_CONTROL_SLOT_COUNT],
    pub is_for_preset: bool,
}

impl RemoteControlPage {
    pub fn new(
        page_id: u32,
        section_name: impl Into<String>,
        page_name: impl Into<String>,
        param_ids: [u32; REMOTE_CONTROL_SLOT_COUNT],
        is_for_preset: bool,
    ) -> Self {
        Self {
            page_id,
            section_name: section_name.into(),
            page_name: page_name.into(),
            param_ids,
            is_for_preset,
        }
    }

    pub fn active_slots(&self) -> Vec<(usize, u32)> {
        self.param_ids
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, id)| *id != INVALID_PARAM_ID)
            .collect()
    }

    pub fn active_count(&self) -> usize {
        self.param_ids
            .iter()
            .filter(|&&id| id != INVALID_PARAM_ID)
            .count()
    }

    pub fn empty_count(&self) -> usize {
        REMOTE_CONTROL_SLOT_COUNT - self.active_count()
    }

    pub fn contains_param(&self, param_id: u32) -> bool {
        if param_id == INVALID_PARAM_ID {
            return false;
        }
        self.param_ids.contains(&param_id)
    }

    pub fn validate(
        &self,
        policy: &RemoteControlsPolicy,
    ) -> Result<RemoteSectionPath, RemoteControlError> {
        let empty = BTreeSet::new();
        self.validate_with_known_params(policy, &empty)
    }

    pub fn validate_with_known_params(
        &self,
        policy: &RemoteControlsPolicy,
        known_params: &BTreeSet<u32>,
    ) -> Result<RemoteSectionPath, RemoteControlError> {
        if self.page_id == INVALID_PARAM_ID {
            return Err(RemoteControlError::InvalidPageId {
                page_id: self.page_id,
            });
        }
        validate_page_name(&self.page_name)?;
        let section_path =
            RemoteSectionPath::parse_with_max_depth(&self.section_name, policy.max_section_depth)?;

        let mut active_count = 0usize;
        let mut seen = BTreeSet::new();
        for (slot, &param_id) in self.param_ids.iter().enumerate() {
            if param_id == INVALID_PARAM_ID {
                continue;
            }
            active_count += 1;
            if policy.require_known_params && !known_params.contains(&param_id) {
                return Err(RemoteControlError::UnknownParamId {
                    page_id: self.page_id,
                    slot,
                    param_id,
                });
            }
            if !policy.allow_duplicate_params_in_page && !seen.insert(param_id) {
                return Err(RemoteControlError::DuplicateParamInPage {
                    page_id: self.page_id,
                    param_id,
                });
            }
        }

        if !policy.allow_empty_pages && active_count == 0 {
            return Err(RemoteControlError::EmptyPageNotAllowed {
                page_id: self.page_id,
            });
        }

        Ok(section_path)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteControlsAudit {
    pub total_pages: usize,
    pub preset_pages: usize,
    pub plugin_pages: usize,
    pub total_active_slots: usize,
    pub total_empty_slots: usize,
    pub distinct_sections: usize,
    pub distinct_mapped_params: usize,
    pub unmapped_known_params: usize,
    pub max_depth_seen: usize,
}

#[derive(Debug, Clone)]
pub struct RemoteControlsRegistry {
    pages: BTreeMap<u32, RemoteControlPage>,
    section_index: BTreeMap<String, Vec<u32>>,
    known_params: BTreeSet<u32>,
    policy: RemoteControlsPolicy,
}

impl Default for RemoteControlsRegistry {
    fn default() -> Self {
        Self::new(RemoteControlsPolicy::default())
    }
}

impl RemoteControlsRegistry {
    pub fn new(policy: RemoteControlsPolicy) -> Self {
        Self {
            pages: BTreeMap::new(),
            section_index: BTreeMap::new(),
            known_params: BTreeSet::new(),
            policy,
        }
    }

    pub fn policy(&self) -> &RemoteControlsPolicy {
        &self.policy
    }

    pub fn register_known_param(&mut self, param_id: u32) -> bool {
        if param_id == INVALID_PARAM_ID {
            return false;
        }
        self.known_params.insert(param_id)
    }

    pub fn register_known_params<I>(&mut self, params: I)
    where
        I: IntoIterator<Item = u32>,
    {
        for param_id in params {
            self.register_known_param(param_id);
        }
    }

    pub fn insert_page(&mut self, page: RemoteControlPage) -> Result<(), RemoteControlError> {
        if self.pages.contains_key(&page.page_id) {
            return Err(RemoteControlError::DuplicatePageId {
                page_id: page.page_id,
            });
        }
        let _section_path = page.validate_with_known_params(&self.policy, &self.known_params)?;

        if let Some(existing) = self.pages.values().find(|item| {
            item.section_name == page.section_name
                && item.page_name == page.page_name
                && item.is_for_preset == page.is_for_preset
        }) {
            return Err(RemoteControlError::DuplicatePageIdentity {
                section_name: page.section_name,
                page_name: page.page_name,
                is_for_preset: page.is_for_preset,
                existing_page_id: existing.page_id,
            });
        }

        if !self.policy.allow_duplicate_params_across_pages {
            for &param_id in &page.param_ids {
                if param_id == INVALID_PARAM_ID {
                    continue;
                }
                if let Some(existing) = self
                    .pages
                    .values()
                    .find(|item| item.contains_param(param_id))
                {
                    return Err(RemoteControlError::DuplicateParamAcrossPages {
                        param_id,
                        first_page_id: existing.page_id,
                        second_page_id: page.page_id,
                    });
                }
            }
        }

        let page_id = page.page_id;
        let section_name = page.section_name.clone();
        self.pages.insert(page_id, page);
        self.section_index
            .entry(section_name)
            .or_default()
            .push(page_id);
        Ok(())
    }

    pub fn get_page(&self, page_id: u32) -> Option<&RemoteControlPage> {
        self.pages.get(&page_id)
    }

    pub fn remove_page(&mut self, page_id: u32) -> Option<RemoteControlPage> {
        let removed = self.pages.remove(&page_id)?;
        if let Some(ids) = self.section_index.get_mut(&removed.section_name) {
            ids.retain(|&id| id != page_id);
            if ids.is_empty() {
                self.section_index.remove(&removed.section_name);
            }
        }
        Some(removed)
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    pub fn pages(&self) -> &BTreeMap<u32, RemoteControlPage> {
        &self.pages
    }

    pub fn pages_in_section(&self, section_name: &str) -> Vec<&RemoteControlPage> {
        let Some(ids) = self.section_index.get(section_name) else {
            return Vec::new();
        };
        ids.iter().filter_map(|id| self.pages.get(id)).collect()
    }

    pub fn pages_under_prefix(&self, prefix: &str) -> Vec<&RemoteControlPage> {
        if prefix.is_empty() {
            return self.pages.values().collect();
        }
        let mut prefix_slash = String::with_capacity(prefix.len() + 1);
        prefix_slash.push_str(prefix);
        prefix_slash.push('/');
        self.pages
            .values()
            .filter(|page| {
                page.section_name == prefix || page.section_name.starts_with(&prefix_slash)
            })
            .collect()
    }

    pub fn find_pages_for_param(&self, param_id: u32) -> Vec<u32> {
        if param_id == INVALID_PARAM_ID {
            return Vec::new();
        }
        self.pages
            .values()
            .filter(|page| page.contains_param(param_id))
            .map(|page| page.page_id)
            .collect()
    }

    pub fn preset_pages(&self) -> Vec<&RemoteControlPage> {
        self.pages.values().filter(|p| p.is_for_preset).collect()
    }

    pub fn plugin_pages(&self) -> Vec<&RemoteControlPage> {
        self.pages.values().filter(|p| !p.is_for_preset).collect()
    }

    pub fn ordered_page_ids(&self) -> Vec<u32> {
        let mut ordered: Vec<&RemoteControlPage> = self.pages.values().collect();
        ordered.sort_by(|a, b| {
            b.is_for_preset
                .cmp(&a.is_for_preset)
                .then_with(|| a.section_name.cmp(&b.section_name))
                .then_with(|| a.page_name.cmp(&b.page_name))
                .then_with(|| a.page_id.cmp(&b.page_id))
        });
        ordered.into_iter().map(|p| p.page_id).collect()
    }

    pub fn validate_all(&self) -> Result<(), RemoteControlError> {
        let mut param_owner: BTreeMap<u32, u32> = BTreeMap::new();
        for page in self.pages.values() {
            page.validate_with_known_params(&self.policy, &self.known_params)?;
            if !self.policy.allow_duplicate_params_across_pages {
                for &param_id in &page.param_ids {
                    if param_id == INVALID_PARAM_ID {
                        continue;
                    }
                    if let Some(&first_page_id) = param_owner.get(&param_id) {
                        if first_page_id != page.page_id {
                            return Err(RemoteControlError::DuplicateParamAcrossPages {
                                param_id,
                                first_page_id,
                                second_page_id: page.page_id,
                            });
                        }
                    } else {
                        param_owner.insert(param_id, page.page_id);
                    }
                }
            }
        }
        Ok(())
    }

    pub fn audit(&self) -> RemoteControlsAudit {
        let mut preset_pages = 0usize;
        let mut plugin_pages = 0usize;
        let mut total_active_slots = 0usize;
        let mut total_empty_slots = 0usize;
        let mut mapped_params = BTreeSet::new();
        let mut max_depth_seen = 0usize;

        for page in self.pages.values() {
            if page.is_for_preset {
                preset_pages += 1;
            } else {
                plugin_pages += 1;
            }
            let active = page.active_count();
            total_active_slots += active;
            total_empty_slots += REMOTE_CONTROL_SLOT_COUNT - active;
            for &param_id in &page.param_ids {
                if param_id != INVALID_PARAM_ID {
                    mapped_params.insert(param_id);
                }
            }
            if !page.section_name.is_empty() {
                let depth = page.section_name.split('/').count();
                if depth > max_depth_seen {
                    max_depth_seen = depth;
                }
            }
        }

        let unmapped_known_params = self
            .known_params
            .iter()
            .filter(|id| !mapped_params.contains(id))
            .count();

        RemoteControlsAudit {
            total_pages: self.pages.len(),
            preset_pages,
            plugin_pages,
            total_active_slots,
            total_empty_slots,
            distinct_sections: self.section_index.len(),
            distinct_mapped_params: mapped_params.len(),
            unmapped_known_params,
            max_depth_seen,
        }
    }
}

#[cfg(test)]
mod tests;
