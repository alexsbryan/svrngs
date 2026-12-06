// The conformance canary's checks (serve.mjs), run in its page by whoever
// opened it: each answers `{ ok, saw }`, what it found beside whether it
// passed. Every address is relative to the page, so a check finds the
// canary wherever it opens, but the root's, which asks for the root.
(() => {
  const SIZE = 64 * 1024 * 1024;
  // How long a check waits for what it claims before it says it did not: a
  // hang guard, the tests' one (crates/svrngs-node/tests/common/timing.rs
  // `HANG_GUARD`), held here as this page has no import of it. Load only
  // makes a thing later; how long it took is a reading, never the claim.
  const HANG_GUARD_MS = 120_000;
  const byte = (i) => (i * 7 + (i >> 10)) & 255;
  const made = (from, to) => {
    const out = new Uint8Array(to - from + 1);
    for (let i = from; i <= to; i++) out[i - from] = byte(i);
    return out;
  };
  const sha = async (b) =>
    [...new Uint8Array(await crypto.subtle.digest('SHA-256', b))]
      .map((x) => x.toString(16).padStart(2, '0'))
      .join('');
  const within = (ms, p) =>
    Promise.race([
      p,
      new Promise((_, no) => setTimeout(() => no(new Error(`nothing within ${ms} ms`)), ms)),
    ]);
  // Each check cut at twice the hang guard, past the waits inside it, so
  // theirs are the words said.
  const judged =
    (f) =>
    async (...a) => {
      try {
        return await within(2 * HANG_GUARD_MS, f(...a));
      } catch (e) {
        return { ok: false, saw: String(e) };
      }
    };
  window.conformance = {
    // A page asking for `/`-absolute paths: `/abs.js` ran.
    root: judged(async () => ({ ok: window.__abs === 'ran', saw: String(window.__abs) })),
    // SharedArrayBuffer, which COOP and COEP give a page.
    isolated: judged(async () => {
      const sab =
        typeof SharedArrayBuffer === 'function' && new SharedArrayBuffer(8).byteLength === 8;
      return {
        ok: self.crossOriginIsolated === true && sab,
        saw: `crossOriginIsolated ${self.crossOriginIsolated}, SharedArrayBuffer ${sab}`,
      };
    }),
    // A Host check, and an absolute redirect built from the Host.
    host: judged(async () => {
      const res = await fetch('redirect');
      const text = await res.text();
      const want = new URL('landed', location.href).href;
      return {
        ok: res.ok && text === 'landed' && res.url === want,
        saw: `${res.status} ${res.url}: ${text}`,
      };
    }),
    // A range of the 64 MiB file, sha-exact.
    range: judged(async () => {
      const [from, to] = [20_000_000, 20_000_000 + 4 * 1024 * 1024 - 1];
      const res = await fetch('big.bin', { headers: { range: `bytes=${from}-${to}` } });
      const got = new Uint8Array(await res.arrayBuffer());
      const ok =
        res.status === 206 &&
        res.headers.get('content-range') === `bytes ${from}-${to}/${SIZE}` &&
        (await sha(got)) === (await sha(made(from, to)));
      return { ok, saw: `${res.status} ${res.headers.get('content-range')} ${got.length} bytes` };
    }),
    // Seeks back to back, as a person scrubbing does (u5-11): the 64 MiB
    // file played as sound, twenty seeks 250 ms apart, forward and back in
    // turn, then the last must play again — its time advancing past where
    // it was sent. Its start and its playing again are each waited for
    // under one hang guard; how long the last took, `again`, is a reading
    // the test says against Demo A's 5 s, never the claim.
    seeks: judged(async () => {
      const a = Object.assign(document.createElement('audio'), {
        muted: true,
        preload: 'auto',
        src: 'big.wav',
      });
      document.body.append(a);
      const by = performance.now() + HANG_GUARD_MS;
      const until = (f) =>
        new Promise((done) => {
          const t0 = performance.now();
          const look = () =>
            f()
              ? done(Math.round(performance.now() - t0))
              : performance.now() > by
                ? done(null)
                : setTimeout(look, 20);
          look();
        });
      try {
        await a.play();
        const began = await until(() => a.currentTime > 0.5);
        if (began === null)
          return {
            ok: false,
            saw: `it never began to play: readyState ${a.readyState}, error ${a.error?.code}`,
          };
        const at = [];
        for (let k = 0; k < 20; k++) {
          const to = (k % 2 ? 0.85 - k * 0.03 : 0.1 + k * 0.03) * a.duration;
          at.push(Math.round(to));
          a.currentTime = to;
          await new Promise((r) => setTimeout(r, 250));
        }
        const sent = new Date().toISOString();
        const last = at[at.length - 1];
        const again = await until(() => !a.seeking && !a.paused && a.currentTime > last + 0.25);
        const saw = `began in ${began} ms; twenty seeks to ${at.join(', ')} s; the last played again ${again === null ? 'not within the hang guard' : `in ${again} ms`} after the twentieth was sent, ${sent} less 250 ms: readyState ${a.readyState}, at ${a.currentTime.toFixed(2)} s`;
        return { ok: again !== null, saw, again };
      } finally {
        a.pause();
        a.removeAttribute('src');
        a.load();
        a.remove();
      }
    }),
    // The whole 64 MiB uploaded, which the canary reads as it streams.
    upload: judged(async () => {
      const body = made(0, SIZE - 1);
      // Told its length, as Paperless's parser needs (u5-catalogue-dry).
      const want = `${SIZE} ${await sha(body)} ${SIZE}`;
      const res = await fetch('upload', { method: 'POST', body: new Blob([body]) });
      const text = await res.text();
      return { ok: res.ok && text === want, saw: `${res.status} ${text}` };
    }),
    // A plain fetch after a quiet as long as the one before #65's lost
    // upload (u5-12): 28 s with nothing asked, then a page.
    idle: judged(async () => {
      await new Promise((r) => setTimeout(r, 28_000));
      const res = await fetch('landed');
      const text = await res.text();
      return { ok: res.ok && text === 'landed', saw: `${res.status} ${text}` };
    }),
    // A WebSocket echo, its state read as a page reads it: against the
    // socket's own constants, as Home Assistant's library does.
    websocket: judged(
      () =>
        new Promise((done) => {
          const url = new URL('ws', location.href);
          url.protocol = url.protocol === 'https:' ? 'wss:' : 'ws:';
          const ws = new WebSocket(url);
          const said = `ping ${Math.random()}`;
          ws.onopen = () => ws.send(said);
          ws.onmessage = (e) => {
            const open = ws.OPEN === 1 && ws.readyState === ws.OPEN;
            done({
              ok: e.data === said && open,
              saw: `echoed ${e.data}; readyState ${ws.readyState}, OPEN ${ws.OPEN}`,
            });
            ws.close();
          };
          ws.onerror = () => done({ ok: false, saw: 'the socket failed' });
        }),
    ),
    // Its own service worker, answering `sw-probe`: where svrngs carries the
    // canary, in a realm of its own, never inside svrngs's worker (DESIGN §3).
    worker: judged(async () => {
      await navigator.serviceWorker.register('app-sw.js', { scope: './' });
      await navigator.serviceWorker.ready;
      if (!navigator.serviceWorker.controller) {
        await new Promise((r) =>
          navigator.serviceWorker.addEventListener('controllerchange', r, { once: true }),
        );
      }
      const text = await (await fetch('sw-probe')).text();
      return { ok: text === "from the app's worker", saw: text };
    }),
    // Its own worker's answer sent a piece at a time, open until the page
    // asks its end: the first piece read while it is open, then the rest.
    pieces: judged(async () => {
      await navigator.serviceWorker.register('app-sw.js', { scope: './' });
      await navigator.serviceWorker.ready;
      const read = async () => {
        const reader = (await fetch('sw-pieces')).body.getReader();
        const first = new TextDecoder().decode((await reader.read()).value);
        await fetch('sw-pieces-end');
        const rest = new TextDecoder().decode((await reader.read()).value);
        return `${first}, then ${rest}, ended ${(await reader.read()).done}`;
      };
      const late = new Promise((r) =>
        setTimeout(r, HANG_GUARD_MS, 'no piece within the hang guard, its answer still open'),
      );
      const saw = await Promise.race([read(), late]);
      return { ok: saw === 'one, then two, ended true', saw };
    }),
    // A page it opens, a frame and a worker it starts, each at an address
    // its own worker answers with a probe under no policy: each comes from
    // the lend, under the lend's policy, which refuses `eval`, since an
    // answer's headers set a document's or a worker's policy (DESIGN §3).
    documents: judged(async () => {
      await navigator.serviceWorker.register('app-sw.js', { scope: './' });
      const channel = new BroadcastChannel('realm');
      const saw = {};
      const all = new Promise((done) => {
        channel.onmessage = ({ data }) => {
          saw[data.which] = data;
          if (Object.keys(saw).length === 3) done();
        };
      });
      const opened = window.open('realm-page.html');
      const frame = Object.assign(document.createElement('iframe'), { src: 'realm-frame.html' });
      const nested = new Worker('realm-nested.js');
      // One that never will is said at once, not waited out: a frame that
      // loaded no page of the lend's, whose probe, a classic script, says
      // before its frame's load (svrngs's refusal, unreadable under its
      // sandbox), or a worker whose script never ran. The frame's first,
      // blank document is not its answer. The page opened is left to the
      // hang guard: its open goes by svrngs's own pages first.
      const never = new Promise((done) => {
        frame.addEventListener('load', () => {
          const page = frame.contentDocument;
          if (page?.URL === 'about:blank') return;
          if (!page?.querySelector('script[src="realm-probe.js"]'))
            done({ frame: page?.body?.innerText ?? 'the frame is not readable' });
        });
        nested.addEventListener('error', () => done({ worker: 'its script did not run' }));
      });
      document.body.append(frame);
      const hung = new Promise((r) => setTimeout(r, HANG_GUARD_MS));
      const unsaid = await Promise.race([all, never, hung]);
      opened?.close();
      frame.remove();
      nested.terminate();
      channel.close();
      const ok = ['page', 'frame', 'worker'].every(
        (w) => saw[w]?.from === 'lend' && saw[w]?.eval === 'EvalError',
      );
      return { ok, saw: JSON.stringify(unsaid ? { ...saw, never: unsaid } : saw) };
    }),
    // A cookie sign-in: the cookie set, then sent, and read by the page
    // before any reload, as Immich reads its sign-in's.
    signin: judged(async () => {
      const { who } = await (await fetch('signin', { method: 'POST' })).json();
      const now = document.cookie;
      const me = await (await fetch('me')).json();
      const ok =
        me.cookie.includes(`canary-${who}=`) &&
        me.cookie.includes(`canary-${who}-hidden=1`) &&
        now.includes(`canary-${who}=`) &&
        !now.includes('hidden');
      return { ok, saw: `sent ${me.cookie}; the page read ${now}`, who };
    }),
    // Signed in by the lend (mwp-4; answer.mjs): the token the page stored,
    // as a query; the bearer the door sets; and a redirect carrying the
    // token. Each names one account, and the page holds no token but the
    // one it stored, the door's stand-in.
    account: judged(async () => {
      const stored = localStorage.getItem('canary-token');
      const query = await (await fetch(`whoami?token=${stored}`)).json();
      const bearer = await (await fetch('whoami')).json();
      const res = await fetch('account');
      const moved = await res.json();
      const tokens = [
        query.token,
        bearer.token,
        moved.token,
        new URL(res.url).searchParams.get('token'),
      ];
      const ok =
        Boolean(query.who) &&
        bearer.who === query.who &&
        moved.who === query.who &&
        tokens.every((t) => t === stored);
      return {
        ok,
        saw: `stored ${stored}; by query ${query.who}, by bearer ${bearer.who}, redirected to ${res.url} as ${moved.who}; tokens ${tokens.join(' ')}`,
        who: query.who,
      };
    }),
    // A post an app takes only from its own address, as Django's origin
    // check does (Paperless-ngx).
    // Asked twice: by fetch, and by a form, whose post a browser sends as
    // it navigates (Paperless's sign-in), into a frame.
    guarded: judged(async () => {
      const res = await fetch('guarded', { method: 'POST', body: 'x' });
      const fetched = `${res.status} ${await res.text()}`;
      const frame = Object.assign(document.createElement('iframe'), { name: 'guarded' });
      document.body.append(frame);
      const form = Object.assign(document.createElement('form'), {
        method: 'POST',
        action: 'guarded',
        target: 'guarded',
      });
      document.body.append(form);
      const landed = new Promise((r) => frame.addEventListener('load', r, { once: true }));
      form.submit();
      await landed;
      const posted = frame.contentDocument?.body?.innerText ?? 'the frame is not readable';
      frame.remove();
      form.remove();
      return {
        ok: res.ok && posted.startsWith('taken'),
        saw: `fetch: ${fetched}; form: ${posted}`,
      };
    }),
    // After a reload: the page reads its cookie, and not the HttpOnly one.
    cookie: judged(async (who) => {
      const c = document.cookie;
      return { ok: c.includes(`canary-${who}=`) && !c.includes('hidden'), saw: c };
    }),
    // Local storage: what was here before this page wrote, then written.
    stored: judged(async (who) => {
      const before = localStorage.getItem('canary');
      localStorage.setItem('canary', who);
      return { ok: true, saw: before };
    }),
    // After a reload: what this page wrote reads back.
    storage: judged(async (who) => ({
      ok: localStorage.getItem('canary') === who,
      saw: localStorage.getItem('canary'),
    })),
  };
})();
