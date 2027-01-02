use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnrollError {
    EmptyScore,
    InvalidBarNumber {
        bar: u32,
    },
    BarSequenceMismatch {
        expected: u32,
        actual: u32,
    },
    InvalidBarDuration {
        bar: u32,
    },
    InvalidRepeatCount {
        bar: u32,
        times: u8,
    },
    InvalidEndingPass {
        bar: u32,
        pass: u8,
    },
    EmptyEndingPasses {
        bar: u32,
    },
    MissingSegno,
    DuplicateSegno {
        bar: u32,
    },
    MissingCodaTarget,
    DuplicateCodaTarget {
        bar: u32,
    },
    MissingToCoda {
        jump_bar: u32,
    },
    MissingFine,
    DuplicateFine {
        bar: u32,
    },
    InvalidMaxJumps {
        value: usize,
    },
    InvalidMaxUnrollBars {
        value: usize,
    },
    JumpLimitExceeded {
        limit: usize,
        bar: u32,
    },
    StepLimitExceeded {
        limit: usize,
        bar: u32,
    },
    UnmatchedRepeatEnd {
        bar: u32,
    },
    TimelineOverflow,
    PlaybackBarOutOfRange {
        playback_bar: u32,
    },
    LogicalBarNotFound {
        logical_bar: u32,
    },
    OccurrenceOutOfRange {
        logical_bar: u32,
        occurrence: usize,
        available: usize,
    },
    SelfReferencingToCoda {
        bar: u32,
    },
}

impl UnrollError {
    pub fn message(&self) -> String {
        match self {
            Self::EmptyScore => "乐谱小节列表不能为空".to_string(),
            Self::InvalidBarNumber { bar } => {
                format!("非法逻辑小节号 {bar}，小节号必须从 1 开始")
            }
            Self::BarSequenceMismatch { expected, actual } => {
                format!("逻辑小节号不连续或未排序：期望第 {expected} 小节，实际为第 {actual} 小节")
            }
            Self::InvalidBarDuration { bar } => {
                format!("第 {bar} 小节时值必须大于 0 tick")
            }
            Self::InvalidRepeatCount { bar, times } => {
                format!("第 {bar} 小节右反复次数非法：{times}，至少需要为 2")
            }
            Self::InvalidEndingPass { bar, pass } => {
                format!("第 {bar} 小节房子号非法：{pass}，必须从 1 开始")
            }
            Self::EmptyEndingPasses { bar } => {
                format!("第 {bar} 小节房子记号未指定任何遍数")
            }
            Self::MissingSegno => "乐谱包含 D.S. 跳转指令，但缺少 Segno 记号".to_string(),
            Self::DuplicateSegno { bar } => {
                format!("第 {bar} 小节存在重复的 Segno 记号")
            }
            Self::MissingCodaTarget => "乐谱包含 al Coda 指令，但缺少 Coda 目标小节".to_string(),
            Self::DuplicateCodaTarget { bar } => {
                format!("第 {bar} 小节存在重复的 Coda 目标记号")
            }
            Self::MissingToCoda { jump_bar } => {
                format!("第 {jump_bar} 小节的 al Coda 指令缺少对应的 To Coda 跳转记号")
            }
            Self::MissingFine => "乐谱包含 al Fine 指令，但缺少 Fine 终止记号".to_string(),
            Self::DuplicateFine { bar } => {
                format!("第 {bar} 小节存在重复的 Fine 终止记号")
            }
            Self::InvalidMaxJumps { value } => {
                format!("最大跳转次数上限非法：{value}，必须大于 0")
            }
            Self::InvalidMaxUnrollBars { value } => {
                format!("最大展开小节数上限非法：{value}，必须大于 0")
            }
            Self::JumpLimitExceeded { limit, bar } => {
                format!("第 {bar} 小节触发跳转次数超过上限 {limit}，疑似存在死循环")
            }
            Self::StepLimitExceeded { limit, bar } => {
                format!("第 {bar} 小节处展开小节总数超过上限 {limit}，已终止以防失控")
            }
            Self::UnmatchedRepeatEnd { bar } => {
                format!("第 {bar} 小节的右反复小节线未找到匹配的左反复小节线")
            }
            Self::TimelineOverflow => "展开时间线 tick 计数发生算术溢出".to_string(),
            Self::PlaybackBarOutOfRange { playback_bar } => {
                format!("演奏小节号 {playback_bar} 超出已展开时间线范围")
            }
            Self::LogicalBarNotFound { logical_bar } => {
                format!("展开时间线中未找到逻辑小节号 {logical_bar}")
            }
            Self::OccurrenceOutOfRange {
                logical_bar,
                occurrence,
                available,
            } => {
                format!(
                    "逻辑小节 {logical_bar} 的第 {occurrence} 次出现越界，实际共出现 {available} 次"
                )
            }
            Self::SelfReferencingToCoda { bar } => {
                format!("第 {bar} 小节的 To Coda 目标指向自身或重复回退，无法收敛")
            }
        }
    }
}

