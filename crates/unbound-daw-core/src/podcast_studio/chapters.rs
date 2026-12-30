use std::collections::{BTreeMap, BTreeSet};

use crate::podcast_studio::error::PodcastStudioError;
use crate::podcast_studio::types::{
    CoverAssetRef, EpisodeChapterMarker, MAX_PODCAST_CHAPTERS, NonDestructiveEditList,
    PodcastStudioDocument, validate_http_url,
};

pub fn validate_chapters(
    chapters: &[EpisodeChapterMarker],
    cover_catalog: &BTreeMap<u16, CoverAssetRef>,
) -> Result<(), PodcastStudioError> {
    if chapters.len() > MAX_PODCAST_CHAPTERS {
        return Err(PodcastStudioError::InvalidValue {
            field: "chapters",
            reason: format!("章节数量不能超过 {MAX_PODCAST_CHAPTERS}"),
        });
    }

    let mut seen_ids = BTreeSet::new();
    let mut prev: Option<(&str, u64)> = None;

    for chapter in chapters {
        if chapter.id.trim().is_empty() {
            return Err(PodcastStudioError::EmptyField {
                field: "chapter.id",
            });
        }
        if chapter.title.trim().is_empty() {
            return Err(PodcastStudioError::EmptyField {
                field: "chapter.title",
            });
        }
        if !seen_ids.insert(chapter.id.as_str()) {
            return Err(PodcastStudioError::DuplicateChapterId {
                chapter_id: chapter.id.clone(),
            });
        }
        if chapter.start_ms >= chapter.end_ms {
            return Err(PodcastStudioError::InvalidChapterRange {
                chapter_id: chapter.id.clone(),
                start_ms: chapter.start_ms,
                end_ms: chapter.end_ms,
            });
        }
        if let Some((prev_id, prev_end)) = prev
            && chapter.start_ms < prev_end
        {
            return Err(PodcastStudioError::ChaptersNotOrdered {
                prev_chapter_id: prev_id.to_string(),
                prev_end_ms: prev_end,
                next_chapter_id: chapter.id.clone(),
                next_start_ms: chapter.start_ms,
            });
        }
        if let Some(cover_index) = chapter.cover_index
            && !cover_catalog.contains_key(&cover_index)
        {
            return Err(PodcastStudioError::MissingCoverAsset {
                chapter_id: chapter.id.clone(),
                cover_index,
            });
        }
        if let Some(link_url) = chapter.link_url.as_deref() {
            validate_http_url("chapter.link_url", link_url)?;
        }
        prev = Some((chapter.id.as_str(), chapter.end_ms));
    }

    Ok(())
}

pub fn remap_chapters_with_edit_list(
    chapters: &[EpisodeChapterMarker],
    edit_list: &NonDestructiveEditList,
) -> Vec<EpisodeChapterMarker> {
    let mut remapped = Vec::with_capacity(chapters.len());
    for chapter in chapters {
        let start_ms = edit_list.map_source_to_edited_ms(chapter.start_ms);
        let end_ms = edit_list.map_source_to_edited_ms(chapter.end_ms);
        if end_ms > start_ms {
            let mut updated = chapter.clone();
            updated.start_ms = start_ms;
            updated.end_ms = end_ms;
            remapped.push(updated);
        }
    }
    remapped
}

impl PodcastStudioDocument {
    pub fn remap_chapters_after_edit(&self) -> Vec<EpisodeChapterMarker> {
        remap_chapters_with_edit_list(&self.chapters, &self.edit_list)
    }
}
