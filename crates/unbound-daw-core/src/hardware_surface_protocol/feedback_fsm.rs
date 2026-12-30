use std::collections::{BTreeMap, BTreeSet};

use crate::hardware_surface_protocol::calibration::{
    normalized_to_raw, validate_curve, within_deadband,
};
use crate::hardware_surface_protocol::hui_codec::{
    HuiDecoderState, decode_hui_midi_bytes, encode_hui_fader_9bit, encode_hui_led, encode_hui_ping,
};
use crate::hardware_surface_protocol::mcu_codec::{
    MCU_SCRIBBLE_LEN, build_scribble_diff_frames, decode_mcu_midi_bytes, encode_led_note,
    encode_pitch_bend_fader,
};
use crate::hardware_surface_protocol::osc_codec::{
    decode_osc_datagram, encode_osc_message_f32, encode_osc_message_i32,
};
use crate::hardware_surface_protocol::persistence::{export_config_json, import_config_json};
use crate::hardware_surface_protocol::types::{
    FaderCalibrationCurve, SurfaceControlTarget, SurfaceInboundEvent, SurfaceOutboundFrame,
    SurfaceProtocolConfig, SurfaceProtocolError, SurfaceProtocolKind,
};

pub struct BidirectionalSurfaceFsm {
    config: SurfaceProtocolConfig,
    touched_strips: BTreeSet<u8>,
    last_inbound_ms: BTreeMap<SurfaceControlTarget, u64>,
    last_sent_fader_raw: BTreeMap<u8, u16>,
    scribble_upper_cache: [u8; MCU_SCRIBBLE_LEN],
    scribble_lower_cache: [u8; MCU_SCRIBBLE_LEN],
    hui_online: bool,
    last_hui_ping_ms: u64,
    hui_decoder: HuiDecoderState,
    default_curve: FaderCalibrationCurve,
}

impl BidirectionalSurfaceFsm {
    pub fn new(config: SurfaceProtocolConfig) -> Result<Self, SurfaceProtocolError> {
        for curve in config.calibrations.values() {
            validate_curve(curve)?;
        }
        Ok(Self {
            config,
            touched_strips: BTreeSet::new(),
            last_inbound_ms: BTreeMap::new(),
            last_sent_fader_raw: BTreeMap::new(),
            scribble_upper_cache: [b' '; MCU_SCRIBBLE_LEN],
            scribble_lower_cache: [b' '; MCU_SCRIBBLE_LEN],
            hui_online: false,
            last_hui_ping_ms: 0,
            hui_decoder: HuiDecoderState::default(),
            default_curve: FaderCalibrationCurve::default(),
        })
    }

    pub fn config(&self) -> &SurfaceProtocolConfig {
        &self.config
    }

    pub fn ingest_midi_bytes(
        &mut self,
        bytes: &[u8],
        now_ms: u64,
    ) -> Result<Vec<SurfaceInboundEvent>, SurfaceProtocolError> {
        let events = match self.config.protocol {
            SurfaceProtocolKind::MackieControlUniversal => {
                decode_mcu_midi_bytes(bytes, &self.config.calibrations)?
            }
            SurfaceProtocolKind::ProToolsHui => decode_hui_midi_bytes(
                &mut self.hui_decoder,
                bytes,
                now_ms,
                &self.config.calibrations,
            )?,
            SurfaceProtocolKind::OpenSoundControl11 => {
                return Err(SurfaceProtocolError::MalformedMidiFrame);
            }
        };
        for event in &events {
            match event {
                SurfaceInboundEvent::FaderMoved { strip_index, .. } => {
                    let target = if *strip_index == 8 {
                        SurfaceControlTarget::MasterFader
                    } else {
                        SurfaceControlTarget::TrackFader {
                            strip_index: *strip_index,
                        }
                    };
                    self.last_inbound_ms.insert(target, now_ms);
                }
                SurfaceInboundEvent::FaderTouched {
                    strip_index,
                    touched,
                } => {
                    if *touched {
                        self.touched_strips.insert(*strip_index);
                    } else {
                        self.touched_strips.remove(strip_index);
                    }
                }
                SurfaceInboundEvent::EncoderTurned { strip_index, .. } => {
                    let target = if *strip_index == 0xFF {
                        SurfaceControlTarget::JogWheelDelta
                    } else {
                        SurfaceControlTarget::TrackPanEncoder {
                            strip_index: *strip_index,
                        }
                    };
                    self.last_inbound_ms.insert(target, now_ms);
                }
                SurfaceInboundEvent::ButtonPressed { target, .. } => {
                    self.last_inbound_ms.insert(*target, now_ms);
                }
                SurfaceInboundEvent::HuiPingAck { timestamp_ms } => {
                    self.hui_online = true;
                    self.last_hui_ping_ms = *timestamp_ms;
                }
                SurfaceInboundEvent::OscParameterWrite { .. } => {}
            }
        }
        Ok(events)
    }

    pub fn ingest_osc_datagram(
        &mut self,
        bytes: &[u8],
        now_ms: u64,
    ) -> Result<Vec<SurfaceInboundEvent>, SurfaceProtocolError> {
        let events = decode_osc_datagram(bytes, &self.config.osc_address_prefix)?;
        for event in &events {
            if let SurfaceInboundEvent::OscParameterWrite { address, .. } = event
                && let Some(strip_index) =
                    parse_osc_fader_strip(address, &self.config.osc_address_prefix)
            {
                self.last_inbound_ms
                    .insert(SurfaceControlTarget::TrackFader { strip_index }, now_ms);
            }
        }
        Ok(events)
    }

