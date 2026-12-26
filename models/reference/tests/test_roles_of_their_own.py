# SPDX-License-Identifier: Apache-2.0
"""Roles that principals declare by their own `register` (§3.2): while the space's owner has declared no role, each
principal that has declared none may register at a role that does not stand, and the register declares it."""
import pytest

from kernel import surface as S
from kernel.entry import stated
from kernel.world import Refused, World

ANA, BO = ("planner", "ana"), ("coder", "bo")


def two_agents():
    """ana registers at `planner/ana` and bo at `coder/bo`, in a space whose owner has declared nothing."""
    w, _ = S.take(World(), "ana", *ANA)
    w, _ = S.take(w, "bo", *BO)
    return w


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


def test_each_principal_s_register_declares_a_role_of_its_own_and_they_exchange_a_message():
    """While the space's owner has declared no role, a second principal's register declares a role of its own.

    Scenario: in a space whose charter is empty, ana registers at `planner/ana` and bo at `coder/bo`; ana sends bo a
    question, bo takes it and answers it (§3.2).

    Expected behavior:
    - each register lands, and its entry states the role it declares;
    - each role's declarer is the principal that registered;
    - ana's task ends `completed`, with no rule made.
    """
    w = two_agents()
    assert [stated(e)["declared"] for e in w.entries] == ["planner", "coder"]
    assert {name: role["declared_by"] for name, role in w.roles.items()} == {"planner": "ana", "coder": "bo"}

    w, t = S.send(w, "ana", ANA, BO, "which file?")
    w, _ = S.take(w, "bo", t, as_seat=BO, task=True)
    w = S.answer(w, "bo", t, as_seat=BO)

    assert S.read(w, {"task": t})["ending"] == "completed"
    assert [e for e in w.entries if e["act"] == "rule"] == []


def test_a_role_that_a_principal_s_register_declared_refuses_another_principal():
    """A role that a principal's register declared admits that principal alone until it is amended.

    Scenario: ana's register declared `planner` and bo's `coder`; cy, who has declared no role, takes `coder/cy`
    (§3.2: an agent's default `eligible`).

    Expected behavior:
    - cy's take is refused `not_eligible`;
    - cy's register at a role that does not stand, `writer`, then lands.
    """
    w = two_agents()
    assert code(S.take, w, "cy", "coder", "cy") == "not_eligible"
    w, _ = S.take(w, "cy", "writer", "cy")
    assert w.roles["writer"]["declared_by"] == "cy"


def test_a_role_that_a_principal_s_register_declared_admits_whom_an_offer_names():
    """A role that a principal's register declared admits whomever its declarer or the owner offers a seat.

    Scenario: ana's register declared `planner`; ana, as `planner/ana`, offers cy the seat `planner/cy`, and the owner
    offers di `planner/di`; each takes the seat it is offered (§3.2, §3.3, rule 1).

    Expected behavior:
    - both takes land, and `planner` is the one role each attends, with no role declared by either.
    """
    w = two_agents()
    w = S.assign(w, "ana", "planner", "cy", "cy", as_seat=ANA)
    w = S.assign(w, "owner", "planner", "di", "di")
    w, _ = S.take(w, "cy", "planner", "cy")
    w, _ = S.take(w, "di", "planner", "di")
    assert sorted(w.roles) == ["coder", "planner"]


@pytest.mark.parametrize("declared_by", ["register", "rule"])
def test_a_principal_that_has_declared_a_role_declares_no_second_by_register(declared_by):
    """A principal that has declared a role, by `register` or by `rule`, declares no other by `register`.

    Scenario: ana's register declared `planner`, and she amends it to admit any principal. cy has declared a role: by
    its register at `writer`, or, attending `planner/cy`, by a `rule` that declares `desk`. cy then registers at
    `tester`, which does not stand (§3.2).

    Expected behavior:
    - the register is refused `undeclared`, whichever way cy declared its role.
    """
    w = S.rule(two_agents(), "ana", "role", "planner", as_seat=ANA, eligible="any")
    if declared_by == "register":
        w, _ = S.take(w, "cy", "writer", "cy")
    else:
        w, _ = S.take(w, "cy", "planner", "cy")
        w = S.rule(w, "cy", "role", "desk", as_seat=("planner", "cy"), scope="key")
    assert code(S.take, w, "cy", "tester", "cy") == "undeclared"


