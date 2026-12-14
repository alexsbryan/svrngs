// The real storage owners in two same-origin tabs. Hold the network answer and
// holder check until a second transaction has committed. No real account or service.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { launch } from './page.mjs';

const source = (name) => readFileSync(new URL(`../${name}.js`, import.meta.url), 'utf8');
function functions(file, ...names) {
  const text = source(file);
  return names
    .map((name) => {
      const at = text.search(new RegExp(`^(async )?function ${name}\\(`, 'm'));
      assert.notEqual(at, -1, `${file} defines ${name}`);
      return text.slice(at, text.indexOf('\n}\n', at) + 2);
    })
    .join('\n');
}
const acts = source('page/acts');
const hand = source('page/hand');
const fixture = [
  "import * as store from './store.js';",
  functions('open', 'start', 'handedHere'),
  functions('lend', 'writeSigned', 'carried', 'judged'),
  functions('page/acts', 'carry', 'running'),
  acts.slice(acts.indexOf('export const io =')),
  hand.slice(
    hand.indexOf('export const readingOf'),
    hand.indexOf('// Whether', hand.indexOf('export const readingOf')),
  ),
  functions('page/hand', 'passLends', 'taken', 'withYes'),
  `
  const HEADER={REFUSED:'x-svrngs-refused'},OWN='trial', name='pass '+OWN, group=async()=>(await store.groups())[0];
  let handed, release, answer, late, sent=0;
  const checked=async()=>true,handedOn=()=>{},trace=()=>{},letGo=()=>{};
  const say=(kind,words)=>({kind,words}),silent=()=>'',unreached=()=>'offline';
  const approved=async()=> 'approval', posted=async()=>{sent++;throw Error('offline')};
  const unsigned_line=(actor,group,ts,seq,prev,act)=>[JSON.stringify({actor,seq,prev,id:act+'-'+seq}),new TextEncoder().encode(act)];
  const decode=()=>({label:OWN,holder:'holder',pass:'fresh',lends:[]});
  const wait=()=>new Promise(done=>{release=done});
  const holderMatches=async()=>{await wait();return true};
  const through=async(g,path,line)=>{await wait();return {id:line.id,counted:true}};
  const app={label:'App',key:'a',reads:['docs']};
  const lent=[app,{label:'Files',key:'b',kind:'docs'}];
  const read=async()=>{
    const g=await group();
    return {choice:g.reads.App.said, pending:g.unsent.map(l=>l.id),
      offered:passLends({},{lent,label:'App'},app,g).map(l=>l.label)};
  };
  async function begin(){
    const g=await group();
    late=()=>withYes({group:g, label:'App', lent, at:'/'},app);
    answer=io.carrying({group:g});
  }
  async function openPass(){
    location.hash='fresh';
    answer=start();
  }
  async function write(act='milk'){
    handed=await store.lendKept(name);
    return writeSigned({person:'Ana',kind:'Money',lenders:[]},'house',act,'grant');
  }
  async function finish(){release();await answer;}
  async function lines(){
    const x=await store.lendKept(name);
    return [x.pass,x.line?.seq,(x.unsent??[]).map(([,l])=>l.id)];
  }
  const stop=async()=>io.stopping({group:await group(),label:'App'});
  globalThis.trial={late:()=>late(),sent:()=>sent,ready:()=>!!release,store,group,stop,read,begin,finish,openPass,write,lines};
  `,
].join('\n');

