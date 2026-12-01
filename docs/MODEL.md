# The svrngs model

Your group keeps its own record, and people can lend their friends what
runs on their computers. For anything you can open, ask three questions:

1. **Authority:** Who can use it, and who can take that access away?
2. **State:** What survives if a computer goes away?
3. **Serving:** What does this address name, and what can answer it now?

*Kept* and *lent* are useful descriptions. They answer different questions:
a game can be lent from one computer while the group keeps copies of its
world. These are boundaries in the same program, not separate services.

For how to use it, see the [guide](guide/README.md). For the detailed rules
and where they live in code, see [Design](DESIGN.md) and
[Architecture](../ARCHITECTURE.md). Future work lives in [Plan](PLAN.md).

## Authority: who can act

**The group decides membership.** A person is identified within a group,
independently of their display name. The group links each enrolled device
to that person. The founder can remove someone until they hand that role
on and the recipient accepts. Other members can ask for removal. A removal
cuts off access based on that membership once the serving computer learns
of it, including open streams that no longer have an allowed route. It
does not erase anything already received, or remove the person from
another group. See [Who's in your group](guide/people.md).

**The lender decides who can use a local service.** For ordinary group
access the lender chooses groups, and both sides must still belong to one
of those groups. The lender can also grant a visit or trust a key for one
lend. A [library link](guide/borrow.md#what-to-know-first) is shareable
access, even when named for Film Club: the library trusts the link's key,
not Film Club's membership. Removing someone from Film Club does not
revoke the link they have. Stopping or replacing the link at the library
cuts off the old grant, including answers using it, without stopping the
program or other groups' grants. A carried app, by contrast, is offered
to its own group; no host chooses a second audience for it.

**The person decides what may act as them.** A device can sign its own
person's acts; a serving computer carries a phone's signed act rather than
signing as the phone's person. An app's access to its own entries does not
give it access to a friend's service. It needs the person's permission for
that use, and the friend's service must also allow it. A yes to reading
does not authorize sending. **What acts as you** brings devices, app
permissions and local access through Play or Wi-Fi together in the UI.
Opening access for a TV does not enroll it as a device.

**The app gets the identity the request was admitted with.** A named HTTP
request gets the person's group-scoped ID and display name; a guest is
identified as a guest, not as the host. A borrowed library request is
identified by the key that vouched for it, not a person's name. The app
still decides what to do with that identity, including whether to require
its own sign-in. See [what an app gets](DESIGN.md#3-the-shape).

A link or QR code is how you carry one of several operations. An
[invitation](guide/people.md#invite-people) admits a person;
[adding a device](guide/people.md#add-your-phone-or-another-computer)
enrolls another key for an existing person; a [visit](guide/people.md#have-a-guest)
opens a lender's services without joining a group. A library link conveys
access to one lend. A browser open starts a local session. An ordinary app
address locates the app and grants no access by itself. See
[how links work](guide/how-it-works.md) for the entry paths.

## State: what survives

| What | Where it is kept and what happens to copies |
|---|---|
| **Group record** (`svrngs/acts` for a carried app) | Group computers exchange signed entries. Given the same entries, they agree on which count. Each app reads its own part of the record. |
| **[Group folder](guide/folders.md)** | The group's computers sync files, including carried app files. A computer can know about a file before it has the bytes. Conflicting edits can leave two copies. The older `share --folder` command syncs only between computers that opted into that named folder. |
| **[App database](guide/database.md)** (`svrngs/sql`) | One database per app per group. Computers whose users accepted the app keep copies and merge changes when they reconnect. A copy can still be catching up. |
| **Local service files** | The service keeps its own data. Lending its port doesn't copy its files. [Give](guide/games.md#keep-a-game-for-the-group-with-give) explicitly puts snapshots in the group's folder and restores a chosen snapshot on a new host. It doesn't merge two game worlds. |

A write can be present on one computer before it reaches another. It
survives the loss of that computer only if a surviving copy has it. A
phone browser holds its own key and can save a pending signed act, but
does not keep a full copy of the group's state or serve it to peers.
Temporary bytes (`/v1/blob`) are kept for a limited time by computers
that put or fetch them, rather than synced as files in the group folder.

## Serving: what answers now

**A carried app is named by its group and app.** A reachable computer that
can serve the applicable version can answer the same app address as another
computer. A new version published by another member waits for the person's
yes before it runs as them. If the app needs its database too, it needs a
computer that keeps that database. Being awake is not enough.

**A lend is named by the lender's device and the lend's name.** Its
listing comes from that computer. To answer, the computer must be
reachable and the service must be running and approved to receive the
request. Sharing a port doesn't start a program, and stopping sharing
doesn't stop it. The runner owns the program's lifecycle. Approval is a
trust boundary: whatever answers next on the same port does not
automatically get the traffic or credentials sent to the service.
The relay carries connections; it doesn't choose what is lent or who is
admitted. A phone browser reaches supported pages through a computer;
it can't use raw game ports or borrow library links today.

## Put the three answers together

| Example | Who can act? | What survives? | What answers? |
|---|---|---|---|
| **Magnets** | Members of House open it as themselves. | `pack.json` is an app file; board moves merge in House's app database. Copying the app into another group doesn't copy the board. | The same House app address can be served by another eligible computer. |
| **Sam's Jellyfin** | People Sam lends to; Jellyfin can still require its own login. | Sam's library and watch history stay with Jellyfin unless it copies them elsewhere. | Sam's approved service. The bookmark is still valid when Sam sleeps, but it can't answer. |
| **Give's game** | Give follows the group's recorded choices about who runs it; the current host lends its game port to the group. | The latest copy to reach a surviving computer, which may be older than the last play. | One assigned host runs the game. A [Give web-app card](APP_ACCESS_AND_STOP.md#2-a--opening-is-the-obvious-action) already follows that assignment. A raw game still needs **Play** on the new host's row and the address it gives. |

Build apps on the [same public surface](guide/build.md) as the examples.
Give's hosting choices are Give's rules; svrngs supplies the record, folder,
and lending it uses. When designing a feature, say who can grant and revoke
it, what survives a lost disk, and whether a saved address still works after
a move. If any answer changes, name the contract that changes.
