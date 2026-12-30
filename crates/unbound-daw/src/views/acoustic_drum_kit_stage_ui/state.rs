use crate::views::studio_theme::ssot::DawThemeId;

pub const DRUM_PIECE_COUNT: usize = 8;
pub const MIC_HANDLE_COUNT: usize = 4;
pub const MODAL_SPECTRUM_POINTS: usize = 64;
pub const ACDRUM_STAGE_TOTAL_BUDGET: usize = 1300;
pub const ACDRUM_STAGE_CANVAS_BUDGET: usize = 680;
pub const ACDRUM_MODAL_SPECTRUM_BUDGET: usize = 340;
pub const ACDRUM_BLEED_HEATMAP_BUDGET: usize = 280;

const STAGE_WIDTH_M: f32 = 2.4;
const STAGE_DEPTH_M: f32 = 1.8;
const SPEED_OF_SOUND_M_S: f32 = 343.0;

#[must_use]
pub const fn stage_ui_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut idx = 0usize;
    while idx < bytes.len() {
        hash ^= bytes[idx] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        idx += 1;
    }
    hash
}

pub const KEY_ACDRUM_STAGE_ROOT: u64 = stage_ui_key("acdrum.stage.root");
pub const KEY_ACDRUM_STAGE_CANVAS: u64 = stage_ui_key("acdrum.stage.canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DrumPieceKind {
    #[default]
    Kick,
    Snare,
    HiHat,
    HighTom,
    MidTom,
    FloorTom,
    Crash,
    Ride,
}

impl DrumPieceKind {
    pub const ALL: [Self; DRUM_PIECE_COUNT] = [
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
        match self {
            Self::Kick => 0,
            Self::Snare => 1,
            Self::HiHat => 2,
            Self::HighTom => 3,
            Self::MidTom => 4,
            Self::FloorTom => 5,
            Self::Crash => 6,
            Self::Ride => 7,
        }
    }

    #[must_use]
    pub const fn from_index(idx: usize) -> Self {
        match idx {
            0 => Self::Kick,
            1 => Self::Snare,
            2 => Self::HiHat,
            3 => Self::HighTom,
            4 => Self::MidTom,
            5 => Self::FloorTom,
            6 => Self::Crash,
            _ => Self::Ride,
        }
    }

