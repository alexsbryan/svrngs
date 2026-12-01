# The lender's hold across two computers, 2026-12-01

Commit `f87047177513602b3250d6691dd2c1b4c4f7c0c7`, run with `sh demo/runs/lender-hold/run.sh f8704717`: this Mac
is Mei and a computer that borrows by a link; `alexbryan@fedora` is Lin, lending
llama-server. The run of show is [demo/lender-hold.md](../../../lender-hold.md); each
step's checks and readings are in [result.json](result.json).

| Step | Verdict | What it shows |
|---|---|---|
| preflight | passed | both computers ready, nothing of an earlier run left |
| build | passed | svrngs built from the commit on this Mac and the Fedora box |
| start | passed | llama-server, Lin's svrngs and the borrowing computer's, each its own |
| group | passed | Lin lends model to Hold Demo; Mei joins and opens it with Play |
| lock | passed | Lin uses it whole: Mei refused at once, her open answer cut after the grace |
| chat-header | passed | the same, Mei's answer asked as llama-server's chat page asks it |
| one-place | passed | with a limit of 2 Lin keeps one place, and nothing of Mei's is cut |
| borrow-link | passed | a borrow link waits while Lin uses it, and the same link opens after |
| teardown | passed | what this run started stopped, by pid, and its data removed |
| fedora-own-svrngs | passed | the Fedora box's own svrngs untouched |

An automated engineering run with no people in it. One run is not a rate.
