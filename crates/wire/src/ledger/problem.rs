// SPDX-License-Identifier: Apache-2.0
//! A problem: a refusal as an HTTP answer carries it, in the problem form of RFC 9457.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::pairing::{Details, answered, check_code, check_details, coded};
use crate::{Answers, Code, Error, Open, Reason, Refusal, Text, expect};

/// A refusal as an HTTP answer carries it: the problem form of RFC 9457, with the refusal's fields and the rule that refused.
///
/// Its `type` is the permanent address of the refusal's reason, its
/// `status` the status of the answer that carries it, and its `title` the
/// refusal's message, which says what the reason means; then the refusal's
/// code, reason, who can clear it, details and fix, as an output carries them; and, where a
/// guard refused, the guard by its name in §6.7, as `rule` (§8.1, "A
/// refusal"). A known reason travels with its code and its declared keys, as
/// in an output. A reader ignores a member that it does not know, as RFC 9457
/// asks, and keeps the `type` it read, which a later version may give at
/// another address. It is written as the JSON library writes it.
///
/// # Examples
///
/// ```
/// use munus_wire::{Problem, Reason, Refusal, Text};
///
/// let problem = Problem::new(Refusal::pair(), 409, Some(Text::new("limit for a pair")?))?;
/// assert_eq!(problem.page().as_str(), format!("{}pair", Problem::PAGES));
/// let line = serde_json::to_string(&problem)?;
/// assert!(line.starts_with(r#"{"type":"https://"#) && line.ends_with(r#","rule":"limit for a pair"}"#));
/// assert_eq!(serde_json::from_str::<Problem>(&line)?, problem);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    page: Text,
    status: u16,
    refusal: Refusal,
    rule: Option<Text>,
}

/// A refusal as an HTTP answer carries it: the problem form of RFC 9457, with the refusal's fields and the rule that refused.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "Problem", transform = coded("reason", Details::Values))]
struct ProblemLine<'a> {
    /// The permanent address of the refusal's reason, which names the problem's type.
    #[serde(rename = "type")]
    page: Cow<'a, Text>,
    /// The status of the HTTP answer that carries it, from 400 to 599.
    #[serde(deserialize_with = "expect::status")]
    #[schemars(range(min = 400, max = 599))]
    status: u16,
    /// What happened, for a reader: the refusal's message; a program never branches on it.
    title: Cow<'a, Text>,
    /// The class of the refusal, which sets the exit class; a program branches on it.
    code: Code,
    /// The refusal, as the plane names it; a program branches on it.
    reason: Cow<'a, Open<Reason>>,
    /// Who can clear the refusal. Where `code` is `transient`, the call is made again first, as its `fix` says, and `answers` says whom to tell if it keeps failing. A refusal's member is its reason's: the same reason always gives the same member. A program may branch on it.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::pairing::carried_cow"
    )]
    #[schemars(with = "Open<Answers>")]
    answers: Option<Cow<'a, Open<Answers>>>,
    /// The facts of the refusal, by name: every value that varies, and for a known reason each key it declares.
    #[serde(deserialize_with = "expect::object_cow")]
    details: Cow<'a, Map<String, Value>>,
    /// What to do, as an instruction.
    fix: Cow<'a, Text>,
    /// The guard that refused, by its name in §6.7, where one did.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "expect::present"
    )]
    #[schemars(with = "Text")]
    rule: Option<Cow<'a, Text>>,
}

expect::own_object!(Problem, checked ProblemLine<'static>, "a problem, which is a JSON object");

impl TryFrom<ProblemLine<'static>> for Problem {
    type Error = String;

    fn try_from(line: ProblemLine<'static>) -> Result<Self, String> {
        check_code(line.code, &line.reason)?;
        let answers = answered(&line.reason, line.answers.map(Cow::into_owned));
        check_details(&line.reason, &line.details)?;
        let refusal = Refusal::read(
            line.code,
            line.reason.into_owned(),
            answers,
            line.title.into_owned(),
            line.details.into_owned(),
            line.fix.into_owned(),
        );
        Ok(Self {
            page: line.page.into_owned(),
            status: line.status,
            refusal,
            rule: line.rule.map(Cow::into_owned),
        })
    }
}

