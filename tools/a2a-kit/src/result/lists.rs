// SPDX-License-Identifier: Apache-2.0
//! The lists a report is read by: the one departure, what the card explains, each binding's own
//! requirements, and what holds a requirement the kit leaves untested.

/// The one departure the design names (§3.9): a send is answered a task, never a bare message.
pub const DEPARTURES: [(&str, &str); 1] = [(
    "DM-MSG-001",
    "a send is answered a Task, since every send is owed and followed; the text allows either",
)];

/// Why a requirement is no one's to test here, by the start of its id: the card declares none of
/// what it is about, or it is a MAY that munus does not take.
pub const CARD: [(&str, &str); 7] = [
    ("GRPC-", "the card declares no gRPC interface"),
    (
        "CORE-CAP-002",
        "a requirement of an agent that does not stream, and the card declares streaming",
    ),
    ("PUSH-", "the card declares no push notifications"),
    ("CARD-EXT-", "the card declares no extended agent card"),
    (
        "CORE-CAP-004",
        "the card declares four extensions, none of them required",
    ),
    ("BIND-CUSTOM-", "the card declares no custom binding"),
    (
        "CARD-CACHE-003",
        "a MAY that munus does not take: the card carries an ETag and no Last-Modified",
    ),
];

/// What the report calls a requirement it judges once, of the card.
pub(super) const CARD_ONLY: &str = "agent_card";

/// The bindings whose own requirements start so: on any other binding they do not apply.
pub(super) const OWN: [(&str, &str); 2] = [("JSONRPC-", "jsonrpc"), ("HTTP_JSON-", "http_json")];

