# svrngs next to Tailscale

If you already run Tailscale, keep it. Tailscale puts your own devices on
one private network. svrngs lends what you run to the people you invite,
on your terms, from the computer you sit at. Here is what that looks like.

## A friend opens it with nothing installed

Sam runs a server monitor, Beszel, on his Mac. He lends it to his group:

```
svrngs share 8090 --program beszel --refuse /_/ --group House
```

Bo, a friend, is on his phone, off WiFi. He has no svrngs, no Tailscale and
no account. He opens the group's link Sam sent him in Safari and taps
**Sam’s beszel**. Each request reaches Beszel with Bo's name on it, and
reaches nothing else on Sam's Mac. Someone not in the group gets nothing,
and Sam opened no port on his router. ([Lend what you run](lend.md))

Sam's notes can open the same way: [Notes](../../apps/notes/README.md)
runs beside a folder of Markdown files and lends it, so he can read and
edit them from his phone's browser. Only while the Mac is awake, Markdown
only, and no offline editing; it hasn't been tried on an e-ink tablet.

## The boundary is yours to write

Sam lends his model, Ollama, too. svrngs ships no terms for Ollama, so
`share` asks him:

```
Friends can reach every part of ollama. Keep any paths back? e.g. /api/delete
```

He types the paths for deleting, downloading and making models, and saves
them as his group's terms, so whoever lends Ollama to House next starts from
the same list. Bo can chat with the model. When Bo asks to delete one, Sam's
computer refuses before Ollama sees the request. ([Keep part of it
back](lend.md#keep-part-of-it-back))

## Take the machine back for a while

Sam wants the model to himself for ten minutes. He presses **I'm using it**
on its line on his home page, or types:

```
svrngs mine ollama --for 10m
```

Bo's next request is turned away with Sam's name and when the model is
back, in about 10 minutes. When the time is up, or Sam presses **I'm done**, Bo is answered again
without pressing anything. ([Use it yourself for a
while](lend.md#use-it-yourself-for-a-while))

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

In one friend's run, a Mac with Tailscale and OrbStack on it lent a server
monitor and a model with svrngs, and a phone on cellular opened them. The
two didn't get in each other's way. That's one run, not every setup.
