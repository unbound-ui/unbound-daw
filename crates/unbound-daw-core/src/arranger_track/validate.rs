use std::collections::BTreeSet;

use super::types::{
    ARRANGER_TRACK_SCHEMA_VERSION_V1, ArrangerSection, ArrangerSectionId, ArrangerTrackDocument,
    ArrangerTrackError, MAX_ARRANGER_COLOR_INDEX,
};

pub fn validate_color_index(color_index: u8) -> Result<(), ArrangerTrackError> {
    if color_index > MAX_ARRANGER_COLOR_INDEX {
        return Err(ArrangerTrackError::InvalidColorIndex(color_index));
    }
    Ok(())
}

pub fn validate_section(section: &ArrangerSection) -> Result<(), ArrangerTrackError> {
    validate_color_index(section.color_index)?;
    let _ = section.tick_range()?;
    Ok(())
}

pub fn validate_arranger_document(
    document: &ArrangerTrackDocument,
) -> Result<(), ArrangerTrackError> {
    if document.schema_version != ARRANGER_TRACK_SCHEMA_VERSION_V1 {
        return Err(ArrangerTrackError::UnsupportedSchemaVersion(
            document.schema_version,
        ));
    }

    let mut seen_ids = BTreeSet::<ArrangerSectionId>::new();
    let mut prev: Option<(ArrangerSectionId, u64, u64)> = None;

    for section in &document.sections {
        validate_section(section)?;
        if !seen_ids.insert(section.id) {
            return Err(ArrangerTrackError::DuplicateSectionId(section.id));
        }
        let start = section.start_tick.get();
        let end = section.end_tick()?.get();
        if let Some((prev_id, prev_start, prev_end)) = prev {
            if start < prev_start {
                return Err(ArrangerTrackError::SectionsOutOfOrder {
                    previous: prev_id,
                    next: section.id,
                });
            }
            if start < prev_end {
                return Err(ArrangerTrackError::OverlappingSections {
                    first: prev_id,
                    second: section.id,
                });
            }
        }
        prev = Some((section.id, start, end));
    }

    Ok(())
}
