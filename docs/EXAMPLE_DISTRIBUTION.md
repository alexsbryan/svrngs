# Example app distribution

Agreed 2026-12-02. Start after the current push; see [PLAN §1](PLAN.md#1-order-of-work).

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

- **Money — Add to House.** Bring the carried app into House's shared
  folder through the [existing shelf](../crates/svrngs-node/src/shelf.txt).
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

## First proof

1. **Drop:** On a clean computer, start from `/apps/`, download and open
   Drop, and post a note to the private board. Set up svrngs, add a
   separate board to a group, and have a friend open it from the chat link
   and post. Verify that the private note never appears on the shared
   board and the app is private until the share is confirmed.
2. **Model Kit:** Use the same release job to include the model server
   and the starter model. Start from the download page and hear a
   sentence generated locally. Share the model and see it discovered
   by the friend's Pantry.
3. **The next example:** Add its folder and declaration. The same job
   produces a working download, a public page, and a shelf entry,
   without changes outside the app.

Record a newcomer starting at the public link, with no prior setup or
coaching, and measure time to the first real local result. Judge the
15-minute bar separately on each supported platform before claiming it.
