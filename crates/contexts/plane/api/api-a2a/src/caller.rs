// SPDX-License-Identifier: Apache-2.0
//! Who is calling: the principal the identity seam names, and the seat it acts as, which a client
//! of A2A, knowing no seat, cannot state. The edge grants nothing: it only says which seat a call
//! is made as, and the machine judges whether the principal attends it. Where it attends none, the
//! edge takes it for the caller at the first act that needs it, a take as any start's: the plane
//! judges whether it declares the seat's role.

use std::collections::BTreeMap;
use std::time::Duration;

use wire::Text;

pub(crate) mod extension;

use extension::Named;

/// Which seat each principal acts as, as the host's settings say.
///
/// # Examples
///
/// ```
/// use munus_api_a2a::{Callers, Others};
/// use wire::Text;
///
/// let named = [(Text::new("app:agent:7")?, Text::new("client/7")?)].into();
/// let callers = Callers { named, others: Others::Under(Text::new("a2a")?) };
/// assert_eq!(callers.seat(&Text::new("app:agent:7")?), Some(Text::new("client/7")?));
/// assert_eq!(callers.seat(&Text::new("ana")?), Some(Text::new("a2a/ana")?));
/// # Ok::<(), wire::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Callers {
    /// The seat, `<role>/<key>`, of each principal that is named.
    pub named: BTreeMap<Text, Text>,
    /// The seat of every other.
    pub others: Others,
}

/// The seat of a principal that nobody named one for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Others {
    /// Of this role, at the principal's own name.
    Under(Text),
    /// None: the call is refused.
    Nobody,
}

impl Callers {
    /// Returns the seat `principal` acts as; none where it has none.
    #[must_use]
    pub fn seat(&self, principal: &Text) -> Option<Text> {
        match (self.named.get(principal), &self.others) {
            (Some(seat), _) => Some(seat.clone()),
            (None, Others::Under(role)) => {
                Text::new(&format!("{}/{}", role.as_str(), principal.as_str())).ok()
            }
            (None, Others::Nobody) => None,
        }
    }
}

/// A caller: the principal the seam names, what it asserts of the call, the seat it acts as, and
/// how long its credential still holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Caller {
    /// The principal.
    pub(crate) principal: Text,
    /// The attributes the seam asserts for the call, by name, which an act carries.
    pub(crate) asserted: BTreeMap<String, String>,
    /// The seat.
    pub(crate) seat: Text,
    /// How long the credential the call carries still holds, as the seam says: none where it
    /// never expires. A call held open ends by then.
    pub(crate) lasts: Option<Duration>,
    /// The extensions its call names that munus has: what the answer is told beside A2A's own.
    pub(crate) named: Named,
}
