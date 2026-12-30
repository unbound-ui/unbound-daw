#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_f64_unit(&mut self) -> f64 {
        let top = self.next_u64() >> 11;
        (top as f64) * (1.0 / 9_007_199_254_740_992.0)
    }

    pub fn next_f32_unit(&mut self) -> f32 {
        self.next_f64_unit() as f32
    }
}

pub fn sanitize_and_scale_weights(
    weights: &[f64],
    temperature: f64,
) -> Result<Vec<f64>, super::SolverError> {
    if !temperature.is_finite()
        || !(super::MIN_TEMPERATURE..=super::MAX_TEMPERATURE).contains(&temperature)
    {
        return Err(super::SolverError::InvalidTemperature { value: temperature });
    }
    if weights.is_empty() {
        return Ok(Vec::new());
    }

    let cleaned: Vec<f64> = weights
        .iter()
        .map(|w| if w.is_finite() && *w > 0.0 { *w } else { 0.0 })
        .collect();
    let cleaned_sum: f64 = cleaned.iter().sum();
    if cleaned_sum <= 0.0 || !cleaned_sum.is_finite() {
        let uniform = 1.0 / (weights.len() as f64);
        return Ok(vec![uniform; weights.len()]);
    }

    let inv_temp = 1.0 / temperature;
    let mut scaled: Vec<f64> = Vec::with_capacity(cleaned.len());
    let mut max_log = f64::NEG_INFINITY;
    let mut has_positive = false;
    for w in &cleaned {
        if *w > 0.0 {
            let lp = (*w / cleaned_sum).ln() * inv_temp;
            if lp.is_finite() {
                has_positive = true;
                if lp > max_log {
                    max_log = lp;
                }
                scaled.push(lp);
            } else {
                scaled.push(f64::NEG_INFINITY);
            }
        } else {
            scaled.push(f64::NEG_INFINITY);
        }
    }

    if !has_positive {
        let uniform = 1.0 / (weights.len() as f64);
        return Ok(vec![uniform; weights.len()]);
    }

    let mut probs: Vec<f64> = Vec::with_capacity(scaled.len());
    let mut total = 0.0;
    for lp in scaled {
        if lp.is_finite() {
            let v = (lp - max_log).exp();
            let safe_v = if v.is_finite() && v > 0.0 { v } else { 0.0 };
            total += safe_v;
            probs.push(safe_v);
        } else {
            probs.push(0.0);
        }
    }

    if total <= 0.0 || !total.is_finite() {
        let uniform = 1.0 / (weights.len() as f64);
        return Ok(vec![uniform; weights.len()]);
    }
    for p in &mut probs {
        *p /= total;
    }
    Ok(probs)
}

#[derive(Debug, Clone)]
pub struct MarkovWalker {
    order: super::MarkovOrder,
    state_count: usize,
    temperature: f64,
    transitions: std::collections::BTreeMap<Vec<usize>, Vec<f64>>,
    locked_states: std::collections::BTreeSet<usize>,
    history: Vec<usize>,
}

impl MarkovWalker {
    pub fn new(input: &super::MarkovChainInput) -> Result<Self, super::SolverError> {
        if !input.temperature.is_finite()
            || !(super::MIN_TEMPERATURE..=super::MAX_TEMPERATURE).contains(&input.temperature)
        {
            return Err(super::SolverError::InvalidTemperature {
                value: input.temperature,
            });
        }
        let state_count = input.state_values.len().min(super::MAX_MARKOV_STATES);
        let mut transitions = std::collections::BTreeMap::new();
        for (key, row) in &input.transition_matrix {
            let trimmed: Vec<f64> = row.iter().take(state_count).copied().collect();
            let normalized = sanitize_and_scale_weights(&trimmed, input.temperature)?;
            transitions.insert(key.clone(), normalized);
        }
        let initial_len = match input.order {
            super::MarkovOrder::First => 1,
            super::MarkovOrder::Second => 2,
        };
        Ok(Self {
            order: input.order,
            state_count,
            temperature: input.temperature,
            transitions,
            locked_states: input.locked_states.clone(),
            history: vec![0; initial_len],
        })
    }

    pub fn state_count(&self) -> usize {
        self.state_count
    }

    pub fn current_state(&self) -> usize {
        self.history.last().copied().unwrap_or(0)
    }

    pub fn temperature(&self) -> f64 {
        self.temperature
    }

    pub fn reset(&mut self, initial_state: usize) {
        let clamped = if self.state_count == 0 {
            0
        } else {
            initial_state % self.state_count
        };
        self.history.fill(clamped);
    }

    pub fn sample_next(&mut self, rng: &mut SplitMix64) -> Result<usize, super::SolverError> {
        if self.state_count == 0 {
            return Ok(0);
        }
        let current = self.current_state();
        if self.locked_states.contains(&current) {
            return Ok(current);
        }

        let key = match self.order {
            super::MarkovOrder::First => vec![current],
            super::MarkovOrder::Second => {
                if self.history.len() >= 2 {
                    vec![
                        self.history[self.history.len() - 2],
                        self.history[self.history.len() - 1],
                    ]
                } else {
                    vec![current, current]
                }
            }
        };

        let probs = if let Some(row) = self.transitions.get(&key) {
            if row.len() == self.state_count {
                row.clone()
            } else {
                sanitize_and_scale_weights(row, self.temperature)?
            }
        } else {
            let uniform = 1.0 / (self.state_count as f64);
            vec![uniform; self.state_count]
        };

        let draw = rng.next_f64_unit();
        let mut acc = 0.0;
        let mut chosen = self.state_count - 1;
        for (idx, p) in probs.iter().enumerate() {
            acc += *p;
            if draw < acc {
                chosen = idx;
                break;
            }
        }

        match self.order {
            super::MarkovOrder::First => {
                if self.history.is_empty() {
                    self.history.push(chosen);
                } else {
                    let last = self.history.len() - 1;
                    self.history[last] = chosen;
                }
            }
            super::MarkovOrder::Second => {
                if self.history.len() >= 2 {
                    self.history.remove(0);
                }
                self.history.push(chosen);
            }
        }

        Ok(chosen)
    }
}
