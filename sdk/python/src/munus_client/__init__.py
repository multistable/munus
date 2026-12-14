# SPDX-License-Identifier: Apache-2.0
"""The client of munus over its HTTP API, in pure Python: `Client` sends the acts, signals and
reads of the wire's shapes, its typed models generated from the wire's published schemas
(`munus_client.wire`), and raises the wire's refusals as exceptions of their reasons
(`munus_client.reasons`), keeping an act's id and bytes across every attempt (`Retry`)."""

from .client import Client
from .errors import MunusError, NotTheShape, Refused, Unauthenticated, Unreachable, Unsure
from .reasons import REASONS, REFUSALS
from .retry import Retry

__all__ = [
    "REASONS",
    "REFUSALS",
    "Client",
    "MunusError",
    "NotTheShape",
    "Refused",
    "Retry",
    "Unauthenticated",
    "Unreachable",
    "Unsure",
]
