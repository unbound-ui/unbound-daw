use crate::autosave::fnv1a_64;
use crate::timebase::Tick;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BakedMidiEventKind {
    NoteOff,
    NoteOn,
}

impl BakedMidiEventKind {
    pub const fn as_u8(self) -> u8 {
        match self {
            Self::NoteOff => 0,
            Self::NoteOn => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BakedMidiEvent {
    pub tick: Tick,
    pub pitch: u8,
    pub event_kind: BakedMidiEventKind,
    pub velocity: u8,
    pub lane_index: u8,
    pub channel: u8,
}

pub fn bake_to_midi_events(patterns: &[super::SolvedLanePattern]) -> Vec<BakedMidiEvent> {
    let mut events = Vec::new();
    for pattern in patterns {
        for note in &pattern.events {
            if !note.probability_hit {
                continue;
            }
            let channel = note.lane_index % 16;
            let on_tick = note.tick.get();
            let off_tick = on_tick.saturating_add(note.duration_ticks.get());
            events.push(BakedMidiEvent {
                tick: Tick::new(on_tick),
                pitch: note.pitch.min(127),
                event_kind: BakedMidiEventKind::NoteOn,
                velocity: note.velocity.clamp(1, 127),
                lane_index: note.lane_index,
                channel,
            });
            events.push(BakedMidiEvent {
                tick: Tick::new(off_tick),
                pitch: note.pitch.min(127),
                event_kind: BakedMidiEventKind::NoteOff,
                velocity: 0,
                lane_index: note.lane_index,
                channel,
            });
        }
    }
    events.sort_by(|a, b| {
        a.tick
            .get()
            .cmp(&b.tick.get())
            .then_with(|| a.pitch.cmp(&b.pitch))
            .then_with(|| a.event_kind.cmp(&b.event_kind))
            .then_with(|| a.lane_index.cmp(&b.lane_index))
    });
    events
}

pub fn fingerprint_baked_events(events: &[BakedMidiEvent]) -> u64 {
    let mut buf = Vec::with_capacity(events.len() * 13);
    for ev in events {
        buf.extend_from_slice(&ev.tick.get().to_le_bytes());
        buf.push(ev.pitch);
        buf.push(ev.event_kind.as_u8());
        buf.push(ev.velocity);
        buf.push(ev.lane_index);
        buf.push(ev.channel);
    }
    fnv1a_64(&buf)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompiledLaneTable {
    pub lane_index: u8,
    pub step_count: u8,
    pub pulses: [u8; super::MAX_EUCLIDEAN_STEPS],
    pub accents: [u8; super::MAX_EUCLIDEAN_STEPS],
    pub probabilities_permille: [u16; super::MAX_EUCLIDEAN_STEPS],
    pub ratchets: [u8; super::MAX_EUCLIDEAN_STEPS],
    pub pitches: [u8; super::MAX_EUCLIDEAN_STEPS],
    pub velocities: [u8; super::MAX_EUCLIDEAN_STEPS],
    pub ratio_num: u8,
    pub ratio_den: u8,
    pub muted: bool,
    pub solo: bool,
}

impl CompiledLaneTable {
    pub const fn empty(lane_index: u8) -> Self {
        Self {
            lane_index,
            step_count: 0,
            pulses: [0; super::MAX_EUCLIDEAN_STEPS],
            accents: [0; super::MAX_EUCLIDEAN_STEPS],
            probabilities_permille: [1000; super::MAX_EUCLIDEAN_STEPS],
            ratchets: [1; super::MAX_EUCLIDEAN_STEPS],
            pitches: [60; super::MAX_EUCLIDEAN_STEPS],
            velocities: [100; super::MAX_EUCLIDEAN_STEPS],
            ratio_num: 1,
            ratio_den: 1,
            muted: false,
            solo: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledPolyrhythmTable {
    pub lane_count: u8,
    pub lanes: [CompiledLaneTable; super::MAX_POLYRHYTHM_LANES],
    pub master_seed: u64,
    pub checksum: u64,
}

pub fn compile_pattern_table(
    input: &super::SolverStudioInput,
    patterns: &[super::SolvedLanePattern],
    master_seed: u64,
) -> CompiledPolyrhythmTable {
    let mut lanes = [CompiledLaneTable::empty(0); super::MAX_POLYRHYTHM_LANES];
    for (idx, lane) in lanes.iter_mut().enumerate() {
        lane.lane_index = idx as u8;
    }

    let count = input.lanes.len().min(super::MAX_POLYRHYTHM_LANES);
    for idx in 0..count {
        let spec = &input.lanes[idx];
        let norm_ratio = spec.euclidean.ratio.normalized();
        let mut table = CompiledLaneTable::empty(spec.lane_index);
        table.step_count = spec.euclidean.steps.min(super::MAX_EUCLIDEAN_STEPS) as u8;
        table.ratio_num = norm_ratio.numerator;
        table.ratio_den = norm_ratio.denominator;
        table.muted = spec.muted;
        table.solo = spec.solo;

        if let Some(pat) = patterns.iter().find(|p| p.lane_index == spec.lane_index) {
            for (s, active) in pat
                .pulses
                .iter()
                .take(super::MAX_EUCLIDEAN_STEPS)
                .enumerate()
            {
                table.pulses[s] = u8::from(*active);
            }
            for (s, acc) in pat
                .accents
                .iter()
                .take(super::MAX_EUCLIDEAN_STEPS)
                .enumerate()
            {
                table.accents[s] = u8::from(*acc);
            }
            for ev in &pat.events {
                if ev.step_index < super::MAX_EUCLIDEAN_STEPS && ev.ratchet_index == 0 {
                    table.pitches[ev.step_index] = ev.pitch.min(127);
                    table.velocities[ev.step_index] = ev.velocity.clamp(1, 127);
                    table.ratchets[ev.step_index] = ev.ratchet_count.clamp(1, 4);
                }
            }
        }

        for s in 0..usize::from(table.step_count) {
            let prob = spec
                .euclidean
                .probability_overrides
                .get(&s)
                .copied()
                .unwrap_or(spec.base_probability)
                .clamp(0.0, 1.0);
            table.probabilities_permille[s] = (prob * 1000.0).round() as u16;
            if let Some(r) = spec.euclidean.ratchets.get(&s) {
                table.ratchets[s] = (*r).clamp(1, 4);
            }
        }
        lanes[idx] = table;
    }

    let mut hash_buf = Vec::with_capacity(9 + count * 392);
    hash_buf.extend_from_slice(&master_seed.to_le_bytes());
    hash_buf.push(count as u8);
    for table in lanes.iter().take(count) {
        hash_buf.push(table.lane_index);
        hash_buf.push(table.step_count);
        hash_buf.push(table.ratio_num);
        hash_buf.push(table.ratio_den);
        hash_buf.push(u8::from(table.muted));
        hash_buf.push(u8::from(table.solo));
        hash_buf.extend_from_slice(&table.pulses);
        hash_buf.extend_from_slice(&table.accents);
        for p in &table.probabilities_permille {
            hash_buf.extend_from_slice(&p.to_le_bytes());
        }
        hash_buf.extend_from_slice(&table.ratchets);
        hash_buf.extend_from_slice(&table.pitches);
        hash_buf.extend_from_slice(&table.velocities);
    }

    CompiledPolyrhythmTable {
        lane_count: count as u8,
        lanes,
        master_seed,
        checksum: fnv1a_64(&hash_buf),
    }
}
