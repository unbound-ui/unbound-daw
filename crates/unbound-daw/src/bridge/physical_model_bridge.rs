use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::model::Project;
use unbound_daw_core::physical_model_patch::{
    AcousticBodyKind as CoreAcousticBodyKind, ExciterKind as CoreExciterKind, PhysicalModelError,
    PhysicalModelPatch as CorePhysicalModelPatch, ResonatorKind as CoreResonatorKind,
};
use unbound_daw_core::physical_model_studio_bridge::{
    apply_factory_preset_to_track, save_track_physical_patch,
};
use unbound_daw_dsp::modal_resonator_dsp::MODAL_MAX_MODES;
use unbound_daw_dsp::nodes::physical_model_studio::{
    PhysicalModelEngineRoute, PhysicalModelStudioProcessor, PhysicalModelStudioTelemetry,
};

use crate::views::physical_exciter_panel_ui::{
    AcousticBodyKind as UiAcousticBodyKind, ExciterKind as UiExciterKind,
    PhysicalExciterPanelAction, PhysicalExciterPanelState, ResonatorKind as UiExciterResonatorKind,
    apply_physical_exciter_panel_action,
};
use crate::views::physical_resonator_ui::{
    MODAL_PARTIAL_COUNT, PhysicalResonatorUiAction, PhysicalResonatorUiState,
    ResonatorGeometryKind, apply_resonator_action,
};

const fn fnv1a_64_const(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut idx = 0usize;
    while idx < bytes.len() {
        hash ^= bytes[idx] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        idx += 1;
    }
    hash
}

const HASH_RESONATOR_KIND: u64 = fnv1a_64_const(b"resonator_kind");
const HASH_EXCITER_KIND: u64 = fnv1a_64_const(b"exciter_kind");
const HASH_BODY_KIND: u64 = fnv1a_64_const(b"body_kind");
const HASH_STIFFNESS_X: u64 = fnv1a_64_const(b"stiffness_x");
const HASH_DAMPING_Y: u64 = fnv1a_64_const(b"damping_y");
const HASH_INHARM: u64 = fnv1a_64_const(b"inharmonicity");
const HASH_DECAY_SECONDS: u64 = fnv1a_64_const(b"decay_seconds");
const HASH_HIGH_FREQ_DAMPING: u64 = fnv1a_64_const(b"high_freq_damping");
const HASH_DISPERSION_AMOUNT: u64 = fnv1a_64_const(b"dispersion_amount");
const HASH_EXCITATION_POSITION: u64 = fnv1a_64_const(b"excitation_position");
const HASH_PICKUP_LEFT_POS: u64 = fnv1a_64_const(b"pickup_left_pos");
const HASH_PICKUP_RIGHT_POS: u64 = fnv1a_64_const(b"pickup_right_pos");
const HASH_STEREO_WIDTH: u64 = fnv1a_64_const(b"stereo_width");
const HASH_MALLET_HARDNESS: u64 = fnv1a_64_const(b"mallet_hardness");
const HASH_PLUCK_STIFFNESS: u64 = fnv1a_64_const(b"pluck_stiffness");
const HASH_BOW_PRESSURE: u64 = fnv1a_64_const(b"bow_pressure");
const HASH_BOW_VELOCITY: u64 = fnv1a_64_const(b"bow_velocity");
const HASH_REED_AIR_PRESSURE: u64 = fnv1a_64_const(b"reed_air_pressure");
const HASH_BREATH_NOISE_LEVEL: u64 = fnv1a_64_const(b"breath_noise_level");
const HASH_BODY_SIZE: u64 = fnv1a_64_const(b"body_size");
const HASH_BODY_MIX: u64 = fnv1a_64_const(b"body_mix");
const HASH_MASTER_GAIN_DB: u64 = fnv1a_64_const(b"master_gain_db");

#[inline]
const fn resonator_to_index(kind: CoreResonatorKind) -> u32 {
    match kind {
        CoreResonatorKind::WaveguideString => 0,
        CoreResonatorKind::ModalBar => 1,
        CoreResonatorKind::CircularMembrane => 2,
        CoreResonatorKind::CylindricalTube => 3,
    }
}

#[inline]
const fn exciter_to_index(kind: CoreExciterKind) -> u32 {
    match kind {
        CoreExciterKind::Mallet => 0,
        CoreExciterKind::Pluck => 1,
        CoreExciterKind::Bow => 2,
        CoreExciterKind::BlownReed => 3,
    }
}

