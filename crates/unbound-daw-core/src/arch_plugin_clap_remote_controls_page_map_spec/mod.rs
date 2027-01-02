use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

fn invalid_clap_id() -> u32 {
    u32::MAX
}

fn slots_per_page() -> u8 {
    8
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BindingConflictPolicy {
    Reject,
    PreferFirst,
    PreferLast,
    AllowShared,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlotValueScaling {
    Linear,
    Exponential,
    Stepped,
    Toggle,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClapParamFlags {
    pub is_stepped: bool,
    pub is_periodic: bool,
    pub is_hidden: bool,
    pub is_readonly: bool,
    pub is_automatable: bool,
    pub is_modulatable: bool,
    pub is_bypass: bool,
}

impl Default for ClapParamFlags {
    fn default() -> Self {
        Self {
            is_stepped: false,
            is_periodic: false,
            is_hidden: false,
            is_readonly: false,
            is_automatable: true,
            is_modulatable: false,
            is_bypass: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClapParamDescriptor {
    pub param_id: u32,
    pub module_path: String,
    pub name: String,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub flags: ClapParamFlags,
}

impl ClapParamDescriptor {
    pub fn validate(&self) -> Result<(), RemoteControlsError> {
        if self.param_id == invalid_clap_id() {
            return Err(RemoteControlsError::InvalidParamId {
                param_id: self.param_id,
            });
        }
        if self.name.trim().is_empty() {
            return Err(RemoteControlsError::EmptyParamName {
                param_id: self.param_id,
            });
        }
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || !self.default_value.is_finite()
        {
            return Err(RemoteControlsError::NonFiniteParamRange {
                param_id: self.param_id,
            });
        }
        if self.max_value < self.min_value {
            return Err(RemoteControlsError::InvalidParamRange {
                param_id: self.param_id,
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        if self.default_value < self.min_value || self.default_value > self.max_value {
            return Err(RemoteControlsError::DefaultOutOfRange {
                param_id: self.param_id,
                default_value: self.default_value,
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        Ok(())
    }

    pub fn span(&self) -> f64 {
        self.max_value - self.min_value
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotBinding {
    pub slot_index: u8,
    pub param_id: u32,
    pub display_label: String,
    pub scaling: SlotValueScaling,
    pub inverted: bool,
    pub readonly_override: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteControlsPage {
    pub page_id: u32,
    pub section_name: String,
    pub page_name: String,
    pub is_for_preset: bool,
    pub slots: BTreeMap<u8, SlotBinding>,
}

impl RemoteControlsPage {
    pub fn new(
        page_id: u32,
        section_name: impl Into<String>,
        page_name: impl Into<String>,
        is_for_preset: bool,
    ) -> Result<Self, RemoteControlsError> {
        if page_id == invalid_clap_id() {
            return Err(RemoteControlsError::InvalidPageId { page_id });
        }
        let page_name = page_name.into();
        if page_name.trim().is_empty() {
            return Err(RemoteControlsError::EmptyPageName { page_id });
        }
        Ok(Self {
            page_id,
            section_name: section_name.into(),
            page_name,
            is_for_preset,
            slots: BTreeMap::new(),
        })
    }

    pub fn bound_slot_count(&self) -> usize {
        self.slots.len()
    }

    pub fn unbound_slot_indices(&self) -> Vec<u8> {
        let mut indices = Vec::new();
        for idx in 0..slots_per_page() {
            if !self.slots.contains_key(&idx) {
                indices.push(idx);
            }
        }
        indices
    }

    pub fn fixed_param_id_array(&self) -> [u32; 8] {
        let mut out = [invalid_clap_id(); 8];
        for (slot_index, binding) in &self.slots {
            let pos = usize::from(*slot_index);
            if pos < out.len() {
                out[pos] = binding.param_id;
            }
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageSlotRef {
    pub page_id: u32,
    pub slot_index: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteControlsAuditReport {
    pub total_pages: usize,
    pub preset_pages: usize,
    pub total_capacity_slots: usize,
    pub bound_slots: usize,
    pub unbound_slots: usize,
    pub distinct_bound_params: usize,
    pub shared_params: usize,
    pub section_counts: BTreeMap<String, usize>,
    pub warning_tags: BTreeSet<String>,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RemoteControlsError {
    InvalidPageId {
        page_id: u32,
    },
    InvalidParamId {
        param_id: u32,
    },
    EmptyPageName {
        page_id: u32,
    },
    EmptyParamName {
        param_id: u32,
    },
    EmptyDisplayLabel {
        page_id: u32,
        slot_index: u8,
    },
    NonFiniteParamRange {
        param_id: u32,
    },
    InvalidParamRange {
        param_id: u32,
        min_value: f64,
        max_value: f64,
    },
    DefaultOutOfRange {
        param_id: u32,
        default_value: f64,
        min_value: f64,
        max_value: f64,
    },
    InvalidSlotIndex {
        page_id: u32,
        slot_index: u8,
    },
    DuplicatePageId {
        page_id: u32,
    },
    DuplicateParamId {
        param_id: u32,
    },
    PageNotFound {
        page_id: u32,
    },
    ParamNotFound {
        param_id: u32,
    },
    SlotConflict {
        page_id: u32,
        slot_index: u8,
        existing_param_id: u32,
        incoming_param_id: u32,
    },
    SharedParamRejected {
        param_id: u32,
        existing_page_id: u32,
        existing_slot_index: u8,
        incoming_page_id: u32,
        incoming_slot_index: u8,
    },
    NonFiniteNormalizedValue {
        value: f64,
    },
    NormalizedOutOfRange {
        value: f64,
    },
}

impl fmt::Display for RemoteControlsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPageId { page_id } => {
                write!(f, "远程控制分页标识无效：{page_id}")
            }
            Self::InvalidParamId { param_id } => {
                write!(f, "插件参数标识无效：{param_id}")
            }
            Self::EmptyPageName { page_id } => {
                write!(f, "分页 {page_id} 的显示名称不能为空")
            }
            Self::EmptyParamName { param_id } => {
                write!(f, "参数 {param_id} 的名称不能为空")
            }
            Self::EmptyDisplayLabel {
                page_id,
                slot_index,
            } => {
                write!(f, "分页 {page_id} 槽位 {slot_index} 的显示标签不能为空")
            }
            Self::NonFiniteParamRange { param_id } => {
                write!(f, "参数 {param_id} 的范围或默认值包含非有限浮点数")
            }
            Self::InvalidParamRange {
                param_id,
                min_value,
                max_value,
            } => {
                write!(
                    f,
                    "参数 {param_id} 的范围非法：最小值 {min_value} 大于最大值 {max_value}"
                )
            }
            Self::DefaultOutOfRange {
                param_id,
                default_value,
                min_value,
                max_value,
            } => {
                write!(
                    f,
                    "参数 {param_id} 的默认值 {default_value} 超出范围 [{min_value}, {max_value}]"
                )
            }
            Self::InvalidSlotIndex {
                page_id,
                slot_index,
            } => {
                write!(
                    f,
                    "分页 {page_id} 的槽位索引 {slot_index} 越界，合法范围为 0..7"
                )
            }
            Self::DuplicatePageId { page_id } => {
                write!(f, "远程控制分页标识重复：{page_id}")
            }
            Self::DuplicateParamId { param_id } => {
                write!(f, "插件参数标识重复：{param_id}")
            }
            Self::PageNotFound { page_id } => {
                write!(f, "未找到远程控制分页：{page_id}")
            }
            Self::ParamNotFound { param_id } => {
                write!(f, "未找到已注册的插件参数：{param_id}")
            }
            Self::SlotConflict {
                page_id,
                slot_index,
                existing_param_id,
                incoming_param_id,
            } => {
                write!(
                    f,
                    "分页 {page_id} 槽位 {slot_index} 发生绑定冲突：已绑定参数 {existing_param_id}，拒绝新参数 {incoming_param_id}"
                )
            }
            Self::SharedParamRejected {
                param_id,
                existing_page_id,
                existing_slot_index,
                incoming_page_id,
                incoming_slot_index,
            } => {
                write!(
                    f,
                    "参数 {param_id} 已绑定到分页 {existing_page_id} 槽位 {existing_slot_index}，拒绝重复绑定到分页 {incoming_page_id} 槽位 {incoming_slot_index}"
                )
            }
            Self::NonFiniteNormalizedValue { value } => {
                write!(f, "归一化参数值非有限浮点数：{value}")
            }
            Self::NormalizedOutOfRange { value } => {
                write!(f, "归一化参数值 {value} 超出合法区间 [0.0, 1.0]")
            }
        }
    }
}

impl Error for RemoteControlsError {}

#[derive(Debug, Clone)]
pub struct RemoteControlsPageMapSpec {
    params: BTreeMap<u32, ClapParamDescriptor>,
    pages: BTreeMap<u32, RemoteControlsPage>,
    page_order: Vec<u32>,
    active_page_id: Option<u32>,
    conflict_policy: BindingConflictPolicy,
    revision: u64,
}

impl RemoteControlsPageMapSpec {
    pub fn new(conflict_policy: BindingConflictPolicy) -> Self {
        Self {
            params: BTreeMap::new(),
            pages: BTreeMap::new(),
            page_order: Vec::new(),
            active_page_id: None,
            conflict_policy,
            revision: 0,
        }
    }

    pub fn conflict_policy(&self) -> BindingConflictPolicy {
        self.conflict_policy
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn active_page_id(&self) -> Option<u32> {
        self.active_page_id
    }

    pub fn page_order(&self) -> &[u32] {
        &self.page_order
    }

    pub fn param(&self, param_id: u32) -> Option<&ClapParamDescriptor> {
        self.params.get(&param_id)
    }

    pub fn page(&self, page_id: u32) -> Option<&RemoteControlsPage> {
        self.pages.get(&page_id)
    }

    pub fn register_param(&mut self, desc: ClapParamDescriptor) -> Result<(), RemoteControlsError> {
        desc.validate()?;
        if self.params.contains_key(&desc.param_id) {
            return Err(RemoteControlsError::DuplicateParamId {
                param_id: desc.param_id,
            });
        }
        self.params.insert(desc.param_id, desc);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn add_page(&mut self, page: RemoteControlsPage) -> Result<(), RemoteControlsError> {
        if page.page_id == invalid_clap_id() {
            return Err(RemoteControlsError::InvalidPageId {
                page_id: page.page_id,
            });
        }
        if page.page_name.trim().is_empty() {
            return Err(RemoteControlsError::EmptyPageName {
                page_id: page.page_id,
            });
        }
        if self.pages.contains_key(&page.page_id) {
            return Err(RemoteControlsError::DuplicatePageId {
                page_id: page.page_id,
            });
        }
        for (slot_index, binding) in &page.slots {
            if *slot_index >= slots_per_page() {
                return Err(RemoteControlsError::InvalidSlotIndex {
                    page_id: page.page_id,
                    slot_index: *slot_index,
                });
            }
            if !self.params.contains_key(&binding.param_id) {
                return Err(RemoteControlsError::ParamNotFound {
                    param_id: binding.param_id,
                });
            }
        }
        let page_id = page.page_id;
        self.pages.insert(page_id, page);
        self.page_order.push(page_id);
        if self.active_page_id.is_none() {
            self.active_page_id = Some(page_id);
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_page(&mut self, page_id: u32) -> Result<RemoteControlsPage, RemoteControlsError> {
        let removed = self
            .pages
            .remove(&page_id)
            .ok_or(RemoteControlsError::PageNotFound { page_id })?;
        self.page_order.retain(|id| *id != page_id);
        if self.active_page_id == Some(page_id) {
            self.active_page_id = self.page_order.first().copied();
        }
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn set_active_page(&mut self, page_id: u32) -> Result<(), RemoteControlsError> {
        if !self.pages.contains_key(&page_id) {
            return Err(RemoteControlsError::PageNotFound { page_id });
        }
        self.active_page_id = Some(page_id);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn next_page(&mut self) -> Option<u32> {
        let current = self.active_page_id?;
        let idx = self.page_order.iter().position(|id| *id == current)?;
        let next_idx = (idx + 1) % self.page_order.len();
        let next_id = self.page_order[next_idx];
        self.active_page_id = Some(next_id);
        self.revision = self.revision.saturating_add(1);
        Some(next_id)
    }

    pub fn prev_page(&mut self) -> Option<u32> {
        let current = self.active_page_id?;
        let idx = self.page_order.iter().position(|id| *id == current)?;
        let prev_idx = if idx == 0 {
            self.page_order.len() - 1
        } else {
            idx - 1
        };
        let prev_id = self.page_order[prev_idx];
        self.active_page_id = Some(prev_id);
        self.revision = self.revision.saturating_add(1);
        Some(prev_id)
    }

    pub fn bind_slot(
        &mut self,
        page_id: u32,
        slot_index: u8,
        param_id: u32,
        display_label: impl Into<String>,
        scaling: SlotValueScaling,
        inverted: bool,
        readonly_override: bool,
    ) -> Result<bool, RemoteControlsError> {
        if slot_index >= slots_per_page() {
            return Err(RemoteControlsError::InvalidSlotIndex {
                page_id,
                slot_index,
            });
        }
        if !self.pages.contains_key(&page_id) {
            return Err(RemoteControlsError::PageNotFound { page_id });
        }
        if !self.params.contains_key(&param_id) {
            return Err(RemoteControlsError::ParamNotFound { param_id });
        }
        let label = display_label.into();
        if label.trim().is_empty() {
            return Err(RemoteControlsError::EmptyDisplayLabel {
                page_id,
                slot_index,
            });
        }

        if let Some(existing) = self
            .pages
            .get(&page_id)
            .and_then(|page| page.slots.get(&slot_index))
        {
            match self.conflict_policy {
                BindingConflictPolicy::Reject => {
                    return Err(RemoteControlsError::SlotConflict {
                        page_id,
                        slot_index,
                        existing_param_id: existing.param_id,
                        incoming_param_id: param_id,
                    });
                }
                BindingConflictPolicy::PreferFirst => {
                    return Ok(false);
                }
                BindingConflictPolicy::PreferLast | BindingConflictPolicy::AllowShared => {}
            }
        }

        if self.conflict_policy != BindingConflictPolicy::AllowShared {
            if let Some(found) = self
                .find_pages_for_param(param_id)
                .into_iter()
                .find(|r| !(r.page_id == page_id && r.slot_index == slot_index))
            {
                match self.conflict_policy {
                    BindingConflictPolicy::Reject => {
                        return Err(RemoteControlsError::SharedParamRejected {
                            param_id,
                            existing_page_id: found.page_id,
                            existing_slot_index: found.slot_index,
                            incoming_page_id: page_id,
                            incoming_slot_index: slot_index,
                        });
                    }
                    BindingConflictPolicy::PreferFirst => {
                        return Ok(false);
                    }
                    BindingConflictPolicy::PreferLast => {
                        if let Some(old_page) = self.pages.get_mut(&found.page_id) {
                            old_page.slots.remove(&found.slot_index);
                        }
                    }
                    BindingConflictPolicy::AllowShared => {}
                }
            }
        }

        let binding = SlotBinding {
            slot_index,
            param_id,
            display_label: label,
            scaling,
            inverted,
            readonly_override,
        };
        if let Some(page) = self.pages.get_mut(&page_id) {
            page.slots.insert(slot_index, binding);
            self.revision = self.revision.saturating_add(1);
            return Ok(true);
        }
        Err(RemoteControlsError::PageNotFound { page_id })
    }

    pub fn unbind_slot(
        &mut self,
        page_id: u32,
        slot_index: u8,
    ) -> Result<Option<SlotBinding>, RemoteControlsError> {
        if slot_index >= slots_per_page() {
            return Err(RemoteControlsError::InvalidSlotIndex {
                page_id,
                slot_index,
            });
        }
        let page = self
            .pages
            .get_mut(&page_id)
            .ok_or(RemoteControlsError::PageNotFound { page_id })?;
        let removed = page.slots.remove(&slot_index);
        if removed.is_some() {
            self.revision = self.revision.saturating_add(1);
        }
        Ok(removed)
    }

    pub fn swap_slots(
        &mut self,
        page_id: u32,
        slot_a: u8,
        slot_b: u8,
    ) -> Result<(), RemoteControlsError> {
        if slot_a >= slots_per_page() {
            return Err(RemoteControlsError::InvalidSlotIndex {
                page_id,
                slot_index: slot_a,
            });
        }
        if slot_b >= slots_per_page() {
            return Err(RemoteControlsError::InvalidSlotIndex {
                page_id,
                slot_index: slot_b,
            });
        }
        let page = self
            .pages
            .get_mut(&page_id)
            .ok_or(RemoteControlsError::PageNotFound { page_id })?;
        if slot_a == slot_b {
            return Ok(());
        }
        let mut binding_a = page.slots.remove(&slot_a);
        let mut binding_b = page.slots.remove(&slot_b);
        if let Some(ref mut a) = binding_a {
            a.slot_index = slot_b;
            page.slots.insert(slot_b, a.clone());
        }
        if let Some(ref mut b) = binding_b {
            b.slot_index = slot_a;
            page.slots.insert(slot_a, b.clone());
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn find_pages_for_param(&self, param_id: u32) -> Vec<PageSlotRef> {
        let mut refs = Vec::new();
        for page_id in &self.page_order {
            if let Some(page) = self.pages.get(page_id) {
                for (slot_index, binding) in &page.slots {
                    if binding.param_id == param_id {
                        refs.push(PageSlotRef {
                            page_id: *page_id,
                            slot_index: *slot_index,
                        });
                    }
                }
            }
        }
        refs
    }

    pub fn preset_page_ids(&self) -> Vec<u32> {
        self.page_order
            .iter()
            .copied()
            .filter(|id| self.pages.get(id).is_some_and(|p| p.is_for_preset))
            .collect()
    }

    pub fn resolve_slot_binding(
        &self,
        page_id: u32,
        slot_index: u8,
    ) -> Result<Option<(&SlotBinding, &ClapParamDescriptor)>, RemoteControlsError> {
        if slot_index >= slots_per_page() {
            return Err(RemoteControlsError::InvalidSlotIndex {
                page_id,
                slot_index,
            });
        }
        let page = self
            .pages
            .get(&page_id)
            .ok_or(RemoteControlsError::PageNotFound { page_id })?;
        let Some(binding) = page.slots.get(&slot_index) else {
            return Ok(None);
        };
        let desc =
            self.params
                .get(&binding.param_id)
                .ok_or(RemoteControlsError::ParamNotFound {
                    param_id: binding.param_id,
                })?;
        Ok(Some((binding, desc)))
    }

    pub fn denormalize_slot_value(
        &self,
        page_id: u32,
        slot_index: u8,
        normalized: f64,
    ) -> Result<f64, RemoteControlsError> {
        if !normalized.is_finite() {
            return Err(RemoteControlsError::NonFiniteNormalizedValue { value: normalized });
        }
        if !(0.0..=1.0).contains(&normalized) {
            return Err(RemoteControlsError::NormalizedOutOfRange { value: normalized });
        }
        let (binding, desc) = self.resolve_slot_binding(page_id, slot_index)?.ok_or(
            RemoteControlsError::ParamNotFound {
                param_id: invalid_clap_id(),
            },
        )?;
        let shaped = apply_scaling_forward(normalized, binding.scaling, binding.inverted);
        let span = desc.span();
        if span == 0.0 {
            return Ok(desc.min_value);
        }
        let raw = desc.min_value + shaped * span;
        match binding.scaling {
            SlotValueScaling::Stepped => Ok(raw.round().clamp(desc.min_value, desc.max_value)),
            SlotValueScaling::Toggle => {
                if shaped >= 0.5 {
                    Ok(desc.max_value)
                } else {
                    Ok(desc.min_value)
                }
            }
            SlotValueScaling::Linear | SlotValueScaling::Exponential => {
                Ok(raw.clamp(desc.min_value, desc.max_value))
            }
        }
    }

    pub fn normalize_slot_value(
        &self,
        page_id: u32,
        slot_index: u8,
        raw_value: f64,
    ) -> Result<f64, RemoteControlsError> {
        if !raw_value.is_finite() {
            return Err(RemoteControlsError::NonFiniteNormalizedValue { value: raw_value });
        }
        let (binding, desc) = self.resolve_slot_binding(page_id, slot_index)?.ok_or(
            RemoteControlsError::ParamNotFound {
                param_id: invalid_clap_id(),
            },
        )?;
        let span = desc.span();
        if span == 0.0 {
            return Ok(0.0);
        }
        let linear = ((raw_value - desc.min_value) / span).clamp(0.0, 1.0);
        Ok(apply_scaling_inverse(
            linear,
            binding.scaling,
            binding.inverted,
        ))
    }

    pub fn validate(&self) -> Result<(), RemoteControlsError> {
        for desc in self.params.values() {
            desc.validate()?;
        }
        let mut seen_params: BTreeMap<u32, PageSlotRef> = BTreeMap::new();
        for page_id in &self.page_order {
            let page = self
                .pages
                .get(page_id)
                .ok_or(RemoteControlsError::PageNotFound { page_id: *page_id })?;
            if page.page_name.trim().is_empty() {
                return Err(RemoteControlsError::EmptyPageName { page_id: *page_id });
            }
            for (slot_index, binding) in &page.slots {
                if *slot_index >= slots_per_page() {
                    return Err(RemoteControlsError::InvalidSlotIndex {
                        page_id: *page_id,
                        slot_index: *slot_index,
                    });
                }
                if binding.display_label.trim().is_empty() {
                    return Err(RemoteControlsError::EmptyDisplayLabel {
                        page_id: *page_id,
                        slot_index: *slot_index,
                    });
                }
                if !self.params.contains_key(&binding.param_id) {
                    return Err(RemoteControlsError::ParamNotFound {
                        param_id: binding.param_id,
                    });
                }
                if self.conflict_policy == BindingConflictPolicy::Reject {
                    if let Some(prev) = seen_params.get(&binding.param_id) {
                        return Err(RemoteControlsError::SharedParamRejected {
                            param_id: binding.param_id,
                            existing_page_id: prev.page_id,
                            existing_slot_index: prev.slot_index,
                            incoming_page_id: *page_id,
                            incoming_slot_index: *slot_index,
                        });
                    }
                }
                seen_params.entry(binding.param_id).or_insert(PageSlotRef {
                    page_id: *page_id,
                    slot_index: *slot_index,
                });
            }
        }
        Ok(())
    }

    pub fn build_audit_report(&self) -> RemoteControlsAuditReport {
        let mut section_counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut param_occurrences: BTreeMap<u32, usize> = BTreeMap::new();
        let mut warning_tags: BTreeSet<String> = BTreeSet::new();
        let mut preset_pages = 0usize;
        let mut bound_slots = 0usize;

        for page_id in &self.page_order {
            if let Some(page) = self.pages.get(page_id) {
                if page.is_for_preset {
                    preset_pages += 1;
                }
                let section_key = if page.section_name.trim().is_empty() {
                    String::from("默认分区")
                } else {
                    page.section_name.clone()
                };
                *section_counts.entry(section_key).or_insert(0) += 1;
                if page.slots.is_empty() {
                    warning_tags.insert(format!("空分页:{page_id}"));
                }
                for binding in page.slots.values() {
                    bound_slots += 1;
                    *param_occurrences.entry(binding.param_id).or_insert(0) += 1;
                    if let Some(desc) = self.params.get(&binding.param_id) {
                        if desc.flags.is_hidden {
                            warning_tags.insert(format!("绑定隐藏参数:{}", desc.param_id));
                        }
                        if desc.flags.is_readonly && !binding.readonly_override {
                            warning_tags.insert(format!("绑定只读参数:{}", desc.param_id));
                        }
                        if !desc.flags.is_automatable {
                            warning_tags.insert(format!("绑定不可自动化参数:{}", desc.param_id));
                        }
                    }
                }
            }
        }

        let shared_params = param_occurrences.values().filter(|c| **c > 1).count();
        if shared_params > 0 {
            warning_tags.insert(String::from("存在跨槽位共享参数"));
        }
        let total_pages = self.page_order.len();
        let total_capacity_slots = total_pages * usize::from(slots_per_page());
        let unbound_slots = total_capacity_slots.saturating_sub(bound_slots);
        let fingerprint = self.compute_fingerprint();

        RemoteControlsAuditReport {
            total_pages,
            preset_pages,
            total_capacity_slots,
            bound_slots,
            unbound_slots,
            distinct_bound_params: param_occurrences.len(),
            shared_params,
            section_counts,
            warning_tags,
            fingerprint,
        }
    }

    fn compute_fingerprint(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for page_id in &self.page_order {
            hash = fnv1a_u32(hash, *page_id);
            if let Some(page) = self.pages.get(page_id) {
                hash = fnv1a_bytes(hash, page.section_name.as_bytes());
                hash = fnv1a_bytes(hash, page.page_name.as_bytes());
                hash = fnv1a_byte(hash, u8::from(page.is_for_preset));
                for (slot_index, binding) in &page.slots {
                    hash = fnv1a_byte(hash, *slot_index);
                    hash = fnv1a_u32(hash, binding.param_id);
                    hash = fnv1a_bytes(hash, binding.display_label.as_bytes());
                    hash = fnv1a_byte(hash, u8::from(binding.inverted));
                    hash = fnv1a_byte(hash, u8::from(binding.readonly_override));
                    hash = fnv1a_byte(
                        hash,
                        match binding.scaling {
                            SlotValueScaling::Linear => 1,
                            SlotValueScaling::Exponential => 2,
                            SlotValueScaling::Stepped => 3,
                            SlotValueScaling::Toggle => 4,
                        },
                    );
                }
            }
        }
        hash
    }
}

fn apply_scaling_forward(normalized: f64, scaling: SlotValueScaling, inverted: bool) -> f64 {
    let base = if inverted {
        1.0 - normalized
    } else {
        normalized
    };
    match scaling {
        SlotValueScaling::Linear | SlotValueScaling::Stepped => base,
        SlotValueScaling::Exponential => base * base,
        SlotValueScaling::Toggle => {
            if base >= 0.5 {
                1.0
            } else {
                0.0
            }
        }
    }
}

fn apply_scaling_inverse(linear: f64, scaling: SlotValueScaling, inverted: bool) -> f64 {
    let unscaled = match scaling {
        SlotValueScaling::Linear | SlotValueScaling::Stepped => linear,
        SlotValueScaling::Exponential => linear.sqrt(),
        SlotValueScaling::Toggle => {
            if linear >= 0.5 {
                1.0
            } else {
                0.0
            }
        }
    };
    if inverted {
        (1.0 - unscaled).clamp(0.0, 1.0)
    } else {
        unscaled.clamp(0.0, 1.0)
    }
}

fn fnv1a_byte(hash: u64, byte: u8) -> u64 {
    let next = hash ^ u64::from(byte);
    next.wrapping_mul(0x0000_0100_0000_01b3)
}

fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        hash = fnv1a_byte(hash, *b);
    }
    hash
}

fn fnv1a_u32(hash: u64, value: u32) -> u64 {
    fnv1a_bytes(hash, &value.to_le_bytes())
}

#[cfg(test)]
mod tests;
