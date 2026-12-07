// MCP over Streamable HTTP, as much as discovery needs: tools/list. Revision
// 2026-07-28 asks it in one request and has no `initialize`; an older server
// is asked after `initialize`. No session is kept beyond one ask, and nothing
// is interpreted but the protocol's own answer.

const MODERN = '2026-07-28';
const LEGACY = '2025-06-18';
// Codes only a 2026-07-28 server answers: HeaderMismatch, MissingRequiredClientCapability,
// UnsupportedProtocolVersion (its changelog, minor change 12).
const MODERN_ERRORS = new Set([-32020, -32021, -32022]);

async function post(url, message, { headers: extra, timeout, ask }) {
  const res = await ask(url, {
    method: 'POST',
    headers: {
      accept: 'application/json, text/event-stream',
      'content-type': 'application/json',
      ...extra,
    },
    body: JSON.stringify(message),
    signal: AbortSignal.timeout(timeout),
  });
  const text = await res.text();
  const answer = {
    ok: res.ok,
    status: res.status,
    text,
    session: res.headers.get('mcp-session-id'),
  };
  if (!text.trim()) return answer;
  try {
    answer.message = parse(text, res.headers.get('content-type') || '');
  } catch (e) {
    // A refusal's body may be anything; an answer's must be the protocol's.
    if (res.ok) throw e;
  }
  return answer;
}

function refused(answer) {
  const said = answer.text ? `: ${answer.text.slice(0, 200)}` : '';
  return new Error(`MCP answered ${answer.status}${said}`);
}

// A Streamable HTTP answer is JSON, or one or more SSE events carrying it.
function parse(text, contentType) {
  if (contentType.includes('text/event-stream')) {
    for (const block of text.split(/\r?\n\r?\n/)) {
      const data = block
        .split(/\r?\n/)
        .filter((line) => line.startsWith('data:'))
        .map((line) => line.slice(5).trim())
        .join('\n');
      if (!data) continue;
      try {
        const value = JSON.parse(data);
        if (value && value.id !== undefined) return value;
      } catch {
        // another event's data, or the protocol's keep-alive; keep reading
      }
    }
    throw new Error('MCP answered an event stream with no reply');
  }
  return JSON.parse(text);
}

/// The tools a Streamable HTTP MCP server at `origin` answers `tools/list`
/// with, annotations included as the server sent them. Each ask waits up to
/// `timeout` ms, the caller's one probe time. A lend's address on this
/// computer answers a program only asked as this computer's person: `ask`,
/// svrngs.mjs's `fetch`, which never sends svrngs's token. `note` traces.
///
/// It asks as revision 2026-07-28 first. A modern refusal is the answer; any
/// other refusal is an older server, asked again after `initialize`, as that
/// revision's versioning page says a client of both eras does.
export async function toolsAt(origin, timeout, ask, note = () => {}) {
  const url = `${origin.replace(/\/+$/, '')}/mcp`;
  const meta = {
    'io.modelcontextprotocol/protocolVersion': MODERN,
    'io.modelcontextprotocol/clientInfo': { name: 'pantry', version: '0' },
    'io.modelcontextprotocol/clientCapabilities': {},
  };
  const modern = await post(
    url,
    { jsonrpc: '2.0', id: 1, method: 'tools/list', params: { _meta: meta } },
    { headers: { 'mcp-protocol-version': MODERN, 'mcp-method': 'tools/list' }, timeout, ask },
  );
  const error = modern.message?.error;
  if (modern.ok && !error) {
    note('MCP', url, `answered tools/list as ${MODERN}`);
    return toolsOf(modern.message);
  }
  if (MODERN_ERRORS.has(error?.code)) {
    note('MCP', url, `speaks ${MODERN} or later and refused tools/list: ${error.code}`);
    const supported = error.data?.supported
      ? ` (it speaks ${error.data.supported.join(', ')})`
      : '';
    throw new Error(`MCP tools/list: ${error.message || 'refused'}${supported}`);
  }
  note(
    'MCP',
    url,
    `answered ${modern.status}${error?.code === undefined ? '' : ` (${error.code})`} as ${MODERN}: asking after initialize`,
  );
  return toolsAfterInitialize(url, timeout, ask, note);
}

/// tools/list as revisions 2025-11-25 and earlier ask it: after `initialize`,
/// in the session the server opened, at the version it answered with.
async function toolsAfterInitialize(url, timeout, ask, note) {
  const init = await post(
    url,
    {
      jsonrpc: '2.0',
      id: 1,
      method: 'initialize',
      params: {
        protocolVersion: LEGACY,
        capabilities: {},
        clientInfo: { name: 'pantry', version: '0' },
      },
    },
    { headers: {}, timeout, ask },
  );
  if (!init.ok) throw refused(init);
  const version = init.message?.result?.protocolVersion || LEGACY;
  const headers = { 'mcp-protocol-version': version };
  if (init.session) headers['mcp-session-id'] = init.session;
  const initialized = await post(
    url,
    { jsonrpc: '2.0', method: 'notifications/initialized' },
    { headers, timeout, ask },
  );
  if (!initialized.ok) throw refused(initialized);
  const listed = await post(
    url,
    { jsonrpc: '2.0', id: 2, method: 'tools/list', params: {} },
    { headers, timeout, ask },
  );
  if (!listed.ok) throw refused(listed);
  note('MCP', url, `answered tools/list after initialize, as ${version}`);
  return toolsOf(listed.message);
}

function toolsOf(message) {
  if (message?.error) {
    throw new Error(`MCP tools/list: ${message.error.message || 'refused'}`);
  }
  const tools = message?.result?.tools;
  if (!Array.isArray(tools)) throw new Error('MCP tools/list answered no tools');
  return tools.map((tool) => ({
    name: String(tool.name),
    effect: effectOf(tool.annotations),
  }));
}

/// What a tool does, from the server's own annotations. No annotation says
/// nothing: it is never read as read-only.
function effectOf(annotations) {
  if (!annotations || typeof annotations !== 'object') return 'not declared';
  if (annotations.readOnlyHint === true) return 'read-only';
  if (annotations.destructiveHint === true) return 'destructive';
  return 'not declared';
}
