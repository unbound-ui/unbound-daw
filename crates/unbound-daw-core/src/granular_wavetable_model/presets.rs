use std::collections::BTreeMap;

use super::GRANMORPH_SCHEMA_VERSION;
use super::formant_params::FormantParams;
use super::grain_params::{
    GrainCloudParams, GrainWindowKind, HarmonicWarpOp, SpectralInterpMode, WavetableMorphParams,
};
use super::mod_routing::{
    MacroKnob, ModSlot, ModSource, ModTarget, default_macro_knobs, default_mod_slots,
};
use super::patch::GranularMorphPatch;

fn build_slots(active_entries: &[(usize, ModSource, ModTarget, f64, bool)]) -> Vec<ModSlot> {
    let mut slots = default_mod_slots();
    for &(index, source, target, depth, inverted) in active_entries {
        if let Some(slot) = slots.get_mut(index) {
            *slot = ModSlot::active(index, source, target, depth, inverted);
        }
    }
    slots
}

fn build_macros(entries: &[(&str, f64)]) -> Vec<MacroKnob> {
    let mut knobs = default_macro_knobs();
    for (index, &(name, value)) in entries.iter().enumerate() {
        if let Some(knob) = knobs.get_mut(index) {
            knob.name = name.to_owned();
            knob.value = value;
        }
    }
    knobs
}

fn build_extra(entries: &[(&str, f64)]) -> BTreeMap<String, f64> {
    let mut map = BTreeMap::new();
    for &(key, value) in entries {
        map.insert(key.to_owned(), value);
    }
    map
}

