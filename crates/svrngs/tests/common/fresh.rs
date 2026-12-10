// SPDX-License-Identifier: AGPL-3.0-or-later
//! A fresh data dir's port, chosen free by its test, so no test takes 7876 (api.rs `DEFAULT`) from this computer's
//! own svrngs.

use std::path::Path;

use svrngs_node::api::{write_address, API_FILE, CHOSEN_FILE};

/// Writes a free port as `root`'s choice ([`CHOSEN_FILE`]) where it holds no choice and no address; else leaves it.
pub fn free_choice(root: &Path) {
    if root.join(CHOSEN_FILE).exists() || root.join(API_FILE).exists() {
        return;
    }
    svrngs_node::declared::secret_dir(root).unwrap();
    let free = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    write_address(root, CHOSEN_FILE, free).unwrap();
}