// The two store versions shipped before the fix, with an approval waiting
// and an existing non-exportable holder key.
async function seed() {
  const key = (await crypto.subtle.generateKey('Ed25519', false, ['sign', 'verify'])).privateKey;
  const line = { id: 'approval', seq: 0 };
  const group = {
    id: 'house',
    token: 'joined',
    reads: { App: { said: 'yes', at: 1, lends: ['Files'] } },
    line,
    unsent: [line],
  };
  await new Promise((ok, no) => {
    const req = indexedDB.open('svrngs', 2);
    req.onupgradeneeded = () => {
      req.result.createObjectStore('seal').put('untouched', 'marker');
      req.result.createObjectStore('groups', { keyPath: 'id' }).put(group);
    };
    req.onerror = () => no(req.error);
    req.onsuccess = () => {
      req.result.close();
      ok();
    };
  });
  await new Promise((ok, no) => {
    const req = indexedDB.open('svrngs-lend', 1);
    req.onupgradeneeded = () =>
      req.result
        .createObjectStore('kept')
        .put({ key, pass: 'initial', holder: 'holder', label: 'trial' }, 'pass trial');
    req.onerror = () => no(req.error);
    req.onsuccess = () => {
      req.result.close();
      ok();
    };
  });
}
for (const engine of ['chromium', 'webkit']) {
  test(`${engine} keeps newer decisions and signed work through delayed replies`, async (t) => {
    const { context, close } = await launch(engine);
    t.after(close);
    await context.route('**/*', (route) => {
      const { pathname } = new URL(route.request().url());
      if (pathname === '/')
        return route.fulfill({
          body: '<script type="module" src="/trial.js"></script>',
          contentType: 'text/html',
        });
      return route.fulfill({
        body: pathname === '/store.js' ? source('store') : fixture,
        contentType: 'text/javascript',
      });
    });
    const [first, second] = await Promise.all([context.newPage(), context.newPage()]);
    for (const page of [first, second]) await page.goto('https://trial.example/');
    await first.evaluate(seed);
    await t.test('a late approval leaves Stop in force', async () => {
      await first.evaluate(() => globalThis.trial.begin());
      await first.waitForFunction(() => globalThis.trial?.ready());
      await second.evaluate(() => globalThis.trial.stop());
      const stopped = { choice: 'stop', pending: ['approval'], offered: ['App'] };
      assert.deepEqual(await second.evaluate(() => globalThis.trial.read()), stopped);
      await second.evaluate(async () => {
        const { store, group } = globalThis.trial;
        await store.opened(await group(), (current) =>
          current.unsent.push({ id: 'later', seq: 1 }),
        );
      });
      await first.evaluate(() => globalThis.trial.finish());
      assert.equal(
        await first.evaluate(async () => (await globalThis.trial.late()).reads.App.said),
        'stop',
      );
      await second.reload();
      assert.deepEqual(await second.evaluate(() => globalThis.trial.read()), {
        ...stopped,
        pending: ['later'],
      });
    });
    await t.test('a refreshed pass keeps the expense signed during verification', async () => {
      await second.evaluate(() => globalThis.trial.openPass());
      await second.waitForFunction(() => globalThis.trial.ready());
      await first.evaluate(() => globalThis.trial.write());
      assert.deepEqual(await first.evaluate(() => globalThis.trial.lines()), [
        'initial',
        0,
        ['milk-0'],
      ]);
      await second.evaluate(() => globalThis.trial.finish());
      await second.reload();
      assert.deepEqual(await second.evaluate(() => globalThis.trial.lines()), [
        'fresh',
        0,
        ['milk-0'],
      ]);
    });
    await t.test('a stale writer cannot replace a migrated record', async () => {
      const observed = await second.evaluate(async () => {
        const before = (name, version) =>
          new Promise((resolve) => {
            const request = indexedDB.open(name, version);
            request.onerror = () => resolve(request.error.name);
            request.onsuccess = () => {
              request.result.close();
              resolve('old writer opened');
            };
          });
        const marker = await new Promise((ok, no) => {
          const db = indexedDB.open('svrngs');
          db.onerror = () => no(db.error);
          db.onsuccess = () => {
            const get = db.result.transaction('seal').objectStore('seal').get('marker');
            get.onsuccess = () => ok(get.result);
            db.result.close();
          };
        });
        return [marker, await before('svrngs', 2), await before('svrngs-lend', 1)];
      });
      assert.deepEqual(observed, ['untouched', 'VersionError', 'VersionError']);
    });
    await t.test(
      'aborting the signed-line transaction sends nothing and keeps the tip',
      async () => {
        const result = await first.evaluate(async () => {
          const { lines, write, sent } = globalThis.trial;
          const before = await lines();
          const tries = sent();
          const put = IDBObjectStore.prototype.put;
          IDBObjectStore.prototype.put = function (...args) {
            const request = put.apply(this, args);
            if (this.name === 'kept') this.transaction.abort();
            return request;
          };
          try {
            await write('coffee');
            throw new Error('an aborted commit must fail');
          } catch (e) {
            if (!/abort|storage/i.test(e.message)) throw e;
          } finally {
            IDBObjectStore.prototype.put = put;
          }
          return [sent() - tries, before, await lines()];
        });
        assert.equal(result[0], 0);
        assert.deepEqual(result[1], result[2]);
      },
    );
    await t.test('only the winner at one tip sends, and a retry signs after it', async () => {
      const result = await first.evaluate(async () => {
        const { write, lines, sent } = globalThis.trial;
        const before = sent();
        const sign = crypto.subtle.sign.bind(crypto.subtle);
        let resume;
        const both = new Promise((done) => {
          resume = done;
        });
        let n = 0;
        crypto.subtle.sign = async (...args) => {
          if (++n === 2) resume();
          await both;
          return sign(...args);
        };
        const pair = await Promise.allSettled([write('coffee'), write('tea')]);
        crypto.subtle.sign = sign;
        const lost = pair.findIndex((x) => x.status === 'rejected');
        const sentOnce = sent() - before;
        const current = await lines();
        if (lost !== -1) await write(['coffee', 'tea'][lost]);
        return [pair.map((x) => x.status).sort(), sentOnce, current, await lines()];
      });
      assert.deepEqual(result[0], ['fulfilled', 'rejected']);
      assert.equal(result[1], 1);
      assert.equal(result[2][1], 1);
      assert.equal(result[3][1], 2);
      assert.deepEqual(result[3][2].map((id) => id.split('-')[0]).sort(), [
        'coffee',
        'milk',
        'tea',
      ]);
    });
  });
}