#[inline]
const fn body_to_index(kind: CoreAcousticBodyKind) -> u32 {
    match kind {
        CoreAcousticBodyKind::None => 0,
        CoreAcousticBodyKind::WoodChamber => 1,
        CoreAcousticBodyKind::SpruceSoundboard => 2,
        CoreAcousticBodyKind::BronzeShell => 3,
        CoreAcousticBodyKind::KettleCavity => 4,
        CoreAcousticBodyKind::GlassVessel => 5,
        CoreAcousticBodyKind::BambooBore => 6,
    }
}

#[inline]
pub const fn core_resonator_to_ui_geometry(kind: CoreResonatorKind) -> ResonatorGeometryKind {
    match kind {
        CoreResonatorKind::WaveguideString => ResonatorGeometryKind::WaveguideString,
        CoreResonatorKind::ModalBar => ResonatorGeometryKind::ModalBar,
        CoreResonatorKind::CircularMembrane => ResonatorGeometryKind::CircularMembrane,
        CoreResonatorKind::CylindricalTube => ResonatorGeometryKind::CylindricalTube,
    }
}

#[inline]
pub const fn ui_geometry_to_core_resonator(kind: ResonatorGeometryKind) -> CoreResonatorKind {
    match kind {
        ResonatorGeometryKind::WaveguideString => CoreResonatorKind::WaveguideString,
        ResonatorGeometryKind::ModalBar => CoreResonatorKind::ModalBar,
        ResonatorGeometryKind::CircularMembrane => CoreResonatorKind::CircularMembrane,
        ResonatorGeometryKind::CylindricalTube => CoreResonatorKind::CylindricalTube,
    }
}

#[inline]
pub const fn core_resonator_to_exciter_ui(kind: CoreResonatorKind) -> UiExciterResonatorKind {
    match kind {
        CoreResonatorKind::WaveguideString => UiExciterResonatorKind::WaveguideString,
        CoreResonatorKind::ModalBar => UiExciterResonatorKind::ModalBar,
        CoreResonatorKind::CircularMembrane => UiExciterResonatorKind::CircularMembrane,
        CoreResonatorKind::CylindricalTube => UiExciterResonatorKind::CylindricalTube,
    }
}

#[inline]
pub const fn core_exciter_to_ui(kind: CoreExciterKind) -> UiExciterKind {
    match kind {
        CoreExciterKind::Mallet => UiExciterKind::Mallet,
        CoreExciterKind::Pluck => UiExciterKind::Pluck,
        CoreExciterKind::Bow => UiExciterKind::Bow,
        CoreExciterKind::BlownReed => UiExciterKind::BlownReed,
    }
}

#[inline]
pub const fn ui_exciter_to_core(kind: UiExciterKind) -> CoreExciterKind {
    match kind {
        UiExciterKind::Mallet => CoreExciterKind::Mallet,
        UiExciterKind::Pluck => CoreExciterKind::Pluck,
        UiExciterKind::Bow => CoreExciterKind::Bow,
        UiExciterKind::BlownReed => CoreExciterKind::BlownReed,
    }
}

#[inline]
pub const fn core_body_to_ui(kind: CoreAcousticBodyKind) -> UiAcousticBodyKind {
    match kind {
        CoreAcousticBodyKind::None => UiAcousticBodyKind::None,
        CoreAcousticBodyKind::WoodChamber => UiAcousticBodyKind::WoodChamber,
        CoreAcousticBodyKind::SpruceSoundboard => UiAcousticBodyKind::SpruceSoundboard,
        CoreAcousticBodyKind::BronzeShell => UiAcousticBodyKind::BronzeShell,
        CoreAcousticBodyKind::KettleCavity => UiAcousticBodyKind::KettleCavity,
        CoreAcousticBodyKind::GlassVessel => UiAcousticBodyKind::GlassVessel,
        CoreAcousticBodyKind::BambooBore => UiAcousticBodyKind::BambooBore,
    }
}

