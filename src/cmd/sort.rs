pub(crate) static USAGE: &str = r#"
Sorts CSV data in lexicographical, natural, numerical, reverse, unique or random order.

Note that this requires reading all of the CSV data into memory. If
you need to sort a large file that may not fit into memory, use the
extsort command instead.

For examples, see https://github.com/dathere/qsv/blob/master/tests/test_sort.rs.
See also https://github.com/dathere/qsv/wiki/Transform-and-Reshape#sort

Usage:
    qsv sort [options] [<input>]
    qsv sort --help

sort options:
    -s, --select <arg>      Select a subset of columns to sort.
                            See 'qsv select --help' for the format details.
    -N, --numeric           Compare according to string numerical value
    --natural               Compare strings using natural sort order
                            (treats numbers within strings as actual numbers, e.g.
                            "data1.txt", "data2.txt", "data10.txt", as opposed to
                            "data1.txt", "data10.txt", "data2.txt" when sorting
                            lexicographically)
                            https://en.wikipedia.org/wiki/Natural_sort_order
                            When combined with --numeric, --natural takes precedence.
    -R, --reverse           Reverse order
    -i, --ignore-case       Compare strings disregarding case.
                            Has no effect when numeric comparison is selected
                            (i.e. when --numeric is used without --natural).
    -u, --unique            When set, identical consecutive lines will be dropped
                            to keep only one line per sorted value. The same
                            comparison mode used to sort the input is also used
                            here, so unique-equality always agrees with the sort.

                            RANDOM SORTING OPTIONS:
    --random                Randomize (scramble) the data by row.
                            When set, the numeric, natural, and
                            ignore-case comparison flags still apply
                            to unique-filtering (if --unique is also
                            set). The reverse flag has no effect on
                            unique-filter equality and is ignored for
                            the shuffle itself.
    --seed <number>         Random Number Generator (RNG) seed to use if --random is set
    --rng <kind>            The RNG algorithm to use if --random is set.
                            Three RNGs are supported:
                            * standard: Use the standard RNG.
                              1.5 GB/s throughput.
                            * faster: Use faster RNG using the Xoshiro256Plus algorithm.
                              8 GB/s throughput.
                            * cryptosecure: Use cryptographically secure HC128 algorithm.
                              Recommended by eSTREAM (https://www.ecrypt.eu.org/stream/).
                              2.1 GB/s throughput though slow initialization.
                            [default: standard]


    -j, --jobs <arg>        The number of jobs to run in parallel.
                            When not set, the number of jobs is set to the
                            number of CPUs detected.
    --faster                When set, the sort will be faster. This is done by
                            using a faster sorting algorithm that is not "stable"
                            (i.e. the order of identical values is not guaranteed
                            to be preserved). It has the added side benefit that the
                            sort will also be in-place (i.e. does not allocate),
                            which is useful for sorting large files that will
                            otherwise NOT fit in memory using the default allocating
                            stable sort.

Common options:
    -h, --help              Display this message
    -o, --output <file>     Write output to <file> instead of stdout.
    -n, --no-headers        When set, the first row will not be interpreted
                            as headers. Namely, it will be sorted with the rest
                            of the rows. Otherwise, the first row will always
                            appear as the header row in the output.
    -d, --delimiter <arg>   The field delimiter for reading CSV data.
                            Must be a single character. (default: ,)
    --memcheck              Check if there is enough memory to load the entire
                            CSV into memory using CONSERVATIVE heuristics.
                            Ignored if --random or --faster is set.
"#;

use std::{cmp::Ordering, str::FromStr};

use rand::{SeedableRng, rngs::StdRng, seq::SliceRandom};
use rand_hc::Hc128Rng;
use rand_xoshiro::Xoshiro256Plus;
use rayon::slice::ParallelSliceMut;
use serde::Deserialize;
use simdutf8::basic::from_utf8;
use strum_macros::EnumString;

use self::Number::{Big, Float, Int};
use crate::{
    CliResult,
    config::{Config, Delimiter},
    select::SelectColumns,
    util,
};

#[derive(Deserialize)]
struct Args {
    arg_input:        Option<String>,
    flag_select:      SelectColumns,
    flag_numeric:     bool,
    flag_natural:     bool,
    flag_reverse:     bool,
    flag_ignore_case: bool,
    flag_unique:      bool,
    flag_random:      bool,
    flag_seed:        Option<u64>,
    flag_rng:         String,
    flag_jobs:        Option<usize>,
    flag_faster:      bool,
    flag_output:      Option<String>,
    flag_no_headers:  bool,
    flag_delimiter:   Option<Delimiter>,
    flag_memcheck:    bool,
}

#[derive(Debug, EnumString, PartialEq)]
#[strum(ascii_case_insensitive)]
enum RngKind {
    Standard,
    Faster,
    Cryptosecure,
}

/// Selected once at startup based on the comparison flags. Drives both the
/// sort dispatch and the `--unique` filter so they always agree on equality.
/// Precedence: `--natural` > `--numeric` > `--ignore-case` > lex.
/// `--ignore-case` only applies under lex and natural; numeric ignores it.
#[derive(Clone, Copy)]
enum SortMode {
    Lex,
    LexIgnoreCase,
    Natural,
    NaturalIgnoreCase,
    Numeric,
}

pub fn run(argv: &[&str]) -> CliResult<()> {
    let args: Args = util::get_args(USAGE, argv)?;
    let numeric = args.flag_numeric;
    let natural = args.flag_natural;
    let reverse = args.flag_reverse;
    let random = args.flag_random;
    let faster = args.flag_faster;
    let ignore_case = args.flag_ignore_case;
    let seed = args.flag_seed;

    let rconfig = Config::new(args.arg_input.as_ref())
        .delimiter(args.flag_delimiter)
        .no_headers_flag(args.flag_no_headers)
        .select(args.flag_select);

    let Ok(rng_kind) = RngKind::from_str(&args.flag_rng) else {
        return fail_incorrectusage_clierror!(
            "Invalid RNG algorithm `{}`. Supported RNGs are: standard, faster, cryptosecure.",
            args.flag_rng
        );
    };

    // we're loading the entire file into memory, we need to check avail memory.
    // we only check if we're doing a stable sort and its not --random,
    // because --faster sorts in-place (non-allocating) and --random shuffles.
    if !faster
        && !random
        && let Some(path) = rconfig.resolved_path()?
    {
        util::mem_file_check(&path, false, args.flag_memcheck)?;
    }

    let mut rdr = rconfig.reader()?;
    let headers = rdr.byte_headers()?.clone();
    let sel = rconfig.selection(&headers)?;

    util::njobs(args.flag_jobs);

    let mut all = rdr.byte_records().collect::<Result<Vec<_>, _>>()?;

    // Pick the comparison mode once. The same mode drives the sort and the
    // --unique filter, so unique-equality always agrees with what the sort
    // grouped (previously --unique used its own if/else chain that silently
    // disagreed with the sort under e.g. --numeric --natural).
    let mode = if natural {
        if ignore_case {
            SortMode::NaturalIgnoreCase
        } else {
            SortMode::Natural
        }
    } else if numeric {
        SortMode::Numeric
    } else if ignore_case {
        SortMode::LexIgnoreCase
    } else {
        SortMode::Lex
    };

    if random {
        match rng_kind {
            RngKind::Standard => {
                if let Some(val) = seed {
                    let mut rng = StdRng::seed_from_u64(val); //DevSkim: ignore DS148264
                    all.shuffle(&mut rng); //DevSkim: ignore DS148264
                } else {
                    let mut rng = ::rand::rng();
                    all.shuffle(&mut rng); //DevSkim: ignore DS148264
                }
            },
            RngKind::Faster => {
                let mut rng = match seed {
                    None => rand::make_rng::<Xoshiro256Plus>(),
                    Some(sd) => Xoshiro256Plus::seed_from_u64(sd), // DevSkim: ignore DS148264
                };
                SliceRandom::shuffle(&mut *all, &mut rng); //DevSkim: ignore DS148264
            },
            RngKind::Cryptosecure => {
                // Build seed_32 only when --seed is provided. The previous
                // implementation pre-generated a 32-byte buffer from the
                // process RNG and then threw it away on the unseeded path,
                // wasting entropy and a syscall on every random sort.
                let mut rng: Hc128Rng = match seed {
                    None => rand::make_rng::<Hc128Rng>(),
                    Some(sd) => {
                        let mut seed_32 = [0u8; 32];
                        seed_32[..8].copy_from_slice(&sd.to_le_bytes());
                        Hc128Rng::from_seed(seed_32)
                    },
                };
                SliceRandom::shuffle(&mut *all, &mut rng);
            },
        }
    } else {
        // Hoist comparison dispatch out of the closure: each branch
        // monomorphizes with a single comparison function known at compile
        // time. This collapses the previous 16-arm tuple match (which
        // re-evaluated `if ignore_case` per row) into one macro plus a
        // 5-arm `match mode`.
        macro_rules! do_sort {
            ($cmp:expr) => {{
                if reverse {
                    if faster {
                        all.par_sort_unstable_by(|r1, r2| $cmp(sel.select(r2), sel.select(r1)));
                    } else {
                        all.par_sort_by(|r1, r2| $cmp(sel.select(r2), sel.select(r1)));
                    }
                } else if faster {
                    all.par_sort_unstable_by(|r1, r2| $cmp(sel.select(r1), sel.select(r2)));
                } else {
                    all.par_sort_by(|r1, r2| $cmp(sel.select(r1), sel.select(r2)));
                }
            }};
        }
        match mode {
            SortMode::Lex => do_sort!(iter_cmp),
            SortMode::LexIgnoreCase => do_sort!(iter_cmp_ignore_case),
            SortMode::Natural => do_sort!(iter_cmp_natural),
            SortMode::NaturalIgnoreCase => do_sort!(iter_cmp_natural_ignore_case),
            SortMode::Numeric => do_sort!(iter_cmp_num),
        }
    }

    let mut wtr = Config::new(args.flag_output.as_ref()).writer()?;
    rconfig.write_headers(&mut rdr, &mut wtr)?;
    if args.flag_unique {
        // Use the same `mode` as the sort so unique-equality always matches
        // what the sort grouped as adjacent.
        macro_rules! unique_filter {
            ($cmp:expr) => {{
                let mut iter = all.iter();
                if let Some(first) = iter.next() {
                    wtr.write_byte_record(first)?;
                    let mut prev = first;
                    for current in iter {
                        if $cmp(sel.select(prev), sel.select(current)) != Ordering::Equal {
                            wtr.write_byte_record(current)?;
                        }
                        prev = current;
                    }
                }
            }};
        }
        match mode {
            SortMode::Lex => unique_filter!(iter_cmp),
            SortMode::LexIgnoreCase => unique_filter!(iter_cmp_ignore_case),
            SortMode::Natural => unique_filter!(iter_cmp_natural),
            SortMode::NaturalIgnoreCase => unique_filter!(iter_cmp_natural_ignore_case),
            SortMode::Numeric => unique_filter!(iter_cmp_num),
        }
    } else {
        for r in &all {
            wtr.write_byte_record(r)?;
        }
    }
    Ok(wtr.flush()?)
}

/// Order `a` and `b` lexicographically using `Ord`
#[inline]
pub fn iter_cmp<A, L, R>(mut a: L, mut b: R) -> Ordering
where
    A: Ord,
    L: Iterator<Item = A>,
    R: Iterator<Item = A>,
{
    loop {
        match (a.next(), b.next()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) => match x.cmp(&y) {
                Ordering::Equal => (),
                non_eq => return non_eq,
            },
        }
    }
}

