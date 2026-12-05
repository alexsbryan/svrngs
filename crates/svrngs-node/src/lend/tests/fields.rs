// SPDX-License-Identifier: AGPL-3.0-or-later
//! A type's field names as serde reads them, for the tests that hold the
//! parts of one flattened object to names of their own: test code alone,
//! compiled into nothing that ships, and any test of this crate's to use
//! (`crate::lend::tests::fields`).

use serde::de::{value::Error, DeserializeOwned, Deserializer, Error as _, Visitor};

/// The names `T` is read by, renames and aliases included, as serde's
/// derive hands them to `deserialize_struct`, so no value is needed. A
/// field skipped on read (`skip_deserializing`) is not among them. A type
/// read through a map, as one with a `#[serde(flatten)]` field is, names
/// none: this panics saying so, never answering an empty list.
pub fn fields<T: DeserializeOwned>() -> &'static [&'static str] {
    let mut names = None;
    let _ = T::deserialize(Names(&mut names));
    names.unwrap_or_else(|| {
        panic!(
            "{} is not read as a struct (a #[serde(flatten)] field reads it as a map), so serde names none of its fields: name them by a pattern with no `..`",
            std::any::type_name::<T>()
        )
    })
}

/// That no two of `parts`, each a name and its fields, share a name.
pub fn disjoint(parts: &[(&str, &[&str])]) {
    for (i, (one, its)) in parts.iter().enumerate() {
        for (other, theirs) in &parts[i + 1..] {
            let both: Vec<_> = its.iter().filter(|n| theirs.contains(n)).collect();
            assert!(
                both.is_empty(),
                "{one} and {other}, flattened into one object, both name {both:?}"
            );
        }
    }
}

/// A deserializer that keeps the field names a struct asks it for, and
/// gives nothing.
struct Names<'a>(&'a mut Option<&'static [&'static str]>);

impl<'de> Deserializer<'de> for Names<'_> {
    type Error = Error;
    fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Error> {
        Err(Error::custom("not a struct"))
    }
    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        fields: &'static [&'static str],
        _: V,
    ) -> Result<V::Value, Error> {
        *self.0 = Some(fields);
        Err(Error::custom("its names kept"))
    }
    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf
        option unit unit_struct newtype_struct seq tuple tuple_struct map enum identifier ignored_any
    }
}

/// A flattened type names none, and says so. Planted, watched failing: an
/// empty list answered in the panic's place.
#[test]
#[should_panic(expected = "is not read as a struct")]
fn a_flattened_type_is_said_to_name_none() {
    fields::<crate::node::Lending>();
}
