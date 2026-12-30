use super::codec;
use super::relay_dag;
use super::types::{
    InterpSessionError, InterpSessionModel, MAX_OPEN_MICS_LIMIT, MicState, SeatRole,
    SessionArbitrator, active_live_seat_ids,
};
use std::collections::BTreeMap;

fn remove_from_queue(model: &mut InterpSessionModel, seat_id: u16) {
    model.request_queue.retain(|id| *id != seat_id);
}

fn promote_next_from_queue(model: &mut InterpSessionModel) -> Option<u16> {
    if model.chairman_override_active {
        return None;
    }
    let live_count = active_live_seat_ids(model).len();
    if live_count >= model.max_open_mics {
        return None;
    }
    while let Some(candidate_id) = model.request_queue.pop_front() {
        if let Some(seat) = model.seats.get_mut(&candidate_id)
            && seat.mic_state == MicState::Queued
        {
            seat.mic_state = MicState::Live;
            seat.elapsed_secs = 0;
            return Some(candidate_id);
        }
    }
    None
}

impl SessionArbitrator for InterpSessionModel {
    fn request_floor(&mut self, seat_id: u16) -> Result<MicState, InterpSessionError> {
        if self.max_open_mics == 0 || self.max_open_mics > MAX_OPEN_MICS_LIMIT {
            return Err(InterpSessionError::InvalidOpenMicLimit(self.max_open_mics));
        }
        let (role, current_state) = self
            .seats
            .get(&seat_id)
            .map(|seat| (seat.role, seat.mic_state))
            .ok_or(InterpSessionError::SeatNotFound(seat_id))?;

        if matches!(current_state, MicState::Live | MicState::PriorityOverride) {
            return Ok(current_state);
        }

        if self.chairman_override_active && role != SeatRole::Chairman {
            if !self.request_queue.contains(&seat_id) {
                self.request_queue.push_back(seat_id);
            }
            if let Some(seat) = self.seats.get_mut(&seat_id) {
                seat.mic_state = MicState::MutedByChairman;
            }
            return Ok(MicState::MutedByChairman);
        }

        let live_count = active_live_seat_ids(self).len();
        if live_count < self.max_open_mics {
            remove_from_queue(self, seat_id);
            if let Some(seat) = self.seats.get_mut(&seat_id) {
                seat.mic_state = MicState::Live;
                seat.elapsed_secs = 0;
            }
            Ok(MicState::Live)
        } else {
            if !self.request_queue.contains(&seat_id) {
                self.request_queue.push_back(seat_id);
            }
            if let Some(seat) = self.seats.get_mut(&seat_id) {
                seat.mic_state = MicState::Queued;
            }
            Ok(MicState::Queued)
        }
    }

    fn release_floor(&mut self, seat_id: u16) -> Result<Option<u16>, InterpSessionError> {
        let seat = self
            .seats
            .get_mut(&seat_id)
            .ok_or(InterpSessionError::SeatNotFound(seat_id))?;
        let was_override = seat.mic_state == MicState::PriorityOverride;
        seat.mic_state = MicState::Off;
        seat.elapsed_secs = 0;
        remove_from_queue(self, seat_id);
        if was_override {
            self.chairman_override_active = false;
        }
        Ok(promote_next_from_queue(self))
    }

    fn trigger_chairman_override(
        &mut self,
        chairman_seat_id: u16,
        active: bool,
    ) -> Result<usize, InterpSessionError> {
        let role = self
            .seats
            .get(&chairman_seat_id)
            .map(|seat| seat.role)
            .ok_or(InterpSessionError::SeatNotFound(chairman_seat_id))?;
        if role != SeatRole::Chairman {
            return Err(InterpSessionError::ChairmanPrivilegeRequired(
                chairman_seat_id,
            ));
        }

        if active {
            self.chairman_override_active = true;
            let mut muted_count = 0usize;
            for (id, seat) in &mut self.seats {
                if *id == chairman_seat_id {
                    seat.mic_state = MicState::PriorityOverride;
                    seat.elapsed_secs = 0;
                } else if seat.role != SeatRole::Chairman && seat.mic_state == MicState::Live {
                    seat.mic_state = MicState::MutedByChairman;
                    muted_count += 1;
                }
            }
            remove_from_queue(self, chairman_seat_id);
            Ok(muted_count)
        } else {
            self.chairman_override_active = false;
            if let Some(chair) = self.seats.get_mut(&chairman_seat_id) {
                chair.mic_state = MicState::Off;
                chair.elapsed_secs = 0;
            }
            let mut live_count = active_live_seat_ids(self).len();
            let mut restored_count = 0usize;
            let muted_ids: Vec<u16> = self
                .seats
                .iter()
                .filter(|(_, seat)| seat.mic_state == MicState::MutedByChairman)
                .map(|(id, _)| *id)
                .collect();
            for id in muted_ids {
                if live_count < self.max_open_mics {
                    if let Some(seat) = self.seats.get_mut(&id) {
                        seat.mic_state = MicState::Live;
                        live_count += 1;
                        restored_count += 1;
                    }
                    remove_from_queue(self, id);
                } else {
                    if let Some(seat) = self.seats.get_mut(&id) {
                        seat.mic_state = MicState::Queued;
                    }
                    if !self.request_queue.contains(&id) {
                        self.request_queue.push_front(id);
                    }
                }
            }
            Ok(restored_count)
        }
    }

    fn advance_speaker_clocks(&mut self, delta_secs: u32) -> Vec<u16> {
        let mut timed_out = Vec::new();
        for (id, seat) in &mut self.seats {
            if seat.mic_state == MicState::Live {
                seat.elapsed_secs = seat.elapsed_secs.saturating_add(delta_secs);
                if seat.time_limit_secs > 0 && seat.elapsed_secs >= seat.time_limit_secs {
                    seat.mic_state = MicState::Off;
                    seat.elapsed_secs = 0;
                    timed_out.push(*id);
                }
            }
        }
        while promote_next_from_queue(self).is_some() {}
        timed_out
    }

    fn validate_relay_dag(
        &self,
        max_hops: usize,
    ) -> Result<BTreeMap<u8, usize>, InterpSessionError> {
        relay_dag::validate_relay_dag_impl(self, max_hops)
    }

    fn recompute_checksum(&mut self) -> Result<u64, InterpSessionError> {
        codec::recompute_checksum_impl(self)
    }

    fn verify_checksum(&self) -> Result<(), InterpSessionError> {
        codec::verify_checksum_impl(self)
    }

    fn export_extra_field_json(&self) -> Result<String, InterpSessionError> {
        codec::export_extra_field_json_impl(self)
    }

    fn import_extra_field_json(payload: &str) -> Result<InterpSessionModel, InterpSessionError> {
        codec::import_extra_field_json_impl(payload)
    }
}