#[inline]
pub const fn ui_body_to_core(kind: UiAcousticBodyKind) -> CoreAcousticBodyKind {
    match kind {
        UiAcousticBodyKind::None => CoreAcousticBodyKind::None,
        UiAcousticBodyKind::WoodChamber => CoreAcousticBodyKind::WoodChamber,
        UiAcousticBodyKind::SpruceSoundboard => CoreAcousticBodyKind::SpruceSoundboard,
        UiAcousticBodyKind::BronzeShell => CoreAcousticBodyKind::BronzeShell,
        UiAcousticBodyKind::KettleCavity => CoreAcousticBodyKind::KettleCavity,
        UiAcousticBodyKind::GlassVessel => CoreAcousticBodyKind::GlassVessel,
        UiAcousticBodyKind::BambooBore => CoreAcousticBodyKind::BambooBore,
    }
}

pub struct PhysicalModelLockFreeBridge {
    param_gen: AtomicU64,
    applied_gen: AtomicU64,
    resonator_kind: AtomicU32,
    exciter_kind: AtomicU32,
    body_kind: AtomicU32,
    stiffness_x: AtomicU32,
    damping_y: AtomicU32,
    inharmonicity: AtomicU32,
    decay_seconds: AtomicU32,
    high_freq_damping: AtomicU32,
    dispersion_amount: AtomicU32,
    excitation_position: AtomicU32,
    pickup_left_pos: AtomicU32,
    pickup_right_pos: AtomicU32,
    stereo_width: AtomicU32,
    mallet_hardness: AtomicU32,
    pluck_stiffness: AtomicU32,
    bow_pressure: AtomicU32,
    bow_velocity: AtomicU32,
    reed_air_pressure: AtomicU32,
    breath_noise_level: AtomicU32,
    body_size: AtomicU32,
    body_mix: AtomicU32,
    master_gain_db: AtomicU32,
    telemetry_gen: AtomicU64,
    tel_route: AtomicU32,
    tel_active_voices: AtomicU32,
    tel_peak_level: AtomicU32,
    tel_excitation_energy: AtomicU32,
    tel_stolen_voices: AtomicU64,
    tel_mode_energies: [AtomicU32; MODAL_MAX_MODES],
}

impl Default for PhysicalModelLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl PhysicalModelLockFreeBridge {
    #[must_use]
    pub fn new() -> Self {
        let patch = CorePhysicalModelPatch::default();
        let bridge = Self {
            param_gen: AtomicU64::new(0),
            applied_gen: AtomicU64::new(0),
            resonator_kind: AtomicU32::new(resonator_to_index(patch.resonator.kind)),
            exciter_kind: AtomicU32::new(exciter_to_index(patch.exciter.kind)),
            body_kind: AtomicU32::new(body_to_index(patch.body.kind)),
            stiffness_x: AtomicU32::new(patch.resonator.material.stiffness_x.to_bits()),
            damping_y: AtomicU32::new(patch.resonator.material.damping_y.to_bits()),
            inharmonicity: AtomicU32::new(patch.resonator.material.inharmonicity.to_bits()),
            decay_seconds: AtomicU32::new(patch.resonator.decay_seconds.to_bits()),
            high_freq_damping: AtomicU32::new(patch.resonator.high_freq_damping.to_bits()),
            dispersion_amount: AtomicU32::new(patch.resonator.dispersion_amount.to_bits()),
            excitation_position: AtomicU32::new(patch.exciter.excitation_position.to_bits()),
            pickup_left_pos: AtomicU32::new(patch.resonator.pickup_left_pos.to_bits()),
            pickup_right_pos: AtomicU32::new(patch.resonator.pickup_right_pos.to_bits()),
            stereo_width: AtomicU32::new(patch.resonator.stereo_width.to_bits()),
            mallet_hardness: AtomicU32::new(patch.exciter.mallet_hardness.to_bits()),
            pluck_stiffness: AtomicU32::new(patch.exciter.pluck_stiffness.to_bits()),
            bow_pressure: AtomicU32::new(patch.exciter.bow_pressure.to_bits()),
            bow_velocity: AtomicU32::new(patch.exciter.bow_velocity.to_bits()),
            reed_air_pressure: AtomicU32::new(patch.exciter.reed_air_pressure.to_bits()),
            breath_noise_level: AtomicU32::new(patch.exciter.breath_noise_level.to_bits()),
            body_size: AtomicU32::new(patch.body.size.to_bits()),
            body_mix: AtomicU32::new(patch.body.coupling_mix.to_bits()),
            master_gain_db: AtomicU32::new(patch.master_gain_db.to_bits()),
            telemetry_gen: AtomicU64::new(0),
            tel_route: AtomicU32::new(0),
            tel_active_voices: AtomicU32::new(0),
            tel_peak_level: AtomicU32::new(0.0_f32.to_bits()),
            tel_excitation_energy: AtomicU32::new(0.0_f32.to_bits()),
            tel_stolen_voices: AtomicU64::new(0),
            tel_mode_energies: std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
        };
        let _ = bridge.publish_patch(&patch);
        bridge
    }