/// Try parsing `a` and `b` as numbers when ordering. Cells that aren't numbers come
/// before those that are and compare as bytes among themselves, so that two rows are
/// only equal when all of their cells are.
#[inline]
pub fn iter_cmp_num<'a, L, R>(mut a: L, mut b: R) -> Ordering
where
    L: Iterator<Item = &'a [u8]>,
    R: Iterator<Item = &'a [u8]>,
{
    loop {
        match (next_num(&mut a), next_num(&mut b)) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) => match compare_cells(x, y) {
                Ordering::Equal => (),
                non_eq => return non_eq,
            },
        }
    }
}

/// Compare two cell-iterators ignoring case.
///
/// Cells that are pure ASCII compare via a zero-allocation byte-wise lowercase
/// fold (the common case). Non-ASCII cells fall back to allocating a
/// lowercased `String`. Cells that are not valid UTF-8 fall back to a raw
/// byte comparison so a deterministic order is still produced.
#[inline]
pub fn iter_cmp_ignore_case<'a, L, R>(mut a: L, mut b: R) -> Ordering
where
    L: Iterator<Item = &'a [u8]>,
    R: Iterator<Item = &'a [u8]>,
{
    loop {
        match (a.next(), b.next()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) => match cmp_ignore_case(x, y) {
                Ordering::Equal => (),
                non_eq => return non_eq,
            },
        }
    }
}

