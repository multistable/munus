// SPDX-License-Identifier: Apache-2.0
//! The store's tables: the list of migrations, each applied once and in order, and the schema's
//! version, which the table `version` keeps in one row: the number of migrations applied.
//!
//! A migration on `main` never changes, because a database keeps what it made; a change to the
//! tables is a migration added at the end of the list. Each is made in the schema the store is
//! given, its every name written after the schema's, and makes nothing outside it: no database, no
//! role, no extension, no schema. Every key is `bytea`, so that the store keeps every name the
//! kernel can make, U+0000 among them, and orders keys by their bytes as the embedded store
//! does; every number is `bigint`, held below 2^63 by the store before any statement.
//!
//! The first keeps the act's path:
//!
//! | Table | What it serves |
//! |---|---|
//! | `era` | the store's era, in one row: every read gives it, and a commit reads it after it moves the head |
//! | `clock` | the latest time the store gave, in one row: the store's time is never before it |
//! | `head` | each space's head, with the time of its last entry: a commit moves it only from the head the step expects |
//! | `entry` | each entry; the index on the space, the id and the author is the record of an id, and serves the read by id; a trigger refuses to change or remove one |
//! | `content` | each entry's content, kept apart |
//! | `fact` | each fact's present state, the revision of its last step and its one due time; the index on the space and the due time serves the read by due time |
//! | `fact_party` | the index by party: one row for each party a fact's envelope names |
//! | `cover_seat`, `cover_prefix`, `cover_interval`, `cover_every` | the index by overlap of regions, a table for each kind, each keyed first by its space and its fact (`cover` says what each read seeks) |
//! | `appended` | each amount a step adds to one group of a measure, at the time of the step's last entry |
//! | `seat_head` | how far each seat's head has advanced, which a step that serves moves |
//!
//! The second keeps what takes no revision:
//!
//! | Table | What it serves |
//! |---|---|
//! | `signal` | each signal's last value for what it names: the call that reads it, and the guards of a step |
//! | `refusal` | each count of refusals, by code, rule and author |
//! | `last_able` | the last time the plane could admit anything, for each space |
//!
//! The third makes the index `fact_due` on the facts that have a due time, by that time alone,
//! which served what is due in every space. The fourth keeps each follower's saved cursor, in the
//! table `cursor`, by its space and its follower. The fifth makes the index `fact_due_list` on the
//! facts that have a due time, in the due list's whole order, of due time, space and id, which
//! serves what is due in every space: a read of the list, from the start or after an item, reads
//! only the items it gives, however many facts are due at one time, where `fact_due` read every
//! fact due at the time it began at. `fact_due` stays, since no migration drops anything. The sixth
//! makes nothing: it writes, for each task still waiting, the row that finds it within its seat
//! (`schema::within`).
//!
//! The seventh keeps what a step carries beside its entries and facts, and the turns:
//!
//! | Table | What it serves |
//! |---|---|
//! | `served` | each item a step served to a seat's head, at its place there, from 1 |
//! | `worked` | the last work under each hold: when it came |
//! | `begun` | each fact ever keyed at a region, by the region's exact kept form, once |
//! | `counted` | what each fact counts in, of the measures over live facts; the index on the space and the fact serves a step that moves the fact |
//! | `turn` | each turn, by its registration, that registration's incarnation and its name; the index on those open serves the read of a registration's open turns |
//! | `turn_fetched` | each task a turn fetched, with the revision its pull saw and its place in the turn's list; the index on the task serves the read of the turns that showed it |
//!
//! A store made at the fifth or the sixth version is moved forward (`schema::forward`).
//!
//! The table `version` is made apart, before every migration and in the same transaction, so
//! that two openings at once of one schema wait on its lock (`schema`).

/// Where a statement's text names the store's schema: replaced by the schema's quoted name.
pub(crate) const SCHEMA: &str = "{s}";

/// The table that holds the schema's version, made if it is not there.
pub(crate) const VERSION: &str = "CREATE TABLE IF NOT EXISTS {s}.version (
    one int PRIMARY KEY CHECK (one = 1), version bigint NOT NULL CHECK (version > 0)
)";

