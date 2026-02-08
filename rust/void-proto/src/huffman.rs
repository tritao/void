#[derive(Debug, Default, Clone)]
pub struct Huffman {
    decrypt_keys: Vec<i32>,
    decrypted_keys: Vec<i32>,
}

impl Huffman {
    pub fn load(&mut self, freqs: &[u8]) {
        let mut decrypt_keys: Vec<i32> = vec![0; 8];
        let mut freq: [i32; 33] = [0; 33];
        let mut key: i32 = 0;

        for (symbol, &size_u8) in freqs.iter().enumerate() {
            let size = size_u8 as i32;
            if size == 0 {
                continue;
            }

            let maximum_freq: i32 = 1i32.wrapping_shl((32 - size) as u32);
            let current_freq = freq[size as usize];

            freq[size as usize] = if (current_freq & maximum_freq) == 0 {
                for idx in (1..size).rev() {
                    let left = freq[idx as usize];
                    if left != current_freq {
                        break;
                    }
                    let right = 1i32.wrapping_shl((32 - idx) as u32);
                    if (right & left) != 0 {
                        freq[idx as usize] = freq[(idx - 1) as usize];
                        break;
                    }
                    freq[idx as usize] = left.wrapping_add(right);
                }
                maximum_freq.wrapping_add(current_freq)
            } else {
                freq[(size - 1) as usize]
            };

            for idx in (size + 1)..=32 {
                if current_freq == freq[idx as usize] {
                    freq[idx as usize] = freq[size as usize];
                }
            }

            let mut decrypt_index: i32 = 0;
            for count in 0..size {
                let bit = (0x8000_0000u32 >> (count as u32)) as i32;
                if (current_freq & bit) == 0 {
                    decrypt_index += 1;
                } else {
                    if decrypt_keys[decrypt_index as usize] == 0 {
                        decrypt_keys[decrypt_index as usize] = key;
                    }
                    decrypt_index = decrypt_keys[decrypt_index as usize];
                }

                if decrypt_keys.len() <= decrypt_index as usize {
                    decrypt_keys.resize(decrypt_keys.len() * 2, 0);
                }
            }

            decrypt_keys[decrypt_index as usize] = (symbol as i32) ^ -1;
            if key <= decrypt_index {
                key = decrypt_index + 1;
            }
        }

        self.decrypted_keys = decrypt_keys.iter().map(|v| v ^ -1).collect();
        self.decrypt_keys = decrypt_keys;
    }

    pub fn decompress(&self, message: &[u8], length: usize) -> Option<String> {
        if self.decrypt_keys.is_empty() || self.decrypted_keys.is_empty() {
            return None;
        }

        let mut chars_decoded = 0usize;
        let mut key_index: usize = 0;
        let mut out = String::new();
        let values = [0, 0x40, 0x20, 0x10, 0x8, 0x4, 0x2, 0x1];

        'chars: for &b in message {
            let sb = b as i8;
            for &value in &values {
                let go_left = if value == 0 {
                    sb >= 0
                } else {
                    ((sb as i32) & value) == 0
                };

                if go_left {
                    key_index += 1;
                } else {
                    key_index = self.decrypt_keys[key_index] as usize;
                }

                let ch = self.decrypted_keys[key_index];
                if ch >= 0 {
                    out.push(char::from_u32(ch as u32).unwrap_or('\u{FFFD}'));
                    chars_decoded += 1;
                    if chars_decoded >= length {
                        break 'chars;
                    }
                    key_index = 0;
                }
            }
        }

        Some(out)
    }
}