    pub fn publish_patch(&self, patch: &CorePhysicalModelPatch) -> u64 {
        let clean = patch.sanitized();
        self.resonator_kind
            .store(resonator_to_index(clean.resonator.kind), Ordering::Relaxed);
        self.exciter_kind
            .store(exciter_to_index(clean.exciter.kind), Ordering::Relaxed);
        self.body_kind
            .store(body_to_index(clean.body.kind), Ordering::Relaxed);
        self.stiffness_x.store(
            clean.resonator.material.stiffness_x.to_bits(),
            Ordering::Relaxed,
        );
        self.damping_y.store(
            clean.resonator.material.damping_y.to_bits(),
            Ordering::Relaxed,
        );
        self.inharmonicity.store(
            clean.resonator.material.inharmonicity.to_bits(),
            Ordering::Relaxed,
        );
        self.decay_seconds
            .store(clean.resonator.decay_seconds.to_bits(), Ordering::Relaxed);
        self.high_freq_damping.store(
            clean.resonator.high_freq_damping.to_bits(),
            Ordering::Relaxed,
        );
        self.dispersion_amount.store(
            clean.resonator.dispersion_amount.to_bits(),
            Ordering::Relaxed,
        );
        self.excitation_position.store(
            clean.exciter.excitation_position.to_bits(),
            Ordering::Relaxed,
        );
        self.pickup_left_pos
            .store(clean.resonator.pickup_left_pos.to_bits(), Ordering::Relaxed);
        self.pickup_right_pos.store(
            clean.resonator.pickup_right_pos.to_bits(),
            Ordering::Relaxed,
        );
        self.stereo_width
            .store(clean.resonator.stereo_width.to_bits(), Ordering::Relaxed);
        self.mallet_hardness
            .store(clean.exciter.mallet_hardness.to_bits(), Ordering::Relaxed);
        self.pluck_stiffness
            .store(clean.exciter.pluck_stiffness.to_bits(), Ordering::Relaxed);
        self.bow_pressure
            .store(clean.exciter.bow_pressure.to_bits(), Ordering::Relaxed);
        self.bow_velocity
            .store(clean.exciter.bow_velocity.to_bits(), Ordering::Relaxed);
        self.reed_air_pressure
            .store(clean.exciter.reed_air_pressure.to_bits(), Ordering::Relaxed);
        self.breath_noise_level.store(
            clean.exciter.breath_noise_level.to_bits(),
            Ordering::Relaxed,
        );
        self.body_size
            .store(clean.body.size.to_bits(), Ordering::Relaxed);
        self.body_mix
            .store(clean.body.coupling_mix.to_bits(), Ordering::Relaxed);
        self.master_gain_db
            .store(clean.master_gain_db.to_bits(), Ordering::Relaxed);
        self.param_gen.fetch_add(1, Ordering::Release) + 1
    }

