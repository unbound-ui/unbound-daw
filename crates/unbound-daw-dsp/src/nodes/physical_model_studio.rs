use unbound_daw_core::physical_model_patch::{
    AcousticBodyKind, ExciterKind, PhysicalModelPatch, ResonatorKind,
};

use crate::modal_resonator_dsp::{
    ExcitationKind, MODAL_MAX_MODES, ModalControlSnapshot, ModalGeometry, ModalResonatorEngine,
    ModalResonatorPatch,
};
use crate::numeric_stability::sanitize_and_flush_f32;
use crate::waveguide_string_dsp::{
    WaveguideBodyPreset, WaveguideControlSnapshot, WaveguideExciterKind, WaveguidePatchDto,
    WaveguideSynthEngine,
};
use crate::{BLOCK_FRAMES, RenderSeed};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PhysicalModelEngineRoute {
    #[default]
    Waveguide,
    Modal,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhysicalModelStudioTelemetry {
    pub route: PhysicalModelEngineRoute,
    pub active_voices: usize,
    pub peak_level: f32,
    pub excitation_energy: f32,
    pub stolen_voices_total: u64,
    pub mode_energies: [f32; MODAL_MAX_MODES],
}

impl Default for PhysicalModelStudioTelemetry {
    fn default() -> Self {
        Self {
            route: PhysicalModelEngineRoute::Waveguide,
            active_voices: 0,
            peak_level: 0.0,
            excitation_energy: 0.0,
            stolen_voices_total: 0,
            mode_energies: [0.0; MODAL_MAX_MODES],
        }
    }
}

#[inline]
#[must_use]
pub const fn route_for_topology(
    resonator_kind: ResonatorKind,
    exciter_kind: ExciterKind,
) -> PhysicalModelEngineRoute {
    match (resonator_kind, exciter_kind) {
        (ResonatorKind::WaveguideString, _) => PhysicalModelEngineRoute::Waveguide,
        (ResonatorKind::CylindricalTube, ExciterKind::BlownReed) => {
            PhysicalModelEngineRoute::Waveguide
        }
        (ResonatorKind::ModalBar, _)
        | (ResonatorKind::CircularMembrane, _)
        | (ResonatorKind::CylindricalTube, _) => PhysicalModelEngineRoute::Modal,
    }
}

#[inline]
#[must_use]
pub fn route_for_patch(patch: &PhysicalModelPatch) -> PhysicalModelEngineRoute {
    route_for_topology(patch.resonator.kind, patch.exciter.kind)
}

#[inline]
fn db_to_linear_clamped(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.85;
    }
    let clamped = db.clamp(-48.0, 12.0);
    10.0_f32.powf(clamped / 20.0).clamp(0.0, 2.0)
}

#[inline]
fn map_body_preset(kind: AcousticBodyKind) -> WaveguideBodyPreset {
    match kind {
        AcousticBodyKind::None => WaveguideBodyPreset::Bypass,
        AcousticBodyKind::SpruceSoundboard => WaveguideBodyPreset::SpruceTop,
        AcousticBodyKind::BambooBore => WaveguideBodyPreset::BambooTube,
        AcousticBodyKind::WoodChamber
        | AcousticBodyKind::BronzeShell
        | AcousticBodyKind::KettleCavity
        | AcousticBodyKind::GlassVessel => WaveguideBodyPreset::AcousticWood,
    }
}

#[inline]
fn map_waveguide_exciter(kind: ExciterKind) -> WaveguideExciterKind {
    match kind {
        ExciterKind::Mallet | ExciterKind::Pluck => WaveguideExciterKind::Pluck,
        ExciterKind::Bow => WaveguideExciterKind::Bow,
        ExciterKind::BlownReed => WaveguideExciterKind::BlownReed,
    }
}

