"""The unsupported cards of the test decklists, most played first, with their text.

Run from the repo root: python .claude/skills/card-batch/rank.py [first] [last]
Prints to the terminal only. Never commit its output (no counts or shares in the repo).
"""
import collections
import json
import re
import sys

sys.stdout.reconfigure(encoding="utf-8")


def load(path):
    with open(path, encoding="utf-8") as f:
        return json.load(f)


lists = load("data/test-decklists.json")["lists"]
data = load("web/public/data/cards.json")
status = load("web/public/data/card-support.json")["cards"]
by_print = {p: c for c in data["cards"] for p in c["prints"]}

copies, decks, cards = collections.Counter(), collections.Counter(), {}
for deck in lists.values():
    seen = set()
    for line in deck:
        m = re.match(r"(\d+) (.+) (\S+) (\S+)$", line)
        if not m:
            continue
        n, _, code, number = m.groups()
        card = by_print.get(f"{data['setCodeAliases'].get(code, code)}-{number}")
        if card is None:
            print("not in cards.json:", line)
            continue
        copies[card["id"]] += int(n)
        cards[card["id"]] = card
        seen.add(card["id"])
    decks.update(seen)

todo = [i for i in copies if "review" not in status.get(i, {})]
todo.sort(key=lambda i: (-copies[i], i))
first = int(sys.argv[1]) if len(sys.argv) > 1 else 1
last = int(sys.argv[2]) if len(sys.argv) > 2 else len(todo)
print(f"{len(todo)} unsupported cards in {len(lists)} lists; showing {first} to {min(last, len(todo))}")
for rank, i in enumerate(todo[first - 1 : last], first):
    c = cards[i]
    print(f"\n{rank}. {c['name']} {i}: {copies[i]} copies in {decks[i]} lists")
    for rule in c.get("rules", []):
        print("   ", rule)
    for a in c.get("abilities", []):
        print(f"    Ability {a['name']}: {a['text']}")
    for a in c.get("attacks", []):
        print(f"    Attack {a['name']} {a.get('damage', '')}: {a.get('text', '')}")
