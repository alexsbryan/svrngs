// SPDX-License-Identifier: AGPL-3.0-or-later
// The catalogue's own page: what is featured, and a change made as curator of a house the person chooses. It knows
// nobody's roles: it lists the houses svrngs says this person is in (`/houses`), and the change says which house and
// role it is made under (`x-svrngs-house`, `x-svrngs-role`), which svrngs's door checks against that house's decision.

// The role the change is made under, the catalogue's own word for whoever features a film.
const ROLE = 'curator';
const $ = (id) => /** @type {HTMLElement} */ (document.getElementById(id));
const days = /** @type {HTMLInputElement} */ ($('days'));
const send = /** @type {HTMLButtonElement} */ ($('send'));
const inRole = /** @type {HTMLInputElement} */ ($('in-role'));

const day = (n) => `${n} ${n === 1 ? 'day' : 'days'}`;
const until = (s) =>
  new Date(s * 1000).toLocaleString('en-GB', { dateStyle: 'medium', timeStyle: 'short' });

/** What is featured now, as any reader sees it. */
async function featured() {
  const seen = await (await fetch('/featured', { cache: 'no-store' })).json();
  $('film').textContent = seen.film.title;
  $('featured').textContent = seen.featured
    ? `Featured for ${day(seen.featured.days)}, until ${until(seen.featured.until)}.`
    : 'Not featured now.';
  return seen;
}

/** The house chosen, or none. */
const chosen = () =>
  /** @type {HTMLInputElement | null} */ (document.querySelector('input[name=house]:checked'));

/** The button says what the click will send: how long, as which role, through which house. */
function say() {
  const n = Number(days.value);
  const h = chosen();
  send.disabled = !h || !Number.isInteger(n) || n < 1;
  send.textContent = !h
    ? 'Choose the group this change is for'
    : inRole.checked
      ? `Feature it for ${day(n)} as ${ROLE} of ${h.dataset.label}`
      : `Feature it for ${day(n)} in ${h.dataset.label}, in no role`;
}

async function houses() {
  const told = await (await fetch('/houses', { cache: 'no-store' })).json();
  const as = $('as');
  for (const h of told.houses) {
    const radio = Object.assign(document.createElement('input'), {
      type: 'radio',
      name: 'house',
      value: h.id,
    });
    radio.dataset.label = h.label;
    radio.addEventListener('change', say);
    const label = document.createElement('label');
    label.append(radio, ` ${h.label}`);
    const p = document.createElement('p');
    p.append(label);
    as.append(p);
  }
  if (told.houses.length === 1)
    /** @type {HTMLInputElement} */ (as.querySelector('input')).checked = true;
  if (!told.houses.length)
    as.append('svrngs didn’t say which groups you’re in, so this page can’t offer one.');
  say();
}

$('feature').addEventListener('submit', async (submitted) => {
  submitted.preventDefault();
  const h = chosen();
  if (!h) return;
  send.disabled = true;
  $('said').textContent = 'Sending…';
  const res = await fetch('/ops/v1/feature', {
    method: 'POST',
    headers: {
      'content-type': 'application/json',
      'x-svrngs-house': h.value,
      ...(inRole.checked ? { 'x-svrngs-role': ROLE } : {}),
    },
    body: JSON.stringify({ days: Number(days.value) }),
  });
  const body = await res.json().catch(() => ({}));
  $('said').textContent = res.ok
    ? `Saved: featured for ${day(body.featured.days)}, until ${until(body.featured.until)}.`
    : (body.error ?? `Not saved (${res.status}).`);
  await featured();
  say();
});
days.addEventListener('input', say);
inRole.addEventListener('change', say);

void featured();
void houses();
