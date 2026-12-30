use super::ast::{ClefPolicy, StaffIndex, VoiceLane};

pub const DEFAULT_GRAND_STAFF_SPLIT_PITCH: u8 = 60;
pub const DEFAULT_HYSTERESIS_SEMITONES: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceSplitConfig {
    pub split_pitch: u8,
    pub hysteresis_semitones: u8,
}

impl Default for VoiceSplitConfig {
    fn default() -> Self {
        Self {
            split_pitch: DEFAULT_GRAND_STAFF_SPLIT_PITCH,
            hysteresis_semitones: DEFAULT_HYSTERESIS_SEMITONES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawQuantizedSpan {
    pub note_id: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub midi: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssignedSpan {
    pub span: RawQuantizedSpan,
    pub staff: StaffIndex,
    pub voice: VoiceLane,
}

pub fn assign_staff_with_hysteresis(
    midi: u8,
    prev_staff: Option<StaffIndex>,
    clef_policy: ClefPolicy,
    hysteresis: u8,
) -> StaffIndex {
    let split = match clef_policy {
        ClefPolicy::GrandStaff { split_pitch } => split_pitch,
        ClefPolicy::Bass => return StaffIndex::Lower,
        ClefPolicy::Treble | ClefPolicy::Alto | ClefPolicy::Tenor => return StaffIndex::Upper,
    };

    let low = split.saturating_sub(hysteresis);
    let high = split.saturating_add(hysteresis);
    if midi >= high {
        StaffIndex::Upper
    } else if midi < low {
        StaffIndex::Lower
    } else if let Some(prev) = prev_staff {
        prev
    } else if midi >= split {
        StaffIndex::Upper
    } else {
        StaffIndex::Lower
    }
}

pub fn split_voices_and_staves(
    spans: &[RawQuantizedSpan],
    clef_policy: ClefPolicy,
    config: VoiceSplitConfig,
) -> Vec<AssignedSpan> {
    if spans.is_empty() {
        return Vec::new();
    }

    let mut ordered: Vec<RawQuantizedSpan> = spans.to_vec();
    ordered.sort_by_key(|s| {
        (
            s.start_tick,
            std::cmp::Reverse(s.midi),
            s.end_tick,
            s.note_id,
        )
    });

    let mut prev_staff: Option<StaffIndex> = None;
    let mut upper_end: [u64; 2] = [0, 0];
    let mut lower_end: [u64; 2] = [0, 0];
    let mut upper_start: [Option<u64>; 2] = [None, None];
    let mut lower_start: [Option<u64>; 2] = [None, None];
    let mut result = Vec::with_capacity(ordered.len());

    for span in ordered {
        let staff = assign_staff_with_hysteresis(
            span.midi,
            prev_staff,
            clef_policy,
            config.hysteresis_semitones,
        );
        prev_staff = Some(staff);

        let (ends, starts) = match staff {
            StaffIndex::Upper => (&mut upper_end, &mut upper_start),
            StaffIndex::Lower => (&mut lower_end, &mut lower_start),
        };

        let voice = if starts[0] == Some(span.start_tick) {
            ends[0] = ends[0].max(span.end_tick);
            VoiceLane::Voice1
        } else if span.start_tick >= ends[0] {
            starts[0] = Some(span.start_tick);
            ends[0] = span.end_tick;
            VoiceLane::Voice1
        } else if starts[1] == Some(span.start_tick) {
            ends[1] = ends[1].max(span.end_tick);
            VoiceLane::Voice2
        } else {
            starts[1] = Some(span.start_tick);
            ends[1] = ends[1].max(span.end_tick);
            VoiceLane::Voice2
        };

        result.push(AssignedSpan { span, staff, voice });
    }

    result
}
