use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StaffVoiceId {
    pub part_id: u32,
    pub staff_index: u8,
    pub voice_index: u8,
}

impl StaffVoiceId {
    pub fn new(part_id: u32, staff_index: u8, voice_index: u8) -> Self {
        Self {
            part_id,
            staff_index,
            voice_index,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpelledPitch {
    pub midi_note: u8,
    pub step: char,
    pub alter: i8,
    pub octave: i8,
}

impl SpelledPitch {
    pub fn is_valid(&self) -> bool {
        let valid_step = matches!(self.step, 'C' | 'D' | 'E' | 'F' | 'G' | 'A' | 'B');
        let valid_midi = self.midi_note <= 127;
        let valid_alter = (-2..=2).contains(&self.alter);
        let valid_octave = (-1..=9).contains(&self.octave);
        valid_step && valid_midi && valid_alter && valid_octave
    }

    pub fn matches_spelling(&self, other: &Self) -> bool {
        self.midi_note == other.midi_note
            && self.step == other.step
            && self.alter == other.alter
            && self.octave == other.octave
    }

    pub fn matches_midi_only(&self, other: &Self) -> bool {
        self.midi_note == other.midi_note
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TieFlag {
    None,
    Start,
    Stop,
    Continue,
}

impl TieFlag {
    pub fn has_stop(self) -> bool {
        matches!(self, Self::Stop | Self::Continue)
    }

    pub fn has_start(self) -> bool {
        matches!(self, Self::Start | Self::Continue)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TieDirection {
    Auto,
    Up,
    Down,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteSlice {
    pub slice_id: u64,
    pub measure_index: u32,
    pub start_tick_in_measure: u64,
    pub duration_ticks: u64,
    pub absolute_start_tick: u64,
    pub pitch: SpelledPitch,
    pub voice: StaffVoiceId,
    pub tie_flag: TieFlag,
    pub tie_direction: TieDirection,
    pub source_note_id: Option<u64>,
}

impl NoteSlice {
    pub fn absolute_end_tick(&self) -> Option<u64> {
        self.absolute_start_tick.checked_add(self.duration_ticks)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TieChainPolicy {
    pub allow_cross_measure: bool,
    pub allow_cross_staff: bool,
    pub allow_cross_voice: bool,
    pub allow_enharmonic_match: bool,
    pub max_gap_ticks: u64,
    pub max_chain_segments: usize,
    pub require_source_note_consistency: bool,
}

impl Default for TieChainPolicy {
    fn default() -> Self {
        Self {
            allow_cross_measure: true,
            allow_cross_staff: false,
            allow_cross_voice: false,
            allow_enharmonic_match: false,
            max_gap_ticks: 0,
            max_chain_segments: 64,
            require_source_note_consistency: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TieChainViolationCode {
    InvalidPolicy,
    DuplicateSliceId,
    InvalidPitch,
    ZeroDuration,
    TickOverflow,
    DanglingTieStop,
    UnclosedTieStart,
    PitchMismatch,
    EnharmonicMismatch,
    VoiceMismatch,
    StaffMismatch,
    PartMismatch,
    CrossMeasureDisallowed,
    DiscontinuousTiming,
    SourceNoteConflict,
    ChainSegmentLimitExceeded,
    SystemBreakEndpointInvalid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TieChainError {
    pub code: TieChainViolationCode,
    pub slice_id: Option<u64>,
    pub message: String,
}

impl TieChainError {
    pub fn new(code: TieChainViolationCode, slice_id: Option<u64>, message: String) -> Self {
        Self {
            code,
            slice_id,
            message,
        }
    }
}

impl fmt::Display for TieChainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.slice_id {
            Some(id) => write!(f, "[切片 {}] {}", id, self.message),
            None => write!(f, "{}", self.message),
        }
    }
}

impl std::error::Error for TieChainError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainedNote {
    pub chain_id: u64,
    pub root_slice_id: u64,
    pub slice_ids: Vec<u64>,
    pub voice: StaffVoiceId,
    pub pitch: SpelledPitch,
    pub start_measure: u32,
    pub end_measure: u32,
    pub absolute_start_tick: u64,
    pub total_duration_ticks: u64,
    pub crosses_measure_boundary: bool,
    pub segment_count: usize,
    pub source_note_id: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemBreakTieSegment {
    pub chain_id: u64,
    pub from_slice_id: u64,
    pub to_slice_id: u64,
    pub from_system: u32,
    pub to_system: u32,
    pub leading_end_offset_sp: f64,
    pub trailing_start_offset_sp: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TieChainReport {
    pub chains: Vec<ChainedNote>,
    pub unlinked_slice_ids: Vec<u64>,
    pub total_input_ticks: u64,
    pub total_output_ticks: u64,
    pub cross_measure_chain_count: usize,
    pub voice_chain_counts: BTreeMap<StaffVoiceId, usize>,
    pub measure_chain_membership: BTreeMap<u32, BTreeSet<u64>>,
    pub conserved_ticks: bool,
}

#[derive(Debug, Clone)]
struct OpenChain {
    chain_id: u64,
    root_slice_id: u64,
    last_slice: NoteSlice,
    slice_ids: Vec<u64>,
    total_duration_ticks: u64,
    start_measure: u32,
    end_measure: u32,
    absolute_start_tick: u64,
    source_note_id: Option<u64>,
}

pub fn validate_policy(policy: &TieChainPolicy) -> Result<(), TieChainError> {
    if policy.max_chain_segments < 2 {
        return Err(TieChainError::new(
            TieChainViolationCode::InvalidPolicy,
            None,
            format!(
                "延音链最大段数必须至少为 2，当前值为 {}",
                policy.max_chain_segments
            ),
        ));
    }
    Ok(())
}

pub fn validate_slice(slice: &NoteSlice) -> Result<(), TieChainError> {
    if !slice.pitch.is_valid() {
        return Err(TieChainError::new(
            TieChainViolationCode::InvalidPitch,
            Some(slice.slice_id),
            format!(
                "音高参数非法：音名 {}、升降号 {}、八度 {}、MIDI {}",
                slice.pitch.step, slice.pitch.alter, slice.pitch.octave, slice.pitch.midi_note
            ),
        ));
    }
    if slice.duration_ticks == 0 {
        return Err(TieChainError::new(
            TieChainViolationCode::ZeroDuration,
            Some(slice.slice_id),
            "音符切片时值必须大于 0 刻".to_string(),
        ));
    }
    if slice.absolute_end_tick().is_none() {
        return Err(TieChainError::new(
            TieChainViolationCode::TickOverflow,
            Some(slice.slice_id),
            "音符切片结束时刻发生无符号整数溢出".to_string(),
        ));
    }
    Ok(())
}

fn find_matching_open_index(
    open_chains: &[OpenChain],
    slice: &NoteSlice,
    policy: &TieChainPolicy,
) -> Result<usize, TieChainError> {
    let mut exact_index = None;
    let mut same_voice_diff_pitch = None;
    let mut same_voice_enharmonic = None;
    let mut same_pitch_diff_voice = None;
    let mut same_pitch_diff_staff = None;
    let mut same_pitch_diff_part = None;

    for (idx, open) in open_chains.iter().enumerate() {
        let same_part = open.last_slice.voice.part_id == slice.voice.part_id;
        let same_staff = open.last_slice.voice.staff_index == slice.voice.staff_index;
        let same_voice = open.last_slice.voice.voice_index == slice.voice.voice_index;
        let same_midi = open.last_slice.pitch.matches_midi_only(&slice.pitch);
        let same_spelling = open.last_slice.pitch.matches_spelling(&slice.pitch);

        let pitch_ok = if policy.allow_enharmonic_match {
            same_midi
        } else {
            same_spelling
        };
        let voice_ok = same_part
            && (same_staff || policy.allow_cross_staff)
            && (same_voice || policy.allow_cross_voice);

        if pitch_ok && voice_ok {
            if let Some(prev_end) = open.last_slice.absolute_end_tick() {
                if slice.absolute_start_tick >= prev_end
                    && slice.absolute_start_tick - prev_end <= policy.max_gap_ticks
                {
                    exact_index = Some(idx);
                    break;
                }
            }
            if exact_index.is_none() {
                exact_index = Some(idx);
            }
        } else if same_part && same_staff && same_voice && same_midi && !same_spelling {
            same_voice_enharmonic = Some(idx);
        } else if same_part && same_staff && same_voice && !same_midi {
            same_voice_diff_pitch = Some(idx);
        } else if same_midi && !same_part {
            same_pitch_diff_part = Some(idx);
        } else if same_midi && same_part && !same_staff {
            same_pitch_diff_staff = Some(idx);
        } else if same_midi && same_part && same_staff && !same_voice {
            same_pitch_diff_voice = Some(idx);
        }
    }

    if let Some(idx) = exact_index {
        return Ok(idx);
    }
    if let Some(idx) = same_voice_enharmonic {
        let prev = &open_chains[idx].last_slice;
        return Err(TieChainError::new(
            TieChainViolationCode::EnharmonicMismatch,
            Some(slice.slice_id),
            format!(
                "同声部延音线等音拼写不一致：前驱切片 {} 为 {}{}{}, 当前为 {}{}{}",
                prev.slice_id,
                prev.pitch.step,
                prev.pitch.alter,
                prev.pitch.octave,
                slice.pitch.step,
                slice.pitch.alter,
                slice.pitch.octave
            ),
        ));
    }
    if let Some(idx) = same_pitch_diff_part {
        let prev = &open_chains[idx].last_slice;
        return Err(TieChainError::new(
            TieChainViolationCode::PartMismatch,
            Some(slice.slice_id),
            format!(
                "延音线禁止跨分谱连接：前驱切片 {} 属于分谱 {}，当前属于分谱 {}",
                prev.slice_id, prev.voice.part_id, slice.voice.part_id
            ),
        ));
    }
    if let Some(idx) = same_pitch_diff_staff {
        let prev = &open_chains[idx].last_slice;
        return Err(TieChainError::new(
            TieChainViolationCode::StaffMismatch,
            Some(slice.slice_id),
            format!(
                "延音线谱表不匹配：前驱切片 {} 位于谱表 {}，当前位于谱表 {}",
                prev.slice_id, prev.voice.staff_index, slice.voice.staff_index
            ),
        ));
    }
    if let Some(idx) = same_pitch_diff_voice {
        let prev = &open_chains[idx].last_slice;
        return Err(TieChainError::new(
            TieChainViolationCode::VoiceMismatch,
            Some(slice.slice_id),
            format!(
                "延音线声部不匹配：前驱切片 {} 位于声部 {}，当前位于声部 {}",
                prev.slice_id, prev.voice.voice_index, slice.voice.voice_index
            ),
        ));
    }
    if let Some(idx) = same_voice_diff_pitch {
        let prev = &open_chains[idx].last_slice;
        return Err(TieChainError::new(
            TieChainViolationCode::PitchMismatch,
            Some(slice.slice_id),
            format!(
                "延音线音高不匹配：前驱切片 {} 的 MIDI 音高为 {}，当前为 {}",
                prev.slice_id, prev.pitch.midi_note, slice.pitch.midi_note
            ),
        ));
    }

    Err(TieChainError::new(
        TieChainViolationCode::DanglingTieStop,
        Some(slice.slice_id),
        "存在悬空的延音线终止标记，未找到匹配的起始音符".to_string(),
    ))
}

pub fn chain_tied_notes(
    slices: &[NoteSlice],
    policy: &TieChainPolicy,
) -> Result<TieChainReport, Vec<TieChainError>> {
    if let Err(err) = validate_policy(policy) {
        return Err(vec![err]);
    }

    let mut errors = Vec::new();
    let mut seen_ids = BTreeSet::new();
    let mut valid_slices = Vec::with_capacity(slices.len());
    let mut total_input_ticks: u64 = 0;

    for slice in slices {
        if !seen_ids.insert(slice.slice_id) {
            errors.push(TieChainError::new(
                TieChainViolationCode::DuplicateSliceId,
                Some(slice.slice_id),
                format!("检测到重复的音符切片编号：{}", slice.slice_id),
            ));
            continue;
        }
        if let Err(err) = validate_slice(slice) {
            errors.push(err);
            continue;
        }
        match total_input_ticks.checked_add(slice.duration_ticks) {
            Some(sum) => total_input_ticks = sum,
            None => {
                errors.push(TieChainError::new(
                    TieChainViolationCode::TickOverflow,
                    Some(slice.slice_id),
                    "输入切片总时值累加发生溢出".to_string(),
                ));
                continue;
            }
        }
        valid_slices.push(slice.clone());
    }

    valid_slices.sort_by_key(|s| {
        (
            s.absolute_start_tick,
            s.measure_index,
            s.voice,
            s.pitch.midi_note,
            s.slice_id,
        )
    });

    let mut open_chains: Vec<OpenChain> = Vec::new();
    let mut completed_chains: Vec<ChainedNote> = Vec::new();
    let mut unlinked_slice_ids: Vec<u64> = Vec::new();
    let mut total_output_ticks: u64 = 0;
    let mut next_chain_id: u64 = 1;

    for slice in valid_slices {
        if slice.tie_flag.has_stop() {
            match find_matching_open_index(&open_chains, &slice, policy) {
                Ok(idx) => {
                    let mut open = open_chains.remove(idx);
                    if !policy.allow_cross_measure
                        && slice.measure_index != open.last_slice.measure_index
                    {
                        errors.push(TieChainError::new(
                            TieChainViolationCode::CrossMeasureDisallowed,
                            Some(slice.slice_id),
                            format!(
                                "当前策略禁止跨小节延音线：第 {} 小节连接至第 {} 小节",
                                open.last_slice.measure_index, slice.measure_index
                            ),
                        ));
                    }
                    if let Some(prev_end) = open.last_slice.absolute_end_tick() {
                        if slice.absolute_start_tick < prev_end {
                            errors.push(TieChainError::new(
                                TieChainViolationCode::DiscontinuousTiming,
                                Some(slice.slice_id),
                                format!(
                                    "延音线时间轴发生重叠：前驱结束时刻为 {}，当前起始时刻为 {}",
                                    prev_end, slice.absolute_start_tick
                                ),
                            ));
                        } else if slice.absolute_start_tick - prev_end > policy.max_gap_ticks {
                            errors.push(TieChainError::new(
                                TieChainViolationCode::DiscontinuousTiming,
                                Some(slice.slice_id),
                                format!(
                                    "延音线间隔超出上限：实际间隔 {} 刻，允许上限 {} 刻",
                                    slice.absolute_start_tick - prev_end,
                                    policy.max_gap_ticks
                                ),
                            ));
                        }
                    }
                    if policy.require_source_note_consistency {
                        match (open.source_note_id, slice.source_note_id) {
                            (Some(a), Some(b)) if a != b => {
                                errors.push(TieChainError::new(
                                    TieChainViolationCode::SourceNoteConflict,
                                    Some(slice.slice_id),
                                    format!(
                                        "延音链底层音符溯源编号冲突：前驱为 {}，当前为 {}",
                                        a, b
                                    ),
                                ));
                            }
                            (None, Some(b)) => open.source_note_id = Some(b),
                            _ => {}
                        }
                    }
                    match open.total_duration_ticks.checked_add(slice.duration_ticks) {
                        Some(sum) => open.total_duration_ticks = sum,
                        None => {
                            errors.push(TieChainError::new(
                                TieChainViolationCode::TickOverflow,
                                Some(slice.slice_id),
                                "延音链合并总时值发生溢出".to_string(),
                            ));
                        }
                    }
                    open.slice_ids.push(slice.slice_id);
                    if open.slice_ids.len() > policy.max_chain_segments {
                        errors.push(TieChainError::new(
                            TieChainViolationCode::ChainSegmentLimitExceeded,
                            Some(slice.slice_id),
                            format!(
                                "延音链段数 {} 超出允许上限 {}",
                                open.slice_ids.len(),
                                policy.max_chain_segments
                            ),
                        ));
                    }
                    open.end_measure = open.end_measure.max(slice.measure_index);
                    let continues = slice.tie_flag.has_start();
                    open.last_slice = slice;
                    if continues {
                        open_chains.push(open);
                    } else {
                        let segment_count = open.slice_ids.len();
                        let chained = ChainedNote {
                            chain_id: open.chain_id,
                            root_slice_id: open.root_slice_id,
                            slice_ids: open.slice_ids,
                            voice: open.last_slice.voice,
                            pitch: open.last_slice.pitch,
                            start_measure: open.start_measure,
                            end_measure: open.end_measure,
                            absolute_start_tick: open.absolute_start_tick,
                            total_duration_ticks: open.total_duration_ticks,
                            crosses_measure_boundary: open.end_measure > open.start_measure,
                            segment_count,
                            source_note_id: open.source_note_id,
                        };
                        match total_output_ticks.checked_add(chained.total_duration_ticks) {
                            Some(sum) => total_output_ticks = sum,
                            None => errors.push(TieChainError::new(
                                TieChainViolationCode::TickOverflow,
                                Some(chained.root_slice_id),
                                "输出总时值累加发生溢出".to_string(),
                            )),
                        }
                        completed_chains.push(chained);
                    }
                }
                Err(err) => {
                    errors.push(err);
                }
            }
        } else if slice.tie_flag.has_start() {
            let chain_id = next_chain_id;
            next_chain_id = next_chain_id.saturating_add(1);
            open_chains.push(OpenChain {
                chain_id,
                root_slice_id: slice.slice_id,
                start_measure: slice.measure_index,
                end_measure: slice.measure_index,
                absolute_start_tick: slice.absolute_start_tick,
                total_duration_ticks: slice.duration_ticks,
                slice_ids: vec![slice.slice_id],
                source_note_id: slice.source_note_id,
                last_slice: slice,
            });
        } else {
            unlinked_slice_ids.push(slice.slice_id);
            match total_output_ticks.checked_add(slice.duration_ticks) {
                Some(sum) => total_output_ticks = sum,
                None => errors.push(TieChainError::new(
                    TieChainViolationCode::TickOverflow,
                    Some(slice.slice_id),
                    "未连线切片时值累加发生溢出".to_string(),
                )),
            }
        }
    }

    for open in open_chains {
        errors.push(TieChainError::new(
            TieChainViolationCode::UnclosedTieStart,
            Some(open.last_slice.slice_id),
            format!(
                "延音链 {} 存在未闭合的起始标记（起始小节 {}）",
                open.chain_id, open.start_measure
            ),
        ));
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    let mut voice_chain_counts: BTreeMap<StaffVoiceId, usize> = BTreeMap::new();
    let mut measure_chain_membership: BTreeMap<u32, BTreeSet<u64>> = BTreeMap::new();
    let mut cross_measure_chain_count: usize = 0;

    let slice_measure_map: BTreeMap<u64, u32> = slices
        .iter()
        .map(|s| (s.slice_id, s.measure_index))
        .collect();

    for chain in &completed_chains {
        if chain.crosses_measure_boundary {
            cross_measure_chain_count += 1;
        }
        *voice_chain_counts.entry(chain.voice).or_insert(0) += 1;
        for sid in &chain.slice_ids {
            if let Some(&measure) = slice_measure_map.get(sid) {
                measure_chain_membership
                    .entry(measure)
                    .or_default()
                    .insert(chain.chain_id);
            }
        }
    }

    let conserved_ticks = total_input_ticks == total_output_ticks;

    Ok(TieChainReport {
        chains: completed_chains,
        unlinked_slice_ids,
        total_input_ticks,
        total_output_ticks,
        cross_measure_chain_count,
        voice_chain_counts,
        measure_chain_membership,
        conserved_ticks,
    })
}

pub fn resolve_system_break_split(
    chain: &ChainedNote,
    measure_to_system: &BTreeMap<u32, u32>,
    slices_by_id: &BTreeMap<u64, NoteSlice>,
) -> Result<Vec<SystemBreakTieSegment>, TieChainError> {
    if chain.slice_ids.len() < 2 {
        return Ok(Vec::new());
    }

    let mut segments = Vec::new();
    for pair in chain.slice_ids.windows(2) {
        let from_id = pair[0];
        let to_id = pair[1];
        let from_slice = slices_by_id.get(&from_id).ok_or_else(|| {
            TieChainError::new(
                TieChainViolationCode::SystemBreakEndpointInvalid,
                Some(from_id),
                format!("跨行拆分失败：找不到前驱切片 {}", from_id),
            )
        })?;
        let to_slice = slices_by_id.get(&to_id).ok_or_else(|| {
            TieChainError::new(
                TieChainViolationCode::SystemBreakEndpointInvalid,
                Some(to_id),
                format!("跨行拆分失败：找不到后继切片 {}", to_id),
            )
        })?;
        let from_sys = measure_to_system
            .get(&from_slice.measure_index)
            .copied()
            .ok_or_else(|| {
                TieChainError::new(
                    TieChainViolationCode::SystemBreakEndpointInvalid,
                    Some(from_id),
                    format!(
                        "跨行拆分失败：第 {} 小节缺少所属谱行映射",
                        from_slice.measure_index
                    ),
                )
            })?;
        let to_sys = measure_to_system
            .get(&to_slice.measure_index)
            .copied()
            .ok_or_else(|| {
                TieChainError::new(
                    TieChainViolationCode::SystemBreakEndpointInvalid,
                    Some(to_id),
                    format!(
                        "跨行拆分失败：第 {} 小节缺少所属谱行映射",
                        to_slice.measure_index
                    ),
                )
            })?;

        if to_sys != from_sys {
            segments.push(SystemBreakTieSegment {
                chain_id: chain.chain_id,
                from_slice_id: from_id,
                to_slice_id: to_id,
                from_system: from_sys,
                to_system: to_sys,
                leading_end_offset_sp: 0.6,
                trailing_start_offset_sp: -0.5,
            });
        }
    }

    Ok(segments)
}

pub fn format_errors_zh(errors: &[TieChainError]) -> String {
    if errors.is_empty() {
        return "延音线校验通过，未发现错误。".to_string();
    }
    errors
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<String>>()
        .join("\n")
}

pub fn render_report_summary_zh(report: &TieChainReport) -> String {
    format!(
        "延音链数量：{}，跨小节链：{}，独立音符切片：{}，输入总时值：{} 刻，输出总时值：{} 刻，时值守恒：{}",
        report.chains.len(),
        report.cross_measure_chain_count,
        report.unlinked_slice_ids.len(),
        report.total_input_ticks,
        report.total_output_ticks,
        if report.conserved_ticks { "是" } else { "否" }
    )
}

#[cfg(test)]
mod tests;
