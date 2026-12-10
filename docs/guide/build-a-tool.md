# Build a tool on your group

If you'd reach for Supabase or Firebase to back a small tool, your group
can be its backend instead. The tool is a folder of HTML and JavaScript in
the group's folder; the group's computers keep its data and say who is
using it. There's no server to run and no account to make.

## What you know, and what it is here

| You know | Here |
|---|---|
| Sign-in | None to build. Every request your page makes arrives as the person using it, already checked: `GET svrngs/acts` gives your page `you` and `you_key` ([what it gives you](build.md#what-svrngsacts-gives-you)). |
| Database | A `schema.sql` beside your page. Read with SQL, write by naming rows ([the group's database](database.md)). |
| Realtime | An `EventSource` on a query: it sends the rows again each time they change ([read](database.md#read)). |
| Row rules | A table whose key starts with `person_key` keeps each row its person's. Anyone reads it; only that person's devices change it ([whose row it is](database.md#whose-row-it-is)). |
| Storage | Not yet. A `file` column holds a file's name today; the files themselves come in a later release. Keep a longer value in rows, or lend a program that keeps files. |
| Hosting | None. The folder is in the group, so it's on every member's computer, and it opens from a computer or a phone while any of them is on. |
| Server code | None in the folder. For logic that has to run somewhere, [lend a server](build.md#or-lend-a-server-on-a-port). |

The trade: everything in the database is the whole group's. Every member's
computer keeps every row, so nothing in it is private from the others
([what everyone sees](database.md#what-everyone-sees)).

## A shopping list, in 65 lines

Each person adds what they want; anyone sees the whole list, and only you
can take yours off. Make a group of your own to try it in, `svrngs new
Test`, and put three files in `~/svrngs/Test/apps/shopping/`. **Folder
location** on the group's home page says where the folder really is.

`schema.sql`, one owned table:

```sql
CREATE TABLE wants (
  person_key TEXT NOT NULL,
  item TEXT NOT NULL,
  PRIMARY KEY (person_key, item)
) STRICT;
```

`index.html`:

```html
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Shopping</title>
<script type="module" src="index.js"></script>
</head>
<body>
<h1>Shopping</h1>
<ul id="list"></ul>
<form id="add"><label>Add <input id="item"></label> <button>Add it</button></form>
<p id="said" role="status"></p>
</body>
</html>
```

`index.js`:

```js
const SQL = 'svrngs/sql';
const $ = (id) => document.getElementById(id);
const say = (words) => { $('said').textContent = words; };
const write = async (rows) => {
  const r = await fetch(SQL, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ write: rows }),
  });
  if (!r.ok) say(`Not saved: ${(await r.json().catch(() => ({}))).words ?? r.status}`);
  return r.ok;
};

const { you_key, spans } = await (await fetch('svrngs/acts')).json();
const names = new Map((spans ?? []).map((s) => [s.person_key, s.person]));

function draw(rows) {
  $('list').replaceChildren(...rows.map(({ person_key, item }) => {
    const li = document.createElement('li');
    li.textContent = `${item}, for ${names.get(person_key) ?? 'someone new'}`;
    if (person_key === you_key) {
      const off = document.createElement('button');
      off.textContent = `Take ${item} off`;
      off.onclick = () => write([{ delete: 'wants', key: { person_key, item } }]);
      li.append(' ', off);
    }
    return li;
  }));
}

const q = 'SELECT person_key, item FROM wants ORDER BY item';
const live = new EventSource(`${SQL}?q=${encodeURIComponent(q)}`);
live.onmessage = (e) => {
  const { rows, syncing } = JSON.parse(e.data);
  if (syncing) return say('Still syncing with your group…');
  say('');
  draw(rows);
};
live.onerror = () => say('Your group’s computers can’t be reached right now.');

$('add').onsubmit = async (e) => {
  e.preventDefault();
  const item = $('item').value.trim().toLowerCase();
  if (item && await write([{ insert: 'wants', row: { person_key: you_key, item } }])) $('item').value = '';
};
```

Check it, then open it from the group's home page:

```
svrngs check ~/svrngs/Test/apps/shopping
```

Nothing in it signs anyone in, yet the list shows who wants what, and a
page that tries to take off someone else's item is refused.

## Open it on your phone

On your home page, open Test and press **Add your phone or another
computer** ([People](people.md#add-your-phone-or-another-computer)). Open
that link on your phone, with nothing installed, then tap **shopping** on
the group's page. Add an item there, and it appears on your computer's
list.

The phone keeps no copy of the list: it reads and writes through a
computer in the group, so one has to be on and awake. When none is, the
`live.onerror` line above says **Your group’s computers can’t be reached
right now.**, never an empty list.

## Next

- To see two people, make a second test computer on the same machine
  ([test your app](database.md#test-your-app)).
- To bring it to your real group, copy the folder into that group's `apps/`
  ([share the finished app](build.md#share-the-finished-app)).
- For a bigger example, open Magnets: a fridge of word magnets, with live
  updates, a warm outage and nothing lost
  ([start from Magnets](database.md#start-from-magnets)).
- The shapes that merge well when two people change things apart are on
  [their own page](database-patterns.md).
