use crate::grammar::{generate, get_arith_grammar, get_url_grammar, GrammarWithMinimalTrees};
use base64::prelude::BASE64_STANDARD;
use base64::Engine;
use color_eyre::Result;
use rand::distributions::uniform::SampleRange;
use rand::distributions::Uniform;
use rand::prelude::*;
use std::ffi::CString;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    String(CString),
    Bytes(Vec<u8>),
}

impl Input {
    /// Creates a new Input of the same type as the current input from raw bytes.
    /// Panics if the current input is a CString, the bytes cannot contain a null-termination character.
    pub fn new_same_type_from_bytes(&self, bytes: impl Into<Vec<u8>>) -> Input {
        match self {
            Input::String(_) => {
                let string = CString::new(bytes).unwrap();
                Input::String(string)
            }
            Input::Bytes(_) => Input::Bytes(bytes.into()),
        }
    }

    /// Converts the input to string and returns whether it was base64 encoded.
    pub fn to_string(&self) -> (String, bool) {
        match self {
            Input::String(s) => (s.to_string_lossy().to_string(), false),
            Input::Bytes(_) => (BASE64_STANDARD.encode(self.as_ref()), true),
        }
    }

    pub fn from_file(path: impl AsRef<Path>) -> Result<Input> {
        let bytes = std::fs::read(path)?;
        if bytes.contains(&0) {
            Ok(Input::Bytes(bytes))
        } else {
            Ok(Input::String(CString::new(bytes)?))
        }
    }
}

impl AsRef<[u8]> for Input {
    fn as_ref(&self) -> &[u8] {
        match self {
            Input::String(s) => s.as_bytes(),
            Input::Bytes(b) => b.as_slice(),
        }
    }
}

/// Generates a random CString of the given byte length sampling from the given range.
/// The null-termination character is not included in the length, so a 0-length CString is just `\0`.
/// If the resulting string contains 0 other than the null-termination character and error is returned.
pub fn random_c_string(length: usize, distribution: impl Distribution<u8>) -> Result<CString> {
    let mut string = Vec::with_capacity(length + 1);
    let r = &mut thread_rng();
    string.extend(distribution.sample_iter(r).take(length));
    string.push(0);
    Ok(CString::from_vec_with_nul(string)?)
}

pub fn random_number(length: usize) -> Result<CString> {
    let distribution = Uniform::from(b'0'..=b'9');
    let first_number_distribution = Uniform::from(b'1'..=b'9');
    let mut string = Vec::with_capacity(length + 1);
    let r = &mut thread_rng();
    string.push(first_number_distribution.sample(r));
    string.extend(distribution.sample_iter(r).take(length - 1));
    string.push(0);
    Ok(CString::from_vec_with_nul(string)?)
}

/// Generates a random byte array of the given length sampling from the given range.
pub fn random_byte_array(length: usize, byte_range: impl Into<Uniform<u8>>) -> Vec<u8> {
    let mut array = Vec::with_capacity(length);
    let r = &mut thread_rng();
    array.extend(byte_range.into().sample_iter(r).take(length));
    array
}

pub trait InputGenerator {
    fn generate_input(&mut self) -> Result<Input>;
}
struct StringGenerator<R: Rng, D: Distribution<u8>> {
    rng: R,
    distribution: D,
}
impl<R: Rng, D: Distribution<u8>> InputGenerator for StringGenerator<R, D> {
    fn generate_input(&mut self) -> Result<Input> {
        let length = self.rng.gen_range(1..=10000);
        let cstring = random_c_string(length, &self.distribution)?;
        // Uniform::from(0x20..=0x7e)
        Ok(Input::String(cstring))
    }
}
struct BytesGenerator<R: Rng> {
    rng: R,
}
impl<R: Rng> InputGenerator for BytesGenerator<R> {
    fn generate_input(&mut self) -> Result<Input> {
        let length = self.rng.gen_range(1..=1000000);
        let array = random_byte_array(length, 0..=255);
        Ok(Input::Bytes(array))
    }
}