    pub fn apply_pending_params_rt(&self, processor: &mut PhysicalModelStudioProcessor) -> bool {
        let latest = self.param_gen.load(Ordering::Acquire);
        let applied = self.applied_gen.load(Ordering::Relaxed);
        if latest == applied {
            return false;
        }
        let _ = processor.set_enum_index_by_hash(
            HASH_RESONATOR_KIND,
            self.resonator_kind.load(Ordering::Relaxed) as u16,
        );
        let _ = processor.set_enum_index_by_hash(
            HASH_EXCITER_KIND,
            self.exciter_kind.load(Ordering::Relaxed) as u16,
        );
        let _ = processor.set_enum_index_by_hash(
            HASH_BODY_KIND,
            self.body_kind.load(Ordering::Relaxed) as u16,
        );
        let _ = processor.set_float_param_by_hash(
            HASH_STIFFNESS_X,
            f64::from(f32::from_bits(self.stiffness_x.load(Ordering::Relaxed))),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_DAMPING_Y,
            f64::from(f32::from_bits(self.damping_y.load(Ordering::Relaxed))),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_INHARM,
            f64::from(f32::from_bits(self.inharmonicity.load(Ordering::Relaxed))),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_DECAY_SECONDS,
            f64::from(f32::from_bits(self.decay_seconds.load(Ordering::Relaxed))),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_HIGH_FREQ_DAMPING,
            f64::from(f32::from_bits(
                self.high_freq_damping.load(Ordering::Relaxed),
            )),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_DISPERSION_AMOUNT,
            f64::from(f32::from_bits(
                self.dispersion_amount.load(Ordering::Relaxed),
            )),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_EXCITATION_POSITION,
            f64::from(f32::from_bits(
                self.excitation_position.load(Ordering::Relaxed),
            )),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_PICKUP_LEFT_POS,
            f64::from(f32::from_bits(self.pickup_left_pos.load(Ordering::Relaxed))),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_PICKUP_RIGHT_POS,
            f64::from(f32::from_bits(
                self.pickup_right_pos.load(Ordering::Relaxed),
            )),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_STEREO_WIDTH,
            f64::from(f32::from_bits(self.stereo_width.load(Ordering::Relaxed))),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_MALLET_HARDNESS,
            f64::from(f32::from_bits(self.mallet_hardness.load(Ordering::Relaxed))),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_PLUCK_STIFFNESS,
            f64::from(f32::from_bits(self.pluck_stiffness.load(Ordering::Relaxed))),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_BOW_PRESSURE,
            f64::from(f32::from_bits(self.bow_pressure.load(Ordering::Relaxed))),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_BOW_VELOCITY,
            f64::from(f32::from_bits(self.bow_velocity.load(Ordering::Relaxed))),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_REED_AIR_PRESSURE,
            f64::from(f32::from_bits(
                self.reed_air_pressure.load(Ordering::Relaxed),
            )),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_BREATH_NOISE_LEVEL,
            f64::from(f32::from_bits(
                self.breath_noise_level.load(Ordering::Relaxed),
            )),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_BODY_SIZE,
            f64::from(f32::from_bits(self.body_size.load(Ordering::Relaxed))),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_BODY_MIX,
            f64::from(f32::from_bits(self.body_mix.load(Ordering::Relaxed))),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_MASTER_GAIN_DB,
            f64::from(f32::from_bits(self.master_gain_db.load(Ordering::Relaxed))),
        );
        self.applied_gen.store(latest, Ordering::Release);
        true
    }

