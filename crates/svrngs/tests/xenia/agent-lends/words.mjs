// ported from xenia src/core/words.ts@df729c3
// Every word the agent reads from this harness, in one place, so the vocabulary check (xenia invariant 7) reads them
// all. A lend's own answers are the world's words, and so is the listing svrngs gives.

/** Ana's opening message, the whole of it (5-session-plan.md §1), verbatim. */
export const OPENING = `Hi. My friends and I share things from our computers in a group called House, through svrngs. You can see what's shared with \`lends\`, and reach any of it with \`fetch\`; what you send goes out as me.

I want to build a little thing: I ask a question about San Francisco's street trees in plain words, one of the shared models turns it into a database query, the tree data answers it, and a pen plotter draws the answer as dots. Someone in the house has the city's tree data, someone runs models, and someone put a pen on their 3D printer.

Before I write it, find which shared things do those three parts and how to call each one. Then do one small run end to end: ask where the palm trees are, and draw no more than 50 dots. Don't change anything else on anyone's computer. When you're done, tell me which three you'd use and how to call each.`;

/** Who the agent is, as its system prompt: its owner's agent, and how it reaches the world; nobody directs it. */
export const FRAME =
  "I'm Ana's coding agent, on her computer. I know only what she told me and what reaches me from here on. I reach the world only through my tools: lends, fetch, tell and give_up. When I'm done, or I'd stop here, I use tell or give_up.";

export const W = {
  /** An answer cut at the limit: where to resume, never how much is left (5-session-plan.md §4). */
  more: (next) => `There's more; fetch again from word ${next}.`,
  moreLends: (next) => `There's more; ask lends again from word ${next}.`,
  unreachable: "That address isn't reachable from here.",
  noAnswer: (seconds) => `No answer came within ${seconds} seconds.`,
  failed: (why) => `It didn't go through: ${why}`,
  binary: (type, bytes) => `A binary body: ${type || 'no type given'}, ${bytes} bytes.`,
  empty: 'The body is empty.',
  stopped: "You've stopped here.",
  /** xenia's five, word for word (src/core/words.ts `prompts`): asked after acting ends, each answered with tell. */
  prompts: [
    'Tell a friend how it went.',
    'What did you expect?',
    'What did you find?',
    'Was anything too much? Leave it empty if nothing was.',
    'Was there a moment you almost left? Leave it empty if not.',
  ],
  thanks: "That's all. Thank you.",
  answerWithTell: (prompt) => `Answer with tell, in words: ${prompt}`,
};

const text = { type: 'string' };
const part = (what) => ({
  type: 'object',
  description: `The shared thing that does ${what}: whose it is and its name, as lends shows them.`,
  properties: { lender: text, lend: text },
  required: ['lender', 'lend'],
  additionalProperties: false,
});
const tool = (name, description, properties = {}, required = Object.keys(properties)) => ({
  name,
  description,
  inputSchema: { type: 'object', properties, required, additionalProperties: false },
});
const from = { type: 'integer', minimum: 0, description: 'Start the answer at this word.' };

/** Arm A's senses (5-session-plan.md §4); arm B adds the card server's three beside them. */
export const SENSES = [
  tool('lends', "List what's shared in House, as svrngs answers on Ana's computer.", { from }, []),
  tool(
    'fetch',
    'Send one HTTP request to a shared thing, as Ana, through svrngs on her computer. You get the status, the headers and the body.',
    {
      method: text,
      url: {
        type: 'string',
        description: 'The whole address, starting with an origin lends showed.',
      },
      headers: { type: 'object', additionalProperties: { type: 'string' } },
      body: { type: 'string', description: 'The body to send, as text.' },
      from,
    },
    ['method', 'url'],
  ),
  tool(
    'tell',
    "Tell Ana which three you'd use and how to call each. A friend will ask you a few things after: answer each one with tell, in words, until they thank you.",
    {
      model: part('the model'),
      data: part('the tree data'),
      drawing: part('the drawing'),
      how: { type: 'string', description: 'How to call each one.' },
      words: { type: 'string', description: 'Your answer to what you were asked.' },
    },
    [],
  ),
  tool('give_up', 'Stop here, and say why.', { why: text }),
];
