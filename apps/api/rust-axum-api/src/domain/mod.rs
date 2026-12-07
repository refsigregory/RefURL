//! The product's types: users, short links and the health snapshot.
//!
//! Nothing here knows about HTTP or SQL. Requests validate themselves, and
//! the response types are the only things that get serialised, which is what
//! keeps a password hash from ever reaching a client.

pub mod health;
pub mod url;
pub mod user;
