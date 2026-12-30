use super::error::AdCaptionModelError;
use super::types::{
    AudioDescriptionCaptionProject, CaptionCueEntry, CaptionExportFormat, CaptionTrackKind,
};

fn split_timestamp_ms(ms: u64) -> (u64, u64, u64, u64) {
    let millis = ms % 1000;
    let total_seconds = ms / 1000;
    let seconds = total_seconds % 60;
    let total_minutes = total_seconds / 60;
    let minutes = total_minutes % 60;
    let hours = total_minutes / 60;
    (hours, minutes, seconds, millis)
}

pub fn format_webvtt_timestamp(ms: u64) -> String {
    let (hours, minutes, seconds, millis) = split_timestamp_ms(ms);
    format!("{hours:02}:{minutes:02}:{seconds:02}.{millis:03}")
}

pub fn format_srt_timestamp(ms: u64) -> String {
    let (hours, minutes, seconds, millis) = split_timestamp_ms(ms);
    format!("{hours:02}:{minutes:02}:{seconds:02},{millis:03}")
}

fn format_cue_body(project: &AudioDescriptionCaptionProject, cue: &CaptionCueEntry) -> String {
    if cue.speaker_id.trim().is_empty() {
        return cue.text.clone();
    }
    if let Some(display_name) = project.speaker_display_names.get(&cue.speaker_id)
        && !display_name.trim().is_empty()
    {
        return format!("{display_name}: {}", cue.text);
    }
    format!("{}: {}", cue.speaker_id, cue.text)
}

impl AudioDescriptionCaptionProject {
    pub fn export_text(
        &self,
        track_kind: CaptionTrackKind,
        format: CaptionExportFormat,
    ) -> Result<String, AdCaptionModelError> {
        self.validate_structure()?;

        let mut filtered: Vec<&CaptionCueEntry> = self
            .cues
            .values()
            .filter(|cue| {
                cue.track_kind == track_kind && !self.muted_tags.contains(&cue.semantic_tag)
            })
            .collect();
        filtered.sort_by_key(|cue| (cue.start_ms, cue.end_ms, cue.cue_id));

        let mut output = String::new();
        match format {
            CaptionExportFormat::WebVtt => {
                output.push_str("WEBVTT\n\n");
                for cue in filtered {
                    let start = format_webvtt_timestamp(cue.start_ms);
                    let end = format_webvtt_timestamp(cue.end_ms);
                    let body = format_cue_body(self, cue);
                    output.push_str(&format!("{start} --> {end}\n{body}\n\n"));
                }
            }
            CaptionExportFormat::SubRipSrt => {
                for (index, cue) in filtered.iter().enumerate() {
                    let sequence = index + 1;
                    let start = format_srt_timestamp(cue.start_ms);
                    let end = format_srt_timestamp(cue.end_ms);
                    let body = format_cue_body(self, cue);
                    output.push_str(&format!("{sequence}\n{start} --> {end}\n{body}\n\n"));
                }
            }
        }
        Ok(output)
    }
}
