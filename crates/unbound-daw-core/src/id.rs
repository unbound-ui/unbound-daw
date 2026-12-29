use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum IdError {
    #[error("identifier allocator overflowed u64::MAX")]
    Overflow,
    #[error("project revision overflowed u64::MAX")]
    RevisionOverflow,
}

fn deserialize_id_u64<'de, D>(deserializer: D) -> Result<u64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct IdU64Visitor;

    impl serde::de::Visitor<'_> for IdU64Visitor {
        type Value = u64;

        fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("a u64 identifier or decimal string")
        }

        fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
        where
            E: serde::de::Error,
        {
            Ok(value)
        }

        fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
        where
            E: serde::de::Error,
        {
            u64::try_from(value).map_err(|_| E::custom("identifier must be non-negative"))
        }

        fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
        where
            E: serde::de::Error,
        {
            value
                .parse::<u64>()
                .map_err(|_| E::custom("identifier string must be a valid u64"))
        }
    }

    deserializer.deserialize_any(IdU64Visitor)
}

macro_rules! define_id {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
        #[serde(transparent)]
        pub struct $name(u64);

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: serde::Deserializer<'de>,
            {
                deserialize_id_u64(deserializer).map(Self)
            }
        }

        impl $name {
            pub const fn new(value: u64) -> Self {
                Self(value)
            }

            pub const fn get(self) -> u64 {
                self.0
            }
        }
    };
}

define_id!(TrackId);
define_id!(ClipId);
define_id!(NoteId);
define_id!(PatchNodeId);
define_id!(PatchEdgeId);
define_id!(TransactionId);
define_id!(BusId);
define_id!(SendId);
define_id!(PreviewSessionId);
define_id!(AutomationLaneId);
define_id!(AutomationPointId);
define_id!(ModulatorId);
define_id!(ModulationRouteId);
define_id!(AudioAssetId);
define_id!(AudioClipId);
define_id!(AutoMixSessionId);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ProjectRevision(u64);

impl ProjectRevision {
    pub const INITIAL: Self = Self(0);

    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }

    pub fn next(self) -> Result<Self, IdError> {
        self.0
            .checked_add(1)
            .map(Self)
            .ok_or(IdError::RevisionOverflow)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdAllocator {
    next_id: u64,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl IdAllocator {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            extra_fields: BTreeMap::new(),
        }
    }

    pub const fn peek_next(&self) -> u64 {
        self.next_id
    }

    pub fn ensure_above(&mut self, id: u64) -> Result<(), IdError> {
        let required = id.checked_add(1).ok_or(IdError::Overflow)?;
        if self.next_id < required {
            self.next_id = required;
        }
        Ok(())
    }

    fn allocate_raw(&mut self) -> Result<u64, IdError> {
        let current = self.next_id;
        let next = current.checked_add(1).ok_or(IdError::Overflow)?;
        self.next_id = next;
        Ok(current)
    }

    pub fn allocate_track(&mut self) -> Result<TrackId, IdError> {
        self.allocate_raw().map(TrackId)
    }

    pub fn allocate_clip(&mut self) -> Result<ClipId, IdError> {
        self.allocate_raw().map(ClipId)
    }

    pub fn allocate_note(&mut self) -> Result<NoteId, IdError> {
        self.allocate_raw().map(NoteId)
    }

    pub fn allocate_patch_node(&mut self) -> Result<PatchNodeId, IdError> {
        self.allocate_raw().map(PatchNodeId)
    }

    pub fn allocate_patch_edge(&mut self) -> Result<PatchEdgeId, IdError> {
        self.allocate_raw().map(PatchEdgeId)
    }

    pub fn allocate_transaction(&mut self) -> Result<TransactionId, IdError> {
        self.allocate_raw().map(TransactionId)
    }

    pub fn allocate_bus(&mut self) -> Result<BusId, IdError> {
        self.allocate_raw().map(BusId)
    }

    pub fn allocate_send(&mut self) -> Result<SendId, IdError> {
        self.allocate_raw().map(SendId)
    }

    pub fn allocate_preview_session(&mut self) -> Result<PreviewSessionId, IdError> {
        self.allocate_raw().map(PreviewSessionId)
    }

    pub fn allocate_automation_lane(&mut self) -> Result<AutomationLaneId, IdError> {
        self.allocate_raw().map(AutomationLaneId)
    }

    pub fn allocate_automation_point(&mut self) -> Result<AutomationPointId, IdError> {
        self.allocate_raw().map(AutomationPointId)
    }

    pub fn allocate_modulator(&mut self) -> Result<ModulatorId, IdError> {
        self.allocate_raw().map(ModulatorId)
    }

    pub fn allocate_modulation_route(&mut self) -> Result<ModulationRouteId, IdError> {
        self.allocate_raw().map(ModulationRouteId)
    }

    pub fn allocate_audio_asset(&mut self) -> Result<AudioAssetId, IdError> {
        self.allocate_raw().map(AudioAssetId)
    }

    pub fn allocate_audio_clip(&mut self) -> Result<AudioClipId, IdError> {
        self.allocate_raw().map(AudioClipId)
    }

    pub fn allocate_automix_session(&mut self) -> Result<AutoMixSessionId, IdError> {
        self.allocate_raw().map(AutoMixSessionId)
    }
}

impl Default for IdAllocator {
    fn default() -> Self {
        Self::new()
    }
}
