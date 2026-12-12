// SPDX-License-Identifier: AGPL-3.0-or-later
//! The app contract's names, made from contract/svrngs.yaml (svrn-docs INTERFACE.md §15.4): the node's one home of
//! them.

#![deny(unsafe_code)]

mod generated;
pub use generated::*;

/// The document itself, as `GET /v1/contract` serves it.
pub const DOCUMENT: &str = include_str!("../../../contract/svrngs.yaml");
