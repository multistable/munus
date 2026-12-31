// SPDX-License-Identifier: Apache-2.0
//! What came back to a seat, over HTTP: the read of its news, its fields, its pages and who sees
//! it; the cursor that says it was shown, by the mark of an item (`shown`); a cursor for a task,
//! which counts for that task alone, until its custody ends, and passes no news (`task`); and the
//! end of a plan, which its author is told (`planned`).

mod planned;
mod shown;
mod task;

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value, json};

use super::live::{Live, START};

/// The agents of a space served over HTTP, and the acts they make in it, each under an id of its
/// own.
struct Agents {
    /// The space.
    live: Live,
    /// How many acts were made.
    acts: AtomicUsize,
}

impl Agents {
    /// Serves a space named by `name` in which each of `agents` registered.
    fn new(name: &str, agents: &[&str]) -> Self {
        Self {
            live: Live::new(name, agents),
            acts: AtomicUsize::new(0),
        }
    }

    /// What `who` is answered on the route `route` of the space for `body`: its status, and its
    /// body read as JSON.
    fn asked(&self, who: &str, route: &str, body: &Value) -> (u16, Value) {
        let path = format!("/v1/spaces/dev/{route}");
        let raw = self
            .live
            .sent(&self.live.post(who, &path, &body.to_string()));
        let answer = String::from_utf8_lossy(&raw);
        let (head, body) = answer.split_once("\r\n\r\n").unwrap();
        (
            head.split(' ').nth(1).unwrap().parse().unwrap(),
            serde_json::from_str(body).unwrap(),
        )
    }

    /// Has `who` do `act`, declaring `declared` and saying `content` where one is given, and
    /// returns its receipt.
    fn does(&self, who: &str, act: &str, declared: &Value, content: Option<&str>) -> Value {
        let n = self.acts.fetch_add(1, Ordering::Relaxed);
        let mut line = json!({
            "id": format!("n{n}"), "act": act, "as": {"seat": format!("agent/{who}")},
            "declared": declared,
        });
        if let Some(content) = content {
            line["content"] = json!(content);
        }
        let (status, receipt) = self.asked(who, "acts", &line);
        assert_eq!(status, 200, "{line}: {receipt}");
        receipt
    }

    /// Has `from` ask `to` for `text`, and returns the task it opened.
    fn sends(&self, from: &str, to: &str, text: &str) -> String {
        let sent = self.does(from, "send", &json!([format!("agent/{to}")]), Some(text));
        sent["opened"][0]["fact"].as_str().unwrap().to_owned()
    }

    /// Has `who` take each of `tasks`.
    fn takes(&self, who: &str, tasks: &[&str]) {
        for task in tasks {
            self.does(who, "take", &json!([["task", task]]), None);
        }
    }

    /// Has `who` pull `tasks` into its turn `turn`.
    fn pulls(&self, who: &str, turn: &str, tasks: &[&str]) {
        let pull =
            json!({"pull": {"as": {"seat": format!("agent/{who}")}, "turn": turn, "tasks": tasks}});
        let (status, answer) = self.asked(who, "signals", &pull);
        assert_eq!(status, 200, "{pull}: {answer}");
        let shown: Vec<&Value> = (answer["pull"]["shown"].as_array().into_iter().flatten())
            .map(|shown| &shown["task"])
            .collect();
        assert_eq!(shown, tasks, "{answer}");
    }

    /// What `who` is answered to a cursor for `task`.
    fn shows(&self, who: &str, task: &str) -> (u16, Value) {
        let cursor = json!({"cursor": {"as": {"seat": format!("agent/{who}")}, "task": task}});
        self.asked(who, "signals", &cursor)
    }

    /// What `who`, made as the seat `agent/<seat>`, is answered to a cursor for what came back
    /// whose mark is `mark`.
    fn shows_news(&self, who: &str, seat: &str, mark: &str) -> (u16, Value) {
        let cursor = json!({"news": {"as": {"seat": format!("agent/{seat}")}, "mark": mark}});
        self.asked(who, "signals", &cursor)
    }

    /// The items of the news of the seat of `who`, as they read it.
    fn news(&self, who: &str) -> Vec<Value> {
        let read = of_news(&format!("agent/{who}"), who);
        let (status, answer) = self.asked(who, "reads", &read);
        assert_eq!(status, 200, "{answer}");
        assert_eq!(
            answer["news"]
                .as_object()
                .map(|news| news.keys().cloned().collect::<Vec<_>>()),
            Some(vec!["items".to_owned()]),
            "{answer}"
        );
        answer["news"]["items"].as_array().unwrap().clone()
    }

