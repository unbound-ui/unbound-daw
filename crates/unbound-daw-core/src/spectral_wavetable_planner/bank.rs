use std::collections::BTreeMap;

use crate::autosave::fnv1a_64;

use super::spectral_morph::{
    SpectralMorphSpec, WavetableKeyframeSpec, apply_harmonic_warp, extract_formant_envelope,
    extract_keyframe_magnitudes, interpolate_spectra,
};
use super::zero_phase_resynth::{build_terrain_summary, resynthesize_zero_phase_frame};
use super::{
    FORMANT_BANDS, FRAME_SAMPLES, MAX_HARMONICS, PlannerError, TERRAIN_SUMMARY_POINTS,
    WAVETABLE_FRAMES,
};

#[derive(Debug, Clone, PartialEq)]
pub struct CompiledWavetableBank {
    pub frames: Vec<[f32; FRAME_SAMPLES]>,
    pub formant_envelopes: Vec<[f32; FORMANT_BANDS]>,
    pub terrain_summary: Vec<[f32; TERRAIN_SUMMARY_POINTS]>,
    pub bank_hash_fnv1a64: u64,
}

impl CompiledWavetableBank {
    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    pub fn frame(&self, index: usize) -> Option<&[f32; FRAME_SAMPLES]> {
        self.frames.get(index)
    }

    pub fn formant_envelope(&self, index: usize) -> Option<&[f32; FORMANT_BANDS]> {
        self.formant_envelopes.get(index)
    }

    pub fn terrain_row(&self, index: usize) -> Option<&[f32; TERRAIN_SUMMARY_POINTS]> {
        self.terrain_summary.get(index)
    }

    pub fn recompute_hash(&self) -> u64 {
        compute_bank_hash(&self.frames, &self.formant_envelopes, &self.terrain_summary)
    }
}

pub fn compile_wavetable_bank(
    keyframes: &[WavetableKeyframeSpec],
    spec: &SpectralMorphSpec,
) -> Result<CompiledWavetableBank, PlannerError> {
    spec.validate()?;
    if keyframes.is_empty() {
        return Err(PlannerError::EmptyKeyframes);
    }

    let mut keyframe_map: BTreeMap<usize, [f64; MAX_HARMONICS]> = BTreeMap::new();
    for kf in keyframes {
        if kf.frame_index >= WAVETABLE_FRAMES {
            return Err(PlannerError::InvalidKeyframeIndex {
                index: kf.frame_index,
            });
        }
        if keyframe_map.contains_key(&kf.frame_index) {
            return Err(PlannerError::DuplicateKeyframeIndex {
                index: kf.frame_index,
            });
        }
        let mags = extract_keyframe_magnitudes(kf)?;
        keyframe_map.insert(kf.frame_index, mags);
    }

    let sorted_keys: Vec<usize> = keyframe_map.keys().copied().collect();
    let Some(&first_idx) = sorted_keys.first() else {
        return Err(PlannerError::EmptyKeyframes);
    };
    let Some(&last_idx) = sorted_keys.last() else {
        return Err(PlannerError::EmptyKeyframes);
    };

    let mut frames = Vec::with_capacity(WAVETABLE_FRAMES);
    let mut formant_envelopes = Vec::with_capacity(WAVETABLE_FRAMES);
    let mut terrain_summary = Vec::with_capacity(WAVETABLE_FRAMES);

    for frame_idx in 0..WAVETABLE_FRAMES {
        let interp_mags = if frame_idx <= first_idx {
            let Some(mags) = keyframe_map.get(&first_idx) else {
                return Err(PlannerError::EmptyKeyframes);
            };
            *mags
        } else if frame_idx >= last_idx {
            let Some(mags) = keyframe_map.get(&last_idx) else {
                return Err(PlannerError::EmptyKeyframes);
            };
            *mags
        } else {
            let mut prev_idx = first_idx;
            let mut next_idx = last_idx;
            for &k in &sorted_keys {
                if k <= frame_idx {
                    prev_idx = k;
                }
                if k >= frame_idx {
                    next_idx = k;
                    break;
                }
            }
            if prev_idx == next_idx {
                let Some(mags) = keyframe_map.get(&prev_idx) else {
                    return Err(PlannerError::EmptyKeyframes);
                };
                *mags
            } else {
                let Some(mags_a) = keyframe_map.get(&prev_idx) else {
                    return Err(PlannerError::EmptyKeyframes);
                };
                let Some(mags_b) = keyframe_map.get(&next_idx) else {
                    return Err(PlannerError::EmptyKeyframes);
                };
                let u = ((frame_idx - prev_idx) as f64) / ((next_idx - prev_idx) as f64);
                interpolate_spectra(mags_a, mags_b, u, spec.interp_mode)
            }
        };

        let warped_mags = apply_harmonic_warp(&interp_mags, spec);
        let formant_env = extract_formant_envelope(&warped_mags, &spec.formant_spec);
        let time_frame = resynthesize_zero_phase_frame(&warped_mags, spec.phase_mode)?;
        let terrain_row = build_terrain_summary(&time_frame);

        frames.push(time_frame);
        formant_envelopes.push(formant_env);
        terrain_summary.push(terrain_row);
    }

    let bank_hash_fnv1a64 = compute_bank_hash(&frames, &formant_envelopes, &terrain_summary);

    Ok(CompiledWavetableBank {
        frames,
        formant_envelopes,
        terrain_summary,
        bank_hash_fnv1a64,
    })
}

fn canonical_f32_bits(val: f32) -> u32 {
    if val == 0.0 {
        0.0_f32.to_bits()
    } else {
        val.to_bits()
    }
}

fn compute_bank_hash(
    frames: &[[f32; FRAME_SAMPLES]],
    formant_envelopes: &[[f32; FORMANT_BANDS]],
    terrain_summary: &[[f32; TERRAIN_SUMMARY_POINTS]],
) -> u64 {
    let total_floats = frames.len() * FRAME_SAMPLES
        + formant_envelopes.len() * FORMANT_BANDS
        + terrain_summary.len() * TERRAIN_SUMMARY_POINTS;
    let mut bytes = Vec::with_capacity(total_floats * 4);
    for frame in frames {
        for &s in frame {
            bytes.extend_from_slice(&canonical_f32_bits(s).to_le_bytes());
        }
    }
    for env in formant_envelopes {
        for &s in env {
            bytes.extend_from_slice(&canonical_f32_bits(s).to_le_bytes());
        }
    }
    for row in terrain_summary {
        for &s in row {
            bytes.extend_from_slice(&canonical_f32_bits(s).to_le_bytes());
        }
    }
    fnv1a_64(&bytes)
}
