# SPDX-License-Identifier: Apache-2.0
"""What a runtime says its address is for, on its card, and the read of an address's card, against a
server."""

from __future__ import annotations

import pytest


def test_a_card_says_what_its_address_is_for_and_is_read_by_another(server, seats):
    """A card's words come back whole to a reader who holds no seat there, and a card given again
    stands in place of the one before, each answered as it then stands.

    Scenario: bo registers a seat of his own, `agent/<bo>-card`, and gives its card with every word
    and that he may be woken. Ana reads the card; bo gives another that says a version alone, and
    ana reads it again. Ana also reads the card of an address nobody serves.

    Expected behavior:
    - the first card is answered whole, with its registration, and the first read sees every word,
      each as given, with `wakeable`, and no registration;
    - the second is answered, and read, as the version alone, with no `wakeable`;
    - the address nobody serves reads as `nothing`.
    """
    ana, from_, to = seats
    bo = to.removeprefix("agent/") + "-card"
    runtime, asker = server.client(bo), server.client(ana)
    seat = f"agent/{bo}"
    hold = runtime.register(seat)["opened"][0]["fact"]
    skill = {"id": "sums", "summary": "Adds whole numbers.", "tags": ["numbers"]}

    kept = runtime.card(
        hold,
        wakeable=True,
        name="Sums",
        summary="Answers sums.",
        version="2",
        skills=[skill],
        accepts=["text/plain"],
        gives=("text/plain", "application/json"),
    )
    whole = asker.read_card(from_, seat)
    kept_again = runtime.card(hold, version="3")
    again = asker.read_card(from_, seat)
    nobody = asker.read_card(from_, f"agent/{bo}-nobody")

    stands = {
        "name": "Sums",
        "summary": "Answers sums.",
        "version": "2",
        "skills": [skill],
        "accepts": ["text/plain"],
        "gives": ["text/plain", "application/json"],
        "wakeable": True,
    }
    assert kept == {"registration": hold, **stands}
    assert whole == {"card": stands}
    assert kept_again == {"registration": hold, "version": "3"}
    assert again == {"card": {"version": "3"}}
    assert nobody == {"nothing": {}}


@pytest.mark.parametrize("field", ["skills", "accepts", "gives"])
def test_a_text_for_a_list_is_refused_before_anything_is_sent(server, field):
    """A text given for a card's list is the caller's mistake, refused where it is made and never sent
    a letter at a time.

    Scenario: a card that gives a text for each of its three lists, one at a time, of a hold that is
    no one's.

    Expected behavior:
    - each raises `ValueError`, naming the field, and not the server's refusal of the hold.
    """
    with pytest.raises(ValueError, match=f"`{field}` is a sequence"):
        server.client("ana").card("hold-0", **{field: "text/plain"})
