use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArticulationTag {
    Legato,
    Staccato,
    Spiccato,
    Marcato,
    Tenuto,
    Pizzicato,
    BartokPizzicato,
    Tremolo,
    Trill,
    Harmonics,
    Mute,
    ConSordino,
    SulPonticello,
    SulTasto,
    ColLegno,
    Accent,
    Sforzando,
    Natural,
    Custom(String),
}

impl ArticulationTag {
    pub fn canonical_name(&self) -> &str {
        match self {
            Self::Legato => "legato",
            Self::Staccato => "staccato",
            Self::Spiccato => "spiccato",
            Self::Marcato => "marcato",
            Self::Tenuto => "tenuto",
            Self::Pizzicato => "pizzicato",
            Self::BartokPizzicato => "bartok_pizzicato",
            Self::Tremolo => "tremolo",
            Self::Trill => "trill",
            Self::Harmonics => "harmonics",
            Self::Mute => "mute",
            Self::ConSordino => "con_sordino",
            Self::SulPonticello => "sul_ponticello",
            Self::SulTasto => "sul_tasto",
            Self::ColLegno => "col_legno",
            Self::Accent => "accent",
            Self::Sforzando => "sforzando",
            Self::Natural => "natural",
            Self::Custom(name) => name.as_str(),
        }
    }

    pub fn display_label(&self) -> &str {
        match self {
            Self::Legato => "连奏",
            Self::Staccato => "断奏",
            Self::Spiccato => "跳弓",
            Self::Marcato => "重音记号",
            Self::Tenuto => "保持音",
            Self::Pizzicato => "拨弦",
            Self::BartokPizzicato => "巴托克拨弦",
            Self::Tremolo => "震音",
            Self::Trill => "颤音",
            Self::Harmonics => "泛音",
            Self::Mute => "制音",
            Self::ConSordino => "加弱音器",
            Self::SulPonticello => "近琴马演奏",
            Self::SulTasto => "近指板演奏",
            Self::ColLegno => "木背击弦",
            Self::Accent => "强音",
            Self::Sforzando => "突强",
            Self::Natural => "自然演奏",
            Self::Custom(name) => name.as_str(),
        }
    }

    pub fn default_kind(&self) -> ArticulationKind {
        match self {
            Self::Legato
            | Self::Tremolo
            | Self::Trill
            | Self::Mute
            | Self::ConSordino
            | Self::SulPonticello
            | Self::SulTasto
            | Self::ColLegno
            | Self::Natural => ArticulationKind::Direction,
            Self::Staccato
            | Self::Spiccato
            | Self::Marcato
            | Self::Tenuto
            | Self::Pizzicato
            | Self::BartokPizzicato
            | Self::Harmonics
            | Self::Accent
            | Self::Sforzando
            | Self::Custom(_) => ArticulationKind::Attribute,
        }
    }

    pub fn is_valid(&self) -> bool {
        match self {
            Self::Custom(name) => !name.trim().is_empty(),
            _ => true,
        }
    }
}

impl fmt::Display for ArticulationTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.canonical_name())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArticulationKind {
    Attribute,
    Direction,
}

impl ArticulationKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Attribute => "属性型",
            Self::Direction => "方向型",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TriggerAction {
    Keyswitch {
        note: u8,
        velocity: u8,
        channel: Option<u8>,
        latch: bool,
    },
    ControlChange {
        cc: u8,
        value: u8,
        channel: Option<u8>,
    },
    ProgramChange {
        program: u8,
        bank_msb: Option<u8>,
        bank_lsb: Option<u8>,
        channel: Option<u8>,
    },
}

impl TriggerAction {
    pub fn signature(&self, default_channel: u8) -> TriggerSignature {
        match *self {
            Self::Keyswitch { note, channel, .. } => TriggerSignature::Keyswitch {
                channel: channel.unwrap_or(default_channel),
                note,
            },
            Self::ControlChange { cc, value, channel } => TriggerSignature::ControlChange {
                channel: channel.unwrap_or(default_channel),
                cc,
                value,
            },
            Self::ProgramChange {
                program,
                bank_msb,
                bank_lsb,
                channel,
            } => TriggerSignature::ProgramChange {
                channel: channel.unwrap_or(default_channel),
                bank_msb: bank_msb.unwrap_or(0),
                bank_lsb: bank_lsb.unwrap_or(0),
                program,
            },
        }
    }

