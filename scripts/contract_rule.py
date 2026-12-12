# svrngs's own rule for the app contract's changes (svrn-docs rings/current/INTERFACE.md §15.5), counted, as
# scripts/lean_check.py's RULES says (ruling B, can-1b38c6ff0615). oasdiff's `breaking` judges whether a header is
# there and whether it is required, never what its value may say (svrn-docs
# rings/current/interface-parts/app-contract/3-prior-art.md §3.2, M3), and svrngs's refusals and appends are header
# values. So this reads oasdiff's `diff` of two documents, as JSON, for each header's value: an enum, open or closed,
# only grows, and a schema in a header's `content`, as x-svrngs-append's, changes only as an ask may (INTERFACE.md §8),
# by a field added that is optional. Each change it yields is a break, or one it cannot classify.

# Prose in a header's value, which no program reads. A header's own `required` (`from`, `to`) is oasdiff's to judge.
NOTES = {"description", "summary", "title", "example", "examples", "deprecated"}
# The side of a change that is a break: a word, a type or a field taken out, a field made required, a type changed.
LOSES = {"enum": ("deleted",), "type": ("added", "deleted"), "properties": ("deleted",), "required": ("added",)}


# Each header's change in `diff`, by its name: a response's headers, and an operation's header parameters.
def headers(diff):
    for key, value in diff.items() if isinstance(diff, dict) else ():
        if key in ("headers", "parameters") and isinstance(value, dict):
            named = value.get("modified", {})
            for name, change in (named.get("header", {}) if key == "parameters" else named).items():
                yield from judge(name, change)
        else:
            yield from headers(value)


def judge(name, change):
    for key, diff in change.items():
        if key in NOTES or key == "required" and "from" in diff:
            continue
        if key in ("schema", "items"):
            yield from judge(name, diff)
        elif key in LOSES and set(diff) <= {"added", "deleted", "modified"}:
            for side in LOSES[key]:
                if diff.get(side):
                    yield "break", f"{name}: its {key} {side} {', '.join(map(str, diff[side]))}"
            for inner in diff.get("modified", {}).values():
                yield from judge(name, inner)
        elif key == "content" and set(diff) == {"modified"}:
            for inner in diff["modified"].values():
                yield from judge(name, inner)
        elif key == "extensions" and "x-extensible-enum" not in [*diff.get("added", []), *diff.get("deleted", [])]:
            # The open set's words as JSON patch operations: a word that moved is replaced at both places.
            ops = diff.get("modified", {}).get("x-extensible-enum", [])
            lost = {o["oldValue"] for o in ops if o["op"] != "add"} - {o["value"] for o in ops if o["op"] != "remove"}
            if lost:
                yield "break", f"{name}: its x-extensible-enum deleted {', '.join(sorted(map(str, lost)))}"
        else:
            yield "could-not-judge", f"{name}: its {key} changed, which svrngs's rule cannot classify"
