# Money

Who owes whom in a group, and for what. Nobody owes anything until they say
yes themselves.

- **Shape:** carried. A page in each person's browser; its entries are the
  group's.
- **Run it:** bring it from your home page (**Add an app**, Money). It's
  already in your group's folder after that, at `apps/Money/`.
- **How it's made:** `index.html` and `index.js` are the page. `expenses.js`
  folds the group's entries into balances, and holds the one validator.
- **Change it:** [try a small fork](#try-a-small-fork).

## Try a small fork

Run `node apps/preview.mjs` and open **Money as Sam**. Add a pizza and
name Ana and Bo. In separate tabs, open Money as each and confirm.
Pending shares are estimates; the confirmed balance only includes people
who said they were in. Tick **Split by exact amounts** to give each their
part instead; each still says yes to their own. A payment is a record of money that already moved.
The person who recorded it can undo that entry. Whoever added an expense
can change or delete it; a change asks everyone in on it again.

First change: show **Paid so far** under the confirmed balance in
`index.js`. Sum the `cents` in `state.settled` for payments whose `from`
equals `me`, then show it with `money(total)`. Refresh the preview and
check that taking back a record changes the total too. No new entry or
change to the split rules is needed.
[Bring the fork to a group](../../docs/guide/build.md#share-the-finished-app)
once you like it.

Tests: `expenses.test.mjs` and `laws.test.mjs` (the sums and their laws),
`canary.mjs` (two computers' copies fold the same). `scripts/check.sh` runs
them. `nouns.txt` keeps Money's words out of svrngs's own code.
