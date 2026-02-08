// Ported from Void's Kotlin `IsaacCipher` implementation.
// Uses wrapping u32 arithmetic to match Kotlin/Java `Int` overflow behavior.

const GOLDEN_RATIO: u32 = 0x9e37_79b9;
const SIZE_LOG: u32 = 8;
const SIZE: usize = 1 << (SIZE_LOG as usize);
const MASK: u32 = ((SIZE as u32) - 1) << 2;

#[derive(Debug, Clone)]
pub struct IsaacCipher {
    result_count: usize,
    results: [u32; SIZE],
    memory: [u32; SIZE],
    accumulator: u32,
    last_result: u32,
    counter: u32,
}

impl IsaacCipher {
    pub fn new(seed: [u32; 4]) -> Self {
        let mut cipher = Self {
            result_count: 0,
            results: [0; SIZE],
            memory: [0; SIZE],
            accumulator: 0,
            last_result: 0,
            counter: 0,
        };
        for (i, v) in seed.into_iter().enumerate() {
            cipher.results[i] = v;
        }
        cipher.init(true);
        cipher
    }

    pub fn next_int(&mut self) -> u32 {
        if self.result_count == 0 {
            self.isaac();
            self.result_count = SIZE;
        }
        self.result_count -= 1;
        self.results[self.result_count]
    }

    fn isaac(&mut self) {
        self.counter = self.counter.wrapping_add(1);
        self.last_result = self.last_result.wrapping_add(self.counter);

        let mut i = 0usize;
        let mut j = SIZE / 2;
        while i < SIZE / 2 {
            self.step(&mut i, &mut j, 13, true);
            self.step(&mut i, &mut j, 6, false);
            self.step(&mut i, &mut j, 2, true);
            self.step(&mut i, &mut j, 16, false);
        }

        j = 0;
        while j < SIZE / 2 {
            self.step(&mut i, &mut j, 13, true);
            self.step(&mut i, &mut j, 6, false);
            self.step(&mut i, &mut j, 2, true);
            self.step(&mut i, &mut j, 16, false);
        }
    }

    fn step(&mut self, i: &mut usize, j: &mut usize, shift: u32, left: bool) {
        let x = self.memory[*i];
        if left {
            self.accumulator ^= self.accumulator.wrapping_shl(shift);
        } else {
            self.accumulator ^= self.accumulator.wrapping_shr(shift);
        }
        self.accumulator = self.accumulator.wrapping_add(self.memory[*j]);
        *j += 1;

        let y = self.memory[((x & MASK) >> 2) as usize]
            .wrapping_add(self.accumulator)
            .wrapping_add(self.last_result);
        self.memory[*i] = y;

        let lr = self.memory[(((y >> SIZE_LOG) & MASK) >> 2) as usize].wrapping_add(x);
        self.last_result = lr;
        self.results[*i] = lr;

        *i += 1;
    }

    fn init(&mut self, flag: bool) {
        let mut a = GOLDEN_RATIO;
        let mut b = GOLDEN_RATIO;
        let mut c = GOLDEN_RATIO;
        let mut d = GOLDEN_RATIO;
        let mut e = GOLDEN_RATIO;
        let mut f = GOLDEN_RATIO;
        let mut g = GOLDEN_RATIO;
        let mut h = GOLDEN_RATIO;

        for _ in 0..4 {
            mix(
                &mut a, &mut b, &mut c, &mut d, &mut e, &mut f, &mut g, &mut h,
            );
        }

        let mut i = 0usize;
        while i < SIZE {
            if flag {
                a = a.wrapping_add(self.results[i]);
                b = b.wrapping_add(self.results[i + 1]);
                c = c.wrapping_add(self.results[i + 2]);
                d = d.wrapping_add(self.results[i + 3]);
                e = e.wrapping_add(self.results[i + 4]);
                f = f.wrapping_add(self.results[i + 5]);
                g = g.wrapping_add(self.results[i + 6]);
                h = h.wrapping_add(self.results[i + 7]);
            }
            mix(
                &mut a, &mut b, &mut c, &mut d, &mut e, &mut f, &mut g, &mut h,
            );
            self.memory[i] = a;
            self.memory[i + 1] = b;
            self.memory[i + 2] = c;
            self.memory[i + 3] = d;
            self.memory[i + 4] = e;
            self.memory[i + 5] = f;
            self.memory[i + 6] = g;
            self.memory[i + 7] = h;
            i += 8;
        }

        if flag {
            i = 0;
            while i < SIZE {
                a = a.wrapping_add(self.memory[i]);
                b = b.wrapping_add(self.memory[i + 1]);
                c = c.wrapping_add(self.memory[i + 2]);
                d = d.wrapping_add(self.memory[i + 3]);
                e = e.wrapping_add(self.memory[i + 4]);
                f = f.wrapping_add(self.memory[i + 5]);
                g = g.wrapping_add(self.memory[i + 6]);
                h = h.wrapping_add(self.memory[i + 7]);
                mix(
                    &mut a, &mut b, &mut c, &mut d, &mut e, &mut f, &mut g, &mut h,
                );
                self.memory[i] = a;
                self.memory[i + 1] = b;
                self.memory[i + 2] = c;
                self.memory[i + 3] = d;
                self.memory[i + 4] = e;
                self.memory[i + 5] = f;
                self.memory[i + 6] = g;
                self.memory[i + 7] = h;
                i += 8;
            }
        }

        self.isaac();
        self.result_count = SIZE;
    }
}

#[allow(clippy::too_many_arguments)]
fn mix(
    a: &mut u32,
    b: &mut u32,
    c: &mut u32,
    d: &mut u32,
    e: &mut u32,
    f: &mut u32,
    g: &mut u32,
    h: &mut u32,
) {
    *a ^= b.wrapping_shl(11);
    *d = d.wrapping_add(*a);
    *b = b.wrapping_add(*c);

    *b ^= c.wrapping_shr(2);
    *e = e.wrapping_add(*b);
    *c = c.wrapping_add(*d);

    *c ^= d.wrapping_shl(8);
    *f = f.wrapping_add(*c);
    *d = d.wrapping_add(*e);

    *d ^= e.wrapping_shr(16);
    *g = g.wrapping_add(*d);
    *e = e.wrapping_add(*f);

    *e ^= f.wrapping_shl(10);
    *h = h.wrapping_add(*e);
    *f = f.wrapping_add(*g);

    *f ^= g.wrapping_shr(4);
    *a = a.wrapping_add(*f);
    *g = g.wrapping_add(*h);

    *g ^= h.wrapping_shl(8);
    *b = b.wrapping_add(*g);
    *h = h.wrapping_add(*a);

    *h ^= a.wrapping_shr(9);
    *c = c.wrapping_add(*h);
    *a = a.wrapping_add(*b);
}
