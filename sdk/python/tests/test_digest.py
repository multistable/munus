# SPDX-License-Identifier: Apache-2.0
"""An act's digest and a plan's as the wire computes them: the known answers that every language
reproduces, read from the wire's own file; a number written as ECMAScript writes a double; a whole number judged by
the wire's rule, refused as the wire refuses it or read as the double the wire reads; of several
numbers the reader refuses, the one it names first named; and, live, an act that holds such numbers
known by its receipt at its first attempt, and one the wire refuses refused as the server refuses
it, and never sent."""

from __future__ import annotations

import json
import re
import struct
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any

import pytest
from proxy import Proxy

from munus_client import REASONS, Client, digest
from munus_client.reasons import Malformed

#: The known answers, `crates/wire/fixtures/digests.json`, which every language reproduces.
ANSWERS: dict[str, Any] = json.loads(
    (Path(__file__).resolve().parents[3] / "crates" / "wire" / "fixtures" / "digests.json").read_text()
)

#: The whole numbers of 64 bits past ±9007199254740991 that the wire's reader refuses: each end of
#: the limit, the largest of 64 bits, 10^19, and the least of 64 bits.
REFUSED = [2**53, -(2**53), 2**64 - 1, 10**19, -(2**63)]


def hashed(value: Any) -> str:
    """The hashed form of `value` held as a content, `{"content": …}`."""
    return digest.canonical({"content": value})


def said(value: Any) -> str:
    """What the refusal of `value`, held as a content, says the wire's reader said of it."""
    with pytest.raises(Malformed) as refused:
        hashed(value)
    return refused.value.details["said"]


def test_every_number_of_the_rfc_s_samples_is_written_as_the_wire_writes_it():
    """Every number of RFC 8785's Appendix B is written in the hashed form as the wire writes it.

    Scenario: the 26 doubles of the known answers, by their bits, each held as a content: zero and
    minus zero, the least and the largest of each sign, 2^53 and 2^68, the edges where the form
    turns to an exponent, and a value rounded to even; two of them, not a number and infinity,
    which JSON cannot hold.

    Expected behavior:
    - the answers hold 26 samples;
    - each of the 24 that JSON holds is written as the answer writes it, under the key `content`;
    - not a number and infinity are refused `Malformed`.
    """
    numbers = ANSWERS["numbers"]
    assert len(numbers) == 26
    for sample in numbers:
        double = struct.unpack(">d", bytes.fromhex(sample["bits"]))[0]
        if sample["hashed"] is None:
            with pytest.raises(Malformed):
                hashed(double)
        else:
            assert hashed(double) == f'{{"content":{sample["hashed"]}}}', sample["bits"]


def test_the_rfc_s_samples_of_escaping_and_of_the_order_of_keys_are_written_as_the_wire_writes_them():
    """RFC 8785's samples of escaping and of the order of keys are written as the wire writes them.

    Scenario: the known answers' two JSON texts: the RFC's sample of section 3.2.2, whose numbers
    are spelt loosely and whose string holds escapes of every kind, and its sample of section
    3.2.3, whose keys a carriage return, a digit, a C1 control, a Latin letter, the euro sign, an
    emoji and a Hebrew letter; each read as `json` reads it, then held as a content.

    Expected behavior:
    - each is written as the answer writes it, under the key `content`.
    """
    for sample in ANSWERS["values"]:
        assert hashed(json.loads(sample["example"])) == f'{{"content":{sample["hashed"]}}}', sample["example"]


def test_every_act_of_the_known_answers_has_the_digests_every_language_reproduces():
    """Every act of the known answers has its digest and its content's digest.

    Scenario: the known answers' eight acts, each read as `json` reads it, with its hashed form and
    the two digests; among them a content that nests an object and holds 9007199254740991, keys
    UTF-16 orders otherwise than UTF-8, and the same content with its keys in another order.

    Expected behavior:
    - each act's digest is the answer's, which is the digest of the answer's hashed form;
    - each content's digest is the answer's, and an act with no content has none.
    """
    for answer in ANSWERS["acts"]:
        act = json.loads(answer["act"])

        assert digest.of(act) == answer["digest"] == digest.sha256(answer["hashed"]), answer["act"]
        content = digest.sha256(hashed(act["content"])) if "content" in act else None
        assert content == answer["content_digest"], answer["act"]


