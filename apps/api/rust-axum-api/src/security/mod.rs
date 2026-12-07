//! Security primitives: password hashing, token issuing and short-code
//! generation. Each is a small, testable unit with no knowledge of HTTP.

pub mod password;
pub mod short_code;
pub mod token;
