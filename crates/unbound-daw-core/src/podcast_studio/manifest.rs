use serde::Serialize;

use crate::podcast_studio::error::PodcastStudioError;
use crate::podcast_studio::standards::standard_loudness_spec;
use crate::podcast_studio::types::{
    PODCASTING20_CHAPTERS_VERSION, PodcastStudioDocument, validate_http_url,
};

#[derive(Debug, Clone, Serialize)]
struct Podcasting20ChaptersFile {
    version: &'static str,
    author: String,
    title: String,
    chapters: Vec<Podcasting20ChapterItem>,
}

#[derive(Debug, Clone, Serialize)]
struct Podcasting20ChapterItem {
    #[serde(rename = "startTime")]
    start_time: f64,
    #[serde(rename = "endTime")]
    end_time: f64,
    title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    img: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    toc: bool,
}

fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn format_hms_duration(duration_ms: u64) -> String {
    let total_secs = duration_ms / 1000;
    let hours = total_secs / 3600;
    let minutes = (total_secs % 3600) / 60;
    let seconds = total_secs % 60;
    format!("{hours:02}:{minutes:02}:{seconds:02}")
}

fn infer_audio_mime(audio_url: &str) -> &'static str {
    let path_part = audio_url.split('?').next().unwrap_or(audio_url);
    let lower = path_part.to_ascii_lowercase();
    if lower.ends_with(".wav") {
        "audio/wav"
    } else if lower.ends_with(".m4a") || lower.ends_with(".mp4") {
        "audio/mp4"
    } else if lower.ends_with(".ogg") || lower.ends_with(".opus") {
        "audio/ogg"
    } else {
        "audio/mpeg"
    }
}

pub fn generate_rss_episode_xml(
    doc: &PodcastStudioDocument,
    audio_url: &str,
    chapters_json_url: Option<&str>,
) -> Result<String, PodcastStudioError> {
    doc.validate()?;
    validate_http_url("audio_url", audio_url)?;
    if let Some(url) = chapters_json_url {
        validate_http_url("chapters_json_url", url)?;
    }

    let spec = standard_loudness_spec(doc.delivery_standard);
    let duration_hms = format_hms_duration(doc.effective_duration_ms());
    let audio_mime = infer_audio_mime(audio_url);
    let chapters = doc.effective_chapters();

    let mut xml = String::new();
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str("<rss version=\"2.0\" xmlns:itunes=\"http://www.itunes.com/dtds/podcast-1.0.dtd\" xmlns:podcast=\"https://podcastindex.org/namespace/1.0\">\n");
    xml.push_str("  <channel>\n");
    xml.push_str(&format!(
        "    <title>{}</title>\n",
        escape_xml(&doc.show_title)
    ));
    xml.push_str(&format!(
        "    <language>{}</language>\n",
        escape_xml(&doc.language_tag)
    ));
    xml.push_str(&format!(
        "    <itunes:author>{}</itunes:author>\n",
        escape_xml(&doc.author)
    ));
    xml.push_str("    <item>\n");
    xml.push_str(&format!(
        "      <title>{}</title>\n",
        escape_xml(&doc.episode_title)
    ));
    xml.push_str(&format!(
        "      <itunes:author>{}</itunes:author>\n",
        escape_xml(&doc.author)
    ));
    xml.push_str(&format!(
        "      <itunes:duration>{duration_hms}</itunes:duration>\n"
    ));
    xml.push_str(&format!(
        "      <enclosure url=\"{}\" type=\"{audio_mime}\" length=\"0\" />\n",
        escape_xml(audio_url)
    ));
    xml.push_str(&format!(
        "      <podcast:soundbite startTime=\"0\" duration=\"{}\" />\n",
        doc.effective_duration_ms().min(60_000) / 1000
    ));
    if let Some(ch_url) = chapters_json_url {
        xml.push_str(&format!(
            "      <podcast:chapters url=\"{}\" type=\"application/json+chapters\" />\n",
            escape_xml(ch_url)
        ));
    }
    for speaker in &doc.speakers {
        if speaker.role.is_dialogue_role() {
            xml.push_str(&format!(
                "      <podcast:person role=\"{}\">{}</podcast:person>\n",
                speaker.role.rss_role_tag(),
                escape_xml(&speaker.display_name)
            ));
        }
    }
    if !chapters.is_empty() {
        let mut summary_lines = Vec::with_capacity(chapters.len() + 1);
        summary_lines.push(format!(
            "响度交付标准：{}（目标 {:.1} LUFS / 真峰值 <= {:.1} dBTP）",
            doc.delivery_standard.label_zh(),
            spec.target_lufs,
            spec.max_true_peak_dbtp
        ));
        for ch in &chapters {
            let start_hms = format_hms_duration(ch.start_ms);
            if ch.summary.is_empty() {
                summary_lines.push(format!("[{start_hms}] {}", ch.title));
            } else {
                summary_lines.push(format!("[{start_hms}] {} - {}", ch.title, ch.summary));
            }
        }
        let joined = summary_lines.join("\n");
        xml.push_str(&format!(
            "      <description>{}</description>\n",
            escape_xml(&joined)
        ));
    }
    xml.push_str("    </item>\n");
    xml.push_str("  </channel>\n");
    xml.push_str("</rss>\n");
    Ok(xml)
}

pub fn generate_podcasting20_chapters_json(
    doc: &PodcastStudioDocument,
) -> Result<String, PodcastStudioError> {
    doc.validate()?;
    let chapters = doc.effective_chapters();
    let mut items = Vec::with_capacity(chapters.len());
    for ch in chapters {
        let img = ch
            .cover_index
            .and_then(|idx| doc.cover_catalog.get(&idx))
            .map(|asset| asset.asset_uri.clone());
        items.push(Podcasting20ChapterItem {
            start_time: (ch.start_ms as f64) / 1000.0,
            end_time: (ch.end_ms as f64) / 1000.0,
            title: ch.title,
            img,
            url: ch.link_url,
            toc: ch.show_in_toc,
        });
    }

    let payload = Podcasting20ChaptersFile {
        version: PODCASTING20_CHAPTERS_VERSION,
        author: doc.author.clone(),
        title: doc.episode_title.clone(),
        chapters: items,
    };

    serde_json::to_string_pretty(&payload).map_err(|err| PodcastStudioError::SerializationError {
        reason: err.to_string(),
    })
}