/// The first migration: the act's path.
const PATH: &[&str] = &[
    "CREATE TABLE {s}.era (one int PRIMARY KEY CHECK (one = 1), era bigint NOT NULL CHECK (era >= 0))",
    "INSERT INTO {s}.era (one, era) VALUES (1, 0)",
    "CREATE TABLE {s}.clock (
        one int PRIMARY KEY CHECK (one = 1), latest bigint NOT NULL CHECK (latest >= 0)
    )",
    "INSERT INTO {s}.clock (one, latest) VALUES (1, 0)",
    "CREATE TABLE {s}.head (
        space bytea PRIMARY KEY, generation bigint NOT NULL, revision bigint NOT NULL,
        time bigint NOT NULL
    )",
    "CREATE TABLE {s}.entry (
        space bytea NOT NULL, revision bigint NOT NULL, generation bigint NOT NULL,
        time bigint NOT NULL, author bytea NOT NULL, id bytea NOT NULL, written bytea NOT NULL,
        PRIMARY KEY (space, revision)
    )",
    "CREATE UNIQUE INDEX entry_id ON {s}.entry (space, id, author)",
    "CREATE FUNCTION {s}.entry_never_changes() RETURNS trigger LANGUAGE plpgsql AS $$
    BEGIN
        IF TG_OP = 'DELETE' THEN
            RAISE EXCEPTION 'an entry is never removed';
        END IF;
        RAISE EXCEPTION 'an entry never changes';
    END
    $$",
    "CREATE TRIGGER entry_never_changes BEFORE UPDATE OR DELETE ON {s}.entry
        FOR EACH ROW EXECUTE FUNCTION {s}.entry_never_changes()",
    "CREATE TABLE {s}.content (
        space bytea NOT NULL, revision bigint NOT NULL, content bytea NOT NULL,
        PRIMARY KEY (space, revision)
    )",
    "CREATE TABLE {s}.fact (
        space bytea NOT NULL, id bytea NOT NULL, written bytea NOT NULL, revision bigint NOT NULL,
        due bigint, PRIMARY KEY (space, id)
    )",
    "CREATE INDEX fact_space_due ON {s}.fact (space, due) WHERE due IS NOT NULL",
    "CREATE TABLE {s}.fact_party (
        space bytea NOT NULL, party bytea NOT NULL, fact bytea NOT NULL,
        PRIMARY KEY (space, party, fact)
    )",
    "CREATE INDEX fact_party_fact ON {s}.fact_party (space, fact)",
    "CREATE TABLE {s}.cover_seat (
        space bytea NOT NULL, fact bytea NOT NULL, role bytea NOT NULL, point bytea NOT NULL,
        within bytea, number bigint, PRIMARY KEY (space, fact, role, point)
    )",
    "CREATE INDEX cover_seat_point ON {s}.cover_seat (space, role, point)",
    "CREATE INDEX cover_seat_number ON {s}.cover_seat (space, role, within, number)
        WHERE number IS NOT NULL",
    "CREATE TABLE {s}.cover_prefix (
        space bytea NOT NULL, fact bytea NOT NULL, role bytea NOT NULL, prefix bytea NOT NULL,
        within bytea, number bigint, PRIMARY KEY (space, fact, role, prefix)
    )",
    "CREATE INDEX cover_prefix_prefix ON {s}.cover_prefix (space, role, prefix)",
    "CREATE INDEX cover_prefix_number ON {s}.cover_prefix (space, role, within, number)
        WHERE number IS NOT NULL",
    "CREATE TABLE {s}.cover_interval (
        space bytea NOT NULL, fact bytea NOT NULL, role bytea NOT NULL, within bytea NOT NULL,
        fork bigint NOT NULL, first bigint NOT NULL, last bigint NOT NULL,
        PRIMARY KEY (space, fact, role, within, first, last)
    )",
    "CREATE INDEX cover_interval_last ON {s}.cover_interval (space, role, within, fork, last)",
    "CREATE INDEX cover_interval_first ON {s}.cover_interval (space, role, within, fork, first)",
    "CREATE TABLE {s}.cover_every (
        space bytea NOT NULL, fact bytea NOT NULL, role bytea NOT NULL,
        PRIMARY KEY (space, fact, role)
    )",
    "CREATE INDEX cover_every_role ON {s}.cover_every (space, role)",
    "CREATE TABLE {s}.appended (
        space bytea NOT NULL, revision bigint NOT NULL, place bigint NOT NULL,
        measure bytea NOT NULL, grouped bytea NOT NULL, time bigint NOT NULL,
        amount bigint NOT NULL, PRIMARY KEY (space, revision, place)
    )",
    "CREATE INDEX appended_group ON {s}.appended (space, measure, grouped, revision, place)",
    "CREATE TABLE {s}.seat_head (
        space bytea NOT NULL, seat bytea NOT NULL, advanced bigint NOT NULL,
        PRIMARY KEY (space, seat)
    )",
];

