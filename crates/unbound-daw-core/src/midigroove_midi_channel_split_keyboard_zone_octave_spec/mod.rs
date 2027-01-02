use core::f64::consts::FRAC_PI_2;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SplitSpecError {
    InvalidChannel(u8),
    InvalidNote(u8),
    InvalidSplitPoint(u8),
    InvalidNoteRange { low: u8, high: u8 },
    InvalidVelocityRange { min: u8, max: u8 },
    InvalidOctaveTranspose(i8),
    InvalidSemitoneTranspose(i8),
    InvalidPitchBend(i16),
    EmptyIdentifier { field: String },
    DuplicateZoneId(String),
    ZoneNotFound(String),
    ZoneOverlap { first: String, second: String },
    EmptyZoneMap,
}

impl fmt::Display for SplitSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(ch) => {
                write!(f, "MIDI 通道编号越界: {ch}，有效范围为 0..=15")
            }
            Self::InvalidNote(note) => {
                write!(f, "MIDI 音符编号越界: {note}，有效范围为 0..=127")
            }
            Self::InvalidSplitPoint(note) => {
                write!(f, "键盘分区交叉点越界: {note}，有效范围为 1..=127")
            }
            Self::InvalidNoteRange { low, high } => {
                write!(f, "音域范围非法: 最低音 {low} 到最高音 {high}")
            }
            Self::InvalidVelocityRange { min, max } => {
                write!(f, "力度范围非法: 最小力度 {min} 到最大力度 {max}")
            }
            Self::InvalidOctaveTranspose(oct) => {
                write!(f, "八度移调越界: {oct}，有效范围为 -4..=4")
            }
            Self::InvalidSemitoneTranspose(semi) => {
                write!(f, "半音移调越界: {semi}，有效范围为 -11..=11")
            }
            Self::InvalidPitchBend(val) => {
                write!(f, "弯音轮数值越界: {val}，有效范围为 -8192..=8191")
            }
            Self::EmptyIdentifier { field } => {
                write!(f, "字段 {field} 不能为空白")
            }
            Self::DuplicateZoneId(id) => {
                write!(f, "键盘分区标识重复: {id}")
            }
            Self::ZoneNotFound(id) => {
                write!(f, "未找到指定的键盘分区: {id}")
            }
            Self::ZoneOverlap { first, second } => {
                write!(f, "键盘分区音域存在非法重叠: {first} 与 {second}")
            }
            Self::EmptyZoneMap => write!(f, "键盘分区映射表至少需要包含一个分区"),
        }
    }
}

impl std::error::Error for SplitSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiChannel(u8);

impl MidiChannel {
    pub fn from_zero_based(value: u8) -> Result<Self, SplitSpecError> {
        if value <= 15 {
            Ok(Self(value))
        } else {
            Err(SplitSpecError::InvalidChannel(value))
        }
    }

    pub fn from_one_based(value: u8) -> Result<Self, SplitSpecError> {
        if (1..=16).contains(&value) {
            Ok(Self(value - 1))
        } else {
            Err(SplitSpecError::InvalidChannel(value))
        }
    }

    pub fn zero_based(self) -> u8 {
        self.0
    }