#[inline]
fn map_modal_geometry(kind: ResonatorKind) -> ModalGeometry {
    match kind {
        ResonatorKind::WaveguideString | ResonatorKind::ModalBar => ModalGeometry::ModalBar,
        ResonatorKind::CircularMembrane => ModalGeometry::CircularMembrane,
        ResonatorKind::CylindricalTube => ModalGeometry::CylindricalTube,
    }
}

#[inline]
fn map_modal_exciter(kind: ExciterKind) -> ExcitationKind {
    match kind {
        ExciterKind::Pluck => ExcitationKind::Pluck,
        ExciterKind::Mallet | ExciterKind::Bow | ExciterKind::BlownReed => ExcitationKind::Mallet,
    }
}

#[must_use]
pub fn core_patch_to_waveguide_dto(patch: &PhysicalModelPatch) -> WaveguidePatchDto {
    let exciter_hardness = match patch.exciter.kind {
        ExciterKind::Mallet => patch.exciter.mallet_hardness,
        ExciterKind::Pluck => patch.exciter.pluck_stiffness,
        ExciterKind::Bow => patch.exciter.bow_rosin_friction,
        ExciterKind::BlownReed => patch.exciter.reed_stiffness,
    };
    let pickup_center = ((patch.resonator.pickup_left_pos + patch.resonator.pickup_right_pos)
        * 0.5)
        .clamp(0.05, 0.95);
    let body_size = (0.5 + patch.body.size.clamp(0.0, 1.0)).clamp(0.5, 1.5);
    WaveguidePatchDto {
        exciter: map_waveguide_exciter(patch.exciter.kind),
        body_preset: map_body_preset(patch.body.kind),
        damping: patch.resonator.material.damping_y.clamp(0.0, 1.0),
        brightness: (1.0 - patch.resonator.high_freq_damping.clamp(0.0, 1.0)).clamp(0.0, 1.0),
        dispersion: (patch.resonator.dispersion_amount.clamp(0.0, 1.0) * 0.72).clamp(0.0, 0.72),
        decay_secs: patch.resonator.decay_seconds.clamp(0.1, 15.0),
        release_secs: (patch.resonator.decay_seconds * 0.18).clamp(0.05, 3.5),
        exciter_position: patch.exciter.excitation_position.clamp(0.05, 0.95),
        exciter_hardness: exciter_hardness.clamp(0.0, 1.0),
        bow_pressure: patch.exciter.bow_pressure.clamp(0.0, 1.0),
        bow_velocity: patch.exciter.bow_velocity.clamp(0.0, 1.0),
        breath_pressure: patch.exciter.reed_air_pressure.clamp(0.0, 1.0),
        breath_noise: patch.exciter.breath_noise_level.clamp(0.0, 1.0),
        pickup_position: pickup_center,
        stereo_width: patch.resonator.stereo_width.clamp(0.0, 1.0),
        body_mix: patch.body.coupling_mix.clamp(0.0, 1.0),
        body_size,
        master_gain: db_to_linear_clamped(patch.master_gain_db),
    }
    .sanitized()
}

