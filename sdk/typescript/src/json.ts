// SPDX-License-Identifier: Apache-2.0
/** A value of JSON, as the wire carries one where its schema leaves the value open. */

/** A value of JSON: a constant, a number, a text, a list of values, or an object of them. */
export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };
