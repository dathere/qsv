//! Regression tests for startup allocator tuning (`init_allocator_runtime`).
//!
//! `load_dotenv()` must run before `init_allocator_runtime()` (and before
//! `util::version()` is evaluated during Docopt setup) so a `QSV_NO_ALLOC_TUNING`
//! opt-out configured via the supported `.env` flow is honored at startup
//! (roborev #2717 / #2718). If a future refactor moves dotenv loading back after
//! allocator init, the opt-out test fails.
//!
//! Only the jemalloc and mimalloc builds tune the allocator; under the standard
//! allocator `init_allocator_runtime` is a no-op stub that logs nothing.

#[cfg(any(
    all(feature = "jemallocator", not(feature = "mimalloc")),
    all(feature = "mimalloc", not(feature = "jemallocator"))
))]
use crate::workdir::Workdir;

/// Runs `qsv --list` in `wrk` with logging on and a hermetic allocator environment
/// (only the workdir `.env` may configure tuning), and returns the startup log.
#[cfg(any(
    all(feature = "jemallocator", not(feature = "mimalloc")),
    all(feature = "mimalloc", not(feature = "jemallocator"))
))]
fn startup_log(wrk: &Workdir) -> String {
    // `--list` returns normally so flexi_logger flushes its buffer to disk on exit
    // (`--version` would process::exit and skip the flush). QSV_LOG_LEVEL is set via
    // the process env so logging is on regardless of the .env contents, and the log
    // is written to the cwd (the workdir) by default.
    let mut cmd = wrk.command("--list");
    // Sanitize the inherited environment: tuning settings must come ONLY from the
    // workdir .env, load_dotenv must read the workdir .env (not an inherited
    // QSV_DOTENV_PATH), and the log must land in the workdir cwd (not an inherited
    // QSV_LOG_DIR). An inherited MIMALLOC_PURGE_DELAY would also change the value
    // mimalloc starts with.
    cmd.env_remove("QSV_NO_ALLOC_TUNING")
        .env_remove("QSV_DOTENV_PATH")
        .env_remove("QSV_LOG_DIR")
        .env_remove("MIMALLOC_PURGE_DELAY")
        .env("QSV_LOG_LEVEL", "info");
    // assert_success runs the command and verifies it exited 0 before we inspect
    // the log, so a `--list` failure surfaces as a clear failure rather than an
    // empty/partial log silently failing the later assertion.
    wrk.assert_success(&mut cmd);

    // flexi_logger's `FileSpec::default()` names the log after the running binary, so the
    // file is `<bin>_rCURRENT.log` — `qsv_rCURRENT.log` for the main binary but
    // `qsvlite_rCURRENT.log` / `qsvdp_rCURRENT.log` under the `lite` / `datapusher_plus`
    // feature builds. Derive the name from the binary under test instead of hardcoding `qsv`,
    // otherwise the read silently returns "" in those builds and the assert fails on an empty
    // log. `file_stem()` also drops the `.exe` suffix on Windows.
    let log_name = format!(
        "{}_rCURRENT.log",
        wrk.qsv_bin().file_stem().unwrap().to_string_lossy()
    );
    wrk.read_to_string(&log_name).unwrap_or_default()
}

#[cfg(any(
    all(feature = "jemallocator", not(feature = "mimalloc")),
    all(feature = "mimalloc", not(feature = "jemallocator"))
))]
#[test]
fn alloc_tuning_dotenv_opt_out_honored_at_startup() {
    let wrk = Workdir::new("alloc_tuning_dotenv");
    // Opt-out supplied ONLY via .env (loaded by load_dotenv from the cwd), not the
    // process environment — this is exactly the flow the ordering bug broke.
    wrk.create_from_string(".env", "QSV_NO_ALLOC_TUNING=true\n");

    let log = startup_log(&wrk);
    assert!(
        log.contains("alloc tuning disabled via QSV_NO_ALLOC_TUNING"),
        "expected the .env-configured QSV_NO_ALLOC_TUNING opt-out to be honored at startup \
         (load_dotenv must precede init_allocator_runtime); log was:\n{log}"
    );
    #[cfg(all(feature = "mimalloc", not(feature = "jemallocator")))]
    assert!(
        !log.contains("mimalloc purge_delay:"),
        "QSV_NO_ALLOC_TUNING must leave mimalloc's purge_delay untouched; log was:\n{log}"
    );
}

// The purge_delay option index (15) is hard-coded because libmimalloc-sys has no binding
// for it. Asserting the value read before the override is mimalloc v3's documented 1000 ms
// default catches an index shift in a mimalloc bump.
#[cfg(all(feature = "mimalloc", not(feature = "jemallocator")))]
#[test]
fn alloc_tuning_mimalloc_purge_delay_zeroed() {
    let wrk = Workdir::new("alloc_tuning_mimalloc_default");
    let log = startup_log(&wrk);
    assert!(
        log.contains("mimalloc purge_delay: 1000 -> 0"),
        "expected purge_delay to be read as the 1000 ms default and set to 0; log was:\n{log}"
    );
}

#[cfg(all(feature = "mimalloc", not(feature = "jemallocator")))]
#[test]
fn alloc_tuning_mimalloc_purge_delay_from_dotenv() {
    let wrk = Workdir::new("alloc_tuning_mimalloc_dotenv");
    // mimalloc reads MIMALLOC_* from the process environment before load_dotenv runs, so
    // only qsv's own re-apply makes a .env value take effect.
    wrk.create_from_string(".env", "MIMALLOC_PURGE_DELAY=250\n");
    let log = startup_log(&wrk);
    assert!(
        log.contains("mimalloc purge_delay: 1000 -> 250"),
        "expected the .env MIMALLOC_PURGE_DELAY to be applied; log was:\n{log}"
    );
}
