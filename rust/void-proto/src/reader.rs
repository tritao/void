#[derive(Debug, Clone)]
pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    pub fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    pub fn is_empty(&self) -> bool {
        self.remaining() == 0
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.remaining() < n {
            return Err(format!(
                "unexpected EOF (need {n}, have {})",
                self.remaining()
            ));
        }
        let start = self.pos;
        self.pos += n;
        Ok(&self.buf[start..start + n])
    }

    pub fn read_u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    pub fn read_i8(&mut self) -> Result<i8, String> {
        Ok(self.read_u8()? as i8)
    }

    pub fn read_i16_be(&mut self) -> Result<i16, String> {
        let b = self.take(2)?;
        Ok(i16::from_be_bytes([b[0], b[1]]))
    }

    pub fn read_u16_be(&mut self) -> Result<u16, String> {
        Ok(self.read_i16_be()? as u16)
    }

    pub fn read_i16_le(&mut self) -> Result<i16, String> {
        let b = self.take(2)?;
        Ok(i16::from_le_bytes([b[0], b[1]]))
    }

    pub fn read_u16_le(&mut self) -> Result<u16, String> {
        Ok(self.read_i16_le()? as u16)
    }

    pub fn read_i32_be(&mut self) -> Result<i32, String> {
        let b = self.take(4)?;
        Ok(i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn read_u32_be(&mut self) -> Result<u32, String> {
        Ok(self.read_i32_be()? as u32)
    }

    pub fn read_i32_le(&mut self) -> Result<i32, String> {
        let b = self.take(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn read_u32_le(&mut self) -> Result<u32, String> {
        Ok(self.read_i32_le()? as u32)
    }

    pub fn read_bytes(&mut self, n: usize) -> Result<Vec<u8>, String> {
        Ok(self.take(n)?.to_vec())
    }

    pub fn read_remaining(&mut self) -> Vec<u8> {
        let out = self.buf[self.pos..].to_vec();
        self.pos = self.buf.len();
        out
    }

    pub fn read_string0(&mut self) -> Result<String, String> {
        let mut out = Vec::new();
        while self.remaining() > 0 {
            let b = self.read_u8()?;
            if b == 0 {
                break;
            }
            out.push(b);
        }
        Ok(String::from_utf8_lossy(&out).to_string())
    }

    pub fn read_smart(&mut self) -> Result<i32, String> {
        let peek = self.read_u8()? as i32;
        if peek < 128 {
            Ok(peek & 0xff)
        } else {
            let next = self.read_u8()? as i32;
            Ok(((peek << 8) | next) - 32_768)
        }
    }

    pub fn read_byte_add(&mut self) -> Result<i32, String> {
        let b = self.read_i8()? as i32;
        Ok(((b - 128) as i8) as i32)
    }

    pub fn read_byte_inverse(&mut self) -> Result<i32, String> {
        Ok(-(self.read_i8()? as i32))
    }

    pub fn read_byte_subtract(&mut self) -> Result<i32, String> {
        let v = self.read_byte_inverse()? + 128;
        Ok((v as i8) as i32)
    }

    pub fn read_bool(&mut self) -> Result<bool, String> {
        Ok(self.read_i8()? as i32 == 1)
    }

    pub fn read_bool_add(&mut self) -> Result<bool, String> {
        Ok(self.read_byte_add()? == 1)
    }

    pub fn read_bool_inverse(&mut self) -> Result<bool, String> {
        Ok(self.read_byte_inverse()? == 1)
    }

    pub fn read_bool_subtract(&mut self) -> Result<bool, String> {
        Ok(self.read_byte_subtract()? == 1)
    }

    pub fn read_short_add(&mut self) -> Result<i32, String> {
        let hi = self.read_i8()? as i32;
        let lo = self.read_byte_add()?;
        Ok((hi << 8) | (lo & 0xff))
    }

    pub fn read_unsigned_short_add(&mut self) -> Result<i32, String> {
        let hi = self.read_i8()? as i32;
        let lo = (self.read_i8()? as i32 - 128) & 0xff;
        Ok((hi << 8) | lo)
    }

    pub fn read_short_add_little(&mut self) -> Result<i32, String> {
        let lo = (self.read_i8()? as i32 - 128) & 0xff;
        let hi = self.read_i8()? as i32;
        Ok(lo | (hi << 8))
    }

    pub fn read_unsigned_short_little(&mut self) -> Result<i32, String> {
        let lo = self.read_u8()? as i32;
        let hi = (self.read_u8()? as i32) << 8;
        Ok(lo | hi)
    }

    pub fn read_unsigned_short_add_little(&mut self) -> Result<i32, String> {
        let lo = (self.read_i8()? as i32 - 128) & 0xff;
        let hi = (self.read_i8()? as i32) << 8;
        Ok((lo + (hi & 0xff00)) & 0xffff)
    }

    pub fn read_unsigned_int_middle(&mut self) -> Result<u32, String> {
        let b1 = self.read_u8()? as u32;
        let b2 = self.read_u8()? as u32;
        let b3 = self.read_u8()? as u32;
        let b4 = self.read_u8()? as u32;
        Ok((b1 << 8) | b2 | (b3 << 24) | (b4 << 16))
    }

    pub fn read_unsigned_int_inverse_middle(&mut self) -> Result<u32, String> {
        let b1 = self.read_u8()? as u32;
        let b2 = self.read_u8()? as u32;
        let b3 = self.read_u8()? as u32;
        let b4 = self.read_u8()? as u32;
        Ok((b1 << 16) | (b2 << 24) | b3 | (b4 << 8))
    }
}
