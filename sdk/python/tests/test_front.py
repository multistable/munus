# SPDX-License-Identifier: Apache-2.0
"""An agent of A2A's official SDK, which knows nothing of munus, behind `munus front`: a sender of
munus sends it a message through munus, and is answered as by any session."""

from __future__ import annotations

import json
import subprocess
import sys
import tempfile
from pathlib import Path

from munus_client import Client

RULE = {"id": "o1", "act": "rule", "as": "owner", "declared": ["agent", ["eligible", "any"], ["scope", "key"]]}


def test_an_agent_of_the_official_sdk_answers_behind_munus(munus: Path) -> None:
    """An agent built with `a2a-sdk` 1.4.1 answers a munus sender through `munus front`.

    Scenario: `munus serve --data` in a folder of its own; the agent of `outside_agent.py` in a
    process that imports nothing of this project; `munus front` at `agent/hello` for it; ana sends
    `bonjour` to `agent/hello` and waits on the task.

    Expected behavior:
    - `front.ready` names the agent `Hello`, called over `JSONRPC`;
    - the task ends completed, its answer `hello from the SDK: bonjour`, the SDK's artifact.
    """
    with tempfile.TemporaryDirectory() as folder:
        place = Path(folder)
        (place / "agent.token").write_text("unused\n")
        processes: list[subprocess.Popen[bytes]] = []
        try:
            serve = subprocess.Popen([str(munus), "serve", "--data", "data", "--port", "0"], cwd=place, env={}, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            processes.append(serve)
            ready = json.loads(serve.stdout.readline())
            port = ready["api"].rsplit(":", 1)[1]
            owner = Client(ready["api"], lambda: ready["token"], principal="owner")
            owner.act(RULE)
            Client(ready["api"], lambda: ready["token"], principal="ana").register("agent/ana")
            agent = subprocess.Popen([sys.executable, "-I", str(Path(__file__).parent / "outside_agent.py")], cwd=place, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            processes.append(agent)
            card = json.loads(agent.stdout.readline())["card"]
            front = subprocess.Popen(
                [str(munus), "front", card, "--role", "agent", "--data", "data", "--port", port, "--key", "hello", "--state", "front.state", "--agent-token", "agent.token"],
                cwd=place,
                env={"MUNUS_STATE_DIR": str(place / "state")},
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
            )
            processes.append(front)
            fronted = json.loads(front.stdout.readline())

            ana = Client(ready["api"], lambda: ready["token"], principal="ana")
            task = ana.send("agent/ana", "agent/hello", "bonjour")["opened"][0]["fact"]
            waited = ana.wait_task("agent/ana", task, seconds=30)
        finally:
            logs = []
            for process in reversed(processes):
                process.terminate()
                process.wait(timeout=10)
                logs.append(process.stdout.read().decode() if process.stdout else "")
                for stream in (process.stdout, process.stderr):
                    if stream is not None:
                        stream.close()

    assert (fronted["event"], fronted["card"], fronted["binding"]) == ("front.ready", "Hello", "JSONRPC"), fronted
    assert waited["waited"] == "ended", (waited, logs[0])
    assert waited["seen"][0]["task"]["ending"] == "completed"
    assert waited["answer"]["text"] == "hello from the SDK: bonjour"
