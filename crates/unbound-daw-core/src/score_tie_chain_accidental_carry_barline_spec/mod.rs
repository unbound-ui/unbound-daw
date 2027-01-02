use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
    pub fn semitone_offset(self) -> i8 {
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

    pub fn fifths_order_sharp() -> [Self; 7] {
        [
            Self::F,
            Self::C,
            Self::G,
            Self::D,
            Self::A,
            Self::E,
            Self::B,
        ]
    }

    pub fn fifths_order_flat() -> [Self; 7] {
        [
            Self::B,
            Self::E,
            Self::A,
            Self::D,
            Self::G,
            Self::C,
            Self::F,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Accidental {
    DoubleFlat,
    Flat,
    Natural,
    Sharp,
    DoubleSharp,
}

impl Accidental {
    pub fn alter_semitones(self) -> i8 {
        match self {
            Self::DoubleFlat => -2,
            Self::Flat => -1,
            Self::Natural => 0,
            Self::Sharp => 1,
            Self::DoubleSharp => 2,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SpelledPitch {
    pub step: DiatonicStep,
    pub octave: i8,
    pub accidental: Accidental,
}

impl SpelledPitch {
    pub fn new(
        step: DiatonicStep,
        octave: i8,
        accidental: Accidental,
    ) -> Result<Self, TieCarryError> {
        let pitch = Self {
            step,
            octave,
            accidental,
        };
        pitch.validate()?;
        Ok(pitch)
    }

    pub fn validate(self) -> Result<(), TieCarryError> {
        if !(0..=9).contains(&self.octave) {
            return Err(TieCarryError::InvalidOctave {
                octave: self.octave,
            });
        }
        let midi = self.raw_midi();
        if !(0..=127).contains(&midi) {
            return Err(TieCarryError::PitchOutOfMidiRange { raw_midi: midi });
        }
        Ok(())
    }

    fn raw_midi(self) -> i16 {
        (i16::from(self.octave) + 1) * 12
            + i16::from(self.step.semitone_offset())
            + i16::from(self.accidental.alter_semitones())
    }

    pub fn midi_number(self) -> Result<u8, TieCarryError> {
        self.validate()?;
        u8::try_from(self.raw_midi()).map_err(|_| TieCarryError::PitchOutOfMidiRange {
            raw_midi: self.raw_midi(),
        })
    }

    pub fn same_diatonic_position(self, other: Self) -> bool {
        self.step == other.step && self.octave == other.octave
    }

    pub fn matches_sounding_pitch(self, other: Self) -> bool {
        self.same_diatonic_position(other) && self.accidental == other.accidental
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PitchKey {
    pub staff_index: u16,
    pub voice_index: u8,
    pub step: DiatonicStep,
    pub octave: i8,
}

impl PitchKey {
    pub fn from_event(staff_index: u16, voice_index: u8, pitch: SpelledPitch) -> Self {
        Self {
            staff_index,
            voice_index,
            step: pitch.step,
            octave: pitch.octave,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MeasurePitchKey {
    pub staff_index: u16,
    pub step: DiatonicStep,
    pub octave: i8,
}

impl MeasurePitchKey {
    pub fn from_event(staff_index: u16, pitch: SpelledPitch) -> Self {
        Self {
            staff_index,
            step: pitch.step,
            octave: pitch.octave,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeySignature {
    pub fifths: i8,
}

impl KeySignature {
    pub fn new(fifths: i8) -> Result<Self, TieCarryError> {
        if !(-7..=7).contains(&fifths) {
            return Err(TieCarryError::InvalidKeySignature { fifths });
        }
        Ok(Self { fifths })
    }

    pub fn default_accidental(self, step: DiatonicStep) -> Accidental {
        if self.fifths > 0 {
            let count = usize::from(self.fifths.unsigned_abs());
            let sharps = DiatonicStep::fifths_order_sharp();
            for item in sharps.iter().take(count) {
                if *item == step {
                    return Accidental::Sharp;
                }
            }
            Accidental::Natural
        } else if self.fifths < 0 {
            let count = usize::from(self.fifths.unsigned_abs());
            let flats = DiatonicStep::fifths_order_flat();
            for item in flats.iter().take(count) {
                if *item == step {
                    return Accidental::Flat;
                }
            }
            Accidental::Natural
        } else {
            Accidental::Natural
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarlineKind {
    Regular,
    Double,
    Final,
    RepeatStart,
    RepeatEnd,
    RepeatBoth,
}

impl BarlineKind {
    pub fn is_repeat_barrier(self) -> bool {
        matches!(self, Self::RepeatStart | Self::RepeatEnd | Self::RepeatBoth)
    }

    pub fn is_section_barrier(self) -> bool {
        matches!(self, Self::Double | Self::Final)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakKind {
    None,
    SystemBreak,
    PageBreak,
    SectionBreak,
}

impl BreakKind {
    pub fn is_break(self) -> bool {
        !matches!(self, Self::None)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TieContinuation {
    None,
    Start,
    Continue,
    Stop,
}

impl TieContinuation {
    pub fn has_incoming(self) -> bool {
        matches!(self, Self::Continue | Self::Stop)
    }

    pub fn has_outgoing(self) -> bool {
        matches!(self, Self::Start | Self::Continue)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakReprintPolicy {
    ParenthesizedOnSystemAndPage,
    BareOnSystemAndPage,
    SuppressOnSystemReprintOnPage,
    AlwaysSuppress,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccidentalVisibility {
    HiddenCarriedByTie,
    HiddenByContext,
    PrintedStandard,
    CourtesyParenthesized,
    CourtesyBare,
}

impl AccidentalVisibility {
    pub fn is_printed(self) -> bool {
        matches!(
            self,
            Self::PrintedStandard | Self::CourtesyParenthesized | Self::CourtesyBare
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReprintReason {
    SystemBreak,
    PageBreak,
    SectionBreak,
    KeySignatureChange,
    ClefChange,
    PostTieReattack,
    ExplicitRestate,
    NextMeasureReset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterruptionKind {
    None,
    PitchMismatch,
    ChainIdMismatch,
    MissingTieOrigin,
    RepeatBarlineCut,
    ClefChange,
    KeySignatureChange,
    RestInterruptsChain,
    SpanLimitExceeded,
    ExplicitCancelRestate,
}

impl InterruptionKind {
    pub fn is_interrupted(self) -> bool {
        !matches!(self, Self::None)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuditEventKind {
    TieStarted,
    CarriedAcrossBarline,
    ReprintedOnBreak,
    TieEnded,
    Interrupted,
    ReattackRestated,
    CancelledByBarline,
    CancelledByKeyChange,
    CancelledByClefChange,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TieChainEvent {
    pub event_id: u64,
    pub staff_index: u16,
    pub voice_index: u8,
    pub measure_number: u32,
    pub beat_tick: u32,
    pub pitch: SpelledPitch,
    pub tie: TieContinuation,
    pub chain_id: Option<u64>,
    pub barline_before: BarlineKind,
    pub break_before: BreakKind,
    pub is_rest: bool,
    pub is_grace: bool,
    pub has_explicit_restate: bool,
    pub clef_changed_before: bool,
    pub key_sig_before: Option<KeySignature>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CarryRuleConfig {
    pub break_reprint_policy: BreakReprintPolicy,
    pub reprint_natural_after_tie_end: bool,
    pub print_courtesy_on_post_tie_reattack: bool,
    pub cancel_at_repeat_barline: bool,
    pub cancel_on_clef_change: bool,
    pub cancel_on_key_change: bool,
    pub max_chain_span_measures: u32,
    pub max_events_per_pass: usize,
    pub max_audit_entries: usize,
}

pub fn default_carry_rule_config() -> CarryRuleConfig {
    CarryRuleConfig {
        break_reprint_policy: BreakReprintPolicy::ParenthesizedOnSystemAndPage,
        reprint_natural_after_tie_end: true,
        print_courtesy_on_post_tie_reattack: true,
        cancel_at_repeat_barline: true,
        cancel_on_clef_change: true,
        cancel_on_key_change: true,
        max_chain_span_measures: 64,
        max_events_per_pass: 10000,
        max_audit_entries: 4096,
    }
}

impl CarryRuleConfig {
    pub fn validate(&self) -> Result<(), TieCarryError> {
        if self.max_chain_span_measures == 0 {
            return Err(TieCarryError::InvalidConfig {
                reason: String::from("延音线跨小节最大跨度必须大于零"),
            });
        }
        if self.max_events_per_pass == 0 {
            return Err(TieCarryError::InvalidConfig {
                reason: String::from("单次评估允许的最大事件数必须大于零"),
            });
        }
        if self.max_audit_entries == 0 {
            return Err(TieCarryError::InvalidConfig {
                reason: String::from("审计日志上限必须大于零"),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedNoteAccidental {
    pub event_id: u64,
    pub chain_id: Option<u64>,
    pub measure_number: u32,
    pub staff_index: u16,
    pub voice_index: u8,
    pub pitch: SpelledPitch,
    pub visibility: AccidentalVisibility,
    pub effective_accidental: Accidental,
    pub carried_from_measure: Option<u32>,
    pub triggered_reprint_reason: Option<ReprintReason>,
    pub interruption: InterruptionKind,
    pub requires_natural_cancel: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CarryAuditEntry {
    pub seq: u64,
    pub event_id: u64,
    pub kind: AuditEventKind,
    pub measure_number: u32,
    pub summary_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TieChainCarrySummary {
    pub total_events: usize,
    pub tie_starts: usize,
    pub cross_barline_carries: usize,
    pub hidden_by_tie: usize,
    pub system_reprints: usize,
    pub page_reprints: usize,
    pub interruptions: usize,
    pub cancellations: usize,
    pub active_chains_remaining: usize,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TieChainCarryReport {
    pub resolved: Vec<ResolvedNoteAccidental>,
    pub audit_log: Vec<CarryAuditEntry>,
    pub summary: TieChainCarrySummary,
    pub interrupted_chains: BTreeSet<u64>,
    pub carry_counts_by_measure: BTreeMap<u32, usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ActiveTieState {
    chain_id: u64,
    start_measure: u32,
    last_measure: u32,
    pitch: SpelledPitch,
    span_measures: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PostTieReminder {
    ended_measure: u32,
    previous_accidental: Accidental,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TieCarryError {
    InvalidConfig { reason: String },
    InvalidOctave { octave: i8 },
    PitchOutOfMidiRange { raw_midi: i16 },
    InvalidKeySignature { fifths: i8 },
    TooManyEvents { actual: usize, limit: usize },
    DuplicateEventId { event_id: u64 },
    UnsortedMeasureOrder { previous: u32, current: u32 },
    MissingChainIdForTie { event_id: u64 },
    UnexpectedChainIdWithoutTie { event_id: u64 },
    ZeroMeasureNumber { event_id: u64 },
}

impl TieCarryError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidConfig { reason } => format!("延音线规则配置无效：{}", reason),
            Self::InvalidOctave { octave } => {
                format!("音高八度 {} 超出合法范围 0..=9", octave)
            }
            Self::PitchOutOfMidiRange { raw_midi } => {
                format!("拼写音高对应的 MIDI 编号 {} 超出范围 0..=127", raw_midi)
            }
            Self::InvalidKeySignature { fifths } => {
                format!("调号五度圈索引 {} 超出合法范围 -7..=7", fifths)
            }
            Self::TooManyEvents { actual, limit } => {
                format!("输入事件数量 {} 超过上限 {}", actual, limit)
            }
            Self::DuplicateEventId { event_id } => {
                format!("检测到重复事件编号 {}", event_id)
            }
            Self::UnsortedMeasureOrder { previous, current } => {
                format!(
                    "事件小节号未按非递减排序：前序 {}，当前 {}",
                    previous, current
                )
            }
            Self::MissingChainIdForTie { event_id } => {
                format!("事件 {} 属于延音线链，但缺少 chain_id", event_id)
            }
            Self::UnexpectedChainIdWithoutTie { event_id } => {
                format!("事件 {} 未声明延音线标记，但携带了 chain_id", event_id)
            }
            Self::ZeroMeasureNumber { event_id } => {
                format!("事件 {} 的小节号必须从 1 开始", event_id)
            }
        }
    }
}

impl fmt::Display for TieCarryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh())
    }
}

impl Error for TieCarryError {}

pub struct TieChainAccidentalCarryEngine {
    config: CarryRuleConfig,
    active_key_sig: KeySignature,
}

impl TieChainAccidentalCarryEngine {
    pub fn new(
        config: CarryRuleConfig,
        initial_key_sig: KeySignature,
    ) -> Result<Self, TieCarryError> {
        config.validate()?;
        KeySignature::new(initial_key_sig.fifths)?;
        Ok(Self {
            config,
            active_key_sig: initial_key_sig,
        })
    }

    pub fn config(&self) -> CarryRuleConfig {
        self.config
    }

    pub fn evaluate(&self, events: &[TieChainEvent]) -> Result<TieChainCarryReport, TieCarryError> {
        if events.len() > self.config.max_events_per_pass {
            return Err(TieCarryError::TooManyEvents {
                actual: events.len(),
                limit: self.config.max_events_per_pass,
            });
        }

        let mut seen_ids: BTreeSet<u64> = BTreeSet::new();
        let mut last_measure: Option<u32> = None;

        for event in events {
            if event.measure_number == 0 {
                return Err(TieCarryError::ZeroMeasureNumber {
                    event_id: event.event_id,
                });
            }
            if !seen_ids.insert(event.event_id) {
                return Err(TieCarryError::DuplicateEventId {
                    event_id: event.event_id,
                });
            }
            if let Some(prev) = last_measure {
                if event.measure_number < prev {
                    return Err(TieCarryError::UnsortedMeasureOrder {
                        previous: prev,
                        current: event.measure_number,
                    });
                }
            }
            last_measure = Some(event.measure_number);

            if !event.is_rest {
                event.pitch.validate()?;
            }
            if let Some(ks) = event.key_sig_before {
                KeySignature::new(ks.fifths)?;
            }
            if !event.is_rest {
                if !matches!(event.tie, TieContinuation::None) && event.chain_id.is_none() {
                    return Err(TieCarryError::MissingChainIdForTie {
                        event_id: event.event_id,
                    });
                }
                if matches!(event.tie, TieContinuation::None) && event.chain_id.is_some() {
                    return Err(TieCarryError::UnexpectedChainIdWithoutTie {
                        event_id: event.event_id,
                    });
                }
            }
        }

        let mut current_key_sig = self.active_key_sig;
        let mut current_measure: u32 = 0;
        let mut measure_state: BTreeMap<MeasurePitchKey, Accidental> = BTreeMap::new();
        let mut active_ties: BTreeMap<PitchKey, ActiveTieState> = BTreeMap::new();
        let mut post_tie_reminders: BTreeMap<MeasurePitchKey, PostTieReminder> = BTreeMap::new();
        let mut interrupted_chains: BTreeSet<u64> = BTreeSet::new();
        let mut carry_counts_by_measure: BTreeMap<u32, usize> = BTreeMap::new();
        let mut resolved: Vec<ResolvedNoteAccidental> = Vec::with_capacity(events.len());
        let mut audit_log: Vec<CarryAuditEntry> = Vec::new();
        let mut audit_seq: u64 = 0;

        let mut tie_starts: usize = 0;
        let mut cross_barline_carries: usize = 0;
        let mut hidden_by_tie: usize = 0;
        let mut system_reprints: usize = 0;
        let mut page_reprints: usize = 0;
        let mut interruptions: usize = 0;
        let mut cancellations: usize = 0;

        for event in events {
            let entering_new_measure = event.measure_number != current_measure;
            if entering_new_measure {
                measure_state.clear();
                current_measure = event.measure_number;
            }

            let mut key_changed = false;
            if let Some(new_ks) = event.key_sig_before {
                if new_ks.fifths != current_key_sig.fifths {
                    current_key_sig = new_ks;
                    key_changed = true;
                }
            }

            if key_changed && self.config.cancel_on_key_change {
                measure_state.clear();
                post_tie_reminders.clear();
            }

            if event.is_rest {
                if let Some(chain_id) = event.chain_id {
                    let keys_to_cancel: Vec<PitchKey> = active_ties
                        .iter()
                        .filter(|(k, v)| {
                            k.staff_index == event.staff_index
                                && k.voice_index == event.voice_index
                                && v.chain_id == chain_id
                        })
                        .map(|(k, _)| *k)
                        .collect();
                    for k in keys_to_cancel {
                        active_ties.remove(&k);
                        interrupted_chains.insert(chain_id);
                        interruptions += 1;
                        Self::push_audit(
                            &mut audit_log,
                            self.config.max_audit_entries,
                            &mut audit_seq,
                            event.event_id,
                            AuditEventKind::Interrupted,
                            event.measure_number,
                            format!("休止符中断延音线链 {}", chain_id),
                        );
                    }
                }
                continue;
            }

            let pkey = PitchKey::from_event(event.staff_index, event.voice_index, event.pitch);
            let mkey = MeasurePitchKey::from_event(event.staff_index, event.pitch);
            let context_accidental = measure_state
                .get(&mkey)
                .copied()
                .unwrap_or_else(|| current_key_sig.default_accidental(event.pitch.step));
            let key_sig_accidental = current_key_sig.default_accidental(event.pitch.step);

            let mut visibility = AccidentalVisibility::HiddenByContext;
            let mut carried_from_measure: Option<u32> = None;
            let mut reprint_reason: Option<ReprintReason> = None;
            let mut interruption = InterruptionKind::None;
            let mut requires_natural_cancel = false;

            if event.tie.has_incoming() {
                let incoming_chain_id = event.chain_id.unwrap_or(0);
                let active_opt = active_ties.get(&pkey).copied();
                match active_opt {
                    None => {
                        interruption = InterruptionKind::MissingTieOrigin;
                        interrupted_chains.insert(incoming_chain_id);
                        interruptions += 1;
                        visibility = AccidentalVisibility::PrintedStandard;
                        Self::push_audit(
                            &mut audit_log,
                            self.config.max_audit_entries,
                            &mut audit_seq,
                            event.event_id,
                            AuditEventKind::Interrupted,
                            event.measure_number,
                            format!(
                                "延音线链 {} 缺少起始音符，回退为标准重印",
                                incoming_chain_id
                            ),
                        );
                    }
                    Some(mut state) => {
                        let span = event.measure_number.saturating_sub(state.start_measure);
                        if state.chain_id != incoming_chain_id {
                            interruption = InterruptionKind::ChainIdMismatch;
                            interrupted_chains.insert(state.chain_id);
                            interrupted_chains.insert(incoming_chain_id);
                            active_ties.remove(&pkey);
                            interruptions += 1;
                            visibility = AccidentalVisibility::PrintedStandard;
                            Self::push_audit(
                                &mut audit_log,
                                self.config.max_audit_entries,
                                &mut audit_seq,
                                event.event_id,
                                AuditEventKind::Interrupted,
                                event.measure_number,
                                format!(
                                    "延音线链编号不一致（预期 {}，实际 {}）",
                                    state.chain_id, incoming_chain_id
                                ),
                            );
                        } else if !state.pitch.matches_sounding_pitch(event.pitch) {
                            interruption = InterruptionKind::PitchMismatch;
                            interrupted_chains.insert(state.chain_id);
                            active_ties.remove(&pkey);
                            interruptions += 1;
                            visibility = AccidentalVisibility::PrintedStandard;
                            requires_natural_cancel = event.pitch.accidental == Accidental::Natural
                                && state.pitch.accidental != Accidental::Natural;
                            Self::push_audit(
                                &mut audit_log,
                                self.config.max_audit_entries,
                                &mut audit_seq,
                                event.event_id,
                                AuditEventKind::Interrupted,
                                event.measure_number,
                                format!(
                                    "延音线链 {} 音高或升降号变更，取消继承并重印",
                                    state.chain_id
                                ),
                            );
                        } else if span > self.config.max_chain_span_measures {
                            interruption = InterruptionKind::SpanLimitExceeded;
                            interrupted_chains.insert(state.chain_id);
                            active_ties.remove(&pkey);
                            interruptions += 1;
                            visibility = AccidentalVisibility::PrintedStandard;
                            Self::push_audit(
                                &mut audit_log,
                                self.config.max_audit_entries,
                                &mut audit_seq,
                                event.event_id,
                                AuditEventKind::Interrupted,
                                event.measure_number,
                                format!(
                                    "延音线链 {} 跨小节数 {} 超过上限 {}",
                                    state.chain_id, span, self.config.max_chain_span_measures
                                ),
                            );
                        } else if event.barline_before.is_repeat_barrier()
                            && self.config.cancel_at_repeat_barline
                        {
                            interruption = InterruptionKind::RepeatBarlineCut;
                            interrupted_chains.insert(state.chain_id);
                            active_ties.remove(&pkey);
                            interruptions += 1;
                            cancellations += 1;
                            visibility = AccidentalVisibility::PrintedStandard;
                            Self::push_audit(
                                &mut audit_log,
                                self.config.max_audit_entries,
                                &mut audit_seq,
                                event.event_id,
                                AuditEventKind::CancelledByBarline,
                                event.measure_number,
                                format!("反复小节线打断延音线链 {} 继承", state.chain_id),
                            );
                        } else if key_changed && self.config.cancel_on_key_change {
                            interruption = InterruptionKind::KeySignatureChange;
                            interrupted_chains.insert(state.chain_id);
                            active_ties.remove(&pkey);
                            interruptions += 1;
                            cancellations += 1;
                            visibility = AccidentalVisibility::CourtesyParenthesized;
                            reprint_reason = Some(ReprintReason::KeySignatureChange);
                            Self::push_audit(
                                &mut audit_log,
                                self.config.max_audit_entries,
                                &mut audit_seq,
                                event.event_id,
                                AuditEventKind::CancelledByKeyChange,
                                event.measure_number,
                                format!("调号变更取消延音线链 {} 并触发提醒重印", state.chain_id),
                            );
                        } else if event.clef_changed_before && self.config.cancel_on_clef_change {
                            interruption = InterruptionKind::ClefChange;
                            interrupted_chains.insert(state.chain_id);
                            active_ties.remove(&pkey);
                            interruptions += 1;
                            cancellations += 1;
                            visibility = AccidentalVisibility::CourtesyParenthesized;
                            reprint_reason = Some(ReprintReason::ClefChange);
                            Self::push_audit(
                                &mut audit_log,
                                self.config.max_audit_entries,
                                &mut audit_seq,
                                event.event_id,
                                AuditEventKind::CancelledByClefChange,
                                event.measure_number,
                                format!("谱号变更取消延音线链 {} 并触发提醒重印", state.chain_id),
                            );
                        } else {
                            let crossed_barline = event.measure_number > state.last_measure;
                            if crossed_barline {
                                cross_barline_carries += 1;
                                *carry_counts_by_measure
                                    .entry(event.measure_number)
                                    .or_insert(0) += 1;
                                carried_from_measure = Some(state.last_measure);
                                Self::push_audit(
                                    &mut audit_log,
                                    self.config.max_audit_entries,
                                    &mut audit_seq,
                                    event.event_id,
                                    AuditEventKind::CarriedAcrossBarline,
                                    event.measure_number,
                                    format!(
                                        "延音线链 {} 从第 {} 小节继承 {} 至第 {} 小节",
                                        state.chain_id,
                                        state.last_measure,
                                        state.pitch.accidental.label_zh(),
                                        event.measure_number
                                    ),
                                );
                            }

                            if event.has_explicit_restate {
                                visibility = AccidentalVisibility::PrintedStandard;
                                reprint_reason = Some(ReprintReason::ExplicitRestate);
                                Self::push_audit(
                                    &mut audit_log,
                                    self.config.max_audit_entries,
                                    &mut audit_seq,
                                    event.event_id,
                                    AuditEventKind::ReattackRestated,
                                    event.measure_number,
                                    format!("延音线链 {} 显式重申临时升降号", state.chain_id),
                                );
                            } else if event.break_before.is_break() {
                                let (break_vis, reason) = Self::resolve_break_visibility(
                                    self.config.break_reprint_policy,
                                    event.break_before,
                                );
                                visibility = break_vis;
                                reprint_reason = reason;
                                if break_vis.is_printed() {
                                    match event.break_before {
                                        BreakKind::SystemBreak => system_reprints += 1,
                                        BreakKind::PageBreak => page_reprints += 1,
                                        BreakKind::SectionBreak => system_reprints += 1,
                                        BreakKind::None => {}
                                    }
                                    Self::push_audit(
                                        &mut audit_log,
                                        self.config.max_audit_entries,
                                        &mut audit_seq,
                                        event.event_id,
                                        AuditEventKind::ReprintedOnBreak,
                                        event.measure_number,
                                        format!("延音线链 {} 跨行或跨页提醒重印", state.chain_id),
                                    );
                                } else {
                                    hidden_by_tie += 1;
                                }
                            } else {
                                visibility = AccidentalVisibility::HiddenCarriedByTie;
                                hidden_by_tie += 1;
                            }

                            state.last_measure = event.measure_number;
                            state.span_measures = span;

                            if event.tie.has_outgoing() {
                                active_ties.insert(pkey, state);
                            } else {
                                active_ties.remove(&pkey);
                                if event.pitch.accidental != key_sig_accidental {
                                    post_tie_reminders.insert(
                                        mkey,
                                        PostTieReminder {
                                            ended_measure: event.measure_number,
                                            previous_accidental: event.pitch.accidental,
                                        },
                                    );
                                }
                                Self::push_audit(
                                    &mut audit_log,
                                    self.config.max_audit_entries,
                                    &mut audit_seq,
                                    event.event_id,
                                    AuditEventKind::TieEnded,
                                    event.measure_number,
                                    format!("延音线链 {} 正常结束", state.chain_id),
                                );
                            }
                        }
                    }
                }
            } else {
                if let Some(prev_active) = active_ties.remove(&pkey) {
                    interruption = InterruptionKind::ExplicitCancelRestate;
                    interrupted_chains.insert(prev_active.chain_id);
                    interruptions += 1;
                    cancellations += 1;
                    Self::push_audit(
                        &mut audit_log,
                        self.config.max_audit_entries,
                        &mut audit_seq,
                        event.event_id,
                        AuditEventKind::Interrupted,
                        event.measure_number,
                        format!("新起音打断未闭合延音线链 {}", prev_active.chain_id),
                    );
                }

                if event.pitch.accidental != context_accidental {
                    visibility = AccidentalVisibility::PrintedStandard;
                    if event.pitch.accidental == Accidental::Natural
                        && context_accidental != Accidental::Natural
                    {
                        requires_natural_cancel = true;
                    }
                    if key_changed {
                        reprint_reason = Some(ReprintReason::KeySignatureChange);
                    } else if event.clef_changed_before {
                        reprint_reason = Some(ReprintReason::ClefChange);
                    }
                } else if event.has_explicit_restate {
                    visibility = AccidentalVisibility::PrintedStandard;
                    reprint_reason = Some(ReprintReason::ExplicitRestate);
                } else if let Some(reminder) = post_tie_reminders.get(&mkey).copied() {
                    if reminder.ended_measure == event.measure_number
                        && self.config.print_courtesy_on_post_tie_reattack
                        && reminder.previous_accidental == event.pitch.accidental
                    {
                        visibility = AccidentalVisibility::CourtesyParenthesized;
                        reprint_reason = Some(ReprintReason::PostTieReattack);
                        post_tie_reminders.remove(&mkey);
                    } else if reminder.ended_measure < event.measure_number
                        && self.config.reprint_natural_after_tie_end
                        && reminder.previous_accidental != key_sig_accidental
                        && event.pitch.accidental == key_sig_accidental
                    {
                        visibility = AccidentalVisibility::CourtesyParenthesized;
                        reprint_reason = Some(ReprintReason::NextMeasureReset);
                        requires_natural_cancel = event.pitch.accidental == Accidental::Natural;
                        post_tie_reminders.remove(&mkey);
                    } else if reminder.ended_measure < event.measure_number {
                        post_tie_reminders.remove(&mkey);
                    }
                } else if event.is_grace && event.pitch.accidental != key_sig_accidental {
                    visibility = AccidentalVisibility::CourtesyParenthesized;
                    reprint_reason = Some(ReprintReason::ExplicitRestate);
                }

                if event.tie.has_outgoing() {
                    let chain_id = event.chain_id.unwrap_or(0);
                    active_ties.insert(
                        pkey,
                        ActiveTieState {
                            chain_id,
                            start_measure: event.measure_number,
                            last_measure: event.measure_number,
                            pitch: event.pitch,
                            span_measures: 0,
                        },
                    );
                    tie_starts += 1;
                    Self::push_audit(
                        &mut audit_log,
                        self.config.max_audit_entries,
                        &mut audit_seq,
                        event.event_id,
                        AuditEventKind::TieStarted,
                        event.measure_number,
                        format!(
                            "延音线链 {} 在第 {} 小节起点记录 {}",
                            chain_id,
                            event.measure_number,
                            event.pitch.accidental.label_zh()
                        ),
                    );
                }
            }

            measure_state.insert(mkey, event.pitch.accidental);

            resolved.push(ResolvedNoteAccidental {
                event_id: event.event_id,
                chain_id: event.chain_id,
                measure_number: event.measure_number,
                staff_index: event.staff_index,
                voice_index: event.voice_index,
                pitch: event.pitch,
                visibility,
                effective_accidental: event.pitch.accidental,
                carried_from_measure,
                triggered_reprint_reason: reprint_reason,
                interruption,
                requires_natural_cancel,
            });
        }

        let fingerprint_fnv1a64 = Self::compute_fingerprint(&resolved);
        let summary = TieChainCarrySummary {
            total_events: resolved.len(),
            tie_starts,
            cross_barline_carries,
            hidden_by_tie,
            system_reprints,
            page_reprints,
            interruptions,
            cancellations,
            active_chains_remaining: active_ties.len(),
            fingerprint_fnv1a64,
        };

        Ok(TieChainCarryReport {
            resolved,
            audit_log,
            summary,
            interrupted_chains,
            carry_counts_by_measure,
        })
    }

    fn resolve_break_visibility(
        policy: BreakReprintPolicy,
        break_kind: BreakKind,
    ) -> (AccidentalVisibility, Option<ReprintReason>) {
        let reason = match break_kind {
            BreakKind::SystemBreak => Some(ReprintReason::SystemBreak),
            BreakKind::PageBreak => Some(ReprintReason::PageBreak),
            BreakKind::SectionBreak => Some(ReprintReason::SectionBreak),
            BreakKind::None => None,
        };
        match policy {
            BreakReprintPolicy::ParenthesizedOnSystemAndPage => {
                (AccidentalVisibility::CourtesyParenthesized, reason)
            }
            BreakReprintPolicy::BareOnSystemAndPage => (AccidentalVisibility::CourtesyBare, reason),
            BreakReprintPolicy::SuppressOnSystemReprintOnPage => match break_kind {
                BreakKind::PageBreak | BreakKind::SectionBreak => {
                    (AccidentalVisibility::CourtesyParenthesized, reason)
                }
                BreakKind::SystemBreak | BreakKind::None => {
                    (AccidentalVisibility::HiddenCarriedByTie, None)
                }
            },
            BreakReprintPolicy::AlwaysSuppress => (AccidentalVisibility::HiddenCarriedByTie, None),
        }
    }

    fn push_audit(
        log: &mut Vec<CarryAuditEntry>,
        max_entries: usize,
        seq: &mut u64,
        event_id: u64,
        kind: AuditEventKind,
        measure_number: u32,
        summary_zh: String,
    ) {
        if log.len() >= max_entries {
            return;
        }
        *seq += 1;
        log.push(CarryAuditEntry {
            seq: *seq,
            event_id,
            kind,
            measure_number,
            summary_zh,
        });
    }

    fn compute_fingerprint(items: &[ResolvedNoteAccidental]) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        let prime: u64 = 0x100000001b3;
        for item in items {
            for b in item.event_id.to_le_bytes() {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(prime);
            }
            for b in item.measure_number.to_le_bytes() {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(prime);
            }
            let vis_byte = item.visibility as u8;
            hash ^= u64::from(vis_byte);
            hash = hash.wrapping_mul(prime);
            let acc_byte = item.effective_accidental as u8;
            hash ^= u64::from(acc_byte);
            hash = hash.wrapping_mul(prime);
            let int_byte = item.interruption as u8;
            hash ^= u64::from(int_byte);
            hash = hash.wrapping_mul(prime);
        }
        hash
    }
}

#[cfg(test)]
mod tests;