/// What holds a requirement the kit does not test, on each binding, by the start of its id: the
/// test of ours that proves it on that binding (a test of `api-a2a`, named `file::test`), or the
/// reason it does not apply. No requirement the kit leaves untested is without one, and each named
/// test is one the tree holds (`named_tests_are_in_the_tree`).
pub const OURS: [(&str, &str, &str); 30] = [
    (
        "AUTH-INTASK-",
        "doesn't apply: munus asks for no authorization within a task (§7.6)",
        "doesn't apply: munus asks for no authorization within a task (§7.6)",
    ),
    (
        "AUTH-SCOPE-001",
        "hidden::another_s_task_and_no_task_read_alike; hidden::another_s_task_is_found_by_no_operation_on_it; callers::a_call_with_no_credential_learns_nothing",
        "hidden::another_s_task_and_no_task_read_alike; hidden::another_s_task_is_found_by_no_operation_on_it; callers::a_call_with_no_credential_learns_nothing",
    ),
    (
        "AUTH-SCOPE-002",
        "hidden::another_s_task_and_no_task_read_alike; tasks::lists::another_caller_s_tasks_are_never_listed_nor_counted; tasks::lists::both_bindings_give_one_list",
        "hidden::another_s_task_and_no_task_read_alike; tasks::lists::another_caller_s_tasks_are_never_listed_nor_counted; tasks::lists::both_bindings_give_one_list",
    ),
    (
        "AUTH-SCOPE-003",
        "hidden::another_s_task_and_no_task_read_alike; hidden::another_s_task_is_found_by_no_operation_on_it",
        "hidden::another_s_task_and_no_task_read_alike; hidden::another_s_task_is_found_by_no_operation_on_it",
    ),
    (
        "AUTH-SERVER-001",
        "doesn't apply: a client's duty, to verify the server's certificate",
        "doesn't apply: a client's duty, to verify the server's certificate",
    ),
    (
        "AUTH-SERVER-002",
        "callers::a_call_with_no_credential_learns_nothing",
        "callers::a_call_with_no_credential_learns_nothing",
    ),
    (
        "AUTH-TLS-",
        "doesn't apply: munus speaks plain HTTP behind the TLS that a deployment ends (docs/a2a.md, In production)",
        "doesn't apply: munus speaks plain HTTP behind the TLS that a deployment ends (docs/a2a.md, In production)",
    ),
    (
        "BIND-EQUIV-001",
        "bindings::what_is_not_served_says_so_on_both_bindings; bindings::both_bindings_give_one_result; sends::a_send_opens_a_task_and_is_held_until_it_asks_or_ends; cancels::a_cancel_ends_a_task_and_not_one_that_ended; tasks::lists::both_bindings_give_one_list; streams::a_question_and_its_reply_read_together_tell_what_each_read_alone_tells",
        "bindings::what_is_not_served_says_so_on_both_bindings; bindings::both_bindings_give_one_result; sends::a_send_opens_a_task_and_is_held_until_it_asks_or_ends; cancels::a_cancel_ends_a_task_and_not_one_that_ended; tasks::lists::both_bindings_give_one_list; streams::a_question_and_its_reply_read_together_tell_what_each_read_alone_tells",
    ),
    (
        "BIND-EQUIV-003",
        "bindings::both_bindings_give_one_result; bindings::what_is_not_served_says_so_on_both_bindings; bindings::no_version_and_an_empty_one_are_read_as_0_3_and_refused; hidden::another_s_task_is_found_by_no_operation_on_it",
        "bindings::both_bindings_give_one_result; bindings::what_is_not_served_says_so_on_both_bindings; bindings::no_version_and_an_empty_one_are_read_as_0_3_and_refused; hidden::another_s_task_is_found_by_no_operation_on_it",
    ),
    (
        "BIND-EQUIV-004",
        "callers::a_call_with_no_credential_learns_nothing",
        "callers::a_call_with_no_credential_learns_nothing",
    ),
    (
        "BIND-EQUIV-",
        "bindings::both_bindings_give_one_result; sends::a_send_opens_a_task_and_is_held_until_it_asks_or_ends; cancels::a_cancel_ends_a_task_and_not_one_that_ended; tasks::lists::both_bindings_give_one_list; streams::a_question_and_its_reply_read_together_tell_what_each_read_alone_tells",
        "bindings::both_bindings_give_one_result; sends::a_send_opens_a_task_and_is_held_until_it_asks_or_ends; cancels::a_cancel_ends_a_task_and_not_one_that_ended; tasks::lists::both_bindings_give_one_list; streams::a_question_and_its_reply_read_together_tell_what_each_read_alone_tells",
    ),
    (
        "BIND-FIELD-",
        "conforms::the_proto_s_names_are_read_in_a_body_and_not_in_a_query",
        "conforms::the_proto_s_names_are_read_in_a_body_and_not_in_a_query",
    ),
    (
        "CARD-CLIENT-",
        "doesn't apply: a client's duty",
        "doesn't apply: a client's duty",
    ),
    (
        "CARD-SIGN-",
        "doesn't apply: the card carries no signature",
        "doesn't apply: the card carries no signature",
    ),
    (
        "VER-CLIENT-",
        "doesn't apply: a client's duty",
        "doesn't apply: a client's duty",
    ),
    (
        "VER-SERVER-001",
        "bindings::both_bindings_give_one_result; bindings::no_version_and_an_empty_one_are_read_as_0_3_and_refused",
        "bindings::both_bindings_give_one_result; bindings::no_version_and_an_empty_one_are_read_as_0_3_and_refused",
    ),
    (
        "VER-SERVER-003",
        "bindings::no_version_and_an_empty_one_are_read_as_0_3_and_refused",
        "bindings::no_version_and_an_empty_one_are_read_as_0_3_and_refused",
    ),
    (
        "VER-SERVER-",
        "bindings::both_bindings_give_one_result",
        "bindings::both_bindings_give_one_result",
    ),
    (
        "CORE-HIST-005",
        "tasks::a_history_is_cut_from_its_old_end; the kit's case sends a message to a completed task, which §3.1.1 refuses",
        "tasks::a_history_is_cut_from_its_old_end; the kit's case sends a message to a completed task, which §3.1.1 refuses",
    ),
    (
        "CORE-HIST-006",
        "tasks::a_history_is_cut_from_its_old_end; the kit's case sends a message to a completed task, which §3.1.1 refuses",
        "tasks::a_history_is_cut_from_its_old_end; the kit's case sends a message to a completed task, which §3.1.1 refuses",
    ),
    (
        "CORE-HIST-",
        "tasks::a_history_is_cut_from_its_old_end",
        "tasks::a_history_is_cut_from_its_old_end",
    ),
    (
        "CORE-CANCEL-",
        "cancels::a_cancel_ends_a_task_and_not_one_that_ended",
        "cancels::a_cancel_ends_a_task_and_not_one_that_ended",
    ),
    (
        "CORE-GET-",
        "hidden::another_s_task_and_no_task_read_alike",
        "hidden::another_s_task_and_no_task_read_alike",
    ),
    (
        "CORE-SEND-",
        "sends::a_send_opens_a_task_and_is_held_until_it_asks_or_ends",
        "sends::a_send_opens_a_task_and_is_held_until_it_asks_or_ends",
    ),
    (
        "CORE-MULTI-",
        "sends::a_send_on_a_task_joins_it_and_an_ended_task_takes_none",
        "sends::a_send_on_a_task_joins_it_and_an_ended_task_takes_none",
    ),
    (
        "CORE-EXECUTION-MODE-",
        "sends::a_send_opens_a_task_and_is_held_until_it_asks_or_ends",
        "sends::a_send_opens_a_task_and_is_held_until_it_asks_or_ends",
    ),
    (
        "CORE-CAP-",
        "bindings::what_is_not_served_says_so_on_both_bindings",
        "bindings::what_is_not_served_says_so_on_both_bindings",
    ),
    (
        "CORE-ERR-",
        "conforms::each_standard_error_has_its_code_and_its_shape",
        "bindings::both_bindings_give_one_result",
    ),
    (
        "DM-",
        "types::every_value_munus_needs_is_carried_whole",
        "types::every_value_munus_needs_is_carried_whole",
    ),
    (
        "STREAM-SUB-",
        "streams::a_question_and_its_reply_read_together_tell_what_each_read_alone_tells",
        "streams::a_question_and_its_reply_read_together_tell_what_each_read_alone_tells",
    ),
];

