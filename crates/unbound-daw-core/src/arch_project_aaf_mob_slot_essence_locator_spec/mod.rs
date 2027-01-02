use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

fn default_max_chain_depth() -> usize {
    16
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct MobId(String);

impl MobId {
    pub fn parse(raw: &str) -> Result<Self, AafLocatorError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(AafLocatorError::EmptyMobId);
        }
        let valid = trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b':' | b'.' | b'-' | b'_'));
        if !valid {
            return Err(AafLocatorError::InvalidMobIdChars {
                mob_id: trimmed.to_string(),
            });
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for MobId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum MobKind {
    CompositionMob,
    MasterMob,
    SourceMob,
}

impl MobKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::CompositionMob => "合成对象（CompositionMob）",
            Self::MasterMob => "主对象（MasterMob）",
            Self::SourceMob => "源对象（SourceMob）",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum SlotKind {
    Sound,
    Picture,
    Timecode,
    Data,
}

impl SlotKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sound => "音频",
            Self::Picture => "视频",
            Self::Timecode => "时间码",
            Self::Data => "数据",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum PathPlatform {
    Windows,
    Posix,
    Unc,
    FileUri,
}

impl PathPlatform {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::Posix => "POSIX",
            Self::Unc => "UNC",
            Self::FileUri => "file:///",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceClipRef {
    pub slot_id: u32,
    pub slot_kind: SlotKind,
    pub slot_name: String,
    pub source_mob_id: MobId,
    pub source_mob_slot_id: u32,
    pub start_time_frames: u64,
    pub length_frames: u64,
    pub edit_rate_num: u32,
    pub edit_rate_den: u32,
}

impl SourceClipRef {
    pub fn validate(&self, owner_mob_id: &MobId) -> Result<(), AafLocatorError> {
        if self.edit_rate_num == 0 || self.edit_rate_den == 0 {
            return Err(AafLocatorError::InvalidEditRate {
                mob_id: owner_mob_id.0.clone(),
                slot_id: self.slot_id,
            });
        }
        if self.length_frames == 0 {
            return Err(AafLocatorError::ZeroSlotLength {
                mob_id: owner_mob_id.0.clone(),
                slot_id: self.slot_id,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EssenceDataRecord {
    pub mob_id: MobId,
    pub byte_length: u64,
    pub format_tag: String,
    pub sample_rate_hz: Option<u32>,
    pub channels: Option<u16>,
    pub checksum_hex: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NetworkLocator {
    pub raw_url: String,
    pub label: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AafMob {
    pub mob_id: MobId,
    pub name: String,
    pub kind: MobKind,
    pub slots: BTreeMap<u32, SourceClipRef>,
    pub locators: Vec<NetworkLocator>,
    pub has_embedded_essence: bool,
}

impl AafMob {
    pub fn new(mob_id: MobId, name: impl Into<String>, kind: MobKind) -> Self {
        Self {
            mob_id,
            name: name.into(),
            kind,
            slots: BTreeMap::new(),
            locators: Vec::new(),
            has_embedded_essence: false,
        }
    }

    pub fn add_slot(&mut self, clip: SourceClipRef) -> Result<(), AafLocatorError> {
        clip.validate(&self.mob_id)?;
        if self.slots.contains_key(&clip.slot_id) {
            return Err(AafLocatorError::DuplicateSlotId {
                mob_id: self.mob_id.0.clone(),
                slot_id: clip.slot_id,
            });
        }
        self.slots.insert(clip.slot_id, clip);
        Ok(())
    }

    pub fn add_locator(&mut self, raw_url: impl Into<String>, label: Option<String>) {
        self.locators.push(NetworkLocator {
            raw_url: raw_url.into(),
            label,
        });
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PathRemapRule {
    pub from_prefix: String,
    pub to_prefix: String,
    pub target_platform: PathPlatform,
    pub case_insensitive_match: bool,
}

impl PathRemapRule {
    pub fn new(
        from_prefix: impl Into<String>,
        to_prefix: impl Into<String>,
        target_platform: PathPlatform,
        case_insensitive_match: bool,
    ) -> Result<Self, AafLocatorError> {
        let from_raw = from_prefix.into();
        let to_raw = to_prefix.into();
        let normalized_from = parse_and_normalize_locator(&from_raw)?;
        let normalized_to = parse_and_normalize_locator(&to_raw)?;
        if normalized_from.normalized.is_empty() || normalized_to.normalized.is_empty() {
            return Err(AafLocatorError::EmptyRemapPrefix);
        }
        Ok(Self {
            from_prefix: normalized_from.normalized,
            to_prefix: normalized_to.normalized,
            target_platform,
            case_insensitive_match,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedLocator {
    pub platform: PathPlatform,
    pub normalized: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RemappedPath {
    pub source_platform: PathPlatform,
    pub target_platform: PathPlatform,
    pub normalized_source: String,
    pub formatted_output: String,
    pub normalized_target: String,
    pub matched_rule_index: Option<usize>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ResolvedEssenceLocation {
    Embedded {
        mob_id: MobId,
        byte_length: u64,
        format_tag: String,
    },
    External {
        raw_url: String,
        normalized_source: String,
        remapped_path: String,
        normalized_target: String,
        matched_rule_index: Option<usize>,
        source_platform: PathPlatform,
        target_platform: PathPlatform,
        exists: bool,
    },
    Missing {
        reason: String,
        raw_url: Option<String>,
        remapped_path: Option<String>,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResolvedSlotChain {
    pub composition_mob_id: MobId,
    pub composition_slot_id: u32,
    pub slot_kind: SlotKind,
    pub slot_name: String,
    pub chain: Vec<MobId>,
    pub terminal_source_mob_id: MobId,
    pub location: ResolvedEssenceLocation,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MissingMediaEntry {
    pub composition_mob_id: MobId,
    pub composition_slot_id: u32,
    pub terminal_source_mob_id: MobId,
    pub reason: String,
    pub raw_url: Option<String>,
    pub remapped_path: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AafResolutionReport {
    pub composition_mob_id: MobId,
    pub resolved_slots: Vec<ResolvedSlotChain>,
    pub embedded_count: usize,
    pub external_found_count: usize,
    pub external_remapped_count: usize,
    pub missing_entries: Vec<MissingMediaEntry>,
    pub referenced_source_mobs: BTreeSet<MobId>,
    pub summary_text: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AafProjectGraph {
    pub mobs: BTreeMap<MobId, AafMob>,
    pub embedded_essence: BTreeMap<MobId, EssenceDataRecord>,
    pub available_external_paths: BTreeSet<String>,
}

impl Default for AafProjectGraph {
    fn default() -> Self {
        Self::new()
    }
}

impl AafProjectGraph {
    pub fn new() -> Self {
        Self {
            mobs: BTreeMap::new(),
            embedded_essence: BTreeMap::new(),
            available_external_paths: BTreeSet::new(),
        }
    }

    pub fn insert_mob(&mut self, mob: AafMob) -> Result<(), AafLocatorError> {
        if self.mobs.contains_key(&mob.mob_id) {
            return Err(AafLocatorError::DuplicateMobId {
                mob_id: mob.mob_id.0,
            });
        }
        self.mobs.insert(mob.mob_id.clone(), mob);
        Ok(())
    }

    pub fn register_embedded_essence(&mut self, record: EssenceDataRecord) {
        self.embedded_essence.insert(record.mob_id.clone(), record);
    }

    pub fn register_available_path(&mut self, raw_path: &str) -> Result<(), AafLocatorError> {
        let parsed = parse_and_normalize_locator(raw_path)?;
        self.available_external_paths.insert(parsed.normalized);
        Ok(())
    }

    pub fn resolve_composition(
        &self,
        composition_mob_id: &MobId,
        remap_rules: &[PathRemapRule],
    ) -> Result<AafResolutionReport, AafLocatorError> {
        self.resolve_composition_with_depth(
            composition_mob_id,
            remap_rules,
            default_max_chain_depth(),
        )
    }

    pub fn resolve_composition_with_depth(
        &self,
        composition_mob_id: &MobId,
        remap_rules: &[PathRemapRule],
        max_chain_depth: usize,
    ) -> Result<AafResolutionReport, AafLocatorError> {
        let comp = self.mobs.get(composition_mob_id).ok_or_else(|| {
            AafLocatorError::CompositionMobNotFound {
                mob_id: composition_mob_id.0.clone(),
            }
        })?;
        if comp.kind != MobKind::CompositionMob {
            return Err(AafLocatorError::UnexpectedMobKind {
                mob_id: composition_mob_id.0.clone(),
                expected: MobKind::CompositionMob,
                actual: comp.kind,
            });
        }

        let mut resolved_slots = Vec::new();
        let mut missing_entries = Vec::new();
        let mut referenced_source_mobs = BTreeSet::new();
        let mut embedded_count = 0usize;
        let mut external_found_count = 0usize;
        let mut external_remapped_count = 0usize;

        for (slot_id, clip) in &comp.slots {
            let (chain, terminal_mob_id) =
                self.trace_reference_chain(composition_mob_id, *slot_id, clip, max_chain_depth)?;
            referenced_source_mobs.insert(terminal_mob_id.clone());

            let terminal_mob = self.mobs.get(&terminal_mob_id).ok_or_else(|| {
                AafLocatorError::DanglingMobReference {
                    from_mob_id: composition_mob_id.0.clone(),
                    slot_id: *slot_id,
                    target_mob_id: terminal_mob_id.0.clone(),
                }
            })?;

            let location = self.resolve_terminal_essence(terminal_mob, remap_rules)?;
            match &location {
                ResolvedEssenceLocation::Embedded { .. } => {
                    embedded_count += 1;
                }
                ResolvedEssenceLocation::External {
                    matched_rule_index,
                    exists,
                    ..
                } => {
                    if matched_rule_index.is_some() {
                        external_remapped_count += 1;
                    }
                    if *exists {
                        external_found_count += 1;
                    }
                }
                ResolvedEssenceLocation::Missing {
                    reason,
                    raw_url,
                    remapped_path,
                } => {
                    missing_entries.push(MissingMediaEntry {
                        composition_mob_id: composition_mob_id.clone(),
                        composition_slot_id: *slot_id,
                        terminal_source_mob_id: terminal_mob_id.clone(),
                        reason: reason.clone(),
                        raw_url: raw_url.clone(),
                        remapped_path: remapped_path.clone(),
                    });
                }
            }

            resolved_slots.push(ResolvedSlotChain {
                composition_mob_id: composition_mob_id.clone(),
                composition_slot_id: *slot_id,
                slot_kind: clip.slot_kind,
                slot_name: clip.slot_name.clone(),
                chain,
                terminal_source_mob_id: terminal_mob_id,
                location,
            });
        }

        let summary_text = format!(
            "合成 {} 共解析 {} 个槽位：内嵌 {}，外部命中 {}（已重映射 {}），缺失 {}，引用源对象 {} 个。",
            composition_mob_id,
            resolved_slots.len(),
            embedded_count,
            external_found_count,
            external_remapped_count,
            missing_entries.len(),
            referenced_source_mobs.len()
        );

        Ok(AafResolutionReport {
            composition_mob_id: composition_mob_id.clone(),
            resolved_slots,
            embedded_count,
            external_found_count,
            external_remapped_count,
            missing_entries,
            referenced_source_mobs,
            summary_text,
        })
    }

    fn trace_reference_chain(
        &self,
        start_mob_id: &MobId,
        start_slot_id: u32,
        initial_clip: &SourceClipRef,
        max_chain_depth: usize,
    ) -> Result<(Vec<MobId>, MobId), AafLocatorError> {
        let mut chain = Vec::new();
        let mut visited_index = BTreeMap::new();
        visited_index.insert(start_mob_id.clone(), 0usize);
        chain.push(start_mob_id.clone());

        let mut current_from_id = start_mob_id.clone();
        let mut current_from_slot = start_slot_id;
        let mut next_target_id = initial_clip.source_mob_id.clone();
        let mut next_target_slot = initial_clip.source_mob_slot_id;

        loop {
            if let Some(&cycle_start) = visited_index.get(&next_target_id) {
                let mut cycle: Vec<String> =
                    chain[cycle_start..].iter().map(|id| id.0.clone()).collect();
                cycle.push(next_target_id.0.clone());
                return Err(AafLocatorError::ReferenceCycleDetected { cycle });
            }
            if chain.len() > max_chain_depth {
                return Err(AafLocatorError::ChainDepthExceeded {
                    start_mob_id: start_mob_id.0.clone(),
                    max_depth: max_chain_depth,
                });
            }

            let target_mob = self.mobs.get(&next_target_id).ok_or_else(|| {
                AafLocatorError::DanglingMobReference {
                    from_mob_id: current_from_id.0.clone(),
                    slot_id: current_from_slot,
                    target_mob_id: next_target_id.0.clone(),
                }
            })?;

            visited_index.insert(next_target_id.clone(), chain.len());
            chain.push(next_target_id.clone());

            match target_mob.kind {
                MobKind::SourceMob => {
                    if let Some(next_clip) = target_mob.slots.get(&next_target_slot) {
                        current_from_id = next_target_id;
                        current_from_slot = next_target_slot;
                        next_target_id = next_clip.source_mob_id.clone();
                        next_target_slot = next_clip.source_mob_slot_id;
                        continue;
                    }
                    return Ok((chain, next_target_id));
                }
                MobKind::MasterMob | MobKind::CompositionMob => {
                    let next_clip = target_mob.slots.get(&next_target_slot).ok_or_else(|| {
                        AafLocatorError::MissingSourceSlot {
                            from_mob_id: current_from_id.0.clone(),
                            from_slot_id: current_from_slot,
                            target_mob_id: next_target_id.0.clone(),
                            target_slot_id: next_target_slot,
                        }
                    })?;
                    current_from_id = next_target_id;
                    current_from_slot = next_target_slot;
                    next_target_id = next_clip.source_mob_id.clone();
                    next_target_slot = next_clip.source_mob_slot_id;
                }
            }
        }
    }

    fn resolve_terminal_essence(
        &self,
        terminal_mob: &AafMob,
        remap_rules: &[PathRemapRule],
    ) -> Result<ResolvedEssenceLocation, AafLocatorError> {
        if terminal_mob.has_embedded_essence {
            let record = self
                .embedded_essence
                .get(&terminal_mob.mob_id)
                .ok_or_else(|| AafLocatorError::EmbeddedEssenceMissingData {
                    mob_id: terminal_mob.mob_id.0.clone(),
                })?;
            return Ok(ResolvedEssenceLocation::Embedded {
                mob_id: record.mob_id.clone(),
                byte_length: record.byte_length,
                format_tag: record.format_tag.clone(),
            });
        }

        if terminal_mob.locators.is_empty() {
            return Ok(ResolvedEssenceLocation::Missing {
                reason: "源对象既无内嵌 EssenceData，也未声明任何 NetworkLocator".to_string(),
                raw_url: None,
                remapped_path: None,
            });
        }

        let mut first_candidate: Option<(String, String)> = None;
        for locator in &terminal_mob.locators {
            let remapped = remap_locator_path(&locator.raw_url, remap_rules)?;
            let exists = self
                .available_external_paths
                .contains(&remapped.normalized_target)
                || self
                    .available_external_paths
                    .contains(&remapped.normalized_source);
            if exists {
                return Ok(ResolvedEssenceLocation::External {
                    raw_url: locator.raw_url.clone(),
                    normalized_source: remapped.normalized_source,
                    remapped_path: remapped.formatted_output,
                    normalized_target: remapped.normalized_target,
                    matched_rule_index: remapped.matched_rule_index,
                    source_platform: remapped.source_platform,
                    target_platform: remapped.target_platform,
                    exists: true,
                });
            }
            if first_candidate.is_none() {
                first_candidate = Some((locator.raw_url.clone(), remapped.formatted_output));
            }
        }

        let (raw_url, remapped_path) = match first_candidate {
            Some((r, p)) => (Some(r), Some(p)),
            None => (None, None),
        };
        Ok(ResolvedEssenceLocation::Missing {
            reason: "所有外部定位路径在目标媒体索引中均未找到".to_string(),
            raw_url,
            remapped_path,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AafLocatorError {
    EmptyMobId,
    InvalidMobIdChars {
        mob_id: String,
    },
    DuplicateMobId {
        mob_id: String,
    },
    DuplicateSlotId {
        mob_id: String,
        slot_id: u32,
    },
    InvalidEditRate {
        mob_id: String,
        slot_id: u32,
    },
    ZeroSlotLength {
        mob_id: String,
        slot_id: u32,
    },
    CompositionMobNotFound {
        mob_id: String,
    },
    UnexpectedMobKind {
        mob_id: String,
        expected: MobKind,
        actual: MobKind,
    },
    DanglingMobReference {
        from_mob_id: String,
        slot_id: u32,
        target_mob_id: String,
    },
    ReferenceCycleDetected {
        cycle: Vec<String>,
    },
    MissingSourceSlot {
        from_mob_id: String,
        from_slot_id: u32,
        target_mob_id: String,
        target_slot_id: u32,
    },
    EmbeddedEssenceMissingData {
        mob_id: String,
    },
    InvalidLocatorUrl {
        raw_url: String,
        detail: String,
    },
    EmptyRemapPrefix,
    ChainDepthExceeded {
        start_mob_id: String,
        max_depth: usize,
    },
}

impl fmt::Display for AafLocatorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyMobId => write!(f, "MobID 不能为空"),
            Self::InvalidMobIdChars { mob_id } => {
                write!(f, "MobID 包含非法字符：{}", mob_id)
            }
            Self::DuplicateMobId { mob_id } => {
                write!(f, "检测到重复的 MobID：{}", mob_id)
            }
            Self::DuplicateSlotId { mob_id, slot_id } => {
                write!(f, "对象 {} 中存在重复槽位编号：{}", mob_id, slot_id)
            }
            Self::InvalidEditRate { mob_id, slot_id } => {
                write!(
                    f,
                    "对象 {} 的槽位 {} 编辑速率分子或分母为零",
                    mob_id, slot_id
                )
            }
            Self::ZeroSlotLength { mob_id, slot_id } => {
                write!(f, "对象 {} 的槽位 {} 长度不能为零", mob_id, slot_id)
            }
            Self::CompositionMobNotFound { mob_id } => {
                write!(f, "未找到指定的合成对象：{}", mob_id)
            }
            Self::UnexpectedMobKind {
                mob_id,
                expected,
                actual,
            } => write!(
                f,
                "对象 {} 类型不匹配：期望{}，实际为{}",
                mob_id,
                expected.label_zh(),
                actual.label_zh()
            ),
            Self::DanglingMobReference {
                from_mob_id,
                slot_id,
                target_mob_id,
            } => write!(
                f,
                "对象 {} 的槽位 {} 存在悬空引用，目标 MobID 不存在：{}",
                from_mob_id, slot_id, target_mob_id
            ),
            Self::ReferenceCycleDetected { cycle } => {
                write!(f, "检测到引用环路：{}", cycle.join(" -> "))
            }
            Self::MissingSourceSlot {
                from_mob_id,
                from_slot_id,
                target_mob_id,
                target_slot_id,
            } => write!(
                f,
                "对象 {} 的槽位 {} 引用了目标对象 {} 中不存在的槽位 {}",
                from_mob_id, from_slot_id, target_mob_id, target_slot_id
            ),
            Self::EmbeddedEssenceMissingData { mob_id } => {
                write!(
                    f,
                    "源对象 {} 标记为内嵌媒体，但未登记对应的 EssenceData 记录",
                    mob_id
                )
            }
            Self::InvalidLocatorUrl { raw_url, detail } => {
                write!(f, "无效的定位器路径（{}）：{}", raw_url, detail)
            }
            Self::EmptyRemapPrefix => write!(f, "跨平台路径重映射前缀不能为空"),
            Self::ChainDepthExceeded {
                start_mob_id,
                max_depth,
            } => write!(
                f,
                "从对象 {} 出发的引用链超过最大允许深度 {}",
                start_mob_id, max_depth
            ),
        }
    }
}

impl Error for AafLocatorError {}

pub fn parse_and_normalize_locator(raw: &str) -> Result<ParsedLocator, AafLocatorError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AafLocatorError::InvalidLocatorUrl {
            raw_url: raw.to_string(),
            detail: "路径为空".to_string(),
        });
    }

    if let Some(rest) = strip_prefix_ignore_ascii_case(trimmed, "file://") {
        let decoded = percent_decode(rest, raw)?;
        let (platform, body) = if let Some(after_slash) = decoded.strip_prefix('/') {
            if is_windows_drive_path(after_slash) {
                (PathPlatform::FileUri, after_slash.to_string())
            } else {
                (PathPlatform::FileUri, format!("/{}", after_slash))
            }
        } else if let Some(after_localhost) = strip_prefix_ignore_ascii_case(&decoded, "localhost/")
        {
            if is_windows_drive_path(after_localhost) {
                (PathPlatform::FileUri, after_localhost.to_string())
            } else {
                (PathPlatform::FileUri, format!("/{}", after_localhost))
            }
        } else {
            (PathPlatform::FileUri, format!("//{}", decoded))
        };
        let normalized = normalize_path_slashes(&body);
        return Ok(ParsedLocator {
            platform,
            normalized,
        });
    }

    if trimmed.starts_with("\\\\") || trimmed.starts_with("//") {
        let normalized = normalize_path_slashes(trimmed);
        return Ok(ParsedLocator {
            platform: PathPlatform::Unc,
            normalized,
        });
    }

    if is_windows_drive_path(trimmed) {
        let normalized = normalize_path_slashes(trimmed);
        return Ok(ParsedLocator {
            platform: PathPlatform::Windows,
            normalized,
        });
    }

    if trimmed.starts_with('/') {
        let normalized = normalize_path_slashes(trimmed);
        return Ok(ParsedLocator {
            platform: PathPlatform::Posix,
            normalized,
        });
    }

    Err(AafLocatorError::InvalidLocatorUrl {
        raw_url: raw.to_string(),
        detail: "仅支持 file:///、UNC（\\\\server\\share）、Windows 盘符或 POSIX 绝对路径"
            .to_string(),
    })
}

pub fn remap_locator_path(
    raw: &str,
    rules: &[PathRemapRule],
) -> Result<RemappedPath, AafLocatorError> {
    let parsed = parse_and_normalize_locator(raw)?;

    let mut best_match: Option<(usize, usize, String)> = None;
    for (idx, rule) in rules.iter().enumerate() {
        if let Some(suffix) = match_prefix_boundary(
            &parsed.normalized,
            &rule.from_prefix,
            rule.case_insensitive_match,
        ) {
            let prefix_len = rule.from_prefix.len();
            let replace = match &best_match {
                None => true,
                Some((_, best_len, _)) => prefix_len > *best_len,
            };
            if replace {
                let joined = join_normalized_prefix(&rule.to_prefix, suffix);
                best_match = Some((idx, prefix_len, joined));
            }
        }
    }

    match best_match {
        Some((rule_idx, _, normalized_target)) => {
            let target_platform = rules[rule_idx].target_platform;
            let formatted_output = format_path_for_platform(&normalized_target, target_platform);
            Ok(RemappedPath {
                source_platform: parsed.platform,
                target_platform,
                normalized_source: parsed.normalized,
                formatted_output,
                normalized_target,
                matched_rule_index: Some(rule_idx),
            })
        }
        None => {
            let formatted_output = format_path_for_platform(&parsed.normalized, parsed.platform);
            Ok(RemappedPath {
                source_platform: parsed.platform,
                target_platform: parsed.platform,
                normalized_source: parsed.normalized.clone(),
                formatted_output,
                normalized_target: parsed.normalized,
                matched_rule_index: None,
            })
        }
    }
}

pub fn format_path_for_platform(normalized: &str, platform: PathPlatform) -> String {
    match platform {
        PathPlatform::Posix => normalized.to_string(),
        PathPlatform::Windows => normalized.replace('/', "\\"),
        PathPlatform::Unc => {
            if let Some(rest) = normalized.strip_prefix("//") {
                format!("\\\\{}", rest.replace('/', "\\"))
            } else {
                format!(
                    "\\\\{}",
                    normalized.trim_start_matches('/').replace('/', "\\")
                )
            }
        }
        PathPlatform::FileUri => {
            if let Some(rest) = normalized.strip_prefix("//") {
                format!("file://{}", percent_encode_path(rest))
            } else if normalized.starts_with('/') {
                format!("file://{}", percent_encode_path(normalized))
            } else {
                format!("file:///{}", percent_encode_path(normalized))
            }
        }
    }
}

fn strip_prefix_ignore_ascii_case<'a>(input: &'a str, prefix: &str) -> Option<&'a str> {
    if input.len() < prefix.len() {
        return None;
    }
    let head = input.get(..prefix.len())?;
    if head.eq_ignore_ascii_case(prefix) {
        input.get(prefix.len()..)
    } else {
        None
    }
}

fn is_windows_drive_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
}

fn percent_decode(input: &str, raw_url: &str) -> Result<String, AafLocatorError> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(AafLocatorError::InvalidLocatorUrl {
                    raw_url: raw_url.to_string(),
                    detail: "百分号转义序列不完整".to_string(),
                });
            }
            let hi =
                from_hex_digit(bytes[i + 1]).ok_or_else(|| AafLocatorError::InvalidLocatorUrl {
                    raw_url: raw_url.to_string(),
                    detail: "百分号转义序列包含非法十六进制字符".to_string(),
                })?;
            let lo =
                from_hex_digit(bytes[i + 2]).ok_or_else(|| AafLocatorError::InvalidLocatorUrl {
                    raw_url: raw_url.to_string(),
                    detail: "百分号转义序列包含非法十六进制字符".to_string(),
                })?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| AafLocatorError::InvalidLocatorUrl {
        raw_url: raw_url.to_string(),
        detail: "百分号解码后不是有效的 UTF-8 文本".to_string(),
    })
}

fn from_hex_digit(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn percent_encode_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'/' | b':' | b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(to_upper_hex((b >> 4) & 0x0f));
            out.push(to_upper_hex(b & 0x0f));
        }
    }
    out
}

fn to_upper_hex(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'A' + (nibble - 10)) as char,
        _ => '0',
    }
}

fn normalize_path_slashes(raw: &str) -> String {
    let slash_fixed = raw.replace('\\', "/");
    let (prefix, body) = if let Some(rest) = slash_fixed.strip_prefix("//") {
        ("//", rest)
    } else if let Some(rest) = slash_fixed.strip_prefix('/') {
        ("/", rest)
    } else {
        ("", slash_fixed.as_str())
    };

    let mut stack: Vec<&str> = Vec::new();
    let is_drive_root = is_windows_drive_path(&slash_fixed);
    for (idx, seg) in body.split('/').enumerate() {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            if is_drive_root && stack.len() <= 1 {
                continue;
            }
            if prefix == "//" && stack.len() <= 2 {
                continue;
            }
            if idx > 0 && !stack.is_empty() {
                stack.pop();
            }
            continue;
        }
        stack.push(seg);
    }

    if prefix == "//" {
        if stack.is_empty() {
            "//".to_string()
        } else {
            format!("//{}", stack.join("/"))
        }
    } else if prefix == "/" {
        if stack.is_empty() {
            "/".to_string()
        } else {
            format!("/{}", stack.join("/"))
        }
    } else {
        stack.join("/")
    }
}

fn match_prefix_boundary<'a>(
    path: &'a str,
    prefix: &str,
    case_insensitive: bool,
) -> Option<&'a str> {
    let trimmed_prefix = prefix.trim_end_matches('/');
    if trimmed_prefix.is_empty() {
        return None;
    }
    if path.len() < trimmed_prefix.len() {
        return None;
    }
    let head = path.get(..trimmed_prefix.len())?;
    let matched = if case_insensitive {
        head.eq_ignore_ascii_case(trimmed_prefix)
    } else {
        head == trimmed_prefix
    };
    if !matched {
        return None;
    }
    let tail = path.get(trimmed_prefix.len()..)?;
    if tail.is_empty() || tail.starts_with('/') {
        Some(tail)
    } else {
        None
    }
}

fn join_normalized_prefix(to_prefix: &str, suffix: &str) -> String {
    let base = to_prefix.trim_end_matches('/');
    if suffix.is_empty() {
        if base.is_empty() {
            "/".to_string()
        } else {
            base.to_string()
        }
    } else {
        format!("{}{}", base, suffix)
    }
}

#[cfg(test)]
mod tests;
