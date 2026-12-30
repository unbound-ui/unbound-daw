use super::index::SoundLibraryState;
use super::types::{LibraryQueryResult, SmartCollection, SoundLibraryError};

impl SoundLibraryState {
    pub fn upsert_smart_collection(
        &mut self,
        mut collection: SmartCollection,
    ) -> Result<(), SoundLibraryError> {
        collection.id = collection.id.trim().to_owned();
        collection.name = collection.name.trim().to_owned();
        if collection.id.is_empty() {
            return Err(SoundLibraryError::EmptySmartCollectionId);
        }
        if collection.name.is_empty() {
            return Err(SoundLibraryError::EmptySmartCollectionName);
        }
        self.smart_collections
            .insert(collection.id.clone(), collection);
        Ok(())
    }

    pub fn remove_smart_collection(&mut self, collection_id: &str) -> Option<SmartCollection> {
        self.smart_collections.remove(collection_id)
    }

    pub fn evaluate_smart_collection(
        &self,
        collection_id: &str,
    ) -> Result<LibraryQueryResult, SoundLibraryError> {
        let collection = self.smart_collections.get(collection_id).ok_or_else(|| {
            SoundLibraryError::SmartCollectionNotFound {
                id: collection_id.to_owned(),
            }
        })?;
        Ok(self.query(&collection.query))
    }

    pub fn list_smart_collections(&self) -> Vec<&SmartCollection> {
        let mut collections: Vec<&SmartCollection> = self.smart_collections.values().collect();
        collections.sort_by(|left, right| {
            right
                .pinned
                .cmp(&left.pinned)
                .then_with(|| left.id.cmp(&right.id))
        });
        collections
    }
}
