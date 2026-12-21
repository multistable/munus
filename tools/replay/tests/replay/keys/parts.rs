// SPDX-License-Identifier: Apache-2.0
//! The floor's parts, each a test of its own: each share of the floor that `floor::shares` gives
//! by the vectors' sizes, replayed on the agreeing driver of `keys`. A part also fails where the
//! questions compared are not those the deciders asked, by kind and by take, as `keys::tally`
//! counts them, which `keys::whole` holds.

use super::{AGREED, agree_over};

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the first part of the floor.
///
/// Scenario: each vector of the floor's first share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_first_part_of_the_floor() {
    assert_eq!(agree_over(0), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the second part of the floor.
///
/// Scenario: each vector of the floor's second share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_second_part_of_the_floor() {
    assert_eq!(agree_over(1), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the third part of the floor.
///
/// Scenario: each vector of the floor's third share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_third_part_of_the_floor() {
    assert_eq!(agree_over(2), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the fourth part of the floor.
///
/// Scenario: each vector of the floor's fourth share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_fourth_part_of_the_floor() {
    assert_eq!(agree_over(3), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the fifth part of the floor.
///
/// Scenario: each vector of the floor's fifth share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_fifth_part_of_the_floor() {
    assert_eq!(agree_over(4), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the sixth part of the floor.
///
/// Scenario: each vector of the floor's sixth share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_sixth_part_of_the_floor() {
    assert_eq!(agree_over(5), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the seventh part of the floor.
///
/// Scenario: each vector of the floor's seventh share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_seventh_part_of_the_floor() {
    assert_eq!(agree_over(6), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the eighth part of the floor.
///
/// Scenario: each vector of the floor's eighth share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_eighth_part_of_the_floor() {
    assert_eq!(agree_over(7), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the ninth part of the floor.
///
/// Scenario: each vector of the floor's ninth share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_ninth_part_of_the_floor() {
    assert_eq!(agree_over(8), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the tenth part of the floor.
///
/// Scenario: each vector of the floor's tenth share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_tenth_part_of_the_floor() {
    assert_eq!(agree_over(9), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the eleventh part of the floor.
///
/// Scenario: each vector of the floor's eleventh share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_eleventh_part_of_the_floor() {
    assert_eq!(agree_over(10), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the twelfth part of the floor.
///
/// Scenario: each vector of the floor's twelfth share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_twelfth_part_of_the_floor() {
    assert_eq!(agree_over(11), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the thirteenth part of the floor.
///
/// Scenario: each vector of the floor's thirteenth share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_thirteenth_part_of_the_floor() {
    assert_eq!(agree_over(12), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the fourteenth part of the floor.
///
/// Scenario: each vector of the floor's fourteenth share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_fourteenth_part_of_the_floor() {
    assert_eq!(agree_over(13), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the fifteenth part of the floor.
///
/// Scenario: each vector of the floor's fifteenth share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_fifteenth_part_of_the_floor() {
    assert_eq!(agree_over(14), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the sixteenth part of the floor.
///
/// Scenario: each vector of the floor's sixteenth share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_sixteenth_part_of_the_floor() {
    assert_eq!(agree_over(15), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the seventeenth part of the floor.
///
/// Scenario: each vector of the floor's seventeenth share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_seventeenth_part_of_the_floor() {
    assert_eq!(agree_over(16), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the eighteenth part of the floor.
///
/// Scenario: each vector of the floor's eighteenth share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_eighteenth_part_of_the_floor() {
    assert_eq!(agree_over(17), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the nineteenth part of the floor.
///
/// Scenario: each vector of the floor's nineteenth share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_nineteenth_part_of_the_floor() {
    assert_eq!(agree_over(18), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the twentieth part of the floor.
///
/// Scenario: each vector of the floor's twentieth share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_twentieth_part_of_the_floor() {
    assert_eq!(agree_over(19), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the twenty-first part of the floor.
///
/// Scenario: each vector of the floor's twenty-first share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_twenty_first_part_of_the_floor() {
    assert_eq!(agree_over(20), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the twenty-second part of the floor.
///
/// Scenario: each vector of the floor's twenty-second share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_twenty_second_part_of_the_floor() {
    assert_eq!(agree_over(21), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the twenty-third part of the floor.
///
/// Scenario: each vector of the floor's twenty-third share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_twenty_third_part_of_the_floor() {
    assert_eq!(agree_over(22), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the twenty-fourth part of the floor.
///
/// Scenario: each vector of the floor's twenty-fourth share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_twenty_fourth_part_of_the_floor() {
    assert_eq!(agree_over(23), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the twenty-fifth part of the floor.
///
/// Scenario: each vector of the floor's twenty-fifth share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_twenty_fifth_part_of_the_floor() {
    assert_eq!(agree_over(24), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the twenty-sixth part of the floor.
///
/// Scenario: each vector of the floor's twenty-sixth share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_twenty_sixth_part_of_the_floor() {
    assert_eq!(agree_over(25), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the twenty-seventh part of the floor.
///
/// Scenario: each vector of the floor's twenty-seventh share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_twenty_seventh_part_of_the_floor() {
    assert_eq!(agree_over(26), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the twenty-eighth part of the floor.
///
/// Scenario: each vector of the floor's twenty-eighth share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_twenty_eighth_part_of_the_floor() {
    assert_eq!(agree_over(27), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the twenty-ninth part of the floor.
///
/// Scenario: each vector of the floor's twenty-ninth share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_twenty_ninth_part_of_the_floor() {
    assert_eq!(agree_over(28), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the thirtieth part of the floor.
///
/// Scenario: each vector of the floor's thirtieth share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_thirtieth_part_of_the_floor() {
    assert_eq!(agree_over(29), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the thirty-first part of the floor.
///
/// Scenario: each vector of the floor's thirty-first share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_thirty_first_part_of_the_floor() {
    assert_eq!(agree_over(30), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the thirty-second part of the floor.
///
/// Scenario: each vector of the floor's thirty-second share, as `floor::shares` parts
/// `spec/passed.txt` by the vectors' sizes, replayed on the kernel's driver; at each step and each
/// read, each question of `Holders`, `Held` and `Overlapping` answered again over the space it was
/// asked of, from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_thirty_second_part_of_the_floor() {
    assert_eq!(agree_over(31), AGREED);
}