/// The second migration: what takes no revision.
const BESIDE: &[&str] = &[
    "CREATE TABLE {s}.signal (
        space bytea NOT NULL, signal bytea NOT NULL, about bytea NOT NULL, at bigint NOT NULL,
        value bytea NOT NULL, due bigint, PRIMARY KEY (space, signal, about)
    )",
    "CREATE TABLE {s}.refusal (
        space bytea NOT NULL, code bytea NOT NULL, rule bytea NOT NULL, author bytea NOT NULL,
        count bigint NOT NULL, PRIMARY KEY (space, code, rule, author)
    )",
    "CREATE TABLE {s}.last_able (space bytea PRIMARY KEY, at bigint NOT NULL)",
];

/// The third migration: what is due in every space, by its due time.
const DUE: &[&str] = &["CREATE INDEX fact_due ON {s}.fact (due) WHERE due IS NOT NULL"];

/// The fourth migration: each follower's saved cursor.
const CURSOR: &[&str] = &["CREATE TABLE {s}.cursor (
        space bytea NOT NULL, follower bytea NOT NULL, generation bigint NOT NULL,
        revision bigint NOT NULL, PRIMARY KEY (space, follower)
    )"];

/// The fifth migration: what is due in every space, in the due list's whole order.
const DUE_LIST: &[&str] =
    &["CREATE INDEX fact_due_list ON {s}.fact (due, space, id) WHERE due IS NOT NULL"];

/// The sixth migration: no statement; its rows are `schema::within`'s.
const WITHIN: &[&str] = &[];

/// The seventh migration: what a step carries, and the turns.
const CARRIED: &[&str] = &[
    "CREATE TABLE {s}.served (
        space bytea NOT NULL, seat bytea NOT NULL, place bigint NOT NULL, word bytea NOT NULL,
        fact bytea NOT NULL, PRIMARY KEY (space, seat, place)
    )",
    "CREATE TABLE {s}.worked (
        space bytea NOT NULL, hold bytea NOT NULL, at bigint NOT NULL, PRIMARY KEY (space, hold)
    )",
    "CREATE TABLE {s}.begun (
        space bytea NOT NULL, region bytea NOT NULL, fact bytea NOT NULL,
        PRIMARY KEY (space, region, fact)
    )",
    "CREATE TABLE {s}.counted (
        space bytea NOT NULL, measure bytea NOT NULL, grouped bytea NOT NULL, fact bytea NOT NULL,
        once bytea NOT NULL, since bigint NOT NULL,
        PRIMARY KEY (space, measure, grouped, fact, once)
    )",
    "CREATE INDEX counted_fact ON {s}.counted (space, fact)",
    "CREATE TABLE {s}.turn (
        space bytea NOT NULL, registration bytea NOT NULL, incarnation bigint NOT NULL,
        name bytea NOT NULL, open boolean NOT NULL, written bytea NOT NULL,
        PRIMARY KEY (space, registration, incarnation, name)
    )",
    "CREATE INDEX turn_open ON {s}.turn (space, registration, incarnation, name) WHERE open",
    "CREATE TABLE {s}.turn_fetched (
        space bytea NOT NULL, registration bytea NOT NULL, incarnation bigint NOT NULL,
        name bytea NOT NULL, task bytea NOT NULL, revision bigint NOT NULL, place bigint NOT NULL,
        PRIMARY KEY (space, registration, incarnation, name, task)
    )",
    "CREATE INDEX turn_fetched_task ON {s}.turn_fetched (space, task, revision)",
];

/// Every migration, in the order it is applied, each its statements in order.
pub(crate) const MIGRATIONS: [&[&str]; 7] = [PATH, BESIDE, DUE, CURSOR, DUE_LIST, WITHIN, CARRIED];

/// Returns the version of the schema the store reads: the number of its migrations.
#[must_use]
pub fn version() -> i64 {
    i64::try_from(MIGRATIONS.len()).unwrap_or(i64::MAX)
}

/// Returns a statement's text for the schema given by its quoted name.
pub(crate) fn written(template: &str, quoted: &str) -> String {
    template.replace(SCHEMA, quoted)
}

/// Returns a schema's name as an identifier in a statement's text: in double quotes, each double
/// quote within it doubled, so that no name can end the identifier and nothing it holds is read
/// as a statement.
pub(crate) fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

#[cfg(test)]
mod tests {
    use super::{MIGRATIONS, PATH, SCHEMA, quoted, version, written};

