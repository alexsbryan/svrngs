# Connect's port, on two computers

One run, 2026-12-08, of svrngs built from 71f742fed on each computer, each
in a scratch home of its own (`HOME`, `SVRNGS_DIR`), met at relay.svrnme.sh.
One run is not a rate.

- **Lender:** Fedora 45, x86_64. `svrngs new Demo --as Sam`, then
  `svrngs share 8201 --name model --program llama-server --group Demo`, a
  llama-server with one model.
- **Borrower:** macOS 27.2.1, arm64. `svrngs join <link> --as Bo`, then
  Connect on: `svrngs ask /v1/play '{"on":{"key":"<Sam's>","name":"model"}}'`,
  which said `Connect to http://127.0.0.1:45704/.`
- **Client:** the `openai` Python package 3.66.0, `base_url` that address
  with `/v1`, nothing else set; and curl.

| Step | What the client got |
| --- | --- |
| Connect on | the model listed; a chat answer ("Hello! How are you today?"); a streamed one, 98 chunks |
| `Host: evil.example` at the port | 403, "this answers programs on this computer at http://127.0.0.1:45704/ itself, never a page in a browser or a name" |
| `Origin: https://evil.example` | the same 403 |
| Sam: `svrngs remove Bo --group Demo` | 403, "You are no longer in this group, so nothing of it is open to you."; Connect said "Closed: you and its lender are in no group together now."; another program's bind of 45704 was refused, address in use |
| Bo joins Sam's second group, which lends nothing | 403, "the computer you reached lends nothing to you" |
| Sam lends the model to that group too, Connect on again | the same port; the model listed, a chat answer, a streamed one |
| Stop | connection refused; another program's bind of 45704 succeeded |

Not shown: Bo could not join Demo again from that computer once removed
("you can't join it again from here yet"), so the return is through a
second group. Nothing was installed and no name was looked up: the client
was given the address Connect said.
