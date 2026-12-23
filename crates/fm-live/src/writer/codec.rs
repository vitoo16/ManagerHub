//! Field memory-address resolution and raw byte encoding/decoding for the FM2013 Live Writer.

#[cfg(any(windows, test))]
use super::{LiveField, LiveMemoryPort, WriteError};
#[cfg(any(windows, test))]
use crate::ObjectAnchor;
#[cfg(any(windows, test))]
use crate::players::decode::{
    CA_OFFSET, PA_OFFSET, decode_ca_mode3, decode_pa_mode3, encode_ca_mode3, encode_pa_mode3,
};
#[cfg(any(windows, test))]
use crate::players::{AttributeDefinition, PositionDefinition};

/// Fixed-width raw byte representation of one FM2013 live scalar field (1 or 2 bytes).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RawFieldBytes {
    U8(u8),
    U16([u8; 2]),
}

impl RawFieldBytes {
    #[cfg(any(windows, test))]
    pub(crate) fn as_slice(&self) -> &[u8] {
        match self {
            Self::U8(byte) => std::slice::from_ref(byte),
            Self::U16(bytes) => bytes.as_slice(),
        }
    }
}

#[cfg(any(windows, test))]
pub(super) fn resolve_field_address(
    field: &LiveField,
    anchor: &ObjectAnchor,
    attributes: &[AttributeDefinition],
    positions: &[PositionDefinition],
) -> Result<u32, WriteError> {
    match field {
        LiveField::Attribute(key) => {
            let def = attributes
                .iter()
                .find(|a| a.key() == key)
                .ok_or_else(|| WriteError::UnsupportedField(key.clone()))?;
            anchor
                .attr
                .checked_add(def.offset())
                .ok_or_else(|| WriteError::MemoryRegionInvalid(field.clone()))
        }
        LiveField::Position(code) => {
            let def = positions
                .iter()
                .find(|p| p.native_code() == code)
                .ok_or_else(|| WriteError::UnsupportedField(format!("pos:{code}")))?;
            anchor
                .attr
                .checked_add(def.offset())
                .ok_or_else(|| WriteError::MemoryRegionInvalid(field.clone()))
        }
        LiveField::CurrentAbility => anchor
            .base
            .checked_add(CA_OFFSET)
            .ok_or_else(|| WriteError::MemoryRegionInvalid(field.clone())),
        LiveField::PotentialAbility => anchor
            .base
            .checked_add(PA_OFFSET)
            .ok_or_else(|| WriteError::MemoryRegionInvalid(field.clone())),
    }
}

#[cfg(any(windows, test))]
pub(super) fn read_decoded_field(
    port: &mut impl LiveMemoryPort,
    field: &LiveField,
    address: u32,
) -> Option<(i32, RawFieldBytes)> {
    match field {
        LiveField::Attribute(_) => {
            let mut raw = [0u8; 1];
            port.read_bytes(address, &mut raw).then(|| {
                let display = i32::from(((raw[0].saturating_add(2)) / 5).max(1));
                (display, RawFieldBytes::U8(raw[0]))
            })
        }
        LiveField::Position(_) => {
            let mut raw = [0u8; 1];
            port.read_bytes(address, &mut raw)
                .then(|| (i32::from(raw[0]), RawFieldBytes::U8(raw[0])))
        }
        LiveField::CurrentAbility => {
            let mut raw = [0u8; 2];
            port.read_bytes(address, &mut raw).then(|| {
                let decoded = decode_ca_mode3(u16::from_le_bytes(raw), address);
                (i32::from(decoded), RawFieldBytes::U16(raw))
            })
        }
        LiveField::PotentialAbility => {
            let mut raw = [0u8; 2];
            port.read_bytes(address, &mut raw).then(|| {
                let decoded = decode_pa_mode3(u16::from_le_bytes(raw), address);
                (i32::from(decoded), RawFieldBytes::U16(raw))
            })
        }
    }
}

#[cfg(any(windows, test))]
pub(super) fn encode_field_value(
    field: &LiveField,
    value: i32,
    address: u32,
) -> Result<RawFieldBytes, WriteError> {
    if !field.valid_range().contains(&value) {
        return Err(WriteError::OutOfRange {
            field: field.clone(),
            value,
        });
    }
    Ok(match field {
        LiveField::Attribute(_) => {
            RawFieldBytes::U8(((value as u8).saturating_mul(5)).clamp(1, 100))
        }
        LiveField::Position(_) => RawFieldBytes::U8(value as u8),
        LiveField::CurrentAbility => {
            RawFieldBytes::U16(encode_ca_mode3(value as i16, address).to_le_bytes())
        }
        LiveField::PotentialAbility => {
            RawFieldBytes::U16(encode_pa_mode3(value as i16, address).to_le_bytes())
        }
    })
}
