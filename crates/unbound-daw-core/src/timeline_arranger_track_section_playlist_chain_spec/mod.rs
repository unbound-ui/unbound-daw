use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArrangerSpecError {
    InvalidArgument(String),
    DuplicateId(String),
    NotFound(String),
    SectionOverlap { existing_id: u64, candidate_id: u64 },
    SectionLocked(u64),
    SectionEmpty(u64),
    InvalidTimeSignature { numerator: u16, denominator: u16 },
    InvalidTempo(u32),
    InvalidColor { red: u8, green: u8, blue: u8 },
    ChainEmpty,
    InfiniteLoopUnbounded(u64),
    BudgetExceeded(String),
    InvalidJumpTarget(u64),
    JumpNotFound(u64),
    InvalidRange { start: u64, end: u64 },
    InvalidState(String),
    SnapshotNotFound(u64),
}

impl fmt::Display for ArrangerSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArgument(msg) => write!(f, "参数无效：{}", msg),
            Self::DuplicateId(msg) => write!(f, "标识重复：{}", msg),
            Self::NotFound(msg) => write!(f, "未找到目标：{}", msg),
            Self::SectionOverlap {
                existing_id,
                candidate_id,
            } => write!(
                f,
                "编曲段落区间重叠：已有段落 {} 与新段落 {} 冲突",
                existing_id, candidate_id
            ),
            Self::SectionLocked(id) => write!(f, "编曲段落 {} 已锁定，禁止修改", id),
            Self::SectionEmpty(id) => write!(f, "编曲段落 {} 长度为零，无法参与播放链", id),
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(f, "拍号无效：{}/{}", numerator, denominator),
            Self::InvalidTempo(bpm_milli) => write!(f, "速度值无效：{} 毫拍每分", bpm_milli),
            Self::InvalidColor { red, green, blue } => {
                write!(f, "段落颜色无效：rgb({}, {}, {})", red, green, blue)
            }
            Self::ChainEmpty => write!(f, "播放链为空，无法执行操作"),
            Self::InfiniteLoopUnbounded(entry_id) => {
                write!(f, "播放项 {} 为无限循环且未设置展平上限", entry_id)
            }
            Self::BudgetExceeded(msg) => write!(f, "超出展平预算：{}", msg),
            Self::InvalidJumpTarget(target_id) => write!(f, "无效跳转目标：{}", target_id),
            Self::JumpNotFound(request_id) => write!(f, "未找到待执行跳转请求：{}", request_id),
            Self::InvalidRange { start, end } => {
                write!(f, "时间范围无效：起始 {} 大于或等于结束 {}", start, end)
            }
            Self::InvalidState(msg) => write!(f, "状态无效：{}", msg),
            Self::SnapshotNotFound(id) => write!(f, "未找到快照：{}", id),
        }
    }
}

impl std::error::Error for ArrangerSpecError {}

pub type SpecResult<T> = Result<T, ArrangerSpecError>;

fn default_ppq() -> u64 {
    960
}

fn default_max_repeat_count() -> u32 {
    1024
}

fn default_max_expanded_segments() -> usize {
    10000
}

fn default_max_total_ticks() -> u64 {
    100_000_000
}

fn default_max_history_events() -> usize {
    256
}