def test_every_plan_of_the_known_answers_has_the_digest_every_language_reproduces():
    """Every plan of the known answers has its digest, computed from its form alone.

    Scenario: the known answers' four plans, each form read as `json` reads it, with its hashed form
    and its digest: a plan to three seats, the same with its seats in another order, one that states
    nothing, and one to a seat whose name is not ASCII.

    Expected behavior:
    - each plan's digest is the answer's, which is the digest of the answer's hashed form, so that the
      two plans whose seats differ in order differ.
    """
    digests = [digest.plan(answer["plan"]) for answer in ANSWERS["plans"]]

    for answer, computed in zip(ANSWERS["plans"], digests, strict=True):
        assert computed == answer["digest"] == digest.sha256(answer["hashed"]), answer
    assert digests[0] != digests[1]


def test_a_double_is_written_as_ecmascript_writes_it_whatever_python_writes():
    """A double is written as ECMAScript writes it, where Python writes it otherwise.

    Scenario: doubles held as a content: 0.00001 and 0.00000025, which Python writes with an
    exponent, below 10^-6, where ECMAScript writes them in decimal or with an exponent of no
    padding; 28073824637542850.0, a whole double past 2^53 whose shortest digits are not its exact
    value; minus zero; 10^21 and 10^-7, where the form turns to an exponent; and 1, 0.5 and 1e22,
    which Python writes as ECMAScript does but for the exponent's sign.

    Expected behavior:
    - each is written as ECMAScript writes it: `0.00001`, `2.5e-7`, `28073824637542850`, `0`,
      `1e+21`, `1e-7`, `1`, `0.5` and `1e+22`.
    """
    written = {
        1e-05: "0.00001",
        2.5e-07: "2.5e-7",
        28073824637542850.0: "28073824637542850",
        -0.0: "0",
        1e21: "1e+21",
        1e-7: "1e-7",
        1.0: "1",
        0.5: "0.5",
        1e22: "1e+22",
    }

    assert {double: hashed(double) for double in written} == {
        double: f'{{"content":{form}}}' for double, form in written.items()
    }


def test_a_whole_number_of_64_bits_past_the_limit_is_refused_as_the_wire_refuses_it():
    """A whole number of 64 bits past ±9007199254740991 is refused, as the wire's reader refuses it.

    Scenario: whole numbers held as a content: 2^53 and -2^53, the largest of 64 bits, 10^19 and
    the least of 64 bits, each nested in a list and an object too; and 2^53 - 1 and its negative,
    the last within the limit.

    Expected behavior:
    - each past the limit, alone or nested, raises `Malformed`, of the registry's code, message and
      fix and no status, saying what the wire's reader says of it;
    - those within the limit are written as themselves.
    """
    for whole in REFUSED:
        for held in (whole, [whole], {"count": [1, whole]}):
            with pytest.raises(Malformed) as refused:
                hashed(held)

            reason = REASONS["malformed"]
            assert (refused.value.code, refused.value.message, refused.value.fix) == (
                reason.code,
                reason.message,
                reason.fix,
            )
            assert refused.value.status == 0
            assert refused.value.details == {
                "said": f"the number `{whole}` is a whole number past ±9007199254740991, which travels as a string"
            }
    assert hashed([2**53 - 1, -(2**53 - 1)]) == '{"content":[9007199254740991,-9007199254740991]}'


