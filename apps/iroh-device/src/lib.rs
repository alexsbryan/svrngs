//! The device side of svrngs's device contract, shared by the device starters (README.md).
#![deny(unsafe_code)]

pub mod lamp;
#[cfg(feature = "rustcrypto")]
pub mod tls;
