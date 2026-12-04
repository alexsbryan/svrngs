// Shared original signing vectors and request builders, not a store substitute.
import assert from 'node:assert/strict';
import {
  createCipheriv,
  createHash,
  createPrivateKey,
  createPublicKey,
  randomBytes,
  sign,
} from 'node:crypto';
import { derive } from '../../resolver/handler.mjs';

export const ownerKey = createPrivateKey({
  key: Buffer.from(`302e020100300506032b657004220420${'01'.repeat(32)}`, 'hex'),
  format: 'der',
  type: 'pkcs8',
});
export const owner = createPublicKey(ownerKey)
  .export({ format: 'der', type: 'spki' })
  .subarray(-32)
  .toString('hex');
export const otherKey = createPrivateKey({
  key: Buffer.from(`302e020100300506032b657004220420${'02'.repeat(32)}`, 'hex'),
  format: 'der',
  type: 'pkcs8',
});
export const hash = (text) => createHash('sha256').update(text).digest('hex');
// A fixture's pepper, given through createResolver's config as the token is.
export const pepper = Buffer.alloc(32, 7).toString('base64url');
// The name the store finds a phrase's reservation by, under that pepper.
export const index = (phrase, under = pepper) =>
  derive(Buffer.from(under, 'base64url'), 'index', phrase).toString('hex');
// The invitation a lookup of `phrase` opens, sealed by this instrument apart
// from handler.mjs's own seal: AES-256-GCM's nonce, tag and ciphertext.
export function sealed(phrase, value) {
  const nonce = randomBytes(12);
  const key = derive(Buffer.from(pepper, 'base64url'), 'secret', phrase);
  const cipher = createCipheriv('aes-256-gcm', key, nonce);
  const text = Buffer.concat([cipher.update(JSON.stringify(value)), cipher.final()]);
  return Buffer.concat([nonce, cipher.getAuthTag(), text]).toString('base64url');
}
export const fixed = 'acorn-basil-robin-0042';
// A five-word phrase, the shape issued before, which still resolves.
export const old = 'acid-acorn-acre-acts-afar';
export const seconds = () => Math.floor(Date.now() / 1000);
export const body = (changes = {}) => ({
  action: 'publish',
  id: 'ab'.repeat(32),
  group: 'house',
  token: 'ordinary-invitation',
  until: seconds() + 3600,
  page: 'https://svrnme.sh',
  ...changes,
});
export function mutation(value, key = ownerKey, domain = 'onboarding') {
  const raw = typeof value === 'string' ? value : JSON.stringify(value);
  const publicKey = createPublicKey(key)
    .export({ format: 'der', type: 'spki' })
    .subarray(-32)
    .toString('hex');
  return new Request('https://join.example/', {
    method: 'POST',
    headers: {
      'x-svrngs-key': publicKey,
      'x-svrngs-signature': sign(null, Buffer.from(`svrngs-app:${domain}:${raw}`), key).toString(
        'hex',
      ),
    },
    body: raw,
  });
}
export async function refused(response) {
  assert.equal(response.status, 503);
  assert.equal(response.headers.get('retry-after'), '60');
  const text = await response.text();
  assert.match(text, /Joining is temporarily unavailable/);
  assert.match(text, /at least a minute/);
  assert.match(text, /send the link in a chat or show its QR code/);
  assert.doesNotMatch(text, /invitation has ended/);
}