    pub fn one_based(self) -> u8 {
        self.0 + 1
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteRange {
    low_note: u8,
    high_note: u8,
}

impl NoteRange {
    pub fn new(low_note: u8, high_note: u8) -> Result<Self, SplitSpecError> {
        if low_note > 127 {
            return Err(SplitSpecError::InvalidNote(low_note));
        }
        if high_note > 127 {
            return Err(SplitSpecError::InvalidNote(high_note));
        }
        if low_note > high_note {
            return Err(SplitSpecError::InvalidNoteRange {
                low: low_note,
                high: high_note,
            });
        }
        Ok(Self {
            low_note,
            high_note,
        })
    }

    pub fn low_note(self) -> u8 {
        self.low_note
    }

    pub fn high_note(self) -> u8 {
        self.high_note
    }

    pub fn contains(self, note: u8) -> bool {
        note >= self.low_note && note <= self.high_note
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.low_note <= other.high_note && other.low_note <= self.high_note
    }

    pub fn span_semitones(self) -> u8 {
        self.high_note
            .saturating_sub(self.low_note)
            .saturating_add(1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VelocityRange {
    min_velocity: u8,
    max_velocity: u8,
}

impl VelocityRange {
    pub fn new(min_velocity: u8, max_velocity: u8) -> Result<Self, SplitSpecError> {
        if min_velocity > 127 || max_velocity > 127 || min_velocity > max_velocity {
            return Err(SplitSpecError::InvalidVelocityRange {
                min: min_velocity,
                max: max_velocity,
            });
        }
        Ok(Self {
            min_velocity,
            max_velocity,
        })
    }

    pub fn full() -> Self {
        Self {
            min_velocity: 1,
            max_velocity: 127,
        }
    }

    pub fn min_velocity(self) -> u8 {
        self.min_velocity
    }

    pub fn max_velocity(self) -> u8 {
        self.max_velocity
    }

    pub fn contains(self, velocity: u8) -> bool {
        velocity >= self.min_velocity && velocity <= self.max_velocity
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossfadeCurve {
    HardCut,
    Linear,
    EqualPower,
    VelocityWeighted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrossfadeEdge {
    pub fade_in_semitones: u8,
    pub fade_out_semitones: u8,
    pub curve: CrossfadeCurve,
}

impl CrossfadeEdge {
    pub fn new(fade_in_semitones: u8, fade_out_semitones: u8, curve: CrossfadeCurve) -> Self {
        Self {
            fade_in_semitones,
            fade_out_semitones,
            curve,
        }
    }

    pub fn gain_for_note(self, range: NoteRange, note: u8, velocity: u8) -> f64 {
        if !range.contains(note) {
            return 0.0;
        }
        let mut factor = 1.0_f64;
        if self.fade_in_semitones > 0 {
            let dist_in = note.saturating_sub(range.low_note());
            if dist_in < self.fade_in_semitones {
                let norm = (f64::from(dist_in) + 1.0) / (f64::from(self.fade_in_semitones) + 1.0);
                factor = factor.min(apply_curve(norm, self.curve, velocity));
            }
        }
        if self.fade_out_semitones > 0 {
            let dist_out = range.high_note().saturating_sub(note);
            if dist_out < self.fade_out_semitones {
                let norm = (f64::from(dist_out) + 1.0) / (f64::from(self.fade_out_semitones) + 1.0);
                factor = factor.min(apply_curve(norm, self.curve, velocity));
            }
        }
        factor.clamp(0.0, 1.0)
    }
}

fn apply_curve(normalized: f64, curve: CrossfadeCurve, velocity: u8) -> f64 {
    let t = normalized.clamp(0.0, 1.0);
    match curve {
        CrossfadeCurve::HardCut => 1.0,
        CrossfadeCurve::Linear => t,
        CrossfadeCurve::EqualPower => (t * FRAC_PI_2).sin(),
        CrossfadeCurve::VelocityWeighted => {
            let vel_ratio = (f64::from(velocity) / 127.0).clamp(0.0, 1.0);
            let power = 0.5 + vel_ratio;
            t.powf(power)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplitPoint {
    crossover_note: u8,
}

impl SplitPoint {
    pub fn new(crossover_note: u8) -> Result<Self, SplitSpecError> {
        if (1..=127).contains(&crossover_note) {
            Ok(Self { crossover_note })
        } else {
            Err(SplitSpecError::InvalidSplitPoint(crossover_note))
        }
    }

    pub fn crossover_note(self) -> u8 {
        self.crossover_note
    }

    pub fn lower_range(self, overlap_semitones: u8) -> Result<NoteRange, SplitSpecError> {
        let base_high = self.crossover_note - 1;
        let high = base_high.saturating_add(overlap_semitones).min(127);
        NoteRange::new(0, high)
    }

    pub fn upper_range(self, overlap_semitones: u8) -> Result<NoteRange, SplitSpecError> {
        let low = self.crossover_note.saturating_sub(overlap_semitones);
        NoteRange::new(low, 127)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OctaveTranspose {
    octaves: i8,
    semitones: i8,
}

impl OctaveTranspose {
    pub fn new(octaves: i8, semitones: i8) -> Result<Self, SplitSpecError> {
        if !(-4..=4).contains(&octaves) {
            return Err(SplitSpecError::InvalidOctaveTranspose(octaves));
        }
        if !(-11..=11).contains(&semitones) {
            return Err(SplitSpecError::InvalidSemitoneTranspose(semitones));
        }
        Ok(Self { octaves, semitones })
    }

    pub fn identity() -> Self {
        Self {
            octaves: 0,
            semitones: 0,
        }
    }

    pub fn octaves(self) -> i8 {
        self.octaves
    }

    pub fn semitones(self) -> i8 {
        self.semitones
    }

    pub fn total_semitones(self) -> i16 {
        i16::from(self.octaves) * 12 + i16::from(self.semitones)
    }

    pub fn apply(self, note: u8, policy: OutOfRangePolicy) -> Option<u8> {
        let shifted = i16::from(note) + self.total_semitones();
        if (0..=127).contains(&shifted) {
            return Some(shifted as u8);
        }
        match policy {
            OutOfRangePolicy::Clamp => Some(shifted.clamp(0, 127) as u8),
            OutOfRangePolicy::Drop => None,
            OutOfRangePolicy::FoldOctave => {
                let mut folded = shifted;
                while folded < 0 {
                    folded += 12;
                }
                while folded > 127 {
                    folded -= 12;
                }
                Some(folded as u8)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutOfRangePolicy {
    Clamp,
    Drop,
    FoldOctave,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyboardZone {
    pub zone_id: String,
    pub label: String,
    pub range: NoteRange,
    pub velocity_range: VelocityRange,
    pub target_channel: MidiChannel,
    pub transpose: OctaveTranspose,
    pub out_of_range: OutOfRangePolicy,
    pub priority: u8,
    pub enabled: bool,
    pub pass_sustain_pedal: bool,
    pub pass_pitch_bend: bool,
    pub pass_mod_wheel: bool,
    pub crossfade: Option<CrossfadeEdge>,
}

impl KeyboardZone {
    pub fn new(
        zone_id: String,
        label: String,
        range: NoteRange,
        target_channel: MidiChannel,
        transpose: OctaveTranspose,
    ) -> Result<Self, SplitSpecError> {
        let trimmed_id = zone_id.trim().to_string();
        if trimmed_id.is_empty() {
            return Err(SplitSpecError::EmptyIdentifier {
                field: "zone_id".to_string(),
            });
        }
        let trimmed_label = label.trim().to_string();
        if trimmed_label.is_empty() {
            return Err(SplitSpecError::EmptyIdentifier {
                field: "label".to_string(),
            });
        }
        Ok(Self {
            zone_id: trimmed_id,
            label: trimmed_label,
            range,
            velocity_range: VelocityRange::full(),
            target_channel,
            transpose,
            out_of_range: OutOfRangePolicy::Clamp,
            priority: 100,
            enabled: true,
            pass_sustain_pedal: true,
            pass_pitch_bend: true,
            pass_mod_wheel: true,
            crossfade: None,
        })
    }

    pub fn matches_note(&self, note: u8, velocity: u8) -> bool {
        self.enabled && self.range.contains(note) && self.velocity_range.contains(velocity)
    }

    pub fn compute_velocity(&self, note: u8, raw_velocity: u8) -> u8 {
        if raw_velocity == 0 {
            return 0;
        }
        let gain = match self.crossfade {
            Some(edge) => edge.gain_for_note(self.range, note, raw_velocity),
            None => 1.0,
        };
        let scaled = (f64::from(raw_velocity) * gain).round();
        (scaled.clamp(1.0, 127.0)) as u8
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitOverlapPolicy {
    ExclusiveHighestPriority,
    LayerAllMatching,
    RejectOverlap,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitMapSpec {
    pub spec_id: String,
    pub name: String,
    pub overlap_policy: SplitOverlapPolicy,
    pub default_fallback_channel: Option<MidiChannel>,
    zones: BTreeMap<String, KeyboardZone>,
}

impl SplitMapSpec {
    pub fn new(
        spec_id: String,
        name: String,
        overlap_policy: SplitOverlapPolicy,
        default_fallback_channel: Option<MidiChannel>,
    ) -> Result<Self, SplitSpecError> {
        let trimmed_id = spec_id.trim().to_string();
        if trimmed_id.is_empty() {
            return Err(SplitSpecError::EmptyIdentifier {
                field: "spec_id".to_string(),
            });
        }
        let trimmed_name = name.trim().to_string();
        if trimmed_name.is_empty() {
            return Err(SplitSpecError::EmptyIdentifier {
                field: "name".to_string(),
            });
        }
        Ok(Self {
            spec_id: trimmed_id,
            name: trimmed_name,
            overlap_policy,
            default_fallback_channel,
            zones: BTreeMap::new(),
        })
    }

    pub fn insert_zone(&mut self, zone: KeyboardZone) -> Result<(), SplitSpecError> {
        if self.zones.contains_key(&zone.zone_id) {
            return Err(SplitSpecError::DuplicateZoneId(zone.zone_id));
        }
        if self.overlap_policy == SplitOverlapPolicy::RejectOverlap {
            for existing in self.zones.values() {
                if existing.enabled && zone.enabled && existing.range.overlaps(zone.range) {
                    return Err(SplitSpecError::ZoneOverlap {
                        first: existing.zone_id.clone(),
                        second: zone.zone_id,
                    });
                }
            }
        }
        self.zones.insert(zone.zone_id.clone(), zone);
        Ok(())
    }

    pub fn remove_zone(&mut self, zone_id: &str) -> Result<KeyboardZone, SplitSpecError> {
        self.zones
            .remove(zone_id)
            .ok_or_else(|| SplitSpecError::ZoneNotFound(zone_id.to_string()))
    }

    pub fn get_zone(&self, zone_id: &str) -> Option<&KeyboardZone> {
        self.zones.get(zone_id)
    }

    pub fn get_zone_mut(&mut self, zone_id: &str) -> Option<&mut KeyboardZone> {
        self.zones.get_mut(zone_id)
    }

    pub fn zones(&self) -> &BTreeMap<String, KeyboardZone> {
        &self.zones
    }

    pub fn validate(&self) -> Result<(), SplitSpecError> {
        if self.zones.is_empty() {
            return Err(SplitSpecError::EmptyZoneMap);
        }
        if self.overlap_policy == SplitOverlapPolicy::RejectOverlap {
            let items: Vec<&KeyboardZone> = self.zones.values().collect();
            for (idx, first) in items.iter().enumerate() {
                if !first.enabled {
                    continue;
                }
                for second in items.iter().skip(idx + 1) {
                    if second.enabled && first.range.overlaps(second.range) {
                        return Err(SplitSpecError::ZoneOverlap {
                            first: first.zone_id.clone(),
                            second: second.zone_id.clone(),
                        });
                    }
                }
            }
        }
        Ok(())
    }

    pub fn from_split_point(
        spec_id: String,
        name: String,
        split_point: SplitPoint,
        overlap_semitones: u8,
        curve: CrossfadeCurve,
        lower_channel: MidiChannel,
        upper_channel: MidiChannel,
        lower_transpose: OctaveTranspose,
        upper_transpose: OctaveTranspose,
    ) -> Result<Self, SplitSpecError> {
        let policy = if overlap_semitones == 0 {
            SplitOverlapPolicy::RejectOverlap
        } else {
            SplitOverlapPolicy::LayerAllMatching
        };
        let mut spec = Self::new(spec_id, name, policy, None)?;
        let lower_range = split_point.lower_range(overlap_semitones)?;
        let upper_range = split_point.upper_range(overlap_semitones)?;

        let mut lower_zone = KeyboardZone::new(
            "lower".to_string(),
            "低音区".to_string(),
            lower_range,
            lower_channel,
            lower_transpose,
        )?;
        lower_zone.priority = 100;
        if overlap_semitones > 0 {
            lower_zone.crossfade = Some(CrossfadeEdge::new(
                0,
                overlap_semitones.saturating_mul(2),
                curve,
            ));
        }

        let mut upper_zone = KeyboardZone::new(
            "upper".to_string(),
            "高音区".to_string(),
            upper_range,
            upper_channel,
            upper_transpose,
        )?;
        upper_zone.priority = 110;
        if overlap_semitones > 0 {
            upper_zone.crossfade = Some(CrossfadeEdge::new(
                overlap_semitones.saturating_mul(2),
                0,
                curve,
            ));
        }

        spec.insert_zone(lower_zone)?;
        spec.insert_zone(upper_zone)?;
        Ok(spec)
    }

    pub fn channel_distribution(&self) -> BTreeMap<u8, BTreeSet<String>> {
        let mut distribution: BTreeMap<u8, BTreeSet<String>> = BTreeMap::new();
        for zone in self.zones.values() {
            if zone.enabled {
                distribution
                    .entry(zone.target_channel.zero_based())
                    .or_default()
                    .insert(zone.zone_id.clone());
            }
        }
        distribution
    }

    pub fn matching_zones(&self, note: u8, velocity: u8) -> Vec<&KeyboardZone> {
        let mut matched: Vec<&KeyboardZone> = self
            .zones
            .values()
            .filter(|z| z.matches_note(note, velocity))
            .collect();
        matched.sort_by(|a, b| {
            b.priority
                .cmp(&a.priority)
                .then_with(|| a.zone_id.cmp(&b.zone_id))
        });
        match self.overlap_policy {
            SplitOverlapPolicy::ExclusiveHighestPriority => {
                if let Some(first) = matched.first() {
                    vec![*first]
                } else {
                    Vec::new()
                }
            }
            SplitOverlapPolicy::LayerAllMatching | SplitOverlapPolicy::RejectOverlap => matched,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MidiEvent {
    NoteOn {
        source_channel: MidiChannel,
        note: u8,
        velocity: u8,
    },
    NoteOff {
        source_channel: MidiChannel,
        note: u8,
        velocity: u8,
    },
    ControlChange {
        source_channel: MidiChannel,
        controller: u8,
        value: u8,
    },
    PitchBend {
        source_channel: MidiChannel,
        value: i16,
    },
    AllNotesOff {
        source_channel: MidiChannel,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoutedMidiEvent {
    NoteOn {
        zone_id: String,
        target_channel: MidiChannel,
        note: u8,
        velocity: u8,
    },
    NoteOff {
        zone_id: String,
        target_channel: MidiChannel,
        note: u8,
        velocity: u8,
    },
    ControlChange {
        zone_id: String,
        target_channel: MidiChannel,
        controller: u8,
        value: u8,
    },
    PitchBend {
        zone_id: String,
        target_channel: MidiChannel,
        value: i16,
    },
    AllNotesOff {
        target_channel: MidiChannel,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct RoutedNoteBinding {
    zone_id: String,
    target_channel: MidiChannel,
    target_note: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyboardSplitRouter {
    spec: SplitMapSpec,
    active_notes: BTreeMap<(u8, u8), Vec<RoutedNoteBinding>>,
}

impl KeyboardSplitRouter {
    pub fn new(spec: SplitMapSpec) -> Result<Self, SplitSpecError> {
        spec.validate()?;
        Ok(Self {
            spec,
            active_notes: BTreeMap::new(),
        })
    }

    pub fn spec(&self) -> &SplitMapSpec {
        &self.spec
    }

    pub fn update_spec(&mut self, new_spec: SplitMapSpec) -> Result<(), SplitSpecError> {
        new_spec.validate()?;
        self.spec = new_spec;
        Ok(())
    }

    pub fn active_binding_count(&self) -> usize {
        self.active_notes.values().map(Vec::len).sum()
    }

    pub fn route_event(
        &mut self,
        event: MidiEvent,
    ) -> Result<Vec<RoutedMidiEvent>, SplitSpecError> {
        match event {
            MidiEvent::NoteOn {
                source_channel,
                note,
                velocity,
            } => {
                if note > 127 {
                    return Err(SplitSpecError::InvalidNote(note));
                }
                if velocity > 127 {
                    return Err(SplitSpecError::InvalidVelocityRange {
                        min: velocity,
                        max: velocity,
                    });
                }
                if velocity == 0 {
                    return Ok(self.release_note(source_channel, note, 0));
                }
                let matched = self.spec.matching_zones(note, velocity);
                let mut out = Vec::new();
                let mut bindings = Vec::new();
                if matched.is_empty() {
                    if let Some(fallback_ch) = self.spec.default_fallback_channel {
                        out.push(RoutedMidiEvent::NoteOn {
                            zone_id: "fallback".to_string(),
                            target_channel: fallback_ch,
                            note,
                            velocity,
                        });
                        bindings.push(RoutedNoteBinding {
                            zone_id: "fallback".to_string(),
                            target_channel: fallback_ch,
                            target_note: note,
                        });
                    }
                } else {
                    for zone in matched {
                        if let Some(transposed) = zone.transpose.apply(note, zone.out_of_range) {
                            let routed_vel = zone.compute_velocity(note, velocity);
                            out.push(RoutedMidiEvent::NoteOn {
                                zone_id: zone.zone_id.clone(),
                                target_channel: zone.target_channel,
                                note: transposed,
                                velocity: routed_vel,
                            });
                            bindings.push(RoutedNoteBinding {
                                zone_id: zone.zone_id.clone(),
                                target_channel: zone.target_channel,
                                target_note: transposed,
                            });
                        }
                    }
                }
                if !bindings.is_empty() {
                    self.active_notes
                        .entry((source_channel.zero_based(), note))
                        .or_default()
                        .extend(bindings);
                }
                Ok(out)
            }
            MidiEvent::NoteOff {
                source_channel,
                note,
                velocity,
            } => {
                if note > 127 {
                    return Err(SplitSpecError::InvalidNote(note));
                }
                if velocity > 127 {
                    return Err(SplitSpecError::InvalidVelocityRange {
                        min: velocity,
                        max: velocity,
                    });
                }
                Ok(self.release_note(source_channel, note, velocity))
            }
            MidiEvent::ControlChange {
                source_channel: _,
                controller,
                value,
            } => {
                if controller > 127 {
                    return Err(SplitSpecError::InvalidNote(controller));
                }
                if value > 127 {
                    return Err(SplitSpecError::InvalidVelocityRange {
                        min: value,
                        max: value,
                    });
                }
                let mut out = Vec::new();
                for zone in self.spec.zones().values() {
                    if !zone.enabled {
                        continue;
                    }
                    let allowed = match controller {
                        64 => zone.pass_sustain_pedal,
                        1 => zone.pass_mod_wheel,
                        _ => true,
                    };
                    if allowed {
                        out.push(RoutedMidiEvent::ControlChange {
                            zone_id: zone.zone_id.clone(),
                            target_channel: zone.target_channel,
                            controller,
                            value,
                        });
                    }
                }
                Ok(out)
            }
            MidiEvent::PitchBend {
                source_channel: _,
                value,
            } => {
                if !(-8192..=8191).contains(&value) {
                    return Err(SplitSpecError::InvalidPitchBend(value));
                }
                let mut out = Vec::new();
                for zone in self.spec.zones().values() {
                    if zone.enabled && zone.pass_pitch_bend {
                        out.push(RoutedMidiEvent::PitchBend {
                            zone_id: zone.zone_id.clone(),
                            target_channel: zone.target_channel,
                            value,
                        });
                    }
                }
                Ok(out)
            }
            MidiEvent::AllNotesOff { source_channel } => {
                let mut channels: BTreeSet<MidiChannel> = BTreeSet::new();
                let mut out = Vec::new();
                let keys_to_clear: Vec<(u8, u8)> = self
                    .active_notes
                    .keys()
                    .copied()
                    .filter(|(ch, _)| *ch == source_channel.zero_based())
                    .collect();
                for key in keys_to_clear {
                    if let Some(bindings) = self.active_notes.remove(&key) {
                        for b in bindings {
                            channels.insert(b.target_channel);
                            out.push(RoutedMidiEvent::NoteOff {
                                zone_id: b.zone_id,
                                target_channel: b.target_channel,
                                note: b.target_note,
                                velocity: 0,
                            });
                        }
                    }
                }
                for zone in self.spec.zones().values() {
                    if zone.enabled {
                        channels.insert(zone.target_channel);
                    }
                }
                for ch in channels {
                    out.push(RoutedMidiEvent::AllNotesOff { target_channel: ch });
                }
                Ok(out)
            }
        }
    }

    fn release_note(
        &mut self,
        source_channel: MidiChannel,
        note: u8,
        velocity: u8,
    ) -> Vec<RoutedMidiEvent> {
        let mut out = Vec::new();
        if let Some(bindings) = self
            .active_notes
            .remove(&(source_channel.zero_based(), note))
        {
            for b in bindings {
                out.push(RoutedMidiEvent::NoteOff {
                    zone_id: b.zone_id,
                    target_channel: b.target_channel,
                    note: b.target_note,
                    velocity,
                });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests;
