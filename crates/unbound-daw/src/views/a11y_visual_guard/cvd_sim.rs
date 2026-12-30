use serde::{Deserialize, Serialize};

use crate::views::a11y_visual_guard::copy::{
    COPY_CVD_DEUTERANOPIA, COPY_CVD_NORMAL, COPY_CVD_PROTANOPIA, COPY_CVD_SHORT_DEUTERANOPIA,
    COPY_CVD_SHORT_NORMAL, COPY_CVD_SHORT_PROTANOPIA, COPY_CVD_SHORT_TRITANOPIA,
    COPY_CVD_TRITANOPIA,
};
use crate::views::studio_theme::contrast::srgb_channel_to_linear;
use crate::views::studio_theme::palette::Rgba8;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum CvdSimulationMode {
    #[default]
    Normal,
    Deuteranopia,
    Protanopia,
    Tritanopia,
}

impl CvdSimulationMode {
    pub const ALL: [Self; 4] = [
        Self::Normal,
        Self::Deuteranopia,
        Self::Protanopia,
        Self::Tritanopia,
    ];

    pub const CVD_ONLY: [Self; 3] = [Self::Deuteranopia, Self::Protanopia, Self::Tritanopia];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Normal => 0,
            Self::Deuteranopia => 1,
            Self::Protanopia => 2,
            Self::Tritanopia => 3,
        }
    }

    #[must_use]
    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Normal),
            1 => Some(Self::Deuteranopia),
            2 => Some(Self::Protanopia),
            3 => Some(Self::Tritanopia),
            _ => None,
        }
    }

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Normal => Self::Deuteranopia,
            Self::Deuteranopia => Self::Protanopia,
            Self::Protanopia => Self::Tritanopia,
            Self::Tritanopia => Self::Normal,
        }
    }

    #[must_use]
    pub const fn previous(self) -> Self {
        match self {
            Self::Normal => Self::Tritanopia,
            Self::Deuteranopia => Self::Normal,
            Self::Protanopia => Self::Deuteranopia,
            Self::Tritanopia => Self::Protanopia,
        }
    }

    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Normal => COPY_CVD_NORMAL,
            Self::Deuteranopia => COPY_CVD_DEUTERANOPIA,
            Self::Protanopia => COPY_CVD_PROTANOPIA,
            Self::Tritanopia => COPY_CVD_TRITANOPIA,
        }
    }

    #[must_use]
    pub const fn short_name(self) -> &'static str {
        match self {
            Self::Normal => COPY_CVD_SHORT_NORMAL,
            Self::Deuteranopia => COPY_CVD_SHORT_DEUTERANOPIA,
            Self::Protanopia => COPY_CVD_SHORT_PROTANOPIA,
            Self::Tritanopia => COPY_CVD_SHORT_TRITANOPIA,
        }
    }
}

const IDENTITY_MATRIX: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

const MACHADO_DEUTERANOPIA_100: [[f64; 3]; 3] = [
    [0.367_322, 0.860_646, -0.227_968],
    [0.280_085, 0.672_501, 0.047_413],
    [-0.011_820, 0.042_940, 0.968_881],
];

const MACHADO_PROTANOPIA_100: [[f64; 3]; 3] = [
    [0.152_286, 1.052_583, -0.204_868],
    [0.114_503, 0.786_281, 0.099_216],
    [-0.003_882, -0.048_116, 1.051_998],
];

const MACHADO_TRITANOPIA_100: [[f64; 3]; 3] = [
    [1.255_528, -0.076_749, -0.178_779],
    [-0.078_411, 0.930_809, 0.147_602],
    [0.004_733, 0.691_367, 0.303_900],
];

#[must_use]
pub const fn machado_matrix(mode: CvdSimulationMode) -> [[f64; 3]; 3] {
    match mode {
        CvdSimulationMode::Normal => IDENTITY_MATRIX,
        CvdSimulationMode::Deuteranopia => MACHADO_DEUTERANOPIA_100,
        CvdSimulationMode::Protanopia => MACHADO_PROTANOPIA_100,
        CvdSimulationMode::Tritanopia => MACHADO_TRITANOPIA_100,
    }
}

