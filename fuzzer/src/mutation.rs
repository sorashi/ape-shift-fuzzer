use crate::input_generation::Input;
use color_eyre::eyre::eyre;
use color_eyre::Result;
use rand::distributions::{Distribution, Uniform};
use rand::Rng;
use std::cmp::min;

/// A distribution based on the exponential distribution mapped to integers from 1 to n inclusive.
/// Greater lambda means more bias towards 1.
pub fn biased_distribution(lambda: f64, n: usize) -> Result<impl Distribution<usize>> {
    let distr = rand_distr::Exp::new(lambda)?;
    Ok(distr.map(move |x| 1 + (x as usize % n)))
}

pub fn biased_distribution_default(n: usize) -> Result<impl Distribution<usize>> {
    biased_distribution(0.01, n)
}

fn insert_random_block(input: &Input) -> Result<Input> {
    let mut bytes = match input {
        Input::String(s) => s.to_bytes().to_vec(),
        Input::Bytes(b) => b.to_vec(),
    };
    let start = rand::thread_rng().gen_range(0..bytes.len());
    let size_distribution = biased_distribution_default(bytes.len() - start)?;
    let size = size_distribution.sample(&mut rand::thread_rng());

    let rng = rand::thread_rng();
    let distr = Uniform::new(0, 255u8);
    bytes.splice(start..start, distr.sample_iter(rng).take(size));
    Ok(Input::Bytes(bytes))
}

fn delete_random_block(input: &Input) -> Result<Input> {
    let mut bytes = input.as_ref().to_vec();
    let len = bytes.len();
    assert!(
        len > 1,
        "Deleting a random block requires input length of at least 2"
    );
    let start = rand::thread_rng().gen_range(0..len);
    let size_distribution = biased_distribution_default(min(len - start, len - 1))?;
    let size = size_distribution.sample(&mut rand::thread_rng());
    bytes.drain(start..start + size);
    Ok(input.new_same_type_from_bytes(bytes))
}

fn random_bit_flip(input: &Input) -> Result<Input> {
    // careful not to flip a CString to 0
    let mut bytes = input.as_ref().to_vec();
    let index = rand::thread_rng().gen_range(0..bytes.len());
    bytes[index] ^= 1 << rand::thread_rng().gen_range(0..8);
    Ok(Input::Bytes(bytes))
}

fn wrapping_add_or_sub(b: &mut u8, by: u8) {
    let mut rng = rand::thread_rng();
    if rng.gen_bool(0.5) {
        *b = b.wrapping_add(by);
    } else {
        *b = b.wrapping_sub(by);
    }
}

pub fn mutate(input: &Input) -> Result<Input> {
    let mut rng = rand::thread_rng();
    let choice = rng.gen_range(0..if input.as_ref().len() > 1 { 4 } else { 3 });
    if input.as_ref().is_empty() {
        return Err(eyre!("Input is empty"));
    }
    match choice {
        0 => insert_random_block(input),
        1 => random_add(input),
        2 => random_bit_flip(input),
        3 => delete_random_block(input),
        _ => unreachable!(),
    }
}

fn random_add(input: &Input) -> Result<Input> {
    let distr = biased_distribution_default(255)?;
    let mut bytes = input.as_ref().to_vec();
    let index = rand::thread_rng().gen_range(0..bytes.len());
    let by = distr.sample(&mut rand::thread_rng()) as u8;
    wrapping_add_or_sub(&mut bytes[index], by);
    Ok(Input::Bytes(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;
    use std::ffi::CString;

    #[test]
    fn test_biased_distribution() -> Result<()> {
        let mut rng = StdRng::seed_from_u64(42);
        let lambda = 0.01;
        let n = 10;
        let distr = biased_distribution(lambda, n)?;
        let mut one_count = 0;
        for _ in 0..1000 {
            let roll = distr.sample(&mut rng);
            assert!(roll >= 1 && roll <= n, "roll {}", roll);
            if roll == 1 {
                one_count += 1;
            }
        }
        println!("{}/{}", one_count, 1000);
        assert_eq!(one_count, 123);
        Ok(())
    }

    #[test]
    fn test_random_bit_flip() -> Result<()> {
        let input = Input::String(CString::new("hello")?);
        let new = random_bit_flip(&input)?;
        assert_ne!(input.as_ref(), new.as_ref());
        assert_eq!(input.as_ref().len(), new.as_ref().len());
        Ok(())
    }

    #[test]
    fn test_insert_random_block() -> Result<()> {
        let input = Input::String(CString::new("hello")?);
        let new = insert_random_block(&input)?;
        assert_ne!(input.as_ref(), new.as_ref());
        assert!(new.as_ref().len() > input.as_ref().len());
        Ok(())
    }

    #[test]
    fn test_delete_random_block() -> Result<()> {
        let input = Input::String(CString::new("hello")?);
        let new = delete_random_block(&input)?;
        assert_ne!(input.as_ref(), new.as_ref());
        assert!(new.as_ref().len() < input.as_ref().len());
        Ok(())
    }

    #[test]
    fn test_random_add() -> Result<()> {
        let input = Input::String(CString::new("hello")?);
        let new = random_add(&input)?;
        assert_ne!(input.as_ref(), new.as_ref());
        assert_eq!(input.as_ref().len(), new.as_ref().len());
        Ok(())
    }
}
