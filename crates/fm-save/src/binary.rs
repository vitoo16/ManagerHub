use crate::DecodeError;

pub(crate) struct Reader<'a> {
    remaining: &'a [u8],
    error: DecodeError,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(bytes: &'a [u8], error: DecodeError) -> Self {
        Self {
            remaining: bytes,
            error,
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.remaining.is_empty()
    }

    pub(crate) fn take(&mut self, count: usize) -> Result<&'a [u8], DecodeError> {
        let (head, tail) = self.remaining.split_at_checked(count).ok_or(self.error)?;
        self.remaining = tail;
        Ok(head)
    }

    pub(crate) fn u16(&mut self) -> Result<u16, DecodeError> {
        Ok(u16::from_le_bytes(
            self.take(2)?.try_into().map_err(|_| self.error)?,
        ))
    }

    pub(crate) fn u32(&mut self) -> Result<u32, DecodeError> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().map_err(|_| self.error)?,
        ))
    }

    pub(crate) fn utf16(&mut self, count: usize, strict: bool) -> Result<String, DecodeError> {
        let length = count.checked_mul(2).ok_or(self.error)?;
        let units: Vec<u16> = self
            .take(length)?
            .chunks_exact(2)
            .map(|unit| u16::from_le_bytes([unit[0], unit[1]]))
            .collect();
        let units = units.strip_prefix(&[0xfeff]).unwrap_or(&units);
        if strict {
            String::from_utf16(units).map_err(|_| self.error)
        } else {
            Ok(String::from_utf16_lossy(units))
        }
    }
}