def test_a_whole_number_past_64_bits_is_hashed_as_the_double_the_wire_reads():
    """A whole number past 64 bits has the digest of the double the wire's reader reads it as.

    Scenario: 2^64 and 2^64 + 1, which one double holds; -2^63 - 1; and 10^400, past what a double
    holds; each held as a content.

    Expected behavior:
    - 2^64 and 2^64 + 1 are both written `18446744073709552000`, and -2^63 - 1
      `-9223372036854776000`;
    - 10^400 is refused `Malformed`, saying `number out of range`, as the reader says.
    """
    assert hashed(2**64) == hashed(2**64 + 1) == '{"content":18446744073709552000}'
    assert hashed(-(2**63) - 1) == '{"content":-9223372036854776000}'
    assert said(10**400) == "number out of range"


def test_a_float_that_json_cannot_hold_is_refused_as_the_wire_refuses_it():
    """A float that JSON cannot hold is refused, saying what the reader says of how `json` writes it.

    Scenario: not a number, infinity and minus infinity held as a content, which `json` writes
    `NaN`, `Infinity` and `-Infinity`.

    Expected behavior:
    - each raises `Malformed`, saying `expected value`, `expected value` and `invalid number`.
    """
    assert [said(float(spelt)) for spelt in ("nan", "inf", "-inf")] == [
        "expected value",
        "expected value",
        "invalid number",
    ]


def test_of_several_numbers_the_reader_refuses_the_one_it_names_first_is_named():
    """Of several numbers the wire's reader refuses in an act, the client names the one the reader
    names first, as it reads the act in the order `json` writes it.

    Scenario: ana's sends to bo, each holding two numbers the reader refuses: a content whose keys
    are `b` then `a`, holding 2^60 then 2^61, which UTF-16 orders the other way; a content holding
    2^60 then not a number; a content holding 2^60 then 10^400, a whole number past a double; a
    content holding 2^60 beside a pair that states 2^62; a content holding infinity beside that
    pair; a content holding 2^60 beside a pair that states not a number, given before the pair,
    then after it; and the first three contents, each held alone.

    Expected behavior:
    - the acts raise `Malformed`, saying what the reader says of 2^60, in the text's order of keys;
      `expected value`, since what the parser refuses comes before a whole number is judged;
      `number out of range`, for 10^400, a whole number the parser refuses too; 2^60, a content's
      whole number judged before what the act states; `expected value`, for infinity; 2^60, the
      content judged once read, before the parser meets the pair after it; and `expected value`,
      the pair met before the content;
    - each content held alone names what the reader says of it: 2^60, `expected value` and `number
      out of range`.
    """
    past = f"the number `{2**60}` is a whole number past ±9007199254740991, which travels as a string"
    keyed, unparsed, huge = {"b": 2**60, "a": 2**61}, [2**60, float("nan")], [2**60, 10**400]
    sends = [
        ({"declared": ["agent/bo"], "content": keyed}, past),
        ({"declared": ["agent/bo"], "content": unparsed}, "expected value"),
        ({"declared": ["agent/bo"], "content": huge}, "number out of range"),
        ({"declared": ["agent/bo", ["n", 2**62]], "content": {"n": 2**60}}, past),
        ({"declared": ["agent/bo", ["n", 2**62]], "content": {"n": float("inf")}}, "expected value"),
        ({"content": {"n": 2**60}, "declared": ["agent/bo", ["n", float("nan")]]}, past),
        ({"declared": ["agent/bo", ["n", float("nan")]], "content": {"n": 2**60}}, "expected value"),
    ]

    named = []
    for held, _ in sends:
        with pytest.raises(Malformed) as refused:
            digest.of({"id": "a1", "act": "send", "as": {"seat": "agent/ana"}, **held})
        named.append(refused.value.details["said"])

    assert named == [words for _, words in sends]
    assert [said(keyed), said(unparsed), said(huge)] == [past, "expected value", "number out of range"]


