# SPDX-License-Identifier: Apache-2.0
"""The rules the text states that the reference model does not yet run: each marked in the text by one form of
mark, `[awaits the model]` in bold, where the sentence, the table row or the section it begins starts; and listed in
§13 by a generated table. Each mark stands before its anchor; `tests/test_entries_and_marks_in_text.py` fails
when the marks in the text and this list differ. `tables/write.py` puts the table into the text. Run from `models/reference`: `uv run python tables/awaiting.py`"""

MARK = "**[awaits the model]** "

# (the rule, its sections, its area of the text, the anchors that begin each marked sentence, row or section)
RULES = [
    ("fact generations: carried by effects, named by acts, refused when moved", "§1.1, §1.2, §8.1", "the ledger; admit",
     ["Each carries its new generation.", "Each names the generation of each hold in its chain.", "A fact has a **generation** of its own", "It advances when the fact's holder",
      "The instant at which a lease would lapse", "Nor does a question", "An act that moves a fact names the generation",
      "Each generation the act names must be current."]),
    ("`promise`", "§4.2, §4.4, §7", "saying and owing",
     ["A `promise` opens one that its author owes", "A `promise` is taken on from the start.", "`promise` | `assign` |"]),
    ("the gates `--not-before` and a queue, and a revoke that names a gated act", "§5, §8.2", "waiting and time",
     ["An author may also say `--not-before <time>`.", "`--not-before` states when it may start", "Where a gate is a queue",
      "For `--not-before`, nobody: the clock.", "`revoke` may name a gated act.", "Then come the other passes that the clock allows"]),
    ("completions that need a witness, `unverified` and grace", "§4.5", "saying and owing",
     ["Where a rule requires a witness", "A kind may declare a grace"]),
    ("the declaration's fields `on_full`, `lands`, `cooloff`, `removable`, `listed`, `crossings`, `assigns`, and the default leases",
     "§3.2, §4.4", "seats and holds",
     ["`on_full` |", "`lands` |", "`cooloff` |", "`removable` |", "`listed` |", "`crossings` |", "`assigns` |",
      "A lease states its silence", "`appoint(<by>)` lets", "`confirm(<ask>)` lets", "`lot` lets",
      "So is an assignment under a role that says `assigns: at-once`"]),
    ("sealed answers and `reveal`", "§4.7, §6.4, §10", "project",
     ["`reveal` says what is shown", "A judged clause never gates a sealed answer.", "Until the close, a sealed answer"]),
    ("an ask's kind of answer that counts and its stopping kind", "§4.7", "saying and owing",
     ["It also adds the kind of answer that counts", "`completed`, by its stop kind |", "Only answers of the kind that counts are counted."]),
    ("`proceed` on silence by the members' cursors", "§4.7", "saying and owing", ["`proceed` on silence applies"]),
    ("milestones", "§4.5", "saying and owing", ["Each custody keeps the first time", "What a runtime cannot evidence"]),
    ("a fixed window's bounds, the kinds of measure taken over a window, and a ratio over no entries", "§1.4",
     "the ledger", ["A fixed window runs from its start", "Over a window, a measure is taken", "A ratio over no entries"]),
    ("a revoked principal restored", "§10", "the acts", ["A party with the power may restore it."]),
    ("the rule machinery: norms, layers, validity and narrowing as laws, epochs and notice periods, the change table, conditions, consequences, rollout states, enactments, measures across scopes",
     "§1.4, §3.2, §3.3, §6.1, §6.2, §6.5, §9", "rules; conditions",
     ["A measure taken in a scope counts", "`open` opens an enactment", "It reaches live holds after its notice period",
      "A **norm** has these parts", "Rules sit in four **layers**", "1. **Validity.**", "2. **Narrowing.**", "3. **Pace.**",
      "A change of rule meets what is open", "It reads the clock as the time of the entry", "A condition is an expression in CEL",
      "It must be type-checked", "A duty carries a deadline", "Every clause has a rollout state", "An amendment's notice period",
      "Those it binds are shown that it exists",
      "**A clause is shown before it binds.**"]),
    ("projection and proof: grades, the default audience, the authorization seam, the hash chain, an entry's id and digest, signatures",
     "§1.1, §8.1, §8.3, §10, §11", "project; the ledger",
     ["### 8.3 Project", "Stamp provenance, defaults", "The authorization seam is asked here",
      "Entries are chained by hash", "The Signer holds", "It signs checkpoints", "The plane signs with a short-lived key",
      "A party whose record lets a gated act pass reads", "`id`, `digest` |", "P9 |", "P15 |"]),
    ("`watch`, `redact`, storage horizons, legal holds, and the signal `wait`", "§1.3, §7, §9", "the acts; the ledger",
     ["`watch` leaves a subscription", "A notice that a subscription serves is an arrival", "That wake is decided when the courier", "`redact` removes content", "Entries are kept from a stated horizon",
      "A kind declares how long its evidence is kept", "`redact` is an act, and a legal hold", "A **wait** names a message", "A wait on a task may ask",
      "A wait on a message may ask", "It names each task it lists by its id.", "A wait may also name the seat", "Every wait has a deadline."]),
]


def anchors():
    return [a for _, _, _, xs in RULES for a in xs]


def generate():
    rows = ["| The rule, stated and awaiting the model | Sections | Area | Marks |", "|---|---|---|---|"]
    rows += ["| %s | %s | %s | %d |" % (r, sec, area, len(xs)) for r, sec, area, xs in RULES]
    return {"awaiting": "\n".join(rows)}


if __name__ == "__main__":
    print(generate()["awaiting"])
    print(len(anchors()), "marks")