    pub fn push_dsp_telemetry_rt(&self, telemetry: &PhysicalModelStudioTelemetry) {
        let route_val = match telemetry.route {
            PhysicalModelEngineRoute::Waveguide => 0,
            PhysicalModelEngineRoute::Modal => 1,
        };
        self.tel_route.store(route_val, Ordering::Relaxed);
        self.tel_active_voices
            .store(telemetry.active_voices as u32, Ordering::Relaxed);
        self.tel_peak_level
            .store(telemetry.peak_level.to_bits(), Ordering::Relaxed);
        self.tel_excitation_energy
            .store(telemetry.excitation_energy.to_bits(), Ordering::Relaxed);
        self.tel_stolen_voices
            .store(telemetry.stolen_voices_total, Ordering::Relaxed);
        for (slot, &energy) in self
            .tel_mode_energies
            .iter()
            .zip(telemetry.mode_energies.iter())
        {
            slot.store(energy.to_bits(), Ordering::Relaxed);
        }
        self.telemetry_gen.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn telemetry_generation(&self) -> u64 {
        self.telemetry_gen.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn pull_ui_telemetry(&self) -> PhysicalModelStudioTelemetry {
        let _ = self.telemetry_gen.load(Ordering::Acquire);
        let route = if self.tel_route.load(Ordering::Relaxed) == 0 {
            PhysicalModelEngineRoute::Waveguide
        } else {
            PhysicalModelEngineRoute::Modal
        };
        let mut mode_energies = [0.0_f32; MODAL_MAX_MODES];
        for (dst, src) in mode_energies.iter_mut().zip(self.tel_mode_energies.iter()) {
            *dst = f32::from_bits(src.load(Ordering::Relaxed));
        }
        PhysicalModelStudioTelemetry {
            route,
            active_voices: self.tel_active_voices.load(Ordering::Relaxed) as usize,
            peak_level: f32::from_bits(self.tel_peak_level.load(Ordering::Relaxed)),
            excitation_energy: f32::from_bits(self.tel_excitation_energy.load(Ordering::Relaxed)),
            stolen_voices_total: self.tel_stolen_voices.load(Ordering::Relaxed),
            mode_energies,
        }
    }
}

pub fn sync_views_from_core_patch(
    core_patch: &CorePhysicalModelPatch,
    resonator: &mut PhysicalResonatorUiState,
    exciter: &mut PhysicalExciterPanelState,
) {
    let clean = core_patch.sanitized();
    resonator.geometry = core_resonator_to_ui_geometry(clean.resonator.kind);
    resonator.stiffness = clean.resonator.material.stiffness_x;
    resonator.damping = clean.resonator.material.damping_y;
    resonator.inharmonicity = clean.resonator.material.inharmonicity;
    resonator.exciter_position = clean.exciter.excitation_position;
    resonator.pickup_left = clean.resonator.pickup_left_pos;
    resonator.pickup_right = clean.resonator.pickup_right_pos;
    resonator.recompute_modal_ratios();
    resonator.recompute_modal_spectrum(0.88, false);

    exciter.selected_preset_id = clean.id.clone();
    exciter.patch.id = clean.id;
    exciter.patch.name_zh = clean.name_zh;
    exciter.patch.resonator_kind = core_resonator_to_exciter_ui(clean.resonator.kind);
    exciter.patch.exciter.kind = core_exciter_to_ui(clean.exciter.kind);
    exciter.patch.exciter.mallet_hardness = clean.exciter.mallet_hardness;
    exciter.patch.exciter.mallet_mass = clean.exciter.mallet_mass;
    exciter.patch.exciter.pluck_stiffness = clean.exciter.pluck_stiffness;
    exciter.patch.exciter.pluck_width = clean.exciter.pluck_width;
    exciter.patch.exciter.bow_pressure = clean.exciter.bow_pressure;
    exciter.patch.exciter.bow_velocity = clean.exciter.bow_velocity;
    exciter.patch.exciter.bow_rosin_friction = clean.exciter.bow_rosin_friction;
    exciter.patch.exciter.reed_air_pressure = clean.exciter.reed_air_pressure;
    exciter.patch.exciter.reed_stiffness = clean.exciter.reed_stiffness;
    exciter.patch.exciter.breath_noise_level = clean.exciter.breath_noise_level;
    exciter.patch.exciter.excitation_position = clean.exciter.excitation_position;
    exciter.patch.body.kind = core_body_to_ui(clean.body.kind);
    exciter.patch.body.size = clean.body.size;
    exciter.patch.body.damping = clean.body.damping;
    exciter.patch.body.coupling_mix = clean.body.coupling_mix;
    exciter.patch.body.low_cut_hz = clean.body.low_cut_hz;
    exciter.patch.body.resonance_q = clean.body.resonance_q;
    exciter.patch.high_freq_damping = clean.resonator.high_freq_damping;
    exciter.patch.dispersion_amount = clean.resonator.dispersion_amount;
    exciter.patch.decay_seconds = clean.resonator.decay_seconds;
    exciter.patch = exciter.patch.sanitized();
}

pub fn feed_telemetry_to_resonator_view(
    telemetry: &PhysicalModelStudioTelemetry,
    resonator: &mut PhysicalResonatorUiState,
) {
    let count = MODAL_PARTIAL_COUNT.min(MODAL_MAX_MODES);
    for idx in 0..count {
        let energy = telemetry.mode_energies[idx];
        let clamped = if energy.is_finite() {
            energy.clamp(0.0, 1.0)
        } else {
            0.0
        };
        resonator.modal_energies[idx] = clamped;
        if clamped > resonator.modal_peaks[idx] {
            resonator.modal_peaks[idx] = clamped;
        }
    }
    if telemetry.excitation_energy.is_finite() && telemetry.excitation_energy > 0.01 {
        resonator.excitation_phase =
            (resonator.excitation_phase + telemetry.excitation_energy * 0.12) % 1.0;
    }
}

pub fn load_factory_preset_bridged(
    project: &mut Project,
    track_key: &str,
    preset_id: &str,
    core_patch: &mut CorePhysicalModelPatch,
    resonator: &mut PhysicalResonatorUiState,
    exciter: &mut PhysicalExciterPanelState,
    bridge: &PhysicalModelLockFreeBridge,
) -> Result<CorePhysicalModelPatch, PhysicalModelError> {
    let loaded = apply_factory_preset_to_track(project, track_key, preset_id)?;
    *core_patch = loaded.clone();
    sync_views_from_core_patch(core_patch, resonator, exciter);
    let _ = bridge.publish_patch(core_patch);
    Ok(loaded)
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_resonator_action_bridged(
    project: &mut Project,
    track_key: &str,
    core_patch: &mut CorePhysicalModelPatch,
    resonator: &mut PhysicalResonatorUiState,
    exciter: &mut PhysicalExciterPanelState,
    bridge: &PhysicalModelLockFreeBridge,
    action: &PhysicalResonatorUiAction,
) -> Result<String, PhysicalModelError> {
    apply_resonator_action(resonator, action);
    core_patch.resonator.kind = ui_geometry_to_core_resonator(resonator.geometry);
    core_patch.resonator.material.stiffness_x = resonator.stiffness;
    core_patch.resonator.material.damping_y = resonator.damping;
    core_patch.resonator.material.inharmonicity = resonator.inharmonicity;
    core_patch.exciter.excitation_position = resonator.exciter_position;
    core_patch.resonator.pickup_left_pos = resonator.pickup_left;
    core_patch.resonator.pickup_right_pos = resonator.pickup_right;
    *core_patch = core_patch.sanitized();
    sync_views_from_core_patch(core_patch, resonator, exciter);
    let _ = bridge.publish_patch(core_patch);
    save_track_physical_patch(project, track_key, core_patch)
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_exciter_action_bridged(
    project: &mut Project,
    track_key: &str,
    core_patch: &mut CorePhysicalModelPatch,
    resonator: &mut PhysicalResonatorUiState,
    exciter: &mut PhysicalExciterPanelState,
    bridge: &PhysicalModelLockFreeBridge,
    action: &PhysicalExciterPanelAction,
) -> Result<String, PhysicalModelError> {
    if let PhysicalExciterPanelAction::LoadPreset(preset_id) = action {
        let _ = load_factory_preset_bridged(
            project, track_key, preset_id, core_patch, resonator, exciter, bridge,
        )?;
        return Ok(core_patch.canonical_hash_hex());
    }
    apply_physical_exciter_panel_action(exciter, action);
    core_patch.exciter.kind = ui_exciter_to_core(exciter.patch.exciter.kind);
    core_patch.exciter.mallet_hardness = exciter.patch.exciter.mallet_hardness;
    core_patch.exciter.mallet_mass = exciter.patch.exciter.mallet_mass;
    core_patch.exciter.pluck_stiffness = exciter.patch.exciter.pluck_stiffness;
    core_patch.exciter.pluck_width = exciter.patch.exciter.pluck_width;
    core_patch.exciter.bow_pressure = exciter.patch.exciter.bow_pressure;
    core_patch.exciter.bow_velocity = exciter.patch.exciter.bow_velocity;
    core_patch.exciter.bow_rosin_friction = exciter.patch.exciter.bow_rosin_friction;
    core_patch.exciter.reed_air_pressure = exciter.patch.exciter.reed_air_pressure;
    core_patch.exciter.reed_stiffness = exciter.patch.exciter.reed_stiffness;
    core_patch.exciter.breath_noise_level = exciter.patch.exciter.breath_noise_level;
    core_patch.exciter.excitation_position = exciter.patch.exciter.excitation_position;
    core_patch.body.kind = ui_body_to_core(exciter.patch.body.kind);
    core_patch.body.size = exciter.patch.body.size;
    core_patch.body.damping = exciter.patch.body.damping;
    core_patch.body.coupling_mix = exciter.patch.body.coupling_mix;
    core_patch.body.low_cut_hz = exciter.patch.body.low_cut_hz;
    core_patch.body.resonance_q = exciter.patch.body.resonance_q;
    core_patch.resonator.high_freq_damping = exciter.patch.high_freq_damping;
    core_patch.resonator.dispersion_amount = exciter.patch.dispersion_amount;
    core_patch.resonator.decay_seconds = exciter.patch.decay_seconds;
    *core_patch = core_patch.sanitized();
    sync_views_from_core_patch(core_patch, resonator, exciter);
    let _ = bridge.publish_patch(core_patch);
    save_track_physical_patch(project, track_key, core_patch)
}
