# svrngs next to Tailscale

If you already run Tailscale, keep it. The two do different jobs, and they
run side by side.

**Tailscale puts your own devices on one private network.** Each device
installs Tailscale and signs in, and then reaches the others by address,
on any port they listen on. It's how your laptop reaches your own server.

**svrngs lends one program to the people in your group.** A friend opens
it from their phone's browser, with nothing installed and no account. Each
request reaches the program with that person's name on it, and they reach
only the program you lent, not the rest of your computer
([Lend what you run](lend.md)).

## Side by side

In one friend's run, a Mac with Tailscale and OrbStack on it lent a server
monitor and a model with svrngs, and a phone on cellular opened them. The
two didn't get in each other's way. That's one run, not every setup.

## Which for what

- **Your own machines,** with SSH, admin pages and everything else on them:
  Tailscale.
- **Friends and family,** on phones with nothing installed: svrngs.
- **A service on another computer at home:** install svrngs on that
  computer too, and lend from there
  ([Containers and other computers](lend.md#containers-and-other-computers)).
- **Your files, from an app on your phone,** such as a notes app that syncs
  over WebDAV: [shared folders](folders.md) reach computers only, and a
  phone opens what your group lends in its browser, not in its own apps.
  For now, run a WebDAV server on your computer for yourself, and point the
  phone app at it over Tailscale.