fn default_max_snapshots() -> usize {
    32
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SectionId(pub u64);

impl SectionId {
    pub fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for SectionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "S{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlaylistEntryId(pub u64);

impl PlaylistEntryId {
    pub fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for PlaylistEntryId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "E{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipRefId(pub u64);

impl ClipRefId {
    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MarkerId(pub u64);

impl MarkerId {
    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct JumpRequestId(pub u64);

impl JumpRequestId {
    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SnapshotId(pub u64);

impl SnapshotId {
    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SectionRole {
    Intro,
    Verse,
    PreChorus,
    Chorus,
    PostChorus,
    Bridge,
    Breakdown,
    Buildup,
    Drop,
    Solo,
    Interlude,
    Outro,
    Custom,
}

impl SectionRole {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Intro => "前奏",
            Self::Verse => "主歌",
            Self::PreChorus => "导歌",
            Self::Chorus => "副歌",
            Self::PostChorus => "后副歌",
            Self::Bridge => "桥段",
            Self::Breakdown => "分解段",
            Self::Buildup => "推进段",
            Self::Drop => "爆发段",
            Self::Solo => "独奏段",
            Self::Interlude => "间奏",
            Self::Outro => "尾奏",
            Self::Custom => "自定义",
        }
    }

    pub fn is_structural_anchor(self) -> bool {
        matches!(
            self,
            Self::Intro | Self::Chorus | Self::Drop | Self::Bridge | Self::Outro
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SectionColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl SectionColor {
    pub fn new(red: u8, green: u8, blue: u8) -> SpecResult<Self> {
        if red == 0 && green == 0 && blue == 0 {
            return Err(ArrangerSpecError::InvalidColor { red, green, blue });
        }
        Ok(Self { red, green, blue })
    }

    pub fn default_for_role(role: SectionRole) -> Self {
        match role {
            SectionRole::Intro => Self {
                red: 72,
                green: 138,
                blue: 214,
            },
            SectionRole::Verse => Self {
                red: 86,
                green: 179,
                blue: 120,
            },
            SectionRole::PreChorus => Self {
                red: 224,
                green: 174,
                blue: 68,
            },
            SectionRole::Chorus => Self {
                red: 228,
                green: 92,
                blue: 84,
            },
            SectionRole::PostChorus => Self {
                red: 214,
                green: 112,
                blue: 158,
            },
            SectionRole::Bridge => Self {
                red: 156,
                green: 114,
                blue: 216,
            },
            SectionRole::Breakdown => Self {
                red: 92,
                green: 156,
                blue: 176,
            },
            SectionRole::Buildup => Self {
                red: 238,
                green: 144,
                blue: 64,
            },
            SectionRole::Drop => Self {
                red: 244,
                green: 72,
                blue: 72,
            },
            SectionRole::Solo => Self {
                red: 198,
                green: 124,
                blue: 222,
            },
            SectionRole::Interlude => Self {
                red: 116,
                green: 168,
                blue: 168,
            },
            SectionRole::Outro => Self {
                red: 110,
                green: 124,
                blue: 156,
            },
            SectionRole::Custom => Self {
                red: 160,
                green: 160,
                blue: 160,
            },
        }
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.red, self.green, self.blue)
    }

    pub fn luminance_per_mille(self) -> u32 {
        (u32::from(self.red) * 299 + u32::from(self.green) * 587 + u32::from(self.blue) * 114)
            / 1000
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> SpecResult<Self> {
        let valid_denom = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > 64 || !valid_denom {
            return Err(ArrangerSpecError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn ticks_per_beat(self, ppq: u64) -> SpecResult<u64> {
        if ppq == 0 {
            return Err(ArrangerSpecError::InvalidArgument(
                "每四分音符刻度数必须大于零".to_string(),
            ));
        }
        let denom = u64::from(self.denominator);
        let scaled = ppq.saturating_mul(4);
        Ok((scaled / denom).max(1))
    }

    pub fn ticks_per_bar(self, ppq: u64) -> SpecResult<u64> {
        let beat_ticks = self.ticks_per_beat(ppq)?;
        Ok(beat_ticks.saturating_mul(u64::from(self.numerator)))
    }

    pub fn label(self) -> String {
        format!("{}/{}", self.numerator, self.denominator)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SectionTempoSpec {
    pub start_bpm_milli: u32,
    pub end_bpm_milli: u32,
}

impl SectionTempoSpec {
    pub fn constant(bpm_milli: u32) -> SpecResult<Self> {
        if bpm_milli < 20_000 || bpm_milli > 400_000 {
            return Err(ArrangerSpecError::InvalidTempo(bpm_milli));
        }
        Ok(Self {
            start_bpm_milli: bpm_milli,
            end_bpm_milli: bpm_milli,
        })
    }

    pub fn ramp(start_bpm_milli: u32, end_bpm_milli: u32) -> SpecResult<Self> {
        if start_bpm_milli < 20_000 || start_bpm_milli > 400_000 {
            return Err(ArrangerSpecError::InvalidTempo(start_bpm_milli));
        }
        if end_bpm_milli < 20_000 || end_bpm_milli > 400_000 {
            return Err(ArrangerSpecError::InvalidTempo(end_bpm_milli));
        }
        Ok(Self {
            start_bpm_milli,
            end_bpm_milli,
        })
    }

    pub fn default_tempo() -> Self {
        Self {
            start_bpm_milli: 120_000,
            end_bpm_milli: 120_000,
        }
    }

    pub fn is_constant(self) -> bool {
        self.start_bpm_milli == self.end_bpm_milli
    }

    pub fn average_bpm_milli(self) -> u32 {
        (u64::from(self.start_bpm_milli) + u64::from(self.end_bpm_milli)) as u32 / 2
    }

    pub fn estimate_duration_ms(self, ticks: u64, ppq: u64) -> SpecResult<u64> {
        if ppq == 0 {
            return Err(ArrangerSpecError::InvalidArgument(
                "每四分音符刻度数必须大于零".to_string(),
            ));
        }
        let avg_bpm = u128::from(self.average_bpm_milli().max(1));
        let num = u128::from(ticks) * 60_000_000u128;
        let den = u128::from(ppq) * avg_bpm;
        Ok((num / den).min(u128::from(u64::MAX)) as u64)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArrangerSection {
    pub id: SectionId,
    pub name: String,
    pub role: SectionRole,
    pub start_tick: u64,
    pub end_tick: u64,
    pub time_signature: TimeSignature,
    pub tempo: SectionTempoSpec,
    pub color: SectionColor,
    pub muted: bool,
    pub locked: bool,
    pub tail_ticks: u64,
    pub transition_fade_ticks: u64,
    pub tags: BTreeSet<String>,
    pub clip_refs: BTreeSet<ClipRefId>,
    pub metadata: BTreeMap<String, String>,
}

impl ArrangerSection {
    pub fn new(
        id: SectionId,
        name: String,
        role: SectionRole,
        start_tick: u64,
        end_tick: u64,
    ) -> SpecResult<Self> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(ArrangerSpecError::InvalidArgument(
                "编曲段落名称不能为空".to_string(),
            ));
        }
        if start_tick >= end_tick {
            return Err(ArrangerSpecError::InvalidRange {
                start: start_tick,
                end: end_tick,
            });
        }
        Ok(Self {
            id,
            name: trimmed.to_string(),
            role,
            start_tick,
            end_tick,
            time_signature: TimeSignature::four_four(),
            tempo: SectionTempoSpec::default_tempo(),
            color: SectionColor::default_for_role(role),
            muted: false,
            locked: false,
            tail_ticks: 0,
            transition_fade_ticks: 0,
            tags: BTreeSet::new(),
            clip_refs: BTreeSet::new(),
            metadata: BTreeMap::new(),
        })
    }

    pub fn length_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn contains_tick(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.start_tick < other.end_tick && other.start_tick < self.end_tick
    }

    pub fn bar_count_ceil(&self, ppq: u64) -> SpecResult<u64> {
        let bar_ticks = self.time_signature.ticks_per_bar(ppq)?;
        let len = self.length_ticks();
        Ok(len.div_ceil(bar_ticks))
    }

    pub fn is_bar_aligned(&self, ppq: u64) -> SpecResult<bool> {
        let bar_ticks = self.time_signature.ticks_per_bar(ppq)?;
        Ok(self.start_tick % bar_ticks == 0 && self.end_tick % bar_ticks == 0)
    }

    pub fn add_tag(&mut self, tag: &str) -> SpecResult<()> {
        let trimmed = tag.trim();
        if trimmed.is_empty() {
            return Err(ArrangerSpecError::InvalidArgument(
                "段落标签不能为空".to_string(),
            ));
        }
        self.tags.insert(trimmed.to_string());
        Ok(())
    }

    pub fn remove_tag(&mut self, tag: &str) -> bool {
        self.tags.remove(tag.trim())
    }

    pub fn attach_clip(&mut self, clip_id: ClipRefId) -> bool {
        self.clip_refs.insert(clip_id)
    }

    pub fn detach_clip(&mut self, clip_id: ClipRefId) -> bool {
        self.clip_refs.remove(&clip_id)
    }

    pub fn set_metadata(&mut self, key: &str, value: &str) -> SpecResult<()> {
        let trimmed_key = key.trim();
        if trimmed_key.is_empty() {
            return Err(ArrangerSpecError::InvalidArgument(
                "段落元数据键名不能为空".to_string(),
            ));
        }
        self.metadata
            .insert(trimmed_key.to_string(), value.trim().to_string());
        Ok(())
    }

    pub fn validate(&self, ppq: u64) -> SpecResult<()> {
        if self.name.trim().is_empty() {
            return Err(ArrangerSpecError::InvalidArgument(format!(
                "段落 {} 名称不能为空",
                self.id.get()
            )));
        }
        if self.start_tick >= self.end_tick {
            return Err(ArrangerSpecError::InvalidRange {
                start: self.start_tick,
                end: self.end_tick,
            });
        }
        let _ = self.time_signature.ticks_per_bar(ppq)?;
        let _ = self.tempo.estimate_duration_ms(self.length_ticks(), ppq)?;
        if self.transition_fade_ticks > self.length_ticks() {
            return Err(ArrangerSpecError::InvalidArgument(format!(
                "段落 {} 过渡淡变长度超过段落总长度",
                self.id.get()
            )));
        }
        Ok(())
    }

    pub fn local_tick_to_global(&self, local_tick: u64) -> SpecResult<u64> {
        if local_tick > self.length_ticks() {
            return Err(ArrangerSpecError::InvalidArgument(format!(
                "局部刻度 {} 超出段落 {} 长度 {}",
                local_tick,
                self.id.get(),
                self.length_ticks()
            )));
        }
        Ok(self.start_tick.saturating_add(local_tick))
    }

    pub fn global_tick_to_local(&self, global_tick: u64) -> SpecResult<u64> {
        if global_tick < self.start_tick || global_tick > self.end_tick {
            return Err(ArrangerSpecError::InvalidArgument(format!(
                "全局刻度 {} 不在段落 {} 范围 [{}, {}] 内",
                global_tick,
                self.id.get(),
                self.start_tick,
                self.end_tick
            )));
        }
        Ok(global_tick.saturating_sub(self.start_tick))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionGap {
    pub start_tick: u64,
    pub end_tick: u64,
    pub left_section_id: Option<SectionId>,
    pub right_section_id: Option<SectionId>,
}

impl SectionGap {
    pub fn length_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionRegistry {
    sections: BTreeMap<SectionId, ArrangerSection>,
    ppq: u64,
    allow_overlap: bool,
}

impl SectionRegistry {
    pub fn new(ppq: u64) -> SpecResult<Self> {
        if ppq == 0 {
            return Err(ArrangerSpecError::InvalidArgument(
                "每四分音符刻度数必须大于零".to_string(),
            ));
        }
        Ok(Self {
            sections: BTreeMap::new(),
            ppq,
            allow_overlap: false,
        })
    }

    pub fn with_default_ppq() -> Self {
        Self {
            sections: BTreeMap::new(),
            ppq: default_ppq(),
            allow_overlap: false,
        }
    }

    pub fn ppq(&self) -> u64 {
        self.ppq
    }

    pub fn set_allow_overlap(&mut self, allow: bool) {
        self.allow_overlap = allow;
    }

    pub fn allow_overlap(&self) -> bool {
        self.allow_overlap
    }

    pub fn len(&self) -> usize {
        self.sections.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sections.is_empty()
    }

    pub fn insert(&mut self, section: ArrangerSection) -> SpecResult<()> {
        section.validate(self.ppq)?;
        if self.sections.contains_key(&section.id) {
            return Err(ArrangerSpecError::DuplicateId(format!(
                "编曲段落 {} 已存在",
                section.id.get()
            )));
        }
        if !self.allow_overlap {
            for existing in self.sections.values() {
                if existing.overlaps(&section) {
                    return Err(ArrangerSpecError::SectionOverlap {
                        existing_id: existing.id.get(),
                        candidate_id: section.id.get(),
                    });
                }
            }
        }
        self.sections.insert(section.id, section);
        Ok(())
    }

    pub fn get(&self, id: SectionId) -> Option<&ArrangerSection> {
        self.sections.get(&id)
    }

    pub fn get_required(&self, id: SectionId) -> SpecResult<&ArrangerSection> {
        self.sections
            .get(&id)
            .ok_or_else(|| ArrangerSpecError::NotFound(format!("编曲段落 {}", id.get())))
    }

    pub fn get_mut_unlocked(&mut self, id: SectionId) -> SpecResult<&mut ArrangerSection> {
        let section = self
            .sections
            .get_mut(&id)
            .ok_or_else(|| ArrangerSpecError::NotFound(format!("编曲段落 {}", id.get())))?;
        if section.locked {
            return Err(ArrangerSpecError::SectionLocked(id.get()));
        }
        Ok(section)
    }

    pub fn remove(&mut self, id: SectionId) -> SpecResult<ArrangerSection> {
        let locked = self.get_required(id)?.locked;
        if locked {
            return Err(ArrangerSpecError::SectionLocked(id.get()));
        }
        self.sections
            .remove(&id)
            .ok_or_else(|| ArrangerSpecError::NotFound(format!("编曲段落 {}", id.get())))
    }

    pub fn set_locked(&mut self, id: SectionId, locked: bool) -> SpecResult<()> {
        let section = self
            .sections
            .get_mut(&id)
            .ok_or_else(|| ArrangerSpecError::NotFound(format!("编曲段落 {}", id.get())))?;
        section.locked = locked;
        Ok(())
    }

    pub fn rename(&mut self, id: SectionId, new_name: &str) -> SpecResult<()> {
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            return Err(ArrangerSpecError::InvalidArgument(
                "编曲段落名称不能为空".to_string(),
            ));
        }
        let section = self.get_mut_unlocked(id)?;
        section.name = trimmed.to_string();
        Ok(())
    }

    pub fn resize_range(
        &mut self,
        id: SectionId,
        new_start_tick: u64,
        new_end_tick: u64,
    ) -> SpecResult<()> {
        if new_start_tick >= new_end_tick {
            return Err(ArrangerSpecError::InvalidRange {
                start: new_start_tick,
                end: new_end_tick,
            });
        }
        let locked = self.get_required(id)?.locked;
        if locked {
            return Err(ArrangerSpecError::SectionLocked(id.get()));
        }
        if !self.allow_overlap {
            for existing in self.sections.values() {
                if existing.id != id
                    && existing.start_tick < new_end_tick
                    && new_start_tick < existing.end_tick
                {
                    return Err(ArrangerSpecError::SectionOverlap {
                        existing_id: existing.id.get(),
                        candidate_id: id.get(),
                    });
                }
            }
        }
        let section = self
            .sections
            .get_mut(&id)
            .ok_or_else(|| ArrangerSpecError::NotFound(format!("编曲段落 {}", id.get())))?;
        section.start_tick = new_start_tick;
        section.end_tick = new_end_tick;
        if section.transition_fade_ticks > section.length_ticks() {
            section.transition_fade_ticks = section.length_ticks();
        }
        Ok(())
    }

    pub fn all_by_time(&self) -> Vec<&ArrangerSection> {
        let mut items: Vec<&ArrangerSection> = self.sections.values().collect();
        items.sort_by_key(|s| (s.start_tick, s.end_tick, s.id));
        items
    }

    pub fn all_by_id(&self) -> &BTreeMap<SectionId, ArrangerSection> {
        &self.sections
    }

    pub fn find_at_tick(&self, tick: u64) -> Vec<&ArrangerSection> {
        let mut matched: Vec<&ArrangerSection> = self
            .sections
            .values()
            .filter(|s| s.contains_tick(tick))
            .collect();
        matched.sort_by_key(|s| (s.start_tick, s.id));
        matched
    }

    pub fn filter_by_role(&self, role: SectionRole) -> Vec<&ArrangerSection> {
        let mut matched: Vec<&ArrangerSection> =
            self.sections.values().filter(|s| s.role == role).collect();
        matched.sort_by_key(|s| (s.start_tick, s.id));
        matched
    }

    pub fn filter_by_tag(&self, tag: &str) -> Vec<&ArrangerSection> {
        let key = tag.trim();
        let mut matched: Vec<&ArrangerSection> = self
            .sections
            .values()
            .filter(|s| s.tags.contains(key))
            .collect();
        matched.sort_by_key(|s| (s.start_tick, s.id));
        matched
    }

    pub fn detect_overlaps(&self) -> Vec<(SectionId, SectionId)> {
        let ordered = self.all_by_time();
        let mut conflicts = Vec::new();
        for i in 0..ordered.len() {
            for j in (i + 1)..ordered.len() {
                if ordered[j].start_tick >= ordered[i].end_tick {
                    break;
                }
                if ordered[i].overlaps(ordered[j]) {
                    conflicts.push((ordered[i].id, ordered[j].id));
                }
            }
        }
        conflicts
    }

    pub fn detect_gaps(&self) -> Vec<SectionGap> {
        let ordered = self.all_by_time();
        let mut gaps = Vec::new();
        if ordered.is_empty() {
            return gaps;
        }
        if ordered[0].start_tick > 0 {
            gaps.push(SectionGap {
                start_tick: 0,
                end_tick: ordered[0].start_tick,
                left_section_id: None,
                right_section_id: Some(ordered[0].id),
            });
        }
        let mut frontier = ordered[0].end_tick;
        let mut frontier_id = ordered[0].id;
        for section in ordered.iter().skip(1) {
            if section.start_tick > frontier {
                gaps.push(SectionGap {
                    start_tick: frontier,
                    end_tick: section.start_tick,
                    left_section_id: Some(frontier_id),
                    right_section_id: Some(section.id),
                });
            }
            if section.end_tick >= frontier {
                frontier = section.end_tick;
                frontier_id = section.id;
            }
        }
        gaps
    }

    pub fn total_span_ticks(&self) -> u64 {
        self.sections
            .values()
            .map(|s| s.end_tick)
            .max()
            .unwrap_or(0)
    }

    pub fn total_content_ticks(&self) -> u64 {
        self.sections
            .values()
            .fold(0u64, |acc, s| acc.saturating_add(s.length_ticks()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RepeatPolicy {
    Skip,
    Once,
    Count(u32),
    Infinite,
}

impl RepeatPolicy {
    pub fn validate(self) -> SpecResult<()> {
        if let Self::Count(n) = self {
            if n == 0 {
                return Err(ArrangerSpecError::InvalidArgument(
                    "重复次数必须大于零，若需跳过请使用跳过策略".to_string(),
                ));
            }
            if n > default_max_repeat_count() {
                return Err(ArrangerSpecError::InvalidArgument(format!(
                    "重复次数 {} 超过上限 {}",
                    n,
                    default_max_repeat_count()
                )));
            }
        }
        Ok(())
    }

    pub fn is_infinite(self) -> bool {
        matches!(self, Self::Infinite)
    }

    pub fn is_skipped(self) -> bool {
        matches!(self, Self::Skip)
    }

    pub fn finite_repeats(self) -> Option<u32> {
        match self {
            Self::Skip => Some(0),
            Self::Once => Some(1),
            Self::Count(n) => Some(n),
            Self::Infinite => None,
        }
    }

    pub fn display_label(self) -> String {
        match self {
            Self::Skip => "跳过".to_string(),
            Self::Once => "单次".to_string(),
            Self::Count(n) => format!("重复 {} 次", n),
            Self::Infinite => "无限循环".to_string(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LoopExitCondition {
    AfterRepeats,
    ManualEscape,
    OnNextBar,
    OnSectionEnd,
    FadeOutAfterBars(u32),
}

impl LoopExitCondition {
    pub fn requires_manual_action(self) -> bool {
        matches!(self, Self::ManualEscape)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChainJumpAction {
    AdvanceNext,
    RepeatCurrent,
    JumpToEntry(PlaylistEntryId),
    JumpToSection(SectionId),
    RestartChain,
    StopPlayback,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainJumpRule {
    pub action: ChainJumpAction,
    pub max_triggers: Option<u32>,
    pub priority: u8,
    pub label: String,
}

impl ChainJumpRule {
    pub fn new(action: ChainJumpAction, priority: u8, label: &str) -> Self {
        Self {
            action,
            max_triggers: None,
            priority,
            label: label.trim().to_string(),
        }
    }

    pub fn with_max_triggers(mut self, max_triggers: u32) -> SpecResult<Self> {
        if max_triggers == 0 {
            return Err(ArrangerSpecError::InvalidArgument(
                "跳转规则最大触发次数必须大于零".to_string(),
            ));
        }
        self.max_triggers = Some(max_triggers);
        Ok(self)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaylistEntry {
    pub id: PlaylistEntryId,
    pub section_id: SectionId,
    pub repeat_policy: RepeatPolicy,
    pub exit_condition: LoopExitCondition,
    pub enabled: bool,
    pub transpose_semitones: i8,
    pub gain_db_milli: i32,
    pub mute_override: Option<bool>,
    pub jump_rule: Option<ChainJumpRule>,
    pub label: String,
    pub notes: BTreeMap<String, String>,
}

impl PlaylistEntry {
    pub fn new(
        id: PlaylistEntryId,
        section_id: SectionId,
        repeat_policy: RepeatPolicy,
    ) -> SpecResult<Self> {
        repeat_policy.validate()?;
        Ok(Self {
            id,
            section_id,
            repeat_policy,
            exit_condition: if repeat_policy.is_infinite() {
                LoopExitCondition::ManualEscape
            } else {
                LoopExitCondition::AfterRepeats
            },
            enabled: true,
            transpose_semitones: 0,
            gain_db_milli: 0,
            mute_override: None,
            jump_rule: None,
            label: String::new(),
            notes: BTreeMap::new(),
        })
    }

    pub fn validate(&self) -> SpecResult<()> {
        self.repeat_policy.validate()?;
        if self.transpose_semitones < -48 || self.transpose_semitones > 48 {
            return Err(ArrangerSpecError::InvalidArgument(format!(
                "播放项 {} 移调半音 {} 超出范围 [-48, 48]",
                self.id.get(),
                self.transpose_semitones
            )));
        }
        if self.gain_db_milli < -96_000 || self.gain_db_milli > 24_000 {
            return Err(ArrangerSpecError::InvalidArgument(format!(
                "播放项 {} 增益 {} 毫分贝超出范围 [-96000, 24000]",
                self.id.get(),
                self.gain_db_milli
            )));
        }
        if let LoopExitCondition::FadeOutAfterBars(bars) = self.exit_condition
            && bars == 0
        {
            return Err(ArrangerSpecError::InvalidArgument(format!(
                "播放项 {} 淡出退出小节数必须大于零",
                self.id.get()
            )));
        }
        Ok(())
    }

    pub fn is_effectively_muted(&self, section_muted: bool) -> bool {
        self.mute_override.unwrap_or(section_muted)
    }

    pub fn is_playable(&self) -> bool {
        self.enabled && !self.repeat_policy.is_skipped()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChainHealthSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainHealthIssue {
    pub severity: ChainHealthSeverity,
    pub entry_id: Option<PlaylistEntryId>,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainValidationReport {
    pub is_valid: bool,
    pub has_infinite_loop: bool,
    pub has_cycle: bool,
    pub playable_entry_count: usize,
    pub skipped_entry_count: usize,
    pub disabled_entry_count: usize,
    pub unreachable_entries: BTreeSet<PlaylistEntryId>,
    pub issues: Vec<ChainHealthIssue>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaylistChain {
    pub name: String,
    pub version: u64,
    entries: Vec<PlaylistEntry>,
    active_index: Option<usize>,
    loop_chain_after_end: bool,
}

impl PlaylistChain {
    pub fn new(name: &str) -> SpecResult<Self> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(ArrangerSpecError::InvalidArgument(
                "播放链名称不能为空".to_string(),
            ));
        }
        Ok(Self {
            name: trimmed.to_string(),
            version: 1,
            entries: Vec::new(),
            active_index: None,
            loop_chain_after_end: false,
        })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entries(&self) -> &[PlaylistEntry] {
        &self.entries
    }

    pub fn active_index(&self) -> Option<usize> {
        self.active_index
    }

    pub fn loop_chain_after_end(&self) -> bool {
        self.loop_chain_after_end
    }

    pub fn set_loop_chain_after_end(&mut self, enabled: bool) {
        if self.loop_chain_after_end != enabled {
            self.loop_chain_after_end = enabled;
            self.version = self.version.saturating_add(1);
        }
    }

    pub fn index_of(&self, id: PlaylistEntryId) -> Option<usize> {
        self.entries.iter().position(|e| e.id == id)
    }

    pub fn get(&self, id: PlaylistEntryId) -> Option<&PlaylistEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    pub fn get_at(&self, index: usize) -> Option<&PlaylistEntry> {
        self.entries.get(index)
    }

    pub fn first_entry_for_section(
        &self,
        section_id: SectionId,
    ) -> Option<(usize, &PlaylistEntry)> {
        self.entries
            .iter()
            .enumerate()
            .find(|(_, e)| e.section_id == section_id && e.is_playable())
    }

    pub fn append(&mut self, entry: PlaylistEntry) -> SpecResult<()> {
        entry.validate()?;
        if self.index_of(entry.id).is_some() {
            return Err(ArrangerSpecError::DuplicateId(format!(
                "播放项 {} 已存在",
                entry.id.get()
            )));
        }
        self.entries.push(entry);
        if self.active_index.is_none() {
            self.active_index = Some(0);
        }
        self.version = self.version.saturating_add(1);
        Ok(())
    }

    pub fn insert_at(&mut self, index: usize, entry: PlaylistEntry) -> SpecResult<()> {
        if index > self.entries.len() {
            return Err(ArrangerSpecError::InvalidArgument(format!(
                "插入位置 {} 超出播放链长度 {}",
                index,
                self.entries.len()
            )));
        }
        entry.validate()?;
        if self.index_of(entry.id).is_some() {
            return Err(ArrangerSpecError::DuplicateId(format!(
                "播放项 {} 已存在",
                entry.id.get()
            )));
        }
        self.entries.insert(index, entry);
        match self.active_index {
            None => self.active_index = Some(0),
            Some(active) if index <= active => self.active_index = Some(active + 1),
            _ => {}
        }
        self.version = self.version.saturating_add(1);
        Ok(())
    }

    pub fn remove(&mut self, id: PlaylistEntryId) -> SpecResult<PlaylistEntry> {
        let index = self
            .index_of(id)
            .ok_or_else(|| ArrangerSpecError::NotFound(format!("播放项 {}", id.get())))?;
        let removed = self.entries.remove(index);
        self.active_index = if self.entries.is_empty() {
            None
        } else {
            let current = self.active_index.unwrap_or(0);
            if current >= self.entries.len() {
                Some(self.entries.len() - 1)
            } else if index < current {
                Some(current.saturating_sub(1))
            } else {
                Some(current)
            }
        };
        self.version = self.version.saturating_add(1);
        Ok(removed)
    }

    pub fn move_entry(&mut self, id: PlaylistEntryId, target_index: usize) -> SpecResult<()> {
        let from_index = self
            .index_of(id)
            .ok_or_else(|| ArrangerSpecError::NotFound(format!("播放项 {}", id.get())))?;
        if target_index >= self.entries.len() {
            return Err(ArrangerSpecError::InvalidArgument(format!(
                "目标位置 {} 超出播放链范围",
                target_index
            )));
        }
        if from_index == target_index {
            return Ok(());
        }
        let item = self.entries.remove(from_index);
        self.entries.insert(target_index, item);
        self.active_index = Some(target_index);
        self.version = self.version.saturating_add(1);
        Ok(())
    }

    pub fn duplicate_entry(
        &mut self,
        source_id: PlaylistEntryId,
        new_id: PlaylistEntryId,
    ) -> SpecResult<()> {
        let source_index = self
            .index_of(source_id)
            .ok_or_else(|| ArrangerSpecError::NotFound(format!("播放项 {}", source_id.get())))?;
        let mut cloned = self.entries[source_index].clone();
        cloned.id = new_id;
        self.insert_at(source_index + 1, cloned)
    }

    pub fn set_repeat_policy(
        &mut self,
        id: PlaylistEntryId,
        policy: RepeatPolicy,
    ) -> SpecResult<()> {
        policy.validate()?;
        let index = self
            .index_of(id)
            .ok_or_else(|| ArrangerSpecError::NotFound(format!("播放项 {}", id.get())))?;
        self.entries[index].repeat_policy = policy;
        self.version = self.version.saturating_add(1);
        Ok(())
    }

    pub fn set_enabled(&mut self, id: PlaylistEntryId, enabled: bool) -> SpecResult<()> {
        let index = self
            .index_of(id)
            .ok_or_else(|| ArrangerSpecError::NotFound(format!("播放项 {}", id.get())))?;
        self.entries[index].enabled = enabled;
        self.version = self.version.saturating_add(1);
        Ok(())
    }

    pub fn set_jump_rule(
        &mut self,
        id: PlaylistEntryId,
        rule: Option<ChainJumpRule>,
    ) -> SpecResult<()> {
        let index = self
            .index_of(id)
            .ok_or_else(|| ArrangerSpecError::NotFound(format!("播放项 {}", id.get())))?;
        self.entries[index].jump_rule = rule;
        self.version = self.version.saturating_add(1);
        Ok(())
    }

    pub fn has_infinite_entry(&self) -> bool {
        self.entries
            .iter()
            .any(|e| e.is_playable() && e.repeat_policy.is_infinite())
    }

    pub fn compute_finite_total_ticks(&self, registry: &SectionRegistry) -> SpecResult<u64> {
        let mut total = 0u64;
        for entry in &self.entries {
            if !entry.is_playable() {
                continue;
            }
            let section = registry.get_required(entry.section_id)?;
            let repeats = match entry.repeat_policy.finite_repeats() {
                Some(n) => u64::from(n),
                None => return Err(ArrangerSpecError::InfiniteLoopUnbounded(entry.id.get())),
            };
            total = total.saturating_add(section.length_ticks().saturating_mul(repeats));
        }
        Ok(total)
    }

    pub fn resolve_next_index(&self, current_index: usize) -> Option<usize> {
        let entry = self.entries.get(current_index)?;
        if let Some(rule) = &entry.jump_rule {
            match rule.action {
                ChainJumpAction::AdvanceNext => {}
                ChainJumpAction::RepeatCurrent => return Some(current_index),
                ChainJumpAction::JumpToEntry(target_id) => return self.index_of(target_id),
                ChainJumpAction::JumpToSection(section_id) => {
                    return self.first_entry_for_section(section_id).map(|(idx, _)| idx);
                }
                ChainJumpAction::RestartChain => {
                    return self.entries.iter().position(|e| e.is_playable());
                }
                ChainJumpAction::StopPlayback => return None,
            }
        }
        for idx in (current_index + 1)..self.entries.len() {
            if self.entries[idx].is_playable() {
                return Some(idx);
            }
        }
        if self.loop_chain_after_end {
            return self.entries.iter().position(|e| e.is_playable());
        }
        None
    }

    pub fn reachable_entries(&self) -> BTreeSet<PlaylistEntryId> {
        let mut visited = BTreeSet::new();
        let start = match self.entries.iter().position(|e| e.is_playable()) {
            Some(idx) => idx,
            None => return visited,
        };
        let mut queue = vec![start];
        while let Some(idx) = queue.pop() {
            let entry = &self.entries[idx];
            if !visited.insert(entry.id) {
                continue;
            }
            if let Some(next_idx) = self.resolve_next_index(idx)
                && !visited.contains(&self.entries[next_idx].id)
            {
                queue.push(next_idx);
            }
            for candidate in (idx + 1)..self.entries.len() {
                if self.entries[candidate].is_playable() {
                    if entry.jump_rule.is_none() && !visited.contains(&self.entries[candidate].id) {
                        queue.push(candidate);
                    }
                    break;
                }
            }
        }
        visited
    }

    pub fn detect_jump_cycle(&self) -> bool {
        let mut state: BTreeMap<usize, u8> = BTreeMap::new();
        for start in 0..self.entries.len() {
            if !self.entries[start].is_playable() {
                continue;
            }
            let mut cursor = Some(start);
            let mut path = Vec::new();
            while let Some(idx) = cursor {
                match state.get(&idx).copied().unwrap_or(0) {
                    1 => return true,
                    2 => break,
                    _ => {
                        state.insert(idx, 1);
                        path.push(idx);
                        cursor = self.resolve_next_index(idx);
                    }
                }
            }
            for idx in path {
                state.insert(idx, 2);
            }
        }
        false
    }

    pub fn validate_against(&self, registry: &SectionRegistry) -> ChainValidationReport {
        let mut issues = Vec::new();
        let mut is_valid = true;
        let mut playable_entry_count = 0usize;
        let mut skipped_entry_count = 0usize;
        let mut disabled_entry_count = 0usize;
        let mut seen_ids = BTreeSet::new();

        for entry in &self.entries {
            if !seen_ids.insert(entry.id) {
                is_valid = false;
                issues.push(ChainHealthIssue {
                    severity: ChainHealthSeverity::Error,
                    entry_id: Some(entry.id),
                    message: format!("播放项 {} 标识重复", entry.id.get()),
                });
            }
            if let Err(err) = entry.validate() {
                is_valid = false;
                issues.push(ChainHealthIssue {
                    severity: ChainHealthSeverity::Error,
                    entry_id: Some(entry.id),
                    message: err.to_string(),
                });
            }
            if !entry.enabled {
                disabled_entry_count += 1;
            } else if entry.repeat_policy.is_skipped() {
                skipped_entry_count += 1;
            } else {
                playable_entry_count += 1;
            }
            match registry.get(entry.section_id) {
                None => {
                    is_valid = false;
                    issues.push(ChainHealthIssue {
                        severity: ChainHealthSeverity::Error,
                        entry_id: Some(entry.id),
                        message: format!(
                            "播放项 {} 引用的编曲段落 {} 不存在",
                            entry.id.get(),
                            entry.section_id.get()
                        ),
                    });
                }
                Some(section) => {
                    if section.length_ticks() == 0 {
                        is_valid = false;
                        issues.push(ChainHealthIssue {
                            severity: ChainHealthSeverity::Error,
                            entry_id: Some(entry.id),
                            message: format!("编曲段落 {} 长度为零", section.id.get()),
                        });
                    }
                }
            }
            if let Some(rule) = &entry.jump_rule {
                match rule.action {
                    ChainJumpAction::JumpToEntry(target_id) => {
                        if self.index_of(target_id).is_none() {
                            is_valid = false;
                            issues.push(ChainHealthIssue {
                                severity: ChainHealthSeverity::Error,
                                entry_id: Some(entry.id),
                                message: format!(
                                    "播放项 {} 的跳转目标项 {} 不存在",
                                    entry.id.get(),
                                    target_id.get()
                                ),
                            });
                        }
                    }
                    ChainJumpAction::JumpToSection(target_section) => {
                        if self.first_entry_for_section(target_section).is_none() {
                            is_valid = false;
                            issues.push(ChainHealthIssue {
                                severity: ChainHealthSeverity::Error,
                                entry_id: Some(entry.id),
                                message: format!(
                                    "播放项 {} 的跳转目标段落 {} 在播放链中无可用项",
                                    entry.id.get(),
                                    target_section.get()
                                ),
                            });
                        }
                    }
                    _ => {}
                }
            }
            if entry.is_playable() && entry.repeat_policy.is_infinite() {
                issues.push(ChainHealthIssue {
                    severity: ChainHealthSeverity::Warning,
                    entry_id: Some(entry.id),
                    message: format!("播放项 {} 为无限循环，展平时需要指定上限", entry.id.get()),
                });
            }
        }

        let reachable = self.reachable_entries();
        let mut unreachable_entries = BTreeSet::new();
        for entry in &self.entries {
            if entry.is_playable() && !reachable.contains(&entry.id) {
                unreachable_entries.insert(entry.id);
                issues.push(ChainHealthIssue {
                    severity: ChainHealthSeverity::Warning,
                    entry_id: Some(entry.id),
                    message: format!("播放项 {} 从链首不可达", entry.id.get()),
                });
            }
        }

        if self.entries.is_empty() {
            issues.push(ChainHealthIssue {
                severity: ChainHealthSeverity::Info,
                entry_id: None,
                message: "播放链当前为空".to_string(),
            });
        }

        let has_cycle = self.detect_jump_cycle();
        if has_cycle {
            issues.push(ChainHealthIssue {
                severity: ChainHealthSeverity::Warning,
                entry_id: None,
                message: "播放链存在条件或无条件跳转环路".to_string(),
            });
        }

        ChainValidationReport {
            is_valid,
            has_infinite_loop: self.has_infinite_entry(),
            has_cycle,
            playable_entry_count,
            skipped_entry_count,
            disabled_entry_count,
            unreachable_entries,
            issues,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum JumpQuantizeGrid {
    Immediate,
    Tick(u64),
    Sixteenth,
    Eighth,
    Quarter,
    Half,
    HalfBar,
    Bar,
    SectionEnd,
    CustomBeats { numerator: u32, denominator: u32 },
}

impl JumpQuantizeGrid {
    pub fn quantum_ticks(self, section: &ArrangerSection, ppq: u64) -> SpecResult<Option<u64>> {
        let bar_ticks = section.time_signature.ticks_per_bar(ppq)?;
        let beat_ticks = section.time_signature.ticks_per_beat(ppq)?;
        match self {
            Self::Immediate => Ok(Some(1)),
            Self::Tick(step) => {
                if step == 0 {
                    return Err(ArrangerSpecError::InvalidArgument(
                        "量化步长刻度必须大于零".to_string(),
                    ));
                }
                Ok(Some(step))
            }
            Self::Sixteenth => Ok(Some((ppq / 4).max(1))),
            Self::Eighth => Ok(Some((ppq / 2).max(1))),
            Self::Quarter => Ok(Some(ppq.max(1))),
            Self::Half => Ok(Some(ppq.saturating_mul(2).max(1))),
            Self::HalfBar => Ok(Some((bar_ticks / 2).max(1))),
            Self::Bar => Ok(Some(bar_ticks.max(1))),
            Self::SectionEnd => Ok(None),
            Self::CustomBeats {
                numerator,
                denominator,
            } => {
                if numerator == 0 || denominator == 0 {
                    return Err(ArrangerSpecError::InvalidArgument(
                        "自定义拍量化分子与分母必须大于零".to_string(),
                    ));
                }
                let scaled = beat_ticks
                    .saturating_mul(u64::from(numerator))
                    .saturating_div(u64::from(denominator));
                Ok(Some(scaled.max(1)))
            }
        }
    }

    pub fn compute_boundary_local_tick(
        self,
        local_tick: u64,
        section: &ArrangerSection,
        ppq: u64,
    ) -> SpecResult<u64> {
        let section_len = section.length_ticks();
        if section_len == 0 {
            return Err(ArrangerSpecError::SectionEmpty(section.id.get()));
        }
        let clamped_local = local_tick.min(section_len);
        match self {
            Self::Immediate => Ok(clamped_local),
            Self::SectionEnd => Ok(section_len),
            _ => {
                let quantum = match self.quantum_ticks(section, ppq)? {
                    Some(q) => q.max(1),
                    None => return Ok(section_len),
                };
                if clamped_local == section_len {
                    return Ok(section_len);
                }
                let remainder = clamped_local % quantum;
                if remainder == 0 {
                    Ok(clamped_local)
                } else {
                    Ok(clamped_local
                        .saturating_add(quantum.saturating_sub(remainder))
                        .min(section_len))
                }
            }
        }
    }

    pub fn display_name(self) -> String {
        match self {
            Self::Immediate => "立即跳转".to_string(),
            Self::Tick(t) => format!("按 {} 刻度对齐", t),
            Self::Sixteenth => "十六分音符".to_string(),
            Self::Eighth => "八分音符".to_string(),
            Self::Quarter => "四分音符".to_string(),
            Self::Half => "二分音符".to_string(),
            Self::HalfBar => "半小节".to_string(),
            Self::Bar => "小节边界".to_string(),
            Self::SectionEnd => "段落结尾".to_string(),
            Self::CustomBeats {
                numerator,
                denominator,
            } => format!("{}/{} 拍", numerator, denominator),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum JumpTransitionMode {
    HardCut,
    CrossfadeTicks(u64),
    OverlapTail,
    BeatSyncedSlip,
}

impl JumpTransitionMode {
    pub fn fade_ticks(self, section_tail_ticks: u64) -> u64 {
        match self {
            Self::HardCut => 0,
            Self::CrossfadeTicks(ticks) => ticks,
            Self::OverlapTail => section_tail_ticks,
            Self::BeatSyncedSlip => 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaybackCursorState {
    pub entry_index: usize,
    pub entry_id: PlaylistEntryId,
    pub section_id: SectionId,
    pub repeat_index: u32,
    pub local_tick: u64,
    pub escape_requested: bool,
    pub stopped: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingJumpRequest {
    pub request_id: JumpRequestId,
    pub target_entry_id: PlaylistEntryId,
    pub target_section_id: SectionId,
    pub requested_at_local_tick: u64,
    pub scheduled_at_local_tick: u64,
    pub quantize_grid: JumpQuantizeGrid,
    pub transition_mode: JumpTransitionMode,
    pub priority: u8,
    pub cancelable: bool,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JumpPreviewPlan {
    pub source_entry_id: PlaylistEntryId,
    pub source_section_id: SectionId,
    pub target_entry_id: PlaylistEntryId,
    pub target_section_id: SectionId,
    pub current_local_tick: u64,
    pub trigger_local_tick: u64,
    pub wait_ticks: u64,
    pub target_local_tick: u64,
    pub fade_out_start_local_tick: u64,
    pub fade_duration_ticks: u64,
    pub quantize_grid: JumpQuantizeGrid,
    pub transition_mode: JumpTransitionMode,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JumpExecutionEvent {
    pub request_id: Option<JumpRequestId>,
    pub from_entry_id: PlaylistEntryId,
    pub from_section_id: SectionId,
    pub from_repeat_index: u32,
    pub from_local_tick: u64,
    pub to_entry_id: PlaylistEntryId,
    pub to_section_id: SectionId,
    pub to_local_tick: u64,
    pub transition_mode: JumpTransitionMode,
    pub fade_ticks: u64,
    pub trigger_label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeamlessJumpScheduler {
    next_request_id: u64,
    cursor: Option<PlaybackCursorState>,
    pending_jump: Option<PendingJumpRequest>,
    history: Vec<JumpExecutionEvent>,
    max_history: usize,
    default_quantize: JumpQuantizeGrid,
    default_transition: JumpTransitionMode,
    rule_trigger_counts: BTreeMap<PlaylistEntryId, u32>,
}

impl SeamlessJumpScheduler {
    pub fn new(default_quantize: JumpQuantizeGrid, default_transition: JumpTransitionMode) -> Self {
        Self {
            next_request_id: 1,
            cursor: None,
            pending_jump: None,
            history: Vec::new(),
            max_history: default_max_history_events(),
            default_quantize,
            default_transition,
            rule_trigger_counts: BTreeMap::new(),
        }
    }

    pub fn cursor(&self) -> Option<&PlaybackCursorState> {
        self.cursor.as_ref()
    }

    pub fn pending_jump(&self) -> Option<&PendingJumpRequest> {
        self.pending_jump.as_ref()
    }

    pub fn history(&self) -> &[JumpExecutionEvent] {
        &self.history
    }

    pub fn default_quantize(&self) -> JumpQuantizeGrid {
        self.default_quantize
    }

    pub fn set_default_quantize(&mut self, grid: JumpQuantizeGrid) {
        self.default_quantize = grid;
    }

    pub fn set_default_transition(&mut self, mode: JumpTransitionMode) {
        self.default_transition = mode;
    }

    pub fn set_max_history(&mut self, max_history: usize) {
        self.max_history = max_history.max(1);
        if self.history.len() > self.max_history {
            let drain_count = self.history.len() - self.max_history;
            self.history.drain(0..drain_count);
        }
    }

    pub fn reset_at_chain_start(&mut self, chain: &PlaylistChain) -> SpecResult<()> {
        let start_idx = chain
            .entries()
            .iter()
            .position(|e| e.is_playable())
            .ok_or(ArrangerSpecError::ChainEmpty)?;
        let entry = &chain.entries()[start_idx];
        self.cursor = Some(PlaybackCursorState {
            entry_index: start_idx,
            entry_id: entry.id,
            section_id: entry.section_id,
            repeat_index: 0,
            local_tick: 0,
            escape_requested: false,
            stopped: false,
        });
        self.pending_jump = None;
        self.rule_trigger_counts.clear();
        Ok(())
    }

    pub fn seek_to_entry(
        &mut self,
        chain: &PlaylistChain,
        entry_id: PlaylistEntryId,
        local_tick: u64,
        registry: &SectionRegistry,
    ) -> SpecResult<()> {
        let idx = chain
            .index_of(entry_id)
            .ok_or_else(|| ArrangerSpecError::NotFound(format!("播放项 {}", entry_id.get())))?;
        let entry = &chain.entries()[idx];
        let section = registry.get_required(entry.section_id)?;
        let clamped_local = local_tick.min(section.length_ticks());
        self.cursor = Some(PlaybackCursorState {
            entry_index: idx,
            entry_id: entry.id,
            section_id: entry.section_id,
            repeat_index: 0,
            local_tick: clamped_local,
            escape_requested: false,
            stopped: false,
        });
        Ok(())
    }

    pub fn request_escape_infinite_loop(&mut self) -> SpecResult<()> {
        let cursor = self
            .cursor
            .as_mut()
            .ok_or_else(|| ArrangerSpecError::InvalidState("播放器尚未启动".to_string()))?;
        cursor.escape_requested = true;
        Ok(())
    }

    pub fn preview_jump(
        &self,
        chain: &PlaylistChain,
        registry: &SectionRegistry,
        target_entry_id: PlaylistEntryId,
        quantize_grid: JumpQuantizeGrid,
        transition_mode: JumpTransitionMode,
    ) -> SpecResult<JumpPreviewPlan> {
        let cursor = self
            .cursor
            .as_ref()
            .ok_or_else(|| ArrangerSpecError::InvalidState("播放器尚未启动".to_string()))?;
        let target_idx = chain
            .index_of(target_entry_id)
            .ok_or(ArrangerSpecError::InvalidJumpTarget(target_entry_id.get()))?;
        let target_entry = &chain.entries()[target_idx];
        if !target_entry.is_playable() {
            return Err(ArrangerSpecError::InvalidJumpTarget(target_entry_id.get()));
        }
        let source_section = registry.get_required(cursor.section_id)?;
        let target_section = registry.get_required(target_entry.section_id)?;
        let trigger_local_tick = quantize_grid.compute_boundary_local_tick(
            cursor.local_tick,
            source_section,
            registry.ppq(),
        )?;
        let wait_ticks = trigger_local_tick.saturating_sub(cursor.local_tick);
        let fade_ticks = transition_mode
            .fade_ticks(source_section.tail_ticks)
            .min(trigger_local_tick);
        let target_local_tick = match transition_mode {
            JumpTransitionMode::BeatSyncedSlip => {
                let target_len = target_section.length_ticks().max(1);
                trigger_local_tick % target_len
            }
            _ => 0,
        };
        Ok(JumpPreviewPlan {
            source_entry_id: cursor.entry_id,
            source_section_id: cursor.section_id,
            target_entry_id: target_entry.id,
            target_section_id: target_entry.section_id,
            current_local_tick: cursor.local_tick,
            trigger_local_tick,
            wait_ticks,
            target_local_tick,
            fade_out_start_local_tick: trigger_local_tick.saturating_sub(fade_ticks),
            fade_duration_ticks: fade_ticks,
            quantize_grid,
            transition_mode,
        })
    }

    pub fn enqueue_jump(
        &mut self,
        chain: &PlaylistChain,
        registry: &SectionRegistry,
        target_entry_id: PlaylistEntryId,
        quantize_grid: Option<JumpQuantizeGrid>,
        transition_mode: Option<JumpTransitionMode>,
        priority: u8,
        cancelable: bool,
        reason: &str,
    ) -> SpecResult<PendingJumpRequest> {
        let grid = quantize_grid.unwrap_or(self.default_quantize);
        let mode = transition_mode.unwrap_or(self.default_transition);
        let preview = self.preview_jump(chain, registry, target_entry_id, grid, mode)?;
        if let Some(existing) = &self.pending_jump
            && existing.priority > priority
            && !existing.cancelable
        {
            return Err(ArrangerSpecError::InvalidState(
                "存在不可取消的更高优先级跳转请求".to_string(),
            ));
        }
        let req_id = JumpRequestId(self.next_request_id);
        self.next_request_id = self.next_request_id.saturating_add(1);
        let request = PendingJumpRequest {
            request_id: req_id,
            target_entry_id: preview.target_entry_id,
            target_section_id: preview.target_section_id,
            requested_at_local_tick: preview.current_local_tick,
            scheduled_at_local_tick: preview.trigger_local_tick,
            quantize_grid: grid,
            transition_mode: mode,
            priority,
            cancelable,
            reason: reason.trim().to_string(),
        };
        self.pending_jump = Some(request.clone());
        Ok(request)
    }

    pub fn cancel_pending_jump(&mut self, request_id: JumpRequestId) -> SpecResult<()> {
        match &self.pending_jump {
            Some(existing) if existing.request_id == request_id => {
                if !existing.cancelable {
                    return Err(ArrangerSpecError::InvalidState(
                        "当前跳转请求不可取消".to_string(),
                    ));
                }
                self.pending_jump = None;
                Ok(())
            }
            _ => Err(ArrangerSpecError::JumpNotFound(request_id.get())),
        }
    }

    pub fn clear_pending_jump(&mut self) {
        self.pending_jump = None;
    }

    pub fn advance_ticks(
        &mut self,
        chain: &PlaylistChain,
        registry: &SectionRegistry,
        delta_ticks: u64,
    ) -> SpecResult<Vec<JumpExecutionEvent>> {
        let mut events = Vec::new();
        let mut remaining = delta_ticks;

        loop {
            let Some(cursor_snapshot) = self.cursor.clone() else {
                return Err(ArrangerSpecError::InvalidState(
                    "播放器尚未启动".to_string(),
                ));
            };
            if cursor_snapshot.stopped {
                break;
            }
            let current_entry = chain.get_at(cursor_snapshot.entry_index).ok_or_else(|| {
                ArrangerSpecError::NotFound(format!("播放项 {}", cursor_snapshot.entry_id.get()))
            })?;
            let current_section = registry.get_required(current_entry.section_id)?;
            let section_len = current_section.length_ticks();

            if let Some(pending) = self.pending_jump.clone() {
                if cursor_snapshot.local_tick <= pending.scheduled_at_local_tick
                    && cursor_snapshot.local_tick.saturating_add(remaining)
                        >= pending.scheduled_at_local_tick
                {
                    let consumed = pending
                        .scheduled_at_local_tick
                        .saturating_sub(cursor_snapshot.local_tick);
                    remaining = remaining.saturating_sub(consumed);
                    self.pending_jump = None;
                    let target_idx = chain.index_of(pending.target_entry_id).ok_or(
                        ArrangerSpecError::InvalidJumpTarget(pending.target_entry_id.get()),
                    )?;
                    let target_entry = &chain.entries()[target_idx];
                    let target_section = registry.get_required(target_entry.section_id)?;
                    let target_local_tick = match pending.transition_mode {
                        JumpTransitionMode::BeatSyncedSlip => {
                            let target_len = target_section.length_ticks().max(1);
                            pending.scheduled_at_local_tick % target_len
                        }
                        _ => 0,
                    };
                    let fade_ticks = pending
                        .transition_mode
                        .fade_ticks(current_section.tail_ticks);
                    let event = JumpExecutionEvent {
                        request_id: Some(pending.request_id),
                        from_entry_id: cursor_snapshot.entry_id,
                        from_section_id: cursor_snapshot.section_id,
                        from_repeat_index: cursor_snapshot.repeat_index,
                        from_local_tick: pending.scheduled_at_local_tick,
                        to_entry_id: target_entry.id,
                        to_section_id: target_entry.section_id,
                        to_local_tick: target_local_tick,
                        transition_mode: pending.transition_mode,
                        fade_ticks,
                        trigger_label: if pending.reason.is_empty() {
                            pending.quantize_grid.display_name()
                        } else {
                            pending.reason
                        },
                    };
                    self.push_history(event.clone());
                    events.push(event);
                    self.cursor = Some(PlaybackCursorState {
                        entry_index: target_idx,
                        entry_id: target_entry.id,
                        section_id: target_entry.section_id,
                        repeat_index: 0,
                        local_tick: target_local_tick,
                        escape_requested: false,
                        stopped: false,
                    });
                    continue;
                }
            }

            let ticks_to_end = section_len.saturating_sub(cursor_snapshot.local_tick);
            if remaining < ticks_to_end {
                if let Some(cursor) = self.cursor.as_mut() {
                    cursor.local_tick = cursor.local_tick.saturating_add(remaining);
                }
                break;
            }

            remaining = remaining.saturating_sub(ticks_to_end);

            let should_repeat = match current_entry.repeat_policy {
                RepeatPolicy::Skip => false,
                RepeatPolicy::Once => false,
                RepeatPolicy::Count(count) => cursor_snapshot.repeat_index + 1 < count,
                RepeatPolicy::Infinite => !cursor_snapshot.escape_requested,
            };

            if should_repeat {
                let next_repeat = cursor_snapshot.repeat_index.saturating_add(1);
                let event = JumpExecutionEvent {
                    request_id: None,
                    from_entry_id: cursor_snapshot.entry_id,
                    from_section_id: cursor_snapshot.section_id,
                    from_repeat_index: cursor_snapshot.repeat_index,
                    from_local_tick: section_len,
                    to_entry_id: current_entry.id,
                    to_section_id: current_entry.section_id,
                    to_local_tick: 0,
                    transition_mode: self.default_transition,
                    fade_ticks: self
                        .default_transition
                        .fade_ticks(current_section.tail_ticks),
                    trigger_label: "段落重复".to_string(),
                };
                self.push_history(event.clone());
                events.push(event);
                self.cursor = Some(PlaybackCursorState {
                    entry_index: cursor_snapshot.entry_index,
                    entry_id: current_entry.id,
                    section_id: current_entry.section_id,
                    repeat_index: next_repeat,
                    local_tick: 0,
                    escape_requested: false,
                    stopped: false,
                });
                continue;
            }

            let rule_allowed = match &current_entry.jump_rule {
                Some(rule) => {
                    let count = self
                        .rule_trigger_counts
                        .get(&current_entry.id)
                        .copied()
                        .unwrap_or(0);
                    match rule.max_triggers {
                        Some(max_t) => count < max_t,
                        None => true,
                    }
                }
                None => false,
            };

            let next_idx_opt = if rule_allowed {
                self.rule_trigger_counts
                    .entry(current_entry.id)
                    .and_modify(|c| *c = c.saturating_add(1))
                    .or_insert(1);
                chain.resolve_next_index(cursor_snapshot.entry_index)
            } else {
                let mut fallback = None;
                for idx in (cursor_snapshot.entry_index + 1)..chain.entries().len() {
                    if chain.entries()[idx].is_playable() {
                        fallback = Some(idx);
                        break;
                    }
                }
                if fallback.is_none() && chain.loop_chain_after_end() {
                    fallback = chain.entries().iter().position(|e| e.is_playable());
                }
                fallback
            };

            match next_idx_opt {
                Some(next_idx) => {
                    let next_entry = &chain.entries()[next_idx];
                    let event = JumpExecutionEvent {
                        request_id: None,
                        from_entry_id: cursor_snapshot.entry_id,
                        from_section_id: cursor_snapshot.section_id,
                        from_repeat_index: cursor_snapshot.repeat_index,
                        from_local_tick: section_len,
                        to_entry_id: next_entry.id,
                        to_section_id: next_entry.section_id,
                        to_local_tick: 0,
                        transition_mode: self.default_transition,
                        fade_ticks: self
                            .default_transition
                            .fade_ticks(current_section.tail_ticks),
                        trigger_label: "链推进".to_string(),
                    };
                    self.push_history(event.clone());
                    events.push(event);
                    self.cursor = Some(PlaybackCursorState {
                        entry_index: next_idx,
                        entry_id: next_entry.id,
                        section_id: next_entry.section_id,
                        repeat_index: 0,
                        local_tick: 0,
                        escape_requested: false,
                        stopped: false,
                    });
                }
                None => {
                    if let Some(cursor) = self.cursor.as_mut() {
                        cursor.local_tick = section_len;
                        cursor.stopped = true;
                        cursor.escape_requested = false;
                    }
                    break;
                }
            }
        }

        Ok(events)
    }

    fn push_history(&mut self, event: JumpExecutionEvent) {
        if self.history.len() >= self.max_history {
            let remove_count = self.history.len() + 1 - self.max_history;
            self.history.drain(0..remove_count);
        }
        self.history.push(event);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FlattenMode {
    StrictLinear,
    PreserveTails,
    ConsolidateAdjacent,
    BoundedInfinite {
        max_repeats_per_infinite: u32,
        max_total_ticks: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlattenOptions {
    pub mode: FlattenMode,
    pub start_offset_tick: u64,
    pub include_muted_entries: bool,
    pub include_skipped_entries: bool,
    pub emit_section_markers: bool,
    pub emit_repeat_markers: bool,
    pub max_expanded_segments: usize,
    pub max_total_ticks: u64,
    pub apply_transpose_and_gain: bool,
    pub clip_tail_overlap_to_next: bool,
}

impl Default for FlattenOptions {
    fn default() -> Self {
        Self {
            mode: FlattenMode::StrictLinear,
            start_offset_tick: 0,
            include_muted_entries: true,
            include_skipped_entries: false,
            emit_section_markers: true,
            emit_repeat_markers: true,
            max_expanded_segments: default_max_expanded_segments(),
            max_total_ticks: default_max_total_ticks(),
            apply_transpose_and_gain: true,
            clip_tail_overlap_to_next: true,
        }
    }
}

impl FlattenOptions {
    pub fn bounded(max_repeats_per_infinite: u32, max_total_ticks: u64) -> SpecResult<Self> {
        if max_repeats_per_infinite == 0 {
            return Err(ArrangerSpecError::InvalidArgument(
                "无限循环展平最大重复次数必须大于零".to_string(),
            ));
        }
        if max_total_ticks == 0 {
            return Err(ArrangerSpecError::InvalidArgument(
                "展平最大总刻度数必须大于零".to_string(),
            ));
        }
        Ok(Self {
            mode: FlattenMode::BoundedInfinite {
                max_repeats_per_infinite,
                max_total_ticks,
            },
            max_total_ticks,
            ..Self::default()
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FlattenedMarkerKind {
    SectionStart,
    RepeatPass,
    TransitionCrossfade,
    InfiniteCapReached,
    ChainEnd,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlattenedMarker {
    pub id: MarkerId,
    pub tick: u64,
    pub label: String,
    pub kind: FlattenedMarkerKind,
    pub section_id: Option<SectionId>,
    pub entry_id: Option<PlaylistEntryId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlattenedSegment {
    pub linear_index: usize,
    pub source_entry_id: PlaylistEntryId,
    pub source_section_id: SectionId,
    pub section_name: String,
    pub section_role: SectionRole,
    pub repeat_index: u32,
    pub repeat_total: u32,
    pub linear_start_tick: u64,
    pub linear_end_tick: u64,
    pub source_start_tick: u64,
    pub source_end_tick: u64,
    pub effective_transpose_semitones: i8,
    pub effective_gain_db_milli: i32,
    pub muted: bool,
    pub fade_in_ticks: u64,
    pub fade_out_ticks: u64,
    pub tail_overlap_ticks: u64,
    pub clipped_to_budget: bool,
}

impl FlattenedSegment {
    pub fn linear_length_ticks(&self) -> u64 {
        self.linear_end_tick.saturating_sub(self.linear_start_tick)
    }

    pub fn contains_linear_tick(&self, tick: u64) -> bool {
        tick >= self.linear_start_tick && tick < self.linear_end_tick
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlattenedClipInstance {
    pub clip_ref_id: ClipRefId,
    pub source_entry_id: PlaylistEntryId,
    pub source_section_id: SectionId,
    pub repeat_index: u32,
    pub linear_start_tick: u64,
    pub linear_end_tick: u64,
    pub transpose_semitones: i8,
    pub gain_db_milli: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemappedSourcePosition {
    pub entry_id: PlaylistEntryId,
    pub section_id: SectionId,
    pub repeat_index: u32,
    pub source_tick: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlattenDiffReport {
    pub total_ticks_delta: i128,
    pub segment_count_delta: isize,
    pub added_section_ids: BTreeSet<SectionId>,
    pub removed_section_ids: BTreeSet<SectionId>,
    pub digest_changed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlattenedTimeline {
    pub chain_name: String,
    pub source_chain_version: u64,
    pub ppq: u64,
    pub start_offset_tick: u64,
    pub total_ticks: u64,
    pub total_duration_ms_estimate: u64,
    pub segments: Vec<FlattenedSegment>,
    pub markers: Vec<FlattenedMarker>,
    pub clip_instances: Vec<FlattenedClipInstance>,
    pub truncated_by_budget: bool,
    pub skipped_entry_count: usize,
    pub muted_entry_count: usize,
    pub infinite_entries_capped: usize,
    pub digest_fnv1a64: u64,
}

impl FlattenedTimeline {
    pub fn find_segment_at_tick(&self, linear_tick: u64) -> Option<&FlattenedSegment> {
        self.segments
            .iter()
            .find(|seg| seg.contains_linear_tick(linear_tick))
    }

    pub fn remap_linear_tick(&self, linear_tick: u64) -> Option<RemappedSourcePosition> {
        let seg = self.find_segment_at_tick(linear_tick)?;
        let offset = linear_tick.saturating_sub(seg.linear_start_tick);
        let source_tick = seg
            .source_start_tick
            .saturating_add(offset)
            .min(seg.source_end_tick);
        Some(RemappedSourcePosition {
            entry_id: seg.source_entry_id,
            section_id: seg.source_section_id,
            repeat_index: seg.repeat_index,
            source_tick,
        })
    }

    pub fn verify_contiguous(&self) -> bool {
        if self.segments.is_empty() {
            return true;
        }
        if self.segments[0].linear_start_tick != self.start_offset_tick {
            return false;
        }
        for window in self.segments.windows(2) {
            if window[0].linear_end_tick != window[1].linear_start_tick {
                return false;
            }
        }
        true
    }

    pub fn section_occurrence_counts(&self) -> BTreeMap<SectionId, usize> {
        let mut counts = BTreeMap::new();
        for seg in &self.segments {
            counts
                .entry(seg.source_section_id)
                .and_modify(|c| *c += 1)
                .or_insert(1);
        }
        counts
    }

    pub fn diff(&self, other: &Self) -> FlattenDiffReport {
        let lhs_sections: BTreeSet<SectionId> =
            self.segments.iter().map(|s| s.source_section_id).collect();
        let rhs_sections: BTreeSet<SectionId> =
            other.segments.iter().map(|s| s.source_section_id).collect();
        FlattenDiffReport {
            total_ticks_delta: i128::from(other.total_ticks) - i128::from(self.total_ticks),
            segment_count_delta: other.segments.len() as isize - self.segments.len() as isize,
            added_section_ids: rhs_sections.difference(&lhs_sections).copied().collect(),
            removed_section_ids: lhs_sections.difference(&rhs_sections).copied().collect(),
            digest_changed: self.digest_fnv1a64 != other.digest_fnv1a64,
        }
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(1_099_511_628_211);
    }
    hash
}

fn compute_timeline_digest(
    chain_name: &str,
    source_chain_version: u64,
    segments: &[FlattenedSegment],
) -> u64 {
    let mut hash = 14_695_981_039_346_656_037u64;
    hash = fnv1a_update(hash, chain_name.as_bytes());
    hash = fnv1a_update(hash, &source_chain_version.to_le_bytes());
    for seg in segments {
        hash = fnv1a_update(hash, &seg.source_entry_id.get().to_le_bytes());
        hash = fnv1a_update(hash, &seg.source_section_id.get().to_le_bytes());
        hash = fnv1a_update(hash, &seg.repeat_index.to_le_bytes());
        hash = fnv1a_update(hash, &seg.linear_start_tick.to_le_bytes());
        hash = fnv1a_update(hash, &seg.linear_end_tick.to_le_bytes());
        hash = fnv1a_update(hash, &[u8::from(seg.muted)]);
        hash = fnv1a_update(hash, &[seg.effective_transpose_semitones as u8]);
        hash = fnv1a_update(hash, &seg.effective_gain_db_milli.to_le_bytes());
    }
    hash
}

pub fn flatten_playlist_chain(
    registry: &SectionRegistry,
    chain: &PlaylistChain,
    options: &FlattenOptions,
) -> SpecResult<FlattenedTimeline> {
    if chain.is_empty() {
        return Err(ArrangerSpecError::ChainEmpty);
    }
    let effective_max_ticks = match options.mode {
        FlattenMode::BoundedInfinite {
            max_total_ticks, ..
        } => options.max_total_ticks.min(max_total_ticks),
        _ => options.max_total_ticks,
    };
    if effective_max_ticks == 0 {
        return Err(ArrangerSpecError::BudgetExceeded(
            "展平总刻度预算为零".to_string(),
        ));
    }

    let mut cursor_tick = options.start_offset_tick;
    let mut expanded_ticks = 0u64;
    let mut total_duration_ms = 0u64;
    let mut next_marker_id = 1u64;
    let mut segments: Vec<FlattenedSegment> = Vec::new();
    let mut markers: Vec<FlattenedMarker> = Vec::new();
    let mut clip_instances: Vec<FlattenedClipInstance> = Vec::new();
    let mut truncated_by_budget = false;
    let mut skipped_entry_count = 0usize;
    let mut muted_entry_count = 0usize;
    let mut infinite_entries_capped = 0usize;

    for entry in chain.entries() {
        if !entry.enabled || entry.repeat_policy.is_skipped() {
            skipped_entry_count += 1;
            if !options.include_skipped_entries {
                continue;
            }
        }

        let section = registry.get_required(entry.section_id)?;
        let section_len = section.length_ticks();
        if section_len == 0 {
            return Err(ArrangerSpecError::SectionEmpty(section.id.get()));
        }

        let muted = entry.is_effectively_muted(section.muted);
        if muted {
            muted_entry_count += 1;
            if !options.include_muted_entries {
                continue;
            }
        }

        let (repeat_total, capped_infinite) = match entry.repeat_policy {
            RepeatPolicy::Skip => {
                if options.include_skipped_entries {
                    (1u32, false)
                } else {
                    continue;
                }
            }
            RepeatPolicy::Once => (1u32, false),
            RepeatPolicy::Count(n) => (n, false),
            RepeatPolicy::Infinite => match options.mode {
                FlattenMode::BoundedInfinite {
                    max_repeats_per_infinite,
                    ..
                } => {
                    infinite_entries_capped += 1;
                    (max_repeats_per_infinite, true)
                }
                _ => return Err(ArrangerSpecError::InfiniteLoopUnbounded(entry.id.get())),
            },
        };

        for repeat_index in 0..repeat_total {
            if segments.len() >= options.max_expanded_segments {
                truncated_by_budget = true;
                break;
            }
            if expanded_ticks >= effective_max_ticks {
                truncated_by_budget = true;
                break;
            }
            let remaining_ticks = effective_max_ticks.saturating_sub(expanded_ticks);
            let clipped_to_budget = section_len > remaining_ticks;
            let seg_len = section_len.min(remaining_ticks);
            let linear_start = cursor_tick;
            let linear_end = linear_start.saturating_add(seg_len);

            let effective_transpose = if options.apply_transpose_and_gain {
                entry.transpose_semitones
            } else {
                0
            };
            let effective_gain = if options.apply_transpose_and_gain {
                entry.gain_db_milli
            } else {
                0
            };
            let tail_overlap = match options.mode {
                FlattenMode::PreserveTails => section.tail_ticks,
                _ => 0,
            };
            let fade_ticks = section.transition_fade_ticks.min(seg_len);

            let consolidated = matches!(options.mode, FlattenMode::ConsolidateAdjacent)
                && segments
                    .last()
                    .map(|prev| {
                        prev.source_section_id == section.id
                            && prev.source_entry_id == entry.id
                            && prev.muted == muted
                            && prev.effective_transpose_semitones == effective_transpose
                            && prev.effective_gain_db_milli == effective_gain
                            && prev.linear_end_tick == linear_start
                    })
                    .unwrap_or(false);

            if consolidated {
                if let Some(prev) = segments.last_mut() {
                    prev.linear_end_tick = linear_end;
                    prev.clipped_to_budget = prev.clipped_to_budget || clipped_to_budget;
                }
            } else {
                let linear_index = segments.len();
                segments.push(FlattenedSegment {
                    linear_index,
                    source_entry_id: entry.id,
                    source_section_id: section.id,
                    section_name: section.name.clone(),
                    section_role: section.role,
                    repeat_index,
                    repeat_total,
                    linear_start_tick: linear_start,
                    linear_end_tick: linear_end,
                    source_start_tick: section.start_tick,
                    source_end_tick: section.start_tick.saturating_add(seg_len),
                    effective_transpose_semitones: effective_transpose,
                    effective_gain_db_milli: effective_gain,
                    muted,
                    fade_in_ticks: fade_ticks,
                    fade_out_ticks: fade_ticks,
                    tail_overlap_ticks: tail_overlap,
                    clipped_to_budget,
                });
            }

            if options.emit_section_markers && repeat_index == 0 {
                markers.push(FlattenedMarker {
                    id: MarkerId(next_marker_id),
                    tick: linear_start,
                    label: section.name.clone(),
                    kind: FlattenedMarkerKind::SectionStart,
                    section_id: Some(section.id),
                    entry_id: Some(entry.id),
                });
                next_marker_id = next_marker_id.saturating_add(1);
            } else if options.emit_repeat_markers && repeat_index > 0 {
                markers.push(FlattenedMarker {
                    id: MarkerId(next_marker_id),
                    tick: linear_start,
                    label: format!("{} 第 {} 次重复", section.name, repeat_index + 1),
                    kind: FlattenedMarkerKind::RepeatPass,
                    section_id: Some(section.id),
                    entry_id: Some(entry.id),
                });
                next_marker_id = next_marker_id.saturating_add(1);
            }

            if fade_ticks > 0 && options.emit_section_markers {
                markers.push(FlattenedMarker {
                    id: MarkerId(next_marker_id),
                    tick: linear_end.saturating_sub(fade_ticks),
                    label: format!("{} 过渡淡变", section.name),
                    kind: FlattenedMarkerKind::TransitionCrossfade,
                    section_id: Some(section.id),
                    entry_id: Some(entry.id),
                });
                next_marker_id = next_marker_id.saturating_add(1);
            }

            for &clip_ref_id in &section.clip_refs {
                clip_instances.push(FlattenedClipInstance {
                    clip_ref_id,
                    source_entry_id: entry.id,
                    source_section_id: section.id,
                    repeat_index,
                    linear_start_tick: linear_start,
                    linear_end_tick: linear_end,
                    transpose_semitones: effective_transpose,
                    gain_db_milli: effective_gain,
                });
            }

            total_duration_ms = total_duration_ms.saturating_add(
                section
                    .tempo
                    .estimate_duration_ms(seg_len, registry.ppq())?,
            );
            cursor_tick = linear_end;
            expanded_ticks = expanded_ticks.saturating_add(seg_len);

            if clipped_to_budget {
                truncated_by_budget = true;
                break;
            }
        }

        if capped_infinite && options.emit_section_markers {
            markers.push(FlattenedMarker {
                id: MarkerId(next_marker_id),
                tick: cursor_tick,
                label: format!("{} 无限循环达到上限", section.name),
                kind: FlattenedMarkerKind::InfiniteCapReached,
                section_id: Some(section.id),
                entry_id: Some(entry.id),
            });
            next_marker_id = next_marker_id.saturating_add(1);
        }

        if truncated_by_budget {
            break;
        }
    }

    if options.emit_section_markers {
        markers.push(FlattenedMarker {
            id: MarkerId(next_marker_id),
            tick: cursor_tick,
            label: "播放链结束".to_string(),
            kind: FlattenedMarkerKind::ChainEnd,
            section_id: None,
            entry_id: None,
        });
    }

    let digest_fnv1a64 = compute_timeline_digest(&chain.name, chain.version, &segments);

    Ok(FlattenedTimeline {
        chain_name: chain.name.clone(),
        source_chain_version: chain.version,
        ppq: registry.ppq(),
        start_offset_tick: options.start_offset_tick,
        total_ticks: expanded_ticks,
        total_duration_ms_estimate: total_duration_ms,
        segments,
        markers,
        clip_instances,
        truncated_by_budget,
        skipped_entry_count,
        muted_entry_count,
        infinite_entries_capped,
        digest_fnv1a64,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArrangerSnapshot {
    pub id: SnapshotId,
    pub label: String,
    pub registry: SectionRegistry,
    pub chain: PlaylistChain,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArrangerSummary {
    pub section_count: usize,
    pub playlist_entry_count: usize,
    pub playable_entry_count: usize,
    pub has_infinite_loop: bool,
    pub snapshot_count: usize,
    pub chain_version: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArrangerEngine {
    pub registry: SectionRegistry,
    pub chain: PlaylistChain,
    pub scheduler: SeamlessJumpScheduler,
    snapshots: BTreeMap<SnapshotId, ArrangerSnapshot>,
    next_snapshot_id: u64,
    max_snapshots: usize,
}

impl ArrangerEngine {
    pub fn new(chain_name: &str, ppq: u64) -> SpecResult<Self> {
        Ok(Self {
            registry: SectionRegistry::new(ppq)?,
            chain: PlaylistChain::new(chain_name)?,
            scheduler: SeamlessJumpScheduler::new(
                JumpQuantizeGrid::Bar,
                JumpTransitionMode::HardCut,
            ),
            snapshots: BTreeMap::new(),
            next_snapshot_id: 1,
            max_snapshots: default_max_snapshots(),
        })
    }

    pub fn with_defaults(chain_name: &str) -> SpecResult<Self> {
        Self::new(chain_name, default_ppq())
    }

    pub fn save_snapshot(&mut self, label: &str) -> SnapshotId {
        let id = SnapshotId(self.next_snapshot_id);
        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        if self.snapshots.len() >= self.max_snapshots
            && let Some(oldest_id) = self.snapshots.keys().next().copied()
        {
            self.snapshots.remove(&oldest_id);
        }
        self.snapshots.insert(
            id,
            ArrangerSnapshot {
                id,
                label: label.trim().to_string(),
                registry: self.registry.clone(),
                chain: self.chain.clone(),
            },
        );
        id
    }

    pub fn restore_snapshot(&mut self, id: SnapshotId) -> SpecResult<()> {
        let snap = self
            .snapshots
            .get(&id)
            .ok_or(ArrangerSpecError::SnapshotNotFound(id.get()))?;
        self.registry = snap.registry.clone();
        self.chain = snap.chain.clone();
        self.scheduler.clear_pending_jump();
        Ok(())
    }

    pub fn snapshot_count(&self) -> usize {
        self.snapshots.len()
    }

    pub fn remove_snapshot(&mut self, id: SnapshotId) -> SpecResult<()> {
        if self.snapshots.remove(&id).is_none() {
            return Err(ArrangerSpecError::SnapshotNotFound(id.get()));
        }
        Ok(())
    }

    pub fn validate(&self) -> ChainValidationReport {
        self.chain.validate_against(&self.registry)
    }

    pub fn flatten(&self, options: &FlattenOptions) -> SpecResult<FlattenedTimeline> {
        flatten_playlist_chain(&self.registry, &self.chain, options)
    }

    pub fn summary(&self) -> ArrangerSummary {
        let playable_entry_count = self
            .chain
            .entries()
            .iter()
            .filter(|e| e.is_playable())
            .count();
        ArrangerSummary {
            section_count: self.registry.len(),
            playlist_entry_count: self.chain.len(),
            playable_entry_count,
            has_infinite_loop: self.chain.has_infinite_entry(),
            snapshot_count: self.snapshots.len(),
            chain_version: self.chain.version,
        }
    }
}

#[cfg(test)]
mod tests;
