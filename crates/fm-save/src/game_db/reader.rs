use std::sync::atomic::{AtomicBool, Ordering};

use crate::{DecodeError, binary::Reader};

const MAX_RECORDS: i64 = 2_000_000;
const MAX_NESTING: u8 = 32;

pub(super) struct GameReader<'a> {
    input: Reader<'a>,
    cancel: &'a AtomicBool,
    depth: u8,
    pub(super) ver: i64,
}

impl<'a> GameReader<'a> {
    pub(super) fn new(bytes: &'a [u8], cancel: &'a AtomicBool) -> Self {
        Self {
            input: Reader::new(bytes, DecodeError::CorruptDatabase),
            cancel,
            depth: 0,
            ver: 0,
        }
    }

    fn check_cancel(&self) -> Result<(), DecodeError> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(DecodeError::Cancelled);
        }
        Ok(())
    }
    pub(super) fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        self.check_cancel()?;
        self.input.take(n)
    }
    #[cfg(feature = "writer-candidate")]
    pub(super) fn remaining_len(&self) -> usize {
        self.input.remaining_len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.input.is_empty()
    }

    pub(super) fn skip(&mut self, n: i64) -> Result<(), DecodeError> {
        self.take(usize::try_from(n).map_err(|_| DecodeError::CorruptDatabase)?)?;
        Ok(())
    }

    pub(super) fn u8(&mut self) -> Result<i64, DecodeError> {
        self.check_cancel()?;
        Ok(i64::from(self.input.u8()?))
    }
    pub(super) fn i8(&mut self) -> Result<i64, DecodeError> {
        self.check_cancel()?;
        Ok(i64::from(self.input.i8()?))
    }
    pub(super) fn u16(&mut self) -> Result<i64, DecodeError> {
        self.check_cancel()?;
        Ok(i64::from(self.input.u16()?))
    }
    pub(super) fn i16(&mut self) -> Result<i64, DecodeError> {
        self.check_cancel()?;
        Ok(i64::from(self.input.i16()?))
    }
    pub(super) fn u32(&mut self) -> Result<i64, DecodeError> {
        self.check_cancel()?;
        Ok(i64::from(self.input.u32()?))
    }
    pub(super) fn i32(&mut self) -> Result<i64, DecodeError> {
        self.check_cancel()?;
        Ok(i64::from(self.input.i32()?))
    }
    pub(super) fn f32(&mut self) -> Result<f64, DecodeError> {
        let bytes = self
            .take(4)?
            .try_into()
            .map_err(|_| DecodeError::CorruptDatabase)?;
        Ok(f64::from(f32::from_le_bytes(bytes)))
    }
    pub(super) fn date4(&mut self) -> Result<super::person_data::SaveDate, DecodeError> {
        Ok(super::person_data::SaveDate {
            day: self.i16()? as i16,
            year: self.u16()? as u16,
        })
    }
    pub(super) fn skip_date4(&mut self) -> Result<(), DecodeError> {
        self.skip(4)
    }
    pub(super) fn skip_date5(&mut self) -> Result<(), DecodeError> {
        self.skip(5)
    }
    pub(super) fn date5(&mut self) -> Result<Option<String>, DecodeError> {
        self.u8()?;
        Ok(self.date4()?.iso())
    }
    pub(super) fn string(&mut self) -> Result<String, DecodeError> {
        self.check_cancel()?;
        self.input.si_string()
    }
    pub(super) fn skip_string(&mut self) -> Result<(), DecodeError> {
        self.check_cancel()?;
        self.input.skip_si_string()
    }
    pub(super) fn record(&mut self) -> Result<RecordId, DecodeError> {
        let row_id = self.i32()? as i32;
        let uid = self.i32()? as i32;
        self.skip(4)?;
        Ok(RecordId { row_id, uid })
    }
    pub(super) fn table_header(&mut self) -> Result<usize, DecodeError> {
        let count = self.u32()?;
        self.u8()?;
        if count > MAX_RECORDS {
            return Err(DecodeError::SizeLimitExceeded);
        }
        Ok(count as usize)
    }
    pub(super) fn table_footer(&mut self) -> Result<(), DecodeError> {
        let count = self.u32()?;
        if count > MAX_RECORDS {
            return Err(DecodeError::SizeLimitExceeded);
        }
        self.skip(count * 12 + 5)
    }
    pub(super) fn repeat(&self, n: i64) -> Result<std::ops::Range<i64>, DecodeError> {
        if n > MAX_RECORDS {
            return Err(DecodeError::SizeLimitExceeded);
        }
        Ok(0..n)
    }
    pub(super) fn nested<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, DecodeError>,
    ) -> Result<T, DecodeError> {
        if self.depth >= MAX_NESTING {
            return Err(DecodeError::SizeLimitExceeded);
        }
        self.depth += 1;
        let result = f(self);
        self.depth -= 1;
        result
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RecordId {
    pub(super) row_id: i32,
    pub(super) uid: i32,
}
