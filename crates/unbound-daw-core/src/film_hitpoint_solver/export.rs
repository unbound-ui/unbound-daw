use std::fmt::Write as _;

use super::cuesheet::{CueSheetDocument, CueTimecode};
use super::error::FilmSolverError;

fn sanitize_single_line(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_space = false;
    for ch in input.chars() {
        if ch == '\r' || ch == '\n' || ch == '\t' {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    out.trim().to_owned()
}

fn sanitize_edl_reel(input: &str) -> String {
    let filtered: String = input
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
        .take(8)
        .collect();
    if filtered.is_empty() {
        "AX".to_owned()
    } else {
        filtered.to_ascii_uppercase()
    }
}

fn escape_csv_field(input: &str) -> String {
    let needs_quotes = input.contains([',', '"', '\n', '\r']);
    if !needs_quotes {
        return input.to_owned();
    }
    let mut escaped = String::with_capacity(input.len() + 2);
    escaped.push('"');
    for ch in input.chars() {
        if ch == '"' {
            escaped.push('"');
            escaped.push('"');
        } else {
            escaped.push(ch);
        }
    }
    escaped.push('"');
    escaped
}

fn escape_markdown_cell(input: &str) -> String {
    let single = sanitize_single_line(input);
    let mut out = String::with_capacity(single.len());
    for ch in single.chars() {
        match ch {
            '|' => out.push_str("\\|"),
            '`' => out.push_str("\\`"),
            '\\' => out.push_str("\\\\"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn export_cmx3600_edl(doc: &CueSheetDocument) -> Result<String, FilmSolverError> {
    doc.validate()?;

    let mut out = String::new();
    let title = sanitize_single_line(&doc.production_title);
    let fcm = if doc.drop_frame {
        "DROP FRAME"
    } else {
        "NON-DROP FRAME"
    };
    let _ = writeln!(out, "TITLE: {title}");
    let _ = writeln!(out, "FCM: {fcm}");

    let entries = doc.sorted_entries();
    if entries.is_empty() {
        return Ok(out);
    }

    let _ = writeln!(out);
    let zero_tc = CueTimecode::from_frame_index(0, doc.frame_rate, doc.drop_frame).format_smpte();

    for (idx, entry) in entries.iter().enumerate() {
        let edit_num = idx + 1;
        let reel = sanitize_edl_reel(&entry.reel_name);
        let src_out = entry
            .duration_timecode(doc.frame_rate, doc.drop_frame)
            .format_smpte();
        let rec_in = entry
            .start_timecode(doc.frame_rate, doc.drop_frame)
            .format_smpte();
        let rec_out = entry
            .end_timecode(doc.frame_rate, doc.drop_frame)
            .format_smpte();

        let _ = writeln!(
            out,
            "{edit_num:03}  {reel:<8} AA    C        {zero_tc} {src_out} {rec_in} {rec_out}"
        );
        let clip_label = format!(
            "{} - {}",
            sanitize_single_line(&entry.cue_number),
            sanitize_single_line(&entry.title)
        );
        let _ = writeln!(out, "* FROM CLIP NAME: {clip_label}");
        let composer = sanitize_single_line(&entry.composer);
        let rights = sanitize_single_line(&entry.rights_owner);
        let _ = writeln!(
            out,
            "* COMMENT: USAGE={} BPM={:.2} METER={} COMPOSER={} RIGHTS={}",
            entry.usage.code(),
            entry.bpm,
            entry.meter.display_label(),
            composer,
            rights
        );
    }

    Ok(out)
}

pub fn export_cue_sheet_csv(doc: &CueSheetDocument) -> Result<String, FilmSolverError> {
    doc.validate()?;

    let mut out = String::new();
    out.push_str(
        "cue_number,title,start_tc,end_tc,duration_tc,duration_seconds,bpm,meter,usage,composer,publisher,rights_owner,notes\n",
    );

    for entry in doc.sorted_entries() {
        let start_tc = entry
            .start_timecode(doc.frame_rate, doc.drop_frame)
            .format_smpte();
        let end_tc = entry
            .end_timecode(doc.frame_rate, doc.drop_frame)
            .format_smpte();
        let duration_tc = entry
            .duration_timecode(doc.frame_rate, doc.drop_frame)
            .format_smpte();
        let duration_sec = format!("{:.3}", entry.duration_seconds(doc.frame_rate));
        let bpm_str = format!("{:.2}", entry.bpm);
        let meter_str = entry.meter.display_label();

        let fields = [
            escape_csv_field(&entry.cue_number),
            escape_csv_field(&entry.title),
            escape_csv_field(&start_tc),
            escape_csv_field(&end_tc),
            escape_csv_field(&duration_tc),
            escape_csv_field(&duration_sec),
            escape_csv_field(&bpm_str),
            escape_csv_field(&meter_str),
            escape_csv_field(entry.usage.code()),
            escape_csv_field(&entry.composer),
            escape_csv_field(&entry.publisher),
            escape_csv_field(&entry.rights_owner),
            escape_csv_field(&entry.notes),
        ];
        out.push_str(&fields.join(","));
        out.push('\n');
    }

    Ok(out)
}

pub fn export_cue_sheet_markdown(doc: &CueSheetDocument) -> Result<String, FilmSolverError> {
    doc.validate()?;

    let mut out = String::new();
    let title = sanitize_single_line(&doc.production_title);
    let episode = sanitize_single_line(&doc.episode_or_reel);
    let tc_mode = if doc.drop_frame { "DF" } else { "NDF" };
    let total_tc =
        CueTimecode::from_frame_index(doc.total_music_frames(), doc.frame_rate, doc.drop_frame)
            .format_smpte();

    let _ = writeln!(out, "# {title}");
    let _ = writeln!(out);
    let _ = writeln!(out, "- Episode/Reel: {episode}");
    let _ = writeln!(out, "- Frame Rate: {:.3} fps ({tc_mode})", doc.frame_rate);
    let _ = writeln!(out, "- Cue Count: {}", doc.entries.len());
    let _ = writeln!(
        out,
        "- Total Music Duration: {total_tc} ({:.3} s)",
        doc.total_music_seconds()
    );
    for (key, value) in &doc.metadata {
        let _ = writeln!(
            out,
            "- {}: {}",
            sanitize_single_line(key),
            sanitize_single_line(value)
        );
    }
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "| Cue | Title | Start TC | End TC | Duration | BPM | Meter | Usage | Composer | Rights Owner |"
    );
    let _ = writeln!(
        out,
        "| :--- | :--- | :--- | :--- | :--- | ---: | :---: | :---: | :--- | :--- |"
    );

    let entries = doc.sorted_entries();
    if entries.is_empty() {
        let _ = writeln!(out, "| - | (No cues) | - | - | - | - | - | - | - | - |");
        return Ok(out);
    }

    for entry in entries {
        let start_tc = entry
            .start_timecode(doc.frame_rate, doc.drop_frame)
            .format_smpte();
        let end_tc = entry
            .end_timecode(doc.frame_rate, doc.drop_frame)
            .format_smpte();
        let duration_tc = entry
            .duration_timecode(doc.frame_rate, doc.drop_frame)
            .format_smpte();

        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {:.2} | {} | {} | {} | {} |",
            escape_markdown_cell(&entry.cue_number),
            escape_markdown_cell(&entry.title),
            start_tc,
            end_tc,
            duration_tc,
            entry.bpm,
            entry.meter.display_label(),
            entry.usage.code(),
            escape_markdown_cell(&entry.composer),
            escape_markdown_cell(&entry.rights_owner),
        );
    }

    Ok(out)
}
