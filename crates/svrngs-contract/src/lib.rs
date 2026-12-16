// SPDX-License-Identifier: AGPL-3.0-or-later
//! The app contract's names, made from contract/svrngs.yaml (svrn-docs INTERFACE.md §15.4): the node's one home of
//! them.

#![deny(unsafe_code)]

mod generated;
pub use generated::*;

/// A field the document doesn't require, present: `null` is refused, never read as absent (`structs`' optional fields).
pub fn present<'de, D: serde::Deserializer<'de>, T: serde::Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

/// The document itself, as `GET /v1/contract` serves it.
pub const DOCUMENT: &str = include_str!("../../../contract/svrngs.yaml");
