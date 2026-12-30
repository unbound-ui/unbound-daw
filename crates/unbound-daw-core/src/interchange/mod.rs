mod archive;
mod dawproject_read;
mod dawproject_write;
mod types;
mod xml;

#[cfg(test)]
mod tests;

use crate::model::Project;

pub use archive::validate_archive_entry_path;
pub use types::{
    DAWPROJECT_FORMAT_VERSION, DAWPROJECT_METADATA_ENTRY, DAWPROJECT_PROJECT_ENTRY,
    DEFAULT_APPLICATION_NAME, DEFAULT_APPLICATION_VERSION, DEFAULT_MAX_ARCHIVE_BYTES,
    DEFAULT_MAX_ARCHIVE_ENTRIES, DEFAULT_MAX_AUTOMATION_POINTS, DEFAULT_MAX_CLIPS_PER_TRACK,
    DEFAULT_MAX_ENTRY_BYTES, DEFAULT_MAX_MARKERS, DEFAULT_MAX_NOTES_PER_CLIP, DEFAULT_MAX_TRACKS,
    DEFAULT_MAX_XML_ATTRIBUTES_PER_ELEMENT, DEFAULT_MAX_XML_DEPTH, DEFAULT_MAX_XML_NODES,
    DawprojectArchiveExportOutput, DawprojectExportOptions, DawprojectExportOutput,
    DawprojectImportOptions, DawprojectImportOutput, InterchangeCounts, InterchangeDiagnostic,
    InterchangeDirection, InterchangeError, InterchangeFormat, InterchangeReport,
    InterchangeSeverity, SecurityLimits, TRACK_COLOR_PALETTE_HEX, TrackInterchangeSummary,
    color_index_to_hex, hex_to_color_index,
};

pub fn export_dawproject_xml(
    project: &Project,
    options: &DawprojectExportOptions,
) -> Result<DawprojectExportOutput, InterchangeError> {
    dawproject_write::export_project_to_xml(project, options, InterchangeFormat::DawprojectXml)
}

pub fn export_dawproject_archive(
    project: &Project,
    options: &DawprojectExportOptions,
) -> Result<DawprojectArchiveExportOutput, InterchangeError> {
    let xml_out = dawproject_write::export_project_to_xml(
        project,
        options,
        InterchangeFormat::DawprojectArchive,
    )?;
    let mut entries: Vec<(&str, &[u8])> = Vec::with_capacity(2);
    if let Some(ref meta) = xml_out.metadata_xml {
        entries.push((DAWPROJECT_METADATA_ENTRY, meta.as_bytes()));
    }
    entries.push((DAWPROJECT_PROJECT_ENTRY, xml_out.project_xml.as_bytes()));
    let archive_bytes = archive::build_dawproject_zip(&entries)?;
    Ok(DawprojectArchiveExportOutput {
        archive_bytes,
        report: xml_out.report,
    })
}

pub fn import_dawproject_xml(
    project_xml: &str,
    options: &DawprojectImportOptions,
) -> Result<DawprojectImportOutput, InterchangeError> {
    dawproject_read::import_project_from_xml(
        project_xml,
        None,
        options,
        InterchangeFormat::DawprojectXml,
    )
}

pub fn import_dawproject_archive(
    archive_bytes: &[u8],
    options: &DawprojectImportOptions,
) -> Result<DawprojectImportOutput, InterchangeError> {
    let entries = archive::read_dawproject_zip(archive_bytes, &options.limits)?;
    let project_bytes = entries
        .get(DAWPROJECT_PROJECT_ENTRY)
        .ok_or(InterchangeError::MissingProjectXml)?;
    let project_xml =
        std::str::from_utf8(project_bytes).map_err(|_| InterchangeError::XmlInvalidUtf8)?;
    let metadata_xml = match entries.get(DAWPROJECT_METADATA_ENTRY) {
        Some(meta_bytes) => {
            Some(std::str::from_utf8(meta_bytes).map_err(|_| InterchangeError::XmlInvalidUtf8)?)
        }
        None => None,
    };
    dawproject_read::import_project_from_xml(
        project_xml,
        metadata_xml,
        options,
        InterchangeFormat::DawprojectArchive,
    )
}
