use super::error::FmAdditiveModelError;
use super::{ADDITIVE_HARMONIC_COUNT, canonical_zero, sanitize_finite_clamp, sanitize_phase_norm};

pub const ADDITIVE_PRISM_MIN: f32 = -1.0;
pub const ADDITIVE_PRISM_MAX: f32 = 1.0;
pub const ADDITIVE_INHARM_MIN: f32 = 0.0;
pub const ADDITIVE_INHARM_MAX: f32 = 1.0;
pub const ADDITIVE_FORMANT_SHIFT_MIN: f32 = -24.0;
pub const ADDITIVE_FORMANT_SHIFT_MAX: f32 = 24.0;
pub const ADDITIVE_FORMANT_Q_MIN: f32 = 0.25;
pub const ADDITIVE_FORMANT_Q_MAX: f32 = 16.0;
pub const ADDITIVE_TILT_MIN: f32 = -24.0;
pub const ADDITIVE_TILT_MAX: f32 = 24.0;
pub const ADDITIVE_ODD_EVEN_MIN: f32 = -1.0;
pub const ADDITIVE_ODD_EVEN_MAX: f32 = 1.0;

mod harmonic_array_serde {
    use std::fmt;

    use serde::de::{self, SeqAccess, Visitor};
    use serde::ser::SerializeSeq;
    use serde::{Deserializer, Serializer};

    use super::ADDITIVE_HARMONIC_COUNT;

