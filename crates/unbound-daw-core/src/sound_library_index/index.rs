use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::types::{
    ContentHash, MAX_PITCH_CLASS, MAX_SAMPLE_RATING, MAX_VALID_BPM, MIN_VALID_BPM, MusicalKey,
    SOUND_LIBRARY_SCHEMA_VERSION, SampleId, SampleLoopKind, SampleRecord, SmartCollection,
    SoundLibraryError, bpm_to_bucket, normalize_relative_path, normalize_tag_set,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SoundLibraryState {
    pub schema_version: u32,
    pub next_sample_id: u64,
    pub records: BTreeMap<SampleId, SampleRecord>,
    #[serde(default)]
    pub by_hash: BTreeMap<ContentHash, BTreeSet<SampleId>>,
    #[serde(default)]
    pub by_instrument: BTreeMap<String, BTreeSet<SampleId>>,
    #[serde(default)]
    pub by_genre: BTreeMap<String, BTreeSet<SampleId>>,
    #[serde(default)]
    pub by_mood: BTreeMap<String, BTreeSet<SampleId>>,
    #[serde(default)]
    pub by_tag: BTreeMap<String, BTreeSet<SampleId>>,
    #[serde(default)]
    pub by_bpm_bucket: BTreeMap<u16, BTreeSet<SampleId>>,
    #[serde(default, with = "serde_key_index")]
    pub by_key: BTreeMap<MusicalKey, BTreeSet<SampleId>>,
    #[serde(default)]
    pub by_loop_kind: BTreeMap<SampleLoopKind, BTreeSet<SampleId>>,
    #[serde(default)]
    pub favorites: BTreeSet<SampleId>,
    #[serde(default)]
    pub smart_collections: BTreeMap<String, SmartCollection>,
}

impl Default for SoundLibraryState {
    fn default() -> Self {
        Self::new()
    }
}

impl SoundLibraryState {
    pub fn new() -> Self {
        Self {
            schema_version: SOUND_LIBRARY_SCHEMA_VERSION,
            next_sample_id: 1,
            records: BTreeMap::new(),
            by_hash: BTreeMap::new(),
            by_instrument: BTreeMap::new(),
            by_genre: BTreeMap::new(),
            by_mood: BTreeMap::new(),
            by_tag: BTreeMap::new(),
            by_bpm_bucket: BTreeMap::new(),
            by_key: BTreeMap::new(),
            by_loop_kind: BTreeMap::new(),
            favorites: BTreeSet::new(),
            smart_collections: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub fn get_record(&self, id: SampleId) -> Option<&SampleRecord> {
        self.records.get(&id)
    }

    pub fn allocate_sample_id(&mut self) -> SampleId {
        let allocated = self.next_sample_id.max(1);
        self.next_sample_id = allocated.saturating_add(1);
        SampleId(allocated)
    }

    pub fn upsert_record(&mut self, mut record: SampleRecord) -> Result<(), SoundLibraryError> {
        record.relative_path = normalize_relative_path(&record.relative_path);
        record.display_name = record.display_name.trim().to_owned();
        record.instruments = normalize_tag_set(&record.instruments);
        record.genres = normalize_tag_set(&record.genres);
        record.moods = normalize_tag_set(&record.moods);
        record.custom_tags = normalize_tag_set(&record.custom_tags);

        validate_sample_record(&record)?;

        let id = record.id;
        if let Some(previous) = self.records.remove(&id) {
            self.unindex_record(&previous);
        }

        if self.next_sample_id <= id.0 {
            self.next_sample_id = id.0.saturating_add(1);
        }

        self.index_record(&record);
        self.records.insert(id, record);
        Ok(())
    }

    pub fn remove_record(&mut self, id: SampleId) -> Option<SampleRecord> {
        let removed = self.records.remove(&id)?;
        self.unindex_record(&removed);
        Some(removed)
    }

    pub fn set_favorite(&mut self, id: SampleId, favorite: bool) -> bool {
        let Some(record) = self.records.get_mut(&id) else {
            return false;
        };
        record.favorite = favorite;
        if favorite {
            self.favorites.insert(id);
        } else {
            self.favorites.remove(&id);
        }
        true
    }

    pub fn set_rating(&mut self, id: SampleId, rating: u8) -> Result<bool, SoundLibraryError> {
        if rating > MAX_SAMPLE_RATING {
            return Err(SoundLibraryError::InvalidRating { rating });
        }
        let Some(record) = self.records.get_mut(&id) else {
            return Ok(false);
        };
        record.rating = rating;
        Ok(true)
    }

    pub fn rebuild_indices(&mut self) {
        self.by_hash.clear();
        self.by_instrument.clear();
        self.by_genre.clear();
        self.by_mood.clear();
        self.by_tag.clear();
        self.by_bpm_bucket.clear();
        self.by_key.clear();
        self.by_loop_kind.clear();
        self.favorites.clear();

        let mut max_id = 0_u64;
        let ids: Vec<SampleId> = self.records.keys().copied().collect();
        for id in ids {
            max_id = max_id.max(id.0);
            if let Some(record) = self.records.get(&id).cloned() {
                self.index_record(&record);
            }
        }
        if self.next_sample_id <= max_id {
            self.next_sample_id = max_id.saturating_add(1);
        }
        if self.next_sample_id == 0 {
            self.next_sample_id = 1;
        }
    }

    pub fn validate(&self) -> Result<(), SoundLibraryError> {
        if self.schema_version != SOUND_LIBRARY_SCHEMA_VERSION {
            return Err(SoundLibraryError::UnsupportedSchemaVersion {
                found: Some(self.schema_version),
                supported: SOUND_LIBRARY_SCHEMA_VERSION,
            });
        }
        for (&key_id, record) in &self.records {
            if key_id != record.id {
                return Err(SoundLibraryError::RecordIdMismatch { id: key_id });
            }
            validate_sample_record(record)?;
        }
        for (collection_id, collection) in &self.smart_collections {
            if collection_id.trim().is_empty() || collection.id.trim().is_empty() {
                return Err(SoundLibraryError::EmptySmartCollectionId);
            }
            if collection.name.trim().is_empty() {
                return Err(SoundLibraryError::EmptySmartCollectionName);
            }
        }
        Ok(())
    }

    pub(crate) fn index_record(&mut self, record: &SampleRecord) {
        let id = record.id;
        insert_index_entry(&mut self.by_hash, record.content_hash, id);
        for instrument in &record.instruments {
            insert_index_entry(&mut self.by_instrument, instrument.clone(), id);
        }
        for genre in &record.genres {
            insert_index_entry(&mut self.by_genre, genre.clone(), id);
        }
        for mood in &record.moods {
            insert_index_entry(&mut self.by_mood, mood.clone(), id);
        }
        for tag in &record.custom_tags {
            insert_index_entry(&mut self.by_tag, tag.clone(), id);
        }
        if let Some(bucket) = record.bpm.and_then(bpm_to_bucket) {
            insert_index_entry(&mut self.by_bpm_bucket, bucket, id);
        }
        if let Some(key) = record.key {
            insert_index_entry(&mut self.by_key, key, id);
        }
        insert_index_entry(&mut self.by_loop_kind, record.loop_kind, id);
        if record.favorite {
            self.favorites.insert(id);
        }
    }

    pub(crate) fn unindex_record(&mut self, record: &SampleRecord) {
        let id = record.id;
        remove_index_entry(&mut self.by_hash, &record.content_hash, id);
        for instrument in &record.instruments {
            remove_index_entry(&mut self.by_instrument, instrument, id);
        }
        for genre in &record.genres {
            remove_index_entry(&mut self.by_genre, genre, id);
        }
        for mood in &record.moods {
            remove_index_entry(&mut self.by_mood, mood, id);
        }
        for tag in &record.custom_tags {
            remove_index_entry(&mut self.by_tag, tag, id);
        }
        if let Some(bucket) = record.bpm.and_then(bpm_to_bucket) {
            remove_index_entry(&mut self.by_bpm_bucket, &bucket, id);
        }
        if let Some(key) = record.key {
            remove_index_entry(&mut self.by_key, &key, id);
        }
        remove_index_entry(&mut self.by_loop_kind, &record.loop_kind, id);
        self.favorites.remove(&id);
    }
}

pub fn validate_sample_record(record: &SampleRecord) -> Result<(), SoundLibraryError> {
    if record.id.0 == 0 {
        return Err(SoundLibraryError::InvalidSampleId);
    }
    if record.relative_path.trim().is_empty() {
        return Err(SoundLibraryError::EmptyRelativePath);
    }
    if record.display_name.trim().is_empty() {
        return Err(SoundLibraryError::EmptyDisplayName);
    }
    if record.sample_rate_hz == 0 {
        return Err(SoundLibraryError::InvalidSampleRate {
            sample_rate_hz: record.sample_rate_hz,
        });
    }
    if record.channels == 0 {
        return Err(SoundLibraryError::InvalidChannels {
            channels: record.channels,
        });
    }
    if let Some(bpm) = record.bpm
        && (!bpm.is_finite() || !(MIN_VALID_BPM..=MAX_VALID_BPM).contains(&bpm))
    {
        return Err(SoundLibraryError::InvalidBpm { bpm });
    }
    if let Some(key) = record.key
        && key.pitch_class > MAX_PITCH_CLASS
    {
        return Err(SoundLibraryError::InvalidPitchClass {
            pitch_class: key.pitch_class,
        });
    }
    if let Some(lufs) = record.integrated_lufs
        && !lufs.is_finite()
    {
        return Err(SoundLibraryError::NonFiniteMetric {
            field: "integrated_lufs",
        });
    }
    if let Some(peak) = record.peak_dbfs
        && !peak.is_finite()
    {
        return Err(SoundLibraryError::NonFiniteMetric { field: "peak_dbfs" });
    }
    if record.rating > MAX_SAMPLE_RATING {
        return Err(SoundLibraryError::InvalidRating {
            rating: record.rating,
        });
    }
    Ok(())
}

fn insert_index_entry<K: Ord>(map: &mut BTreeMap<K, BTreeSet<SampleId>>, key: K, id: SampleId) {
    map.entry(key).or_default().insert(id);
}

fn remove_index_entry<K: Ord>(map: &mut BTreeMap<K, BTreeSet<SampleId>>, key: &K, id: SampleId) {
    let should_remove = if let Some(bucket) = map.get_mut(key) {
        bucket.remove(&id);
        bucket.is_empty()
    } else {
        false
    };
    if should_remove {
        map.remove(key);
    }
}

mod serde_key_index {
    use super::*;

    pub fn serialize<S: Serializer>(
        map: &BTreeMap<MusicalKey, BTreeSet<SampleId>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        let mut string_map = BTreeMap::new();
        for (key, ids) in map {
            string_map.insert(key.to_map_key(), ids);
        }
        string_map.serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<BTreeMap<MusicalKey, BTreeSet<SampleId>>, D::Error> {
        let string_map = BTreeMap::<String, BTreeSet<SampleId>>::deserialize(deserializer)?;
        let mut result = BTreeMap::new();
        for (raw_key, ids) in string_map {
            let key = MusicalKey::from_map_key(&raw_key)
                .map_err(|err| serde::de::Error::custom(err.to_string()))?;
            result.insert(key, ids);
        }
        Ok(result)
    }
}
