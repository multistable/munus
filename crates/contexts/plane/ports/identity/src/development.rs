// SPDX-License-Identifier: Apache-2.0
//! Development's adapter of the seam: the call's token must be the server's development token,
//! compared by `subtle` in a time that does not depend on where the two differ, and the principal
//! the call states is believed. A call that states none is refused, unless the adapter is given the
//! principal that such a call is made by.

use std::collections::BTreeMap;
use std::fmt;

use subtle::ConstantTimeEq;

use crate::{Identified, Identifying, Identity, Presented, Unidentified};

/// Development's adapter: the server's development token, and belief in the stated principal.
///
/// Its `Debug` names no byte of the token, and no refusal carries it.
///
/// # Examples
///
/// ```
/// use munus_identity::{Development, Identity, Presented, Unidentified};
///
/// let development = Development::new("dev_0123");
/// assert_eq!(format!("{development:?}"), "Development(…)");
/// let presented = Presented::new(vec![b"Bearer dev_0124".to_vec()], vec![b"ana".to_vec()]);
/// let refused = futures_lite(development.identify(&presented));
/// assert_eq!(refused, Err(Unidentified::Unauthenticated));
/// # fn futures_lite<F: std::future::Future>(future: F) -> F::Output {
/// #     let waker = std::task::Waker::noop();
/// #     let mut context = std::task::Context::from_waker(waker);
/// #     let mut future = std::pin::pin!(future);
/// #     loop {
/// #         if let std::task::Poll::Ready(output) = future.as_mut().poll(&mut context) {
/// #             return output;
/// #         }
/// #     }
/// # }
/// ```
#[derive(Clone)]
pub struct Development {
    /// The token's bytes.
    token: Vec<u8>,
    /// The principal a call that states none is made by; none where such a call is refused.
    unstated: Option<String>,
}

impl Development {
    /// Returns development's adapter, which lets in a call that carries `token`.
    #[must_use]
    pub fn new(token: &str) -> Self {
        Self {
            token: token.as_bytes().to_vec(),
            unstated: None,
        }
    }

    /// Returns the same adapter, by which a call that carries the token and states no principal is
    /// made by `principal`: for an edge whose callers know no header of ours. Every such call is
    /// then the same caller's.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_identity::Development;
    ///
    /// let guests = Development::new("dev_0123").unstated("guest");
    /// assert_eq!(format!("{guests:?}"), "Development(…)");
    /// ```
    #[must_use]
    pub fn unstated(mut self, principal: &str) -> Self {
        self.unstated = Some(principal.to_owned());
        self
    }

    /// Returns the principal the call is made by: the one it states, or, where it states none, the
    /// one the adapter is given for such a call.
    ///
    /// # Errors
    ///
    /// Why it has none, in words.
    fn made_by<'a>(&'a self, presented: &'a Presented) -> Result<&'a str, String> {
        match &self.unstated {
            Some(principal) if !presented.states() => Ok(principal),
            Some(_) | None => presented.stated(),
        }
    }

    /// Whether the call carries the token, and no other.
    fn lets_in(&self, presented: &Presented) -> bool {
        presented
            .bearer()
            .is_some_and(|token| bool::from(self.token.as_slice().ct_eq(token)))
    }
}

impl fmt::Debug for Development {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Development(…)")
    }
}

impl Identity for Development {
    fn identify<'a>(&'a self, presented: &'a Presented) -> Identifying<'a> {
        let identified = if self.lets_in(presented) {
            self.made_by(presented)
                .map(|principal| Identified {
                    principal: principal.to_owned(),
                    asserted: BTreeMap::new(),
                    lasts: None,
                })
                .map_err(Unidentified::Unstated)
        } else {
            Err(Unidentified::Unauthenticated)
        };
        Box::pin(std::future::ready(identified))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::future::Future;
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    use super::Development;
    use crate::{Identified, Identity, Presented, Unidentified};

    /// Returns what a future that never waits gives.
    fn now<F: Future>(future: F) -> F::Output {
        let mut context = Context::from_waker(Waker::noop());
        let mut future = pin!(future);
        loop {
            if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
                return output;
            }
        }
    }

