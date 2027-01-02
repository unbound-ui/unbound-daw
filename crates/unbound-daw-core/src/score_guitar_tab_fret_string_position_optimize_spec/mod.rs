use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct GuitarTuning {
    pub name: String,
    pub open_midi_pitches: Vec<u8>,
}

impl GuitarTuning {
    pub fn standard_six_string() -> Self {
        Self {
            name: String::from("标准六弦 EADGBE"),
            open_midi_pitches: vec![40, 45, 50, 55, 59, 64],
        }
    }

    pub fn drop_d_six_string() -> Self {
        Self {
            name: String::from("降 D 六弦 DADGBE"),
            open_midi_pitches: vec![38, 45, 50, 55, 59, 64],
        }
    }

    pub fn open_g_six_string() -> Self {
        Self {
            name: String::from("开放 G 六弦 DGDGBD"),
            open_midi_pitches: vec![38, 43, 50, 55, 59, 62],
        }
    }

    pub fn dadgad_six_string() -> Self {
        Self {
            name: String::from("DADGAD 六弦"),
            open_midi_pitches: vec![38, 45, 50, 55, 57, 62],
        }
    }

    pub fn custom(name: impl Into<String>, open_midi_pitches: Vec<u8>) -> Self {
        Self {
            name: name.into(),
            open_midi_pitches,
        }
    }

    pub fn string_count(&self) -> usize {
        self.open_midi_pitches.len()
    }

    pub fn string_number(&self, string_index: usize) -> Option<u8> {
        let count = self.open_midi_pitches.len();
        if string_index >= count || count > usize::from(u8::MAX) {
            return None;
        }
        u8::try_from(count - string_index).ok()
    }

    pub fn pitch_at(&self, string_index: usize, fret: u8) -> Option<u8> {
        let open = *self.open_midi_pitches.get(string_index)?;
        open.checked_add(fret).filter(|pitch| *pitch <= 127)
    }