    pub fn validate(&self, keyswitch_range: Option<(u8, u8)>) -> Result<(), SpecError> {
        match *self {
            Self::Keyswitch {
                note,
                velocity,
                channel,
                ..
            } => {
                if note > 127 {
                    return Err(SpecError::InvalidMidiValue {
                        field: "键位切换音高",
                        value: note,
                    });
                }
                if velocity == 0 || velocity > 127 {
                    return Err(SpecError::InvalidMidiValue {
                        field: "键位切换力度",
                        value: velocity,
                    });
                }
                if let Some(ch) = channel
                    && ch > 15
                {
                    return Err(SpecError::InvalidChannel(ch));
                }
                if let Some((low, high)) = keyswitch_range
                    && (note < low || note > high)
                {
                    return Err(SpecError::KeyswitchOutOfRange { note, low, high });
                }
                Ok(())
            }
            Self::ControlChange { cc, value, channel } => {
                if cc > 127 {
                    return Err(SpecError::InvalidMidiValue {
                        field: "控制器编号",
                        value: cc,
                    });
                }
                if value > 127 {
                    return Err(SpecError::InvalidMidiValue {
                        field: "控制器数值",
                        value: value,
                    });
                }
                if let Some(ch) = channel
                    && ch > 15
                {
                    return Err(SpecError::InvalidChannel(ch));
                }
                Ok(())
            }
            Self::ProgramChange {
                program,
                bank_msb,
                bank_lsb,
                channel,
            } => {
                if program > 127 {
                    return Err(SpecError::InvalidMidiValue {
                        field: "音色程序编号",
                        value: program,
                    });
                }
                if let Some(msb) = bank_msb
                    && msb > 127
                {
                    return Err(SpecError::InvalidMidiValue {
                        field: "音色库高位字节",
                        value: msb,
                    });
                }
                if let Some(lsb) = bank_lsb
                    && lsb > 127
                {
                    return Err(SpecError::InvalidMidiValue {
                        field: "音色库低位字节",
                        value: lsb,
                    });
                }
                if let Some(ch) = channel
                    && ch > 15
                {
                    return Err(SpecError::InvalidChannel(ch));
                }
                Ok(())
            }
        }
    }

