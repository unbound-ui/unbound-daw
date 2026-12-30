use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::physical_exciter_panel_ui::copy::{
    COPY_PRESET_CELLO, COPY_PRESET_ERHU, COPY_PRESET_GLASS_HARP, COPY_PRESET_GUZHENG,
    COPY_PRESET_KALIMBA, COPY_PRESET_MARIMBA, COPY_PRESET_PIPA, COPY_PRESET_STEEL_GUITAR,
    COPY_PRESET_TIMPANI, COPY_PRESET_TUBULAR_BELLS, COPY_PRESET_VIBRAPHONE, COPY_PRESET_XIAO_FLUTE,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub type Draw2dContext = Vec<Draw2dCommand>;

pub const MAX_PHYSICAL_EXCITER_PRIMITIVES: usize = 1000;
pub const MAX_PHYSICAL_RESONATOR_BUDGET_PRIMITIVES: usize = 1350;
pub const MAX_COMBINED_PHYSICAL_STUDIO_PRIMITIVES: usize = 2350;
pub const AREA_EXCITER_MAX_PRIMITIVES: usize = 360;
pub const AREA_BODY_MACRO_MAX_PRIMITIVES: usize = 300;
pub const AREA_PRESET_BROWSER_MAX_PRIMITIVES: usize = 340;
pub const FACTORY_PRESET_COUNT: usize = 12;

fn sanitize_unit(v: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        fallback.clamp(0.0, 1.0)
    }
}