    /// The 64-bit FNV-1a hash of each migration that has landed, in the order of the list.
    ///
    /// A database keeps what its migrations made, so a migration that has landed never changes:
    /// a change to a statement's text, a space or a comment included, changes its hash here and
    /// fails the test that holds it. A migration added at the end of the list adds its hash here.
    const LANDED: [u64; 7] = [
        0xf944_898f_ce21_c1df,
        0x5710_0796_dd96_5342,
        0xd86b_c84f_7a11_9794,
        0x0f0d_aa53_d550_b902,
        0x0e90_7e7d_978e_8692,
        0xcbf2_9ce4_8422_2325,
        0xe213_c492_49cf_c6ec,
    ];

    /// Returns the 64-bit FNV-1a hash of a migration's statements, each followed by a new line.
    fn hashed(statements: &[&str]) -> u64 {
        statements
            .iter()
            .flat_map(|statement| statement.bytes().chain(*b"\n"))
            .fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
            })
    }

    /// A landed migration's statements hash as they did when it landed.
    ///
    /// Scenario: each migration of the store on Postgres, its statements hashed in their order, a
    /// new line after each, beside the hash kept for it when it landed.
    ///
    /// Expected behavior:
    /// - there are as many migrations as hashes kept;
    /// - each migration, by its place in the list, hashes as kept.
    #[test]
    fn a_landed_migration_s_statements_hash_as_they_did_when_it_landed() {
        let now: Vec<(usize, u64)> = MIGRATIONS
            .iter()
            .map(|each| hashed(each))
            .enumerate()
            .collect();
        let kept: Vec<(usize, u64)> = LANDED.into_iter().enumerate().collect();

        assert_eq!(MIGRATIONS.len(), LANDED.len());
        assert_eq!(now, kept);
    }

    /// No migration drops anything, and none makes what lies outside its schema.
    ///
    /// Scenario: every statement of every migration, read for the word that drops, for a name
    /// not written after the schema's, and for the words that make a database, a role, an
    /// extension or a schema, in any case.
    ///
    /// Expected behavior:
    /// - none drops anything;
    /// - every statement names what it makes or writes after the schema;
    /// - none makes a database, a role, an extension or a schema.
    #[test]
    fn no_migration_drops_anything_and_none_makes_what_lies_outside_its_schema() {
        let statements: Vec<String> = MIGRATIONS
            .iter()
            .flat_map(|migration| migration.iter())
            .map(|statement| statement.to_uppercase())
            .collect();
        let outside = ["DATABASE", "ROLE", "EXTENSION", "SCHEMA", "USER"];

        let dropping = statements
            .iter()
            .filter(|text| text.contains("DROP"))
            .count();
        let unnamed = statements
            .iter()
            .filter(|text| !text.contains("{S}."))
            .count();
        let making = statements
            .iter()
            .filter(|text| {
                outside
                    .iter()
                    .any(|word| text.contains(&format!("CREATE {word}")))
            })
            .count();

        assert_eq!(dropping, 0);
        assert_eq!(unnamed, 0);
        assert_eq!(making, 0);
    }

    /// A schema's name is one quoted identifier whatever it holds, and every statement names it.
    ///
    /// Scenario: names that a schema may take: a plain word, one in capitals, one that holds a
    /// double quote and a semicolon, and one that holds a space; then a statement of the first
    /// migration written for the third.
    ///
    /// Expected behavior:
    /// - each is quoted in double quotes, a double quote within it doubled;
    /// - the statement names the quoted schema where the template marks it, and nothing else of
    ///   it changes;
    /// - the store reads version 7, the number of its migrations.
    #[test]
    fn a_schema_s_name_is_one_quoted_identifier_whatever_it_holds_and_every_statement_names_it() {
        let names = ["munus", "Munus", "a\"; DROP TABLE x; --", "two words"];

        let identifiers = names.map(quoted);
        let statement = written(PATH[1], &identifiers[2]);

        assert_eq!(
            identifiers,
            [
                "\"munus\"",
                "\"Munus\"",
                "\"a\"\"; DROP TABLE x; --\"",
                "\"two words\""
            ]
        );
        assert_eq!(
            statement,
            PATH[1].replace(SCHEMA, "\"a\"\"; DROP TABLE x; --\"")
        );
        assert!(statement.starts_with("INSERT INTO \"a\"\"; DROP TABLE x; --\".era"));
        assert_eq!(version(), 7);
    }
}
