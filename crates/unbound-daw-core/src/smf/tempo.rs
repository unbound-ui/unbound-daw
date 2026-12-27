use crate::timebase::{
    BeatUnit, BpmMilli, MAX_BPM_MILLI, MIN_BPM_MILLI, RoundingMode, TimeSignature,
};

use super::binary::div_rounded_u128;
use super::types::{MICROS_PER_MINUTE_MILLI_BPM, ParseAccumulator, SmfError, SmfImportWarning};

pub(crate) fn parse_set_tempo_meta(
    meta_type: u8,
    meta_data: &[u8],
    abs_tick: u64,
    track_index: usize,
    acc: &mut ParseAccumulator,
) -> Result<(), SmfError> {
    if meta_data.len() != 3 {
        return Err(SmfError::InvalidMetaEvent {
            meta_type,
            message: "SetTempo length must be 3".to_owned(),
        });
    }
    let us =
        (u32::from(meta_data[0]) << 16) | (u32::from(meta_data[1]) << 8) | u32::from(meta_data[2]);
    if us == 0 {
        return Err(SmfError::ZeroTempo);
    }
    acc.tempo_event_count += 1;
    let raw_bpm = div_rounded_u128(
        MICROS_PER_MINUTE_MILLI_BPM,
        u128::from(us),
        RoundingMode::Nearest,
    )?;
    let clamped = raw_bpm.clamp(u64::from(MIN_BPM_MILLI), u64::from(MAX_BPM_MILLI)) as u32;
    if raw_bpm != u64::from(clamped) {
        acc.warnings.push(SmfImportWarning::ClampedTempoBpm {
            raw_bpm_milli: raw_bpm,
            clamped_bpm_milli: clamped,
        });
    }
    acc.tempo_events
        .push((abs_tick, track_index, BpmMilli::new(clamped)?));
    Ok(())
}

pub(crate) fn parse_time_signature_meta(
    meta_type: u8,
    meta_data: &[u8],
    abs_tick: u64,
    track_index: usize,
    acc: &mut ParseAccumulator,
) -> Result<(), SmfError> {
    if meta_data.len() != 4 {
        return Err(SmfError::InvalidMetaEvent {
            meta_type,
            message: "TimeSignature length must be 4".to_owned(),
        });
    }
    let numerator = meta_data[0];
    let dd = meta_data[1];
    if numerator == 0 {
        return Err(SmfError::InvalidMetaEvent {
            meta_type,
            message: "TimeSignature numerator must be non-zero".to_owned(),
        });
    }
    let beat_unit = match dd {
        0 => Some(BeatUnit::Whole),
        1 => Some(BeatUnit::Half),
        2 => Some(BeatUnit::Quarter),
        3 => Some(BeatUnit::Eighth),
        4 => Some(BeatUnit::Sixteenth),
        5 => Some(BeatUnit::ThirtySecond),
        _ => None,
    };
    if let Some(unit) = beat_unit {
        acc.time_sig_events
            .push((abs_tick, track_index, TimeSignature::new(numerator, unit)?));
    } else {
        acc.warnings
            .push(SmfImportWarning::UnsupportedTimeSignatureDenominator {
                numerator,
                denominator_power: dd,
            });
    }
    Ok(())
}
