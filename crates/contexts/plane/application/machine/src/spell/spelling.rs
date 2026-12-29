// SPDX-License-Identifier: Apache-2.0
//! The machine's own spelling of a kernel value, as JSON: a struct an object of its fields by their
//! names; a sum its case's name, alone where the case carries nothing and else an object of that
//! one name holding what it carries; an id, a name, a time and every other value of one field
//! that value; a list a list, an absent value `null`, and a pair a list of two. Each kernel type
//! is put and got by naming every field and every case it has, one module for each module of the
//! kernel's shapes.

/// The spelling of a struct of named fields: an object of every field by its name. It names every
/// field on the way out and on the way in, so a field the kernel gains stops the build here.
macro_rules! fields {
    ($module:ident :: $kind:ident { $($field:ident),+ $(,)? }) => {
        impl super::Spelling for $module::$kind {
            fn put(&self) -> ::serde_json::Value {
                let Self { $($field),+ } = self;
                super::object([$((stringify!($field), super::Spelling::put($field))),+])
            }

            fn get(value: &::serde_json::Value) -> Result<Self, super::Unread> {
                let fields =
                    super::fields(value, stringify!($kind), [$(stringify!($field)),+].len())?;
                Ok(Self { $($field: super::field(fields, stringify!($field))?),+ })
            }
        }
    };
}

/// The spelling of a struct of one unnamed field: that field's spelling.
macro_rules! one {
    ($module:ident :: $kind:ident) => {
        impl super::Spelling for $module::$kind {
            fn put(&self) -> ::serde_json::Value {
                let Self(inner) = self;
                super::Spelling::put(inner)
            }

            fn get(value: &::serde_json::Value) -> Result<Self, super::Unread> {
                super::Spelling::get(value).map(Self)
            }
        }
    };
}

/// The spelling of a struct of no field: `null`.
macro_rules! nothing {
    ($module:ident :: $kind:ident) => {
        impl super::Spelling for $module::$kind {
            fn put(&self) -> ::serde_json::Value {
                ::serde_json::Value::Null
            }

            fn get(value: &::serde_json::Value) -> Result<Self, super::Unread> {
                super::unit(value, stringify!($kind)).map(|()| Self)
            }
        }
    };
}

/// The spelling of a sum: its case's name alone where the case carries nothing, and else an object
/// of that one name holding what it carries. It names every case on the way out, in a `match`
/// with no `_`, and every case and field on the way in, so a case or a field the kernel gains
/// stops the build here.
macro_rules! cases {
    (@pattern $case:ident) => { Self::$case };
    (@pattern $case:ident ($($item:ident),+)) => { Self::$case($($item),+) };
    (@pattern $case:ident { $($field:ident),+ }) => { Self::$case { $($field),+ } };
    (@put $case:ident) => { ::serde_json::Value::String(stringify!($case).to_owned()) };
    (@put $case:ident ($item:ident)) => {
        super::case(stringify!($case), super::Spelling::put($item))
    };
    (@put $case:ident ($($item:ident),+)) => {
        super::case(
            stringify!($case),
            ::serde_json::Value::Array(vec![$(super::Spelling::put($item)),+]),
        )
    };
    (@put $case:ident { $($field:ident),+ }) => {
        super::case(
            stringify!($case),
            super::object([$((stringify!($field), super::Spelling::put($field))),+]),
        )
    };
    (@get $kind:ident $inner:ident $case:ident) => {
        super::empty($inner, stringify!($kind), stringify!($case)).map(|()| Self::$case)
    };
    (@get $kind:ident $inner:ident $case:ident ($item:ident)) => {
        super::Spelling::get(super::carried($inner, stringify!($kind), stringify!($case))?)
            .map(Self::$case)
    };
    (@get $kind:ident $inner:ident $case:ident ($($item:ident),+)) => {{
        let carried = super::carried($inner, stringify!($kind), stringify!($case))?;
        let [$($item),+] = super::items(carried, stringify!($kind))?;
        Ok(Self::$case($(super::Spelling::get($item)?),+))
    }};
    (@get $kind:ident $inner:ident $case:ident { $($field:ident),+ }) => {{
        let carried = super::carried($inner, stringify!($kind), stringify!($case))?;
        let fields =
            super::fields(carried, stringify!($kind), [$(stringify!($field)),+].len())?;
        Ok(Self::$case { $($field: super::field(fields, stringify!($field))?),+ })
    }};
    ($module:ident :: $kind:ident {
        $($case:ident $(($($item:ident),+))? $({ $($field:ident),+ })?),+ $(,)?
    }) => {
        impl super::Spelling for $module::$kind {
            fn put(&self) -> ::serde_json::Value {
                match self {
                    $(cases!(@pattern $case $(($($item),+))? $({ $($field),+ })?) =>
                        cases!(@put $case $(($($item),+))? $({ $($field),+ })?),)+
                }
            }

            fn get(value: &::serde_json::Value) -> Result<Self, super::Unread> {
                let (named, inner) = super::named(value, stringify!($kind))?;
                $(if named == stringify!($case) {
                    return cases!(@get $kind inner $case $(($($item),+))? $({ $($field),+ })?);
                })+
                Err(super::Unread::case(stringify!($kind), named))
            }
        }
    };
}

