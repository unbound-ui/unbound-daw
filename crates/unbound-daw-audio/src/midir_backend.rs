use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use midir::{Ignore, MidiInput, MidiInputConnection};
use unbound_daw_core::midi_record::MidiPortDescriptor;
use unbound_daw_core::patch::NonEmptyString;

use crate::midi_input::{MidiInputEvent, MidiInputProducer};
use crate::midi_ports::{MidiBackendKind, MidiInputPort, MidiPortBackend, MidiPortError};

const MIDI_CLIENT_ENUM_NAME: &str = "unbound-daw-midi-enum";
const MIDI_CLIENT_INPUT_NAME: &str = "unbound-daw-midi-in";

pub struct MidirBackend {
    client_name: String,
}

impl Default for MidirBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl MidirBackend {
    pub fn new() -> Self {
        Self {
            client_name: MIDI_CLIENT_INPUT_NAME.to_owned(),
        }
    }

    pub fn with_client_name(client_name: impl Into<String>) -> Self {
        Self {
            client_name: client_name.into(),
        }
    }
}

pub struct MidirInputPort {
    descriptor: MidiPortDescriptor,
    connection: Option<MidiInputConnection<()>>,
    connected: Arc<AtomicBool>,
    dropped_queue_full: Arc<AtomicU64>,
}

impl MidiInputPort for MidirInputPort {
    fn descriptor(&self) -> &MidiPortDescriptor {
        &self.descriptor
    }

    fn is_connected(&self) -> bool {
        self.connection.is_some() && self.connected.load(Ordering::Acquire)
    }

    fn dropped_queue_full(&self) -> u64 {
        self.dropped_queue_full.load(Ordering::Acquire)
    }

    fn close(mut self: Box<Self>) {
        self.connected.store(false, Ordering::Release);
        if let Some(conn) = self.connection.take() {
            conn.close();
        }
    }
}

impl Drop for MidirInputPort {
    fn drop(&mut self) {
        self.connected.store(false, Ordering::Release);
        if let Some(conn) = self.connection.take() {
            conn.close();
        }
    }
}

impl MidiPortBackend for MidirBackend {
    fn backend_kind(&self) -> MidiBackendKind {
        MidiBackendKind::NativeHardware
    }

    fn list_input_ports(&self) -> Result<Vec<MidiPortDescriptor>, MidiPortError> {
        let mut midi_in = MidiInput::new(MIDI_CLIENT_ENUM_NAME)
            .map_err(|e| MidiPortError::BackendInit(e.to_string()))?;
        midi_in.ignore(Ignore::SysexAndTime);

        let ports = midi_in.ports();
        let mut out = Vec::with_capacity(ports.len());
        for (idx, port) in ports.iter().enumerate() {
            let raw_name = midi_in
                .port_name(port)
                .unwrap_or_else(|_| format!("MIDI Input {}", idx + 1));
            let trimmed_name = raw_name.trim();
            let display_str = if trimmed_name.is_empty() {
                format!("MIDI Input {}", idx + 1)
            } else {
                trimmed_name.to_owned()
            };
            let port_id_str = format!("hw:{idx}:{display_str}");
            let Ok(port_id) = NonEmptyString::new(port_id_str) else {
                continue;
            };
            let Ok(name) = NonEmptyString::new(display_str) else {
                continue;
            };
            out.push(MidiPortDescriptor {
                port_id,
                name,
                is_virtual: false,
                connected: false,
            });
        }
        out.sort_by(|a, b| a.port_id.as_str().cmp(b.port_id.as_str()));
        Ok(out)
    }

    fn open_input_port(
        &mut self,
        port_id: &str,
        mut producer: MidiInputProducer,
    ) -> Result<Box<dyn MidiInputPort>, MidiPortError> {
        let mut midi_in = MidiInput::new(&self.client_name)
            .map_err(|e| MidiPortError::BackendInit(e.to_string()))?;
        midi_in.ignore(Ignore::SysexAndTime);

        let ports = midi_in.ports();
        let mut matched: Option<(midir::MidiInputPort, MidiPortDescriptor)> = None;
        for (idx, port) in ports.into_iter().enumerate() {
            let raw_name = midi_in
                .port_name(&port)
                .unwrap_or_else(|_| format!("MIDI Input {}", idx + 1));
            let trimmed_name = raw_name.trim();
            let display_str = if trimmed_name.is_empty() {
                format!("MIDI Input {}", idx + 1)
            } else {
                trimmed_name.to_owned()
            };
            let candidate_id = format!("hw:{idx}:{display_str}");
            if candidate_id == port_id {
                let id_ne = NonEmptyString::new(candidate_id)
                    .map_err(|e| MidiPortError::InvalidDescriptor(e.to_string()))?;
                let name_ne = NonEmptyString::new(display_str)
                    .map_err(|e| MidiPortError::InvalidDescriptor(e.to_string()))?;
                matched = Some((
                    port,
                    MidiPortDescriptor {
                        port_id: id_ne,
                        name: name_ne,
                        is_virtual: false,
                        connected: true,
                    },
                ));
                break;
            }
        }

        let (port, descriptor) =
            matched.ok_or_else(|| MidiPortError::PortNotFound(port_id.to_owned()))?;
        let connected = Arc::new(AtomicBool::new(true));
        let dropped_queue_full = Arc::new(AtomicU64::new(0));
        let dropped_cb = Arc::clone(&dropped_queue_full);

        let connection = midi_in
            .connect(
                &port,
                &self.client_name,
                move |_timestamp_us, message, _| {
                    if message.is_empty() {
                        return;
                    }
                    let short = [
                        message[0],
                        message.get(1).copied().unwrap_or(0),
                        message.get(2).copied().unwrap_or(0),
                    ];
                    if let Some(ev) = MidiInputEvent::from_short_bytes(short, 0)
                        && producer.push(ev).is_err()
                    {
                        dropped_cb.fetch_add(1, Ordering::AcqRel);
                    }
                },
                (),
            )
            .map_err(|e| MidiPortError::OpenFailed {
                port_id: port_id.to_owned(),
                reason: e.to_string(),
            })?;

        Ok(Box::new(MidirInputPort {
            descriptor,
            connection: Some(connection),
            connected,
            dropped_queue_full,
        }))
    }
}