#[must_use]
pub fn core_patch_to_modal_patch(patch: &PhysicalModelPatch) -> ModalResonatorPatch {
    let marimba_tuning = if patch.resonator.kind == ResonatorKind::ModalBar
        && patch.body.kind == AcousticBodyKind::WoodChamber
    {
        (1.0 - patch.resonator.material.stiffness_x.clamp(0.0, 1.0)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let hardness = match patch.exciter.kind {
        ExciterKind::Mallet => patch.exciter.mallet_hardness,
        ExciterKind::Pluck => patch.exciter.pluck_stiffness,
        ExciterKind::Bow => patch.exciter.bow_pressure,
        ExciterKind::BlownReed => patch.exciter.reed_stiffness,
    };
    ModalResonatorPatch {
        geometry: map_modal_geometry(patch.resonator.kind),
        excitation_kind: map_modal_exciter(patch.exciter.kind),
        marimba_tuning,
        stiffness_x: patch.resonator.material.stiffness_x.clamp(0.0, 1.0),
        damping_y: patch.resonator.material.damping_y.clamp(0.0, 1.0),
        inharmonicity: patch.resonator.material.inharmonicity.clamp(0.0, 1.0),
        strike_pos: patch.exciter.excitation_position.clamp(0.05, 0.95),
        pickup_left: patch.resonator.pickup_left_pos.clamp(0.05, 0.95),
        pickup_right: patch.resonator.pickup_right_pos.clamp(0.05, 0.95),
        mallet_hardness: hardness.clamp(0.0, 1.0),
        release_damping: patch.resonator.high_freq_damping.clamp(0.0, 1.0),
        master_gain: db_to_linear_clamped(patch.master_gain_db),
    }
}

#[derive(Debug, Clone)]
pub struct PhysicalModelStudioProcessor {
    resonator_kind: ResonatorKind,
    exciter_kind: ExciterKind,
    route: PhysicalModelEngineRoute,
    waveguide_dto: WaveguidePatchDto,
    modal_patch: ModalResonatorPatch,
    waveguide: Box<WaveguideSynthEngine>,
    modal: Box<ModalResonatorEngine>,
    last_telemetry: PhysicalModelStudioTelemetry,
}

impl PhysicalModelStudioProcessor {
    #[must_use]
    pub fn new(sample_rate_hz: f64, seed: RenderSeed) -> Self {
        let sr = if sample_rate_hz.is_finite() {
            sample_rate_hz.clamp(8_000.0, 384_000.0) as f32
        } else {
            48_000.0
        };
        let default_patch = PhysicalModelPatch::default();
        let mut proc = Self {
            resonator_kind: default_patch.resonator.kind,
            exciter_kind: default_patch.exciter.kind,
            route: route_for_patch(&default_patch),
            waveguide_dto: core_patch_to_waveguide_dto(&default_patch),
            modal_patch: core_patch_to_modal_patch(&default_patch),
            waveguide: Box::new(WaveguideSynthEngine::new(sr, seed)),
            modal: Box::new(ModalResonatorEngine::new(sr, seed)),
            last_telemetry: PhysicalModelStudioTelemetry::default(),
        };
        proc.apply_core_patch(&default_patch);
        proc
    }

    #[must_use]
    pub fn from_core_patch(
        sample_rate_hz: f64,
        seed: RenderSeed,
        patch: &PhysicalModelPatch,
    ) -> Self {
        let mut proc = Self::new(sample_rate_hz, seed);
        proc.apply_core_patch(patch);
        proc
    }

    pub fn apply_core_patch(&mut self, patch: &PhysicalModelPatch) {
        self.resonator_kind = patch.resonator.kind;
        self.exciter_kind = patch.exciter.kind;
        self.route = route_for_patch(patch);
        self.waveguide_dto = core_patch_to_waveguide_dto(patch);
        self.modal_patch = core_patch_to_modal_patch(patch);
        self.waveguide.apply_patch(self.waveguide_dto);
        self.modal.apply_patch(self.modal_patch);
        self.last_telemetry.route = self.route;
    }

    #[must_use]
    pub const fn route(&self) -> PhysicalModelEngineRoute {
        self.route
    }

    #[must_use]
    pub fn active_voice_count(&self) -> usize {
        self.last_telemetry.active_voices
    }

    #[must_use]
    pub const fn last_telemetry(&self) -> PhysicalModelStudioTelemetry {
        self.last_telemetry
    }

    pub fn reset(&mut self) {
        self.waveguide.reset();
        self.modal.reset();
        self.last_telemetry = PhysicalModelStudioTelemetry {
            route: self.route,
            ..PhysicalModelStudioTelemetry::default()
        };
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) {
        let sr = if sample_rate_hz.is_finite() {
            sample_rate_hz.clamp(8_000.0, 384_000.0) as f32
        } else {
            48_000.0
        };
        self.waveguide.set_sample_rate(sr);
        self.modal.set_sample_rate(sr);
    }

    pub fn note_on(&mut self, pitch: u8, velocity: u8) {
        let vel = (f32::from(velocity) / 127.0).clamp(0.01, 1.0);
        match self.route {
            PhysicalModelEngineRoute::Waveguide => {
                self.waveguide.note_on(pitch, vel);
            }
            PhysicalModelEngineRoute::Modal => {
                self.modal.note_on(pitch, vel);
            }
        }
    }

    pub fn note_off(&mut self, pitch: u8) {
        match self.route {
            PhysicalModelEngineRoute::Waveguide => {
                self.waveguide.note_off(pitch);
            }
            PhysicalModelEngineRoute::Modal => {
                self.modal.note_off(pitch);
            }
        }
    }

    pub fn all_notes_off(&mut self) {
        for note in 0..=127u8 {
            self.waveguide.note_off(note);
            self.modal.note_off(note);
        }
    }

    pub fn set_note_expression(
        &mut self,
        pitch: u8,
        pressure: f32,
        timbre: f32,
        pitch_bend_semitones: f32,
    ) {
        if self.route == PhysicalModelEngineRoute::Waveguide {
            self.waveguide
                .set_note_expression(pitch, pressure, timbre, pitch_bend_semitones);
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let v = value as f32;
        match param_hash {
            HASH_RESONATOR_KIND => {
                self.resonator_kind = resonator_from_index(value.round().clamp(0.0, 3.0) as u16);
                self.route = route_for_topology(self.resonator_kind, self.exciter_kind);
                self.modal_patch.geometry = map_modal_geometry(self.resonator_kind);
                self.modal.apply_patch(self.modal_patch);
                self.last_telemetry.route = self.route;
                true
            }
            HASH_EXCITER_KIND => {
                self.exciter_kind = exciter_from_index(value.round().clamp(0.0, 3.0) as u16);
                self.route = route_for_topology(self.resonator_kind, self.exciter_kind);
                self.waveguide_dto.exciter = map_waveguide_exciter(self.exciter_kind);
                self.modal_patch.excitation_kind = map_modal_exciter(self.exciter_kind);
                self.waveguide.apply_patch(self.waveguide_dto);
                self.modal.apply_patch(self.modal_patch);
                self.last_telemetry.route = self.route;
                true
            }
            HASH_BODY_KIND => {
                let kind = body_from_index(value.round().clamp(0.0, 6.0) as u16);
                self.waveguide_dto.body_preset = map_body_preset(kind);
                self.waveguide.apply_patch(self.waveguide_dto);
                true
            }
            HASH_STIFFNESS_X => {
                let clamped = v.clamp(0.0, 1.0);
                self.modal_patch.stiffness_x = clamped;
                self.waveguide_dto.brightness = clamped;
                self.sync_controls_rt();
                true
            }
            HASH_DAMPING_Y => {
                let clamped = v.clamp(0.0, 1.0);
                self.modal_patch.damping_y = clamped;
                self.waveguide_dto.damping = clamped;
                self.sync_controls_rt();
                true
            }
            HASH_INHARM => {
                let clamped = v.clamp(0.0, 1.0);
                self.modal_patch.inharmonicity = clamped;
                self.waveguide_dto.dispersion = (clamped * 0.72).clamp(0.0, 0.72);
                self.sync_controls_rt();
                true
            }
            HASH_DECAY_SECONDS => {
                self.waveguide_dto.decay_secs = v.clamp(0.1, 15.0);
                self.waveguide.apply_patch(self.waveguide_dto);
                true
            }
            HASH_HIGH_FREQ_DAMPING => {
                let clamped = v.clamp(0.0, 1.0);
                self.waveguide_dto.brightness = (1.0 - clamped).clamp(0.0, 1.0);
                self.modal_patch.release_damping = clamped;
                self.sync_controls_rt();
                true
            }
            HASH_DISPERSION_AMOUNT => {
                let clamped = v.clamp(0.0, 1.0);
                self.waveguide_dto.dispersion = (clamped * 0.72).clamp(0.0, 0.72);
                self.modal_patch.inharmonicity = clamped;
                self.sync_controls_rt();
                true
            }
            HASH_EXCITATION_POSITION => {
                let clamped = v.clamp(0.05, 0.95);
                self.waveguide_dto.exciter_position = clamped;
                self.modal_patch.strike_pos = clamped;
                self.sync_controls_rt();
                true
            }
            HASH_PICKUP_LEFT_POS => {
                let clamped = v.clamp(0.05, 0.95);
                self.modal_patch.pickup_left = clamped;
                self.waveguide_dto.pickup_position =
                    ((clamped + self.modal_patch.pickup_right) * 0.5).clamp(0.05, 0.95);
                self.sync_controls_rt();
                true
            }
            HASH_PICKUP_RIGHT_POS => {
                let clamped = v.clamp(0.05, 0.95);
                self.modal_patch.pickup_right = clamped;
                self.waveguide_dto.pickup_position =
                    ((self.modal_patch.pickup_left + clamped) * 0.5).clamp(0.05, 0.95);
                self.sync_controls_rt();
                true
            }
            HASH_STEREO_WIDTH => {
                self.waveguide_dto.stereo_width = v.clamp(0.0, 1.0);
                self.sync_controls_rt();
                true
            }
            HASH_MALLET_HARDNESS | HASH_PLUCK_STIFFNESS => {
                let clamped = v.clamp(0.0, 1.0);
                self.waveguide_dto.exciter_hardness = clamped;
                self.modal_patch.mallet_hardness = clamped;
                self.sync_controls_rt();
                true
            }
            HASH_BOW_PRESSURE => {
                self.waveguide_dto.bow_pressure = v.clamp(0.0, 1.0);
                self.sync_controls_rt();
                true
            }
            HASH_BOW_VELOCITY => {
                self.waveguide_dto.bow_velocity = v.clamp(0.0, 1.0);
                self.sync_controls_rt();
                true
            }
            HASH_REED_AIR_PRESSURE => {
                self.waveguide_dto.breath_pressure = v.clamp(0.0, 1.0);
                self.sync_controls_rt();
                true
            }
            HASH_BREATH_NOISE_LEVEL => {
                self.waveguide_dto.breath_noise = v.clamp(0.0, 1.0);
                self.sync_controls_rt();
                true
            }
            HASH_BODY_SIZE => {
                self.waveguide_dto.body_size = (0.5 + v.clamp(0.0, 1.0)).clamp(0.5, 1.5);
                self.sync_controls_rt();
                true
            }
            HASH_BODY_MIX => {
                self.waveguide_dto.body_mix = v.clamp(0.0, 1.0);
                self.sync_controls_rt();
                true
            }
            HASH_MASTER_GAIN_DB => {
                let linear = db_to_linear_clamped(v);
                self.waveguide_dto.master_gain = linear;
                self.modal_patch.master_gain = linear;
                self.sync_controls_rt();
                true
            }
            _ => false,
        }
    }

    pub fn set_enum_index_by_hash(&mut self, param_hash: u64, index: u16) -> bool {
        self.set_float_param_by_hash(param_hash, f64::from(index))
    }

    fn sync_controls_rt(&mut self) {
        self.waveguide
            .set_controls(WaveguideControlSnapshot::from_patch(&self.waveguide_dto));
        self.modal.set_controls(ModalControlSnapshot {
            stiffness_x: self.modal_patch.stiffness_x,
            damping_y: self.modal_patch.damping_y,
            inharmonicity: self.modal_patch.inharmonicity,
            strike_pos: self.modal_patch.strike_pos,
            pickup_left: self.modal_patch.pickup_left,
            pickup_right: self.modal_patch.pickup_right,
            mallet_hardness: self.modal_patch.mallet_hardness,
        });
    }

    pub fn process_block_f32(
        &mut self,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> PhysicalModelStudioTelemetry {
        let len = out_l.len().min(out_r.len());
        if len == 0 {
            return self.last_telemetry;
        }
        let slice_l = &mut out_l[..len];
        let slice_r = &mut out_r[..len];
        match self.route {
            PhysicalModelEngineRoute::Waveguide => {
                let tel = self.waveguide.process_block(slice_l, slice_r);
                let mut energies = [0.0_f32; MODAL_MAX_MODES];
                let base = tel.peak_level.clamp(0.0, 1.0);
                let brightness = self.waveguide_dto.brightness.clamp(0.05, 1.0);
                for (idx, slot) in energies.iter_mut().enumerate() {
                    let harmonic = (idx + 1) as f32;
                    let rolloff = 1.0 / (1.0 + (harmonic - 1.0) * (1.15 - brightness * 0.85));
                    *slot = sanitize_and_flush_f32((base * rolloff).clamp(0.0, 1.0));
                }
                self.last_telemetry = PhysicalModelStudioTelemetry {
                    route: PhysicalModelEngineRoute::Waveguide,
                    active_voices: tel.active_voices,
                    peak_level: sanitize_and_flush_f32(tel.peak_level),
                    excitation_energy: sanitize_and_flush_f32(tel.excitation_energy),
                    stolen_voices_total: tel.stolen_voices_total,
                    mode_energies: energies,
                };
            }
            PhysicalModelEngineRoute::Modal => {
                let tel = self.modal.process_block(slice_l, slice_r);
                self.last_telemetry = PhysicalModelStudioTelemetry {
                    route: PhysicalModelEngineRoute::Modal,
                    active_voices: tel.active_voices,
                    peak_level: sanitize_and_flush_f32(tel.peak_level),
                    excitation_energy: sanitize_and_flush_f32(tel.peak_level),
                    stolen_voices_total: 0,
                    mode_energies: tel.mode_energies,
                };
            }
        }
        self.last_telemetry
    }

    pub fn process_range(
        &mut self,
        out_l: &mut [f64; BLOCK_FRAMES],
        out_r: &mut [f64; BLOCK_FRAMES],
        range: std::ops::Range<usize>,
    ) {
        let start = range.start.min(BLOCK_FRAMES);
        let end = range.end.min(BLOCK_FRAMES);
        if start >= end {
            return;
        }
        let mut buf_l = [0.0_f32; BLOCK_FRAMES];
        let mut buf_r = [0.0_f32; BLOCK_FRAMES];
        let len = end - start;
        let _ = self.process_block_f32(&mut buf_l[..len], &mut buf_r[..len]);
        for i in 0..len {
            out_l[start + i] = f64::from(sanitize_and_flush_f32(buf_l[i]));
            out_r[start + i] = f64::from(sanitize_and_flush_f32(buf_r[i]));
        }
    }
}

fn resonator_from_index(index: u16) -> ResonatorKind {
    match index {
        0 => ResonatorKind::WaveguideString,
        1 => ResonatorKind::ModalBar,
        2 => ResonatorKind::CircularMembrane,
        _ => ResonatorKind::CylindricalTube,
    }
}

fn exciter_from_index(index: u16) -> ExciterKind {
    match index {
        0 => ExciterKind::Mallet,
        1 => ExciterKind::Pluck,
        2 => ExciterKind::Bow,
        _ => ExciterKind::BlownReed,
    }
}

fn body_from_index(index: u16) -> AcousticBodyKind {
    match index {
        0 => AcousticBodyKind::None,
        1 => AcousticBodyKind::WoodChamber,
        2 => AcousticBodyKind::SpruceSoundboard,
        3 => AcousticBodyKind::BronzeShell,
        4 => AcousticBodyKind::KettleCavity,
        5 => AcousticBodyKind::GlassVessel,
        _ => AcousticBodyKind::BambooBore,
    }
}