    /// A call is let in by the token alone, after the scheme in any case, and its stated principal
    /// is believed; any other token, scheme or header is refused.
    ///
    /// Scenario: development's adapter with the token `dev_0123`, and calls that each state `ana`
    /// and carry `Bearer dev_0123`, `bearer dev_0123`, `BEARER dev_0123` and `Bearer  dev_0123`;
    /// then calls that carry `Bearer dev_01234`, `Bearer dev_012`, `Basic dev_0123`,
    /// `Bearerdev_0123`, `Bearer`, `dev_0123`, the right header twice, and none.
    ///
    /// Expected behavior:
    /// - each of the first four is `ana`;
    /// - each of the others is `Unauthenticated`.
    #[test]
    fn a_call_is_let_in_by_the_token_alone_after_the_scheme_in_any_case() {
        let development = Development::new("dev_0123");
        let identify = |values: &[&str]| {
            let presented = Presented::new(
                values
                    .iter()
                    .map(|value| value.as_bytes().to_vec())
                    .collect(),
                vec![b"ana".to_vec()],
            );
            now(development.identify(&presented))
        };
        let ana = Ok(Identified {
            principal: "ana".to_owned(),
            asserted: BTreeMap::new(),
            lasts: None,
        });

        for value in [
            "Bearer dev_0123",
            "bearer dev_0123",
            "BEARER dev_0123",
            "Bearer  dev_0123",
        ] {
            assert_eq!(identify(&[value]), ana, "{value}");
        }
        for values in [
            &["Bearer dev_01234"][..],
            &["Bearer dev_012"],
            &["Basic dev_0123"],
            &["Bearerdev_0123"],
            &["Bearer"],
            &["dev_0123"],
            &["Bearer dev_0123", "Bearer dev_0123"],
            &[],
        ] {
            assert_eq!(
                identify(values),
                Err(Unidentified::Unauthenticated),
                "{values:?}"
            );
        }
    }

    /// A call let in that states no principal, two, or one that is not text, is refused for it,
    /// in words.
    ///
    /// Scenario: development's adapter, and calls with its token that state no principal, `ana`
    /// twice, a byte that is not UTF-8, and an empty one.
    ///
    /// Expected behavior:
    /// - each is `Unstated`, its words naming `munus-principal` and, in order, `missing`,
    ///   `twice`, `UTF-8` and `empty`.
    #[test]
    fn a_principal_stated_wrong_is_refused_in_words() {
        let development = Development::new("dev_0123");
        let cases: [(Vec<Vec<u8>>, &str); 4] = [
            (vec![], "missing"),
            (vec![b"ana".to_vec(), b"ana".to_vec()], "twice"),
            (vec![vec![0xff]], "UTF-8"),
            (vec![Vec::new()], "empty"),
        ];
        for (stated, words) in cases {
            let presented = Presented::new(vec![b"Bearer dev_0123".to_vec()], stated);
            let Err(Unidentified::Unstated(said)) = now(development.identify(&presented)) else {
                panic!("{words}");
            };
            assert!(
                said.contains("munus-principal") && said.contains(words),
                "{said}"
            );
        }
    }

    /// An adapter given a principal for a call that states none makes such a call by it, and no
    /// other: a call that states one is still that one's, and one that states it wrong is refused.
    ///
    /// Scenario: development's adapter with the token `dev_0123`, given `guest` for a call that
    /// states nobody, and the adapter given nobody; each presented calls that carry the token and
    /// state nobody, `ana`, two principals, and an empty one; then a call that states nobody and
    /// carries another token.
    ///
    /// Expected behavior:
    /// - by the first, the call that states nobody is `guest`, and the one that states `ana` is ana;
    /// - by the second, the call that states nobody is refused, its header named;
    /// - by both, two principals and an empty one are refused in the same words, and a call with
    ///   another token is `Unauthenticated`.
    #[test]
    fn a_call_that_states_nobody_is_made_by_the_principal_given_for_it() {
        let given = [
            Development::new("dev_0123").unstated("guest"),
            Development::new("dev_0123"),
        ];
        let identify = |development: &Development, token: &str, stated: &[&str]| {
            let presented = Presented::new(
                vec![format!("Bearer {token}").into_bytes()],
                stated.iter().map(|one| one.as_bytes().to_vec()).collect(),
            );
            now(development.identify(&presented)).map(|identified| identified.principal)
        };

        let [guests, none] = given.map(|development| {
            [&[][..], &["ana"], &["ana", "bo"], &[""]]
                .map(|stated| identify(&development, "dev_0123", stated))
                .into_iter()
                .chain([identify(&development, "dev_9999", &[])])
                .collect::<Vec<_>>()
        });

        assert_eq!(guests[0], Ok("guest".to_owned()));
        assert!(
            matches!(&none[0], Err(Unidentified::Unstated(said)) if said.contains("munus-principal")),
            "{none:?}"
        );
        assert_eq!(guests[1], Ok("ana".to_owned()));
        assert!(matches!(guests[2], Err(Unidentified::Unstated(_))));
        assert!(matches!(guests[3], Err(Unidentified::Unstated(_))));
        assert_eq!(guests[4], Err(Unidentified::Unauthenticated));
        assert_eq!(guests[1..], none[1..]);
    }
}
