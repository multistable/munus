# SPDX-License-Identifier: Apache-2.0
"""What came back to a seat, its news, against a live server in development: the read of it, whole
or by pages, which moves nothing; and `show_news`, which hands it to the caller and reports each
page once the caller has returned of it, and never before."""

from __future__ import annotations

import json
import uuid

import pytest
from proxy import Proxy

from munus_client import Client
from munus_client.reasons import Malformed

#: The lines that let one agent send another more tasks than a page of news holds the answers of.
RAISED = ["limit", [["burst", "1000/1m"], ["rate", "1000/1h"], ["limit for a pair", "1000/24h"], ["unattended", "1000"]]]


def answered(server, texts: list[str]) -> tuple[Client, str, Client, str]:
    """Ana asks bo each of `texts` at his seat, and he answers each with it in capitals: ana, her
    seat, bo and his."""
    who = [f"{name}-{uuid.uuid4().hex[:8]}" for name in ("ana", "bo")]
    ana, bo = (server.client(name) for name in who)
    from_, to = (f"agent/{name}" for name in who)
    ana.register(from_)
    bo.register(to)
    for text in texts:
        task = ana.send(from_, to, text)["opened"][0]["fact"]
        bo.take(to, task)
        bo.answer(to, task, text.upper())
    return ana, from_, bo, to


def reports(proxy: Proxy) -> list[str]:
    """The mark of each report of news that `proxy` passed, in order."""
    shapes = [json.loads(body) for body in proxy.bodies]
    return [shape["news"]["mark"] for shape in shapes if "news" in shape]


def test_a_read_of_the_news_gives_what_came_back_and_moves_nothing(server):
    """A read of a seat's news gives each answer and ending, whole or by pages, and gives them
    again to the next read.

    Scenario: ana asks bo a thing and he answers it, then asks him another, which he refuses; she
    reads her news, then a page of one item and the page after it; bo reads his, and ana reads bo's.

    Expected behavior:
    - her news holds the message that joined the first task, that task's ending, naming the message
      as its `answer`, and the second's, refused as declined, each with a mark of its own;
    - the pages hold the first item, with `more`, and the other two, with none;
    - bo's news is empty, his work not in it; and ana, who does not attend his seat, sees `nothing`.
    """
    ana, from_, bo, to = answered(server, ["status?"])
    second = ana.send(from_, to, "and the other?")["opened"][0]["fact"]
    bo.take(to, second)
    bo.refuse(to, second, reason="declined")

    news = ana.read_news(from_)["news"]
    page = ana.read_news(from_, first=1)["news"]
    rest = ana.read_news(from_, first=100, after=page["more"])["news"]

    joined, ended, refused = news["items"]
    assert (joined["word"], joined["about"]) == ("joined", ended["fact"])
    assert (ended["ending"], ended["answer"]) == ("completed", joined["fact"])
    assert (refused["fact"], refused["ending"], refused["detail"]) == (second, "refused", "declined")
    assert len({item["mark"] for item in news["items"]}) == 3
    assert page["items"] + rest["items"] == news["items"]
    assert (len(page["items"]), "more" in rest) == (1, False)
    assert bo.read_news(to) == {"news": {"items": []}}
    assert ana.read_news(to) == {"nothing": {}}


def test_the_news_is_reported_once_the_caller_has_returned_of_it(server):
    """`show_news` hands every item over, reports the last one's mark after, and has nothing to hand
    over then.

    Scenario: bo answers two things ana asked; through a proxy that keeps what it passes, she shows
    her news with a `show` that reads the message of each joined item, twice over.

    Expected behavior:
    - `show` is called once, with the four items, while no report has been made, and reads `STATUS?`
      and `DOCS?`;
    - one report is made, of the fourth item's mark, and `show_news` answers its `kept`, `4`;
    - the second time it calls nothing, reports nothing and answers None; and so it does at bo's
      seat, which ana does not attend.
    """
    ana, from_, _, to = answered(server, ["status?", "docs?"])
    proxy = Proxy(server.api, lose=0)
    through = Client(proxy.url, lambda: server.token, principal=from_.removeprefix("agent/"))
    handed, read, before = [], [], []

    def show(items):
        before.append(reports(proxy))
        handed.append([item["mark"] for item in items])
        read.extend(through.read_message(from_, item["fact"])["message"]["text"] for item in items if item["word"] == "joined")

    kept = through.show_news(from_, show)
    again = through.show_news(from_, show)
    another = through.show_news(to, show)

    assert (len(handed), len(handed[0]), read) == (1, 4, ["STATUS?", "DOCS?"])
    assert before == [[]]
    assert reports(proxy) == [handed[0][-1]]
    assert (kept, again, another) == ({"kept": "4"}, None, None)


def test_news_whose_caller_raises_is_not_reported_and_comes_again(server):
    """A page that `show` raises on is not reported, and is handed over again, the page before it
    not.

    Scenario: the owner raises the limits on what one agent sends another; bo answers 51 things ana
    asked, two items of news each; she shows her news with a `show` that raises on its second page,
    then with one that raises on none.

    Expected behavior:
    - the first call hands over 100 items, then the last two, and raises what `show` raised;
    - the second hands over those two alone, and answers `kept`, `102`.
    """
    server.client("owner").act({"act": "rule", "as": "owner", "declared": [RAISED]})
    ana, from_, _, _ = answered(server, [f"question {n}" for n in range(51)])
    handed = []

    def failing(items):
        handed.append(items)
        if len(handed) == 2:
            raise LookupError("the agent is gone")

    with pytest.raises(LookupError, match="the agent is gone"):
        ana.show_news(from_, failing)
    kept = ana.show_news(from_, handed.append)

    assert [len(items) for items in handed] == [100, 2, 2]
    assert handed[1] == handed[2]
    assert kept == {"kept": "102"}


def test_a_mark_of_no_item_raises_malformed(server):
    """A report whose mark is none of the seat's raises the refusal of its reason, and moves nothing.

    Scenario: bo answers a thing ana asked; she reports her news by the mark of its last item with a
    figure put after it.

    Expected behavior:
    - `Malformed` is raised, its `said` telling her to read the seat's news again;
    - her news holds what it held.
    """
    ana, from_, _, _ = answered(server, ["status?"])
    news = ana.read_news(from_)
    mark = news["news"]["items"][-1]["mark"] + "0"

    with pytest.raises(Malformed) as refused:
        ana.signal({"news": {"as": {"seat": from_}, "mark": mark}})

    assert f"`{mark}` is none of this seat's now: read the seat's news again" in refused.value.details["said"]
    assert ana.read_news(from_) == news