fn sanitize_range(v: f32, min_v: f32, max_v: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v.clamp(min_v, max_v)
    } else {
        fallback.clamp(min_v, max_v)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExciterKind {
    Mallet,
    Pluck,
    Bow,
    BlownReed,
}

impl ExciterKind {
    pub const ALL: [Self; 4] = [Self::Mallet, Self::Pluck, Self::Bow, Self::BlownReed];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResonatorKind {
    WaveguideString,
    ModalBar,
    CircularMembrane,
    CylindricalTube,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AcousticBodyKind {
    None,
    WoodChamber,
    SpruceSoundboard,
    BronzeShell,
    KettleCavity,
    GlassVessel,
    BambooBore,
}

impl AcousticBodyKind {
    pub const ALL: [Self; 7] = [
        Self::None,
        Self::WoodChamber,
        Self::SpruceSoundboard,
        Self::BronzeShell,
        Self::KettleCavity,
        Self::GlassVessel,
        Self::BambooBore,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PhysicalPresetCategoryFilter {
    All,
    Plucked,
    Bowed,
    Percussion,
    Wind,
}

impl PhysicalPresetCategoryFilter {
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::Plucked,
        Self::Bowed,
        Self::Percussion,
        Self::Wind,
    ];

    pub const SPECIFIC: [Self; 4] = [Self::Plucked, Self::Bowed, Self::Percussion, Self::Wind];

    #[must_use]
    pub const fn matches(self, category: Self) -> bool {
        matches!(self, Self::All)
            || matches!(
                (self, category),
                (Self::Plucked, Self::Plucked)
                    | (Self::Bowed, Self::Bowed)
                    | (Self::Percussion, Self::Percussion)
                    | (Self::Wind, Self::Wind)
            )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExciterParams {
    pub kind: ExciterKind,
    pub mallet_hardness: f32,
    pub mallet_mass: f32,
    pub mallet_force: f32,
    pub pluck_stiffness: f32,
    pub pluck_width: f32,
    pub bow_pressure: f32,
    pub bow_velocity: f32,
    pub bow_rosin_friction: f32,
    pub reed_air_pressure: f32,
    pub reed_stiffness: f32,
    pub breath_noise_level: f32,
    pub excitation_position: f32,
}

impl ExciterParams {
    #[must_use]
    pub fn sanitized(&self) -> Self {
        Self {
            kind: self.kind,
            mallet_hardness: sanitize_unit(self.mallet_hardness, 0.55),
            mallet_mass: sanitize_unit(self.mallet_mass, 0.48),
            mallet_force: sanitize_unit(self.mallet_force, 0.78),
            pluck_stiffness: sanitize_unit(self.pluck_stiffness, 0.68),
            pluck_width: sanitize_unit(self.pluck_width, 0.34),
            bow_pressure: sanitize_unit(self.bow_pressure, 0.62),
            bow_velocity: sanitize_unit(self.bow_velocity, 0.54),
            bow_rosin_friction: sanitize_unit(self.bow_rosin_friction, 0.72),
            reed_air_pressure: sanitize_unit(self.reed_air_pressure, 0.64),
            reed_stiffness: sanitize_unit(self.reed_stiffness, 0.46),
            breath_noise_level: sanitize_unit(self.breath_noise_level, 0.28),
            excitation_position: sanitize_range(self.excitation_position, 0.05, 0.95, 0.24),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodyResponseParams {
    pub kind: AcousticBodyKind,
    pub size: f32,
    pub damping: f32,
    pub coupling_mix: f32,
    pub low_cut_hz: f32,
    pub resonance_q: f32,
}

impl BodyResponseParams {
    #[must_use]
    pub fn sanitized(&self) -> Self {
        Self {
            kind: self.kind,
            size: sanitize_unit(self.size, 0.55),
            damping: sanitize_unit(self.damping, 0.38),
            coupling_mix: sanitize_unit(self.coupling_mix, 0.62),
            low_cut_hz: sanitize_range(self.low_cut_hz, 20.0, 500.0, 55.0),
            resonance_q: sanitize_range(self.resonance_q, 0.5, 16.0, 3.2),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhysicalModelPatch {
    pub id: String,
    pub name_zh: String,
    pub category: PhysicalPresetCategoryFilter,
    pub exciter: ExciterParams,
    pub resonator_kind: ResonatorKind,
    pub body: BodyResponseParams,
    pub high_freq_damping: f32,
    pub dispersion_amount: f32,
    pub decay_seconds: f32,
    pub default_audition_pitch: u8,
}

impl PhysicalModelPatch {
    #[must_use]
    pub fn sanitized(&self) -> Self {
        Self {
            id: self.id.clone(),
            name_zh: self.name_zh.clone(),
            category: self.category,
            exciter: self.exciter.sanitized(),
            resonator_kind: self.resonator_kind,
            body: self.body.sanitized(),
            high_freq_damping: sanitize_unit(self.high_freq_damping, 0.35),
            dispersion_amount: sanitize_unit(self.dispersion_amount, 0.25),
            decay_seconds: sanitize_range(self.decay_seconds, 0.1, 16.0, 2.8),
            default_audition_pitch: self.default_audition_pitch.clamp(24, 96),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhysicalExciterPanelState {
    pub patch: PhysicalModelPatch,
    pub presets: Vec<PhysicalModelPatch>,
    pub selected_preset_id: String,
    pub category_filter: PhysicalPresetCategoryFilter,
    pub preview_active: bool,
    pub last_audition_pitch: u8,
    pub last_audition_velocity: f32,
    pub audition_trigger_count: u32,
    pub theme: DawThemeId,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PhysicalExciterPanelAction {
    SelectExciterKind(ExciterKind),
    UpdateExciterParams(ExciterParams),
    SelectBodyKind(AcousticBodyKind),
    UpdateBodyParams(BodyResponseParams),
    SetBodySize(f32),
    SetHighFreqDamping(f32),
    SetDispersion(f32),
    SetBodyMix(f32),
    SetDecaySeconds(f32),
    SetCategoryFilter(PhysicalPresetCategoryFilter),
    LoadPreset(String),
    TriggerAuditionNote { midi_pitch: u8, velocity: f32 },
    StopAudition,
    SetTheme(DawThemeId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PhysicalExciterPanelRenderStats {
    pub header_primitives: usize,
    pub exciter_area_primitives: usize,
    pub body_macro_area_primitives: usize,
    pub preset_browser_area_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhysicalExciterPanelLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub exciter_rect: Rect,
    pub body_macro_rect: Rect,
    pub preset_browser_rect: Rect,
}

impl PhysicalExciterPanelLayout {
    #[must_use]
    pub fn compute(rect: Rect) -> Self {
        let pad = 14.0;
        let gap = 12.0;
        let header_h = 54.0;
        let inner_x = rect.origin.x + pad;
        let inner_y = rect.origin.y + pad;
        let inner_w = (rect.size.x - pad * 2.0).max(600.0);
        let inner_h = (rect.size.y - pad * 2.0).max(440.0);

        let header_rect = Rect::new(inner_x, inner_y, inner_w, header_h);
        let body_y = inner_y + header_h + gap;
        let body_h = (inner_h - header_h - gap).max(360.0);

        let left_w = ((inner_w - gap) * 0.54).floor();
        let right_w = (inner_w - gap - left_w).max(260.0);

        let exciter_h = ((body_h - gap) * 0.53).floor();
        let body_macro_h = (body_h - gap - exciter_h).max(160.0);

        let exciter_rect = Rect::new(inner_x, body_y, left_w, exciter_h);
        let body_macro_rect = Rect::new(inner_x, body_y + exciter_h + gap, left_w, body_macro_h);
        let preset_browser_rect = Rect::new(inner_x + left_w + gap, body_y, right_w, body_h);

        Self {
            root_rect: rect,
            header_rect,
            exciter_rect,
            body_macro_rect,
            preset_browser_rect,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn make_preset(
    id: &str,
    name_zh: &str,
    category: PhysicalPresetCategoryFilter,
    exciter: ExciterParams,
    resonator_kind: ResonatorKind,
    body: BodyResponseParams,
    high_freq_damping: f32,
    dispersion_amount: f32,
    decay_seconds: f32,
    default_audition_pitch: u8,
) -> PhysicalModelPatch {
    PhysicalModelPatch {
        id: String::from(id),
        name_zh: String::from(name_zh),
        category,
        exciter,
        resonator_kind,
        body,
        high_freq_damping,
        dispersion_amount,
        decay_seconds,
        default_audition_pitch,
    }
    .sanitized()
}

fn default_exciter(kind: ExciterKind, excitation_position: f32) -> ExciterParams {
    ExciterParams {
        kind,
        mallet_hardness: 0.56,
        mallet_mass: 0.48,
        mallet_force: 0.78,
        pluck_stiffness: 0.68,
        pluck_width: 0.32,
        bow_pressure: 0.60,
        bow_velocity: 0.54,
        bow_rosin_friction: 0.72,
        reed_air_pressure: 0.66,
        reed_stiffness: 0.44,
        breath_noise_level: 0.28,
        excitation_position,
    }
}

#[must_use]
pub fn factory_physical_presets() -> Vec<PhysicalModelPatch> {
    vec![
        make_preset(
            "guzheng_pluck",
            COPY_PRESET_GUZHENG,
            PhysicalPresetCategoryFilter::Plucked,
            ExciterParams {
                pluck_stiffness: 0.76,
                pluck_width: 0.28,
                ..default_exciter(ExciterKind::Pluck, 0.22)
            },
            ResonatorKind::WaveguideString,
            BodyResponseParams {
                kind: AcousticBodyKind::SpruceSoundboard,
                size: 0.74,
                damping: 0.32,
                coupling_mix: 0.68,
                low_cut_hz: 65.0,
                resonance_q: 3.4,
            },
            0.28,
            0.34,
            4.2,
            62,
        ),
        make_preset(
            "erhu_bow",
            COPY_PRESET_ERHU,
            PhysicalPresetCategoryFilter::Bowed,
            ExciterParams {
                bow_pressure: 0.68,
                bow_velocity: 0.58,
                bow_rosin_friction: 0.82,
                ..default_exciter(ExciterKind::Bow, 0.16)
            },
            ResonatorKind::WaveguideString,
            BodyResponseParams {
                kind: AcousticBodyKind::WoodChamber,
                size: 0.42,
                damping: 0.48,
                coupling_mix: 0.76,
                low_cut_hz: 110.0,
                resonance_q: 4.5,
            },
            0.44,
            0.18,
            2.6,
            69,
        ),
        make_preset(
            "marimba_wood",
            COPY_PRESET_MARIMBA,
            PhysicalPresetCategoryFilter::Percussion,
            ExciterParams {
                mallet_hardness: 0.38,
                mallet_mass: 0.56,
                mallet_force: 0.74,
                ..default_exciter(ExciterKind::Mallet, 0.48)
            },
            ResonatorKind::ModalBar,
            BodyResponseParams {
                kind: AcousticBodyKind::WoodChamber,
                size: 0.62,
                damping: 0.42,
                coupling_mix: 0.64,
                low_cut_hz: 55.0,
                resonance_q: 3.8,
            },
            0.52,
            0.12,
            1.8,
            60,
        ),
        make_preset(
            "vibraphone_steel",
            COPY_PRESET_VIBRAPHONE,
            PhysicalPresetCategoryFilter::Percussion,
            ExciterParams {
                mallet_hardness: 0.64,
                mallet_mass: 0.52,
                mallet_force: 0.72,
                ..default_exciter(ExciterKind::Mallet, 0.44)
            },
            ResonatorKind::ModalBar,
            BodyResponseParams {
                kind: AcousticBodyKind::BronzeShell,
                size: 0.66,
                damping: 0.22,
                coupling_mix: 0.70,
                low_cut_hz: 70.0,
                resonance_q: 6.2,
            },
            0.20,
            0.22,
            6.5,
            64,
        ),
        make_preset(
            "timpani_membrane",
            COPY_PRESET_TIMPANI,
            PhysicalPresetCategoryFilter::Percussion,
            ExciterParams {
                mallet_hardness: 0.34,
                mallet_mass: 0.84,
                mallet_force: 0.86,
                ..default_exciter(ExciterKind::Mallet, 0.26)
            },
            ResonatorKind::CircularMembrane,
            BodyResponseParams {
                kind: AcousticBodyKind::KettleCavity,
                size: 0.88,
                damping: 0.36,
                coupling_mix: 0.82,
                low_cut_hz: 32.0,
                resonance_q: 5.0,
            },
            0.58,
            0.28,
            3.4,
            45,
        ),
        make_preset(
            "xiao_flute_tube",
            COPY_PRESET_XIAO_FLUTE,
            PhysicalPresetCategoryFilter::Wind,
            ExciterParams {
                reed_air_pressure: 0.64,
                reed_stiffness: 0.42,
                breath_noise_level: 0.34,
                ..default_exciter(ExciterKind::BlownReed, 0.12)
            },
            ResonatorKind::CylindricalTube,
            BodyResponseParams {
                kind: AcousticBodyKind::BambooBore,
                size: 0.58,
                damping: 0.30,
                coupling_mix: 0.72,
                low_cut_hz: 120.0,
                resonance_q: 4.8,
            },
            0.36,
            0.14,
            2.2,
            74,
        ),
        make_preset(
            "steel_acoustic_guitar",
            COPY_PRESET_STEEL_GUITAR,
            PhysicalPresetCategoryFilter::Plucked,
            ExciterParams {
                pluck_stiffness: 0.72,
                pluck_width: 0.30,
                ..default_exciter(ExciterKind::Pluck, 0.20)
            },
            ResonatorKind::WaveguideString,
            BodyResponseParams {
                kind: AcousticBodyKind::SpruceSoundboard,
                size: 0.68,
                damping: 0.34,
                coupling_mix: 0.72,
                low_cut_hz: 75.0,
                resonance_q: 3.6,
            },
            0.32,
            0.26,
            3.6,
            57,
        ),
        make_preset(
            "glass_harp",
            COPY_PRESET_GLASS_HARP,
            PhysicalPresetCategoryFilter::Bowed,
            ExciterParams {
                bow_pressure: 0.46,
                bow_velocity: 0.66,
                bow_rosin_friction: 0.52,
                ..default_exciter(ExciterKind::Bow, 0.32)
            },
            ResonatorKind::ModalBar,
            BodyResponseParams {
                kind: AcousticBodyKind::GlassVessel,
                size: 0.54,
                damping: 0.14,
                coupling_mix: 0.78,
                low_cut_hz: 140.0,
                resonance_q: 8.4,
            },
            0.16,
            0.42,
            5.8,
            76,
        ),
        make_preset(
            "pipa_tremolo",
            COPY_PRESET_PIPA,
            PhysicalPresetCategoryFilter::Plucked,
            ExciterParams {
                pluck_stiffness: 0.88,
                pluck_width: 0.18,
                ..default_exciter(ExciterKind::Pluck, 0.14)
            },
            ResonatorKind::WaveguideString,
            BodyResponseParams {
                kind: AcousticBodyKind::WoodChamber,
                size: 0.48,
                damping: 0.44,
                coupling_mix: 0.66,
                low_cut_hz: 95.0,
                resonance_q: 4.1,
            },
            0.38,
            0.30,
            2.1,
            64,
        ),
        make_preset(
            "cello_legato",
            COPY_PRESET_CELLO,
            PhysicalPresetCategoryFilter::Bowed,
            ExciterParams {
                bow_pressure: 0.74,
                bow_velocity: 0.50,
                bow_rosin_friction: 0.78,
                ..default_exciter(ExciterKind::Bow, 0.18)
            },
            ResonatorKind::WaveguideString,
            BodyResponseParams {
                kind: AcousticBodyKind::SpruceSoundboard,
                size: 0.82,
                damping: 0.38,
                coupling_mix: 0.80,
                low_cut_hz: 48.0,
                resonance_q: 3.9,
            },
            0.40,
            0.20,
            3.8,
            48,
        ),
        make_preset(
            "tubular_bells",
            COPY_PRESET_TUBULAR_BELLS,
            PhysicalPresetCategoryFilter::Percussion,
            ExciterParams {
                mallet_hardness: 0.86,
                mallet_mass: 0.74,
                mallet_force: 0.82,
                ..default_exciter(ExciterKind::Mallet, 0.16)
            },
            ResonatorKind::CylindricalTube,
            BodyResponseParams {
                kind: AcousticBodyKind::BronzeShell,
                size: 0.90,
                damping: 0.16,
                coupling_mix: 0.74,
                low_cut_hz: 60.0,
                resonance_q: 7.5,
            },
            0.18,
            0.62,
            9.2,
            60,
        ),
        make_preset(
            "kalimba_tine",
            COPY_PRESET_KALIMBA,
            PhysicalPresetCategoryFilter::Plucked,
            ExciterParams {
                pluck_stiffness: 0.80,
                pluck_width: 0.22,
                ..default_exciter(ExciterKind::Pluck, 0.28)
            },
            ResonatorKind::ModalBar,
            BodyResponseParams {
                kind: AcousticBodyKind::WoodChamber,
                size: 0.36,
                damping: 0.40,
                coupling_mix: 0.62,
                low_cut_hz: 120.0,
                resonance_q: 4.4,
            },
            0.30,
            0.36,
            2.4,
            72,
        ),
    ]
}

impl PhysicalExciterPanelState {
    #[must_use]
    pub fn demo_full_load(theme: DawThemeId) -> Self {
        let presets = factory_physical_presets();
        let initial_patch = presets.first().cloned().unwrap_or_else(|| {
            make_preset(
                "guzheng_pluck",
                COPY_PRESET_GUZHENG,
                PhysicalPresetCategoryFilter::Plucked,
                default_exciter(ExciterKind::Pluck, 0.22),
                ResonatorKind::WaveguideString,
                BodyResponseParams {
                    kind: AcousticBodyKind::SpruceSoundboard,
                    size: 0.74,
                    damping: 0.32,
                    coupling_mix: 0.68,
                    low_cut_hz: 65.0,
                    resonance_q: 3.4,
                },
                0.28,
                0.34,
                4.2,
                62,
            )
        });
        let selected_preset_id = initial_patch.id.clone();
        let last_audition_pitch = initial_patch.default_audition_pitch;
        Self {
            patch: initial_patch,
            presets,
            selected_preset_id,
            category_filter: PhysicalPresetCategoryFilter::All,
            preview_active: false,
            last_audition_pitch,
            last_audition_velocity: 0.82,
            audition_trigger_count: 1,
            theme,
        }
    }

    #[must_use]
    pub fn demo_bowed_audition(theme: DawThemeId) -> Self {
        let mut state = Self::demo_full_load(theme);
        apply_physical_exciter_panel_action(
            &mut state,
            &PhysicalExciterPanelAction::LoadPreset(String::from("erhu_bow")),
        );
        apply_physical_exciter_panel_action(
            &mut state,
            &PhysicalExciterPanelAction::TriggerAuditionNote {
                midi_pitch: 69,
                velocity: 0.86,
            },
        );
        state
    }

    #[must_use]
    pub fn filtered_presets(&self) -> Vec<&PhysicalModelPatch> {
        self.presets
            .iter()
            .filter(|preset| self.category_filter.matches(preset.category))
            .collect()
    }
}

pub fn apply_physical_exciter_panel_action(
    state: &mut PhysicalExciterPanelState,
    action: &PhysicalExciterPanelAction,
) {
    match action {
        PhysicalExciterPanelAction::SelectExciterKind(kind) => {
            state.patch.exciter.kind = *kind;
            state.patch.exciter = state.patch.exciter.sanitized();
        }
        PhysicalExciterPanelAction::UpdateExciterParams(params) => {
            state.patch.exciter = params.sanitized();
        }
        PhysicalExciterPanelAction::SelectBodyKind(kind) => {
            state.patch.body.kind = *kind;
            state.patch.body = state.patch.body.sanitized();
        }
        PhysicalExciterPanelAction::UpdateBodyParams(params) => {
            state.patch.body = params.sanitized();
        }
        PhysicalExciterPanelAction::SetBodySize(size) => {
            state.patch.body.size = sanitize_unit(*size, state.patch.body.size);
        }
        PhysicalExciterPanelAction::SetHighFreqDamping(damping) => {
            state.patch.high_freq_damping = sanitize_unit(*damping, state.patch.high_freq_damping);
        }
        PhysicalExciterPanelAction::SetDispersion(dispersion) => {
            state.patch.dispersion_amount =
                sanitize_unit(*dispersion, state.patch.dispersion_amount);
        }
        PhysicalExciterPanelAction::SetBodyMix(mix) => {
            state.patch.body.coupling_mix = sanitize_unit(*mix, state.patch.body.coupling_mix);
        }
        PhysicalExciterPanelAction::SetDecaySeconds(seconds) => {
            state.patch.decay_seconds =
                sanitize_range(*seconds, 0.1, 16.0, state.patch.decay_seconds);
        }
        PhysicalExciterPanelAction::SetCategoryFilter(filter) => {
            state.category_filter = *filter;
        }
        PhysicalExciterPanelAction::LoadPreset(preset_id) => {
            if let Some(found) = state.presets.iter().find(|p| p.id == *preset_id).cloned() {
                state.selected_preset_id = found.id.clone();
                state.last_audition_pitch = found.default_audition_pitch;
                state.patch = found.sanitized();
            }
        }
        PhysicalExciterPanelAction::TriggerAuditionNote {
            midi_pitch,
            velocity,
        } => {
            state.preview_active = true;
            state.last_audition_pitch = (*midi_pitch).clamp(24, 96);
            state.last_audition_velocity = sanitize_unit(*velocity, 0.8);
            state.audition_trigger_count = state.audition_trigger_count.saturating_add(1);
        }
        PhysicalExciterPanelAction::StopAudition => {
            state.preview_active = false;
        }
        PhysicalExciterPanelAction::SetTheme(theme) => {
            state.theme = *theme;
        }
    }
}