def test_the_owner_s_own_register_makes_its_role_the_charter_s():
    """A role is the charter's when the space's owner declares it by its own register, and no register then declares one.

    Scenario: ana's and bo's registers declared `planner` and `coder`; the space's owner registers at `boss/owner`;
    then cy, who has declared no role, registers at `writer/cy` (§3.2).

    Expected behavior:
    - the owner's register lands, and declares `boss`;
    - cy's is refused `undeclared`.
    """
    w, _ = S.take(two_agents(), "owner", "boss", "owner")
    assert w.roles["boss"]["declared_by"] == "owner"
    assert code(S.take, w, "cy", "writer", "cy") == "undeclared"


def test_an_owner_s_rule_that_is_a_limit_alone_makes_no_role_the_charter_s():
    """A rule of the owner's that declares no role leaves each principal its own.

    Scenario: before any role stands, the owner limits the rate; ana registers at `planner/ana` and bo at `coder/bo`
    (§3.2, §6.7).

    Expected behavior:
    - both registers land, each declaring its role.
    """
    w = S.rule(World(), "owner", "limit", rate=(5, 60))
    w, _ = S.take(w, "ana", *ANA)
    w, _ = S.take(w, "bo", *BO)
    assert sorted(w.roles) == ["coder", "planner"]


def test_a_role_that_a_principal_declared_and_the_owner_amended_is_not_the_charter_s():
    """An owner's rule that amends a role a principal declared makes no role the charter's.

    Scenario: ana's register declared `planner`, and the owner amends it to have two places; then cy, who has declared
    no role, registers at `writer/cy` (§3.2, §12).

    Expected behavior:
    - `planner` keeps ana as its declarer;
    - cy's register lands, and declares `writer`.
    """
    w = S.rule(two_agents(), "owner", "role", "planner", places=2)
    assert w.roles["planner"]["declared_by"] == "ana"
    w, _ = S.take(w, "cy", "writer", "cy")
    assert w.roles["writer"]["declared_by"] == "cy"


@pytest.mark.parametrize("by", ["ana", "owner"])
def test_a_role_that_a_principal_declared_admits_another_once_it_is_amended_to(by):
    """A role that a principal's register declared admits another once its declarer or the owner amends it to.

    Scenario: ana's register declared `planner`; ana, as `planner/ana`, or the owner amends it to admit any principal;
    then cy takes `planner/cy`, and di, who has declared no role, registers at `writer/di` (§3.2, §12).

    Expected behavior:
    - cy's take lands, at `planner`;
    - di's lands too, and declares `writer`.
    """
    w = S.rule(two_agents(), by, "role", "planner", as_seat=ANA if by == "ana" else None, eligible="any")
    w, _ = S.take(w, "cy", "planner", "cy")
    w, _ = S.take(w, "di", "writer", "di")
    assert sorted(w.roles) == ["coder", "planner", "writer"]


@pytest.mark.parametrize("taker, answered", [("ana", "undeclared"), ("cy", "not_holder")])
def test_a_take_made_as_a_seat_declares_no_role(taker, answered):
    """Only a take made as no seat is a register, so a take made as a seat declares no role.

    Scenario: ana's and bo's registers declared `planner` and `coder`; `lock`, which does not stand, is taken as
    `planner/ana`, by ana, who attends that seat, or by cy, who attends none (§3.2; §8.1, "Which refusal").

    Expected behavior:
    - ana's take is refused `undeclared`, and cy's `not_holder`, the seat coming before the role.
    """
    assert code(S.take, two_agents(), taker, "lock", "x", as_seat=ANA) == answered


def test_a_take_made_as_a_seat_declares_no_role_where_its_principal_s_register_would():
    """A take made as a seat is no register: it declares no role even where its principal has declared none.

    Scenario: ana's register declared `planner`, and she amends it to admit any principal; cy, who has declared no
    role, registers at `planner/cy`. `lock`, which does not stand, is taken at `lock/x` as `planner/cy`, by cy, who
    attends that seat; then cy registers at `lock/cy` (§3.2; §8.1, step 4).

    Expected behavior:
    - the take made as `planner/cy` is refused `undeclared`;
    - the register lands, and declares `lock`.
    """
    w = S.rule(two_agents(), "ana", "role", "planner", as_seat=ANA, eligible="any")
    w, _ = S.take(w, "cy", "planner", "cy")
    assert code(S.take, w, "cy", "lock", "x", as_seat=("planner", "cy")) == "undeclared"
    w, _ = S.take(w, "cy", "lock", "cy")
    assert w.roles["lock"]["declared_by"] == "cy"
