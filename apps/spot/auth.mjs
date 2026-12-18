// SPDX-License-Identifier: AGPL-3.0-or-later
// Spot's upstream credentials: ChatGPT and Claude OAuth files (refreshed atomically), and API keys.

import { chmodSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';

export const CHATGPT_CLIENT_ID = 'app_EMoamEEZ73f0CkXaXp7hrann';
export const CLAUDE_CLIENT_ID = '9d1c250a-e61b-44d9-88ed-5944d1962f5e';
const CHATGPT_TOKEN_URL = 'https://auth.openai.com/oauth/token';
const CLAUDE_TOKEN_URL = 'https://platform.claude.com/v1/oauth/token';

/** Seconds or milliseconds since the epoch as milliseconds; a missing or zero value is none. */
const asMs = (v) => {
  if (typeof v !== 'number' || !Number.isFinite(v) || v <= 0) return null;
  return v > 1e12 ? v : v * 1000;
};

/** A token answer's lifetime: `expires_in` is seconds from now; `expires_at` is an instant. */
const expiryFrom = (answer, access) => {
  if (
    typeof answer.expires_in === 'number' &&
    Number.isFinite(answer.expires_in) &&
    answer.expires_in > 0
  ) {
    return Date.now() + answer.expires_in * 1000;
  }
  return asMs(answer.expires_at) ?? jwtExpiry(access);
};

export function jwtClaims(token) {
  try {
    const part = String(token).split('.')[1];
    if (!part) return null;
    const padded = part.replaceAll('-', '+').replaceAll('_', '/');
    return JSON.parse(Buffer.from(padded, 'base64').toString('utf8'));
  } catch {
    return null;
  }
}

const jwtExpiry = (token) => {
  const exp = jwtClaims(token)?.exp;
  return typeof exp === 'number' ? exp * 1000 : null;
};

const chatgptAccount = (token) => {
  if (!token) return null;
  const claims = jwtClaims(token);
  if (!claims) return null;
  return (
    claims['https://api.openai.com/auth']?.chatgpt_account_id ?? claims.chatgpt_account_id ?? null
  );
};

const readJson = (path) => {
  const text = readFileSync(path, 'utf8');
  try {
    return JSON.parse(text);
  } catch (e) {
    throw new Error(`spot: ${path} is not JSON: ${e.message}`);
  }
};

const atomicWrite = (path, doc) => {
  const tmp = join(dirname(path), `.${basename(path)}.spot-${process.pid}.tmp`);
  writeFileSync(tmp, `${JSON.stringify(doc, null, 2)}\n`, { mode: 0o600 });
  renameSync(tmp, path);
  try {
    chmodSync(path, 0o600);
  } catch {}
};

const briefError = (text) => {
  let said = '';
  try {
    const json = JSON.parse(text);
    said = json?.error?.message ?? json?.error_description ?? json?.message ?? '';
  } catch {
    said = text;
  }
  return String(said || 'no message')
    .replace(/\s+/g, ' ')
    .trim()
    .slice(0, 240);
};

export function detectAuthKind(path) {
  if (!path) return null;
  try {
    const doc = JSON.parse(readFileSync(path, 'utf8'));
    if (doc.claudeAiOauth) return 'claude';
    if (doc.tokens || doc.openai || doc.codex) {
      const entry = doc.tokens ?? doc.openai ?? doc.codex;
      if (
        entry &&
        typeof entry === 'object' &&
        ('access' in entry || 'refresh' in entry || 'access_token' in entry)
      ) {
        return 'chatgpt';
      }
    }
    if ('access_token' in doc || 'refresh_token' in doc) return null;
  } catch {}
  return null;
}

/** A static bearer key: a plain key file, a JSON key, or an entry in an opencode-style auth map. */
export function makeApiKeyAuth({ auth, authProvider, apiKeyFile, env = process.env }) {
  let key = null;
  if (apiKeyFile) {
    key = readFileSync(apiKeyFile, 'utf8').trim();
    if (!key) throw new Error(`spot: ${apiKeyFile} is empty`);
  } else if (auth) {
    const text = readFileSync(auth, 'utf8');
    let doc = null;
    try {
      doc = JSON.parse(text);
    } catch {
      doc = null;
    }
    if (!doc) {
      key = text.trim();
    } else {
      let entry = doc;
      if (authProvider) {
        entry = doc[authProvider];
        if (!entry) throw new Error(`spot: ${auth} has no ${authProvider} entry`);
      }
      if (typeof entry === 'string') key = entry;
      else if (entry && typeof entry === 'object') {
        key = entry.key ?? entry.apiKey ?? entry.api_key ?? entry.token ?? entry.access ?? null;
      }
    }
    if (!key) throw new Error(`spot: no API key found in ${auth}`);
  } else if (env.OPENAI_API_KEY) {
    key = env.OPENAI_API_KEY;
  } else {
    throw new Error('say the provider credential: --auth <file> or --api-key-file <file>');
  }
  return {
    kind: 'api-key',
    canRefresh: false,
    async headers() {
      return { authorization: `Bearer ${key}` };
    },
    async refresh() {
      throw new Error('this credential cannot be refreshed');
    },
  };
}

/** ChatGPT OAuth: Codex auth.json, opencode's auth.json openai/codex entry, or a generic token file. */
export function makeChatGPTAuth({
  auth,
  authProvider,
  tokenUrl = process.env.SPOT_CHATGPT_TOKEN_URL ||
    process.env.CODEX_REFRESH_TOKEN_URL_OVERRIDE ||
    CHATGPT_TOKEN_URL,
  fetchImpl = fetch,
}) {
  if (!auth) throw new Error('say the ChatGPT auth file: --auth <file>');
  let doc = readJson(auth);
  let format;
  let entryKey = null;
  if (authProvider) {
    const entry = doc[authProvider];
    if (!entry || typeof entry !== 'object')
      throw new Error(`spot: ${auth} has no ${authProvider} entry`);
    format = 'opencode';
    entryKey = authProvider;
  } else if (
    doc.tokens &&
    typeof doc.tokens === 'object' &&
    ('access_token' in doc.tokens || 'refresh_token' in doc.tokens)
  ) {
    format = 'codex';
  } else if (
    doc.openai &&
    typeof doc.openai === 'object' &&
    ('access' in doc.openai || 'refresh' in doc.openai)
  ) {
    format = 'opencode';
    entryKey = 'openai';
  } else if (
    doc.codex &&
    typeof doc.codex === 'object' &&
    ('access' in doc.codex || 'refresh' in doc.codex)
  ) {
    format = 'opencode';
    entryKey = 'codex';
  } else if (
    'access_token' in doc ||
    'access' in doc ||
    'refresh_token' in doc ||
    'refresh' in doc
  ) {
    format = 'generic';
  } else {
    throw new Error(`spot: ${auth} is not a ChatGPT auth file (no tokens, openai or codex entry)`);
  }
  const stateFrom = (current) => {
    if (format === 'codex') {
      const t = current.tokens ?? {};
      const access = t.access_token ?? null;
      return {
        access,
        refresh: t.refresh_token ?? null,
        clientId: t.oauth_provenance?.client_id ?? CHATGPT_CLIENT_ID,
        accountId: t.account_id ?? chatgptAccount(access) ?? chatgptAccount(t.id_token),
        expiresAt: jwtExpiry(access),
      };
    }
    const e = format === 'opencode' ? (current[entryKey] ?? {}) : current;
    const access = e.access ?? e.access_token ?? null;
    return {
      access,
      refresh: e.refresh ?? e.refresh_token ?? null,
      clientId: e.clientId ?? e.client_id ?? CHATGPT_CLIENT_ID,
      accountId: e.accountId ?? e.account_id ?? chatgptAccount(access),
      expiresAt: asMs(e.expires) ?? asMs(e.expires_at) ?? jwtExpiry(access),
    };
  };
  let state = stateFrom(doc);
  if (!state.access && !state.refresh) throw new Error(`spot: ${auth} holds no ChatGPT token`);
  const updateDoc = (current, next) => {
    if (format === 'codex') {
      const t = current.tokens;
      t.access_token = next.access;
      if (next.refresh) t.refresh_token = next.refresh;
      if (next.idToken) t.id_token = next.idToken;
      if (next.accountId) t.account_id = next.accountId;
      current.last_refresh = new Date().toISOString();
    } else if (format === 'opencode') {
      const e = current[entryKey];
      e.access = next.access;
      if (next.refresh) e.refresh = next.refresh;
      if (next.expiresAt) e.expires = next.expiresAt;
      if (next.accountId) e.accountId = next.accountId;
      if (e.type == null) e.type = 'oauth';
    } else {
      current.access_token = next.access;
      if (next.refresh) current.refresh_token = next.refresh;
      if (next.expiresAt) current.expires_at = next.expiresAt;
      if (next.accountId) current.account_id = next.accountId;
    }
  };
  const reload = () => {
    try {
      const fresh = readJson(auth);
      const next = stateFrom(fresh);
      if (next.access || next.refresh) {
        doc = fresh;
        state = next;
      }
    } catch {}
  };
  const expired = () => state.expiresAt != null && Date.now() + 300_000 >= state.expiresAt;
  let inflight = null;
  const refresh = () => {
    if (inflight) return inflight;
    inflight = (async () => {
      reload();
      if (!state.refresh)
        throw new Error('ChatGPT sign-in has expired: no refresh token in the auth file');
      const fields = {
        grant_type: 'refresh_token',
        client_id: state.clientId,
        refresh_token: state.refresh,
      };
      const send = (form) =>
        fetchImpl(tokenUrl, {
          method: 'POST',
          headers: {
            'content-type': form ? 'application/x-www-form-urlencoded' : 'application/json',
            accept: 'application/json',
          },
          body: form ? new URLSearchParams(fields).toString() : JSON.stringify(fields),
        });
      let answer = await send(false);
      let text = await answer.text();
      if (!answer.ok && (answer.status === 400 || answer.status === 415)) {
        const retry = await send(true);
        const retryText = await retry.text();
        if (retry.ok) {
          answer = retry;
          text = retryText;
        }
      }
      if (!answer.ok)
        throw new Error(`ChatGPT token refresh answered ${answer.status}: ${briefError(text)}`);
      let j;
      try {
        j = JSON.parse(text);
      } catch {
        throw new Error('ChatGPT token refresh did not answer JSON');
      }
      const access = j.access_token ?? j.access;
      if (!access) throw new Error('ChatGPT token refresh returned no access token');
      const next = {
        access,
        refresh: j.refresh_token ?? j.refresh ?? state.refresh,
        clientId: state.clientId,
        accountId:
          j.account_id ??
          j.accountId ??
          chatgptAccount(access) ??
          chatgptAccount(j.id_token) ??
          state.accountId,
        expiresAt: expiryFrom(j, access),
        idToken: j.id_token,
      };
      updateDoc(doc, next);
      atomicWrite(auth, doc);
      state = next;
      return access;
    })().finally(() => {
      inflight = null;
    });
    return inflight;
  };
  const ensure = async () => {
    if (!state.access || expired()) await refresh();
    return state;
  };
  return {
    kind: 'chatgpt',
    canRefresh: true,
    async headers() {
      const now = await ensure();
      const headers = {
        authorization: `Bearer ${now.access}`,
        'openai-beta': 'responses=experimental',
        originator: 'codex_cli_rs',
        'user-agent': 'codex_cli_rs/0.0.1',
      };
      if (now.accountId) headers['chatgpt-account-id'] = now.accountId;
      return headers;
    },
    refresh,
  };
}

/** Claude: Claude Code OAuth credentials (refreshed atomically) or an Anthropic API key. */
export function makeClaudeAuth({
  auth,
  authProvider,
  apiKeyFile,
  tokenUrl = process.env.SPOT_CLAUDE_TOKEN_URL || CLAUDE_TOKEN_URL,
  fetchImpl = fetch,
  env = process.env,
}) {
  let apiKey = null;
  if (apiKeyFile) {
    apiKey = readFileSync(apiKeyFile, 'utf8').trim();
    if (!apiKey) throw new Error(`spot: ${apiKeyFile} is empty`);
  } else if (auth) {
    const text = readFileSync(auth, 'utf8');
    let doc = null;
    try {
      doc = JSON.parse(text);
    } catch {
      doc = null;
    }
    if (!doc) {
      apiKey = text.trim();
      if (!apiKey) throw new Error(`spot: ${auth} is empty`);
    } else {
      let format = null;
      let entryKey = null;
      if (authProvider) {
        const entry = doc[authProvider];
        if (!entry) throw new Error(`spot: ${auth} has no ${authProvider} entry`);
        if (typeof entry === 'string') apiKey = entry;
        else if (entry && typeof entry === 'object') {
          if (entry.key || entry.apiKey || entry.api_key)
            apiKey = entry.key ?? entry.apiKey ?? entry.api_key;
          else {
            format = 'opencode';
            entryKey = authProvider;
          }
        }
      } else if (doc.claudeAiOauth && typeof doc.claudeAiOauth === 'object') {
        format = 'claude';
      } else if (doc.anthropic && typeof doc.anthropic === 'object') {
        format = 'opencode';
        entryKey = 'anthropic';
      } else if (
        typeof doc.key === 'string' ||
        typeof doc.apiKey === 'string' ||
        typeof doc.api_key === 'string'
      ) {
        apiKey = doc.key ?? doc.apiKey ?? doc.api_key;
      } else if (
        'access_token' in doc ||
        'access' in doc ||
        'refresh_token' in doc ||
        'refresh' in doc
      ) {
        format = 'generic';
      }
      if (!apiKey && format) {
        const stateFrom = (current) => {
          if (format === 'claude') {
            const o = current.claudeAiOauth ?? {};
            const access = o.accessToken ?? null;
            return {
              access,
              refresh: o.refreshToken ?? null,
              expiresAt: asMs(o.expiresAt) ?? jwtExpiry(access),
              refreshExpiresAt: asMs(o.refreshTokenExpiresAt),
              clientId: o.clientId ?? CLAUDE_CLIENT_ID,
            };
          }
          const e = format === 'opencode' ? (current[entryKey] ?? {}) : current;
          const access = e.access ?? e.access_token ?? null;
          return {
            access,
            refresh: e.refresh ?? e.refresh_token ?? null,
            expiresAt: asMs(e.expires) ?? asMs(e.expires_at) ?? jwtExpiry(access),
            refreshExpiresAt: asMs(e.refreshTokenExpiresAt ?? e.refresh_expires_at),
            clientId: e.clientId ?? e.client_id ?? CLAUDE_CLIENT_ID,
          };
        };
        let state = stateFrom(doc);
        if (!state.access && !state.refresh) throw new Error(`spot: ${auth} holds no Claude token`);
        const updateDoc = (current, next) => {
          if (format === 'claude') {
            const o = current.claudeAiOauth;
            o.accessToken = next.access;
            if (next.refresh) o.refreshToken = next.refresh;
            if (next.expiresAt) o.expiresAt = next.expiresAt;
            if (next.refreshExpiresAt) o.refreshTokenExpiresAt = next.refreshExpiresAt;
          } else if (format === 'opencode') {
            const e = current[entryKey];
            e.access = next.access;
            if (next.refresh) e.refresh = next.refresh;
            if (next.expiresAt) e.expires = next.expiresAt;
            if (e.type == null) e.type = 'oauth';
          } else {
            current.access_token = next.access;
            if (next.refresh) current.refresh_token = next.refresh;
            if (next.expiresAt) current.expires_at = next.expiresAt;
          }
        };
        const reload = () => {
          try {
            const fresh = readJson(auth);
            const next = stateFrom(fresh);
            if (next.access || next.refresh) {
              doc = fresh;
              state = next;
            }
          } catch {}
        };
        const expired = () => state.expiresAt != null && Date.now() + 300_000 >= state.expiresAt;
        let inflight = null;
        const refresh = () => {
          if (inflight) return inflight;
          inflight = (async () => {
            reload();
            if (state.refreshExpiresAt != null && Date.now() > state.refreshExpiresAt) {
              throw new Error('Claude sign-in has expired: sign in with Claude Code again');
            }
            if (!state.refresh)
              throw new Error('Claude sign-in has expired: no refresh token in the auth file');
            const answer = await fetchImpl(tokenUrl, {
              method: 'POST',
              headers: {
                'content-type': 'application/json',
                accept: 'application/json',
                'user-agent': 'claude-cli/2.1.2 (external, cli)',
                'anthropic-beta': 'oauth-2025-04-20',
                'x-app': 'cli',
              },
              body: JSON.stringify({
                grant_type: 'refresh_token',
                refresh_token: state.refresh,
                client_id: state.clientId,
              }),
            });
            const text = await answer.text();
            if (!answer.ok)
              throw new Error(
                `Claude token refresh answered ${answer.status}: ${briefError(text)}`,
              );
            let j;
            try {
              j = JSON.parse(text);
            } catch {
              throw new Error('Claude token refresh did not answer JSON');
            }
            const access = j.access_token ?? j.access;
            if (!access) throw new Error('Claude token refresh returned no access token');
            const next = {
              access,
              refresh: j.refresh_token ?? j.refresh ?? state.refresh,
              expiresAt: expiryFrom(j, access),
              refreshExpiresAt:
                asMs(j.refresh_token_expires_in) ??
                asMs(j.refresh_expires_at) ??
                state.refreshExpiresAt,
              clientId: state.clientId,
            };
            updateDoc(doc, next);
            atomicWrite(auth, doc);
            state = next;
            return access;
          })().finally(() => {
            inflight = null;
          });
          return inflight;
        };
        const ensure = async () => {
          if (!state.access || expired()) await refresh();
          return state;
        };
        return {
          kind: 'claude',
          canRefresh: true,
          async headers() {
            const now = await ensure();
            return {
              authorization: `Bearer ${now.access}`,
              'anthropic-beta': 'claude-code-20250219,oauth-2025-04-20',
              'user-agent': 'claude-cli/2.1.2 (external, cli)',
              'x-app': 'cli',
              'anthropic-dangerous-direct-browser-access': 'true',
            };
          },
          refresh,
        };
      }
    }
  } else if (env.ANTHROPIC_API_KEY) {
    apiKey = env.ANTHROPIC_API_KEY;
  }
  if (!apiKey) throw new Error('say the Claude credential: --auth <file> or --api-key-file <file>');
  return {
    kind: 'claude-api-key',
    canRefresh: false,
    async headers() {
      return { 'x-api-key': apiKey };
    },
    async refresh() {
      throw new Error('an API key cannot be refreshed');
    },
  };
}
