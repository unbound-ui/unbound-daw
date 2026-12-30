mod types;

pub use types::{
    DEFAULT_CEILING_DBFS, DEFAULT_MAX_SUSTAINED_DBFS, DEFAULT_RELEASE_MS, HearingProtectionConfig,
    IemBusSend, IemMatrixError, IemMonitorMatrix, IemPersonalBus, IemSourceKind, MAX_CEILING_DBFS,
    MAX_GAIN_DB, MAX_PAN, MIN_CEILING_DBFS, MIN_GAIN_DB, MIN_PAN,
};

use std::collections::{BTreeMap, BTreeSet};

fn is_valid_gain_db(value: f32) -> bool {
    value.is_finite() && (MIN_GAIN_DB..=MAX_GAIN_DB).contains(&value)
}

fn is_valid_ceiling_dbfs(value: f32) -> bool {
    value.is_finite() && (MIN_CEILING_DBFS..=MAX_CEILING_DBFS).contains(&value)
}

fn is_valid_pan(value: f32) -> bool {
    value.is_finite() && (MIN_PAN..=MAX_PAN).contains(&value)
}

fn split_mono_pan_for_kind(kind: IemSourceKind) -> f32 {
    match kind {
        IemSourceKind::ClickTrack | IemSourceKind::VoiceCue => MIN_PAN,
        IemSourceKind::BackingTracks
        | IemSourceKind::LiveVocal
        | IemSourceKind::LiveDrums
        | IemSourceKind::LiveInstrument
        | IemSourceKind::AudienceAmbience => MAX_PAN,
    }
}

fn default_split_mono_bus(bus_id: &str) -> IemPersonalBus {
    let mut sends = BTreeMap::new();
    sends.insert(
        1,
        IemBusSend {
            source_id: 1,
            source_kind: IemSourceKind::ClickTrack,
            gain_db: 0.0,
            pan: MIN_PAN,
            muted: false,
            solo: false,
        },
    );
    sends.insert(
        2,
        IemBusSend {
            source_id: 2,
            source_kind: IemSourceKind::VoiceCue,
            gain_db: 0.0,
            pan: MIN_PAN,
            muted: false,
            solo: false,
        },
    );
    sends.insert(
        3,
        IemBusSend {
            source_id: 3,
            source_kind: IemSourceKind::BackingTracks,
            gain_db: 0.0,
            pan: MAX_PAN,
            muted: false,
            solo: false,
        },
    );

    let mut duck_targets = BTreeSet::new();
    duck_targets.insert(IemSourceKind::BackingTracks);

    IemPersonalBus {
        bus_id: bus_id.to_owned(),
        musician_name_zh: String::from("默认乐手"),
        role_label_zh: String::from("分轨耳返"),
        stereo_mode: false,
        master_gain_db: 0.0,
        click_to_left_split: true,
        protection: HearingProtectionConfig::default(),
        sends,
        duck_targets,
    }
}

fn validate_bus(key: &str, bus: &IemPersonalBus) -> Result<(), IemMatrixError> {
    if key != bus.bus_id {
        return Err(IemMatrixError::DuplicateBusId(key.to_owned()));
    }
    if bus.sends.len() > IemMonitorMatrix::MAX_SENDS_PER_BUS {
        return Err(IemMatrixError::MaxBusLimitExceeded);
    }
    if !is_valid_gain_db(bus.master_gain_db) {
        return Err(IemMatrixError::InvalidGainDb);
    }
    if !is_valid_ceiling_dbfs(bus.protection.ceiling_dbfs) {
        return Err(IemMatrixError::InvalidCeilingDbfs);
    }
    if !bus.protection.max_sustained_dbfs.is_finite()
        || !(MIN_GAIN_DB..=0.0).contains(&bus.protection.max_sustained_dbfs)
    {
        return Err(IemMatrixError::InvalidGainDb);
    }
    for send in bus.sends.values() {
        if !is_valid_gain_db(send.gain_db) {
            return Err(IemMatrixError::InvalidGainDb);
        }
        if !is_valid_pan(send.pan) {
            return Err(IemMatrixError::InvalidPan);
        }
    }
    Ok(())
}

impl IemMonitorMatrix {
    pub const MAX_BUSES: usize = 16;
    pub const MAX_SENDS_PER_BUS: usize = 32;

    pub fn validate(&self) -> Result<(), IemMatrixError> {
        if self.buses.len() > Self::MAX_BUSES {
            return Err(IemMatrixError::MaxBusLimitExceeded);
        }
        for (key, bus) in &self.buses {
            validate_bus(key, bus)?;
        }
        Ok(())
    }

    pub fn apply_split_mono_preset(&mut self, bus_id: &str) -> Result<(), IemMatrixError> {
        if let Some(bus) = self.buses.get_mut(bus_id) {
            bus.stereo_mode = false;
            bus.click_to_left_split = true;
            for send in bus.sends.values_mut() {
                send.pan = split_mono_pan_for_kind(send.source_kind);
            }
            return validate_bus(bus_id, bus);
        }

        if self.buses.len() >= Self::MAX_BUSES {
            return Err(IemMatrixError::MaxBusLimitExceeded);
        }
        let bus = default_split_mono_bus(bus_id);
        validate_bus(bus_id, &bus)?;
        self.buses.insert(bus_id.to_owned(), bus);
        Ok(())
    }

    pub fn bus(&self, bus_id: &str) -> Option<&IemPersonalBus> {
        self.buses.get(bus_id)
    }
}

#[cfg(test)]
mod tests;
