# Host your own group's page and relay

Your group keeps its files and records on its own computers either way.
This page is for replacing the two services we run for it: the group's
page and downloads at `group.svrnme.sh`, and the relay at
`relay.svrnme.sh`. [Who sees what](how-it-works.md#whats-ours-and-who-sees-what)
says what each can see.

## Use your own relay

Follow [Run a relay](relays.md): it covers the computer, the command, and
pointing a group at it with `svrngs new <group> --relay <name>` or, as the
group's [keeper](people.md#remove-someone), `svrngs link <group> --relay <name>`. The new link carries
the new relay. Friends with svrngs on a computer can join with
`svrngs join <link>` without a hosted page.

## Serve your own page and downloads

First [prepare a checkout](../../CONTRIBUTING.md#prepare-a-checkout). Run
[`scripts/build-web.sh`](../../scripts/build-web.sh), then
[`scripts/build-release.sh`](../../scripts/build-release.sh) (each lists
its prerequisites). Serve `target/web/site/` over HTTPS at your host and
its wildcard subdomains. Match the framing headers in
[`web/vercel.json`](../../web/vercel.json): `frame-ancestors 'none'`
everywhere except `/sign.html`, which needs `frame-ancestors https:`.

Add `--origin https://<your host>/` to `svrngs new`, or change an existing
group's with `svrngs link <group> --origin https://<your host>/`.

To install the publisher's release from your page, put your host only in
the argument to the [install line](start.md#start-a-group-on-your-computer);
it still loads the installer from `group.svrnme.sh`. For a build of your
own, pass your checked archive to your locally built `install.sh` with
`--archive`.

## Publish your own builds

You don't need this to use your own relay: a group made or moved with
`--relay` already meets there. It's only for publishing svrngs builds for
other people to install. A build carries a default relay for new groups,
which is also every group's backup when its own relay doesn't answer. To
change it, set `DEFAULT_RELAY` in
[`crates/svrngs/src/cli.rs`](../../crates/svrngs/src/cli.rs) and rebuild
with `cargo build --release -p svrngs`.