/// Why the kit skips each case that its report ties to no requirement: the start of the case's
/// address, what the kit's own reason holds, and what explains it, a test of ours named as in
/// [`OURS`] among it. A case skipped for another reason is not explained by its entry.
pub const UNTIED: [(&str, &str, &str); 4] = [
    (
        "core_operations.test_requirements.test_should_requirement[no-requirements-",
        "No requirements at this level",
        "no case: the kit's mark that no requirement of the level SHOULD is left to its runner",
    ),
    (
        "core_operations.test_task_history.TestHistoryContent.test_history_content_matches_sent_messages[",
        "This task has ended",
        "the case of CORE-HIST-006, whose row says what holds it",
    ),
    (
        "core_operations.test_task_history.TestHistoryOrdering.test_history_messages_in_chronological_order[",
        "This task has ended",
        "the case of CORE-HIST-005, whose row says what holds it",
    ),
    (
        "jsonrpc.test_error_codes.TestJsonRpcErrorCodeMappings.test_content_type_not_supported_error",
        "Server did not return an error for wrong Content-Type",
        "conforms::a_request_s_own_media_type_is_not_judged; the kit sends a request as `text/plain`, and §3.3.2 ties the error it waits for to a message part's media type",
    ),
];

#[cfg(test)]
mod tests {
    use super::{OURS, UNTIED};