mod act;
mod envelope;
mod hand;
mod ledger;
mod machine;
mod parties;
mod rules;
mod saying;
mod seats;
mod task;
mod turn;
mod wakes;

use serde_json::{Map, Value};

/// Says that a value is not in the spelling, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread(pub String);

impl Unread {
    /// That `value`, read as a `kind`, names a case it has not.
    fn case(kind: &str, value: &str) -> Self {
        Self(format!("a `{kind}` of no case `{value}`"))
    }
}

/// A value put in the machine's spelling and got back from it.
pub trait Spelling: Sized {
    /// Returns the value in the spelling.
    fn put(&self) -> Value;

    /// Reads a value back from the spelling.
    ///
    /// # Errors
    ///
    /// An [`Unread`] where `value` is not in the spelling of `Self`.
    fn get(value: &Value) -> Result<Self, Unread>;
}

/// An object of `fields`, in their order.
fn object<const N: usize>(fields: [(&str, Value); N]) -> Value {
    Value::Object(
        fields
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    )
}

/// The case `name` carrying `value`.
fn case(name: &str, value: Value) -> Value {
    object([(name, value)])
}

/// The fields of an object of a `kind`, which has exactly `count`.
fn fields<'a>(
    value: &'a Value,
    kind: &str,
    count: usize,
) -> Result<&'a Map<String, Value>, Unread> {
    match value {
        Value::Object(fields) if fields.len() == count => Ok(fields),
        Value::Object(_)
        | Value::Null
        | Value::Bool(_)
        | Value::Number(_)
        | Value::String(_)
        | Value::Array(_) => Err(Unread(format!(
            "a `{kind}` that is no object of {count} fields"
        ))),
    }
}

/// The field `name` of `fields`, read as its type.
fn field<T: Spelling>(fields: &Map<String, Value>, name: &str) -> Result<T, Unread> {
    let value = fields
        .get(name)
        .ok_or_else(|| Unread(format!("no field `{name}`")))?;
    T::get(value).map_err(|Unread(what)| Unread(format!("{name}: {what}")))
}

/// The name of the case of a `kind` that `value` holds, with what it carries where it carries
/// anything.
fn named<'a>(value: &'a Value, kind: &str) -> Result<(&'a str, Option<&'a Value>), Unread> {
    let none = || Unread(format!("a `{kind}` that names no case"));
    match value {
        Value::String(name) => Ok((name, None)),
        Value::Object(fields) if fields.len() == 1 => fields
            .iter()
            .next()
            .map(|(name, inner)| (name.as_str(), Some(inner)))
            .ok_or_else(none),
        Value::Object(_) | Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_) => {
            Err(none())
        }
    }
}

/// The `N` values of a list that a case of a `kind` carries.
fn items<'a, const N: usize>(value: &'a Value, kind: &str) -> Result<[&'a Value; N], Unread> {
    let wrong = || Unread(format!("a `{kind}` whose case carries no list of {N}"));
    let items = value.as_array().ok_or_else(wrong)?;
    let found: Vec<&Value> = items.iter().collect();
    found.try_into().map_err(|_| wrong())
}