    pub fn serialize<S>(
        values: &[f32; ADDITIVE_HARMONIC_COUNT],
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut seq = serializer.serialize_seq(Some(ADDITIVE_HARMONIC_COUNT))?;
        for value in values {
            seq.serialize_element(value)?;
        }
        seq.end()
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<[f32; ADDITIVE_HARMONIC_COUNT], D::Error>
    where
        D: Deserializer<'de>,
    {
        struct HarmonicArrayVisitor;

        impl<'de> Visitor<'de> for HarmonicArrayVisitor {
            type Value = [f32; ADDITIVE_HARMONIC_COUNT];

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(
                    formatter,
                    "an array of {ADDITIVE_HARMONIC_COUNT} f32 values"
                )
            }

            fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
            where
                A: SeqAccess<'de>,
            {
                let mut out = [0.0_f32; ADDITIVE_HARMONIC_COUNT];
                for (index, slot) in out.iter_mut().enumerate() {
                    let Some(value) = seq.next_element()? else {
                        return Err(de::Error::invalid_length(index, &self));
                    };
                    *slot = value;
                }
                if seq.next_element::<f32>()?.is_some() {
                    return Err(de::Error::invalid_length(
                        ADDITIVE_HARMONIC_COUNT + 1,
                        &self,
                    ));
                }
                Ok(out)
            }
        }

        deserializer.deserialize_seq(HarmonicArrayVisitor)
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AdditiveHarmonicTemplate {
    pub enabled: bool,
    pub mix_level: f32,
    #[serde(with = "harmonic_array_serde")]
    pub amplitudes: [f32; ADDITIVE_HARMONIC_COUNT],
    #[serde(with = "harmonic_array_serde")]
    pub phases_norm: [f32; ADDITIVE_HARMONIC_COUNT],
    pub prism_amount: f32,
    pub inharmonicity: f32,
    pub formant_shift_semitones: f32,
    pub formant_q: f32,
    pub tilt_db_per_oct: f32,
    pub odd_even_balance: f32,
}

impl Default for AdditiveHarmonicTemplate {
    fn default() -> Self {
        let mut amplitudes = [0.0; ADDITIVE_HARMONIC_COUNT];
        amplitudes[0] = 1.0;
        Self {
            enabled: false,
            mix_level: 0.0,
            amplitudes,
            phases_norm: [0.0; ADDITIVE_HARMONIC_COUNT],
            prism_amount: 0.0,
            inharmonicity: 0.0,
            formant_shift_semitones: 0.0,
            formant_q: 1.0,
            tilt_db_per_oct: 0.0,
            odd_even_balance: 0.0,
        }
    }
}

impl AdditiveHarmonicTemplate {
    pub fn sanitize(&mut self) {
        self.mix_level = sanitize_finite_clamp(self.mix_level, 0.0, 1.0, 0.0);
        for amp in &mut self.amplitudes {
            *amp = sanitize_finite_clamp(*amp, 0.0, 1.0, 0.0);
        }
        for phase in &mut self.phases_norm {
            *phase = sanitize_phase_norm(*phase);
        }
        self.prism_amount = sanitize_finite_clamp(
            self.prism_amount,
            ADDITIVE_PRISM_MIN,
            ADDITIVE_PRISM_MAX,
            0.0,
        );
        self.inharmonicity = sanitize_finite_clamp(
            self.inharmonicity,
            ADDITIVE_INHARM_MIN,
            ADDITIVE_INHARM_MAX,
            0.0,
        );
        self.formant_shift_semitones = sanitize_finite_clamp(
            self.formant_shift_semitones,
            ADDITIVE_FORMANT_SHIFT_MIN,
            ADDITIVE_FORMANT_SHIFT_MAX,
            0.0,
        );
        self.formant_q = sanitize_finite_clamp(
            self.formant_q,
            ADDITIVE_FORMANT_Q_MIN,
            ADDITIVE_FORMANT_Q_MAX,
            1.0,
        );
        self.tilt_db_per_oct = sanitize_finite_clamp(
            self.tilt_db_per_oct,
            ADDITIVE_TILT_MIN,
            ADDITIVE_TILT_MAX,
            0.0,
        );
        self.odd_even_balance = sanitize_finite_clamp(
            self.odd_even_balance,
            ADDITIVE_ODD_EVEN_MIN,
            ADDITIVE_ODD_EVEN_MAX,
            0.0,
        );
    }

    pub fn total_energy_l2(&self) -> f32 {
        let mut sum_sq = 0.0_f64;
        for &amp in &self.amplitudes {
            if amp.is_finite() {
                let v = f64::from(amp);
                sum_sq += v * v;
            }
        }
        sum_sq.sqrt() as f32
    }

    pub fn normalize_energy(&mut self) {
        for amp in &mut self.amplitudes {
            *amp = sanitize_finite_clamp(*amp, 0.0, 1.0, 0.0);
        }
        let mut sum_sq = 0.0_f64;
        for &amp in &self.amplitudes {
            let v = f64::from(amp);
            sum_sq += v * v;
        }
        if sum_sq > 0.0 {
            let norm = sum_sq.sqrt();
            for amp in &mut self.amplitudes {
                let scaled = (f64::from(*amp) / norm) as f32;
                *amp = canonical_zero(scaled.clamp(0.0, 1.0));
            }
        }
    }

    pub fn validate(&self) -> Result<(), FmAdditiveModelError> {
        let checks = [
            (self.mix_level, "additive.mix_level"),
            (self.prism_amount, "additive.prism_amount"),
            (self.inharmonicity, "additive.inharmonicity"),
            (
                self.formant_shift_semitones,
                "additive.formant_shift_semitones",
            ),
            (self.formant_q, "additive.formant_q"),
            (self.tilt_db_per_oct, "additive.tilt_db_per_oct"),
            (self.odd_even_balance, "additive.odd_even_balance"),
        ];
        for (value, field) in checks {
            if !value.is_finite() {
                return Err(FmAdditiveModelError::NonFiniteParameter { field });
            }
        }
        for &amp in &self.amplitudes {
            if !amp.is_finite() {
                return Err(FmAdditiveModelError::NonFiniteParameter {
                    field: "additive.amplitudes",
                });
            }
        }
        for &phase in &self.phases_norm {
            if !phase.is_finite() {
                return Err(FmAdditiveModelError::NonFiniteParameter {
                    field: "additive.phases_norm",
                });
            }
        }
        Ok(())
    }
}
