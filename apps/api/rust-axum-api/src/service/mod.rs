//! The product's rules.
//!
//! Services own every decision: who may see a link, what makes a password
//! acceptable, how a short code is chosen. Handlers only translate HTTP to
//! these calls and back, which is what keeps the rules testable without a
//! server and identical however they are reached.

pub mod auth;
pub mod health;
pub mod url;