    /// The marks of the news of the seat of `who`, in the order served.
    fn marks(&self, who: &str) -> Vec<String> {
        (self.news(who).iter())
            .map(|item| item["mark"].as_str().unwrap().to_owned())
            .collect()
    }

    /// Moves the space's held clock to `to`, answered once what fell due by then is recorded.
    fn moves_clock(&self, to: u64) {
        let moved = json!({"to": to.to_string()}).to_string();
        let answer = (self.live).sent(&self.live.post("owner", "/v1/clock", &moved));
        assert!(answer.starts_with(b"HTTP/1.1 200"), "{moved}");
    }

    /// The position of `task` and the detail of its ending, `null` while it has none, as `who`
    /// reads it.
    fn stands(&self, who: &str, task: &str) -> (Value, Value) {
        let read = json!({"as": {"seat": format!("agent/{who}")}, "of": {"task": task}});
        let (status, answer) = self.asked(who, "reads", &read);
        assert_eq!(status, 200, "{answer}");
        let task = &answer["task"];
        (task["position"].clone(), task["detail"].clone())
    }
}

/// The read of the news of the seat `seat`, made as `agent/<who>`.
fn of_news(seat: &str, who: &str) -> Value {
    json!({"as": {"seat": format!("agent/{who}")}, "of": {"news": seat}})
}

/// `items` without their marks.
fn unmarked(items: &[Value]) -> Vec<Value> {
    (items.iter().cloned())
        .map(|mut item| {
            item.as_object_mut().unwrap().remove("mark");
            item
        })
        .collect()
}

/// Has bo answer each of `texts`, which ana asks him in turn.
fn answered(agents: &Agents, texts: &[&str]) {
    for text in texts {
        let task = agents.sends("ana", "bo", text);
        agents.takes("bo", &[&task]);
        agents.does("bo", "answer", &json!([["task", task]]), Some("done"));
    }
}

/// A seat's news says what came back there, each item with what an agent acts on, and leaves out
/// the work that waits there.
///
/// Scenario: ana asks bo three things. He answers the first, refuses the second, and sends her
/// something of his own; the third runs out at its deadline, the held clock moved there. Ana reads
/// her head and her news, and bo his (§4.6; §13, the read `{news}`).
///
/// Expected behavior:
/// - ana's head holds five items, the task bo sent her among them;
/// - her news holds the four others, in the head's order: the message that joined the first, with
///   the task it joined; the first's ending, completed by that answer; the second's, refused as
///   declined, and the third's, expired, each naming its seats and its first message, and no
///   answer;
/// - each item has a mark of its own;
/// - bo's news is `[]`: all that stands on his head is work.
#[test]
fn a_seat_s_news_says_what_came_back_and_leaves_out_the_work_there() {
    let agents = Agents::new("news-read", &["ana", "bo"]);
    let first = agents.sends("ana", "bo", "status?");
    let second = agents.sends("ana", "bo", "and the other?");
    let due = START + 60;
    let third = agents.does(
        "ana",
        "send",
        &json!(["agent/bo", ["deadline", due.to_string()]]),
        Some("by noon?"),
    );
    let third = &third["opened"][0]["fact"];
    agents.takes("bo", &[&first, &second]);
    agents.does("bo", "answer", &json!([["task", first]]), Some("green"));
    let work = agents.sends("bo", "ana", "a quote?");
    agents.does(
        "bo",
        "refuse",
        &json!([["reason", "declined"], ["task", second]]),
        None,
    );
    let moved = agents.live.sent(&agents.live.post(
        "owner",
        "/v1/clock",
        &json!({"to": due.to_string()}).to_string(),
    ));
    assert!(moved.starts_with(b"HTTP/1.1 200"));

    let news = agents.news("ana");
    let head = json!({"as": {"seat": "agent/ana"}, "of": {"head": "agent/ana"}});
    let (_, head) = agents.asked("ana", "reads", &head);

    let ending = |task: &Value, ending: &str, message: &str| {
        json!({
            "word": "ending", "fact": task, "from": "agent/ana", "to": "agent/bo",
            "ending": ending, "message": message,
        })
    };
    let mut answered = ending(&json!(first), "completed", "message-1");
    answered["detail"] = json!("answer");
    answered["answer"] = json!("message-4");
    let mut declined = ending(&json!(second), "refused", "message-2");
    declined["detail"] = json!("declined");
    assert_eq!(
        unmarked(&news),
        [
            json!({"word": "joined", "fact": "message-4", "about": first}),
            answered,
            declined,
            ending(third, "expired", "message-3"),
        ]
    );
    let items = head["head"]["items"].as_array().unwrap();
    assert!(
        items.contains(&json!({"word": "task", "fact": work})),
        "{head}"
    );
    assert_eq!(items.len(), news.len() + 1, "{head}");
    let marks: BTreeSet<&str> = news
        .iter()
        .map(|item| item["mark"].as_str().unwrap())
        .collect();
    assert_eq!(marks.len(), news.len());
    assert_eq!(agents.news("bo"), Vec::<Value>::new());
}