/// What the case `case` of a `kind` carries, where it carries anything.
fn carried<'a>(inner: Option<&'a Value>, kind: &str, case: &str) -> Result<&'a Value, Unread> {
    inner.ok_or_else(|| Unread(format!("a `{kind}` whose case `{case}` carries nothing")))
}

/// Reads that the case `case` of a `kind` carries nothing.
fn empty(inner: Option<&Value>, kind: &str, case: &str) -> Result<(), Unread> {
    inner.map_or(Ok(()), |_| {
        Err(Unread(format!(
            "a `{kind}` whose case `{case}` carries what it holds not"
        )))
    })
}

/// Reads a value that carries nothing, a `kind`.
fn unit(value: &Value, kind: &str) -> Result<(), Unread> {
    match value {
        Value::Null => Ok(()),
        Value::Bool(_)
        | Value::Number(_)
        | Value::String(_)
        | Value::Array(_)
        | Value::Object(_) => Err(Unread(format!("a `{kind}` that is not `null`"))),
    }
}

impl Spelling for String {
    fn put(&self) -> Value {
        Value::String(self.clone())
    }

    fn get(value: &Value) -> Result<Self, Unread> {
        value
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| Unread("a text that is no string".to_owned()))
    }
}

impl Spelling for bool {
    fn put(&self) -> Value {
        Value::Bool(*self)
    }

    fn get(value: &Value) -> Result<Self, Unread> {
        value
            .as_bool()
            .ok_or_else(|| Unread("a truth that is no boolean".to_owned()))
    }
}

impl Spelling for u64 {
    fn put(&self) -> Value {
        Value::from(*self)
    }

    fn get(value: &Value) -> Result<Self, Unread> {
        value
            .as_u64()
            .ok_or_else(|| Unread("a number that is no whole number from 0".to_owned()))
    }
}

impl Spelling for u32 {
    fn put(&self) -> Value {
        Value::from(*self)
    }

    fn get(value: &Value) -> Result<Self, Unread> {
        u64::get(value).and_then(|number| {
            Self::try_from(number).map_err(|_| Unread(format!("{number}, past 2^32")))
        })
    }
}

impl Spelling for i64 {
    fn put(&self) -> Value {
        Value::from(*self)
    }

    fn get(value: &Value) -> Result<Self, Unread> {
        value
            .as_i64()
            .ok_or_else(|| Unread("a number that is no whole number".to_owned()))
    }
}

impl<T: Spelling> Spelling for Vec<T> {
    fn put(&self) -> Value {
        Value::Array(self.iter().map(Spelling::put).collect())
    }

    fn get(value: &Value) -> Result<Self, Unread> {
        value
            .as_array()
            .ok_or_else(|| Unread("a list that is no array".to_owned()))?
            .iter()
            .map(T::get)
            .collect()
    }
}

impl<T: Spelling> Spelling for Option<T> {
    fn put(&self) -> Value {
        self.as_ref().map_or(Value::Null, Spelling::put)
    }

    fn get(value: &Value) -> Result<Self, Unread> {
        match value {
            Value::Null => Ok(None),
            Value::Bool(_)
            | Value::Number(_)
            | Value::String(_)
            | Value::Array(_)
            | Value::Object(_) => T::get(value).map(Some),
        }
    }
}

impl<T: Spelling> Spelling for Box<T> {
    fn put(&self) -> Value {
        self.as_ref().put()
    }

    fn get(value: &Value) -> Result<Self, Unread> {
        T::get(value).map(Self::new)
    }
}

impl<A: Spelling, B: Spelling> Spelling for (A, B) {
    fn put(&self) -> Value {
        let (a, b) = self;
        Value::Array(vec![a.put(), b.put()])
    }

    fn get(value: &Value) -> Result<Self, Unread> {
        let [a, b] = items::<2>(value, "pair")?;
        Ok((A::get(a)?, B::get(b)?))
    }
}