pub fn factory_presets() -> Vec<GranularMorphPatch> {
    vec![
        GranularMorphPatch {
            schema_version: GRANMORPH_SCHEMA_VERSION,
            name: "云海共振弦乐".to_owned(),
            category: "铺底合成".to_owned(),
            wavetable: WavetableMorphParams {
                morph_position: 0.32,
                interp_mode: SpectralInterpMode::LogPerceptual,
                warp_op: HarmonicWarpOp::Tilt,
                warp_amount: 0.18,
                harmonic_tilt: -0.35,
                odd_even_balance: 0.12,
                zero_phase_align: true,
            },
            grain_cloud: GrainCloudParams {
                density_hz: 28.0,
                grain_size_ms: 165.0,
                position_norm: 0.30,
                position_spray: 0.18,
                pitch_semitones: 0.0,
                pitch_spray_cents: 9.0,
                pan_spread: 0.72,
                reverse_prob: 0.10,
                window_kind: GrainWindowKind::Hann,
                window_shape: 0.50,
                energy_norm: 1.0,
            },
            formant: FormantParams {
                enabled: true,
                shift_semitones: 1.5,
                scale: 1.08,
                preserve_strength: 0.85,
            },
            mod_slots: build_slots(&[
                (
                    0,
                    ModSource::Macro(0),
                    ModTarget::WavetablePosition,
                    0.55,
                    false,
                ),
                (1, ModSource::Lfo1, ModTarget::PositionSpray, 0.25, false),
                (2, ModSource::Env1, ModTarget::HarmonicTilt, 0.35, false),
                (
                    3,
                    ModSource::Aftertouch,
                    ModTarget::FormantShift,
                    0.30,
                    false,
                ),
            ]),
            macro_knobs: build_macros(&[
                ("波表推移", 0.32),
                ("弦乐厚度", 0.62),
                ("云雾散射", 0.40),
                ("共鸣色彩", 0.55),
                ("明暗倾斜", 0.42),
                ("微音漂移", 0.25),
                ("声场宽度", 0.72),
                ("柔和包络", 0.50),
            ]),
            extra_params: build_extra(&[("air_shimmer", 0.35), ("stereo_tilt", 0.10)]),
        },
        GranularMorphPatch {
            schema_version: GRANMORPH_SCHEMA_VERSION,
            name: "冰晶颗粒风铃".to_owned(),
            category: "晶亮拨弦".to_owned(),
            wavetable: WavetableMorphParams {
                morph_position: 0.68,
                interp_mode: SpectralInterpMode::Linear,
                warp_op: HarmonicWarpOp::SpectralFold,
                warp_amount: 0.48,
                harmonic_tilt: 0.85,
                odd_even_balance: -0.25,
                zero_phase_align: true,
            },
            grain_cloud: GrainCloudParams {
                density_hz: 92.0,
                grain_size_ms: 42.0,
                position_norm: 0.64,
                position_spray: 0.42,
                pitch_semitones: 12.0,
                pitch_spray_cents: 24.0,
                pan_spread: 0.90,
                reverse_prob: 0.28,
                window_kind: GrainWindowKind::Gaussian,
                window_shape: 0.68,
                energy_norm: 0.95,
            },
            formant: FormantParams {
                enabled: false,
                shift_semitones: 0.0,
                scale: 1.0,
                preserve_strength: 0.0,
            },
            mod_slots: build_slots(&[
                (0, ModSource::Velocity, ModTarget::GrainDensity, 0.60, false),
                (
                    1,
                    ModSource::RandomDrift,
                    ModTarget::PitchSpray,
                    0.45,
                    false,
                ),
                (2, ModSource::Macro(1), ModTarget::ReverseProb, 0.50, false),
                (3, ModSource::Lfo2, ModTarget::PanSpread, 0.40, true),
            ]),
            macro_knobs: build_macros(&[
                ("冰晶亮度", 0.74),
                ("倒放闪烁", 0.28),
                ("颗粒密度", 0.68),
                ("折叠张力", 0.48),
                ("高音弥散", 0.56),
                ("随机微调", 0.35),
                ("立体声展", 0.90),
                ("窗形锐度", 0.68),
            ]),
            extra_params: build_extra(&[("crystal_tail", 0.62)]),
        },
        GranularMorphPatch {
            schema_version: GRANMORPH_SCHEMA_VERSION,
            name: "人声共振合唱".to_owned(),
            category: "人声质感".to_owned(),
            wavetable: WavetableMorphParams {
                morph_position: 0.45,
                interp_mode: SpectralInterpMode::LogPerceptual,
                warp_op: HarmonicWarpOp::OddEvenBalance,
                warp_amount: 0.22,
                harmonic_tilt: -0.15,
                odd_even_balance: 0.34,
                zero_phase_align: true,
            },
            grain_cloud: GrainCloudParams {
                density_hz: 36.0,
                grain_size_ms: 120.0,
                position_norm: 0.44,
                position_spray: 0.12,
                pitch_semitones: 0.0,
                pitch_spray_cents: 14.0,
                pan_spread: 0.64,
                reverse_prob: 0.05,
                window_kind: GrainWindowKind::Tukey,
                window_shape: 0.35,
                energy_norm: 1.0,
            },
            formant: FormantParams {
                enabled: true,
                shift_semitones: 4.0,
                scale: 1.15,
                preserve_strength: 0.96,
            },
            mod_slots: build_slots(&[
                (0, ModSource::ModWheel, ModTarget::FormantShift, 0.65, false),
                (1, ModSource::Macro(0), ModTarget::FormantScale, 0.40, false),
                (
                    2,
                    ModSource::Env2,
                    ModTarget::WavetablePosition,
                    0.30,
                    false,
                ),
                (3, ModSource::Lfo1, ModTarget::PitchSemitones, 0.08, false),
            ]),
            macro_knobs: build_macros(&[
                ("元音变换", 0.58),
                ("共振峰高", 0.62),
                ("合唱人数", 0.50),
                ("呼吸气息", 0.28),
                ("奇偶泛音", 0.67),
                ("颤音深度", 0.22),
                ("声部宽度", 0.64),
                ("平顶窗宽", 0.35),
            ]),
            extra_params: build_extra(&[("choir_breath", 0.24), ("vowel_focus", 0.88)]),
        },
        GranularMorphPatch {
            schema_version: GRANMORPH_SCHEMA_VERSION,
            name: "金属梳状脉冲".to_owned(),
            category: "律动打击".to_owned(),
            wavetable: WavetableMorphParams {
                morph_position: 0.82,
                interp_mode: SpectralInterpMode::Linear,
                warp_op: HarmonicWarpOp::CombFilter,
                warp_amount: 0.72,
                harmonic_tilt: 0.55,
                odd_even_balance: -0.45,
                zero_phase_align: true,
            },
            grain_cloud: GrainCloudParams {
                density_hz: 118.0,
                grain_size_ms: 24.0,
                position_norm: 0.78,
                position_spray: 0.22,
                pitch_semitones: -12.0,
                pitch_spray_cents: 6.0,
                pan_spread: 0.48,
                reverse_prob: 0.16,
                window_kind: GrainWindowKind::Blackman,
                window_shape: 0.82,
                energy_norm: 0.90,
            },
            formant: FormantParams {
                enabled: true,
                shift_semitones: -6.0,
                scale: 0.75,
                preserve_strength: 0.60,
            },
            mod_slots: build_slots(&[
                (0, ModSource::Env1, ModTarget::WarpAmount, 0.80, false),
                (1, ModSource::Velocity, ModTarget::GrainSize, 0.50, true),
                (2, ModSource::Macro(2), ModTarget::GrainDensity, 0.70, false),
                (3, ModSource::Lfo2, ModTarget::WindowShape, 0.35, false),
            ]),
            macro_knobs: build_macros(&[
                ("梳状共鸣", 0.72),
                ("脉冲锐度", 0.82),
                ("触发密度", 0.76),
                ("金属暗度", 0.38),
                ("倒放瞬态", 0.16),
                ("低频下潜", 0.44),
                ("声像聚焦", 0.48),
                ("能量平衡", 0.90),
            ]),
            extra_params: build_extra(&[("comb_feedback", 0.74)]),
        },
        GranularMorphPatch {
            schema_version: GRANMORPH_SCHEMA_VERSION,
            name: "深空粒子铺底".to_owned(),
            category: "氛围音景".to_owned(),
            wavetable: WavetableMorphParams {
                morph_position: 0.18,
                interp_mode: SpectralInterpMode::LogPerceptual,
                warp_op: HarmonicWarpOp::Tilt,
                warp_amount: -0.26,
                harmonic_tilt: -0.95,
                odd_even_balance: 0.05,
                zero_phase_align: true,
            },
            grain_cloud: GrainCloudParams {
                density_hz: 44.0,
                grain_size_ms: 340.0,
                position_norm: 0.20,
                position_spray: 0.58,
                pitch_semitones: -7.0,
                pitch_spray_cents: 18.0,
                pan_spread: 0.96,
                reverse_prob: 0.45,
                window_kind: GrainWindowKind::Gaussian,
                window_shape: 0.42,
                energy_norm: 1.0,
            },
            formant: FormantParams {
                enabled: true,
                shift_semitones: -5.0,
                scale: 0.85,
                preserve_strength: 0.70,
            },
            mod_slots: build_slots(&[
                (
                    0,
                    ModSource::Lfo1,
                    ModTarget::WavetablePosition,
                    0.75,
                    false,
                ),
                (
                    1,
                    ModSource::RandomDrift,
                    ModTarget::PositionSpray,
                    0.55,
                    false,
                ),
                (2, ModSource::Lfo2, ModTarget::FormantShift, 0.35, true),
                (3, ModSource::Macro(3), ModTarget::ReverseProb, 0.60, false),
                (4, ModSource::Env2, ModTarget::PanSpread, 0.40, false),
            ]),
            macro_knobs: build_macros(&[
                ("星云扫表", 0.24),
                ("时间拉长", 0.78),
                ("空间散射", 0.58),
                ("逆向回响", 0.45),
                ("深潜共振", 0.36),
                ("慢速漂移", 0.52),
                ("环绕声场", 0.96),
                ("柔和窗形", 0.42),
            ]),
            extra_params: build_extra(&[("sub_floor", 0.48), ("drift_rate", 0.14)]),
        },
        GranularMorphPatch {
            schema_version: GRANMORPH_SCHEMA_VERSION,
            name: "模拟温润主音".to_owned(),
            category: "独奏主音".to_owned(),
            wavetable: WavetableMorphParams {
                morph_position: 0.54,
                interp_mode: SpectralInterpMode::LogPerceptual,
                warp_op: HarmonicWarpOp::OddEvenBalance,
                warp_amount: 0.38,
                harmonic_tilt: 0.25,
                odd_even_balance: 0.48,
                zero_phase_align: true,
            },
            grain_cloud: GrainCloudParams {
                density_hz: 64.0,
                grain_size_ms: 58.0,
                position_norm: 0.52,
                position_spray: 0.08,
                pitch_semitones: 0.0,
                pitch_spray_cents: 5.0,
                pan_spread: 0.30,
                reverse_prob: 0.0,
                window_kind: GrainWindowKind::Tukey,
                window_shape: 0.25,
                energy_norm: 0.92,
            },
            formant: FormantParams {
                enabled: true,
                shift_semitones: 2.0,
                scale: 1.05,
                preserve_strength: 0.78,
            },
            mod_slots: build_slots(&[
                (0, ModSource::Velocity, ModTarget::HarmonicTilt, 0.55, false),
                (1, ModSource::Aftertouch, ModTarget::WarpAmount, 0.45, false),
                (2, ModSource::ModWheel, ModTarget::PitchSpray, 0.30, false),
                (
                    3,
                    ModSource::Macro(0),
                    ModTarget::WavetablePosition,
                    0.65,
                    false,
                ),
            ]),
            macro_knobs: build_macros(&[
                ("主音咬合", 0.54),
                ("暖度泛音", 0.68),
                ("粒子紧致", 0.62),
                ("共振峰值", 0.58),
                ("力度响应", 0.70),
                ("微失谐量", 0.18),
                ("声像集中", 0.30),
                ("平滑窗沿", 0.25),
            ]),
            extra_params: build_extra(&[("analog_warmth", 0.76)]),
        },
    ]
}