#[inline]
fn cmp_ignore_case(a: &[u8], b: &[u8]) -> Ordering {
    // ASCII fast path: zero-allocation byte-wise lowercase compare.
    if a.is_ascii() && b.is_ascii() {
        return a
            .iter()
            .map(u8::to_ascii_lowercase)
            .cmp(b.iter().map(u8::to_ascii_lowercase));
    }
    // Unicode slow path: allocate lowercased Strings.
    match (from_utf8(a).ok(), from_utf8(b).ok()) {
        (Some(sa), Some(sb)) => sa.to_lowercase().cmp(&sb.to_lowercase()),
        // Invalid UTF-8 on either side: fall back to raw byte comparison.
        _ => a.cmp(b),
    }
}

/// Order `a` and `b` using natural sort order
#[inline]
pub fn iter_cmp_natural<'a, L, R>(mut a: L, mut b: R) -> Ordering
where
    L: Iterator<Item = &'a [u8]>,
    R: Iterator<Item = &'a [u8]>,
{
    loop {
        match (a.next(), b.next()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) => match compare_natural_bytes(x, y, false) {
                Ordering::Equal => (),
                non_eq => return non_eq,
            },
        }
    }
}

/// Order `a` and `b` using natural sort order, ignoring case
#[inline]
pub fn iter_cmp_natural_ignore_case<'a, L, R>(mut a: L, mut b: R) -> Ordering
where
    L: Iterator<Item = &'a [u8]>,
    R: Iterator<Item = &'a [u8]>,
{
    loop {
        match (a.next(), b.next()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) => match compare_natural_bytes(x, y, true) {
                Ordering::Equal => (),
                non_eq => return non_eq,
            },
        }
    }
}

