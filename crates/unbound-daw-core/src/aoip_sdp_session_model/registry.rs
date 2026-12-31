use std::collections::BTreeMap;

use super::types::{
    AES67_DEFAULT_MULTICAST_PREFIX, AOIP_SDP_SCHEMA_VERSION, AoipSdpError, EndpointConflict,
    MAX_STREAMS_IN_REGISTRY, MulticastEndpoint, SdpAudioStream, SdpSessionRegistry, StreamId,
};

impl Default for SdpSessionRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl SdpSessionRegistry {
    pub fn new() -> Self {
        Self {
            schema_version: AOIP_SDP_SCHEMA_VERSION,
            streams: BTreeMap::new(),
        }
    }

    pub fn register_stream(&mut self, stream: SdpAudioStream) -> Result<(), AoipSdpError> {
        stream.validate()?;
        if !self.streams.contains_key(&stream.id) && self.streams.len() >= MAX_STREAMS_IN_REGISTRY {
            return Err(AoipSdpError::RegistryLimitExceeded);
        }
        if let Some(conflict) =
            self.find_endpoint_conflict(stream.transport.primary, Some(stream.id))
        {
            return Err(AoipSdpError::MulticastConflict(conflict));
        }
        if let Some(secondary) = stream.transport.secondary
            && let Some(conflict) = self.find_endpoint_conflict(secondary, Some(stream.id))
        {
            return Err(AoipSdpError::MulticastConflict(conflict));
        }
        self.streams.insert(stream.id, stream);
        Ok(())
    }

    pub fn remove_stream(&mut self, id: StreamId) -> Result<SdpAudioStream, AoipSdpError> {
        self.streams
            .remove(&id)
            .ok_or(AoipSdpError::UnknownStream(id))
    }

    pub fn find_endpoint_conflict(
        &self,
        ep: MulticastEndpoint,
        exclude: Option<StreamId>,
    ) -> Option<EndpointConflict> {
        for (existing_id, stream) in &self.streams {
            if exclude == Some(*existing_id) {
                continue;
            }
            if stream.transport.primary == ep || stream.transport.secondary == Some(ep) {
                return Some(EndpointConflict {
                    existing_stream: *existing_id,
                    conflicting_endpoint: ep,
                    existing_session_name: stream.session_name.clone(),
                });
            }
        }
        None
    }

    pub fn allocate_next_aes67_endpoint(
        &self,
        subnet_third_octet: u8,
        udp_port: u16,
    ) -> Result<MulticastEndpoint, AoipSdpError> {
        for last_octet in 1u8..=254u8 {
            let candidate = MulticastEndpoint {
                ipv4: [
                    AES67_DEFAULT_MULTICAST_PREFIX[0],
                    AES67_DEFAULT_MULTICAST_PREFIX[1],
                    subnet_third_octet,
                    last_octet,
                ],
                udp_port,
            };
            if self.find_endpoint_conflict(candidate, None).is_none() {
                return Ok(candidate);
            }
        }
        Err(AoipSdpError::RegistryLimitExceeded)
    }

    pub fn to_deterministic_json(&self) -> Result<String, AoipSdpError> {
        serde_json::to_string_pretty(self).map_err(|err| AoipSdpError::ParseFailed {
            line: 0,
            reason: err.to_string(),
        })
    }
}