def test_an_act_that_holds_such_numbers_is_known_by_its_receipt_at_its_first_attempt(server, seats):
    """An act whose content holds a number Python writes otherwise than ECMAScript is known by its
    receipt at its first attempt.

    Scenario: ana sends bo, through a proxy that loses nothing, four contents: 0.00001, 2.5e-7,
    28073824637542850.0, and 2^64, a whole number past 64 bits.

    Expected behavior:
    - each call answers its receipt, whose digest is the client's for the bytes sent;
    - the proxy passed four calls, one for each act.
    """
    ana, from_, to = seats
    proxy = Proxy(server.api, lose=0)
    client = Client(proxy.url, lambda: server.token, principal=ana)
    try:
        receipts = [client.send(from_, to, {"n": held}) for held in (1e-05, 2.5e-07, 28073824637542850.0, 2**64)]
    finally:
        proxy.close()

    assert [receipt["digest"] for receipt in receipts] == [
        digest.of(json.loads(body)) for body in proxy.bodies
    ]
    assert len(proxy.bodies) == 4


def test_an_act_the_wire_refuses_is_refused_as_the_server_refuses_it_and_never_sent(server, seats):
    """An act that holds a number the wire refuses raises the refusal the server gives it, and is
    never sent.

    Scenario: ana sends bo, through a proxy, a content holding 2^53, then one holding 10^400, then
    one holding not a number; then acts holding two numbers the reader refuses: a content whose
    keys are `b` then `a`, holding 2^60 then 2^61; a content holding 2^60 then not a number; a
    content holding 2^60 then 10^400; a content holding 2^60 beside a pair that states 2^62; and a
    content holding 2^60 beside a pair that states not a number, given after the pair, then before
    it; each act's bytes, as the client writes them, also sent to the server with no client.

    Expected behavior:
    - the client raises `Malformed` for each, and the proxy passed no call;
    - for each, the server answers a problem of status 400 whose page, code, reason, title, fix
      and `said` are the client's, `said` with the place in the line after it.
    """
    ana, from_, to = seats
    proxy = Proxy(server.api, lose=0)
    client = Client(proxy.url, lambda: server.token, principal=ana)
    held = [
        {"declared": [to], "content": {"n": 2**53}},
        {"declared": [to], "content": {"n": 10**400}},
        {"declared": [to], "content": {"n": float("nan")}},
        {"declared": [to], "content": {"b": 2**60, "a": 2**61}},
        {"declared": [to], "content": [2**60, float("nan")]},
        {"declared": [to], "content": [2**60, 10**400]},
        {"declared": [to, ["n", 2**62]], "content": {"n": 2**60}},
        {"declared": [to, ["n", float("nan")]], "content": {"n": 2**60}},
        {"content": {"n": 2**60}, "declared": [to, ["n", float("nan")]]},
    ]
    acts = [{"act": "send", "as": {"seat": from_}, **stated} for stated in held]
    try:
        raised = []
        for act in acts:
            with pytest.raises(Malformed) as refused:
                client.act(act)
            raised.append(refused.value)
    finally:
        proxy.close()

    assert proxy.bodies == []
    for index, (act, mine) in enumerate(zip(acts, raised, strict=True)):
        status, problem = posted(server, ana, json.dumps({"id": f"unsent-{index}", **act}, separators=(",", ":")).encode())
        assert status == 400
        assert (problem["type"], problem["code"], problem["reason"], problem["title"], problem["fix"]) == (
            mine.page,
            mine.code,
            mine.reason,
            mine.message,
            mine.fix,
        )
        assert re.fullmatch(re.escape(mine.details["said"]) + r" at line 1 column \d+", problem["details"]["said"])


def posted(server: Any, principal: str, body: bytes) -> tuple[int, dict[str, Any]]:
    """The status and the body the server answers `body`, an act's bytes, sent by `principal` with
    no client between."""
    request = urllib.request.Request(
        f"{server.api}/v1/spaces/dev/acts",
        data=body,
        headers={
            "authorization": f"Bearer {server.token}",
            "content-type": "application/json",
            "munus-principal": principal,
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=10) as answer:
            return answer.status, json.loads(answer.read())
    except urllib.error.HTTPError as refused:
        return refused.code, json.loads(refused.read())
