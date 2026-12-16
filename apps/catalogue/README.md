# Catalogue

The reference app for letting a group govern an app
([APP_CONTRACT.md](../../../svrn-docs/rings/current/APP_CONTRACT.md) in svrn-docs): one fixed film, which a
group's curator can feature for a number of days. Anyone the lend reaches can see what is featured.

- **Shape:** lent. One computer runs it and keeps the featured period.
- **It keeps no list of who may change it.** The group decides who may feature the film, and svrngs's door
  checks each change against that decision before it reaches the app. A change the group refuses never
  arrives. The app answers only on this computer, so only the door reaches it.

## The change it takes

`POST /ops/v1/feature` with `{"days":N}` saves a feature period ending N days from now. Anything else under
`/ops/` is refused. `GET /featured` shows the film and the last period saved.

The lend declares the change in its `governed` field, with `max` narrowed to the most days the lender offers (at
most `MOST_DAYS` in `server.mjs`):

```json
"governed": { "v": 1, "ops": [{ "verb": "feature",
  "key": { "name": "days", "unit": "days", "min": 1, "max": 3, "step": 1, "may_lower": false } }] }
```

Its lender changes that most on their home page, under the lend ("Feature: up to [3] days at a time"), or with
`svrngs share films --most feature=3days`: as high as the declaration says and no higher, in its unit. The door reads
it at the next request.

## Its page

`GET /` is its own page: what is featured, and a **Feature it for N days** control. The person chooses the group
the change is for, from the groups svrngs tells the app they're in (`x-svrngs-pages`, served back as
`GET /houses`), and the button says the whole change before the click: "Feature it for 2 days as curator of
group 3fa2b1c9". The change goes with `x-svrngs-house: <house>` and `x-svrngs-role: curator`: the role it's made
under, for that one change. The page reads nothing about who holds a role. svrngs's door checks the group, the
person, their appointment and acceptance against the group's decision, and takes both headers off before the
change arrives (`heard.jsonl` records `role: null`). The role's name carries no authority: a group that names
the role otherwise refuses the change.

A lent app isn't told its groups' names, so a group shows as its page's host, or the start of its id.

## Run it

```sh
node apps/catalogue/server.mjs --port 4410 --keep "$HOME/catalogue"
```

`heard.jsonl` in the `--keep` folder lists every change that reached it and what it did.
