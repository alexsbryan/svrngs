# Example app distribution

Agreed 2026-12-02; the starter pack agreed 2026-12-20 (the operator: "yes to all
three, schedule the starter pack"). Start after the current push; see
[PLAN §1](PLAN.md#1-order-of-work).

Someone who heard about an app can download just that app and get a real
result on their own computer within 15 minutes, and open that same result
on a phone with nothing installed. The next example should
need only its folder and a small declaration to get the same download
and the same place on the svrngs shelf.

## Arrive through the app

`svrnme.sh/apps/` lists the downloadable examples: name, one sentence, and
**Download**. Offer the build for the visitor's computer when it can be
identified, with **Other platforms** beside it. Only offer builds that
shipped. Each app has a shareable page of its own, such as
`svrnme.sh/apps/drop`, with the same download.

On a Mac, unzip and double-click **Drop.app**; on Windows, extract the
ZIP and double-click **Drop.exe**. A Linux download likewise opens from
its included launcher. The app starts on this computer and opens in the
usual browser. The download contains the runtime, the editable source,
and everything needed for a first local result, even offline.
No Git, separate Node install, terminal, or svrngs setup is needed to try
it. Model Kit includes one working starter job, Voice, with its model
files. The other jobs can be downloaded when wanted.

An app link gets the reader their own copy. A group link lets them use
what a friend already shares, in the browser, without the app download.

## Add from svrngs

The home page's **Add an app** draws from the release's list. The shared
controls live here; individual apps don't implement download, onboarding,
or sharing buttons. Each row offers the action that fits what runs:

- **Money — Add to House.** Fetch the carried app's bundle from the
  release, verify it, and put its files in House's shared folder (the
  starter pack, below).
- **Drop — Add to House.** Get Drop if needed, start a board for House on
  this computer, and open the [existing share review](guide/lend.md#lend-it-from-your-home-page)
  for that board. Confirm before anyone else can open it. A standalone
  trial starts with a private board; its posts do not go into House.
- **Model Kit — Run here.** Run the local Kit. To give House something
  it can use, select a model to share through the same review. Once it
  is shared, [Pantry](../apps/pantry/README.md) discovers it as it
  discovers any other live model.

Someone who starts with a standalone download sets up svrngs only when
they want to use it with friends. The normal make-or-join flow leads back
to the app or its share review, with no port number to find and no second
copy to download. Listing an app doesn't start it or grant access.

## Release contract

An example opts in from its own folder under `apps/`. Its declaration
gives the name and description, how it runs, and the start command where
it needs one. An ordinary Node example points at an entry file and its
arguments; an app with extra assets can declare what to include using
pinned, verified inputs. The app owns its settings, data, and model
choices. An app that runs a service listens on localhost and reports its
address when ready.

One release job discovers the declarations in the source it will tag.
For each downloadable app and supported target, it packages the app
with the appropriate runtime and a shared launcher, which starts the app
and opens its ready address. The downloads use the
[existing signed release](../scripts/release.sh) as their source.
svrngs verifies the release before it runs a download from the shelf.
The public index, individual app pages, and svrngs shelf are generated
from that release data. There is no second hand-maintained list to
update. The shelf lists what can be added; Pantry continues to report
what friends are actually lending.

## The starter pack

svrngs's binary carries no example app. The examples are the starter pack:
the release's list, which svrngs knows by one address and key, ours, as a
default a person or group can change, as they can the relay. A fresh
install offers them on day one under **Add an app**.

- **Built in, still:** Give and House rules, the two apps svrngs's own code
  reads (`crates/svrngs-node/src/custody.rs` `APP`,
  `crates/svrngs-node/src/door/governed/house.rs` `APP`). Everything else
  in [`shelf.txt`](../crates/svrngs-node/src/shelf.txt), Money, Events,
  Movie Night and Magnets, moves to the pack.
- **Source:** each stays in its folder under `apps/`, with its tests, and
  is published by svrngs's own release job, as every example is (above).
  A separate shelf repository waits for outside contributors.
- **Another pack:** anyone can publish a release's list with their own key;
  a group that names its address and key sees its apps beside ours.
- **From a group you're in:** a member of two groups copies an app from
  one group's folder to the other's. The member who brings it is whom the
  group trusts for it. No address and no list are needed ("How an app is
  copied from another group", below).
- **Where it came from:** an installed app's folder holds `source.json`,
  beside its own files: its name, version, license, the hash of its files,
  and where it came from (a pack's address and key, or the group and member
  who copied it). A copy carries it, so a person sees who made an app and
  who brought it before saying yes.

What holds for every app, whatever its source:

1. What runs is what was checked: an install or update is pinned by the
   hash of its files, never a moving branch.
2. Nothing runs without its person's yes, per version ("Open the new
   version", [DESIGN §3](DESIGN.md)).
3. No app is trusted more for where it came from: the same page policy
   and the same `svrngs check` for a pack's app, a copied one and a
   hand-made one.
4. Installed means held: the files are in the group's folder, so a pack
   that goes away breaks nothing a group has.
5. A group made by an earlier release keeps its copies with no step.

Where the pack can't be reached, **Add an app** says so and offers the copy
from another group.

### How the pack is published and read

- **In the release:** `get/pack.json`, beside the tarballs, made by
  `svrngs pack apps` from the release commit's `apps/`
  (`scripts/build-release.sh`) and listed in the same `SHA256SUMS` the
  release key signs (`scripts/release.sh`). No new
  key, host or catalog: it rides the signed release self-update already
  trusts.
- **The list:** [`apps/pack.txt`](../apps/pack.txt), one app a line: its
  name in a group, its folder under `apps/`, its license, and its files
  beside `index.html` and `index.js`. Each goes with `apps/kit/kit.js` as
  `kit.js`; svrngs adds its own `look.css` as it installs, as it does for
  Give and House rules.
- **`pack.json`:** `{"version", "apps": [{"name", "license", "files":
  [[path, text], ...]}]}`, `version` the svrngs release that made it. Each
  name is an app's name (one part, as a lend's) and each path one under the
  app's folder, refused as the pack is read otherwise.
- **The address and key:** the page this computer was installed from (the
  `origin` file `install.sh` writes); a computer that keeps none, put there
  by a package or built from source, reads svrngs's, `https://group.svrnme.sh`
  (`crates/svrngs-node/src/pack.rs` `PAGE`; the operator, 2026-12-20: "Fall
  back to our page"), as a group that keeps no relay meets at svrngs's. The
  kept page changes it, as a group's own relay does. Either way the pack is
  read only once its sums are signed by a release key no earlier than the
  svrngs running, as an update is (`crates/svrngs-node/src/update.rs`
  `latest`), and only where the bytes match their line.
- **When:** at start and every hour, every minute while it can't be read
  (a debug build reads its checkout once, at start).
  A pack once read is kept over a later failure, since it was checked, so
  **Add an app** works offline after one read, until svrngs restarts: it is
  held in memory, never written down, so a svrngs started offline lists none
  of the pack's apps until it reads the pack again.
- **`source.json`**, written last into the app's folder:

  ```json
  {
    "name": "Money",
    "version": "1.24.0",
    "license": "AGPL-3.0-or-later",
    "hash": "<SHA-256 of the app's files' SHA256SUMS>",
    "from": { "pack": "https://group.svrnme.sh/get/", "key": "<the signing key, hex>" }
  }
  ```

  `hash` is the SHA-256 of the lines `<SHA-256 of the file>  <path>`, one
  per file written beside it, `look.css` among them and `source.json` not,
  in the order of their paths. V1.23.0 wrote it over the pack's files
  alone, in the pack's order; nothing reads it yet, so those stay as they
  are.
- **Dev builds and tests:** a debug build reads its pack from its own
  checkout's `apps/` by the same code (`crates/svrngs-node/src/pack.rs`
  `made`), at start, with no network; `from` is `{"checkout": <its
  apps/>}`. `svrngs pack apps` prints the same pack
  (`crates/svrngs/tests/new.rs`).
- **What Add an app says without it:** the shelf lists Give and House
  rules, and above them why the examples aren't there, what stopped and
  what to do: still asking; the page can't be reached (it asks again every
  minute: check this computer's connection); or what it offers is refused
  (not signed by the release key, older than this svrngs, or not what its
  signed list names). The group's lends carry it as `unpacked` (app
  contract 1.3); bringing one of the pack's apps then says the same. What
  the person's other groups carry is offered all the same.

### How an app is copied from another group

- **Where:** the home page's **Add an app**, under the examples. It lists
  what the person's other groups carry that this group hasn't and the shelf
  doesn't offer, each with the group it is from, and is there when the
  examples can't be read (`crates/svrngs-node/src/home/page/shelf.js`
  `elsewhere`). It is made from what this computer's own page already reads
  of each group. A phone's page holds one group and a key of its own in it,
  so it offers none.
