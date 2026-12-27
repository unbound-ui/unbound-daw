use crate::model::Project;
use crate::timebase::{BeatUnit, PPQ, RoundingMode};

use super::binary::{div_rounded_u128, scale_tick, write_vlq};
use super::types::{
    ExportNoteEvent, MICROS_PER_MINUTE_MILLI_BPM, SmfError, SmfExportOptions, SmfFormat,
};

pub fn export_smf_bytes(
    project: &Project,
    options: &SmfExportOptions,
) -> Result<Vec<u8>, SmfError> {
    if options.ppq == 0 || options.ppq > 0x7FFF {
        return Err(SmfError::InvalidExportPpq(options.ppq));
    }

    let us_per_quarter = div_rounded_u128(
        MICROS_PER_MINUTE_MILLI_BPM,
        u128::from(project.timebase.bpm_milli().get()),
        RoundingMode::Nearest,
    )?
    .clamp(1, 0x00FF_FFFF) as u32;

    let ts = project.timebase.time_signature();
    let dd: u8 = match ts.beat_unit() {
        BeatUnit::Whole => 0,
        BeatUnit::Half => 1,
        BeatUnit::Quarter => 2,
        BeatUnit::Eighth => 3,
        BeatUnit::Sixteenth => 4,
        BeatUnit::ThirtySecond => 5,
    };

    let mut exported_tracks: Vec<(String, Vec<ExportNoteEvent>)> = Vec::new();
    for (idx, track) in project.tracks.values().enumerate() {
        let channel = (idx % 16) as u8;
        let mut events: Vec<ExportNoteEvent> = Vec::new();
        for clip in track.clips.values() {
            for note in clip.notes.values() {
                let start_src = clip
                    .start
                    .get()
                    .checked_add(note.start_offset.get())
                    .ok_or(SmfError::Overflow)?;
                let end_src = start_src
                    .checked_add(note.duration.get())
                    .ok_or(SmfError::Overflow)?;
                let start_dst = scale_tick(
                    start_src,
                    PPQ as u16,
                    u64::from(options.ppq),
                    options.rounding_mode,
                )?;
                let raw_end_dst = scale_tick(
                    end_src,
                    PPQ as u16,
                    u64::from(options.ppq),
                    options.rounding_mode,
                )?;
                let end_dst = if raw_end_dst <= start_dst {
                    start_dst.checked_add(1).ok_or(SmfError::Overflow)?
                } else {
                    raw_end_dst
                };
                events.push((start_dst, 1, channel, note.pitch.get(), note.velocity.get()));
                events.push((end_dst, 0, channel, note.pitch.get(), 0));
            }
        }
        if events.is_empty() && !options.include_empty_tracks {
            continue;
        }
        exported_tracks.push((track.name.as_str().to_owned(), events));
    }

    let mut mtrks: Vec<Vec<u8>> = Vec::new();
    match options.format {
        SmfFormat::Format0 => {
            let mut trk = Vec::new();
            write_meta_track_name(&mut trk, project.name.as_str())?;
            write_meta_tempo(&mut trk, us_per_quarter)?;
            write_meta_time_sig(&mut trk, ts.numerator(), dd)?;
            let mut merged: Vec<ExportNoteEvent> = exported_tracks
                .into_iter()
                .flat_map(|(_, evs)| evs)
                .collect();
            merged.sort_by_key(|&(tick, prio, ch, pitch, vel)| (tick, prio, ch, pitch, vel));
            write_note_events(&mut trk, &merged)?;
            write_meta_eot(&mut trk);
            mtrks.push(trk);
        }
        SmfFormat::Format1 => {
            let mut conductor = Vec::new();
            write_meta_track_name(&mut conductor, project.name.as_str())?;
            write_meta_tempo(&mut conductor, us_per_quarter)?;
            write_meta_time_sig(&mut conductor, ts.numerator(), dd)?;
            write_meta_eot(&mut conductor);
            mtrks.push(conductor);

            for (name, mut events) in exported_tracks {
                let mut trk = Vec::new();
                write_meta_track_name(&mut trk, &name)?;
                events.sort_by_key(|&(tick, prio, ch, pitch, vel)| (tick, prio, ch, pitch, vel));
                write_note_events(&mut trk, &events)?;
                write_meta_eot(&mut trk);
                mtrks.push(trk);
            }
        }
    }

    let ntrks = u16::try_from(mtrks.len()).map_err(|_| SmfError::Overflow)?;
    let format_code: u16 = match options.format {
        SmfFormat::Format0 => 0,
        SmfFormat::Format1 => 1,
    };

    let mut out = Vec::new();
    out.extend_from_slice(b"MThd");
    out.extend_from_slice(&6u32.to_be_bytes());
    out.extend_from_slice(&format_code.to_be_bytes());
    out.extend_from_slice(&ntrks.to_be_bytes());
    out.extend_from_slice(&options.ppq.to_be_bytes());

    for trk in mtrks {
        let len = u32::try_from(trk.len()).map_err(|_| SmfError::Overflow)?;
        out.extend_from_slice(b"MTrk");
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(&trk);
    }

    Ok(out)
}

fn write_meta_track_name(trk: &mut Vec<u8>, name: &str) -> Result<(), SmfError> {
    let name_bytes = name.as_bytes();
    let len = u32::try_from(name_bytes.len()).map_err(|_| SmfError::Overflow)?;
    trk.push(0x00);
    trk.push(0xFF);
    trk.push(0x03);
    write_vlq(trk, len)?;
    trk.extend_from_slice(name_bytes);
    Ok(())
}

fn write_meta_tempo(trk: &mut Vec<u8>, us_per_quarter: u32) -> Result<(), SmfError> {
    trk.extend_from_slice(&[
        0x00,
        0xFF,
        0x51,
        0x03,
        ((us_per_quarter >> 16) & 0xFF) as u8,
        ((us_per_quarter >> 8) & 0xFF) as u8,
        (us_per_quarter & 0xFF) as u8,
    ]);
    Ok(())
}

fn write_meta_time_sig(trk: &mut Vec<u8>, numerator: u8, dd: u8) -> Result<(), SmfError> {
    trk.extend_from_slice(&[0x00, 0xFF, 0x58, 0x04, numerator, dd, 24, 8]);
    Ok(())
}

fn write_meta_eot(trk: &mut Vec<u8>) {
    trk.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);
}

fn write_note_events(trk: &mut Vec<u8>, events: &[ExportNoteEvent]) -> Result<(), SmfError> {
    let mut prev_tick = 0_u64;
    for &(tick, prio, channel, pitch, velocity) in events {
        let delta = tick.checked_sub(prev_tick).ok_or(SmfError::Overflow)?;
        let delta_u32 = u32::try_from(delta).map_err(|_| SmfError::Overflow)?;
        write_vlq(trk, delta_u32)?;
        let status = if prio == 1 {
            0x90 | (channel & 0x0F)
        } else {
            0x80 | (channel & 0x0F)
        };
        trk.push(status);
        trk.push(pitch & 0x7F);
        trk.push(velocity & 0x7F);
        prev_tick = tick;
    }
    Ok(())
}
