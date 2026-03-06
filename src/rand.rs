use std::time::SystemTime;

#[derive(Debug, PartialEq, Clone, Copy)]
pub struct Rng {
    seed: u32,
}

const MODULUS: u64 = 1 << 31;
const MULTIPLIER: u64 = 1103515245;
const INCREMENT: u64 = 12345;

impl Rng {
    pub const MAX: u32 = MODULUS as u32;

    pub fn rand(&mut self) -> u32 {
        self.seed = ((self.seed as u64 * MULTIPLIER + INCREMENT) % MODULUS) as u32;
        self.seed
    }

    pub fn new() -> Rng {
        Rng {
            seed: (SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_micros()
                % MODULUS as u128)
                .try_into()
                .unwrap(),
        }
    }
}
