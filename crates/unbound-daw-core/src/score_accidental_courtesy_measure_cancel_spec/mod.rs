use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiatonicStep {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl DiatonicStep {
    pub fn as_index(self) -> u8 {
        match self {
            Self::C => 0,
            Self::D => 1,
            Self::E => 2,
            Self::F => 3,
            Self::G => 4,
            Self::A => 5,
            Self::B => 6,
        }
    }

    pub fn from_index(idx: u8) -> Option<Self> {
        match idx {
            0 => Some(Self::C),
            1 => Some(Self::D),
            2 => Some(Self::E),
            3 => Some(Self::F),
            4 => Some(Self::G),
            5 => Some(Self::A),
            6 => Some(Self::B),
            _ => None,
        }
    }

    pub fn natural_semitone(self) -> i8 {
        match self {
            Self::C => 0,
            Self::D => 2,
            Self::E => 4,
            Self::F => 5,
            Self::G => 7,
            Self::A => 9,
            Self::B => 11,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::D => "D",
            Self::E => "E",
            Self::F => "F",
            Self::G => "G",
            Self::A => "A",
            Self::B => "B",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccidentalAlter {
    DoubleFlat,
    Flat,
    Natural,
    Sharp,
    DoubleSharp,
}

impl AccidentalAlter {
    pub fn semitone_offset(self) -> i8 {
        match self {
            Self::DoubleFlat => -2,
            Self::Flat => -1,
            Self::Natural => 0,
            Self::Sharp => 1,
            Self::DoubleSharp => 2,
        }
    }

    pub fn from_offset(offset: i8) -> Result<Self, AccidentalSpecError> {
        match offset {
            -2 => Ok(Self::DoubleFlat),
            -1 => Ok(Self::Flat),
            0 => Ok(Self::Natural),
            1 => Ok(Self::Sharp),
            2 => Ok(Self::DoubleSharp),
            _ => Err(AccidentalSpecError::InvalidAlterOffset { offset }),
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Self::DoubleFlat => "bb",
            Self::Flat => "b",
            Self::Natural => "n",
            Self::Sharp => "#",
            Self::DoubleSharp => "x",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DoubleFlat => "重降号",
            Self::Flat => "降号",
            Self::Natural => "还原号",
            Self::Sharp => "升号",
            Self::DoubleSharp => "重升号",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PitchClassPos {
    pub step: DiatonicStep,
    pub octave: i8,
}

impl PitchClassPos {
    pub fn new(step: DiatonicStep, octave: i8) -> Result<Self, AccidentalSpecError> {
        if !(-1..=9).contains(&octave) {
            return Err(AccidentalSpecError::InvalidOctave { octave });
        }
        Ok(Self { step, octave })
    }

    pub fn midi_note(self, alter: AccidentalAlter) -> Result<u8, AccidentalSpecError> {
        let base = i16::from(self.octave + 1) * 12;
        let step_semi = i16::from(self.step.natural_semitone());
        let offset = i16::from(alter.semitone_offset());
        let raw = base + step_semi + offset;
        if !(0..=127).contains(&raw) {
            return Err(AccidentalSpecError::MidiOutOfRange {
                step: self.step,
                octave: self.octave,
                offset: alter.semitone_offset(),
            });
        }
        Ok(raw as u8)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeySignature {
    pub fifths: i8,
}

impl KeySignature {
    pub fn new(fifths: i8) -> Result<Self, AccidentalSpecError> {
        if !(-7..=7).contains(&fifths) {
            return Err(AccidentalSpecError::InvalidKeySignatureFifths { fifths });
        }
        Ok(Self { fifths })
    }

    pub fn alter_for_step(self, step: DiatonicStep) -> AccidentalAlter {
        let sharp_order = [
            DiatonicStep::F,
            DiatonicStep::C,
            DiatonicStep::G,
            DiatonicStep::D,
            DiatonicStep::A,
            DiatonicStep::E,
            DiatonicStep::B,
        ];
        let flat_order = [
            DiatonicStep::B,
            DiatonicStep::E,
            DiatonicStep::A,
            DiatonicStep::D,
            DiatonicStep::G,
            DiatonicStep::C,
            DiatonicStep::F,
        ];

        if self.fifths > 0 {
            let count = self.fifths as usize;
            if sharp_order.iter().take(count).any(|item| *item == step) {
                return AccidentalAlter::Sharp;
            }
        } else if self.fifths < 0 {
            let count = self.fifths.unsigned_abs() as usize;
            if flat_order.iter().take(count).any(|item| *item == step) {
                return AccidentalAlter::Flat;
            }
        }
        AccidentalAlter::Natural
    }

    pub fn to_step_map(self) -> BTreeMap<DiatonicStep, AccidentalAlter> {
        let mut map = BTreeMap::new();
        for idx in 0..7u8 {
            if let Some(step) = DiatonicStep::from_index(idx) {
                map.insert(step, self.alter_for_step(step));
            }
        }
        map
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TieRole {
    None,
    Start,
    Continue,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccidentalVisibility {
    Hidden,
    Explicit,
    CourtesyParenthesized,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccidentalReason {
    MatchesActiveState,
    TieContinuationHidden,
    ExplicitOverride,
    TiedMeasureReleaseRestatement,
    CrossOctaveCourtesy,
    NextMeasureKeyRestoreCourtesy,
    KeyChangeRestatement,
    ForcedCourtesy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccidentalPolicy {
    pub cross_octave_courtesy_in_measure: bool,
    pub next_measure_restore_courtesy: bool,
    pub restate_after_barline_tie_release: bool,
    pub restate_same_pitch_on_key_change: bool,
    pub max_courtesy_lookahead_measures: u32,
    pub cross_voice_scope_sharing: bool,
}

impl Default for AccidentalPolicy {
    fn default() -> Self {
        Self {
            cross_octave_courtesy_in_measure: true,
            next_measure_restore_courtesy: true,
            restate_after_barline_tie_release: true,
            restate_same_pitch_on_key_change: true,
            max_courtesy_lookahead_measures: 1,
            cross_voice_scope_sharing: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeasureKeyChange {
    pub measure_index: u32,
    pub key: KeySignature,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeasureNoteEvent {
    pub event_id: u64,
    pub measure_index: u32,
    pub tick_in_measure: u32,
    pub staff_index: u8,
    pub voice_index: u8,
    pub pitch: PitchClassPos,
    pub sounding_alter: AccidentalAlter,
    pub tie_role: TieRole,
    pub force_courtesy: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedAccidental {
    pub event_id: u64,
    pub measure_index: u32,
    pub tick_in_measure: u32,
    pub staff_index: u8,
    pub voice_index: u8,
    pub pitch: PitchClassPos,
    pub sounding_alter: AccidentalAlter,
    pub displayed_alter: Option<AccidentalAlter>,
    pub visibility: AccidentalVisibility,
    pub parenthesized: bool,
    pub reason: AccidentalReason,
    pub active_measure_override_before: Option<AccidentalAlter>,
    pub key_signature_alter: AccidentalAlter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AccidentalResolutionSummary {
    pub total_events: usize,
    pub hidden_count: usize,
    pub explicit_count: usize,
    pub courtesy_parenthesized_count: usize,
    pub cross_octave_courtesy_count: usize,
    pub next_measure_restore_count: usize,
    pub tie_hidden_count: usize,
    pub tie_release_restate_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccidentalResolutionReport {
    pub events: Vec<ResolvedAccidental>,
    pub summary: AccidentalResolutionSummary,
    pub modified_steps_by_measure: BTreeMap<u32, BTreeSet<DiatonicStep>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccidentalSpecError {
    InvalidOctave {
        octave: i8,
    },
    InvalidKeySignatureFifths {
        fifths: i8,
    },
    InvalidAlterOffset {
        offset: i8,
    },
    MidiOutOfRange {
        step: DiatonicStep,
        octave: i8,
        offset: i8,
    },
    EmptyEventList,
    DuplicateEventId {
        event_id: u64,
    },
    UnorderedEvents {
        prev_event_id: u64,
        current_event_id: u64,
    },
    DuplicateKeyChangeMeasure {
        measure_index: u32,
    },
}

impl fmt::Display for AccidentalSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOctave { octave } => {
                write!(f, "八度值 {octave} 超出有效范围（-1 至 9）")
            }
            Self::InvalidKeySignatureFifths { fifths } => {
                write!(f, "调号升降数 {fifths} 超出有效范围（-7 至 7）")
            }
            Self::InvalidAlterOffset { offset } => {
                write!(f, "变音偏移量 {offset} 超出有效范围（-2 至 2）")
            }
            Self::MidiOutOfRange {
                step,
                octave,
                offset,
            } => {
                write!(
                    f,
                    "音高 {}{octave}（偏移 {offset}）超出 MIDI 音高范围（0 至 127）",
                    step.label_zh()
                )
            }
            Self::EmptyEventList => write!(f, "音符事件列表不能为空"),
            Self::DuplicateEventId { event_id } => {
                write!(f, "检测到重复的音符事件编号 {event_id}")
            }
            Self::UnorderedEvents {
                prev_event_id,
                current_event_id,
            } => {
                write!(
                    f,
                    "音符事件未按小节与时间顺序排列：事件 {prev_event_id} 应不晚于事件 {current_event_id}"
                )
            }
            Self::DuplicateKeyChangeMeasure { measure_index } => {
                write!(f, "小节 {measure_index} 存在重复的调号变更定义")
            }
        }
    }
}

impl std::error::Error for AccidentalSpecError {}

type ScopeKey = (u8, u8, PitchClassPos);
type VoicePitchKey = (u8, u8, PitchClassPos);
type StaffStepKey = (u8, DiatonicStep);

fn event_sort_key(event: &MeasureNoteEvent) -> (u32, u32, u8, u8, u64) {
    (
        event.measure_index,
        event.tick_in_measure,
        event.staff_index,
        event.voice_index,
        event.event_id,
    )
}

fn validate_key_changes(
    key_changes: &[MeasureKeyChange],
) -> Result<BTreeMap<u32, KeySignature>, AccidentalSpecError> {
    let mut map = BTreeMap::new();
    for change in key_changes {
        let valid_key = KeySignature::new(change.key.fifths)?;
        if map.insert(change.measure_index, valid_key).is_some() {
            return Err(AccidentalSpecError::DuplicateKeyChangeMeasure {
                measure_index: change.measure_index,
            });
        }
    }
    Ok(map)
}

fn validate_events(events: &[MeasureNoteEvent]) -> Result<(), AccidentalSpecError> {
    if events.is_empty() {
        return Err(AccidentalSpecError::EmptyEventList);
    }

    let mut seen_ids = BTreeSet::new();
    let mut prev: Option<&MeasureNoteEvent> = None;

    for event in events {
        PitchClassPos::new(event.pitch.step, event.pitch.octave)?;
        event.pitch.midi_note(event.sounding_alter)?;
        if !seen_ids.insert(event.event_id) {
            return Err(AccidentalSpecError::DuplicateEventId {
                event_id: event.event_id,
            });
        }
        if let Some(prev_event) = prev
            && event_sort_key(event) < event_sort_key(prev_event)
        {
            return Err(AccidentalSpecError::UnorderedEvents {
                prev_event_id: prev_event.event_id,
                current_event_id: event.event_id,
            });
        }
        prev = Some(event);
    }

    Ok(())
}

fn advance_measure(
    from_measure: u32,
    to_measure: u32,
    prev_key: KeySignature,
    key_map: &BTreeMap<u32, KeySignature>,
    scope_state: &mut BTreeMap<ScopeKey, AccidentalAlter>,
    pending_restore: &mut BTreeMap<StaffStepKey, (u32, AccidentalAlter)>,
    consumed_restore: &mut BTreeSet<(u8, PitchClassPos)>,
    measure_step_altered: &mut BTreeMap<(u8, DiatonicStep), BTreeMap<i8, AccidentalAlter>>,
    tied_from_prev_measure: &mut BTreeMap<VoicePitchKey, AccidentalAlter>,
    active_tie_out: &mut BTreeMap<VoicePitchKey, AccidentalAlter>,
    tied_released_this_measure: &mut BTreeMap<VoicePitchKey, AccidentalAlter>,
) -> (KeySignature, BTreeSet<DiatonicStep>) {
    for ((staff_index, _voice, pitch), alter) in scope_state.iter() {
        let key_alter = prev_key.alter_for_step(pitch.step);
        if *alter != key_alter {
            pending_restore.insert((*staff_index, pitch.step), (from_measure, *alter));
        }
    }

    scope_state.clear();
    measure_step_altered.clear();
    consumed_restore.clear();
    tied_released_this_measure.clear();

    if to_measure == from_measure + 1 {
        *tied_from_prev_measure = active_tie_out.clone();
    } else {
        tied_from_prev_measure.clear();
    }
    active_tie_out.clear();

    let mut current_key = prev_key;
    let mut changed_steps = BTreeSet::new();
    for (measure_idx, new_key) in key_map.range((from_measure + 1)..=to_measure) {
        if *measure_idx <= to_measure {
            for idx in 0..7u8 {
                if let Some(step) = DiatonicStep::from_index(idx)
                    && current_key.alter_for_step(step) != new_key.alter_for_step(step)
                {
                    changed_steps.insert(step);
                }
            }
            current_key = *new_key;
        }
    }

    (current_key, changed_steps)
}

pub fn resolve_accidentals(
    initial_key: KeySignature,
    key_changes: &[MeasureKeyChange],
    events: &[MeasureNoteEvent],
    policy: &AccidentalPolicy,
) -> Result<AccidentalResolutionReport, AccidentalSpecError> {
    let mut active_key = KeySignature::new(initial_key.fifths)?;
    let key_map = validate_key_changes(key_changes)?;
    validate_events(events)?;

    let mut current_measure: Option<u32> = None;
    let mut key_changed_steps = BTreeSet::new();
    let mut key_changed_restated: BTreeSet<(u8, PitchClassPos)> = BTreeSet::new();

    let mut scope_state: BTreeMap<ScopeKey, AccidentalAlter> = BTreeMap::new();
    let mut measure_step_altered: BTreeMap<(u8, DiatonicStep), BTreeMap<i8, AccidentalAlter>> =
        BTreeMap::new();
    let mut pending_restore: BTreeMap<StaffStepKey, (u32, AccidentalAlter)> = BTreeMap::new();
    let mut consumed_restore: BTreeSet<(u8, PitchClassPos)> = BTreeSet::new();

    let mut tied_from_prev_measure: BTreeMap<VoicePitchKey, AccidentalAlter> = BTreeMap::new();
    let mut active_tie_out: BTreeMap<VoicePitchKey, AccidentalAlter> = BTreeMap::new();
    let mut tied_released_this_measure: BTreeMap<VoicePitchKey, AccidentalAlter> = BTreeMap::new();

    let mut modified_steps_by_measure: BTreeMap<u32, BTreeSet<DiatonicStep>> = BTreeMap::new();
    let mut resolved_events = Vec::with_capacity(events.len());
    let mut summary = AccidentalResolutionSummary::default();

    for event in events {
        match current_measure {
            None => {
                let first_measure = event.measure_index;
                for (_m, key) in key_map.range(..=first_measure) {
                    for idx in 0..7u8 {
                        if let Some(step) = DiatonicStep::from_index(idx)
                            && active_key.alter_for_step(step) != key.alter_for_step(step)
                        {
                            key_changed_steps.insert(step);
                        }
                    }
                    active_key = *key;
                }
                current_measure = Some(first_measure);
            }
            Some(prev_measure) if event.measure_index > prev_measure => {
                let (next_key, changed_steps) = advance_measure(
                    prev_measure,
                    event.measure_index,
                    active_key,
                    &key_map,
                    &mut scope_state,
                    &mut pending_restore,
                    &mut consumed_restore,
                    &mut measure_step_altered,
                    &mut tied_from_prev_measure,
                    &mut active_tie_out,
                    &mut tied_released_this_measure,
                );
                active_key = next_key;
                key_changed_steps = changed_steps;
                key_changed_restated.clear();
                current_measure = Some(event.measure_index);
            }
            Some(_) => {}
        }

        let scope_voice = if policy.cross_voice_scope_sharing {
            0
        } else {
            event.voice_index
        };
        let scope_key: ScopeKey = (event.staff_index, scope_voice, event.pitch);
        let voice_pitch_key: VoicePitchKey = (event.staff_index, event.voice_index, event.pitch);
        let staff_step_key: StaffStepKey = (event.staff_index, event.pitch.step);

        let key_alter = active_key.alter_for_step(event.pitch.step);
        let override_before = scope_state.get(&scope_key).copied();
        let effective_state = override_before.unwrap_or(key_alter);

        let is_barline_tie_cont = matches!(event.tie_role, TieRole::Continue | TieRole::End)
            && tied_from_prev_measure.get(&voice_pitch_key).copied() == Some(event.sounding_alter);

        let (visibility, displayed_alter, parenthesized, reason) = if is_barline_tie_cont {
            if event.tie_role == TieRole::End {
                tied_from_prev_measure.remove(&voice_pitch_key);
                tied_released_this_measure.insert(voice_pitch_key, event.sounding_alter);
            } else {
                active_tie_out.insert(voice_pitch_key, event.sounding_alter);
            }
            summary.tie_hidden_count += 1;
            (
                AccidentalVisibility::Hidden,
                None,
                false,
                AccidentalReason::TieContinuationHidden,
            )
        } else if event.force_courtesy {
            (
                AccidentalVisibility::CourtesyParenthesized,
                Some(event.sounding_alter),
                true,
                AccidentalReason::ForcedCourtesy,
            )
        } else if policy.restate_after_barline_tie_release
            && tied_released_this_measure.get(&voice_pitch_key).copied()
                == Some(event.sounding_alter)
            && event.sounding_alter != key_alter
        {
            tied_released_this_measure.remove(&voice_pitch_key);
            summary.tie_release_restate_count += 1;
            (
                AccidentalVisibility::Explicit,
                Some(event.sounding_alter),
                false,
                AccidentalReason::TiedMeasureReleaseRestatement,
            )
        } else if event.sounding_alter != effective_state {
            (
                AccidentalVisibility::Explicit,
                Some(event.sounding_alter),
                false,
                AccidentalReason::ExplicitOverride,
            )
        } else if policy.restate_same_pitch_on_key_change
            && key_changed_steps.contains(&event.pitch.step)
            && key_changed_restated.insert((event.staff_index, event.pitch))
        {
            (
                AccidentalVisibility::CourtesyParenthesized,
                Some(event.sounding_alter),
                true,
                AccidentalReason::KeyChangeRestatement,
            )
        } else if policy.cross_octave_courtesy_in_measure
            && measure_step_altered
                .get(&staff_step_key)
                .is_some_and(|octave_map| {
                    octave_map.iter().any(|(oct, alter)| {
                        *oct != event.pitch.octave && *alter != event.sounding_alter
                    })
                })
        {
            summary.cross_octave_courtesy_count += 1;
            (
                AccidentalVisibility::CourtesyParenthesized,
                Some(event.sounding_alter),
                true,
                AccidentalReason::CrossOctaveCourtesy,
            )
        } else if policy.next_measure_restore_courtesy
            && event.sounding_alter == key_alter
            && !consumed_restore.contains(&(event.staff_index, event.pitch))
            && pending_restore
                .get(&staff_step_key)
                .is_some_and(|(origin_measure, prev_alter)| {
                    event.measure_index > *origin_measure
                        && event.measure_index - *origin_measure
                            <= policy.max_courtesy_lookahead_measures
                        && *prev_alter != event.sounding_alter
                })
        {
            consumed_restore.insert((event.staff_index, event.pitch));
            summary.next_measure_restore_count += 1;
            (
                AccidentalVisibility::CourtesyParenthesized,
                Some(event.sounding_alter),
                true,
                AccidentalReason::NextMeasureKeyRestoreCourtesy,
            )
        } else {
            (
                AccidentalVisibility::Hidden,
                None,
                false,
                AccidentalReason::MatchesActiveState,
            )
        };

        if !is_barline_tie_cont {
            if matches!(event.tie_role, TieRole::Start | TieRole::Continue) {
                active_tie_out.insert(voice_pitch_key, event.sounding_alter);
            } else {
                active_tie_out.remove(&voice_pitch_key);
            }
            if event.sounding_alter != key_alter || displayed_alter.is_some() {
                scope_state.insert(scope_key, event.sounding_alter);
            }
            if event.sounding_alter != key_alter {
                measure_step_altered
                    .entry(staff_step_key)
                    .or_default()
                    .insert(event.pitch.octave, event.sounding_alter);
                modified_steps_by_measure
                    .entry(event.measure_index)
                    .or_default()
                    .insert(event.pitch.step);
            }
        } else if event.sounding_alter != key_alter {
            modified_steps_by_measure
                .entry(event.measure_index)
                .or_default()
                .insert(event.pitch.step);
        }

        summary.total_events += 1;
        match visibility {
            AccidentalVisibility::Hidden => summary.hidden_count += 1,
            AccidentalVisibility::Explicit => summary.explicit_count += 1,
            AccidentalVisibility::CourtesyParenthesized => {
                summary.courtesy_parenthesized_count += 1;
            }
        }

        resolved_events.push(ResolvedAccidental {
            event_id: event.event_id,
            measure_index: event.measure_index,
            tick_in_measure: event.tick_in_measure,
            staff_index: event.staff_index,
            voice_index: event.voice_index,
            pitch: event.pitch,
            sounding_alter: event.sounding_alter,
            displayed_alter,
            visibility,
            parenthesized,
            reason,
            active_measure_override_before: override_before,
            key_signature_alter: key_alter,
        });
    }

    Ok(AccidentalResolutionReport {
        events: resolved_events,
        summary,
        modified_steps_by_measure,
    })
}

pub fn format_accidental_token(resolved: &ResolvedAccidental) -> String {
    match resolved.displayed_alter {
        None => String::new(),
        Some(alter) if resolved.parenthesized => format!("({})", alter.symbol()),
        Some(alter) => alter.symbol().to_string(),
    }
}

pub fn collect_courtesy_events(report: &AccidentalResolutionReport) -> Vec<&ResolvedAccidental> {
    report
        .events
        .iter()
        .filter(|event| event.visibility == AccidentalVisibility::CourtesyParenthesized)
        .collect()
}

pub fn filter_measure_events(
    report: &AccidentalResolutionReport,
    measure_index: u32,
) -> Vec<&ResolvedAccidental> {
    report
        .events
        .iter()
        .filter(|event| event.measure_index == measure_index)
        .collect()
}

#[cfg(test)]
mod tests;