impl fmt::Display for UnrollError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl Error for UnrollError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JumpDirective {
    DaCapo,
    DaCapoAlFine,
    DaCapoAlCoda,
    DalSegno,
    DalSegnoAlFine,
    DalSegnoAlCoda,
}

impl JumpDirective {
    pub fn label(self) -> &'static str {
        match self {
            Self::DaCapo => "D.C.",
            Self::DaCapoAlFine => "D.C. al Fine",
            Self::DaCapoAlCoda => "D.C. al Coda",
            Self::DalSegno => "D.S.",
            Self::DalSegnoAlFine => "D.S. al Fine",
            Self::DalSegnoAlCoda => "D.S. al Coda",
        }
    }

    pub fn requires_segno(self) -> bool {
        matches!(
            self,
            Self::DalSegno | Self::DalSegnoAlFine | Self::DalSegnoAlCoda
        )
    }

    pub fn requires_fine(self) -> bool {
        matches!(self, Self::DaCapoAlFine | Self::DalSegnoAlFine)
    }

    pub fn requires_coda(self) -> bool {
        matches!(self, Self::DaCapoAlCoda | Self::DalSegnoAlCoda)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoltaEnding {
    pub passes: BTreeSet<u8>,
}

impl VoltaEnding {
    pub fn single(pass: u8) -> Self {
        let mut passes = BTreeSet::new();
        passes.insert(pass);
        Self { passes }
    }

    pub fn from_passes(values: &[u8]) -> Self {
        let mut passes = BTreeSet::new();
        for &value in values {
            passes.insert(value);
        }
        Self { passes }
    }

    pub fn matches(&self, pass: u8) -> bool {
        self.passes.contains(&pass)
    }

    pub fn highest_pass(&self) -> Option<u8> {
        self.passes.iter().next_back().copied()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreBarSpec {
    pub logical_bar: u32,
    pub duration_ticks: u64,
    pub start_repeat: bool,
    pub end_repeat_times: Option<u8>,
    pub is_segno: bool,
    pub is_coda_target: bool,
    pub is_to_coda: bool,
    pub is_fine: bool,
    pub jump: Option<JumpDirective>,
    pub volta: Option<VoltaEnding>,
}

impl ScoreBarSpec {
    pub fn new(logical_bar: u32, duration_ticks: u64) -> Self {
        Self {
            logical_bar,
            duration_ticks,
            start_repeat: false,
            end_repeat_times: None,
            is_segno: false,
            is_coda_target: false,
            is_to_coda: false,
            is_fine: false,
            jump: None,
            volta: None,
        }
    }

    pub fn with_start_repeat(mut self) -> Self {
        self.start_repeat = true;
        self
    }

    pub fn with_end_repeat(mut self, times: u8) -> Self {
        self.end_repeat_times = Some(times);
        self
    }

    pub fn with_segno(mut self) -> Self {
        self.is_segno = true;
        self
    }

    pub fn with_coda_target(mut self) -> Self {
        self.is_coda_target = true;
        self
    }

    pub fn with_to_coda(mut self) -> Self {
        self.is_to_coda = true;
        self
    }

    pub fn with_fine(mut self) -> Self {
        self.is_fine = true;
        self
    }

    pub fn with_jump(mut self, directive: JumpDirective) -> Self {
        self.jump = Some(directive);
        self
    }

    pub fn with_volta(mut self, volta: VoltaEnding) -> Self {
        self.volta = Some(volta);
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnrollConfig {
    pub no_repeat_on_dc: bool,
    pub max_jumps: usize,
    pub max_unroll_bars: usize,
    pub allow_unpaired_end_repeat_to_start: bool,
}

impl Default for UnrollConfig {
    fn default() -> Self {
        Self {
            no_repeat_on_dc: true,
            max_jumps: 32,
            max_unroll_bars: 4096,
            allow_unpaired_end_repeat_to_start: true,
        }
    }
}

impl UnrollConfig {
    pub fn validate(&self) -> Result<(), UnrollError> {
        if self.max_jumps == 0 {
            return Err(UnrollError::InvalidMaxJumps {
                value: self.max_jumps,
            });
        }
        if self.max_unroll_bars == 0 {
            return Err(UnrollError::InvalidMaxUnrollBars {
                value: self.max_unroll_bars,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayPassKind {
    Initial,
    RepeatPass { repeat_pass_index: u8 },
    AfterJump { jump_kind: JumpDirective },
    CodaSection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnrolledBarEntry {
    pub timeline_index: usize,
    pub playback_bar: u32,
    pub logical_bar: u32,
    pub start_tick: u64,
    pub end_tick: u64,
    pub pass_kind: PlayPassKind,
    pub occurrence_of_logical_bar: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpEventKind {
    RepeatBarlineBackward,
    DaCapoJump,
    DalSegnoJump,
    ToCodaJump,
    FineStop,
    VoltaSkip,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpEvent {
    pub step_index: usize,
    pub from_bar: u32,
    pub to_bar: Option<u32>,
    pub kind: JumpEventKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnrolledTimeline {
    pub entries: Vec<UnrolledBarEntry>,
    pub jump_events: Vec<JumpEvent>,
    pub total_ticks: u64,
    pub total_playback_bars: usize,
    pub total_jumps: usize,
    pub fingerprint: String,
    playback_to_logical: BTreeMap<u32, u32>,
    logical_to_playback: BTreeMap<u32, Vec<u32>>,
    logical_to_timeline_indices: BTreeMap<u32, Vec<usize>>,
}

impl UnrolledTimeline {
    pub fn logical_bars(&self) -> Vec<u32> {
        self.entries.iter().map(|entry| entry.logical_bar).collect()
    }

    pub fn logical_bar_for_playback(&self, playback_bar: u32) -> Option<u32> {
        self.playback_to_logical.get(&playback_bar).copied()
    }

    pub fn playback_bars_for_logical(&self, logical_bar: u32) -> &[u32] {
        match self.logical_to_playback.get(&logical_bar) {
            Some(list) => list.as_slice(),
            None => &[],
        }
    }

    pub fn timeline_indices_for_logical(&self, logical_bar: u32) -> &[usize] {
        match self.logical_to_timeline_indices.get(&logical_bar) {
            Some(list) => list.as_slice(),
            None => &[],
        }
    }

    pub fn remap_playback_to_logical(&self, playback_bar: u32) -> Result<u32, UnrollError> {
        self.logical_bar_for_playback(playback_bar)
            .ok_or(UnrollError::PlaybackBarOutOfRange { playback_bar })
    }

    pub fn remap_logical_occurrence(
        &self,
        logical_bar: u32,
        occurrence: usize,
    ) -> Result<u32, UnrollError> {
        let list = self
            .logical_to_playback
            .get(&logical_bar)
            .ok_or(UnrollError::LogicalBarNotFound { logical_bar })?;
        if occurrence == 0 || occurrence > list.len() {
            return Err(UnrollError::OccurrenceOutOfRange {
                logical_bar,
                occurrence,
                available: list.len(),
            });
        }
        Ok(list[occurrence - 1])
    }

    pub fn entry_at_tick(&self, tick: u64) -> Option<&UnrolledBarEntry> {
        if self.entries.is_empty() || tick >= self.total_ticks {
            return None;
        }
        let mut lo = 0usize;
        let mut hi = self.entries.len();
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let entry = &self.entries[mid];
            if tick < entry.start_tick {
                hi = mid;
            } else if tick >= entry.end_tick {
                lo = mid + 1;
            } else {
                return Some(entry);
            }
        }
        None
    }

    pub fn logical_bar_at_tick(&self, tick: u64) -> Option<u32> {
        self.entry_at_tick(tick).map(|entry| entry.logical_bar)
    }

    pub fn first_tick_for_logical(&self, logical_bar: u32) -> Option<u64> {
        let indices = self.logical_to_timeline_indices.get(&logical_bar)?;
        let first = *indices.first()?;
        self.entries.get(first).map(|entry| entry.start_tick)
    }

    pub fn ticks_for_logical(&self, logical_bar: u32) -> Vec<(u64, u64)> {
        match self.logical_to_timeline_indices.get(&logical_bar) {
            Some(indices) => indices
                .iter()
                .filter_map(|&idx| {
                    self.entries
                        .get(idx)
                        .map(|entry| (entry.start_tick, entry.end_tick))
                })
                .collect(),
            None => Vec::new(),
        }
    }

    pub fn playback_map(&self) -> &BTreeMap<u32, u32> {
        &self.playback_to_logical
    }

    pub fn logical_map(&self) -> &BTreeMap<u32, Vec<u32>> {
        &self.logical_to_playback
    }
}

struct ValidatedMarkers {
    segno_idx: Option<usize>,
    coda_idx: Option<usize>,
    fine_idx: Option<usize>,
    to_coda_indices: Vec<usize>,
    repeat_pairs: BTreeMap<usize, Option<usize>>,
}

fn validate_score(
    bars: &[ScoreBarSpec],
    config: &UnrollConfig,
) -> Result<ValidatedMarkers, UnrollError> {
    config.validate()?;
    if bars.is_empty() {
        return Err(UnrollError::EmptyScore);
    }

    let mut segno_idx: Option<usize> = None;
    let mut coda_idx: Option<usize> = None;
    let mut fine_idx: Option<usize> = None;
    let mut to_coda_indices: Vec<usize> = Vec::new();
    let mut repeat_starts: Vec<usize> = Vec::new();
    let mut repeat_pairs: BTreeMap<usize, Option<usize>> = BTreeMap::new();
    let mut jump_indices: Vec<(usize, JumpDirective)> = Vec::new();

    for (idx, bar) in bars.iter().enumerate() {
        if bar.logical_bar == 0 {
            return Err(UnrollError::InvalidBarNumber {
                bar: bar.logical_bar,
            });
        }
        let expected = (idx as u32)
            .checked_add(1)
            .ok_or(UnrollError::TimelineOverflow)?;
        if bar.logical_bar != expected {
            return Err(UnrollError::BarSequenceMismatch {
                expected,
                actual: bar.logical_bar,
            });
        }
        if bar.duration_ticks == 0 {
            return Err(UnrollError::InvalidBarDuration {
                bar: bar.logical_bar,
            });
        }
        if let Some(times) = bar.end_repeat_times
            && times < 2
        {
            return Err(UnrollError::InvalidRepeatCount {
                bar: bar.logical_bar,
                times,
            });
        }
        if let Some(volta) = &bar.volta {
            if volta.passes.is_empty() {
                return Err(UnrollError::EmptyEndingPasses {
                    bar: bar.logical_bar,
                });
            }
            for &pass in &volta.passes {
                if pass == 0 {
                    return Err(UnrollError::InvalidEndingPass {
                        bar: bar.logical_bar,
                        pass,
                    });
                }
            }
        }

        if bar.is_segno {
            if segno_idx.is_some() {
                return Err(UnrollError::DuplicateSegno {
                    bar: bar.logical_bar,
                });
            }
            segno_idx = Some(idx);
        }
        if bar.is_coda_target {
            if coda_idx.is_some() {
                return Err(UnrollError::DuplicateCodaTarget {
                    bar: bar.logical_bar,
                });
            }
            coda_idx = Some(idx);
        }
        if bar.is_fine {
            if fine_idx.is_some() {
                return Err(UnrollError::DuplicateFine {
                    bar: bar.logical_bar,
                });
            }
            fine_idx = Some(idx);
        }
        if bar.is_to_coda {
            to_coda_indices.push(idx);
        }

        if bar.start_repeat {
            repeat_starts.push(idx);
        }
        if bar.end_repeat_times.is_some() {
            let start_opt = repeat_starts.pop();
            if start_opt.is_none() && !config.allow_unpaired_end_repeat_to_start {
                return Err(UnrollError::UnmatchedRepeatEnd {
                    bar: bar.logical_bar,
                });
            }
            repeat_pairs.insert(idx, start_opt);
        }

        if let Some(dir) = bar.jump {
            jump_indices.push((idx, dir));
        }
    }

    for (idx, dir) in jump_indices {
        let jump_bar = bars[idx].logical_bar;
        if dir.requires_segno() && segno_idx.is_none() {
            return Err(UnrollError::MissingSegno);
        }
        if dir.requires_fine() && fine_idx.is_none() {
            return Err(UnrollError::MissingFine);
        }
        if dir.requires_coda() {
            let target = coda_idx.ok_or(UnrollError::MissingCodaTarget)?;
            if to_coda_indices.is_empty() {
                return Err(UnrollError::MissingToCoda { jump_bar });
            }
            for &tc_idx in &to_coda_indices {
                if tc_idx == target {
                    return Err(UnrollError::SelfReferencingToCoda {
                        bar: bars[tc_idx].logical_bar,
                    });
                }
            }
        }
    }

    Ok(ValidatedMarkers {
        segno_idx,
        coda_idx,
        fine_idx,
        to_coda_indices,
        repeat_pairs,
    })
}

fn enclosing_end_repeat_for_volta(
    bars: &[ScoreBarSpec],
    idx: usize,
    repeat_pairs: &BTreeMap<usize, Option<usize>>,
) -> Option<usize> {
    for (&end_idx, &start_opt) in repeat_pairs {
        let start_idx = start_opt.unwrap_or(0);
        if idx >= start_idx && idx <= end_idx && bars[end_idx].end_repeat_times.is_some() {
            return Some(end_idx);
        }
    }
    None
}

fn compute_fingerprint(entries: &[UnrolledBarEntry], total_jumps: usize) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    let prime: u64 = 0x100000001b3;
    for entry in entries {
        for byte in entry.playback_bar.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
        for byte in entry.logical_bar.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
        for byte in entry.start_tick.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
        for byte in entry.end_tick.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
    }
    for byte in (total_jumps as u64).to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(prime);
    }
    format!("score-unroll-v1:{hash:016x}")
}

fn record_jump(total_jumps: &mut usize, max_jumps: usize, bar: u32) -> Result<(), UnrollError> {
    *total_jumps = total_jumps
        .checked_add(1)
        .ok_or(UnrollError::JumpLimitExceeded {
            limit: max_jumps,
            bar,
        })?;
    if *total_jumps > max_jumps {
        return Err(UnrollError::JumpLimitExceeded {
            limit: max_jumps,
            bar,
        });
    }
    Ok(())
}

pub fn unroll_score(
    bars: &[ScoreBarSpec],
    config: &UnrollConfig,
) -> Result<UnrolledTimeline, UnrollError> {
    let markers = validate_score(bars, config)?;
    let _ = (&markers.fine_idx, &markers.to_coda_indices);

    let mut entries: Vec<UnrolledBarEntry> = Vec::new();
    let mut jump_events: Vec<JumpEvent> = Vec::new();
    let mut playback_to_logical: BTreeMap<u32, u32> = BTreeMap::new();
    let mut logical_to_playback: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut logical_to_timeline_indices: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    let mut logical_occurrences: BTreeMap<u32, u32> = BTreeMap::new();

    let mut repeat_taken: BTreeMap<usize, u8> = BTreeMap::new();
    let mut consumed_once_jumps: BTreeSet<usize> = BTreeSet::new();

    let mut current_tick: u64 = 0;
    let mut total_jumps: usize = 0;
    let mut idx: usize = 0;

    let mut in_jump_pass = false;
    let mut active_jump: Option<JumpDirective> = None;
    let mut pending_fine = false;
    let mut pending_coda = false;
    let mut in_coda = false;
    let mut trailing_volta_pass: Option<u8> = None;

    while idx < bars.len() {
        let bar = &bars[idx];

        let enclosing_end_opt = enclosing_end_repeat_for_volta(bars, idx, &markers.repeat_pairs);
        let repeat_pass_number: u8 = enclosing_end_opt
            .and_then(|end_idx| repeat_taken.get(&end_idx).copied())
            .unwrap_or(0)
            .saturating_add(1);

        if let Some(volta) = &bar.volta {
            let effective_pass = if let Some(end_idx) = enclosing_end_opt {
                if in_jump_pass && config.no_repeat_on_dc {
                    bars[end_idx].end_repeat_times.unwrap_or(repeat_pass_number)
                } else {
                    repeat_pass_number
                }
            } else {
                trailing_volta_pass.unwrap_or(repeat_pass_number)
            };

            if !volta.matches(effective_pass) {
                let mut skip_it = true;
                if in_jump_pass && config.no_repeat_on_dc {
                    let has_matching_after = enclosing_end_opt
                        .map(|end_idx| {
                            (idx..=end_idx).any(|probe| {
                                bars[probe]
                                    .volta
                                    .as_ref()
                                    .is_some_and(|v| v.matches(effective_pass))
                            })
                        })
                        .unwrap_or(false);
                    if !has_matching_after && volta.highest_pass() == Some(effective_pass) {
                        skip_it = false;
                    }
                }
                if skip_it {
                    if let Some(end_times) = bar.end_repeat_times {
                        trailing_volta_pass = Some(end_times);
                    }
                    jump_events.push(JumpEvent {
                        step_index: entries.len(),
                        from_bar: bar.logical_bar,
                        to_bar: bars.get(idx + 1).map(|next| next.logical_bar),
                        kind: JumpEventKind::VoltaSkip,
                    });
                    idx += 1;
                    continue;
                }
            }
        } else {
            trailing_volta_pass = None;
        }

        if entries.len() >= config.max_unroll_bars {
            return Err(UnrollError::StepLimitExceeded {
                limit: config.max_unroll_bars,
                bar: bar.logical_bar,
            });
        }

        let end_tick = current_tick
            .checked_add(bar.duration_ticks)
            .ok_or(UnrollError::TimelineOverflow)?;

        let timeline_index = entries.len();
        let playback_bar = (timeline_index as u32)
            .checked_add(1)
            .ok_or(UnrollError::TimelineOverflow)?;

        let occ_entry = logical_occurrences.entry(bar.logical_bar).or_insert(0);
        *occ_entry = occ_entry
            .checked_add(1)
            .ok_or(UnrollError::TimelineOverflow)?;
        let occurrence_of_logical_bar = *occ_entry;

        let pass_kind = if in_coda {
            PlayPassKind::CodaSection
        } else if in_jump_pass {
            match active_jump {
                Some(jump_kind) => PlayPassKind::AfterJump { jump_kind },
                None => PlayPassKind::Initial,
            }
        } else if repeat_pass_number > 1 {
            PlayPassKind::RepeatPass {
                repeat_pass_index: repeat_pass_number,
            }
        } else {
            PlayPassKind::Initial
        };

        entries.push(UnrolledBarEntry {
            timeline_index,
            playback_bar,
            logical_bar: bar.logical_bar,
            start_tick: current_tick,
            end_tick,
            pass_kind,
            occurrence_of_logical_bar,
        });
        playback_to_logical.insert(playback_bar, bar.logical_bar);
        logical_to_playback
            .entry(bar.logical_bar)
            .or_default()
            .push(playback_bar);
        logical_to_timeline_indices
            .entry(bar.logical_bar)
            .or_default()
            .push(timeline_index);
        current_tick = end_tick;

        if in_jump_pass && pending_fine && bar.is_fine {
            jump_events.push(JumpEvent {
                step_index: timeline_index,
                from_bar: bar.logical_bar,
                to_bar: None,
                kind: JumpEventKind::FineStop,
            });
            break;
        }

        if in_jump_pass && pending_coda && bar.is_to_coda {
            let target_idx = markers.coda_idx.ok_or(UnrollError::MissingCodaTarget)?;
            record_jump(&mut total_jumps, config.max_jumps, bar.logical_bar)?;
            jump_events.push(JumpEvent {
                step_index: timeline_index,
                from_bar: bar.logical_bar,
                to_bar: Some(bars[target_idx].logical_bar),
                kind: JumpEventKind::ToCodaJump,
            });
            pending_coda = false;
            in_coda = true;
            trailing_volta_pass = None;
            idx = target_idx;
            continue;
        }

        if let Some(end_times) = bar.end_repeat_times {
            let should_suppress_repeat = in_jump_pass && config.no_repeat_on_dc;
            let done = repeat_taken.get(&idx).copied().unwrap_or(0);
            if !should_suppress_repeat && done.saturating_add(1) < end_times {
                let target_idx = markers
                    .repeat_pairs
                    .get(&idx)
                    .copied()
                    .flatten()
                    .unwrap_or(0);
                record_jump(&mut total_jumps, config.max_jumps, bar.logical_bar)?;
                repeat_taken.insert(idx, done.saturating_add(1));

                let inner_keys: Vec<usize> = repeat_taken
                    .keys()
                    .copied()
                    .filter(|&k| k >= target_idx && k < idx)
                    .collect();
                for inner_key in inner_keys {
                    repeat_taken.remove(&inner_key);
                }

                jump_events.push(JumpEvent {
                    step_index: timeline_index,
                    from_bar: bar.logical_bar,
                    to_bar: Some(bars[target_idx].logical_bar),
                    kind: JumpEventKind::RepeatBarlineBackward,
                });
                idx = target_idx;
                continue;
            } else {
                repeat_taken.remove(&idx);
                trailing_volta_pass = Some(end_times);
            }
        }

        if let Some(dir) = bar.jump {
            let is_once_only_plain_jump =
                matches!(dir, JumpDirective::DaCapo | JumpDirective::DalSegno);
            let skip_plain_repeat = is_once_only_plain_jump && consumed_once_jumps.contains(&idx);
            if !skip_plain_repeat {
                if is_once_only_plain_jump {
                    consumed_once_jumps.insert(idx);
                }
                let (target_idx, event_kind) = if dir.requires_segno() {
                    let s_idx = markers.segno_idx.ok_or(UnrollError::MissingSegno)?;
                    (s_idx, JumpEventKind::DalSegnoJump)
                } else {
                    (0, JumpEventKind::DaCapoJump)
                };

                record_jump(&mut total_jumps, config.max_jumps, bar.logical_bar)?;
                if !config.no_repeat_on_dc {
                    repeat_taken.clear();
                }

                in_jump_pass = true;
                active_jump = Some(dir);
                pending_fine = dir.requires_fine();
                pending_coda = dir.requires_coda();
                in_coda = false;
                trailing_volta_pass = None;

                jump_events.push(JumpEvent {
                    step_index: timeline_index,
                    from_bar: bar.logical_bar,
                    to_bar: Some(bars[target_idx].logical_bar),
                    kind: event_kind,
                });
                idx = target_idx;
                continue;
            }
        }

        idx += 1;
    }

    let total_playback_bars = entries.len();
    let fingerprint = compute_fingerprint(&entries, total_jumps);

    Ok(UnrolledTimeline {
        entries,
        jump_events,
        total_ticks: current_tick,
        total_playback_bars,
        total_jumps,
        fingerprint,
        playback_to_logical,
        logical_to_playback,
        logical_to_timeline_indices,
    })
}

pub fn build_playback_to_logical_map(timeline: &UnrolledTimeline) -> BTreeMap<u32, u32> {
    timeline.playback_to_logical.clone()
}

pub fn build_logical_to_playback_map(timeline: &UnrolledTimeline) -> BTreeMap<u32, Vec<u32>> {
    timeline.logical_to_playback.clone()
}

#[cfg(test)]
mod tests;
