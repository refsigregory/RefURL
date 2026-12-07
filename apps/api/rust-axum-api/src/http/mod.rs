//! The HTTP layer: routing, extraction, middleware and handlers.
//!
//! Handlers are thin on purpose. They pull typed values out of a request,
//! call one service method and wrap the result in the shared envelope.

pub mod extract;
pub mod handler;
pub mod middleware;
pub mod response;
pub mod router;