#[must_use]
pub fn linear_to_srgb_channel(linear: f64) -> u8 {
    let clamped = linear.clamp(0.0, 1.0);
    let encoded = if clamped <= 0.003_130_8 {
        clamped * 12.92
    } else {
        1.055 * clamped.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round().clamp(0.0, 255.0) as u8
}

#[must_use]
pub fn simulate_cvd_with_severity(color: Rgba8, mode: CvdSimulationMode, severity: f64) -> Rgba8 {
    let s = severity.clamp(0.0, 1.0);
    if matches!(mode, CvdSimulationMode::Normal) || s <= 0.0 {
        return color;
    }
    let m = machado_matrix(mode);
    let inv = 1.0 - s;
    let r = srgb_channel_to_linear(color.r);
    let g = srgb_channel_to_linear(color.g);
    let b = srgb_channel_to_linear(color.b);

    let sr = (inv + s * m[0][0]) * r + (s * m[0][1]) * g + (s * m[0][2]) * b;
    let sg = (s * m[1][0]) * r + (inv + s * m[1][1]) * g + (s * m[1][2]) * b;
    let sb = (s * m[2][0]) * r + (s * m[2][1]) * g + (inv + s * m[2][2]) * b;

    Rgba8::new(
        linear_to_srgb_channel(sr),
        linear_to_srgb_channel(sg),
        linear_to_srgb_channel(sb),
        color.a,
    )
}

#[must_use]
pub fn simulate_cvd(color: Rgba8, mode: CvdSimulationMode) -> Rgba8 {
    simulate_cvd_with_severity(color, mode, 1.0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CieLab {
    pub l: f64,
    pub a: f64,
    pub b: f64,
}

fn lab_f(t: f64) -> f64 {
    const DELTA: f64 = 6.0 / 29.0;
    const DELTA_CUBED: f64 = DELTA * DELTA * DELTA;
    const FACTOR: f64 = 1.0 / (3.0 * DELTA * DELTA);
    const OFFSET: f64 = 4.0 / 29.0;
    if t > DELTA_CUBED {
        t.cbrt()
    } else {
        FACTOR * t + OFFSET
    }
}

#[must_use]
pub fn rgba_to_cielab(color: Rgba8) -> CieLab {
    let r = srgb_channel_to_linear(color.r);
    let g = srgb_channel_to_linear(color.g);
    let b = srgb_channel_to_linear(color.b);

    let x = 0.412_456_4 * r + 0.357_576_1 * g + 0.180_437_5 * b;
    let y = 0.212_672_9 * r + 0.715_152_2 * g + 0.072_175_0 * b;
    let z = 0.019_333_9 * r + 0.119_192_0 * g + 0.950_304_1 * b;

    const D65_X: f64 = 0.950_47;
    const D65_Y: f64 = 1.000_00;
    const D65_Z: f64 = 1.088_83;

    let fx = lab_f(x / D65_X);
    let fy = lab_f(y / D65_Y);
    let fz = lab_f(z / D65_Z);

    CieLab {
        l: 116.0 * fy - 16.0,
        a: 500.0 * (fx - fy),
        b: 200.0 * (fy - fz),
    }
}

#[must_use]
pub fn delta_e_cie76(first: Rgba8, second: Rgba8) -> f64 {
    let lab_a = rgba_to_cielab(first);
    let lab_b = rgba_to_cielab(second);
    let dl = lab_a.l - lab_b.l;
    let da = lab_a.a - lab_b.a;
    let db = lab_a.b - lab_b.b;
    (dl * dl + da * da + db * db).sqrt()
}

#[must_use]
pub fn delta_e_under_cvd(first: Rgba8, second: Rgba8, mode: CvdSimulationMode) -> f64 {
    let sim_a = simulate_cvd(first, mode);
    let sim_b = simulate_cvd(second, mode);
    delta_e_cie76(sim_a, sim_b)
}
