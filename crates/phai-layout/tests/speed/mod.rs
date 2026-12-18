//! Timing tests that hold whatever else the machine is doing: they check how the time grows,
//! not how long it takes (fixed limits failed while other sessions built).

/// The time grows with the count, not as its square: `run(n)` (its seconds) timed at a
/// quarter of `n` and at `n`: four times the work, about four times the time (the square
/// would be 16); or quick at `n` anyway.
pub fn grows_linearly(n: usize, mut run: impl FnMut(usize) -> f64) {
    let small = run(n / 4);
    let big = run(n);
    assert!(big < small * 8.0 || big < 1.0, "{} items {small} s, {n} items {big} s", n / 4);
}