    pub fn validate(&self) -> Result<(), TabOptimizeError> {
        let count = self.open_midi_pitches.len();
        if !(4..=8).contains(&count) {
            return Err(TabOptimizeError::InvalidTuning(format!(
                "琴弦数量 {count} 超出支持范围 4 至 8"
            )));
        }
        for (idx, pitch) in self.open_midi_pitches.iter().enumerate() {
            if *pitch > 127 {
                return Err(TabOptimizeError::InvalidTuning(format!(
                    "第 {} 弦空弦 MIDI 音高 {} 超出 0 至 127",
                    idx + 1,
                    pitch
                )));
            }
        }
        for pair in self.open_midi_pitches.windows(2) {
            if pair[0] > pair[1] {
                return Err(TabOptimizeError::InvalidTuning(String::from(
                    "定弦空弦音高必须按从低音弦到高音弦非递减排列",
                )));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FretOptimizeMode {
    OpenStringPriority,
    BalancedPosition,
    ClosedPositionOnly,
    HighRegisterSolo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FretOptimizePolicy {
    pub tuning: GuitarTuning,
    pub max_fret: u8,
    pub comfortable_hand_span: u8,
    pub max_chord_span: u8,
    pub mode: FretOptimizeMode,
    pub open_string_bonus: u32,
    pub position_shift_penalty_per_fret: u32,
    pub over_span_shift_extra_penalty: u32,
    pub string_skip_penalty: u32,
    pub high_fret_penalty_per_fret: u32,
    pub chord_stretch_penalty_per_fret: u32,
    pub same_string_legato_bonus: u32,
    pub max_candidates_per_event: usize,
    pub prefer_low_wound_strings: bool,
}

impl Default for FretOptimizePolicy {
    fn default() -> Self {
        Self {
            tuning: GuitarTuning::standard_six_string(),
            max_fret: 24,
            comfortable_hand_span: 4,
            max_chord_span: 5,
            mode: FretOptimizeMode::OpenStringPriority,
            open_string_bonus: 30,
            position_shift_penalty_per_fret: 12,
            over_span_shift_extra_penalty: 24,
            string_skip_penalty: 10,
            high_fret_penalty_per_fret: 3,
            chord_stretch_penalty_per_fret: 18,
            same_string_legato_bonus: 22,
            max_candidates_per_event: 64,
            prefer_low_wound_strings: false,
        }
    }
}

impl FretOptimizePolicy {
    pub fn validate(&self) -> Result<(), TabOptimizeError> {
        self.tuning.validate()?;
        if !(12..=24).contains(&self.max_fret) {
            return Err(TabOptimizeError::InvalidPolicy(format!(
                "最大品位 {} 超出支持范围 12 至 24",
                self.max_fret
            )));
        }
        if !(1..=6).contains(&self.comfortable_hand_span) {
            return Err(TabOptimizeError::InvalidPolicy(format!(
                "舒适把位跨度 {} 超出支持范围 1 至 6",
                self.comfortable_hand_span
            )));
        }
        if self.max_chord_span < self.comfortable_hand_span || self.max_chord_span > 7 {
            return Err(TabOptimizeError::InvalidPolicy(format!(
                "最大和弦跨度 {} 必须位于舒适跨度 {} 至 7 之间",
                self.max_chord_span, self.comfortable_hand_span
            )));
        }
        if self.max_candidates_per_event == 0 || self.max_candidates_per_event > 512 {
            return Err(TabOptimizeError::InvalidPolicy(format!(
                "单事件候选指法上限 {} 超出支持范围 1 至 512",
                self.max_candidates_per_event
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabInputNote {
    pub note_id: u64,
    pub midi_pitch: u8,
    pub is_legato_from_prev: bool,
    pub preferred_string: Option<usize>,
    pub preferred_fret: Option<u8>,
}

impl TabInputNote {
    pub fn simple(note_id: u64, midi_pitch: u8) -> Self {
        Self {
            note_id,
            midi_pitch,
            is_legato_from_prev: false,
            preferred_string: None,
            preferred_fret: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabInputEvent {
    pub event_index: usize,
    pub onset_tick: u64,
    pub duration_ticks: u64,
    pub notes: Vec<TabInputNote>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct AssignedTabNote {
    pub note_id: u64,
    pub midi_pitch: u8,
    pub string_index: usize,
    pub string_number: u8,
    pub fret: u8,
    pub is_open_string: bool,
    pub is_legato_from_prev: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssignedTabEvent {
    pub event_index: usize,
    pub onset_tick: u64,
    pub duration_ticks: u64,
    pub notes: Vec<AssignedTabNote>,
    pub hand_position_fret: u8,
    pub fretted_span: u8,
    pub open_string_count: usize,
    pub event_cost: i64,
    pub transition_cost_from_prev: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionShiftRecord {
    pub from_event_index: usize,
    pub to_event_index: usize,
    pub from_fret: u8,
    pub to_fret: u8,
    pub fret_distance: u8,
    pub exceeds_comfortable_span: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabOptimizeSummary {
    pub total_events: usize,
    pub total_notes: usize,
    pub open_string_notes: usize,
    pub open_string_ratio_bp: u32,
    pub max_fretted_span: u8,
    pub max_position_shift: u8,
    pub shift_count: usize,
    pub total_cost: i64,
    pub min_fret_used: u8,
    pub max_fret_used: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabOptimizePlan {
    pub policy: FretOptimizePolicy,
    pub events: Vec<AssignedTabEvent>,
    pub shifts: Vec<PositionShiftRecord>,
    pub summary: TabOptimizeSummary,
    pub audit_warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TabOptimizeError {
    InvalidTuning(String),
    InvalidPolicy(String),
    EmptySequence,
    UnsortedOnset {
        event_index: usize,
        prev_tick: u64,
        current_tick: u64,
    },
    EmptyEventNotes {
        event_index: usize,
    },
    TooManyNotesInChord {
        event_index: usize,
        note_count: usize,
        string_count: usize,
    },
    UnplayablePitch {
        event_index: usize,
        note_id: u64,
        midi_pitch: u8,
    },
    InvalidPreferredPosition {
        event_index: usize,
        note_id: u64,
        string_index: usize,
        fret: u8,
    },
    UnplayableChordVoicing {
        event_index: usize,
        reason: String,
    },
}

impl fmt::Display for TabOptimizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTuning(msg) => write!(f, "吉他定弦配置无效：{msg}"),
            Self::InvalidPolicy(msg) => write!(f, "把位优化策略无效：{msg}"),
            Self::EmptySequence => write!(f, "输入乐句事件列表为空，无法分配指法"),
            Self::UnsortedOnset {
                event_index,
                prev_tick,
                current_tick,
            } => write!(
                f,
                "事件索引 {event_index} 的起始 tick {current_tick} 早于前一事件 {prev_tick}"
            ),
            Self::EmptyEventNotes { event_index } => {
                write!(f, "事件索引 {event_index} 不包含任何音符")
            }
            Self::TooManyNotesInChord {
                event_index,
                note_count,
                string_count,
            } => write!(
                f,
                "事件索引 {event_index} 含 {note_count} 个音符，超出可用琴弦数 {string_count}"
            ),
            Self::UnplayablePitch {
                event_index,
                note_id,
                midi_pitch,
            } => write!(
                f,
                "事件索引 {event_index} 中音符 {note_id}（MIDI {midi_pitch}）超出当前定弦音域"
            ),
            Self::InvalidPreferredPosition {
                event_index,
                note_id,
                string_index,
                fret,
            } => write!(
                f,
                "事件索引 {event_index} 中音符 {note_id} 的指定指法（弦索引 {string_index}、品位 {fret}）无效或与音高不符"
            ),
            Self::UnplayableChordVoicing {
                event_index,
                reason,
            } => write!(f, "事件索引 {event_index} 无法形成合法和弦指法：{reason}"),
        }
    }
}

impl std::error::Error for TabOptimizeError {}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CandidateVoicing {
    notes: Vec<AssignedTabNote>,
    hand_position_fret: u8,
    fretted_span: u8,
    open_string_count: usize,
    event_cost: i64,
    tie_key: (i64, u8, u32, Vec<usize>),
}

pub fn candidate_positions_for_pitch(
    tuning: &GuitarTuning,
    max_fret: u8,
    midi_pitch: u8,
) -> Vec<(usize, u8)> {
    let mut positions = Vec::new();
    for (string_index, open_pitch) in tuning.open_midi_pitches.iter().enumerate() {
        if midi_pitch >= *open_pitch {
            let fret = midi_pitch - *open_pitch;
            if fret <= max_fret {
                positions.push((string_index, fret));
            }
        }
    }
    positions.sort_by_key(|(string_index, fret)| (*fret, *string_index));
    positions
}

fn compute_hand_metrics(notes: &[AssignedTabNote]) -> (u8, u8, usize) {
    let mut min_fretted: Option<u8> = None;
    let mut max_fretted: Option<u8> = None;
    let mut open_count = 0usize;
    for note in notes {
        if note.fret == 0 {
            open_count += 1;
        } else {
            min_fretted = Some(match min_fretted {
                Some(prev) => prev.min(note.fret),
                None => note.fret,
            });
            max_fretted = Some(match max_fretted {
                Some(prev) => prev.max(note.fret),
                None => note.fret,
            });
        }
    }
    match (min_fretted, max_fretted) {
        (Some(low), Some(high)) => (low, high.saturating_sub(low), open_count),
        _ => (0, 0, open_count),
    }
}

fn compute_event_cost(notes: &[AssignedTabNote], policy: &FretOptimizePolicy) -> i64 {
    let mut cost = 0i64;
    let string_count = policy.tuning.string_count();
    let (_, fretted_span, open_count) = compute_hand_metrics(notes);
    let bonus = i64::from(policy.open_string_bonus);
    let high_fret_pen = i64::from(policy.high_fret_penalty_per_fret);
    let skip_pen = i64::from(policy.string_skip_penalty);
    let stretch_pen = i64::from(policy.chord_stretch_penalty_per_fret);

    match policy.mode {
        FretOptimizeMode::OpenStringPriority => {
            cost -= bonus
                * match i64::try_from(open_count) {
                    Ok(v) => v,
                    Err(_) => i64::MAX,
                };
        }
        FretOptimizeMode::BalancedPosition => {
            cost -= (bonus / 2)
                * match i64::try_from(open_count) {
                    Ok(v) => v,
                    Err(_) => i64::MAX,
                };
        }
        FretOptimizeMode::ClosedPositionOnly => {
            cost += (bonus * 2)
                * match i64::try_from(open_count) {
                    Ok(v) => v,
                    Err(_) => i64::MAX,
                };
        }
        FretOptimizeMode::HighRegisterSolo => {
            cost += bonus
                * match i64::try_from(open_count) {
                    Ok(v) => v,
                    Err(_) => i64::MAX,
                };
        }
    }

    for note in notes {
        let fret = i64::from(note.fret);
        match policy.mode {
            FretOptimizeMode::OpenStringPriority => {
                cost += fret * high_fret_pen * 2;
            }
            FretOptimizeMode::BalancedPosition => {
                cost += fret * high_fret_pen;
            }
            FretOptimizeMode::ClosedPositionOnly => {
                let dist = fret.abs_diff(5);
                cost += match i64::try_from(dist) {
                    Ok(v) => v,
                    Err(_) => 0,
                } * high_fret_pen;
            }
            FretOptimizeMode::HighRegisterSolo => {
                let dist = fret.abs_diff(12);
                cost += match i64::try_from(dist) {
                    Ok(v) => v,
                    Err(_) => 0,
                } * high_fret_pen;
            }
        }
        if policy.prefer_low_wound_strings {
            cost += match i64::try_from(note.string_index) {
                Ok(v) => v,
                Err(_) => 0,
            } * 2;
        } else if string_count > 1 {
            cost += match i64::try_from(string_count - 1 - note.string_index) {
                Ok(v) => v,
                Err(_) => 0,
            };
        }
    }

    if fretted_span > 0 {
        cost += i64::from(fretted_span) * stretch_pen;
        if fretted_span > policy.comfortable_hand_span {
            let over = i64::from(fretted_span - policy.comfortable_hand_span);
            cost += over * stretch_pen * 2;
        }
    }

    if notes.len() >= 2 {
        let mut sorted_strings: Vec<usize> = notes.iter().map(|n| n.string_index).collect();
        sorted_strings.sort_unstable();
        for pair in sorted_strings.windows(2) {
            let gap = pair[1].saturating_sub(pair[0]).saturating_sub(1);
            cost += match i64::try_from(gap) {
                Ok(v) => v,
                Err(_) => 0,
            } * skip_pen;
        }
    }

    cost
}

fn compute_transition_cost(
    prev: &CandidateVoicing,
    curr: &CandidateVoicing,
    policy: &FretOptimizePolicy,
) -> i64 {
    let mut cost = 0i64;
    let shift_pen = i64::from(policy.position_shift_penalty_per_fret);
    let over_shift_pen = i64::from(policy.over_span_shift_extra_penalty);
    let skip_pen = i64::from(policy.string_skip_penalty);
    let legato_bonus = i64::from(policy.same_string_legato_bonus);

    if prev.hand_position_fret > 0 && curr.hand_position_fret > 0 {
        let dist = prev.hand_position_fret.abs_diff(curr.hand_position_fret);
        cost += i64::from(dist) * shift_pen;
        if dist > policy.comfortable_hand_span {
            let over = i64::from(dist - policy.comfortable_hand_span);
            cost += over * over_shift_pen;
        }
    }

    let mut prev_by_string = BTreeMap::new();
    for note in &prev.notes {
        prev_by_string.insert(note.string_index, note.fret);
    }

    let mut legato_matched = false;
    for note in &curr.notes {
        if note.is_legato_from_prev
            && let Some(prev_fret) = prev_by_string.get(&note.string_index)
        {
            let step = prev_fret.abs_diff(note.fret);
            if step <= policy.comfortable_hand_span {
                cost -= legato_bonus;
                legato_matched = true;
            }
        }
    }

    if !legato_matched && prev.notes.len() == 1 && curr.notes.len() == 1 {
        let prev_s = prev.notes[0].string_index;
        let curr_s = curr.notes[0].string_index;
        let string_diff = prev_s.abs_diff(curr_s);
        if string_diff > 1 {
            cost += match i64::try_from(string_diff - 1) {
                Ok(v) => v,
                Err(_) => 0,
            } * skip_pen;
        }
    }

    cost
}

fn note_candidates_for_input(
    event_index: usize,
    note: &TabInputNote,
    policy: &FretOptimizePolicy,
) -> Result<Vec<(usize, u8)>, TabOptimizeError> {
    if let (Some(string_index), Some(fret)) = (note.preferred_string, note.preferred_fret) {
        let valid_pitch = policy.tuning.pitch_at(string_index, fret);
        if fret > policy.max_fret || valid_pitch != Some(note.midi_pitch) {
            return Err(TabOptimizeError::InvalidPreferredPosition {
                event_index,
                note_id: note.note_id,
                string_index,
                fret,
            });
        }
        return Ok(vec![(string_index, fret)]);
    }

    let mut all = candidate_positions_for_pitch(&policy.tuning, policy.max_fret, note.midi_pitch);
    if let Some(pref_s) = note.preferred_string {
        all.retain(|(s, _)| *s == pref_s);
        if all.is_empty() {
            return Err(TabOptimizeError::InvalidPreferredPosition {
                event_index,
                note_id: note.note_id,
                string_index: pref_s,
                fret: 0,
            });
        }
    }
    if let Some(pref_f) = note.preferred_fret {
        all.retain(|(_, f)| *f == pref_f);
        if all.is_empty() {
            return Err(TabOptimizeError::InvalidPreferredPosition {
                event_index,
                note_id: note.note_id,
                string_index: 0,
                fret: pref_f,
            });
        }
    }

    if all.is_empty() {
        return Err(TabOptimizeError::UnplayablePitch {
            event_index,
            note_id: note.note_id,
            midi_pitch: note.midi_pitch,
        });
    }
    Ok(all)
}

fn build_voicing_candidates_recursive(
    notes: &[TabInputNote],
    per_note_positions: &[Vec<(usize, u8)>],
    policy: &FretOptimizePolicy,
    idx: usize,
    used_strings: &mut BTreeSet<usize>,
    current: &mut Vec<AssignedTabNote>,
    out: &mut Vec<CandidateVoicing>,
) {
    if idx == notes.len() {
        let (hand_pos, fretted_span, open_count) = compute_hand_metrics(current);
        if fretted_span > policy.max_chord_span {
            return;
        }
        let mut assigned = current.clone();
        assigned.sort_by_key(|n| (n.string_index, n.note_id));
        let event_cost = compute_event_cost(&assigned, policy);
        let avg_fret_sum: u32 = assigned.iter().map(|n| u32::from(n.fret)).sum();
        let strings: Vec<usize> = assigned.iter().map(|n| n.string_index).collect();
        out.push(CandidateVoicing {
            notes: assigned,
            hand_position_fret: hand_pos,
            fretted_span,
            open_string_count: open_count,
            event_cost,
            tie_key: (event_cost, fretted_span, avg_fret_sum, strings),
        });
        return;
    }

    let note = &notes[idx];
    for &(string_index, fret) in &per_note_positions[idx] {
        if used_strings.contains(&string_index) {
            continue;
        }
        let Some(string_number) = policy.tuning.string_number(string_index) else {
            continue;
        };
        used_strings.insert(string_index);
        current.push(AssignedTabNote {
            note_id: note.note_id,
            midi_pitch: note.midi_pitch,
            string_index,
            string_number,
            fret,
            is_open_string: fret == 0,
            is_legato_from_prev: note.is_legato_from_prev,
        });
        build_voicing_candidates_recursive(
            notes,
            per_note_positions,
            policy,
            idx + 1,
            used_strings,
            current,
            out,
        );
        current.pop();
        used_strings.remove(&string_index);
    }
}

fn enumerate_event_voicings(
    event: &TabInputEvent,
    policy: &FretOptimizePolicy,
) -> Result<Vec<CandidateVoicing>, TabOptimizeError> {
    if event.notes.is_empty() {
        return Err(TabOptimizeError::EmptyEventNotes {
            event_index: event.event_index,
        });
    }
    let string_count = policy.tuning.string_count();
    if event.notes.len() > string_count {
        return Err(TabOptimizeError::TooManyNotesInChord {
            event_index: event.event_index,
            note_count: event.notes.len(),
            string_count,
        });
    }

    let mut per_note_positions = Vec::with_capacity(event.notes.len());
    for note in &event.notes {
        per_note_positions.push(note_candidates_for_input(event.event_index, note, policy)?);
    }

    let mut used_strings = BTreeSet::new();
    let mut current = Vec::with_capacity(event.notes.len());
    let mut voicings = Vec::new();
    build_voicing_candidates_recursive(
        &event.notes,
        &per_note_positions,
        policy,
        0,
        &mut used_strings,
        &mut current,
        &mut voicings,
    );

    if voicings.is_empty() {
        return Err(TabOptimizeError::UnplayableChordVoicing {
            event_index: event.event_index,
            reason: format!(
                "所有可行指法均存在琴弦冲突或超出最大和弦跨度 {} 品",
                policy.max_chord_span
            ),
        });
    }

    voicings.sort_by(|a, b| a.tie_key.cmp(&b.tie_key));
    voicings.truncate(policy.max_candidates_per_event);
    Ok(voicings)
}

pub fn optimize_tab_fingering(
    events: &[TabInputEvent],
    policy: &FretOptimizePolicy,
) -> Result<TabOptimizePlan, TabOptimizeError> {
    policy.validate()?;
    if events.is_empty() {
        return Err(TabOptimizeError::EmptySequence);
    }

    let mut prev_tick = 0u64;
    for (idx, event) in events.iter().enumerate() {
        if idx > 0 && event.onset_tick < prev_tick {
            return Err(TabOptimizeError::UnsortedOnset {
                event_index: event.event_index,
                prev_tick,
                current_tick: event.onset_tick,
            });
        }
        prev_tick = event.onset_tick;
    }

    let mut layers: Vec<Vec<CandidateVoicing>> = Vec::with_capacity(events.len());
    for event in events {
        layers.push(enumerate_event_voicings(event, policy)?);
    }

    let mut dp_cost: Vec<Vec<i64>> = Vec::with_capacity(layers.len());
    let mut dp_back: Vec<Vec<(usize, i64)>> = Vec::with_capacity(layers.len());

    let first_costs: Vec<i64> = layers[0].iter().map(|v| v.event_cost).collect();
    let first_back: Vec<(usize, i64)> = vec![(0, 0); layers[0].len()];
    dp_cost.push(first_costs);
    dp_back.push(first_back);

    for layer_idx in 1..layers.len() {
        let prev_layer = &layers[layer_idx - 1];
        let curr_layer = &layers[layer_idx];
        let prev_costs = &dp_cost[layer_idx - 1];

        let mut curr_costs = Vec::with_capacity(curr_layer.len());
        let mut curr_back = Vec::with_capacity(curr_layer.len());

        for curr_voicing in curr_layer {
            let mut best_total = i64::MAX;
            let mut best_prev_idx = 0usize;
            let mut best_trans = 0i64;
            for (prev_idx, prev_voicing) in prev_layer.iter().enumerate() {
                let trans = compute_transition_cost(prev_voicing, curr_voicing, policy);
                let total = prev_costs[prev_idx]
                    .saturating_add(trans)
                    .saturating_add(curr_voicing.event_cost);
                if total < best_total {
                    best_total = total;
                    best_prev_idx = prev_idx;
                    best_trans = trans;
                }
            }
            curr_costs.push(best_total);
            curr_back.push((best_prev_idx, best_trans));
        }

        dp_cost.push(curr_costs);
        dp_back.push(curr_back);
    }

    let last_layer_idx = layers.len() - 1;
    let mut best_last_idx = 0usize;
    let mut best_last_cost = i64::MAX;
    for (idx, cost) in dp_cost[last_layer_idx].iter().enumerate() {
        if *cost < best_last_cost {
            best_last_cost = *cost;
            best_last_idx = idx;
        }
    }

    let mut chosen_indices = vec![0usize; layers.len()];
    chosen_indices[last_layer_idx] = best_last_idx;
    let mut cursor = best_last_idx;
    for layer_idx in (1..layers.len()).rev() {
        cursor = dp_back[layer_idx][cursor].0;
        chosen_indices[layer_idx - 1] = cursor;
    }

    let mut assigned_events = Vec::with_capacity(events.len());
    let mut shifts = Vec::new();
    let mut warnings = Vec::new();
    let mut total_notes = 0usize;
    let mut open_string_notes = 0usize;
    let mut max_fretted_span = 0u8;
    let mut max_position_shift = 0u8;
    let mut min_fret_used = u8::MAX;
    let mut max_fret_used = 0u8;

    for (layer_idx, event) in events.iter().enumerate() {
        let candidate_idx = chosen_indices[layer_idx];
        let voicing = &layers[layer_idx][candidate_idx];
        let transition_cost = if layer_idx == 0 {
            0
        } else {
            dp_back[layer_idx][candidate_idx].1
        };

        total_notes += voicing.notes.len();
        open_string_notes += voicing.open_string_count;
        max_fretted_span = max_fretted_span.max(voicing.fretted_span);
        for note in &voicing.notes {
            min_fret_used = min_fret_used.min(note.fret);
            max_fret_used = max_fret_used.max(note.fret);
        }

        if voicing.fretted_span > policy.comfortable_hand_span {
            warnings.push(format!(
                "事件索引 {} 的按弦跨度为 {} 品，超过舒适跨度 {} 品",
                event.event_index, voicing.fretted_span, policy.comfortable_hand_span
            ));
        }

        if layer_idx > 0 {
            let prev_voicing = &layers[layer_idx - 1][chosen_indices[layer_idx - 1]];
            if prev_voicing.hand_position_fret > 0
                && voicing.hand_position_fret > 0
                && prev_voicing.hand_position_fret != voicing.hand_position_fret
            {
                let fret_distance = prev_voicing
                    .hand_position_fret
                    .abs_diff(voicing.hand_position_fret);
                let exceeds = fret_distance > policy.comfortable_hand_span;
                max_position_shift = max_position_shift.max(fret_distance);
                if exceeds {
                    warnings.push(format!(
                        "事件索引 {} 至 {} 发生 {} 品大跨度换把，建议检查指法连贯性",
                        events[layer_idx - 1].event_index,
                        event.event_index,
                        fret_distance
                    ));
                }
                shifts.push(PositionShiftRecord {
                    from_event_index: events[layer_idx - 1].event_index,
                    to_event_index: event.event_index,
                    from_fret: prev_voicing.hand_position_fret,
                    to_fret: voicing.hand_position_fret,
                    fret_distance,
                    exceeds_comfortable_span: exceeds,
                });
            }
        }

        assigned_events.push(AssignedTabEvent {
            event_index: event.event_index,
            onset_tick: event.onset_tick,
            duration_ticks: event.duration_ticks,
            notes: voicing.notes.clone(),
            hand_position_fret: voicing.hand_position_fret,
            fretted_span: voicing.fretted_span,
            open_string_count: voicing.open_string_count,
            event_cost: voicing.event_cost,
            transition_cost_from_prev: transition_cost,
        });
    }

    if min_fret_used == u8::MAX {
        min_fret_used = 0;
    }

    let open_string_ratio_bp = if total_notes == 0 {
        0
    } else {
        let ratio = (open_string_notes as u128 * 10_000) / (total_notes as u128);
        match u32::try_from(ratio) {
            Ok(v) => v,
            Err(_) => 10_000,
        }
    };

    let summary = TabOptimizeSummary {
        total_events: assigned_events.len(),
        total_notes,
        open_string_notes,
        open_string_ratio_bp,
        max_fretted_span,
        max_position_shift,
        shift_count: shifts.len(),
        total_cost: best_last_cost,
        min_fret_used,
        max_fret_used,
    };

    Ok(TabOptimizePlan {
        policy: policy.clone(),
        events: assigned_events,
        shifts,
        summary,
        audit_warnings: warnings,
    })
}

pub fn audit_tab_plan(plan: &TabOptimizePlan) -> BTreeMap<String, usize> {
    let mut metrics = BTreeMap::new();
    let over_span_events = plan
        .events
        .iter()
        .filter(|e| e.fretted_span > plan.policy.comfortable_hand_span)
        .count();
    let large_shifts = plan
        .shifts
        .iter()
        .filter(|s| s.exceeds_comfortable_span)
        .count();

    metrics.insert(String::from("总事件数"), plan.summary.total_events);
    metrics.insert(String::from("总音符数"), plan.summary.total_notes);
    metrics.insert(String::from("空弦音符数"), plan.summary.open_string_notes);
    metrics.insert(String::from("换把次数"), plan.summary.shift_count);
    metrics.insert(String::from("超舒适跨度事件数"), over_span_events);
    metrics.insert(String::from("大跨度换把次数"), large_shifts);
    metrics
}

pub fn render_tab_ascii(plan: &TabOptimizePlan) -> String {
    let string_count = plan.policy.tuning.string_count();
    let mut lines: Vec<String> = Vec::with_capacity(string_count);
    for string_index in (0..string_count).rev() {
        let label = match plan.policy.tuning.string_number(string_index) {
            Some(n) => format!("S{n}|"),
            None => String::from("S?|"),
        };
        let mut line = label;
        for event in &plan.events {
            if let Some(note) = event.notes.iter().find(|n| n.string_index == string_index) {
                if note.fret < 10 {
                    line.push('-');
                    line.push_str(&note.fret.to_string());
                    line.push('-');
                } else {
                    line.push_str(&note.fret.to_string());
                    line.push('-');
                }
            } else {
                line.push_str("---");
            }
        }
        line.push('|');
        lines.push(line);
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests;
