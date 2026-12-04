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

    #[cfg(feature = "writer-candidate")]
    pub(crate) fn remaining_len(&self) -> usize {
        self.remaining.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.remaining.is_empty()
    }

    pub(crate) fn take(&mut self, count: usize) -> Result<&'a [u8], DecodeError> {
        let (head, tail) = self.remaining.split_at_checked(count).ok_or(self.error)?;
        self.remaining = tail;
        Ok(head)
    }

    pub(crate) fn u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.take(1)?[0])
    }
    pub(crate) fn i8(&mut self) -> Result<i8, DecodeError> {
        Ok(self.u8()? as i8)
    }
    pub(crate) fn i16(&mut self) -> Result<i16, DecodeError> {
        Ok(self.u16()? as i16)
    }
    pub(crate) fn i32(&mut self) -> Result<i32, DecodeError> {
        Ok(self.u32()? as i32)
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

    fn si_string_count(&mut self) -> Result<usize, DecodeError> {
        let count = self.u32()? as usize;
        if count > 100_000 {
            return Err(DecodeError::SizeLimitExceeded);
        }
        Ok(count)
    }
    fn si_terminator(&mut self, count: usize) -> Result<(), DecodeError> {
        if count > 0 && self.u16()? != 0 {
            return Err(self.error);
        }
        Ok(())
    }
    pub(crate) fn si_string(&mut self) -> Result<String, DecodeError> {
        let count = self.si_string_count()?;
        let value = self.utf16(count, false)?;
        self.si_terminator(count)?;
        Ok(value)
    }
    pub(crate) fn skip_si_string(&mut self) -> Result<(), DecodeError> {
        let count = self.si_string_count()?;
        self.take(count * 2)?;
        self.si_terminator(count)
    }

    pub(crate) fn utf16(&mut self, count: usize, strict: bool) -> Result<String, DecodeError> {
        let length = count.checked_mul(2).ok_or(self.error)?;
        let units: Vec<u16> = self
            .take(length)?
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(u16::from_le_bytes)
            .collect();
        let units = units.strip_prefix(&[0xfeff]).unwrap_or(&units);
        if strict {
            String::from_utf16(units).map_err(|_| self.error)
        } else {
            Ok(String::from_utf16_lossy(units))
        }
    }
}
