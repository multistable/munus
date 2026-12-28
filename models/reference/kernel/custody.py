# SPDX-License-Identifier: Apache-2.0
"""Each custody a task has had (§4.4, §4.5): its take, its milestones, and how and when it ended; and what a read of
the task says of them (§13)."""

# How a custody ended, in the read's words, by the model's own.
ENDED = {"released": "released",                       # its custodian's `release`
         "handed": "transferred",                      # a successor's take, of a `transfer`
         "returned": "returned",                       # the hold it was taken under ended, or a `revoke`
         "taken_back": "taken_back",                   # the 24-hour line (§8.2, step 9)
         "set_aside": "taken_back",                    # one of the task's two lines (§4.5)
         "attended": "ended", "answered": "ended", "reported": "ended", "closed": "ended"}   # with the task


def begun(w, t, principal, bid, taken_on, **more):
    """A take lands: the custody it begins, last of the task's. `shown` is its cursor's mark, which `attend` reads, and
    not the milestone, which is `shown_at`."""
    t["custody"].append(dict(principal=principal, binding=bid, shown=False, taken_on=taken_on, outcome=None,
                             taken_at=w.now, handed_at=None, shown_at=None, ended_at=None, **more))
    return t["custody"][-1]


def ended(w, c, outcome, at=None):
    """The custody ends as `outcome` says: now, or at the time its end was due."""
    c["outcome"], c["ended_at"] = outcome, w.now if at is None else at


def fetched(c, turn, saw):
    """§4.5: a pull of `turn` fetches the task under the custody. The first is its milestone `shown`, at the later of
    when the turn opened and when the latest entry the pull saw was made, which is `saw`."""
    if c["shown_at"] is None:
        c["shown_at"] = max(turn["began"], saw)


def read(w, t):
    """§13: each custody the task has had, oldest first."""
    from .tasks import custody_seat
    return [dict(seat=custody_seat(w, t, c), handed_at=c["handed_at"], taken_at=c["taken_at"], shown_at=c["shown_at"],
                 ended=c["outcome"] and ENDED[c["outcome"]], ended_at=c["ended_at"]) for c in t["custody"]]
