# Run a relay for your group

A relay connects your group's computers and phones when they can't meet
directly; a phone always goes through one. By default a group uses ours,
`relay.svrnme.sh`. A group can meet at its own instead: a small computer
that stays on, run by someone in the group. This page is for whoever runs
that computer.

What two computers say to each other is encrypted end to end, so the
relay passes it along without being able to read it, and keeps nothing.

## What the computer needs

- svrngs on it, as in [Start](start.md#start-a-group-on-your-computer), and
  in the groups it relays for.
- A name that leads to it, like `relay.example.org`: its `A` record pointed
  at the computer's address, and its `AAAA` too when the computer has one.
- Inbound TCP ports 80 and 443, and UDP port 7842.

The relay asks Let's Encrypt for its certificate the first time it starts,
and renews it.

## Start it

```
svrngs relay relay.example.org
```

It says *"Relaying at https://relay.example.org/ for the computers and
phones of the groups this computer is in. Leave this running."* It relays
for the groups this computer is in, and for their phones and guests
opening what those groups lend. Anyone else is refused, and each refusal
is logged.

To keep it running after a restart, run the install line with `--relay`
and the name after the page's address:

```
curl -fsSL https://group.svrnme.sh/install.sh | sh -s -- 'https://group.svrnme.sh/' --relay relay.example.org
```

On a Mac that keeps it running at login. On Linux, where only the system
may take ports 80 and 443, it prints a system service for you to install
as root. Or keep it running however you keep any small service.

`--open` relays for everyone who reaches it, each held to 1 Mbit/s with
8 MiB bursts, so your relay can serve a wider circle. `--staging` asks
Let's Encrypt's trial service instead, for trying a name first; no browser
trusts those certificates.

To check it answers: `curl -fsS https://relay.example.org/ping` prints
nothing and exits 0 when the relay is up.

## Point a group at it

When you make the group:

```
svrngs new house --relay relay.example.org
```

Or later, as the group's [keeper](people.md#remove-someone):

```
svrngs link house --relay relay.example.org
```

The group then meets there first. Every link also carries the default
relay, so a newcomer not yet in the group, and anyone while your relay is
down, still gets in. When your relay answers again, the group goes back
to it.

## On a network with no name

```
svrngs relay --at 10.0.0.5:3340
```

serves the same relay over plain HTTP at an address, with no certificate:
for a network with no internet. Computers can meet there; a phone's page
cannot, since a browser refuses plain HTTP from an HTTPS page.
