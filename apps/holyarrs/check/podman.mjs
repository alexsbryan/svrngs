// The one way these checks start podman (scripts/lean_check.py `PODMAN_HOMES`): in a folder of its own, since a
// container's conmon leaves `oom` in the folder podman started in, a scene's being crates/svrngs in the checkout.
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const cwd = join(tmpdir(), 'svrngs-test-podman');
mkdirSync(cwd, { recursive: true });

// `podman <args>`: what it printed, or a throw when it exits other than 0.
export const podman = (args, options = {}) => execFileSync('podman', args, { cwd, ...options });
// `podman <args>`: its status and output, never a throw.
export const podmanSaid = (args, options = {}) => spawnSync('podman', args, { cwd, ...options });