    /// The files of `api-a2a`'s tests that rows name, each by its module's path, as compiled in.
    const FILES: [(&str, &str); 10] = [
        (
            "bindings",
            include_str!("../../../../crates/contexts/plane/api/api-a2a/tests/api-a2a/bindings.rs"),
        ),
        (
            "callers",
            include_str!("../../../../crates/contexts/plane/api/api-a2a/tests/api-a2a/callers.rs"),
        ),
        (
            "cancels",
            include_str!("../../../../crates/contexts/plane/api/api-a2a/tests/api-a2a/cancels.rs"),
        ),
        (
            "conforms",
            include_str!("../../../../crates/contexts/plane/api/api-a2a/tests/api-a2a/conforms.rs"),
        ),
        (
            "hidden",
            include_str!("../../../../crates/contexts/plane/api/api-a2a/tests/api-a2a/hidden.rs"),
        ),
        (
            "sends",
            include_str!("../../../../crates/contexts/plane/api/api-a2a/tests/api-a2a/sends.rs"),
        ),
        (
            "streams",
            include_str!("../../../../crates/contexts/plane/api/api-a2a/tests/api-a2a/streams.rs"),
        ),
        (
            "tasks",
            include_str!("../../../../crates/contexts/plane/api/api-a2a/tests/api-a2a/tasks.rs"),
        ),
        (
            "tasks::lists",
            include_str!(
                "../../../../crates/contexts/plane/api/api-a2a/tests/api-a2a/tasks/lists.rs"
            ),
        ),
        (
            "types",
            include_str!("../../../../crates/contexts/plane/api/api-a2a/tests/api-a2a/types.rs"),
        ),
    ];

    /// Whether `file` holds a function `function` that is a test and not ignored: the attributes and
    /// documents between the item before it and its `fn` hold `#[test]` and no `#[ignore`.
    fn runs(file: &str, function: &str) -> bool {
        let signature = format!("fn {function}(");
        file.match_indices(&signature).any(|(at, _)| {
            let before = file.get(..at).unwrap_or_default();
            let head = before
                .rfind(['}', ';'])
                .map_or(before, |end| before.get(end + 1..).unwrap_or_default());
            head.contains("#[test]") && !head.contains("#[ignore")
        })
    }

    /// A test is found with its attributes in either order, and an ignored one is not.
    ///
    /// Scenario: a file of four functions: a test; a test ignored below `#[test]`; one ignored above
    /// it; and a function that is no test, after a test's body.
    ///
    /// Expected behavior:
    /// - the first runs; neither ignored one, nor the plain function, does.
    #[test]
    fn an_ignored_test_or_a_plain_function_is_no_named_test() {
        let file = "#[test]\nfn one() {}\n#[test]\n#[ignore]\nfn two() {}\n#[ignore]\n#[test]\nfn three() {}\nfn four() {}\n";

        assert!(runs(file, "one"));
        for function in ["two", "three", "four"] {
            assert!(!runs(file, function), "{function}");
        }
    }

    /// Each test of ours a row names is one the tree holds, as a `#[test]` that is not ignored.
    ///
    /// Scenario: every name of the form `file::test` in [`OURS`], on each binding, and in
    /// [`UNTIED`].
    ///
    /// Expected behavior:
    /// - each is a function of that name in `api-a2a`'s tests, at that file, marked `#[test]` and
    ///   not `#[ignore]`.
    #[test]
    fn named_tests_are_in_the_tree() {
        let names = OURS
            .iter()
            .flat_map(|(_, jsonrpc, http_json)| [*jsonrpc, *http_json])
            .chain(UNTIED.iter().map(|(_, _, why)| *why))
            .filter(|reason| !reason.starts_with("doesn't apply"))
            .flat_map(|reason| reason.split([';', ' ']))
            .filter(|word| word.contains("::"));
        for name in names {
            let (path, function) = name.rsplit_once("::").unwrap_or_default();
            let file = FILES
                .iter()
                .find(|(module, _)| *module == path)
                .map_or("", |(_, text)| *text);
            let marked = runs(file, function);
            assert!(marked, "`{name}` is no test of `api-a2a`'s tests that runs");
        }
    }
}