    pub fn sync_host_fader(
        &mut self,
        strip_index: u8,
        normalized: f32,
        now_ms: u64,
    ) -> Vec<SurfaceOutboundFrame> {
        if self.touched_strips.contains(&strip_index) {
            return Vec::new();
        }
        let target = if strip_index == 8 {
            SurfaceControlTarget::MasterFader
        } else {
            SurfaceControlTarget::TrackFader { strip_index }
        };
        if let Some(&last_ms) = self.last_inbound_ms.get(&target)
            && now_ms.saturating_sub(last_ms) < self.config.echo_suppression_ms
        {
            return Vec::new();
        }
        let curve = self
            .config
            .calibrations
            .get(&strip_index)
            .unwrap_or(&self.default_curve);
        let Ok(raw_14bit) = normalized_to_raw(curve, normalized) else {
            return Vec::new();
        };
        if let Some(&prev_raw) = self.last_sent_fader_raw.get(&strip_index)
            && (prev_raw == raw_14bit || within_deadband(curve, prev_raw, raw_14bit))
        {
            return Vec::new();
        }
        let frames = match self.config.protocol {
            SurfaceProtocolKind::MackieControlUniversal => {
                match encode_pitch_bend_fader(strip_index, raw_14bit) {
                    Ok(frame) => vec![frame],
                    Err(_) => return Vec::new(),
                }
            }
            SurfaceProtocolKind::ProToolsHui => {
                match encode_hui_fader_9bit(strip_index, raw_14bit) {
                    Ok(frames) => frames,
                    Err(_) => return Vec::new(),
                }
            }
            SurfaceProtocolKind::OpenSoundControl11 => {
                let address = format!(
                    "{}/strip/{}/fader",
                    self.config.osc_address_prefix, strip_index
                );
                vec![encode_osc_message_f32(&address, normalized.clamp(0.0, 1.0))]
            }
        };
        self.last_sent_fader_raw.insert(strip_index, raw_14bit);
        frames
    }

    pub fn sync_host_led(
        &mut self,
        target: SurfaceControlTarget,
        active: bool,
    ) -> Vec<SurfaceOutboundFrame> {
        match self.config.protocol {
            SurfaceProtocolKind::MackieControlUniversal => {
                encode_led_note(target, active).into_iter().collect()
            }
            SurfaceProtocolKind::ProToolsHui => encode_hui_led(target, active),
            SurfaceProtocolKind::OpenSoundControl11 => {
                let address = format!(
                    "{}/led/{}",
                    self.config.osc_address_prefix,
                    osc_led_suffix(target)
                );
                vec![encode_osc_message_i32(&address, i32::from(active))]
            }
        }
    }

    pub fn sync_scribble_strip(
        &mut self,
        strip_index: u8,
        upper_7chars: &str,
        lower_7chars: &str,
    ) -> Vec<SurfaceOutboundFrame> {
        build_scribble_diff_frames(
            &mut self.scribble_upper_cache,
            &mut self.scribble_lower_cache,
            strip_index,
            upper_7chars,
            lower_7chars,
        )
    }

    pub fn tick_heartbeat(&mut self, now_ms: u64) -> Vec<SurfaceOutboundFrame> {
        if self.config.protocol != SurfaceProtocolKind::ProToolsHui {
            return Vec::new();
        }
        let timeout_ms = self.config.hui_ping_interval_ms.saturating_mul(3);
        if self.hui_online && now_ms.saturating_sub(self.last_hui_ping_ms) > timeout_ms {
            self.hui_online = false;
        }
        vec![encode_hui_ping()]
    }

    pub fn is_strip_touched(&self, strip_index: u8) -> bool {
        self.touched_strips.contains(&strip_index)
    }

    pub fn is_hui_online(&self) -> bool {
        self.hui_online
    }

    pub fn export_extra_field_json(&self) -> Result<String, SurfaceProtocolError> {
        export_config_json(&self.config)
    }

    pub fn import_extra_field_json(
        raw: &str,
    ) -> Result<SurfaceProtocolConfig, SurfaceProtocolError> {
        import_config_json(raw)
    }
}

fn parse_osc_fader_strip(address: &str, prefix: &str) -> Option<u8> {
    let rest = if prefix.is_empty() {
        address
    } else {
        address.strip_prefix(prefix)?
    };
    let inner = rest.strip_prefix("/strip/")?.strip_suffix("/fader")?;
    inner.parse::<u8>().ok()
}

fn osc_led_suffix(target: SurfaceControlTarget) -> String {
    match target {
        SurfaceControlTarget::TrackMuteLed { strip_index } => format!("strip/{strip_index}/mute"),
        SurfaceControlTarget::TrackSoloLed { strip_index } => format!("strip/{strip_index}/solo"),
        SurfaceControlTarget::TrackRecArmLed { strip_index } => format!("strip/{strip_index}/rec"),
        SurfaceControlTarget::TrackSelectLed { strip_index } => {
            format!("strip/{strip_index}/select")
        }
        SurfaceControlTarget::TransportPlay => String::from("transport/play"),
        SurfaceControlTarget::TransportStop => String::from("transport/stop"),
        SurfaceControlTarget::TransportRecord => String::from("transport/record"),
        SurfaceControlTarget::TransportCycle => String::from("transport/cycle"),
        SurfaceControlTarget::BankShiftLeft => String::from("bank/left"),
        SurfaceControlTarget::BankShiftRight => String::from("bank/right"),
        SurfaceControlTarget::TrackFader { strip_index } => format!("strip/{strip_index}/fader"),
        SurfaceControlTarget::TrackPanEncoder { strip_index } => {
            format!("strip/{strip_index}/pan")
        }
        SurfaceControlTarget::MasterFader => String::from("master/fader"),
        SurfaceControlTarget::JogWheelDelta => String::from("jog"),
    }
}