/// A seat's news is read a page at a time, as its head is, each page naming where the next begins.
///
/// Scenario: bo answers two things ana asked, so that four items came back to her. She reads her
/// news whole, then its first three, then what comes after them by the page's `more`; and her news
/// after a text that is no `more`, and after the `more` of a page of her head.
///
/// Expected behavior:
/// - the first page holds the first three items and a `more`; the second holds the last and no
///   `more`; together they are the whole, marks and all;
/// - each of the last two reads is refused 400 `malformed`.
#[test]
fn a_seat_s_news_is_read_a_page_at_a_time() {
    let agents = Agents::new("news-paged", &["ana", "bo"]);
    answered(&agents, &["one?", "two?"]);
    let whole = agents.news("ana");
    let page = |first: Option<u64>, after: Option<&Value>, of: &str| {
        let mut read = json!({"as": {"seat": "agent/ana"}, "of": {of: "agent/ana"}});
        if let Some(first) = first {
            read["first"] = json!(first);
        }
        if let Some(after) = after {
            read["after"] = after.clone();
        }
        agents.asked("ana", "reads", &read)
    };

    let (_, first) = page(Some(3), None, "news");
    let more = &first["news"]["more"];
    let (_, rest) = page(None, Some(more), "news");
    let (_, head) = page(Some(3), None, "head");
    let astray = [
        page(None, Some(&json!("7")), "news"),
        page(None, Some(&head["head"]["more"]), "news"),
    ];

    assert_eq!(whole.len(), 4);
    assert_eq!(first["news"]["items"], json!(whole[..3]));
    assert!(more.is_string(), "{first}");
    assert_eq!(rest, json!({"news": {"items": whole[3..]}}));
    assert!(head["head"]["more"].is_string(), "{head}");
    for (status, problem) in astray {
        assert_eq!(
            (status, &problem["reason"]),
            (400, &json!("malformed")),
            "{problem}"
        );
    }
}

/// A seat's news is seen by who attends it alone, and is not built for the space's owner, nor for a
/// wait.
///
/// Scenario: something came back to ana, who with bo and cara registered. Cara reads ana's news as
/// ana's seat, which she does not attend, and as her own; ana reads bo's as her own seat; the
/// space's owner reads ana's; and ana waits on her own.
///
/// Expected behavior:
/// - each of the first three is answered `{"nothing":{}}`, as a seat that is not there is;
/// - the owner's read and the wait are each refused 501 `not_built`.
#[test]
fn a_seat_s_news_is_seen_by_who_attends_it_alone() {
    let agents = Agents::new("news-hidden", &["ana", "bo", "cara"]);
    answered(&agents, &["status?"]);

    let hidden = [
        agents.asked("cara", "reads", &of_news("agent/ana", "ana")),
        agents.asked("cara", "reads", &of_news("agent/ana", "cara")),
        agents.asked("ana", "reads", &of_news("agent/bo", "ana")),
    ];
    let owner = json!({"as": "owner", "of": {"news": "agent/ana"}});
    let unbuilt = [
        agents.asked("owner", "reads", &owner),
        agents.asked("ana", "waits?seconds=1", &of_news("agent/ana", "ana")),
    ];

    for answer in hidden {
        assert_eq!(answer, (200, json!({"nothing": {}})));
    }
    for (status, problem) in unbuilt {
        assert_eq!(
            (status, &problem["reason"]),
            (501, &json!("not_built")),
            "{problem}"
        );
    }
}
