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
    pub fn index(self) -> u8 {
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

    pub fn from_index(idx: u8) -> Result<Self, TranspositionError> {
        match idx {
            0 => Ok(Self::C),
            1 => Ok(Self::D),
            2 => Ok(Self::E),
            3 => Ok(Self::F),
            4 => Ok(Self::G),
            5 => Ok(Self::A),
            6 => Ok(Self::B),
            other => Err(TranspositionError::InvalidStepIndex(other)),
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

    pub fn letter(self) -> &'static str {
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

impl fmt::Display for DiatonicStep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.letter())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Accidental {
    DoubleFlat,
    Flat,
    Natural,
    Sharp,
    DoubleSharp,
}

impl Accidental {
    pub fn alter(self) -> i8 {
        match self {
            Self::DoubleFlat => -2,
            Self::Flat => -1,
            Self::Natural => 0,
            Self::Sharp => 1,
            Self::DoubleSharp => 2,
        }
    }

    pub fn from_alter(alter: i8) -> Result<Self, TranspositionError> {
        match alter {
            -2 => Ok(Self::DoubleFlat),
            -1 => Ok(Self::Flat),
            0 => Ok(Self::Natural),
            1 => Ok(Self::Sharp),
            2 => Ok(Self::DoubleSharp),
            other => Err(TranspositionError::InvalidAlter(other)),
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpelledPitch {
    pub step: DiatonicStep,
    pub accidental: Accidental,
    pub octave: i8,
}

impl SpelledPitch {
    pub fn new(step: DiatonicStep, accidental: Accidental, octave: i8) -> Self {
        Self {
            step,
            accidental,
            octave,
        }
    }

    pub fn diatonic_index(self) -> i32 {
        i32::from(self.octave) * 7 + i32::from(self.step.index())
    }

    pub fn midi_note(self) -> Result<u8, TranspositionError> {
        let raw = (i32::from(self.octave) + 1) * 12
            + i32::from(self.step.natural_semitone())
            + i32::from(self.accidental.alter());
        if !(0..=127).contains(&raw) {
            return Err(TranspositionError::MidiOutOfRange(raw));
        }
        Ok(raw as u8)
    }

    pub fn pitch_class(self) -> u8 {
        let raw = i32::from(self.step.natural_semitone()) + i32::from(self.accidental.alter());
        raw.rem_euclid(12) as u8
    }

    pub fn format_label(self) -> String {
        format!(
            "{}{}{}",
            self.step.letter(),
            self.accidental.symbol(),
            self.octave
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransposingInstrument {
    ConcertC,
    BbTrumpet,
    FHorn,
    EbAltoSax,
}

impl TransposingInstrument {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::ConcertC => "C调实音参考",
            Self::BbTrumpet => "降B小号",
            Self::FHorn => "F圆号",
            Self::EbAltoSax => "降E中音萨克斯",
        }
    }

    pub fn written_semitone_offset(self) -> i8 {
        match self {
            Self::ConcertC => 0,
            Self::BbTrumpet => 2,
            Self::FHorn => 7,
            Self::EbAltoSax => 9,
        }
    }

    pub fn written_diatonic_step_offset(self) -> i8 {
        match self {
            Self::ConcertC => 0,
            Self::BbTrumpet => 1,
            Self::FHorn => 4,
            Self::EbAltoSax => 5,
        }
    }

    pub fn written_fifths_offset(self) -> i8 {
        match self {
            Self::ConcertC => 0,
            Self::BbTrumpet => 2,
            Self::FHorn => 1,
            Self::EbAltoSax => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeySignature {
    fifths: i8,
}

impl KeySignature {
    pub fn new(fifths: i8) -> Result<Self, TranspositionError> {
        if !(-7..=7).contains(&fifths) {
            return Err(TranspositionError::InvalidFifths(fifths));
        }
        Ok(Self { fifths })
    }

    pub fn fifths(self) -> i8 {
        self.fifths
    }

    pub fn default_alter(self, step: DiatonicStep) -> i8 {
        let sharp_order: [DiatonicStep; 7] = [
            DiatonicStep::F,
            DiatonicStep::C,
            DiatonicStep::G,
            DiatonicStep::D,
            DiatonicStep::A,
            DiatonicStep::E,
            DiatonicStep::B,
        ];
        let flat_order: [DiatonicStep; 7] = [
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
            for item in sharp_order.iter().take(count) {
                if *item == step {
                    return 1;
                }
            }
            0
        } else if self.fifths < 0 {
            let count = (-self.fifths) as usize;
            for item in flat_order.iter().take(count) {
                if *item == step {
                    return -1;
                }
            }
            0
        } else {
            0
        }
    }

    pub fn sync_written_key(self, instrument: TransposingInstrument) -> KeySignatureSyncResult {
        let raw_fifths = self.fifths + instrument.written_fifths_offset();
        let mut normalized = raw_fifths;
        let mut enharmonic_shift: i8 = 0;
        while normalized > 7 {
            normalized -= 12;
            enharmonic_shift += 1;
        }
        while normalized < -7 {
            normalized += 12;
            enharmonic_shift -= 1;
        }
        KeySignatureSyncResult {
            concert_key: self,
            written_key: Self { fifths: normalized },
            enharmonic_shift,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySignatureSyncResult {
    pub concert_key: KeySignature,
    pub written_key: KeySignature,
    pub enharmonic_shift: i8,
}

impl KeySignatureSyncResult {
    pub fn enharmonic_wrapped(self) -> bool {
        self.enharmonic_shift != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccidentalDisplay {
    Implicit,
    Explicit(Accidental),
    Courtesy(Accidental),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NotationViewMode {
    ConcertPitch,
    Transposed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteEventInput {
    pub event_id: u32,
    pub measure: u32,
    pub tick: u32,
    pub concert_pitch: SpelledPitch,
    pub force_courtesy: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyncedNoteRecord {
    pub event_id: u32,
    pub measure: u32,
    pub tick: u32,
    pub concert_pitch: SpelledPitch,
    pub written_pitch: SpelledPitch,
    pub concert_display: AccidentalDisplay,
    pub written_display: AccidentalDisplay,
    pub midi_concert: u8,
    pub midi_written: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasureSyncSnapshot {
    pub measure: u32,
    pub key_sync: KeySignatureSyncResult,
    pub records: Vec<SyncedNoteRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranspositionError {
    InvalidFifths(i8),
    InvalidAlter(i8),
    InvalidStepIndex(u8),
    MidiOutOfRange(i32),
    SpellingOverflow {
        step: DiatonicStep,
        semitone_delta: i8,
    },
    DuplicateEventId(u32),
    MeasureOrderRegression {
        previous: u32,
        current: u32,
    },
    EventNotFound(u32),
}

impl fmt::Display for TranspositionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFifths(v) => write!(f, "调号五度圈索引 {} 超出合法范围（-7..=7）", v),
            Self::InvalidAlter(v) => write!(f, "临时记号半音偏移 {} 超出合法范围（-2..=2）", v),
            Self::InvalidStepIndex(v) => write!(f, "音级索引 {} 超出合法范围（0..=6）", v),
            Self::MidiOutOfRange(v) => write!(f, "MIDI 音高 {} 超出合法范围（0..=127）", v),
            Self::SpellingOverflow {
                step,
                semitone_delta,
            } => write!(
                f,
                "音高拼写发生重音变音溢出，音级 {} 的半音偏移 {} 超出双升降记号范围",
                step.letter(),
                semitone_delta
            ),
            Self::DuplicateEventId(v) => write!(f, "重复的音符事件编号：{}", v),
            Self::MeasureOrderRegression { previous, current } => {
                write!(
                    f,
                    "小节编号出现回退：前值为 {}，当前值为 {}",
                    previous, current
                )
            }
            Self::EventNotFound(v) => write!(f, "未找到指定音符事件编号：{}", v),
        }
    }
}

impl std::error::Error for TranspositionError {}

fn shift_pitch_by_interval(
    pitch: SpelledPitch,
    semitone_offset: i8,
    diatonic_offset: i8,
    enharmonic_shift: i8,
) -> Result<SpelledPitch, TranspositionError> {
    let base_midi = i32::from(pitch.midi_note()?);
    let target_midi = base_midi + i32::from(semitone_offset);
    if !(0..=127).contains(&target_midi) {
        return Err(TranspositionError::MidiOutOfRange(target_midi));
    }

    let raw_diatonic =
        pitch.diatonic_index() + i32::from(diatonic_offset) + i32::from(enharmonic_shift);
    let target_octave = raw_diatonic.div_euclid(7);
    let target_step_idx = raw_diatonic.rem_euclid(7) as u8;
    let target_step = DiatonicStep::from_index(target_step_idx)?;

    let natural_midi = (target_octave + 1) * 12 + i32::from(target_step.natural_semitone());
    let delta = target_midi - natural_midi;
    if !(-2..=2).contains(&delta) {
        return Err(TranspositionError::SpellingOverflow {
            step: target_step,
            semitone_delta: delta as i8,
        });
    }

    Ok(SpelledPitch::new(
        target_step,
        Accidental::from_alter(delta as i8)?,
        target_octave as i8,
    ))
}

pub fn concert_to_written(
    concert: SpelledPitch,
    instrument: TransposingInstrument,
    enharmonic_shift: i8,
) -> Result<SpelledPitch, TranspositionError> {
    shift_pitch_by_interval(
        concert,
        instrument.written_semitone_offset(),
        instrument.written_diatonic_step_offset(),
        enharmonic_shift,
    )
}

pub fn written_to_concert(
    written: SpelledPitch,
    instrument: TransposingInstrument,
    enharmonic_shift: i8,
) -> Result<SpelledPitch, TranspositionError> {
    shift_pitch_by_interval(
        written,
        -instrument.written_semitone_offset(),
        -instrument.written_diatonic_step_offset(),
        -enharmonic_shift,
    )
}

#[derive(Debug, Clone)]
pub struct MeasureAccidentalTracker {
    key: KeySignature,
    active_by_slot: BTreeMap<(DiatonicStep, i8), i8>,
}

impl MeasureAccidentalTracker {
    pub fn new(key: KeySignature) -> Self {
        Self {
            key,
            active_by_slot: BTreeMap::new(),
        }
    }

    pub fn resolve(&mut self, pitch: SpelledPitch, force_courtesy: bool) -> AccidentalDisplay {
        let slot = (pitch.step, pitch.octave);
        let desired = pitch.accidental.alter();
        let current = self
            .active_by_slot
            .get(&slot)
            .copied()
            .unwrap_or_else(|| self.key.default_alter(pitch.step));
        self.active_by_slot.insert(slot, desired);
        if desired != current {
            AccidentalDisplay::Explicit(pitch.accidental)
        } else if force_courtesy {
            AccidentalDisplay::Courtesy(pitch.accidental)
        } else {
            AccidentalDisplay::Implicit
        }
    }

    pub fn reset_for_key(&mut self, key: KeySignature) {
        self.key = key;
        self.active_by_slot.clear();
    }
}

#[derive(Debug, Clone)]
pub struct TranspositionSyncSpec {
    instrument: TransposingInstrument,
    view_mode: NotationViewMode,
    default_concert_key: KeySignature,
    measure_keys: BTreeMap<u32, KeySignature>,
    events: Vec<NoteEventInput>,
    event_ids: BTreeSet<u32>,
    last_measure: Option<u32>,
    view_switch_count: u64,
}

impl TranspositionSyncSpec {
    pub fn new(instrument: TransposingInstrument, default_concert_key: KeySignature) -> Self {
        Self {
            instrument,
            view_mode: NotationViewMode::ConcertPitch,
            default_concert_key,
            measure_keys: BTreeMap::new(),
            events: Vec::new(),
            event_ids: BTreeSet::new(),
            last_measure: None,
            view_switch_count: 0,
        }
    }

    pub fn instrument(&self) -> TransposingInstrument {
        self.instrument
    }

    pub fn view_mode(&self) -> NotationViewMode {
        self.view_mode
    }

    pub fn view_switch_count(&self) -> u64 {
        self.view_switch_count
    }

    pub fn switch_view_mode(&mut self, mode: NotationViewMode) {
        if self.view_mode != mode {
            self.view_mode = mode;
            self.view_switch_count += 1;
        }
    }

    pub fn set_measure_concert_key(&mut self, measure: u32, concert_key: KeySignature) {
        self.measure_keys.insert(measure, concert_key);
    }

    pub fn concert_key_for_measure(&self, measure: u32) -> KeySignature {
        let mut active = self.default_concert_key;
        for (m, key) in &self.measure_keys {
            if *m <= measure {
                active = *key;
            } else {
                break;
            }
        }
        active
    }

    pub fn push_note(&mut self, input: NoteEventInput) -> Result<(), TranspositionError> {
        if self.event_ids.contains(&input.event_id) {
            return Err(TranspositionError::DuplicateEventId(input.event_id));
        }
        if let Some(prev) = self.last_measure
            && input.measure < prev
        {
            return Err(TranspositionError::MeasureOrderRegression {
                previous: prev,
                current: input.measure,
            });
        }
        let _ = input.concert_pitch.midi_note()?;
        self.event_ids.insert(input.event_id);
        self.last_measure = Some(input.measure);
        self.events.push(input);
        Ok(())
    }

    pub fn sync_all_measures(&self) -> Result<Vec<MeasureSyncSnapshot>, TranspositionError> {
        let mut grouped: BTreeMap<u32, Vec<NoteEventInput>> = BTreeMap::new();
        for ev in &self.events {
            grouped.entry(ev.measure).or_default().push(*ev);
        }

        let mut snapshots = Vec::new();
        for (measure, list) in grouped {
            let concert_key = self.concert_key_for_measure(measure);
            let key_sync = concert_key.sync_written_key(self.instrument);
            let mut concert_tracker = MeasureAccidentalTracker::new(key_sync.concert_key);
            let mut written_tracker = MeasureAccidentalTracker::new(key_sync.written_key);
            let mut records = Vec::with_capacity(list.len());

            for ev in list {
                let written_pitch = concert_to_written(
                    ev.concert_pitch,
                    self.instrument,
                    key_sync.enharmonic_shift,
                )?;
                let midi_concert = ev.concert_pitch.midi_note()?;
                let midi_written = written_pitch.midi_note()?;
                let concert_display = concert_tracker.resolve(ev.concert_pitch, ev.force_courtesy);
                let written_display = written_tracker.resolve(written_pitch, ev.force_courtesy);

                records.push(SyncedNoteRecord {
                    event_id: ev.event_id,
                    measure: ev.measure,
                    tick: ev.tick,
                    concert_pitch: ev.concert_pitch,
                    written_pitch,
                    concert_display,
                    written_display,
                    midi_concert,
                    midi_written,
                });
            }

            snapshots.push(MeasureSyncSnapshot {
                measure,
                key_sync,
                records,
            });
        }
        Ok(snapshots)
    }

    pub fn lookup_synced_record(
        &self,
        event_id: u32,
    ) -> Result<SyncedNoteRecord, TranspositionError> {
        let snapshots = self.sync_all_measures()?;
        for snap in snapshots {
            for rec in snap.records {
                if rec.event_id == event_id {
                    return Ok(rec);
                }
            }
        }
        Err(TranspositionError::EventNotFound(event_id))
    }

    pub fn validate_bidirectional_parity(&self) -> Result<usize, TranspositionError> {
        let snapshots = self.sync_all_measures()?;
        let mut verified = 0usize;
        for snap in snapshots {
            for rec in snap.records {
                let roundtrip = written_to_concert(
                    rec.written_pitch,
                    self.instrument,
                    snap.key_sync.enharmonic_shift,
                )?;
                if roundtrip != rec.concert_pitch {
                    return Err(TranspositionError::SpellingOverflow {
                        step: rec.concert_pitch.step,
                        semitone_delta: rec.concert_pitch.accidental.alter(),
                    });
                }
                let expected_written = i32::from(rec.midi_concert)
                    + i32::from(self.instrument.written_semitone_offset());
                if i32::from(rec.midi_written) != expected_written {
                    return Err(TranspositionError::MidiOutOfRange(expected_written));
                }
                verified += 1;
            }
        }
        Ok(verified)
    }
}

#[cfg(test)]
mod tests;
