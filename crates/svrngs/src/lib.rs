// SPDX-License-Identifier: AGPL-3.0-or-later
//! The `svrngs` command (DESIGN §5; PLAN §4): device key ([`identity`]), a group's seed and id ([`group`]), the relay
//! ([`relay`]), the verbs ([`cli`]).

#![deny(unsafe_code)]

pub mod check;
pub mod cli;
pub use svrngs_node::group;
pub mod identity;
pub mod login;
pub mod refusal;
pub mod relay;
pub mod share;
