use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const ACDRUM_SCHEMA_VERSION: u32 = 1;
pub const ACDRUM_EXTRA_FIELD_KEY: &str = "acoustic_drum_studio_v1";
pub const ACDRUM_PIECE_COUNT: usize = 8;
pub const ACDRUM_MIC_BUS_COUNT: usize = 8;
pub const DEFAULT_PRESET_ID: &str = "classic_rock_maple_arena";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DrumPieceId {
    Kick = 0,
    Snare = 1,
    HiHat = 2,
    HighTom = 3,
    MidTom = 4,
    FloorTom = 5,
    Crash = 6,
    Ride = 7,
}

impl DrumPieceId {
    pub const ALL: [Self; ACDRUM_PIECE_COUNT] = [
        Self::Kick,
        Self::Snare,
        Self::HiHat,
        Self::HighTom,
        Self::MidTom,
        Self::FloorTom,
        Self::Crash,
        Self::Ride,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    #[must_use]
    pub const fn from_index(idx: usize) -> Option<Self> {
        match idx {
            0 => Some(Self::Kick),
            1 => Some(Self::Snare),
            2 => Some(Self::HiHat),
            3 => Some(Self::HighTom),
            4 => Some(Self::MidTom),
            5 => Some(Self::FloorTom),
            6 => Some(Self::Crash),
            7 => Some(Self::Ride),
            _ => None,
        }
    }

    #[must_use]
    pub const fn tuning_range_hz(self) -> (f32, f32) {
        match self {
            Self::Kick => (35.0, 110.0),
            Self::Snare => (110.0, 320.0),
            Self::HiHat => (220.0, 1200.0),
            Self::HighTom => (90.0, 260.0),
            Self::MidTom => (70.0, 200.0),
            Self::FloorTom => (50.0, 150.0),
            Self::Crash => (250.0, 1600.0),
            Self::Ride => (300.0, 1800.0),
        }
    }

    #[must_use]
    pub const fn default_tuning_hz(self) -> f32 {
        match self {
            Self::Kick => 55.0,
            Self::Snare => 185.0,
            Self::HiHat => 420.0,
            Self::HighTom => 155.0,
            Self::MidTom => 118.0,
            Self::FloorTom => 82.0,
            Self::Crash => 520.0,
            Self::Ride => 640.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ShellMaterialKind {
    Maple,
    Birch,
    Mahogany,
    Brass,
    Steel,
}

impl ShellMaterialKind {
    pub const ALL: [Self; 5] = [
        Self::Maple,
        Self::Birch,
        Self::Mahogany,
        Self::Brass,
        Self::Steel,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MicBusId {
    KickClose = 0,
    SnareTop = 1,
    SnareBottom = 2,
    HiHatClose = 3,
    TomsClose = 4,
    CymbalsSpot = 5,
    OverheadStereo = 6,
    RoomStereo = 7,
}

impl MicBusId {
    pub const ALL: [Self; ACDRUM_MIC_BUS_COUNT] = [
        Self::KickClose,
        Self::SnareTop,
        Self::SnareBottom,
        Self::HiHatClose,
        Self::TomsClose,
        Self::CymbalsSpot,
        Self::OverheadStereo,
        Self::RoomStereo,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    #[must_use]
    pub const fn from_index(idx: usize) -> Option<Self> {
        match idx {
            0 => Some(Self::KickClose),
            1 => Some(Self::SnareTop),
            2 => Some(Self::SnareBottom),
            3 => Some(Self::HiHatClose),
            4 => Some(Self::TomsClose),
            5 => Some(Self::CymbalsSpot),
            6 => Some(Self::OverheadStereo),
            7 => Some(Self::RoomStereo),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum RoomProfileKind {
    DryBooth,
    WoodStudio,
    StoneLiveRoom,
    ConcertHall,
}

impl RoomProfileKind {
    pub const ALL: [Self; 4] = [
        Self::DryBooth,
        Self::WoodStudio,
        Self::StoneLiveRoom,
        Self::ConcertHall,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AbSlot {
    SlotA,
    SlotB,
}

impl AbSlot {
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::SlotA => Self::SlotB,
            Self::SlotB => Self::SlotA,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DrumPieceConfig {
    pub piece_id: DrumPieceId,
    pub tuning_hz: f32,
    pub shell_material: ShellMaterialKind,
    pub damping: f32,
    pub strike_radius: f32,
    pub snare_wire_tension: f32,
    pub snare_sympathetic_gain: f32,
    pub hihat_openness: f32,
    pub piece_gain_db: f32,
    pub piece_pan: f32,
    pub muted: bool,
}

impl DrumPieceConfig {
    #[must_use]
    pub const fn default_for_piece(piece_id: DrumPieceId) -> Self {
        match piece_id {
            DrumPieceId::Kick => Self {
                piece_id,
                tuning_hz: 55.0,
                shell_material: ShellMaterialKind::Maple,
                damping: 0.35,
                strike_radius: 0.15,
                snare_wire_tension: 0.0,
                snare_sympathetic_gain: 0.25,
                hihat_openness: 0.0,
                piece_gain_db: 0.0,
                piece_pan: 0.0,
                muted: false,
            },
            DrumPieceId::Snare => Self {
                piece_id,
                tuning_hz: 185.0,
                shell_material: ShellMaterialKind::Maple,
                damping: 0.28,
                strike_radius: 0.20,
                snare_wire_tension: 0.65,
                snare_sympathetic_gain: 0.35,
                hihat_openness: 0.0,
                piece_gain_db: 0.0,
                piece_pan: 0.0,
                muted: false,
            },
            DrumPieceId::HiHat => Self {
                piece_id,
                tuning_hz: 420.0,
                shell_material: ShellMaterialKind::Brass,
                damping: 0.45,
                strike_radius: 0.30,
                snare_wire_tension: 0.0,
                snare_sympathetic_gain: 0.0,
                hihat_openness: 0.15,
                piece_gain_db: -1.5,
                piece_pan: -0.35,
                muted: false,
            },
            DrumPieceId::HighTom => Self {
                piece_id,
                tuning_hz: 155.0,
                shell_material: ShellMaterialKind::Maple,
                damping: 0.32,
                strike_radius: 0.20,
                snare_wire_tension: 0.0,
                snare_sympathetic_gain: 0.15,
                hihat_openness: 0.0,
                piece_gain_db: -1.0,
                piece_pan: -0.25,
                muted: false,
            },
            DrumPieceId::MidTom => Self {
                piece_id,
                tuning_hz: 118.0,
                shell_material: ShellMaterialKind::Maple,
                damping: 0.34,
                strike_radius: 0.22,
                snare_wire_tension: 0.0,
                snare_sympathetic_gain: 0.18,
                hihat_openness: 0.0,
                piece_gain_db: -1.0,
                piece_pan: 0.15,
                muted: false,
            },
            DrumPieceId::FloorTom => Self {
                piece_id,
                tuning_hz: 82.0,
                shell_material: ShellMaterialKind::Maple,
                damping: 0.38,
                strike_radius: 0.25,
                snare_wire_tension: 0.0,
                snare_sympathetic_gain: 0.28,
                hihat_openness: 0.0,
                piece_gain_db: -0.5,
                piece_pan: 0.45,
                muted: false,
            },
            DrumPieceId::Crash => Self {
                piece_id,
                tuning_hz: 520.0,
                shell_material: ShellMaterialKind::Brass,
                damping: 0.22,
                strike_radius: 0.45,
                snare_wire_tension: 0.0,
                snare_sympathetic_gain: 0.0,
                hihat_openness: 0.0,
                piece_gain_db: -2.5,
                piece_pan: -0.55,
                muted: false,
            },
            DrumPieceId::Ride => Self {
                piece_id,
                tuning_hz: 640.0,
                shell_material: ShellMaterialKind::Brass,
                damping: 0.25,
                strike_radius: 0.40,
                snare_wire_tension: 0.0,
                snare_sympathetic_gain: 0.0,
                hihat_openness: 0.0,
                piece_gain_db: -2.0,
                piece_pan: 0.55,
                muted: false,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MicChannelConfig {
    pub mic_id: MicBusId,
    pub gain_db: f32,
    pub pan: f32,
    pub phase_invert: bool,
    pub hpf_hz: f32,
    pub bleed_amount: f32,
    pub muted: bool,
    pub solo: bool,
}

impl MicChannelConfig {
    #[must_use]
    pub const fn default_for_mic(mic_id: MicBusId) -> Self {
        match mic_id {
            MicBusId::KickClose => Self {
                mic_id,
                gain_db: 0.0,
                pan: 0.0,
                phase_invert: false,
                hpf_hz: 30.0,
                bleed_amount: 0.25,
                muted: false,
                solo: false,
            },
            MicBusId::SnareTop => Self {
                mic_id,
                gain_db: 0.0,
                pan: 0.0,
                phase_invert: false,
                hpf_hz: 80.0,
                bleed_amount: 0.35,
                muted: false,
                solo: false,
            },
            MicBusId::SnareBottom => Self {
                mic_id,
                gain_db: -3.0,
                pan: 0.0,
                phase_invert: true,
                hpf_hz: 140.0,
                bleed_amount: 0.30,
                muted: false,
                solo: false,
            },
            MicBusId::HiHatClose => Self {
                mic_id,
                gain_db: -2.0,
                pan: -0.35,
                phase_invert: false,
                hpf_hz: 220.0,
                bleed_amount: 0.40,
                muted: false,
                solo: false,
            },
            MicBusId::TomsClose => Self {
                mic_id,
                gain_db: -1.0,
                pan: 0.0,
                phase_invert: false,
                hpf_hz: 60.0,
                bleed_amount: 0.35,
                muted: false,
                solo: false,
            },
            MicBusId::CymbalsSpot => Self {
                mic_id,
                gain_db: -3.0,
                pan: 0.0,
                phase_invert: false,
                hpf_hz: 250.0,
                bleed_amount: 0.45,
                muted: false,
                solo: false,
            },
            MicBusId::OverheadStereo => Self {
                mic_id,
                gain_db: -1.5,
                pan: 0.0,
                phase_invert: false,
                hpf_hz: 90.0,
                bleed_amount: 0.85,
                muted: false,
                solo: false,
            },
            MicBusId::RoomStereo => Self {
                mic_id,
                gain_db: -4.0,
                pan: 0.0,
                phase_invert: false,
                hpf_hz: 70.0,
                bleed_amount: 1.0,
                muted: false,
                solo: false,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StudioMicGeometryConfig {
    pub overhead_height_m: f32,
    pub overhead_spread_m: f32,
    pub room_distance_m: f32,
    pub room_width_m: f32,
    pub room_profile: RoomProfileKind,
    pub room_decay_s: f32,
}

impl StudioMicGeometryConfig {
    #[must_use]
    pub const fn default_geometry() -> Self {
        Self {
            overhead_height_m: 2.1,
            overhead_spread_m: 1.4,
            room_distance_m: 4.0,
            room_width_m: 3.2,
            room_profile: RoomProfileKind::WoodStudio,
            room_decay_s: 0.85,
        }
    }
}

impl Default for StudioMicGeometryConfig {
    fn default() -> Self {
        Self::default_geometry()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AcousticDrumEngineState {
    pub pieces: [DrumPieceConfig; ACDRUM_PIECE_COUNT],
    pub mics: [MicChannelConfig; ACDRUM_MIC_BUS_COUNT],
    pub geometry: StudioMicGeometryConfig,
    pub master_drive: f32,
    pub master_output_db: f32,
    pub global_bleed_scale: f32,
    pub velocity_curve: f32,
}

impl AcousticDrumEngineState {
    #[must_use]
    pub const fn default_engine() -> Self {
        Self {
            pieces: [
                DrumPieceConfig::default_for_piece(DrumPieceId::Kick),
                DrumPieceConfig::default_for_piece(DrumPieceId::Snare),
                DrumPieceConfig::default_for_piece(DrumPieceId::HiHat),
                DrumPieceConfig::default_for_piece(DrumPieceId::HighTom),
                DrumPieceConfig::default_for_piece(DrumPieceId::MidTom),
                DrumPieceConfig::default_for_piece(DrumPieceId::FloorTom),
                DrumPieceConfig::default_for_piece(DrumPieceId::Crash),
                DrumPieceConfig::default_for_piece(DrumPieceId::Ride),
            ],
            mics: [
                MicChannelConfig::default_for_mic(MicBusId::KickClose),
                MicChannelConfig::default_for_mic(MicBusId::SnareTop),
                MicChannelConfig::default_for_mic(MicBusId::SnareBottom),
                MicChannelConfig::default_for_mic(MicBusId::HiHatClose),
                MicChannelConfig::default_for_mic(MicBusId::TomsClose),
                MicChannelConfig::default_for_mic(MicBusId::CymbalsSpot),
                MicChannelConfig::default_for_mic(MicBusId::OverheadStereo),
                MicChannelConfig::default_for_mic(MicBusId::RoomStereo),
            ],
            geometry: StudioMicGeometryConfig::default_geometry(),
            master_drive: 0.15,
            master_output_db: 0.0,
            global_bleed_scale: 0.65,
            velocity_curve: 1.0,
        }
    }

    #[must_use]
    pub const fn piece(&self, piece_id: DrumPieceId) -> &DrumPieceConfig {
        &self.pieces[piece_id.index()]
    }

    pub const fn piece_mut(&mut self, piece_id: DrumPieceId) -> &mut DrumPieceConfig {
        &mut self.pieces[piece_id.index()]
    }

    #[must_use]
    pub const fn mic(&self, mic_id: MicBusId) -> &MicChannelConfig {
        &self.mics[mic_id.index()]
    }

    pub const fn mic_mut(&mut self, mic_id: MicBusId) -> &mut MicChannelConfig {
        &mut self.mics[mic_id.index()]
    }
}

impl Default for AcousticDrumEngineState {
    fn default() -> Self {
        Self::default_engine()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AcousticDrumStudioState {
    pub schema_version: u32,
    pub active_slot: AbSlot,
    pub active_preset_id: String,
    pub selected_piece: DrumPieceId,
    pub slot_a: AcousticDrumEngineState,
    pub slot_b: AcousticDrumEngineState,
}

impl AcousticDrumStudioState {
    #[must_use]
    pub fn default_studio() -> Self {
        Self {
            schema_version: ACDRUM_SCHEMA_VERSION,
            active_slot: AbSlot::SlotA,
            active_preset_id: DEFAULT_PRESET_ID.to_string(),
            selected_piece: DrumPieceId::Snare,
            slot_a: AcousticDrumEngineState::default_engine(),
            slot_b: AcousticDrumEngineState::default_engine(),
        }
    }

    #[must_use]
    pub const fn active_engine(&self) -> &AcousticDrumEngineState {
        match self.active_slot {
            AbSlot::SlotA => &self.slot_a,
            AbSlot::SlotB => &self.slot_b,
        }
    }

    pub const fn active_engine_mut(&mut self) -> &mut AcousticDrumEngineState {
        match self.active_slot {
            AbSlot::SlotA => &mut self.slot_a,
            AbSlot::SlotB => &mut self.slot_b,
        }
    }

    pub fn copy_active_to_other_slot(&mut self) {
        match self.active_slot {
            AbSlot::SlotA => {
                self.slot_b = self.slot_a.clone();
            }
            AbSlot::SlotB => {
                self.slot_a = self.slot_b.clone();
            }
        }
    }

    pub const fn switch_slot(&mut self, slot: AbSlot) {
        self.active_slot = slot;
    }
}

impl Default for AcousticDrumStudioState {
    fn default() -> Self {
        Self::default_studio()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersistedAcousticDrumEnvelope {
    pub schema_version: u32,
    pub checksum_fnv1a: u64,
    pub payload_json: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AcousticDrumModelError {
    #[error("unsupported acoustic drum schema version: found {found}, expected {expected}")]
    UnsupportedSchemaVersion { found: u32, expected: u32 },
    #[error(
        "acoustic drum payload checksum mismatch: expected {expected:#018x}, actual {actual:#018x}"
    )]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("invalid acoustic drum json: {0}")]
    InvalidJson(String),
    #[error("invalid acoustic drum geometry: {0}")]
    InvalidGeometry(String),
}