impl Serialize for Problem {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let (message, fix) = self.refusal.texts();
        ProblemLine {
            page: Cow::Borrowed(&self.page),
            status: self.status,
            title: Cow::Borrowed(message),
            code: self.refusal.code(),
            reason: Cow::Borrowed(self.refusal.reason()),
            answers: self.refusal.answers().map(Cow::Borrowed),
            details: Cow::Borrowed(self.refusal.details()),
            fix: Cow::Borrowed(fix),
            rule: self.rule.as_ref().map(Cow::Borrowed),
        }
        .serialize(serializer)
    }
}

impl JsonSchema for Problem {
    fn schema_name() -> Cow<'static, str> {
        ProblemLine::schema_name()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        ProblemLine::json_schema(generator)
    }
}

impl Problem {
    /// The media type an HTTP answer gives a problem, RFC 9457's.
    pub const MEDIA_TYPE: &'static str = "application/problem+json";

    /// The base of each reason's permanent address: a reason's address is this, then its name,
    /// and nothing after; it never changes, and it redirects to the reason's page.
    pub const PAGES: &'static str = "https://w3id.org/munus/reasons/";

    /// Returns the problem that carries `refusal` in an HTTP answer of the status `status`, with the guard `rule` that refused, where one did; its `type` is the permanent address of the refusal's reason.
    ///
    /// # Errors
    ///
    /// [`Error::NotAStatus`] when `status` is not from 400 to 599, the
    /// statuses of an answer that refuses.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Error, Problem, Refusal};
    ///
    /// let problem = Problem::new(Refusal::turn_ended(), 409, None)?;
    /// assert_eq!(problem.status(), 409);
    /// assert!(problem.rule().is_none());
    /// assert_eq!(Problem::new(Refusal::turn_ended(), 200, None), Err(Error::NotAStatus));
    /// # Ok::<(), Error>(())
    /// ```
    pub fn new(refusal: Refusal, status: u16, rule: Option<Text>) -> Result<Self, Error> {
        if !(400..=599).contains(&status) {
            return Err(Error::NotAStatus);
        }
        let name = match refusal.reason() {
            Open::Known(reason) => reason.name(),
            Open::Unknown(text) => text.as_str(),
        };
        let page = Text::new(&format!("{}{name}", Self::PAGES))?;
        Ok(Self {
            page,
            status,
            refusal,
            rule,
        })
    }

    /// Returns the permanent address of the refusal's reason: the problem's `type`, which names the kind of problem it is.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Problem, Refusal};
    ///
    /// let problem = Problem::new(Refusal::turn_ended(), 409, None)?;
    /// assert!(problem.page().as_str().ends_with("/reasons/turn_ended"));
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn page(&self) -> &Text {
        &self.page
    }

    /// Returns the status of the HTTP answer that carries the problem.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Problem, Refusal};
    ///
    /// assert_eq!(Problem::new(Refusal::turn_ended(), 409, None)?.status(), 409);
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn status(&self) -> u16 {
        self.status
    }

    /// Returns the refusal the problem carries: its code, its reason, its message, which travels as `title`, its details and its fix.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Problem, Refusal, Text};
    ///
    /// let problem = Problem::new(Refusal::id_conflict(Some(&Text::new("task-1")?)), 409, None)?;
    /// assert_eq!(problem.refusal().code(), Code::Refused);
    /// assert_eq!(problem.refusal().details()["recorded"], "task-1");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn refusal(&self) -> &Refusal {
        &self.refusal
    }

    /// Returns the guard that refused, by its name in §6.7, where one did.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Problem, Refusal, Text};
    ///
    /// let problem = Problem::new(Refusal::pair(), 409, Some(Text::new("limit for a pair")?))?;
    /// assert_eq!(problem.rule().map(Text::as_str), Some("limit for a pair"));
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn rule(&self) -> Option<&Text> {
        self.rule.as_ref()
    }
}
