use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    MAX_LSYSTEM_DEPTH, MAX_LSYSTEM_EXPANDED_SYMBOLS, MAX_LSYSTEM_RULES, ModelValidationError,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LSystemRule {
    pub predecessor: char,
    pub successor: String,
    pub probability: f32,
    pub enabled: bool,
}

impl LSystemRule {
    pub fn new(predecessor: char, successor: impl Into<String>) -> Self {
        Self {
            predecessor,
            successor: successor.into(),
            probability: 1.0,
            enabled: true,
        }
    }

    pub fn validate(&self) -> Result<(), ModelValidationError> {
        if self.predecessor.is_control() {
            return Err(ModelValidationError::InvalidLSystemRuleSymbol {
                symbol: self.predecessor,
            });
        }
        if !self.probability.is_finite() || !(0.0..=1.0).contains(&self.probability) {
            return Err(ModelValidationError::InvalidProbability {
                field: "lsystem_rule_probability",
                value: self.probability,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LSystemTurtleParams {
    pub degree_step: i8,
    pub base_duration_beats: f32,
    pub velocity_gain: f32,
    pub max_expanded_symbols: usize,
}

impl Default for LSystemTurtleParams {
    fn default() -> Self {
        Self {
            degree_step: 1,
            base_duration_beats: 0.25,
            velocity_gain: 1.0,
            max_expanded_symbols: MAX_LSYSTEM_EXPANDED_SYMBOLS,
        }
    }
}

impl LSystemTurtleParams {
    pub fn validate(&self) -> Result<(), ModelValidationError> {
        if !(-12..=12).contains(&self.degree_step) {
            return Err(ModelValidationError::InvalidLSystemParam {
                field: "degree_step",
                value: f32::from(self.degree_step),
            });
        }
        if !self.base_duration_beats.is_finite()
            || !(0.0625..=16.0).contains(&self.base_duration_beats)
        {
            return Err(ModelValidationError::InvalidLSystemParam {
                field: "base_duration_beats",
                value: self.base_duration_beats,
            });
        }
        if !self.velocity_gain.is_finite() || !(0.0..=2.0).contains(&self.velocity_gain) {
            return Err(ModelValidationError::InvalidLSystemParam {
                field: "velocity_gain",
                value: self.velocity_gain,
            });
        }
        if self.max_expanded_symbols == 0
            || self.max_expanded_symbols > MAX_LSYSTEM_EXPANDED_SYMBOLS
        {
            return Err(ModelValidationError::InvalidLSystemMaxSymbols {
                max_symbols: self.max_expanded_symbols,
                limit: MAX_LSYSTEM_EXPANDED_SYMBOLS,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LSystemGrammarSpec {
    pub axiom: String,
    #[serde(default)]
    pub rules: Vec<LSystemRule>,
    pub depth: u8,
    #[serde(default)]
    pub turtle: LSystemTurtleParams,
}

impl Default for LSystemGrammarSpec {
    fn default() -> Self {
        Self {
            axiom: "F".to_string(),
            rules: vec![LSystemRule::new('F', "F[+F][-F]")],
            depth: 2,
            turtle: LSystemTurtleParams::default(),
        }
    }
}

impl LSystemGrammarSpec {
    pub const fn clamped_depth(depth: u8) -> u8 {
        if depth < 1 {
            1
        } else if depth > MAX_LSYSTEM_DEPTH {
            MAX_LSYSTEM_DEPTH
        } else {
            depth
        }
    }

    pub fn validate(&self) -> Result<(), ModelValidationError> {
        let axiom_symbols = self.axiom.chars().count();
        if axiom_symbols == 0 || axiom_symbols > MAX_LSYSTEM_EXPANDED_SYMBOLS {
            return Err(ModelValidationError::InvalidLSystemAxiom);
        }
        if self.rules.len() > MAX_LSYSTEM_RULES {
            return Err(ModelValidationError::TooManyLSystemRules {
                count: self.rules.len(),
                max: MAX_LSYSTEM_RULES,
            });
        }
        if self.depth == 0 || self.depth > MAX_LSYSTEM_DEPTH {
            return Err(ModelValidationError::InvalidLSystemDepth {
                depth: self.depth,
                min: 1,
                max: MAX_LSYSTEM_DEPTH,
            });
        }
        self.turtle.validate()?;
        for rule in &self.rules {
            rule.validate()?;
        }
        Ok(())
    }

    pub fn expand_bounded(&self) -> Result<String, ModelValidationError> {
        self.validate()?;
        let cap = self
            .turtle
            .max_expanded_symbols
            .min(MAX_LSYSTEM_EXPANDED_SYMBOLS);
        let mut active_rules: BTreeMap<char, &str> = BTreeMap::new();
        for rule in &self.rules {
            if rule.enabled {
                active_rules
                    .entry(rule.predecessor)
                    .or_insert(rule.successor.as_str());
            }
        }

        let mut current: String = self.axiom.chars().take(cap).collect();
        for _ in 0..self.depth {
            let mut next = String::new();
            let mut count = 0usize;
            for ch in current.chars() {
                if count >= cap {
                    break;
                }
                if let Some(replacement) = active_rules.get(&ch) {
                    for rep_ch in replacement.chars() {
                        if count >= cap {
                            break;
                        }
                        next.push(rep_ch);
                        count += 1;
                    }
                } else {
                    next.push(ch);
                    count += 1;
                }
            }
            current = next;
        }
        Ok(current)
    }
}
