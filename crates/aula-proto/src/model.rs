use crate::packet::Command;
use crate::packet::Packet;

const MODEL_BYTE: usize = 10;

/// Keyboard model, from the model ID query.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    F75,
    F99,
    Unknown(u8),
}

impl Model {
    pub fn from_id(id: u8) -> Self {
        match id {
            0xCD => Model::F75,
            0xA4 => Model::F99,
            id => Model::Unknown(id),
        }
    }

    /// Reads the model from a reply to [`model_query`]. `None` if the packet is not that reply.
    pub fn from_reply(reply: &Packet) -> Option<Self> {
        (reply.command() == Command::ModelId).then(|| Model::from_id(reply.bytes()[MODEL_BYTE]))
    }
}

/// The read-only model ID query.
pub fn model_query() -> Packet {
    Packet::new(Command::ModelId, 1, 0, 0, &[])
}
