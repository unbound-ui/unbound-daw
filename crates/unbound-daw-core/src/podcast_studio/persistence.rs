use crate::model::Project;
use crate::podcast_studio::error::PodcastStudioError;
use crate::podcast_studio::types::{PODCAST_STUDIO_EXTENSION_KEY, PodcastStudioDocument};

impl PodcastStudioDocument {
    pub fn load_from_project(project: &Project) -> Result<Option<Self>, PodcastStudioError> {
        let Some(raw) = project.extra_fields.get(PODCAST_STUDIO_EXTENSION_KEY) else {
            return Ok(None);
        };
        let doc: Self = serde_json::from_value(raw.clone()).map_err(|err| {
            PodcastStudioError::DeserializationError {
                reason: err.to_string(),
            }
        })?;
        doc.validate()?;
        Ok(Some(doc))
    }

    pub fn save_to_project(&self, project: &mut Project) -> Result<(), PodcastStudioError> {
        self.validate()?;
        let value =
            serde_json::to_value(self).map_err(|err| PodcastStudioError::SerializationError {
                reason: err.to_string(),
            })?;
        project
            .extra_fields
            .insert(PODCAST_STUDIO_EXTENSION_KEY.to_string(), value);
        Ok(())
    }

    pub fn remove_from_project(project: &mut Project) -> bool {
        project
            .extra_fields
            .remove(PODCAST_STUDIO_EXTENSION_KEY)
            .is_some()
    }
}