    #[must_use]
    const fn head_height_m(self) -> f32 {
        match self {
            Self::Kick => 0.35,
            Self::Snare => 0.72,
            Self::HiHat => 0.92,
            Self::HighTom => 0.88,
            Self::MidTom => 0.86,
            Self::FloorTom => 0.62,
            Self::Crash => 1.25,
            Self::Ride => 1.15,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MicHandleKind {
    #[default]
    OverheadLeft,
    OverheadRight,
    RoomLeft,
    RoomRight,
}

impl MicHandleKind {
    pub const ALL: [Self; MIC_HANDLE_COUNT] = [
        Self::OverheadLeft,
        Self::OverheadRight,
        Self::RoomLeft,
        Self::RoomRight,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::OverheadLeft => 0,
            Self::OverheadRight => 1,
            Self::RoomLeft => 2,
            Self::RoomRight => 3,
        }
    }

    #[must_use]
    pub const fn is_overhead(self) -> bool {
        matches!(self, Self::OverheadLeft | Self::OverheadRight)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrumPieceViewData {
    pub kind: DrumPieceKind,
    pub pos_norm: [f32; 2],
    pub radius_norm: f32,
    pub hit_level: f32,
    pub ripple_phase: f32,
    pub fundamental_hz: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MicHandleViewData {
    pub kind: MicHandleKind,
    pub pos_norm: [f32; 2],
    pub height_m: f32,
    pub level: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcousticDrumStageViewState {
    pub theme_id: DawThemeId,
    pub selected_piece: DrumPieceKind,
    pub active_mic: Option<MicHandleKind>,
    pub pieces: [DrumPieceViewData; DRUM_PIECE_COUNT],
    pub mics: [MicHandleViewData; MIC_HANDLE_COUNT],
    pub modal_spectrum_db: [f32; MODAL_SPECTRUM_POINTS],
    pub modal_peak_bin: usize,
    pub strike_radius: f32,
    pub strike_angle_rad: f32,
    pub bleed_matrix: [[f32; DRUM_PIECE_COUNT]; DRUM_PIECE_COUNT],
    pub snare_sympathy: f32,
    pub master_peak_l: f32,
    pub master_peak_r: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AcousticDrumStageHit {
    DrumPiece(DrumPieceKind),
    MicHandle(MicHandleKind),
    StrikeTarget {
        strike_radius: f32,
        strike_angle_rad: f32,
    },
    BleedCell {
        source_piece: usize,
        target_bus: usize,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AcousticDrumStageAction {
    SelectPiece(DrumPieceKind),
    MoveMic {
        mic: MicHandleKind,
        pos_norm: [f32; 2],
    },
    SetStrikeTarget {
        strike_radius: f32,
        strike_angle_rad: f32,
    },
    SelectBleedCell {
        source_piece: usize,
        target_bus: usize,
    },
}

#[must_use]
fn clamp_finite(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

#[must_use]
const fn default_pieces() -> [DrumPieceViewData; DRUM_PIECE_COUNT] {
    [
        DrumPieceViewData {
            kind: DrumPieceKind::Kick,
            pos_norm: [0.50, 0.56],
            radius_norm: 0.105,
            hit_level: 0.18,
            ripple_phase: 0.20,
            fundamental_hz: 62.0,
        },
        DrumPieceViewData {
            kind: DrumPieceKind::Snare,
            pos_norm: [0.38, 0.72],
            radius_norm: 0.080,
            hit_level: 0.42,
            ripple_phase: 0.35,
            fundamental_hz: 185.0,
        },
        DrumPieceViewData {
            kind: DrumPieceKind::HiHat,
            pos_norm: [0.20, 0.64],
            radius_norm: 0.072,
            hit_level: 0.24,
            ripple_phase: 0.50,
            fundamental_hz: 620.0,
        },
        DrumPieceViewData {
            kind: DrumPieceKind::HighTom,
            pos_norm: [0.36, 0.42],
            radius_norm: 0.068,
            hit_level: 0.10,
            ripple_phase: 0.10,
            fundamental_hz: 142.0,
        },
        DrumPieceViewData {
            kind: DrumPieceKind::MidTom,
            pos_norm: [0.56, 0.36],
            radius_norm: 0.074,
            hit_level: 0.12,
            ripple_phase: 0.15,
            fundamental_hz: 112.0,
        },
        DrumPieceViewData {
            kind: DrumPieceKind::FloorTom,
            pos_norm: [0.68, 0.66],
            radius_norm: 0.086,
            hit_level: 0.15,
            ripple_phase: 0.25,
            fundamental_hz: 84.0,
        },
        DrumPieceViewData {
            kind: DrumPieceKind::Crash,
            pos_norm: [0.22, 0.28],
            radius_norm: 0.092,
            hit_level: 0.08,
            ripple_phase: 0.40,
            fundamental_hz: 480.0,
        },
        DrumPieceViewData {
            kind: DrumPieceKind::Ride,
            pos_norm: [0.78, 0.34],
            radius_norm: 0.098,
            hit_level: 0.22,
            ripple_phase: 0.55,
            fundamental_hz: 390.0,
        },
    ]
}

#[must_use]
const fn default_mics() -> [MicHandleViewData; MIC_HANDLE_COUNT] {
    [
        MicHandleViewData {
            kind: MicHandleKind::OverheadLeft,
            pos_norm: [0.34, 0.14],
            height_m: 1.85,
            level: 0.46,
        },
        MicHandleViewData {
            kind: MicHandleKind::OverheadRight,
            pos_norm: [0.66, 0.14],
            height_m: 1.85,
            level: 0.44,
        },
        MicHandleViewData {
            kind: MicHandleKind::RoomLeft,
            pos_norm: [0.10, 0.88],
            height_m: 1.45,
            level: 0.32,
        },
        MicHandleViewData {
            kind: MicHandleKind::RoomRight,
            pos_norm: [0.90, 0.88],
            height_m: 1.45,
            level: 0.30,
        },
    ]
}

#[must_use]
fn default_modal_spectrum() -> [f32; MODAL_SPECTRUM_POINTS] {
    let mut bins = [-72.0_f32; MODAL_SPECTRUM_POINTS];
    let mut idx = 0usize;
    while idx < MODAL_SPECTRUM_POINTS {
        let t = idx as f32 / (MODAL_SPECTRUM_POINTS - 1) as f32;
        let peak1 = (-((t - 0.14) * 14.0).powi(2)).exp() * 62.0;
        let peak2 = (-((t - 0.30) * 18.0).powi(2)).exp() * 48.0;
        let peak3 = (-((t - 0.52) * 22.0).powi(2)).exp() * 34.0;
        let peak4 = (-((t - 0.74) * 24.0).powi(2)).exp() * 20.0;
        bins[idx] = (-72.0 + peak1 + peak2 + peak3 + peak4).clamp(-80.0, 0.0);
        idx += 1;
    }
    bins
}

#[must_use]
fn default_bleed_matrix() -> [[f32; DRUM_PIECE_COUNT]; DRUM_PIECE_COUNT] {
    let mut matrix = [[0.0_f32; DRUM_PIECE_COUNT]; DRUM_PIECE_COUNT];
    let pieces = default_pieces();
    let mut src = 0usize;
    while src < DRUM_PIECE_COUNT {
        let mut dst = 0usize;
        while dst < DRUM_PIECE_COUNT {
            if src == dst {
                matrix[src][dst] = 1.0;
            } else {
                let dx = pieces[src].pos_norm[0] - pieces[dst].pos_norm[0];
                let dy = pieces[src].pos_norm[1] - pieces[dst].pos_norm[1];
                let dist = (dx * dx + dy * dy).sqrt().max(0.08);
                matrix[src][dst] = (0.12 / dist).clamp(0.04, 0.62);
            }
            dst += 1;
        }
        src += 1;
    }
    matrix
}

impl Default for AcousticDrumStageViewState {
    fn default() -> Self {
        Self {
            theme_id: DawThemeId::Dark,
            selected_piece: DrumPieceKind::Snare,
            active_mic: None,
            pieces: default_pieces(),
            mics: default_mics(),
            modal_spectrum_db: default_modal_spectrum(),
            modal_peak_bin: 9,
            strike_radius: 0.24,
            strike_angle_rad: 0.45,
            bleed_matrix: default_bleed_matrix(),
            snare_sympathy: 0.36,
            master_peak_l: 0.58,
            master_peak_r: 0.55,
        }
    }
}

impl AcousticDrumStageViewState {
    #[must_use]
    pub fn full_load_showcase() -> Self {
        let mut state = Self {
            selected_piece: DrumPieceKind::Snare,
            active_mic: Some(MicHandleKind::OverheadLeft),
            snare_sympathy: 0.78,
            master_peak_l: 0.84,
            master_peak_r: 0.81,
            strike_radius: 0.32,
            strike_angle_rad: 1.05,
            ..Self::default()
        };
        let levels = [0.92, 0.88, 0.74, 0.68, 0.72, 0.81, 0.85, 0.64];
        let phases = [0.22, 0.48, 0.65, 0.31, 0.54, 0.77, 0.42, 0.89];
        let mut idx = 0usize;
        while idx < DRUM_PIECE_COUNT {
            state.pieces[idx].hit_level = levels[idx];
            state.pieces[idx].ripple_phase = phases[idx];
            idx += 1;
        }
        state.mics[0].level = 0.86;
        state.mics[1].level = 0.82;
        state.mics[2].level = 0.69;
        state.mics[3].level = 0.65;
        state.snare_sympathy = 0.78;
        state.master_peak_l = 0.84;
        state.master_peak_r = 0.81;
        state.strike_radius = 0.32;
        state.strike_angle_rad = 1.05;
        state
    }

    #[must_use]
    pub fn sanitized(&self) -> Self {
        let mut out = *self;
        let defaults = default_pieces();
        let mut p = 0usize;
        while p < DRUM_PIECE_COUNT {
            out.pieces[p].pos_norm[0] = clamp_finite(
                out.pieces[p].pos_norm[0],
                0.14,
                0.86,
                defaults[p].pos_norm[0],
            );
            out.pieces[p].pos_norm[1] = clamp_finite(
                out.pieces[p].pos_norm[1],
                0.22,
                0.82,
                defaults[p].pos_norm[1],
            );
            out.pieces[p].radius_norm = clamp_finite(
                out.pieces[p].radius_norm,
                0.04,
                0.15,
                defaults[p].radius_norm,
            );
            out.pieces[p].hit_level = clamp_finite(out.pieces[p].hit_level, 0.0, 1.0, 0.0);
            out.pieces[p].ripple_phase = clamp_finite(out.pieces[p].ripple_phase, 0.0, 1.0, 0.0);
            out.pieces[p].fundamental_hz = clamp_finite(
                out.pieces[p].fundamental_hz,
                20.0,
                4000.0,
                defaults[p].fundamental_hz,
            );
            p += 1;
        }
        let default_m = default_mics();
        let mut m = 0usize;
        while m < MIC_HANDLE_COUNT {
            out.mics[m].pos_norm[0] = clamp_finite(
                out.mics[m].pos_norm[0],
                0.05,
                0.95,
                default_m[m].pos_norm[0],
            );
            out.mics[m].pos_norm[1] = clamp_finite(
                out.mics[m].pos_norm[1],
                0.06,
                0.94,
                default_m[m].pos_norm[1],
            );
            out.mics[m].height_m =
                clamp_finite(out.mics[m].height_m, 0.5, 4.0, default_m[m].height_m);
            out.mics[m].level = clamp_finite(out.mics[m].level, 0.0, 1.0, 0.0);
            m += 1;
        }
        let mut b = 0usize;
        while b < MODAL_SPECTRUM_POINTS {
            out.modal_spectrum_db[b] = clamp_finite(out.modal_spectrum_db[b], -80.0, 0.0, -80.0);
            b += 1;
        }
        out.modal_peak_bin = out.modal_peak_bin.min(MODAL_SPECTRUM_POINTS - 1);
        out.strike_radius = clamp_finite(out.strike_radius, 0.0, 1.0, 0.25);
        out.strike_angle_rad = clamp_finite(
            out.strike_angle_rad,
            -std::f32::consts::PI,
            std::f32::consts::PI,
            0.0,
        );
        let mut r = 0usize;
        while r < DRUM_PIECE_COUNT {
            let mut c = 0usize;
            while c < DRUM_PIECE_COUNT {
                out.bleed_matrix[r][c] = clamp_finite(out.bleed_matrix[r][c], 0.0, 1.0, 0.0);
                c += 1;
            }
            r += 1;
        }
        out.snare_sympathy = clamp_finite(out.snare_sympathy, 0.0, 1.0, 0.0);
        out.master_peak_l = clamp_finite(out.master_peak_l, 0.0, 1.0, 0.0);
        out.master_peak_r = clamp_finite(out.master_peak_r, 0.0, 1.0, 0.0);
        out
    }

    #[must_use]
    pub fn delay_ms_for_mic(&self, piece: DrumPieceKind, mic: MicHandleKind) -> f32 {
        let p = &self.pieces[piece.index()];
        let m = &self.mics[mic.index()];
        let dx = (p.pos_norm[0] - m.pos_norm[0]) * STAGE_WIDTH_M;
        let dy = (p.pos_norm[1] - m.pos_norm[1]) * STAGE_DEPTH_M;
        let dz = m.height_m - piece.head_height_m();
        let dist_m = (dx * dx + dy * dy + dz * dz).sqrt();
        let ms = (dist_m / SPEED_OF_SOUND_M_S) * 1000.0;
        clamp_finite(ms, 0.0, 100.0, 0.0)
    }
}

pub fn apply_stage_action(state: &mut AcousticDrumStageViewState, action: AcousticDrumStageAction) {
    match action {
        AcousticDrumStageAction::SelectPiece(piece) => {
            state.selected_piece = piece;
        }
        AcousticDrumStageAction::MoveMic { mic, pos_norm } => {
            let idx = mic.index();
            state.active_mic = Some(mic);
            state.mics[idx].pos_norm[0] =
                clamp_finite(pos_norm[0], 0.05, 0.95, state.mics[idx].pos_norm[0]);
            state.mics[idx].pos_norm[1] =
                clamp_finite(pos_norm[1], 0.06, 0.94, state.mics[idx].pos_norm[1]);
        }
        AcousticDrumStageAction::SetStrikeTarget {
            strike_radius,
            strike_angle_rad,
        } => {
            state.strike_radius = clamp_finite(strike_radius, 0.0, 1.0, state.strike_radius);
            state.strike_angle_rad = clamp_finite(
                strike_angle_rad,
                -std::f32::consts::PI,
                std::f32::consts::PI,
                state.strike_angle_rad,
            );
        }
        AcousticDrumStageAction::SelectBleedCell {
            source_piece,
            target_bus: _,
        } => {
            state.selected_piece = DrumPieceKind::from_index(source_piece);
        }
    }
}
