# Addressed invitations: from a GitHub profile to a group

*Proposed spec · 2026-11-25 · Spike not run*

1. **Alex publishes once.** In svrngs, **Copy my invite address** copies a
   public line for his GitHub profile README:

   ```text
   svrngs invite address: svrngs-invite-v1:<public-key>
   ```

2. **Ana invites him in the issue.** She copies the address from Alex's actual
   GitHub profile, pastes it into **Invite someone by address**, and puts the
   resulting HTTPS link in her public issue: “@alexsbryan, join our group.”
3. **Alex opens the link and joins.** The link opens his installed svrngs,
   which uses his local signer. He sees who invited him and to which group,
   then presses **Join**. The same link gives other readers no private preview
   or way in, even if they click first.

The profile is where Ana gets Alex's public key. svrngs pins that exact key
when she issues the invitation. Acceptance requires no GitHub login or API
call. A profile edit affects future invitations; it cannot redirect one that
already names a key. For the first build, Alex opens the link on a device
that already has his invite signer. A device without the signer says to open
the link where he set up his invite address.

## Public link, private proof

- **Address.** A versioned public verification key, reusable across
  invitations. Its private signer stays with Alex's local client. It can
  authorize his membership device without becoming that device's key. The
  hosted landing page only hands the public reference to the installed client.
- **Link.** A distinct, versioned reference carrying the issuer's node key,
  contact hints, and an opaque invitation ID. It contains no bearer secret,
  recipient key, group seed, or admission proof. The GitHub comment can name
  Alex; the link gives outsiders no acceptance status.
- **Invitation.** The issuer's grant to one pinned recipient for one initial
  admission to one group. Use the existing one-day lifetime for the first
  build. The issuer can close a pending invite by ID. Addressed invites have
  independent lifetimes and leave ordinary links' supersession rule alone.

Dial the issuer over the existing authenticated redemption transport. For the
direct-key spike, the verified dialer must be the pinned recipient key. For
the portable address, the local signer signs a short-lived, purpose-specific
challenge covering the issuer, exact invitation ID (bound to one group),
joining device key, nonce and deadline. The device key must be the verified
dialer. The challenge discloses no private group details; the issuer checks
recipient proof before providing the preview.

Previewing and failed claims spend nothing. **Join** adds the device's normal
membership consent. At commit, recheck the proof, consent, issuer authority
and whether the invite is open. Counting the admission and consuming the
invite are one decision. Two eligible devices racing for one invite can
produce at most one admission. An exact retry after a lost reply returns the
same admission while that device still stands. Further devices use the
existing add-device flow; removal uses the group's existing removal path.

An unknown ID and an unauthorized caller get the same refusal. Unreachable
issuer is a separate outcome. Unrecognized invitation formats fail closed;
there is no fallback from an addressed reference to a bearer link.

## Spike, then build

**Spike: one public link, two joiners.** Use a throwaway group and the real
redemption and sync path. Pin Alex's existing device key by hand. This
exercises the boundary without making people exchange device keys in the
product. A local fixture can carry the URL; a CLI can open it for this spike.

| Exercise | Required observation |
|---|---|
| Bo has the same URL and opens first | No private preview, no admission, and no consumption. A made-up ID yields the same refusal. |
| Alex opens, then presses Join (or confirms in the spike client) | Preview alone writes no admission. Join counts one, and Alex can sync. A retry counts no second admission. |
| Ana closes a fresh invite, or it expires between preview and Join | The intended recipient cannot use it to gain admission. |
| An older client opens it; a normal link is opened as a control | The older client refuses the new form. The normal link still works. |

Plant a skipped recipient check and watch Bo's row fail. Save replies and
admission counts with the run.

**Implementation.** Reuse `Alpn::Redeem`, the verified dialer and the issuer's
serialized commit in [`redeem.rs`](../crates/svrngs-node/src/redeem.rs).
[Today's link](DESIGN.md#6-the-record) carries a shared secret; do not mint
one behind the addressed reference. Eudoxia's membership decision must check
the recipient constraint and one-use rule when it counts a signed admission.
Carry the evidence replicas need to check it, with a version an older judge
cannot count as an ordinary invite. The transport can reject a caller before
preview; it cannot confer membership.

**Product proof.** Add the portable signer, profile-address copy and issue
link handoff on one supported desktop platform. Repeat from a real GitHub
profile and public issue using a membership device Ana did not know in
advance. Show that only Alex can open and join without copying a command,
that a proof cannot be used for another invitation or device, and that at
most one authorized device can win a concurrent Join. GitHub automation,
signer recovery, and cross-device signer transfer can follow that proof.