    pub fn is_latching_keyswitch(&self) -> bool {
        matches!(self, Self::Keyswitch { latch: true, .. })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TriggerSignature {
    Keyswitch {
        channel: u8,
        note: u8,
    },
    ControlChange {
        channel: u8,
        cc: u8,
        value: u8,
    },
    ProgramChange {
        channel: u8,
        bank_msb: u8,
        bank_lsb: u8,
        program: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExclusionGroupSpec {
    pub group_id: String,
    pub label: String,
    pub kind: ArticulationKind,
    pub default_tag: Option<ArticulationTag>,
    pub allow_multiple_in_resolve: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticulationEntry {
    pub tag: ArticulationTag,
    pub display_name: String,
    pub kind: ArticulationKind,
    pub group_id: String,
    pub triggers: Vec<TriggerAction>,
    pub reset_actions: Vec<TriggerAction>,
    pub is_default: bool,
    pub priority: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticulationMapSpec {
    pub map_id: String,
    pub name: String,
    pub vendor: String,
    pub version: String,
    pub default_channel: u8,
    pub keyswitch_range: Option<(u8, u8)>,
    pub groups: BTreeMap<String, ExclusionGroupSpec>,
    pub entries: BTreeMap<ArticulationTag, ArticulationEntry>,
    pub global_reset_actions: Vec<TriggerAction>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConflictKind {
    DuplicateTriggerInEntry,
    TriggerCollisionAcrossTags,
    MissingGroupReference,
    GroupKindMismatch,
    MultipleDefaultsInGroup,
    EmptyTriggersForEntry,
    MissingResetRuleForDirection,
    KeyswitchOutOfRange,
    InvalidTriggerDefinition,
    DefaultTagMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictDetail {
    pub kind: ConflictKind,
    pub message: String,
    pub related_tags: Vec<ArticulationTag>,
    pub group_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationReport {
    pub conflicts: Vec<ConflictDetail>,
    pub forward_count: usize,
    pub reverse_index_count: usize,
}

impl ValidationReport {
    pub fn is_valid(&self) -> bool {
        self.conflicts.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecError {
    EmptyIdentifier(&'static str),
    InvalidChannel(u8),
    InvalidMidiValue {
        field: &'static str,
        value: u8,
    },
    InvalidKeyswitchRange {
        low: u8,
        high: u8,
    },
    KeyswitchOutOfRange {
        note: u8,
        low: u8,
        high: u8,
    },
    InvalidCustomTag,
    UnknownArticulation(String),
    UnknownGroup(String),
    AmbiguousTrigger(TriggerSignature),
    ValidationFailed(Vec<ConflictDetail>),
    MutualExclusionConflict {
        group_id: String,
        tags: Vec<ArticulationTag>,
    },
}

impl SpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyIdentifier(field) => format!("{field}不能为空"),
            Self::InvalidChannel(ch) => format!("无效的 MIDI 通道编号：{ch}（有效范围为 0 到 15）"),
            Self::InvalidMidiValue { field, value } => {
                format!("{field}取值越界：{value}（不符合标准 MIDI 范围）")
            }
            Self::InvalidKeyswitchRange { low, high } => {
                format!("键位切换音域范围无效：下限 {low}，上限 {high}")
            }
            Self::KeyswitchOutOfRange { note, low, high } => {
                format!("键位切换音高 {note} 超出声明音域 [{low}, {high}]")
            }
            Self::InvalidCustomTag => "自定义演奏法标签名称不能为空白字符".to_owned(),
            Self::UnknownArticulation(tag) => format!("未找到指定的演奏法标签：{tag}"),
            Self::UnknownGroup(group_id) => format!("未找到指定的互斥组：{group_id}"),
            Self::AmbiguousTrigger(_) => "触发动作在反向映射中对应多个演奏法标签".to_owned(),
            Self::ValidationFailed(items) => {
                format!("演奏法映射规范校验失败，共发现 {} 处冲突", items.len())
            }
            Self::MutualExclusionConflict { group_id, tags } => {
                let names: Vec<&str> = tags.iter().map(ArticulationTag::canonical_name).collect();
                format!(
                    "互斥组 {group_id} 内存在不可并存的演奏法请求：{}",
                    names.join("、")
                )
            }
        }
    }
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for SpecError {}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ActiveArticulationState {
    pub active_directions: BTreeMap<String, ArticulationTag>,
    pub active_attributes: BTreeMap<String, ArticulationTag>,
}

impl ActiveArticulationState {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn active_tags(&self) -> BTreeSet<ArticulationTag> {
        let mut out = BTreeSet::new();
        for tag in self.active_directions.values() {
            out.insert(tag.clone());
        }
        for tag in self.active_attributes.values() {
            out.insert(tag.clone());
        }
        out
    }

    pub fn is_empty(&self) -> bool {
        self.active_directions.is_empty() && self.active_attributes.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConflictPolicy {
    Reject,
    PreferHighestPriority,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolutionResult {
    pub next_state: ActiveArticulationState,
    pub pre_note_resets: Vec<TriggerAction>,
    pub emitted_triggers: Vec<TriggerAction>,
    pub post_note_resets: Vec<TriggerAction>,
    pub applied_tags: Vec<ArticulationTag>,
    pub superseded_tags: Vec<ArticulationTag>,
    pub discarded_conflicts: Vec<ArticulationTag>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResetScope {
    SingleTag(ArticulationTag),
    Group(String),
    AllActive,
    FullMap,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResetPlan {
    pub scope: ResetScope,
    pub actions: Vec<TriggerAction>,
    pub cleared_groups: Vec<String>,
    pub cleared_tags: Vec<ArticulationTag>,
    pub next_state: ActiveArticulationState,
}

impl ArticulationMapSpec {
    pub fn validate_header(&self) -> Result<(), SpecError> {
        if self.map_id.trim().is_empty() {
            return Err(SpecError::EmptyIdentifier("映射标识"));
        }
        if self.name.trim().is_empty() {
            return Err(SpecError::EmptyIdentifier("映射名称"));
        }
        if self.vendor.trim().is_empty() {
            return Err(SpecError::EmptyIdentifier("音色厂商名称"));
        }
        if self.version.trim().is_empty() {
            return Err(SpecError::EmptyIdentifier("映射版本号"));
        }
        if self.default_channel > 15 {
            return Err(SpecError::InvalidChannel(self.default_channel));
        }
        if let Some((low, high)) = self.keyswitch_range
            && (low > high || high > 127)
        {
            return Err(SpecError::InvalidKeyswitchRange { low, high });
        }
        for action in &self.global_reset_actions {
            action.validate(self.keyswitch_range)?;
        }
        Ok(())
    }

    pub fn build_reverse_index(&self) -> BTreeMap<TriggerSignature, Vec<ArticulationTag>> {
        let mut reverse: BTreeMap<TriggerSignature, Vec<ArticulationTag>> = BTreeMap::new();
        for (tag, entry) in &self.entries {
            for action in &entry.triggers {
                let sig = action.signature(self.default_channel);
                let bucket = reverse.entry(sig).or_default();
                if !bucket.contains(tag) {
                    bucket.push(tag.clone());
                }
            }
        }
        reverse
    }

    pub fn validate_bidirectional(&self) -> Result<ValidationReport, SpecError> {
        self.validate_header()?;

        let mut conflicts = Vec::new();
        let mut defaults_per_group: BTreeMap<String, Vec<ArticulationTag>> = BTreeMap::new();

        for (group_id, group) in &self.groups {
            if group_id.trim().is_empty() || group.group_id.trim().is_empty() {
                return Err(SpecError::EmptyIdentifier("互斥组标识"));
            }
            if group_id != &group.group_id {
                conflicts.push(ConflictDetail {
                    kind: ConflictKind::MissingGroupReference,
                    message: format!(
                        "互斥组键值 {group_id} 与结构内标识 {} 不一致",
                        group.group_id
                    ),
                    related_tags: Vec::new(),
                    group_id: Some(group_id.clone()),
                });
            }
            if let Some(default_tag) = &group.default_tag {
                match self.entries.get(default_tag) {
                    None => conflicts.push(ConflictDetail {
                        kind: ConflictKind::DefaultTagMismatch,
                        message: format!(
                            "互斥组 {group_id} 声明的默认演奏法 {} 未在映射表中定义",
                            default_tag.canonical_name()
                        ),
                        related_tags: vec![default_tag.clone()],
                        group_id: Some(group_id.clone()),
                    }),
                    Some(entry) if &entry.group_id != group_id || !entry.is_default => {
                        conflicts.push(ConflictDetail {
                            kind: ConflictKind::DefaultTagMismatch,
                            message: format!(
                                "互斥组 {group_id} 声明的默认演奏法 {} 未标记为该组默认项",
                                default_tag.canonical_name()
                            ),
                            related_tags: vec![default_tag.clone()],
                            group_id: Some(group_id.clone()),
                        });
                    }
                    Some(_) => {}
                }
            }
        }

        for (tag, entry) in &self.entries {
            if !tag.is_valid() {
                return Err(SpecError::InvalidCustomTag);
            }
            if &entry.tag != tag {
                conflicts.push(ConflictDetail {
                    kind: ConflictKind::InvalidTriggerDefinition,
                    message: format!(
                        "演奏法条目键 {} 与内部标签 {} 不一致",
                        tag.canonical_name(),
                        entry.tag.canonical_name()
                    ),
                    related_tags: vec![tag.clone(), entry.tag.clone()],
                    group_id: Some(entry.group_id.clone()),
                });
            }

            if entry.triggers.is_empty() && !entry.is_default {
                conflicts.push(ConflictDetail {
                    kind: ConflictKind::EmptyTriggersForEntry,
                    message: format!("非默认演奏法 {} 缺少触发动作定义", tag.canonical_name()),
                    related_tags: vec![tag.clone()],
                    group_id: Some(entry.group_id.clone()),
                });
            }

            if entry.kind == ArticulationKind::Direction
                && !entry.is_default
                && entry.reset_actions.is_empty()
                && self.global_reset_actions.is_empty()
            {
                let group_has_default = self
                    .groups
                    .get(&entry.group_id)
                    .and_then(|item| item.default_tag.as_ref())
                    .is_some();
                if !group_has_default {
                    conflicts.push(ConflictDetail {
                        kind: ConflictKind::MissingResetRuleForDirection,
                        message: format!(
                            "方向型演奏法 {} 缺少局部重置规则、全局重置规则或互斥组默认回退项",
                            tag.canonical_name()
                        ),
                        related_tags: vec![tag.clone()],
                        group_id: Some(entry.group_id.clone()),
                    });
                }
            }

            match self.groups.get(&entry.group_id) {
                None => conflicts.push(ConflictDetail {
                    kind: ConflictKind::MissingGroupReference,
                    message: format!(
                        "演奏法 {} 引用了不存在的互斥组 {}",
                        tag.canonical_name(),
                        entry.group_id
                    ),
                    related_tags: vec![tag.clone()],
                    group_id: Some(entry.group_id.clone()),
                }),
                Some(group) => {
                    if group.kind != entry.kind {
                        conflicts.push(ConflictDetail {
                            kind: ConflictKind::GroupKindMismatch,
                            message: format!(
                                "演奏法 {} 类型（{}）与互斥组 {} 类型（{}）不一致",
                                tag.canonical_name(),
                                entry.kind.label(),
                                group.group_id,
                                group.kind.label()
                            ),
                            related_tags: vec![tag.clone()],
                            group_id: Some(group.group_id.clone()),
                        });
                    }
                }
            }

            if entry.is_default {
                defaults_per_group
                    .entry(entry.group_id.clone())
                    .or_default()
                    .push(tag.clone());
            }

            let mut seen_in_entry: BTreeSet<TriggerSignature> = BTreeSet::new();
            for action in &entry.triggers {
                if let Err(err) = action.validate(self.keyswitch_range) {
                    let kind = match err {
                        SpecError::KeyswitchOutOfRange { .. } => ConflictKind::KeyswitchOutOfRange,
                        _ => ConflictKind::InvalidTriggerDefinition,
                    };
                    conflicts.push(ConflictDetail {
                        kind,
                        message: format!(
                            "演奏法 {} 触发动作非法：{}",
                            tag.canonical_name(),
                            err.message_zh()
                        ),
                        related_tags: vec![tag.clone()],
                        group_id: Some(entry.group_id.clone()),
                    });
                }
                let sig = action.signature(self.default_channel);
                if !seen_in_entry.insert(sig) {
                    conflicts.push(ConflictDetail {
                        kind: ConflictKind::DuplicateTriggerInEntry,
                        message: format!("演奏法 {} 内部存在重复触发动作", tag.canonical_name()),
                        related_tags: vec![tag.clone()],
                        group_id: Some(entry.group_id.clone()),
                    });
                }
            }

            for action in &entry.reset_actions {
                if let Err(err) = action.validate(self.keyswitch_range) {
                    conflicts.push(ConflictDetail {
                        kind: ConflictKind::InvalidTriggerDefinition,
                        message: format!(
                            "演奏法 {} 重置动作非法：{}",
                            tag.canonical_name(),
                            err.message_zh()
                        ),
                        related_tags: vec![tag.clone()],
                        group_id: Some(entry.group_id.clone()),
                    });
                }
            }
        }

        for (group_id, default_tags) in defaults_per_group {
            if default_tags.len() > 1 {
                conflicts.push(ConflictDetail {
                    kind: ConflictKind::MultipleDefaultsInGroup,
                    message: format!("互斥组 {group_id} 存在多个默认演奏法定义"),
                    related_tags: default_tags,
                    group_id: Some(group_id),
                });
            }
        }

        let reverse_index = self.build_reverse_index();
        for tags in reverse_index.values() {
            if tags.len() > 1 {
                let names: Vec<&str> = tags.iter().map(ArticulationTag::canonical_name).collect();
                conflicts.push(ConflictDetail {
                    kind: ConflictKind::TriggerCollisionAcrossTags,
                    message: format!(
                        "多个演奏法共用同一触发动作，产生反向映射冲突：{}",
                        names.join("、")
                    ),
                    related_tags: tags.clone(),
                    group_id: None,
                });
            }
        }

        let report = ValidationReport {
            conflicts,
            forward_count: self.entries.len(),
            reverse_index_count: reverse_index.len(),
        };

        if report.is_valid() {
            Ok(report)
        } else {
            Err(SpecError::ValidationFailed(report.conflicts))
        }
    }

    pub fn triggers_for(&self, tag: &ArticulationTag) -> Result<&[TriggerAction], SpecError> {
        self.entries
            .get(tag)
            .map(|entry| entry.triggers.as_slice())
            .ok_or_else(|| SpecError::UnknownArticulation(tag.canonical_name().to_owned()))
    }

    pub fn lookup_tags_by_trigger(&self, action: &TriggerAction) -> Vec<ArticulationTag> {
        let sig = action.signature(self.default_channel);
        self.build_reverse_index().remove(&sig).unwrap_or_default()
    }

    pub fn resolve_unique_tag_for_trigger(
        &self,
        action: &TriggerAction,
    ) -> Result<ArticulationTag, SpecError> {
        let sig = action.signature(self.default_channel);
        let mut matches = self.build_reverse_index().remove(&sig).unwrap_or_default();
        match matches.len() {
            0 => Err(SpecError::UnknownArticulation(
                "触发动作未匹配到演奏法".to_owned(),
            )),
            1 => Ok(matches.remove(0)),
            _ => Err(SpecError::AmbiguousTrigger(sig)),
        }
    }

    pub fn resolve_note_articulations(
        &self,
        current_state: &ActiveArticulationState,
        requested_tags: &[ArticulationTag],
        policy: ConflictPolicy,
    ) -> Result<ResolutionResult, SpecError> {
        let mut grouped_requests: BTreeMap<String, Vec<&ArticulationEntry>> = BTreeMap::new();
        let mut unique_seen: BTreeSet<ArticulationTag> = BTreeSet::new();

        for tag in requested_tags {
            let entry = self
                .entries
                .get(tag)
                .ok_or_else(|| SpecError::UnknownArticulation(tag.canonical_name().to_owned()))?;
            if unique_seen.insert(tag.clone()) {
                grouped_requests
                    .entry(entry.group_id.clone())
                    .or_default()
                    .push(entry);
            }
        }

        let mut next_state = current_state.clone();
        let mut pre_note_resets = Vec::new();
        let mut emitted_triggers = Vec::new();
        let mut post_note_resets = Vec::new();
        let mut applied_tags = Vec::new();
        let mut superseded_tags = Vec::new();
        let mut discarded_conflicts = Vec::new();

        for (group_id, mut entries) in grouped_requests {
            let group = self
                .groups
                .get(&group_id)
                .ok_or_else(|| SpecError::UnknownGroup(group_id.clone()))?;

            entries.sort_by(|left, right| {
                right
                    .priority
                    .cmp(&left.priority)
                    .then_with(|| left.tag.cmp(&right.tag))
            });

            let selected_entries: Vec<&ArticulationEntry> =
                if entries.len() > 1 && !group.allow_multiple_in_resolve {
                    match policy {
                        ConflictPolicy::Reject => {
                            let tags = entries.iter().map(|item| item.tag.clone()).collect();
                            return Err(SpecError::MutualExclusionConflict { group_id, tags });
                        }
                        ConflictPolicy::PreferHighestPriority => {
                            for dropped in entries.iter().skip(1) {
                                discarded_conflicts.push(dropped.tag.clone());
                            }
                            vec![entries[0]]
                        }
                    }
                } else {
                    entries
                };

            for entry in selected_entries {
                match group.kind {
                    ArticulationKind::Direction => {
                        if let Some(previous) = next_state.active_directions.get(&group_id)
                            && previous != &entry.tag
                        {
                            superseded_tags.push(previous.clone());
                            if let Some(prev_entry) = self.entries.get(previous) {
                                push_unique_actions(
                                    &mut pre_note_resets,
                                    &prev_entry.reset_actions,
                                );
                            }
                        }
                        next_state
                            .active_directions
                            .insert(group_id.clone(), entry.tag.clone());
                        push_unique_actions(&mut emitted_triggers, &entry.triggers);
                        applied_tags.push(entry.tag.clone());
                    }
                    ArticulationKind::Attribute => {
                        if let Some(previous) = next_state.active_attributes.get(&group_id)
                            && previous != &entry.tag
                        {
                            superseded_tags.push(previous.clone());
                        }
                        next_state
                            .active_attributes
                            .insert(group_id.clone(), entry.tag.clone());
                        push_unique_actions(&mut emitted_triggers, &entry.triggers);
                        if !entry.reset_actions.is_empty() {
                            push_unique_actions(&mut post_note_resets, &entry.reset_actions);
                        } else if let Some(default_tag) = &group.default_tag
                            && let Some(default_entry) = self.entries.get(default_tag)
                        {
                            push_unique_actions(&mut post_note_resets, &default_entry.triggers);
                        }
                        next_state.active_attributes.remove(&group_id);
                        applied_tags.push(entry.tag.clone());
                    }
                }
            }
        }

        Ok(ResolutionResult {
            next_state,
            pre_note_resets,
            emitted_triggers,
            post_note_resets,
            applied_tags,
            superseded_tags,
            discarded_conflicts,
        })
    }

    pub fn compute_reset_plan(
        &self,
        current_state: &ActiveArticulationState,
        scope: ResetScope,
    ) -> Result<ResetPlan, SpecError> {
        let mut next_state = current_state.clone();
        let mut actions = Vec::new();
        let mut cleared_groups = Vec::new();
        let mut cleared_tags = Vec::new();

        match &scope {
            ResetScope::SingleTag(target_tag) => {
                let entry = self.entries.get(target_tag).ok_or_else(|| {
                    SpecError::UnknownArticulation(target_tag.canonical_name().to_owned())
                })?;
                if next_state.active_directions.get(&entry.group_id) == Some(target_tag) {
                    next_state.active_directions.remove(&entry.group_id);
                    cleared_groups.push(entry.group_id.clone());
                    cleared_tags.push(target_tag.clone());
                    self.collect_reset_actions_for_entry(entry, &mut actions);
                } else if next_state.active_attributes.get(&entry.group_id) == Some(target_tag) {
                    next_state.active_attributes.remove(&entry.group_id);
                    cleared_groups.push(entry.group_id.clone());
                    cleared_tags.push(target_tag.clone());
                    self.collect_reset_actions_for_entry(entry, &mut actions);
                }
            }
            ResetScope::Group(group_id) => {
                if !self.groups.contains_key(group_id) {
                    return Err(SpecError::UnknownGroup(group_id.clone()));
                }
                if let Some(tag) = next_state.active_directions.remove(group_id) {
                    cleared_groups.push(group_id.clone());
                    cleared_tags.push(tag.clone());
                    if let Some(entry) = self.entries.get(&tag) {
                        self.collect_reset_actions_for_entry(entry, &mut actions);
                    }
                }
                if let Some(tag) = next_state.active_attributes.remove(group_id) {
                    if !cleared_groups.contains(group_id) {
                        cleared_groups.push(group_id.clone());
                    }
                    cleared_tags.push(tag.clone());
                    if let Some(entry) = self.entries.get(&tag) {
                        self.collect_reset_actions_for_entry(entry, &mut actions);
                    }
                }
            }
            ResetScope::AllActive => {
                let dir_items: Vec<(String, ArticulationTag)> = next_state
                    .active_directions
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                for (group_id, tag) in dir_items {
                    next_state.active_directions.remove(&group_id);
                    cleared_groups.push(group_id);
                    cleared_tags.push(tag.clone());
                    if let Some(entry) = self.entries.get(&tag) {
                        self.collect_reset_actions_for_entry(entry, &mut actions);
                    }
                }
                let attr_items: Vec<(String, ArticulationTag)> = next_state
                    .active_attributes
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                for (group_id, tag) in attr_items {
                    next_state.active_attributes.remove(&group_id);
                    if !cleared_groups.contains(&group_id) {
                        cleared_groups.push(group_id);
                    }
                    cleared_tags.push(tag.clone());
                    if let Some(entry) = self.entries.get(&tag) {
                        self.collect_reset_actions_for_entry(entry, &mut actions);
                    }
                }
            }
            ResetScope::FullMap => {
                let dir_items: Vec<(String, ArticulationTag)> = next_state
                    .active_directions
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                for (group_id, tag) in dir_items {
                    next_state.active_directions.remove(&group_id);
                    cleared_groups.push(group_id);
                    cleared_tags.push(tag);
                }
                let attr_items: Vec<(String, ArticulationTag)> = next_state
                    .active_attributes
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                for (group_id, tag) in attr_items {
                    next_state.active_attributes.remove(&group_id);
                    if !cleared_groups.contains(&group_id) {
                        cleared_groups.push(group_id);
                    }
                    cleared_tags.push(tag);
                }
                push_unique_actions(&mut actions, &self.global_reset_actions);
                for group in self.groups.values() {
                    if let Some(default_tag) = &group.default_tag
                        && let Some(default_entry) = self.entries.get(default_tag)
                    {
                        push_unique_actions(&mut actions, &default_entry.triggers);
                    }
                }
            }
        }

        Ok(ResetPlan {
            scope,
            actions,
            cleared_groups,
            cleared_tags,
            next_state,
        })
    }

    fn collect_reset_actions_for_entry(
        &self,
        entry: &ArticulationEntry,
        out: &mut Vec<TriggerAction>,
    ) {
        if !entry.reset_actions.is_empty() {
            push_unique_actions(out, &entry.reset_actions);
        } else if let Some(group) = self.groups.get(&entry.group_id)
            && let Some(default_tag) = &group.default_tag
            && let Some(default_entry) = self.entries.get(default_tag)
        {
            push_unique_actions(out, &default_entry.triggers);
        } else {
            push_unique_actions(out, &self.global_reset_actions);
        }
    }
}

fn push_unique_actions(target: &mut Vec<TriggerAction>, source: &[TriggerAction]) {
    for action in source {
        if !target.contains(action) {
            target.push(action.clone());
        }
    }
}

pub fn default_orchestral_strings_map() -> ArticulationMapSpec {
    let mut groups = BTreeMap::new();
    groups.insert(
        "technique_dir".to_owned(),
        ExclusionGroupSpec {
            group_id: "technique_dir".to_owned(),
            label: "持续奏法方向组".to_owned(),
            kind: ArticulationKind::Direction,
            default_tag: Some(ArticulationTag::Natural),
            allow_multiple_in_resolve: false,
        },
    );
    groups.insert(
        "mute_dir".to_owned(),
        ExclusionGroupSpec {
            group_id: "mute_dir".to_owned(),
            label: "弱音与音色方向组".to_owned(),
            kind: ArticulationKind::Direction,
            default_tag: None,
            allow_multiple_in_resolve: false,
        },
    );
    groups.insert(
        "note_attr".to_owned(),
        ExclusionGroupSpec {
            group_id: "note_attr".to_owned(),
            label: "单音属性互斥组".to_owned(),
            kind: ArticulationKind::Attribute,
            default_tag: None,
            allow_multiple_in_resolve: false,
        },
    );

    let mut entries = BTreeMap::new();
    entries.insert(
        ArticulationTag::Natural,
        ArticulationEntry {
            tag: ArticulationTag::Natural,
            display_name: "自然持续音".to_owned(),
            kind: ArticulationKind::Direction,
            group_id: "technique_dir".to_owned(),
            triggers: vec![TriggerAction::Keyswitch {
                note: 24,
                velocity: 100,
                channel: None,
                latch: true,
            }],
            reset_actions: Vec::new(),
            is_default: true,
            priority: 10,
        },
    );
    entries.insert(
        ArticulationTag::Legato,
        ArticulationEntry {
            tag: ArticulationTag::Legato,
            display_name: "连奏".to_owned(),
            kind: ArticulationKind::Direction,
            group_id: "technique_dir".to_owned(),
            triggers: vec![TriggerAction::Keyswitch {
                note: 25,
                velocity: 100,
                channel: None,
                latch: true,
            }],
            reset_actions: vec![TriggerAction::Keyswitch {
                note: 24,
                velocity: 100,
                channel: None,
                latch: true,
            }],
            is_default: false,
            priority: 30,
        },
    );
    entries.insert(
        ArticulationTag::Tremolo,
        ArticulationEntry {
            tag: ArticulationTag::Tremolo,
            display_name: "震音".to_owned(),
            kind: ArticulationKind::Direction,
            group_id: "technique_dir".to_owned(),
            triggers: vec![TriggerAction::Keyswitch {
                note: 26,
                velocity: 100,
                channel: None,
                latch: true,
            }],
            reset_actions: vec![TriggerAction::Keyswitch {
                note: 24,
                velocity: 100,
                channel: None,
                latch: true,
            }],
            is_default: false,
            priority: 25,
        },
    );
    entries.insert(
        ArticulationTag::Mute,
        ArticulationEntry {
            tag: ArticulationTag::Mute,
            display_name: "制音".to_owned(),
            kind: ArticulationKind::Direction,
            group_id: "mute_dir".to_owned(),
            triggers: vec![TriggerAction::ControlChange {
                cc: 22,
                value: 127,
                channel: None,
            }],
            reset_actions: vec![TriggerAction::ControlChange {
                cc: 22,
                value: 0,
                channel: None,
            }],
            is_default: false,
            priority: 20,
        },
    );
    entries.insert(
        ArticulationTag::ConSordino,
        ArticulationEntry {
            tag: ArticulationTag::ConSordino,
            display_name: "加弱音器".to_owned(),
            kind: ArticulationKind::Direction,
            group_id: "mute_dir".to_owned(),
            triggers: vec![TriggerAction::ControlChange {
                cc: 23,
                value: 127,
                channel: None,
            }],
            reset_actions: vec![TriggerAction::ControlChange {
                cc: 23,
                value: 0,
                channel: None,
            }],
            is_default: false,
            priority: 22,
        },
    );
    entries.insert(
        ArticulationTag::Staccato,
        ArticulationEntry {
            tag: ArticulationTag::Staccato,
            display_name: "断奏".to_owned(),
            kind: ArticulationKind::Attribute,
            group_id: "note_attr".to_owned(),
            triggers: vec![TriggerAction::Keyswitch {
                note: 27,
                velocity: 100,
                channel: None,
                latch: false,
            }],
            reset_actions: vec![TriggerAction::Keyswitch {
                note: 24,
                velocity: 100,
                channel: None,
                latch: true,
            }],
            is_default: false,
            priority: 40,
        },
    );
    entries.insert(
        ArticulationTag::Pizzicato,
        ArticulationEntry {
            tag: ArticulationTag::Pizzicato,
            display_name: "拨弦".to_owned(),
            kind: ArticulationKind::Attribute,
            group_id: "note_attr".to_owned(),
            triggers: vec![TriggerAction::ProgramChange {
                program: 45,
                bank_msb: Some(0),
                bank_lsb: Some(0),
                channel: None,
            }],
            reset_actions: vec![TriggerAction::ProgramChange {
                program: 40,
                bank_msb: Some(0),
                bank_lsb: Some(0),
                channel: None,
            }],
            is_default: false,
            priority: 50,
        },
    );

    ArticulationMapSpec {
        map_id: "orchestral-strings-v1".to_owned(),
        name: "交响弦乐标准演奏法映射".to_owned(),
        vendor: "Unbound Strings".to_owned(),
        version: "1.0.0".to_owned(),
        default_channel: 0,
        keyswitch_range: Some((12, 36)),
        groups,
        entries,
        global_reset_actions: vec![
            TriggerAction::ControlChange {
                cc: 22,
                value: 0,
                channel: None,
            },
            TriggerAction::ControlChange {
                cc: 23,
                value: 0,
                channel: None,
            },
            TriggerAction::ControlChange {
                cc: 121,
                value: 0,
                channel: None,
            },
        ],
    }
}

#[cfg(test)]
mod tests;
