// SPDX-License-Identifier: AGPL-3.0-or-later
//! The lending club's door tests (svrn-docs LENDING_CLUB_FIRST_PROOF): a
//! library lends one service to two rings it is not in. Each fixture here
//! is its own module, and `scene` joins them with the club's allocator; `model` runs the
//! scene's allocation path against a real model, by hand.

mod model;
mod one_connection;
mod rings;
mod scene;
