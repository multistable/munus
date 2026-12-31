// SPDX-License-Identifier: Apache-2.0
//! The abstraction function: how the kernel's state reads as each kind of read of the kit, one
//! method for each, each answering not built until it is written.

use serde_json::Value;

use crate::driver::{Built, Fault};

/// The abstraction function: how the kernel's state reads as each kind of read of the kit.
/// Each method answers not built until it is written.
pub trait Abstraction {
    /// `{"task": t}`.
    ///
    /// # Errors
    ///
    /// A [`Fault`] where the kernel's answers do not fit together.
    fn task(&self, _task: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("task"))
    }
    /// `{"set": s}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn set(&self, _set: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("set"))
    }
    /// `{"hold": h}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn hold(&self, _hold: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("hold"))
    }
    /// `{"gated": g}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn gated(&self, _gated: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("gated"))
    }
    /// `{"budget": t, "meter": m}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn budget(&self, _budget: &Value, _meter: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("budget"))
    }
    /// `{"head": seat}` or `{"head": {"set": s}}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn head(&self, _head: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("head"))
    }
    /// `{"news": seat}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn news(&self, _news: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("news"))
    }
    /// `{"door": h}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn door(&self, _door: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("door"))
    }
    /// `{"turn": u, "registration": h, "incarnation": n}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn turn(
        &self,
        _turn: &Value,
        _registration: &Value,
        _incarnation: &Value,
    ) -> Result<Built<Value>, Fault> {
        Ok(not_built("turn"))
    }
    /// `{"seat": s}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn seat(&self, _seat: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("seat"))
    }
    /// `{"wakes": s}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn wakes(&self, _wakes: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("wakes"))
    }
    /// `{"grant": g}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn grant(&self, _grant: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("grant"))
    }
    /// `{"measure": kind, "by": field, "absent": how}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn measure(
        &self,
        _measure: &Value,
        _by: &Value,
        _absent: &Value,
    ) -> Result<Built<Value>, Fault> {
        Ok(not_built("measure"))
    }
    /// `{"record": r}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn record(&self, _record: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("record"))
    }
    /// `{"message": m}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn message(&self, _message: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("message"))
    }
}

/// A read of a kind not built yet, in the read's own words.
fn not_built(kind: &str) -> Built<Value> {
    Built::NotBuilt(format!("read {kind}"))
}
