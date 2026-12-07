//! Short-code generation.
//!
//! Codes are drawn from the OS random source rather than from a counter: a
//! sequential code would let anyone walk every link in the system, including
//! links made by other people.

use nanoid::nanoid;

/// Alphabet for generated codes. Case-sensitive alphanumerics give 62 symbols,
/// so six characters are about 5.7e10 possibilities, which is enough that a
/// collision needs a retry rather than a plan. `-` and `_` are accepted in a
/// vanity code but left out here, because a generated code gets read aloud
/// and typed by hand.
const ALPHABET: [char; 62] = [
    'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's',
    't', 'u', 'v', 'w', 'x', 'y', 'z', 'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L',
    'M', 'N', 'O', 'P', 'Q', 'R', 'S', 'T', 'U', 'V', 'W', 'X', 'Y', 'Z', '0', '1', '2', '3', '4',
    '5', '6', '7', '8', '9',
];

/// Generates one candidate code of `length` characters.
pub fn generate(length: usize) -> String {
    nanoid!(length, &ALPHABET)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::validation;

    #[test]
    fn generates_codes_of_the_requested_length() {
        for length in validation::SHORT_CODE_MIN_LEN..=validation::SHORT_CODE_MAX_LEN {
            let code = generate(length);
            assert_eq!(code.chars().count(), length);
        }
    }

    #[test]
    fn generated_codes_pass_validation() {
        for _ in 0..200 {
            let code = generate(6);
            assert!(
                validation::short_code(&code).is_ok(),
                "{code} failed validation"
            );
        }
    }

    #[test]
    fn generated_codes_do_not_repeat_in_practice() {
        let codes: HashSet<String> = (0..1_000).map(|_| generate(6)).collect();
        assert_eq!(codes.len(), 1_000, "generated codes collided");
    }
}
