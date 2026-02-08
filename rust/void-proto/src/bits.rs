#[derive(Debug, Default, Clone)]
pub struct BitWriter {
    bit_index: usize,
    data: Vec<u8>,
}

impl BitWriter {
    pub fn new() -> Self {
        Self {
            bit_index: 0,
            data: Vec::new(),
        }
    }

    pub fn write_bit(&mut self, value: bool) {
        self.write_bits(1, if value { 1 } else { 0 });
    }

    pub fn write_bits(&mut self, count: usize, value: u32) {
        let mut num_bits = count;
        let mut byte_index = self.bit_index >> 3;
        let mut bit_offset = 8 - (self.bit_index & 7);
        self.bit_index += num_bits;

        // Ensure backing storage exists.
        let required = self.bit_index.div_ceil(8);
        if self.data.len() < required {
            self.data.resize(required, 0);
        }

        while num_bits > bit_offset {
            let mask = (1u32 << bit_offset) - 1;
            let shift = num_bits - bit_offset;
            let bits = (value >> shift) & mask;

            let tmp = self.data[byte_index] as u32;
            self.data[byte_index] = ((tmp & !mask) | bits) as u8;

            byte_index += 1;
            num_bits -= bit_offset;
            bit_offset = 8;
        }

        let mask = (1u32 << num_bits) - 1;
        if num_bits == bit_offset {
            let tmp = self.data[byte_index] as u32;
            self.data[byte_index] = ((tmp & !mask) | (value & mask)) as u8;
        } else {
            let shift = bit_offset - num_bits;
            let tmp = self.data[byte_index] as u32;
            self.data[byte_index] = ((tmp & !(mask << shift)) | ((value & mask) << shift)) as u8;
        }
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.data
    }
}
