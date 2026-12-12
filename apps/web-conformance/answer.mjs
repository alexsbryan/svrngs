// The conformance canary's sign-in (mwp-4; DESIGN §3, "The room", call 6):
// what a lend of the canary with accounts (serve.mjs, given the lender's
// key) declares as its sign-in, so the door signs each person in as
// themselves with nothing typed. Asked `POST /` by the door with the
// person's `x-svrngs-user`, the account name the door makes unique by
// their key (never `x-svrngs-person`, a name two people may share), it has
// the canary find or make that account by the lender's key, and answers
// its token as the
// person's secret and a bearer `authorization` of it. The door's stand-in,
// which a script stored where the canary's page reads its sign-in, retired
// with the sign-in hook (d78ec3021), and the door strips any `x-svrngs-*`
// a client sends, so nothing names it now.
//
//   node apps/web-conformance/answer.mjs <the canary's port> <lender's key>
//
// Listens on 127.0.0.1, any port, and prints `{"port": N}`. No dependency.
// CANARY_PLANT=one-account (its plant) answers the first person's account
// for everyone.
import http from 'node:http';

const [canary, lender] = process.argv.slice(2);
let first = null;

async function token(name) {
  const res = await fetch(`http://127.0.0.1:${canary}/accounts`, {
    method: 'POST',
    headers: { authorization: `Bearer ${lender}`, 'content-type': 'application/json' },
    body: JSON.stringify({ name }),
  });
  if (!res.ok) throw new Error(`the canary made no account for ${name}: ${res.status}`);
  return (await res.json()).token;
}

const server = http.createServer(async (req, res) => {
  const user = req.headers['x-svrngs-user'];
  if (req.method !== 'POST' || !user) {
    res.writeHead(400).end('asked with no account name');
    return;
  }
  try {
    if (process.env.CANARY_PLANT === 'one-account') first ??= user;
    const secret = await token(first ?? user);
    res.writeHead(200, { 'content-type': 'application/json' });
    res.end(JSON.stringify({ secret, headers: { authorization: `Bearer ${secret}` } }));
  } catch (e) {
    res.writeHead(502).end(String(e));
  }
});

server.listen(0, '127.0.0.1', () => console.log(JSON.stringify({ port: server.address().port })));