- **Asked as:** `POST /shelf` takes `<the source group's id>/<the app's
  name>` beside the shelf's plain names (`crates/svrngs-node/src/carried.rs`
  `Ticks`).
- **Who may:** whoever asks must stand in both groups, checked on this
  computer at each ask, from a page or a phone. A group they aren't in is
  refused in the same words as one that doesn't exist.
- **What is copied:** the files the app runs as for the person asking, in the
  group it is from: their last yes, read by hash, never what its folder holds
  since (`carried.rs` `copied`). Every app ticked is read before any is
  written, so one that can't be read brings none. One already in the group is
  never written over.
- **What isn't:** what people put in it. An app's entries are in its group's
  record and its database is kept outside the folder, so neither is among its
  files. Give and House rules are svrngs's own, brought from svrngs whichever
  group is named, so the cards a group added to Give (`cards.json`) stay in
  it. An app's `schema.sql`, `reads.txt` and `sends.txt` say how it works and
  go with it. A file someone wrote a group's own words into by hand is one of
  the app's files, and is copied as one.
- **`source.json`** keeps everything the original's says (`name`, `version`,
  `license`, `from`), with `hash` worked out again over the files copied, and
  gains who brought it:

  ```json
  "copied": { "group": "<the source group's id>", "by": "ana", "by_key": "<their first key, hex>" }
  ```

  The group is its id, never its name: the file is read by everyone in the
  group it lands in, and the source group's name isn't theirs to know. A copy
  of a copy says the last one; `from` still says where the app began. An app
  whose folder has no `source.json`, or one that doesn't read, gets `name`,
  `hash` and `copied`, and no version, license or origin it never stated. A
  reader takes `copied` as absent where an earlier svrngs wrote the file.

## First proof

1. **Money from the pack:** A fresh install, no example in its binary,
   adds Money to a new group from the release's list; a friend joins by
   the usual link on a phone and adds an expense; a group made by the
   last release keeps its Money with no step. The same release drops
   Money and Events from `shelf.txt`.
2. **Drop:** On a clean computer, start from `/apps/`, download and open
   Drop, and post a note to the private board. Set up svrngs, add a
   separate board to a group, and have a friend open it from the chat link
   and post. Verify that the private note never appears on the shared
   board and the app is private until the share is confirmed.
3. **Model Kit:** Use the same release job to include the model server
   and the starter model. Start from the download page and hear a
   sentence generated locally. Share the model and see it discovered
   by the friend's Pantry.
4. **The next example:** Add its folder and declaration. The same job
   produces a working download, a public page, and a shelf entry,
   without changes outside the app.

Record a newcomer starting at the public link, with no prior setup or
coaching, and measure time to the first real local result. Judge the
15-minute bar separately on each supported platform before claiming it.