struct NumberGenerator<R: Rng, S: SampleRange<usize> + Clone> {
    rng: R,
    length_range: S,
}
impl<R: Rng, S: SampleRange<usize> + Clone> InputGenerator for NumberGenerator<R, S> {
    fn generate_input(&mut self) -> Result<Input> {
        let length = self.rng.gen_range(self.length_range.clone());
        let cstring = random_number(length)?;
        Ok(Input::String(cstring))
    }
}

pub struct GrammarGenerator {
    pub grammar: GrammarWithMinimalTrees,
}
impl InputGenerator for GrammarGenerator {
    fn generate_input(&mut self) -> Result<Input> {
        let tree = generate(&self.grammar, 1000)?;
        let string = tree.borrow().to_string();
        Ok(Input::String(CString::new(string)?))
    }
}

pub fn build_default_generators(include_grammars: bool) -> Vec<(Box<dyn InputGenerator>, f64)> {
    let mut result: Vec<(Box<dyn InputGenerator>, f64)> = vec![
        (
            Box::new(StringGenerator {
                rng: thread_rng(),
                distribution: Uniform::from(0x1..=0x7f),
            }),
            0.103,
        ),
        (
            Box::new(NumberGenerator {
                rng: thread_rng(),
                length_range: 1..=6,
            }),
            0.384,
        ),
        (
            Box::new(NumberGenerator {
                rng: thread_rng(),
                length_range: 7..=50,
            }),
            0.103,
        ),
        (Box::new(BytesGenerator { rng: thread_rng() }), 0.103),
        (
            Box::new(StringGenerator {
                rng: thread_rng(),
                distribution: rand::distributions::Alphanumeric,
            }),
            0.308,
        ),
    ];
    if include_grammars {
        result.push((
            Box::new(GrammarGenerator {
                grammar: get_url_grammar(),
            }),
            0.05,
        ));
        result.push((
            Box::new(GrammarGenerator {
                grammar: get_arith_grammar(),
            }),
            0.05,
        ));
    }
    result
}

/// Generates random input
pub fn generate_input(generators: &mut Vec<(Box<dyn InputGenerator>, f64)>) -> Result<Input> {
    let mut rng = thread_rng();
    let choice = &mut generators.choose_weighted_mut(&mut rng, |item| item.1)?.0;
    choice.generate_input()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_random_c_string() -> Result<()> {
        let length = 10;
        let character_range = b'a'..=b'z';

        let string = random_c_string(length, Uniform::from(character_range.clone()))?;

        string.as_bytes().iter().for_each(|byte| {
            assert!(character_range.contains(byte));
        });
        assert_eq!(string.as_bytes_with_nul().len(), length + 1);

        Ok(())
    }
    #[test]
    fn test_random_c_string_with_0_in_range() {
        let length = 10;
        let character_range = b'\0'..=b'\0';

        let string = random_c_string(length, Uniform::from(character_range.clone()));
        assert!(string.is_err());
    }
    #[test]
    #[should_panic]
    fn test_random_c_string_with_empty_range() {
        let length = 10;
        #[allow(clippy::reversed_empty_ranges)]
        let character_range = b'z'..=b'a';

        let _ = random_c_string(length, Uniform::from(character_range));
    }
    #[test]
    fn test_random_c_string_with_0_length() -> Result<()> {
        let length = 0;
        let character_range = b'a'..=b'z';
        let string = random_c_string(length, Uniform::from(character_range))?;

        assert_eq!(string.as_bytes_with_nul(), &[0]);

        Ok(())
    }

    #[test]
    fn test_random_byte_array() {
        let length = 10;
        let byte_range = 0..=133;

        let array = random_byte_array(length, byte_range.clone());

        array.iter().for_each(|byte| {
            assert!(byte_range.contains(byte));
        });
        assert_eq!(array.len(), length);
    }
    #[test]
    #[should_panic]
    fn test_random_byte_array_with_empty_range() {
        let length = 10;
        #[allow(clippy::reversed_empty_ranges)]
        let byte_range = b'z'..=b'a';

        let _ = random_byte_array(length, byte_range);
    }
    #[test]
    fn test_random_byte_array_with_0_length() {
        let length = 0;
        let character_range = b'a'..=b'z';
        let array = random_byte_array(length, character_range);

        assert!(array.is_empty());
    }
}
