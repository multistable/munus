# SPDX-License-Identifier: Apache-2.0
"""What came back to a seat, its news, against a live server in development: the read of it, whole
or by pages, which moves nothing; and `show_news`, which hands it to the caller and reports each
page once the caller has returned, and returned nothing, and never before."""

from __future__ import annotations

import gc
import json
import uuid
import warnings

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


def test_a_show_that_returns_anything_raises_and_its_page_stays_news(server):
    """A `show` that gives anything back raises `TypeError`, and nothing of its page is reported: what
    an `async def`, a generator or a `map` returns has shown nothing yet, and `False` reports nothing
    either.

    Scenario: bo answers a thing ana asked; through a proxy that keeps what it passes, she shows her
    news with an `async def`, with a generator function, with a `map` nobody reads, and with a `show`
    that returns `False`; each that runs keeps what it was handed.

    Expected behavior:
    - each raises `TypeError`, which names the type of what came back, and says that `show` returns
      nothing, and raises to keep a page as news;
    - the first three have shown no item, and the last both; no report is made, and her news holds
      what it held;
    - the coroutine is closed, so that Python warns of none that was never awaited.
    """
    ana, from_, _, _ = answered(server, ["status?"])
    proxy = Proxy(server.api, lose=0)
    through = Client(proxy.url, lambda: server.token, principal=from_.removeprefix("agent/"))
    news = ana.read_news(from_)
    shown = []

    async def awaited(items):
        shown.extend(items)

    def generated(items):
        for item in items:
            shown.append(item)
            yield item

    def refusing(items):
        shown.extend(items)
        return False

    table = [
        ("coroutine", awaited, 0),
        ("generator", generated, 0),
        ("map", lambda items: map(shown.append, items), 0),
        ("bool", refusing, 2),
    ]
    with warnings.catch_warnings(record=True) as warned:
        warnings.simplefilter("always")
        for returned, show, count in table:
            with pytest.raises(TypeError) as raised:
                through.show_news(from_, show)

            said = str(raised.value)
            assert said.startswith(f"`show` returned `{returned}`, not None, so its page is not reported and stays news.")
            assert said.endswith("To keep a page as news, raise.")
            assert len(shown) == count, returned
        gc.collect()

    assert [str(warning.message) for warning in warned if "awaited" in str(warning.message)] == []
    assert reports(proxy) == []
    assert ana.read_news(from_) == news


def test_a_page_is_reported_by_its_own_last_mark_whatever_show_does_to_its_list(server):
    """A page is reported by the mark of its last item as it was served, though `show` took each item
    off the list it was handed.

    Scenario: bo answers two things ana asked; she shows her news with a `show` that takes the items
    off its list from the front until none is left.

    Expected behavior:
    - `show` is handed the four items once, and `show_news` answers `kept`, `4`;
    - her news is empty then.
    """
    ana, from_, _, _ = answered(server, ["status?", "docs?"])
    shown = []

    def draining(items):
        while items:
            shown.append(items.pop(0))

    kept = ana.show_news(from_, draining)

    assert (len(shown), kept) == (4, {"kept": "4"})
    assert ana.read_news(from_) == {"news": {"items": []}}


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
