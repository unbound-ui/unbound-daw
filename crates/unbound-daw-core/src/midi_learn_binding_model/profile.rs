use std::collections::BTreeMap;

use super::curve;
use super::types::{
    BankId, BindingConflict, BindingId, ControlBinding, LearnSessionState, MAX_BINDINGS_PER_BANK,
    MIDI_LEARN_BINDING_SCHEMA_VERSION, MidiLearnError, MidiLearnProfile, MidiSignalKey,
    ResponseCurve,
};

const MAX_MIDI_CHANNEL: u8 = 15;

impl MidiLearnProfile {
    pub fn new(profile_name: impl Into<String>) -> Self {
        let default_bank = BankId(0);
        let mut banks = BTreeMap::new();
        banks.insert(default_bank, String::from("默认 Bank"));
        Self {
            schema_version: MIDI_LEARN_BINDING_SCHEMA_VERSION,
            profile_name: profile_name.into(),
            active_bank: default_bank,
            banks,
            bindings: BTreeMap::new(),
            learn_state: LearnSessionState::Idle,
        }
    }

    pub fn arm_learn(&mut self, bank_id: BankId, now_ms: u64) -> Result<(), MidiLearnError> {
        if !self.banks.contains_key(&bank_id) {
            return Err(MidiLearnError::UnknownBank(bank_id));
        }
        self.learn_state = LearnSessionState::Armed {
            bank_id,
            awaiting_since_ms: now_ms,
        };
        Ok(())
    }

    pub fn cancel_learn(&mut self) {
        self.learn_state = LearnSessionState::Idle;
    }

    pub fn ingest_signal(
        &mut self,
        signal: MidiSignalKey,
    ) -> Result<LearnSessionState, MidiLearnError> {
        if signal.channel > MAX_MIDI_CHANNEL {
            return Err(MidiLearnError::InvalidChannel(signal.channel));
        }
        let bank_id = match self.learn_state {
            LearnSessionState::Armed { bank_id, .. } => bank_id,
            _ => return Err(MidiLearnError::InvalidLearnState),
        };
        if let Some(conflict) = self.find_conflicts(bank_id, signal) {
            self.learn_state = LearnSessionState::ConflictPending {
                existing: conflict.existing_id,
                candidate: signal,
            };
        } else {
            self.learn_state = LearnSessionState::Captured {
                bank_id,
                candidate: signal,
            };
        }
        Ok(self.learn_state)
    }

    pub fn commit_binding(
        &mut self,
        binding: ControlBinding,
        replace_conflict: bool,
    ) -> Result<Option<BindingId>, MidiLearnError> {
        if binding.signal.channel > MAX_MIDI_CHANNEL {
            return Err(MidiLearnError::InvalidChannel(binding.signal.channel));
        }
        if !self.banks.contains_key(&binding.bank_id) {
            return Err(MidiLearnError::UnknownBank(binding.bank_id));
        }
        if binding.min_permille > binding.max_permille {
            return Err(MidiLearnError::InvalidRange {
                min: binding.min_permille,
                max: binding.max_permille,
            });
        }
        let conflict = self
            .find_conflicts(binding.bank_id, binding.signal)
            .filter(|found| found.existing_id != binding.id);
        if !replace_conflict {
            if let Some(found) = &conflict {
                return Err(MidiLearnError::SignalConflict(found.clone()));
            }
        }
        let is_new_id = !self.bindings.contains_key(&binding.id);
        if is_new_id && conflict.is_none() {
            let bank_count = self
                .bindings
                .values()
                .filter(|item| item.bank_id == binding.bank_id)
                .count();
            if bank_count >= MAX_BINDINGS_PER_BANK {
                return Err(MidiLearnError::BindingLimitExceeded);
            }
        }
        let replaced = if let Some(found) = conflict {
            self.bindings.remove(&found.existing_id);
            Some(found.existing_id)
        } else {
            None
        };
        self.bindings.insert(binding.id, binding);
        self.learn_state = LearnSessionState::Idle;
        Ok(replaced)
    }

    pub fn remove_binding(&mut self, id: BindingId) -> Result<ControlBinding, MidiLearnError> {
        let removed = self
            .bindings
            .remove(&id)
            .ok_or(MidiLearnError::UnknownBinding(id))?;
        if matches!(
            self.learn_state,
            LearnSessionState::ConflictPending { existing, .. } if existing == id
        ) {
            self.learn_state = LearnSessionState::Idle;
        }
        Ok(removed)
    }

    pub fn switch_bank(&mut self, bank_id: BankId) -> Result<(), MidiLearnError> {
        if !self.banks.contains_key(&bank_id) {
            return Err(MidiLearnError::UnknownBank(bank_id));
        }
        self.active_bank = bank_id;
        Ok(())
    }

    pub fn find_conflicts(
        &self,
        bank_id: BankId,
        signal: MidiSignalKey,
    ) -> Option<BindingConflict> {
        self.bindings
            .values()
            .find(|item| item.bank_id == bank_id && item.signal == signal)
            .map(|item| BindingConflict {
                existing_id: item.id,
                signal: item.signal,
                bank_id: item.bank_id,
                existing_target: item.target_param_path.clone(),
            })
    }

    pub fn evaluate_curve(raw_14bit: u16, curve: ResponseCurve, invert: bool) -> i32 {
        curve::evaluate_curve(raw_14bit, curve, invert)
    }

    pub fn to_deterministic_json(&self) -> Result<String, MidiLearnError> {
        serde_json::to_string(self).map_err(|_| MidiLearnError::InvalidLearnState)
    }
}
