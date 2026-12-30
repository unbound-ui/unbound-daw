use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{
    MAX_MARKOV_STATES, MAX_MARKOV_TEMPERATURE, MIN_MARKOV_TEMPERATURE, ModelValidationError,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MarkovOrder {
    #[default]
    FirstOrder,
    SecondOrder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MarkovTargetKind {
    #[default]
    ScaleDegree,
    Interval,
    VelocityTier,
    GateTier,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarkovMatrixSpec {
    #[serde(default)]
    pub order: MarkovOrder,
    #[serde(default)]
    pub target_kind: MarkovTargetKind,
    pub state_count: u8,
    pub temperature: f32,
    #[serde(default)]
    pub transitions: BTreeMap<u8, BTreeMap<u8, f32>>,
    #[serde(default)]
    pub second_order_transitions: BTreeMap<(u8, u8), BTreeMap<u8, f32>>,
    #[serde(default)]
    pub locked_states: BTreeSet<u8>,
}

impl Default for MarkovMatrixSpec {
    fn default() -> Self {
        Self {
            order: MarkovOrder::FirstOrder,
            target_kind: MarkovTargetKind::ScaleDegree,
            state_count: 8,
            temperature: 1.0,
            transitions: BTreeMap::new(),
            second_order_transitions: BTreeMap::new(),
            locked_states: BTreeSet::new(),
        }
    }
}

impl MarkovMatrixSpec {
    pub fn new(
        order: MarkovOrder,
        target_kind: MarkovTargetKind,
        state_count: u8,
    ) -> Result<Self, ModelValidationError> {
        let spec = Self {
            order,
            target_kind,
            state_count,
            ..Self::default()
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn set_weight(
        &mut self,
        from_state: u8,
        to_state: u8,
        weight: f32,
    ) -> Result<(), ModelValidationError> {
        self.validate_state_count()?;
        if from_state >= self.state_count {
            return Err(ModelValidationError::InvalidMarkovStateIndex {
                state: from_state,
                state_count: self.state_count,
            });
        }
        if to_state >= self.state_count {
            return Err(ModelValidationError::InvalidMarkovStateIndex {
                state: to_state,
                state_count: self.state_count,
            });
        }
        if !weight.is_finite() || weight < 0.0 {
            return Err(ModelValidationError::InvalidMarkovWeight {
                row: from_state,
                col: to_state,
                weight,
            });
        }
        self.transitions
            .entry(from_state)
            .or_default()
            .insert(to_state, weight);
        Ok(())
    }

    pub fn set_second_order_weight(
        &mut self,
        prev_state: u8,
        curr_state: u8,
        to_state: u8,
        weight: f32,
    ) -> Result<(), ModelValidationError> {
        self.validate_state_count()?;
        for state in [prev_state, curr_state, to_state] {
            if state >= self.state_count {
                return Err(ModelValidationError::InvalidMarkovStateIndex {
                    state,
                    state_count: self.state_count,
                });
            }
        }
        if !weight.is_finite() || weight < 0.0 {
            return Err(ModelValidationError::InvalidMarkovWeight {
                row: curr_state,
                col: to_state,
                weight,
            });
        }
        self.second_order_transitions
            .entry((prev_state, curr_state))
            .or_default()
            .insert(to_state, weight);
        Ok(())
    }

    fn validate_state_count(&self) -> Result<(), ModelValidationError> {
        if self.state_count == 0 || usize::from(self.state_count) > MAX_MARKOV_STATES {
            return Err(ModelValidationError::InvalidMarkovStateCount {
                count: usize::from(self.state_count),
                max: MAX_MARKOV_STATES,
            });
        }
        Ok(())
    }

    fn normalize_sparse_row(
        state_count: u8,
        row_index: u8,
        row: Option<&BTreeMap<u8, f32>>,
    ) -> Result<Vec<f32>, ModelValidationError> {
        let count = usize::from(state_count);
        let mut weights = vec![0.0_f64; count];
        let mut total = 0.0_f64;

        if let Some(entries) = row {
            for (&col, &weight) in entries {
                if col >= state_count {
                    return Err(ModelValidationError::InvalidMarkovStateIndex {
                        state: col,
                        state_count,
                    });
                }
                if !weight.is_finite() || weight < 0.0 {
                    return Err(ModelValidationError::InvalidMarkovWeight {
                        row: row_index,
                        col,
                        weight,
                    });
                }
                let w = f64::from(weight);
                weights[usize::from(col)] = w;
                total += w;
            }
        }

        if total <= 0.0 || !total.is_finite() {
            let uniform = (1.0_f64 / (count as f64)) as f32;
            return Ok(vec![uniform; count]);
        }

        let normalized: Vec<f32> = weights.into_iter().map(|w| (w / total) as f32).collect();
        Ok(normalized)
    }

    pub fn normalize_row(&self, row_state: u8) -> Result<Vec<f32>, ModelValidationError> {
        self.validate_state_count()?;
        if row_state >= self.state_count {
            return Err(ModelValidationError::InvalidMarkovStateIndex {
                state: row_state,
                state_count: self.state_count,
            });
        }
        Self::normalize_sparse_row(
            self.state_count,
            row_state,
            self.transitions.get(&row_state),
        )
    }

    pub fn normalize_second_order_row(
        &self,
        prev_state: u8,
        curr_state: u8,
    ) -> Result<Vec<f32>, ModelValidationError> {
        self.validate_state_count()?;
        if prev_state >= self.state_count {
            return Err(ModelValidationError::InvalidMarkovStateIndex {
                state: prev_state,
                state_count: self.state_count,
            });
        }
        if curr_state >= self.state_count {
            return Err(ModelValidationError::InvalidMarkovStateIndex {
                state: curr_state,
                state_count: self.state_count,
            });
        }
        Self::normalize_sparse_row(
            self.state_count,
            curr_state,
            self.second_order_transitions.get(&(prev_state, curr_state)),
        )
    }

    pub fn validate(&self) -> Result<(), ModelValidationError> {
        self.validate_state_count()?;
        if !self.temperature.is_finite()
            || !(MIN_MARKOV_TEMPERATURE..=MAX_MARKOV_TEMPERATURE).contains(&self.temperature)
        {
            return Err(ModelValidationError::InvalidMarkovTemperature {
                temperature: self.temperature,
                min: MIN_MARKOV_TEMPERATURE,
                max: MAX_MARKOV_TEMPERATURE,
            });
        }
        for (&row, cols) in &self.transitions {
            if row >= self.state_count {
                return Err(ModelValidationError::InvalidMarkovStateIndex {
                    state: row,
                    state_count: self.state_count,
                });
            }
            for (&col, &weight) in cols {
                if col >= self.state_count {
                    return Err(ModelValidationError::InvalidMarkovStateIndex {
                        state: col,
                        state_count: self.state_count,
                    });
                }
                if !weight.is_finite() || weight < 0.0 {
                    return Err(ModelValidationError::InvalidMarkovWeight { row, col, weight });
                }
            }
        }
        for (&(prev, curr), cols) in &self.second_order_transitions {
            if prev >= self.state_count {
                return Err(ModelValidationError::InvalidMarkovStateIndex {
                    state: prev,
                    state_count: self.state_count,
                });
            }
            if curr >= self.state_count {
                return Err(ModelValidationError::InvalidMarkovStateIndex {
                    state: curr,
                    state_count: self.state_count,
                });
            }
            for (&col, &weight) in cols {
                if col >= self.state_count {
                    return Err(ModelValidationError::InvalidMarkovStateIndex {
                        state: col,
                        state_count: self.state_count,
                    });
                }
                if !weight.is_finite() || weight < 0.0 {
                    return Err(ModelValidationError::InvalidMarkovWeight {
                        row: curr,
                        col,
                        weight,
                    });
                }
            }
        }
        for &state in &self.locked_states {
            if state >= self.state_count {
                return Err(ModelValidationError::InvalidMarkovStateIndex {
                    state,
                    state_count: self.state_count,
                });
            }
        }
        Ok(())
    }
}
