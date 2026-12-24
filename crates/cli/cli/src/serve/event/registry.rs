// SPDX-License-Identifier: Apache-2.0
//! Holds the log's registry, `crate::describe::events`, to the lines the log writes: each name once in the
//! order of `Event::NAMES`, each line's level and fields its name's.

#[cfg(test)]
mod tests {
    use super::super::Event;
    use super::super::tests::each;
    use crate::describe::events::REGISTERED;

    /// The registry holds each name of the log once, in the order of `Event::NAMES`.
    ///
    /// Scenario: the registry's names beside `Event::NAMES`.
    ///
    /// Expected behavior:
    /// - the registry's names are `Event::NAMES`, in its order: none missing, none added, none
    ///   twice.
    #[test]
    fn the_registry_holds_each_name_of_the_log_once_in_its_order() {
        let names: Vec<&str> = REGISTERED
            .iter()
            .map(|registered| registered.name)
            .collect();

        assert_eq!(names, Event::NAMES);
    }

    /// Each line says the level its name registers, and carries only the fields its name
    /// registers, in their order.
    ///
    /// Scenario: one event of each member of the sum, `each()`, each written as its line.
    ///
    /// Expected behavior:
    /// - each event's level is the one its name registers;
    /// - the keys of each line after `event` and `level` are, in order, among its name's
    ///   registered fields, in theirs.
    #[test]
    fn each_line_says_its_registered_level_and_carries_only_registered_fields() {
        for event in each() {
            let registered = REGISTERED
                .iter()
                .find(|registered| registered.name == event.name());
            let registered =
                registered.unwrap_or_else(|| panic!("`{}` is registered", event.name()));
            let value = event.value();
            let mut fields = registered.fields.iter().map(|(key, _)| *key);

            assert_eq!(event.level(), registered.level, "{}", event.name());
            for key in value.keys().skip(2) {
                assert!(
                    fields.any(|registered| registered == key),
                    "`{}` carries `{key}` out of its registered fields, or in another order",
                    event.name()
                );
            }
        }
    }

    /// A name with two shapes registers each field once, and its two members together carry all
    /// of them.
    ///
    /// Scenario: the members of `each()` named `charter.applied`, a role's and a line's, and those
    /// named `charter.extra`, likewise.
    ///
    /// Expected behavior:
    /// - for each of the two names, the keys its members' lines carry after `event` and `level`,
    ///   together, are its registered fields.
    #[test]
    fn a_name_with_two_shapes_has_one_entry_that_its_members_carry_together() {
        for name in ["charter.applied", "charter.extra"] {
            let mut carried: Vec<String> = Vec::new();
            for event in each().iter().filter(|event| event.name() == name) {
                for key in event.value().keys().skip(2) {
                    if !carried.contains(key) {
                        carried.push(key.clone());
                    }
                }
            }
            let registered = REGISTERED.iter().find(|registered| registered.name == name);
            let mut fields: Vec<&str> = registered
                .unwrap()
                .fields
                .iter()
                .map(|(key, _)| *key)
                .collect();
            let mut carried: Vec<&str> = carried.iter().map(String::as_str).collect();
            fields.sort_unstable();
            carried.sort_unstable();

            assert_eq!(carried, fields, "{name}");
        }
    }
}
