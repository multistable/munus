// SPDX-License-Identifier: Apache-2.0
//! Development's adapter of the seam: the call's token must be the server's development token,
//! compared by `subtle` in a time that does not depend on where the two differ, and the principal
//! the call states is believed.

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
}

impl Development {
    /// Returns development's adapter, which lets in a call that carries `token`.
    #[must_use]
    pub fn new(token: &str) -> Self {
        Self {
            token: token.as_bytes().to_vec(),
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
            presented
                .stated()
                .map(|principal| Identified {
                    principal: principal.to_owned(),
                    asserted: BTreeMap::new(),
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
}