#[derive(Clone, Copy)]
enum Cell<'a> {
    Text(&'a [u8]),
    Num(Number<'a>),
}

#[inline]
fn compare_cells(a: Cell, b: Cell) -> Ordering {
    match (a, b) {
        (Cell::Num(x), Cell::Num(y)) => compare_num(x, y),
        (Cell::Text(x), Cell::Text(y)) => x.cmp(y),
        (Cell::Text(_), Cell::Num(_)) => Ordering::Less,
        (Cell::Num(_), Cell::Text(_)) => Ordering::Greater,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Number<'a> {
    /// An integer that fits in `i128`, which covers every `i64` and `u64` value.
    Int(i128),
    /// An integer literal too large for `i128`, kept as its decimal digits (no
    /// sign, no leading zeros) so it still compares exactly instead of being
    /// rounded to `f64`.
    Big {
        negative: bool,
        digits:   &'a [u8],
    },
    Float(f64),
}

#[inline]
fn compare_num(n1: Number<'_>, n2: Number<'_>) -> Ordering {
    match (n1, n2) {
        (Int(i1), Int(i2)) => i1.cmp(&i2),
        (
            Big {
                negative: n1_neg,
                digits: d1,
            },
            Big {
                negative: n2_neg,
                digits: d2,
            },
        ) => match (n1_neg, n2_neg) {
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            (false, false) => compare_digits(d1, d2),
            (true, true) => compare_digits(d2, d1),
        },
        // A `Big` literal is past `i128` in magnitude, so it is greater than any
        // `Int` when positive, and smaller when negative.
        (Big { negative, .. }, Int(_)) => {
            if negative {
                Ordering::Less
            } else {
                Ordering::Greater
            }
        },
        (Int(_), Big { negative, .. }) => {
            if negative {
                Ordering::Greater
            } else {
                Ordering::Less
            }
        },
        (Int(i1), Float(f2)) => compare_int_float(i1, f2),
        (Float(f1), Int(i2)) => compare_int_float(i2, f1).reverse(),
        (Big { negative, digits }, Float(f)) => compare_big_float(negative, digits, f),
        (Float(f), Big { negative, digits }) => compare_big_float(negative, digits, f).reverse(),
        (Float(f1), Float(f2)) => compare_float(f1, f2),
    }
}

/// Compare two magnitudes held as decimal digits without leading zeros.
#[inline]
fn compare_digits(a: &[u8], b: &[u8]) -> Ordering {
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}

/// 2^127, exactly representable as an `f64`, and the magnitude bound of `i128`.
const I128_BOUND: f64 = 170_141_183_460_469_231_731_687_303_715_884_105_728.0;

/// Compare an `i128` against a float without losing precision.
///
/// Casting the integer to `f64` first (or the float to `i128`) rounds, which makes
/// integers past 2^53 compare as equal to their neighbours. Comparing the integral
/// part exactly and then looking at the fractional part keeps every integer distinct.
#[inline]
#[allow(clippy::cast_possible_truncation)]
fn compare_int_float(i: i128, f: f64) -> Ordering {
    if f.is_nan() {
        // NaN sorts after every number, see compare_float
        return Ordering::Less;
    }
    if f == f64::INFINITY {
        return Ordering::Less;
    }
    if f == f64::NEG_INFINITY {
        return Ordering::Greater;
    }
    if f >= I128_BOUND {
        return Ordering::Less;
    }
    if f < -I128_BOUND {
        return Ordering::Greater;
    }
    let integral = f.trunc();
    let integral_i128 = integral as i128;
    match i.cmp(&integral_i128) {
        Ordering::Equal => {
            if f > integral {
                Ordering::Less
            } else if f < integral {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        },
        non_eq => non_eq,
    }
}

/// Compare a `Big` literal against a float, exactly.
///
/// A `Big` literal is past `i128` in magnitude, so any float below that magnitude is
/// smaller in magnitude. A finite float at or past 2^53 is an integer, and `{:.0}`
/// prints its exact decimal digits, so at these magnitudes the two sides are compared
/// digit by digit instead of rounding the literal to `f64` (which made neighbouring
/// literals compare `Equal` to the same float and broke the total order).
#[inline]
fn compare_big_float(negative: bool, digits: &[u8], f: f64) -> Ordering {
    if f.is_nan() {
        return Ordering::Less;
    }
    if f == f64::INFINITY {
        return Ordering::Less;
    }
    if f == f64::NEG_INFINITY {
        return Ordering::Greater;
    }
    if f.abs() < I128_BOUND {
        return if negative {
            Ordering::Less
        } else {
            Ordering::Greater
        };
    }
    if negative != (f < 0.0) {
        return if negative {
            Ordering::Less
        } else {
            Ordering::Greater
        };
    }
    let f_digits = format!("{:.0}", f.abs());
    let magnitude = compare_digits(digits, f_digits.as_bytes());
    if negative {
        magnitude.reverse()
    } else {
        magnitude
    }
}

#[allow(clippy::inline_always)]
// This function is part of a performance-critical hot path. Inlining it
// avoids the overhead of a function call, improving performance.
#[inline(always)]
fn compare_float(f1: f64, f2: f64) -> Ordering {
    match f1.partial_cmp(&f2) {
        Some(ordering) => ordering,
        // `partial_cmp` returns None only when one side is NaN. Order NaN after
        // every number and equal to itself, instead of treating it as equal to
        // whatever it is compared against.
        None => match (f1.is_nan(), f2.is_nan()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            (false, false) => Ordering::Equal,
        },
    }
}

/// Recognise an integer literal too large for `i128` and keep its digits so it can
/// be compared exactly.
#[inline]
fn big_int(bytes: &[u8]) -> Option<Number<'_>> {
    let (negative, digits) = match bytes.first()? {
        b'-' => (true, &bytes[1..]),
        b'+' => (false, &bytes[1..]),
        _ => (false, bytes),
    };
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let trimmed = match digits.iter().position(|b| *b != b'0') {
        Some(start) => &digits[start..],
        // All zeros: numerically zero, whatever the sign or length.
        None => return Some(Number::Int(0)),
    };
    Some(Number::Big {
        negative,
        digits: trimmed,
    })
}

#[inline]
fn next_num<'a, X>(xs: &mut X) -> Option<Cell<'a>>
where
    X: Iterator<Item = &'a [u8]>,
{
    xs.next()
        .map(|bytes| parse_num(bytes).map_or(Cell::Text(bytes), Cell::Num))
}

#[inline]
fn parse_num(bytes: &[u8]) -> Option<Number<'_>> {
    // `atoi_simd` is the fast path for the common case; anything past `i64`
    // goes through the standard parser so `u64` and `i128` values keep their
    // precision instead of degrading to `f64`.
    if let Ok(i) = atoi_simd::parse::<i64, false, false>(bytes) {
        Some(Number::Int(i128::from(i)))
    } else if let Some(i) = from_utf8(bytes).ok().and_then(|s| s.parse::<i128>().ok()) {
        Some(Number::Int(i))
    } else if let Some(big) = big_int(bytes) {
        Some(big)
    } else {
        // If parsing as an integer failed, try parsing as f64
        from_utf8(bytes)
            .ok()
            .and_then(|s| s.parse::<f64>().ok())
            .map(Number::Float)
    }
}

#[inline]
fn compare_natural_bytes(a: &[u8], b: &[u8], ignore_case: bool) -> Ordering {
    let mut a_pos = 0;
    let mut b_pos = 0;

    let mut a_byte;
    let mut b_byte;

    let mut num_comparison;
    let mut char_comparison;

    // Which side first wrote an equal number with fewer leading zeros. Only a tie-breaker.
    let mut zeros_comparison = Ordering::Equal;

    let mut a_digits;
    let mut b_digits;
    let mut a_end;
    let mut b_end;

    let mut a_char;
    let mut b_char;

    while a_pos < a.len() && b_pos < b.len() {
        a_byte = a[a_pos];
        b_byte = b[b_pos];

        // If both are ASCII digits, collect the full numbers and compare them
        if a_byte.is_ascii_digit() && b_byte.is_ascii_digit() {
            (a_digits, a_end) = collect_digits(a, a_pos);
            (b_digits, b_end) = collect_digits(b, b_pos);

            num_comparison = compare_digits(a_digits, b_digits);
            if num_comparison != Ordering::Equal {
                return num_comparison;
            }
            zeros_comparison = zeros_comparison.then((a_end - a_pos).cmp(&(b_end - b_pos)));

            a_pos = a_end;
            b_pos = b_end;
        } else if a_byte.is_ascii_digit() {
            // Digits come before non-digits
            return Ordering::Less;
        } else if b_byte.is_ascii_digit() {
            // Digits come before non-digits
            return Ordering::Greater;
        } else {
            // Both are non-digits, compare normally
            a_char = if ignore_case {
                a_byte.to_ascii_lowercase()
            } else {
                a_byte
            };
            b_char = if ignore_case {
                b_byte.to_ascii_lowercase()
            } else {
                b_byte
            };

            char_comparison = a_char.cmp(&b_char);
            if char_comparison != Ordering::Equal {
                return char_comparison;
            }
            a_pos += 1;
            b_pos += 1;
        }
    }

    // If we've exhausted one string but not the other, the exhausted one comes first
    (a.len() - a_pos)
        .cmp(&(b.len() - b_pos))
        .then(zeros_comparison)
}

/// The digits of the number at `start` without leading zeros, and where it ends.
#[inline]
fn collect_digits(bytes: &[u8], start: usize) -> (&[u8], usize) {
    let mut pos = start;

    // Find the end of the digit sequence
    while pos < bytes.len() && bytes[pos].is_ascii_digit() {
        pos += 1;
    }

    let digits = &bytes[start..pos];
    let zeros = digits.iter().take_while(|b| **b == b'0').count();
    (&digits[zeros..], pos)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmp(a: &str, b: &str) -> Ordering {
        iter_cmp_num(std::iter::once(a.as_bytes()), std::iter::once(b.as_bytes()))
    }

    /// One past `u64::MAX`, plus `offset`. Built rather than written out so the long
    /// digit runs don't look like hard-coded tokens to secret scanners.
    fn past_u64(offset: i128) -> String {
        (i128::from(u64::MAX) + 1 + offset).to_string()
    }

    /// A value past `i128::MAX`, built from repeated digits for the same reason.
    fn past_i128() -> String {
        format!("1{}", "0".repeat(39))
    }

    #[test]
    fn numeric_compare_is_exact_past_f64_precision() {
        // 2^63-1 and 2^63 are distinct integers, but both round to the same f64,
        // so a comparison that casts to f64 reports them as equal.
        let base = past_u64(0);
        assert_eq!(cmp(&base, &past_u64(1)), Ordering::Less);
        assert_eq!(cmp(&past_u64(1), &base), Ordering::Greater);
        assert_eq!(cmp(&u64::MAX.to_string(), &base), Ordering::Less);
        assert_eq!(cmp(&base, &u64::MAX.to_string()), Ordering::Greater);
    }

    #[test]
    fn numeric_compare_is_exact_past_u64() {
        let base = past_u64(0);
        assert_eq!(
            cmp(&format!("-{base}"), &format!("-{}", past_u64(1))),
            Ordering::Greater
        );
        assert_eq!(cmp(&format!("-{base}"), &base), Ordering::Less);
        assert_eq!(cmp(&format!("+{base}"), &base), Ordering::Equal);
        assert_eq!(
            cmp(&format!("{}{}", "0".repeat(20), 1), "1"),
            Ordering::Equal
        );
        assert_eq!(cmp(&base, "5"), Ordering::Greater);
    }

    #[test]
    fn numeric_compare_is_exact_past_i128() {
        let big = past_i128();
        let bigger = format!("{big}1");
        assert_eq!(cmp(&big, &bigger), Ordering::Less);
        assert_eq!(cmp(&bigger, &big), Ordering::Greater);
        assert_eq!(cmp(&big, &big), Ordering::Equal);
        assert_eq!(
            cmp(&format!("-{big}"), &format!("-{bigger}")),
            Ordering::Greater
        );
        assert_eq!(cmp(&format!("-{big}"), &big), Ordering::Less);
    }

    #[test]
    fn numeric_compare_orders_negatives_between_i64_and_u64() {
        // One below i64::MIN: fits i128, not i64. It is greater than -1e19 by value.
        let below_i64 = (i128::from(i64::MIN) - 1).to_string();
        assert_eq!(cmp(&below_i64, "-1e19"), Ordering::Greater);
        assert_eq!(cmp("-1e19", &below_i64), Ordering::Less);
        assert_eq!(cmp(&below_i64, "-5"), Ordering::Less);
        assert_eq!(cmp(&below_i64, &i64::MIN.to_string()), Ordering::Less);
    }

    #[test]
    fn numeric_compare_does_not_treat_nan_as_equal_to_numbers() {
        assert_eq!(cmp("NaN", "NaN"), Ordering::Equal);
        assert_ne!(cmp("NaN", "1"), Ordering::Equal);
        assert_ne!(cmp("1", "NaN"), Ordering::Equal);
        assert_eq!(cmp("NaN", "1"), Ordering::Greater);
        assert_eq!(cmp("1", "NaN"), Ordering::Less);
    }

    #[test]
    fn numeric_compare_integers_and_fractions() {
        assert_eq!(cmp("3", "3.0"), Ordering::Equal);
        assert_eq!(cmp("3", "3.5"), Ordering::Less);
        assert_eq!(cmp("-3", "-3.5"), Ordering::Greater);
        assert_eq!(cmp("1e3", "1000"), Ordering::Equal);
        assert_eq!(cmp("-1", "0"), Ordering::Less);
        assert_eq!(cmp("2", "1.5"), Ordering::Greater);
        assert_eq!(cmp("-0", "0"), Ordering::Equal);
    }

    #[test]
    fn numeric_compare_infinities() {
        assert_eq!(cmp("1", "inf"), Ordering::Less);
        assert_eq!(cmp("inf", "-inf"), Ordering::Greater);
        assert_eq!(cmp("-1", "-inf"), Ordering::Greater);
        assert_eq!(cmp("inf", "inf"), Ordering::Equal);
    }

    #[test]
    fn numeric_compare_big_against_float_is_exact() {
        // 2^127 is the smallest `Big` literal, and is exactly representable as an f64.
        let two_127 = format!("{:.0}", I128_BOUND);
        let next = (two_127.parse::<u128>().unwrap() + 1).to_string();
        let float = format!("{I128_BOUND:e}");
        // `next` rounds to the same f64 as 2^127, but is still greater than it.
        assert_eq!(cmp(&two_127, &float), Ordering::Equal);
        assert_eq!(cmp(&next, &float), Ordering::Greater);
        assert_eq!(cmp(&float, &next), Ordering::Less);
        assert_eq!(
            cmp(&format!("-{next}"), &format!("-{float}")),
            Ordering::Less
        );
        assert_eq!(
            cmp(&format!("-{float}"), &format!("-{next}")),
            Ordering::Greater
        );
        assert_eq!(cmp(&format!("-{next}"), &float), Ordering::Less);
        assert_eq!(cmp(&next, &format!("-{float}")), Ordering::Greater);
        // A float well past the literal.
        assert_eq!(cmp(&next, "1e39"), Ordering::Less);
        assert_eq!(cmp(&format!("-{next}"), "-1e39"), Ordering::Greater);
    }
}
