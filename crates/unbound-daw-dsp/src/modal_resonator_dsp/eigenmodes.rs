use serde::{Deserialize, Serialize};

pub const MODAL_MAX_MODES: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ModalGeometry {
    #[default]
    ModalBar,
    ChladniPlate,
    CircularMembrane,
    CylindricalTube,
}

pub const MODAL_BAR_RATIOS: [f32; MODAL_MAX_MODES] = [
    1.000_000_f32,
    2.756_539_f32,
    5.403_918_f32,
    8.932_95_f32,
    13.344_287_f32,
    18.637_888_f32,
    24.813_756_f32,
    31.871_891_f32,
    39.812_293_f32,
    48.634_96_f32,
    58.339_898_f32,
    68.927_1_f32,
    80.396_57_f32,
    92.748_31_f32,
    105.982_31_f32,
    120.098_58_f32,
    135.097_12_f32,
    150.977_92_f32,
    167.741_f32,
    185.386_32_f32,
    203.913_94_f32,
    223.323_8_f32,
    243.615_94_f32,
    264.790_34_f32,
    286.847_02_f32,
    309.785_95_f32,
    333.607_18_f32,
    358.310_64_f32,
    383.896_36_f32,
    410.364_38_f32,
    437.714_66_f32,
    465.947_2_f32,
];

pub const MARIMBA_TUNED_RATIOS: [f32; MODAL_MAX_MODES] = [
    1.0_f32, 4.0_f32, 10.0_f32, 16.0_f32, 23.0_f32, 31.0_f32, 40.0_f32, 50.0_f32, 61.0_f32,
    73.0_f32, 86.0_f32, 100.0_f32, 115.0_f32, 131.0_f32, 148.0_f32, 166.0_f32, 185.0_f32,
    205.0_f32, 226.0_f32, 248.0_f32, 271.0_f32, 295.0_f32, 320.0_f32, 346.0_f32, 373.0_f32,
    401.0_f32, 430.0_f32, 460.0_f32, 491.0_f32, 523.0_f32, 556.0_f32, 590.0_f32,
];

pub const CHLADNI_PLATE_MODES: [(f32, u8, u8); MODAL_MAX_MODES] = [
    (1.000_000_f32, 1, 1),
    (2.395_349_f32, 2, 1),
    (2.604_651_f32, 1, 2),
    (4.000_000_f32, 2, 2),
    (4.720_93_f32, 3, 1),
    (5.279_07_f32, 1, 3),
    (6.325_581_f32, 3, 2),
    (6.674_419_f32, 2, 3),
    (7.976_744_f32, 4, 1),
    (9.000_000_f32, 3, 3),
    (9.023_256_f32, 1, 4),
    (9.581_395_f32, 4, 2),
    (10.418_605_f32, 2, 4),
    (12.162_791_f32, 5, 1),
    (12.255_814_f32, 4, 3),
    (12.744_186_f32, 3, 4),
    (13.767_442_f32, 5, 2),
    (13.837_209_f32, 1, 5),
    (15.232_558_f32, 2, 5),
    (16.000_000_f32, 4, 4),
    (16.441_86_f32, 5, 3),
    (17.279_07_f32, 6, 1),
    (17.558_14_f32, 3, 5),
    (18.883_72_f32, 6, 2),
    (19.720_93_f32, 1, 6),
    (20.186_047_f32, 5, 4),
    (20.813_953_f32, 4, 5),
    (21.116_28_f32, 2, 6),
    (21.558_14_f32, 6, 3),
    (23.325_58_f32, 7, 1),
    (23.441_86_f32, 3, 6),
    (24.930_233_f32, 7, 2),
];

pub const CIRCULAR_MEMBRANE_MODES: [(f32, f32, u8, u8); MODAL_MAX_MODES] = [
    (1.000_000_f32, 2.404_826_f32, 0, 1),
    (1.593_341_f32, 3.831_706_f32, 1, 1),
    (2.135_549_f32, 5.135_622_f32, 2, 1),
    (2.295_417_f32, 5.520_078_f32, 0, 2),
    (2.653_066_f32, 6.380_162_f32, 3, 1),
    (2.917_295_f32, 7.015_587_f32, 1, 2),
    (3.155_465_f32, 7.588_342_f32, 4, 1),
    (3.500_147_f32, 8.417_244_f32, 2, 2),
    (3.598_485_f32, 8.653_728_f32, 0, 3),
    (3.647_451_f32, 8.771_484_f32, 5, 1),
    (4.058_932_f32, 9.761_023_f32, 3, 2),
    (4.131_738_f32, 9.936_11_f32, 6, 1),
    (4.230_439_f32, 10.173_468_f32, 1, 3),
    (4.601_045_f32, 11.064_709_f32, 4, 2),
    (4.610_052_f32, 11.086_37_f32, 7, 1),
    (4.831_885_f32, 11.619_841_f32, 2, 3),
    (4.903_281_f32, 11.791_534_f32, 0, 4),
    (5.083_567_f32, 12.225_092_f32, 8, 1),
    (5.130_769_f32, 12.338_604_f32, 5, 2),
    (5.412_118_f32, 13.015_201_f32, 3, 3),
    (5.540_399_f32, 13.323_692_f32, 1, 4),
    (5.553_126_f32, 13.354_3_f32, 9, 1),
    (5.650_842_f32, 13.589_29_f32, 6, 2),
    (5.976_54_f32, 14.372_537_f32, 4, 3),
    (6.019_356_f32, 14.475_501_f32, 10, 1),
    (6.152_609_f32, 14.795_952_f32, 2, 4),
    (6.163_137_f32, 14.821_269_f32, 7, 2),
    (6.208_732_f32, 14.930_918_f32, 0, 5),
    (6.482_735_f32, 15.589_848_f32, 11, 1),
    (6.528_612_f32, 15.700_174_f32, 5, 3),
    (6.668_997_f32, 16.037_774_f32, 8, 2),
    (6.746_213_f32, 16.223_466_f32, 3, 4),
];

pub const CYLINDRICAL_TUBE_BASE_RATIOS: [f32; MODAL_MAX_MODES] = [
    1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 17.0,
    18.0, 19.0, 20.0, 21.0, 22.0, 23.0, 24.0, 25.0, 26.0, 27.0, 28.0, 29.0, 30.0, 31.0, 32.0,
];

#[inline]
fn sanitize_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[inline]
pub fn cylindrical_tube_mode_ratio(mode_index_1based: usize, stiffness_b: f32) -> f32 {
    let k = (mode_index_1based.max(1)) as f32;
    let b = if stiffness_b.is_finite() {
        stiffness_b.clamp(0.0, 1.0)
    } else {
        0.0
    };
    k * (1.0 + b * k * k).sqrt()
}

pub fn bessel_j(order: u8, x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let m = usize::from(order);
    let xd = f64::from(x.clamp(-24.0, 24.0));
    let half_x = 0.5 * xd;
    let mut fact = 1.0_f64;
    for i in 2..=m {
        fact *= i as f64;
    }
    let mut term = half_x.powi(i32::from(order)) / fact;
    let mut sum = term;
    let x2 = half_x * half_x;
    for k in 1..=64_usize {
        let denom = (k as f64) * ((m + k) as f64);
        term *= -x2 / denom;
        sum += term;
        if term.abs() < 1e-15 {
            break;
        }
    }
    if sum.is_finite() {
        (sum as f32).clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

pub fn compute_mode_ratios(
    geometry: ModalGeometry,
    marimba_tuning: f32,
    stiffness_x: f32,
    inharmonicity: f32,
    out_ratios: &mut [f32; MODAL_MAX_MODES],
) {
    let tune = sanitize_unit(marimba_tuning);
    let stiff = sanitize_unit(stiffness_x);
    let inharm = sanitize_unit(inharmonicity);

    match geometry {
        ModalGeometry::ModalBar => {
            let b = inharm * 0.008;
            for (idx, out) in out_ratios.iter_mut().enumerate() {
                let free_bar = MODAL_BAR_RATIOS[idx];
                let marimba = MARIMBA_TUNED_RATIOS[idx];
                let base = free_bar + (marimba - free_bar) * tune;
                let k = (idx + 1) as f32;
                *out = base * (1.0 + b * k * k).sqrt();
            }
        }
        ModalGeometry::ChladniPlate => {
            let warp = stiff * 0.15 + inharm * 0.35;
            for (idx, out) in out_ratios.iter_mut().enumerate() {
                let base = CHLADNI_PLATE_MODES[idx].0;
                *out = base * (1.0 + warp * (base - 1.0).max(0.0));
            }
        }
        ModalGeometry::CircularMembrane => {
            let b = inharm * 0.004;
            for (idx, out) in out_ratios.iter_mut().enumerate() {
                let base = CIRCULAR_MEMBRANE_MODES[idx].0;
                let k = (idx + 1) as f32;
                *out = base * (1.0 + b * k * k).sqrt();
            }
        }
        ModalGeometry::CylindricalTube => {
            let b = inharm * 0.02 + stiff * 0.005;
            for (idx, out) in out_ratios.iter_mut().enumerate() {
                let k = CYLINDRICAL_TUBE_BASE_RATIOS[idx];
                *out = k * (1.0 + b * k * k).sqrt();
            }
        }
    }
}

pub fn compute_mode_shapes(
    geometry: ModalGeometry,
    position: f32,
    angle_norm: f32,
    out_shapes: &mut [f32; MODAL_MAX_MODES],
) {
    let pos = sanitize_unit(position);
    let ang = sanitize_unit(angle_norm);

    match geometry {
        ModalGeometry::ModalBar | ModalGeometry::CylindricalTube => {
            let x = pos.clamp(0.02, 0.98);
            for (idx, out) in out_shapes.iter_mut().enumerate() {
                let k = (idx + 1) as f32;
                *out = (k * std::f32::consts::PI * x).sin();
            }
        }
        ModalGeometry::ChladniPlate => {
            let x = pos.clamp(0.02, 0.98);
            let y = ang.clamp(0.02, 0.98);
            for (idx, out) in out_shapes.iter_mut().enumerate() {
                let (_, m, n) = CHLADNI_PLATE_MODES[idx];
                let sx = (f32::from(m) * std::f32::consts::PI * x).sin();
                let sy = (f32::from(n) * std::f32::consts::PI * y).sin();
                *out = sx * sy;
            }
        }
        ModalGeometry::CircularMembrane => {
            let r = pos.clamp(0.0, 0.96);
            let theta = ang * std::f32::consts::TAU;
            for (idx, out) in out_shapes.iter_mut().enumerate() {
                let (_, alpha_mn, m, _) = CIRCULAR_MEMBRANE_MODES[idx];
                let radial = bessel_j(m, alpha_mn * r);
                let angular = (f32::from(m) * theta).cos();
                *out = radial * angular;
            }
        }
    }
}
