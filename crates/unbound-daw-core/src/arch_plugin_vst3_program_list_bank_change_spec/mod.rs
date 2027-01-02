use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BankAddress {
    pub msb: u8,
    pub lsb: u8,
}

impl BankAddress {
    pub fn new(msb: u8, lsb: u8) -> Result<Self, ProgramListError> {
        validate_midi_byte(msb, "银行号 MSB")?;
        validate_midi_byte(lsb, "银行号 LSB")?;
        Ok(Self { msb, lsb })
    }

    pub fn root() -> Self {
        Self { msb: 0, lsb: 0 }
    }

    pub fn combined(&self) -> u16 {
        ((self.msb as u16) << 7) | (self.lsb as u16)
    }

    pub fn from_combined(combined: u16) -> Result<Self, ProgramListError> {
        if combined > 16383 {
            return Err(ProgramListError::InvalidCombinedBank { value: combined });
        }
        let msb = ((combined >> 7) & 0x7f) as u8;
        let lsb = (combined & 0x7f) as u8;
        Ok(Self { msb, lsb })
    }
}

impl fmt::Display for BankAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.msb, self.lsb)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProgramVisibility {
    Visible,
    HiddenByFlag,
    HiddenByDeprecated,
    HiddenByEmptyName,
    HiddenByPlaceholder,
    HiddenByCategory,
    HiddenByBankPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ProgramFlags {
    pub is_hidden: bool,
    pub is_deprecated: bool,
    pub is_read_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramEntry {
    pub index: usize,
    pub name: String,
    pub category: String,
    pub bank: BankAddress,
    pub program_number: u8,
    pub flags: ProgramFlags,
    pub custom_attributes: BTreeMap<String, String>,
}

impl ProgramEntry {
    pub fn trimmed_name(&self) -> &str {
        self.name.trim()
    }

    pub fn display_label(&self) -> String {
        let trimmed = self.trimmed_name();
        if trimmed.is_empty() {
            format!("未命名音色 {:03}", self.program_number)
        } else {
            format!("{:03} {}", self.program_number, trimmed)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramListInfo {
    pub id: i32,
    pub name: String,
    pub program_count: usize,
    pub max_programs_per_bank: usize,
    pub entries: Vec<ProgramEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HiddenFilterPolicy {
    pub exclude_hidden_flag: bool,
    pub exclude_deprecated: bool,
    pub exclude_empty_name: bool,
    pub exclude_placeholder_names: BTreeSet<String>,
    pub allowed_categories: BTreeSet<String>,
    pub blocked_banks: BTreeSet<BankAddress>,
}

impl HiddenFilterPolicy {
    pub fn default_strict() -> Self {
        let mut placeholders = BTreeSet::new();
        placeholders.insert(String::from("init"));
        placeholders.insert(String::from("empty"));
        placeholders.insert(String::from("unused"));
        placeholders.insert(String::from("---"));
        Self {
            exclude_hidden_flag: true,
            exclude_deprecated: true,
            exclude_empty_name: true,
            exclude_placeholder_names: placeholders,
            allowed_categories: BTreeSet::new(),
            blocked_banks: BTreeSet::new(),
        }
    }

    pub fn allow_all() -> Self {
        Self {
            exclude_hidden_flag: false,
            exclude_deprecated: false,
            exclude_empty_name: false,
            exclude_placeholder_names: BTreeSet::new(),
            allowed_categories: BTreeSet::new(),
            blocked_banks: BTreeSet::new(),
        }
    }

    pub fn classify(&self, entry: &ProgramEntry) -> ProgramVisibility {
        if self.blocked_banks.contains(&entry.bank) {
            return ProgramVisibility::HiddenByBankPolicy;
        }
        if self.exclude_hidden_flag && entry.flags.is_hidden {
            return ProgramVisibility::HiddenByFlag;
        }
        if self.exclude_deprecated && entry.flags.is_deprecated {
            return ProgramVisibility::HiddenByDeprecated;
        }
        let trimmed = entry.trimmed_name();
        if self.exclude_empty_name && trimmed.is_empty() {
            return ProgramVisibility::HiddenByEmptyName;
        }
        if !self.exclude_placeholder_names.is_empty() {
            let lowered = trimmed.to_ascii_lowercase();
            if self.exclude_placeholder_names.contains(&lowered) {
                return ProgramVisibility::HiddenByPlaceholder;
            }
        }
        if !self.allowed_categories.is_empty()
            && !self.allowed_categories.contains(entry.category.trim())
        {
            return ProgramVisibility::HiddenByCategory;
        }
        ProgramVisibility::Visible
    }

    pub fn is_visible(&self, entry: &ProgramEntry) -> bool {
        self.classify(entry) == ProgramVisibility::Visible
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BankSwitchMode {
    Immediate,
    DeferredOnProgramChange,
    FollowUnitRoot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BankSwitchRequest {
    pub unit_id: i32,
    pub list_id: i32,
    pub target_bank: BankAddress,
    pub target_program: Option<u8>,
    pub mode: BankSwitchMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingBankSelection {
    pub unit_id: i32,
    pub list_id: i32,
    pub bank: BankAddress,
    pub sequence: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BankSwitchRecord {
    pub sequence: u64,
    pub unit_id: i32,
    pub list_id: i32,
    pub previous_bank: BankAddress,
    pub new_bank: BankAddress,
    pub mode: BankSwitchMode,
    pub visible_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BankSwitchOutcome {
    Switched {
        unit_id: i32,
        list_id: i32,
        previous_bank: BankAddress,
        new_bank: BankAddress,
        active_program: Option<usize>,
        visible_count: usize,
    },
    Deferred {
        unit_id: i32,
        list_id: i32,
        queued_bank: BankAddress,
        sequence: u64,
    },
    NoChange {
        unit_id: i32,
        list_id: i32,
        bank: BankAddress,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitProgramBinding {
    pub unit_id: i32,
    pub list_id: i32,
    pub active_bank: BankAddress,
    pub active_program_index: Option<usize>,
    pub pending_bank: Option<PendingBankSelection>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilteredProgramView {
    pub list_id: i32,
    pub list_name: String,
    pub bank: BankAddress,
    pub entries: Vec<ProgramEntry>,
    pub hidden_counts: BTreeMap<ProgramVisibility, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProgramListError {
    InvalidMidiByte {
        label: String,
        value: u8,
    },
    InvalidCombinedBank {
        value: u16,
    },
    InvalidHistoryLimit {
        value: usize,
    },
    InvalidUnitId {
        unit_id: i32,
    },
    InvalidListId {
        list_id: i32,
    },
    EmptyListName {
        list_id: i32,
    },
    EmptyUnitName {
        unit_id: i32,
    },
    InvalidProgramCount {
        list_id: i32,
        declared: usize,
        actual: usize,
    },
    InvalidBankCapacity {
        list_id: i32,
        max_programs_per_bank: usize,
    },
    DuplicateProgramIndex {
        list_id: i32,
        index: usize,
    },
    DuplicateBankProgram {
        list_id: i32,
        bank: BankAddress,
        program_number: u8,
    },
    ListAlreadyExists {
        list_id: i32,
    },
    ListNotFound {
        list_id: i32,
    },
    UnitAlreadyBound {
        unit_id: i32,
    },
    UnitNotBound {
        unit_id: i32,
    },
    ListMismatch {
        unit_id: i32,
        expected: i32,
        actual: i32,
    },
    BankBlockedByPolicy {
        list_id: i32,
        bank: BankAddress,
    },
    ProgramNotFound {
        list_id: i32,
        bank: BankAddress,
        program_number: u8,
    },
    ProgramHidden {
        list_id: i32,
        bank: BankAddress,
        program_number: u8,
        reason: ProgramVisibility,
    },
}

impl fmt::Display for ProgramListError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMidiByte { label, value } => {
                write!(f, "{}超出合法 MIDI 范围 0..=127：{}", label, value)
            }
            Self::InvalidCombinedBank { value } => {
                write!(f, "组合银行号超出合法范围 0..=16383：{}", value)
            }
            Self::InvalidHistoryLimit { value } => {
                write!(f, "切换历史上限必须大于 0，当前值为：{}", value)
            }
            Self::InvalidUnitId { unit_id } => {
                write!(f, "单元编号无效，必须为非负整数：{}", unit_id)
            }
            Self::InvalidListId { list_id } => {
                write!(f, "音色表编号无效，必须为非负整数：{}", list_id)
            }
            Self::EmptyListName { list_id } => {
                write!(f, "音色表 {} 的名称不能为空", list_id)
            }
            Self::EmptyUnitName { unit_id } => {
                write!(f, "单元 {} 的名称不能为空", unit_id)
            }
            Self::InvalidProgramCount {
                list_id,
                declared,
                actual,
            } => {
                write!(
                    f,
                    "音色表 {} 的声明数量 {} 与实际条目数量 {} 不一致",
                    list_id, declared, actual
                )
            }
            Self::InvalidBankCapacity {
                list_id,
                max_programs_per_bank,
            } => {
                write!(
                    f,
                    "音色表 {} 的单银行容量无效，必须位于 1..=128：{}",
                    list_id, max_programs_per_bank
                )
            }
            Self::DuplicateProgramIndex { list_id, index } => {
                write!(f, "音色表 {} 中存在重复的音色索引：{}", list_id, index)
            }
            Self::DuplicateBankProgram {
                list_id,
                bank,
                program_number,
            } => {
                write!(
                    f,
                    "音色表 {} 在银行 {} 中存在重复音色号：{}",
                    list_id, bank, program_number
                )
            }
            Self::ListAlreadyExists { list_id } => {
                write!(f, "音色表编号 {} 已存在，不能重复注册", list_id)
            }
            Self::ListNotFound { list_id } => {
                write!(f, "未找到音色表编号 {}", list_id)
            }
            Self::UnitAlreadyBound { unit_id } => {
                write!(f, "单元编号 {} 已绑定音色表，请先解除绑定", unit_id)
            }
            Self::UnitNotBound { unit_id } => {
                write!(f, "单元编号 {} 尚未绑定任何音色表", unit_id)
            }
            Self::ListMismatch {
                unit_id,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "单元 {} 绑定的音色表为 {}，与请求目标 {} 不匹配",
                    unit_id, expected, actual
                )
            }
            Self::BankBlockedByPolicy { list_id, bank } => {
                write!(f, "音色表 {} 的目标银行 {} 已被过滤策略屏蔽", list_id, bank)
            }
            Self::ProgramNotFound {
                list_id,
                bank,
                program_number,
            } => {
                write!(
                    f,
                    "音色表 {} 在银行 {} 中未找到音色号 {}",
                    list_id, bank, program_number
                )
            }
            Self::ProgramHidden {
                list_id,
                bank,
                program_number,
                reason,
            } => {
                write!(
                    f,
                    "音色表 {} 在银行 {} 中的音色号 {} 已被隐藏（原因：{:?}）",
                    list_id, bank, program_number, reason
                )
            }
        }
    }
}

impl std::error::Error for ProgramListError {}

pub fn validate_midi_byte(value: u8, label: &str) -> Result<u8, ProgramListError> {
    if value > 127 {
        return Err(ProgramListError::InvalidMidiByte {
            label: String::from(label),
            value,
        });
    }
    Ok(value)
}

#[derive(Debug, Clone)]
pub struct ProgramListBankRegistry {
    lists: BTreeMap<i32, ProgramListInfo>,
    bindings: BTreeMap<i32, UnitProgramBinding>,
    unit_names: BTreeMap<i32, String>,
    filter_policy: HiddenFilterPolicy,
    next_sequence: u64,
    switch_history: Vec<BankSwitchRecord>,
    max_history: usize,
}

impl ProgramListBankRegistry {
    pub fn new(
        filter_policy: HiddenFilterPolicy,
        max_history: usize,
    ) -> Result<Self, ProgramListError> {
        if max_history == 0 {
            return Err(ProgramListError::InvalidHistoryLimit { value: max_history });
        }
        Ok(Self {
            lists: BTreeMap::new(),
            bindings: BTreeMap::new(),
            unit_names: BTreeMap::new(),
            filter_policy,
            next_sequence: 1,
            switch_history: Vec::new(),
            max_history,
        })
    }

    pub fn register_list(&mut self, list: ProgramListInfo) -> Result<(), ProgramListError> {
        if list.id < 0 {
            return Err(ProgramListError::InvalidListId { list_id: list.id });
        }
        if list.name.trim().is_empty() {
            return Err(ProgramListError::EmptyListName { list_id: list.id });
        }
        if list.max_programs_per_bank == 0 || list.max_programs_per_bank > 128 {
            return Err(ProgramListError::InvalidBankCapacity {
                list_id: list.id,
                max_programs_per_bank: list.max_programs_per_bank,
            });
        }
        if list.program_count != list.entries.len() {
            return Err(ProgramListError::InvalidProgramCount {
                list_id: list.id,
                declared: list.program_count,
                actual: list.entries.len(),
            });
        }
        if self.lists.contains_key(&list.id) {
            return Err(ProgramListError::ListAlreadyExists { list_id: list.id });
        }

        let mut seen_indices = BTreeSet::new();
        let mut seen_bank_programs = BTreeSet::new();
        for entry in &list.entries {
            validate_midi_byte(entry.bank.msb, "银行号 MSB")?;
            validate_midi_byte(entry.bank.lsb, "银行号 LSB")?;
            validate_midi_byte(entry.program_number, "音色号")?;
            if !seen_indices.insert(entry.index) {
                return Err(ProgramListError::DuplicateProgramIndex {
                    list_id: list.id,
                    index: entry.index,
                });
            }
            if !seen_bank_programs.insert((entry.bank, entry.program_number)) {
                return Err(ProgramListError::DuplicateBankProgram {
                    list_id: list.id,
                    bank: entry.bank,
                    program_number: entry.program_number,
                });
            }
        }

        self.lists.insert(list.id, list);
        Ok(())
    }

    pub fn bind_unit(
        &mut self,
        unit_id: i32,
        unit_name: String,
        list_id: i32,
        initial_bank: BankAddress,
    ) -> Result<(), ProgramListError> {
        if unit_id < 0 {
            return Err(ProgramListError::InvalidUnitId { unit_id });
        }
        if unit_name.trim().is_empty() {
            return Err(ProgramListError::EmptyUnitName { unit_id });
        }
        if self.bindings.contains_key(&unit_id) {
            return Err(ProgramListError::UnitAlreadyBound { unit_id });
        }
        validate_midi_byte(initial_bank.msb, "银行号 MSB")?;
        validate_midi_byte(initial_bank.lsb, "银行号 LSB")?;
        let list = self
            .lists
            .get(&list_id)
            .ok_or(ProgramListError::ListNotFound { list_id })?;
        if self.filter_policy.blocked_banks.contains(&initial_bank) {
            return Err(ProgramListError::BankBlockedByPolicy {
                list_id,
                bank: initial_bank,
            });
        }

        let active_program_index = list
            .entries
            .iter()
            .find(|entry| entry.bank == initial_bank && self.filter_policy.is_visible(entry))
            .map(|entry| entry.index);

        self.unit_names.insert(unit_id, unit_name);
        self.bindings.insert(
            unit_id,
            UnitProgramBinding {
                unit_id,
                list_id,
                active_bank: initial_bank,
                active_program_index,
                pending_bank: None,
            },
        );
        Ok(())
    }

    pub fn unbind_unit(&mut self, unit_id: i32) -> Result<UnitProgramBinding, ProgramListError> {
        self.unit_names.remove(&unit_id);
        self.bindings
            .remove(&unit_id)
            .ok_or(ProgramListError::UnitNotBound { unit_id })
    }

    pub fn set_filter_policy(&mut self, policy: HiddenFilterPolicy) {
        self.filter_policy = policy;
        let unit_ids: Vec<i32> = self.bindings.keys().copied().collect();
        for unit_id in unit_ids {
            if let Some(binding) = self.bindings.get_mut(&unit_id)
                && let Some(list) = self.lists.get(&binding.list_id)
            {
                let still_visible = binding.active_program_index.is_some_and(|idx| {
                    list.entries.iter().any(|entry| {
                        entry.index == idx
                            && entry.bank == binding.active_bank
                            && self.filter_policy.is_visible(entry)
                    })
                });
                if !still_visible {
                    binding.active_program_index = list
                        .entries
                        .iter()
                        .find(|entry| {
                            entry.bank == binding.active_bank
                                && self.filter_policy.is_visible(entry)
                        })
                        .map(|entry| entry.index);
                }
            }
        }
    }

    pub fn filter_policy(&self) -> &HiddenFilterPolicy {
        &self.filter_policy
    }

    pub fn active_binding(&self, unit_id: i32) -> Result<&UnitProgramBinding, ProgramListError> {
        self.bindings
            .get(&unit_id)
            .ok_or(ProgramListError::UnitNotBound { unit_id })
    }

    pub fn active_program(&self, unit_id: i32) -> Result<Option<&ProgramEntry>, ProgramListError> {
        let binding = self.active_binding(unit_id)?;
        let list = self
            .lists
            .get(&binding.list_id)
            .ok_or(ProgramListError::ListNotFound {
                list_id: binding.list_id,
            })?;
        Ok(binding
            .active_program_index
            .and_then(|idx| list.entries.iter().find(|entry| entry.index == idx)))
    }

    pub fn switch_bank(
        &mut self,
        req: BankSwitchRequest,
    ) -> Result<BankSwitchOutcome, ProgramListError> {
        validate_midi_byte(req.target_bank.msb, "银行号 MSB")?;
        validate_midi_byte(req.target_bank.lsb, "银行号 LSB")?;
        if let Some(program_number) = req.target_program {
            validate_midi_byte(program_number, "音色号")?;
        }

        let binding = self
            .bindings
            .get(&req.unit_id)
            .ok_or(ProgramListError::UnitNotBound {
                unit_id: req.unit_id,
            })?;
        if binding.list_id != req.list_id {
            return Err(ProgramListError::ListMismatch {
                unit_id: req.unit_id,
                expected: binding.list_id,
                actual: req.list_id,
            });
        }
        if self.filter_policy.blocked_banks.contains(&req.target_bank) {
            return Err(ProgramListError::BankBlockedByPolicy {
                list_id: req.list_id,
                bank: req.target_bank,
            });
        }

        let effective_bank = match req.mode {
            BankSwitchMode::FollowUnitRoot => self
                .bindings
                .get(&0)
                .map(|root| root.active_bank)
                .unwrap_or(req.target_bank),
            BankSwitchMode::Immediate | BankSwitchMode::DeferredOnProgramChange => req.target_bank,
        };

        if self.filter_policy.blocked_banks.contains(&effective_bank) {
            return Err(ProgramListError::BankBlockedByPolicy {
                list_id: req.list_id,
                bank: effective_bank,
            });
        }

        let previous_bank = binding.active_bank;
        if req.mode == BankSwitchMode::DeferredOnProgramChange {
            let seq = self.take_sequence();
            if let Some(mutable_binding) = self.bindings.get_mut(&req.unit_id) {
                mutable_binding.pending_bank = Some(PendingBankSelection {
                    unit_id: req.unit_id,
                    list_id: req.list_id,
                    bank: effective_bank,
                    sequence: seq,
                });
            }
            return Ok(BankSwitchOutcome::Deferred {
                unit_id: req.unit_id,
                list_id: req.list_id,
                queued_bank: effective_bank,
                sequence: seq,
            });
        }

        if previous_bank == effective_bank && req.target_program.is_none() {
            return Ok(BankSwitchOutcome::NoChange {
                unit_id: req.unit_id,
                list_id: req.list_id,
                bank: effective_bank,
            });
        }

        self.apply_bank_switch(
            req.unit_id,
            req.list_id,
            previous_bank,
            effective_bank,
            req.target_program,
            req.mode,
        )
    }

    pub fn flush_pending_bank(
        &mut self,
        unit_id: i32,
    ) -> Result<Option<BankSwitchOutcome>, ProgramListError> {
        let (list_id, previous_bank, pending) = {
            let binding = self.active_binding(unit_id)?;
            match binding.pending_bank {
                Some(sel) => (binding.list_id, binding.active_bank, sel),
                None => return Ok(None),
            }
        };
        let outcome = self.apply_bank_switch(
            unit_id,
            list_id,
            previous_bank,
            pending.bank,
            None,
            BankSwitchMode::DeferredOnProgramChange,
        )?;
        Ok(Some(outcome))
    }

    pub fn select_program(
        &mut self,
        unit_id: i32,
        program_number: u8,
    ) -> Result<ProgramEntry, ProgramListError> {
        validate_midi_byte(program_number, "音色号")?;
        let (list_id, active_bank, pending_bank) = {
            let binding = self.active_binding(unit_id)?;
            (
                binding.list_id,
                binding.active_bank,
                binding.pending_bank.map(|sel| sel.bank),
            )
        };
        let target_bank = pending_bank.unwrap_or(active_bank);
        if self.filter_policy.blocked_banks.contains(&target_bank) {
            return Err(ProgramListError::BankBlockedByPolicy {
                list_id,
                bank: target_bank,
            });
        }

        let list = self
            .lists
            .get(&list_id)
            .ok_or(ProgramListError::ListNotFound { list_id })?;
        let entry = list
            .entries
            .iter()
            .find(|item| item.bank == target_bank && item.program_number == program_number)
            .ok_or(ProgramListError::ProgramNotFound {
                list_id,
                bank: target_bank,
                program_number,
            })?;
        let visibility = self.filter_policy.classify(entry);
        if visibility != ProgramVisibility::Visible {
            return Err(ProgramListError::ProgramHidden {
                list_id,
                bank: target_bank,
                program_number,
                reason: visibility,
            });
        }

        let selected = entry.clone();
        let visible_count = list
            .entries
            .iter()
            .filter(|item| item.bank == target_bank && self.filter_policy.is_visible(item))
            .count();

        let seq = if pending_bank.is_some() {
            Some(self.take_sequence())
        } else {
            None
        };
        if let Some(binding) = self.bindings.get_mut(&unit_id) {
            binding.active_bank = target_bank;
            binding.active_program_index = Some(selected.index);
            binding.pending_bank = None;
        }
        if let Some(sequence) = seq {
            self.push_history(BankSwitchRecord {
                sequence,
                unit_id,
                list_id,
                previous_bank: active_bank,
                new_bank: target_bank,
                mode: BankSwitchMode::DeferredOnProgramChange,
                visible_count,
            });
        }

        Ok(selected)
    }

    pub fn visible_programs_for_bank(
        &self,
        unit_id: i32,
        bank: BankAddress,
    ) -> Result<FilteredProgramView, ProgramListError> {
        validate_midi_byte(bank.msb, "银行号 MSB")?;
        validate_midi_byte(bank.lsb, "银行号 LSB")?;
        let binding = self.active_binding(unit_id)?;
        let list = self
            .lists
            .get(&binding.list_id)
            .ok_or(ProgramListError::ListNotFound {
                list_id: binding.list_id,
            })?;

        let mut entries = Vec::new();
        let mut hidden_counts = BTreeMap::new();
        for entry in &list.entries {
            if entry.bank != bank {
                continue;
            }
            let visibility = self.filter_policy.classify(entry);
            if visibility == ProgramVisibility::Visible {
                entries.push(entry.clone());
            } else {
                *hidden_counts.entry(visibility).or_insert(0) += 1;
            }
        }
        entries.sort_by_key(|entry| (entry.program_number, entry.index));

        Ok(FilteredProgramView {
            list_id: list.id,
            list_name: list.name.clone(),
            bank,
            entries,
            hidden_counts,
        })
    }

    pub fn available_banks(&self, unit_id: i32) -> Result<BTreeSet<BankAddress>, ProgramListError> {
        let binding = self.active_binding(unit_id)?;
        let list = self
            .lists
            .get(&binding.list_id)
            .ok_or(ProgramListError::ListNotFound {
                list_id: binding.list_id,
            })?;
        let mut banks = BTreeSet::new();
        for entry in &list.entries {
            if self.filter_policy.is_visible(entry) {
                banks.insert(entry.bank);
            }
        }
        Ok(banks)
    }

    pub fn audit_hidden_summary(
        &self,
        list_id: i32,
    ) -> Result<BTreeMap<ProgramVisibility, usize>, ProgramListError> {
        let list = self
            .lists
            .get(&list_id)
            .ok_or(ProgramListError::ListNotFound { list_id })?;
        let mut summary = BTreeMap::new();
        for entry in &list.entries {
            let visibility = self.filter_policy.classify(entry);
            *summary.entry(visibility).or_insert(0) += 1;
        }
        Ok(summary)
    }

    pub fn history(&self) -> &[BankSwitchRecord] {
        &self.switch_history
    }

    fn apply_bank_switch(
        &mut self,
        unit_id: i32,
        list_id: i32,
        previous_bank: BankAddress,
        new_bank: BankAddress,
        target_program: Option<u8>,
        mode: BankSwitchMode,
    ) -> Result<BankSwitchOutcome, ProgramListError> {
        let list = self
            .lists
            .get(&list_id)
            .ok_or(ProgramListError::ListNotFound { list_id })?;

        let visible_entries: Vec<&ProgramEntry> = list
            .entries
            .iter()
            .filter(|entry| entry.bank == new_bank && self.filter_policy.is_visible(entry))
            .collect();

        let active_program = match target_program {
            Some(program_number) => {
                let candidate = list
                    .entries
                    .iter()
                    .find(|entry| entry.bank == new_bank && entry.program_number == program_number)
                    .ok_or(ProgramListError::ProgramNotFound {
                        list_id,
                        bank: new_bank,
                        program_number,
                    })?;
                let reason = self.filter_policy.classify(candidate);
                if reason != ProgramVisibility::Visible {
                    return Err(ProgramListError::ProgramHidden {
                        list_id,
                        bank: new_bank,
                        program_number,
                        reason,
                    });
                }
                Some(candidate.index)
            }
            None => visible_entries.first().map(|entry| entry.index),
        };

        let visible_count = visible_entries.len();
        let seq = self.take_sequence();
        if let Some(binding) = self.bindings.get_mut(&unit_id) {
            binding.active_bank = new_bank;
            binding.active_program_index = active_program;
            binding.pending_bank = None;
        }

        self.push_history(BankSwitchRecord {
            sequence: seq,
            unit_id,
            list_id,
            previous_bank,
            new_bank,
            mode,
            visible_count,
        });

        Ok(BankSwitchOutcome::Switched {
            unit_id,
            list_id,
            previous_bank,
            new_bank,
            active_program,
            visible_count,
        })
    }

    fn take_sequence(&mut self) -> u64 {
        let seq = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        seq
    }

    fn push_history(&mut self, record: BankSwitchRecord) {
        if self.switch_history.len() == self.max_history {
            self.switch_history.remove(0);
        }
        self.switch_history.push(record);
    }
}

#[cfg(test)]
mod tests;
