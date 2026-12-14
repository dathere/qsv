use std::env;
#[cfg(feature = "self_update")]
use std::{fs, time::Duration};

use log::log_enabled;
#[cfg(feature = "self_update")]
use sysinfo::System;

use super::get_envvar_flag;
#[cfg(feature = "self_update")]
use super::{
    QSV_KIND, TARGET, create_reqwest_blocking_client, current_exe, default_user_agent, expand_tilde,
};
use crate::{CliError, CliResult};

// how often a background (non-flag) update check is allowed to hit GitHub: ~twice a month
#[cfg(feature = "self_update")]
const UPDATE_CHECK_INTERVAL: Duration = Duration::from_hours(360);

// Upper bound on the bytes self-update will stream for a release asset. The largest
// prebuilt zip was ~450 MB as of 30.0.0, so 1 GiB leaves headroom for growth while still
// stopping a runaway/malicious response from filling the disk.
#[cfg(feature = "self_update")]
const MAX_UPDATE_DOWNLOAD_SIZE: u64 = 1024 * 1024 * 1024;

pub fn init_logger() -> CliResult<(String, flexi_logger::LoggerHandle)> {
    use flexi_logger::{Cleanup, Criterion, FileSpec, Logger, Naming};

    let qsv_log_env = env::var("QSV_LOG_LEVEL").unwrap_or_else(|_| {
        #[cfg(feature = "qsvmcp")]
        {
            "info".to_string()
        }
        #[cfg(not(feature = "qsvmcp"))]
        {
            "off".to_string()
        }
    });
    let qsv_log_dir = env::var("QSV_LOG_DIR").unwrap_or_else(|_| ".".to_string());
    let write_mode = if get_envvar_flag("QSV_LOG_UNBUFFERED") {
        flexi_logger::WriteMode::Direct
    } else {
        flexi_logger::WriteMode::BufferAndFlush
    };

    let logger_handle = Logger::try_with_env_or_str(qsv_log_env);

    match logger_handle {
        Ok(logger) => {
            let logger = logger
                .use_utc()
                .log_to_file(
                    FileSpec::default()
                        .directory(qsv_log_dir)
                        .suppress_timestamp(),
                )
                .write_mode(write_mode)
                .format_for_files(flexi_logger::detailed_format)
                .o_append(true)
                .rotate(
                    Criterion::Size(20_000_000), // 20 mb
                    Naming::Numbers,
                    Cleanup::KeepLogAndCompressedFiles(10, 100),
                )
                .start()?;
            let qsv_args: String = if log_enabled!(log::Level::Info) {
                env::args().skip(1).collect::<Vec<_>>().join(" ")
            } else {
                String::new()
            };
            log::info!("START: {qsv_args}");
            Ok((qsv_args, logger))
        },
        Err(e) => Err(CliError::Other(format!("Failed to initialize logger: {e}"))),
    }
}

/// Turn a `self_update` error into an accurate, actionable message.
///
/// rc.4's `Error` is `#[non_exhaustive]` with structured HTTP variants, so we can
/// distinguish a genuine GitHub rate-limit / auth failure (403/401/429) from a network
/// timeout or connection failure - instead of the old blanket "Github is rate-limiting"
/// message that masked every failure mode (including the fixed pagination-URL 403 bug).
#[cfg(feature = "self_update")]
fn describe_self_update_error(e: &self_update::errors::Error) -> String {
    use self_update::errors::Error;

    match e {
        // 429s, and 403s carrying exhausted-quota/Retry-After headers, arrive as RateLimited;
        // its Display already includes the server-requested wait.
        Error::RateLimited { status, .. } => {
            format!("GitHub is rate-limiting self-update checks (HTTP {status}): {e}")
        },
        Error::Unauthorized { status: 403, .. } => {
            format!("GitHub returned HTTP 403 - likely rate-limiting. Try again in an hour: {e}")
        },
        Error::Unauthorized { status, .. } => {
            format!("GitHub authorization failed (HTTP {status}): {e}")
        },
        Error::HttpStatus { status, .. } => format!("GitHub returned HTTP {status}: {e}"),
        Error::NotFound { .. } => format!("Release not found on GitHub: {e}"),
        Error::DownloadTooLarge { max_bytes, .. } => format!(
            "Release download exceeds the {} MiB self-update size cap; aborted before writing \
             past the cap. Download it manually from https://github.com/dathere/qsv/releases/latest: {e}",
            max_bytes / (1024 * 1024)
        ),
        Error::Transport(_) => {
            format!("Network error reaching GitHub (timeout or connection failure): {e}")
        },
        _ => format!("Self-update check failed: {e}"),
    }
}

#[cfg(feature = "self_update")]
pub fn qsv_check_for_update(
    check_only: bool,
    no_confirm: bool,
    update_all: bool,
) -> Result<bool, String> {
    use self_update::cargo_crate_version;

    if get_envvar_flag("QSV_NO_UPDATE") {
        return Ok(false);
    }

    let bin_name = match current_exe() {
        Ok(pb) => {
            if let Some(fs) = pb.file_stem() {
                fs.to_string_lossy().into_owned()
            } else {
                return fail!("Can't get the exec stem name");
            }
        },
        Err(e) => return fail_format!("Can't get the exec path: {e}"),
    };

    winfo!("Checking GitHub for updates...");

    let curr_version = cargo_crate_version!();
    let releases = match self_update::backends::github::ReleaseList::configure()
        .repo_owner("dathere")
        .repo_name("qsv")
        // the release listing is a small JSON response, so bound it with a short timeout
        // to avoid hanging indefinitely on a stalled connection. Pair with a couple of
        // retries (exponential backoff, per self_update defaults) for transient failures.
        .timeout(Duration::from_secs(20))
        .retries(2)
        .build()
    {
        Ok(releases_list) => match releases_list.fetch() {
            Ok(releases) => releases,
            Err(e) => {
                return fail!(describe_self_update_error(&e));
            },
        },
        Err(e) => {
            return fail!(describe_self_update_error(&e));
        },
    };
    let Some(first_release) = releases.latest() else {
        return fail!("No releases found on GitHub.");
    };
    let latest_release = first_release.version();

    log::info!("Current version: {curr_version} Latest Release: {latest_release}");

    let mut updated = false;
    let Ok(latest_release_sv) = semver::Version::parse(latest_release) else {
        return fail_format!("Can't parse latest release version: {latest_release}");
    };
    let Ok(curr_version_sv) = semver::Version::parse(curr_version) else {
        return fail_format!("Can't parse current version: {curr_version}");
    };

    if update_all && !check_only {
        if !is_release_zip_variant(&bin_name) {
            winfo!(
                "--update-all won't update {bin_name}: it only updates binaries named like the \
                 release zip's (qsv, qsvlite, qsvdp, qsvmcp, qsvpy3NN) in the same directory."
            );
        }
        let result = update_all_variants(
            first_release,
            &latest_release_sv,
            &curr_version_sv,
            no_confirm,
        );
        if let Ok(status_code) = send_hwsurvey(
            &bin_name,
            matches!(result, Ok(true)),
            latest_release,
            curr_version,
            false,
        ) {
            log::info!("HW survey sent. Status code: {status_code}");
        }
        return result;
    }

    if latest_release_sv > curr_version_sv {
        eprintln!("Update {latest_release} available. Current version is {curr_version}.");
        eprintln!("Release notes: https://github.com/dathere/qsv/releases/tag/{latest_release}\n");
        if QSV_KIND.starts_with("prebuilt") && !check_only {
            match self_update::backends::github::Update::configure()
                .repo_owner("dathere")
                .repo_name("qsv")
                .bin_name(&bin_name)
                .show_download_progress(true)
                .show_output(false)
                .no_confirm(no_confirm)
                .current_version(curr_version)
                .verifying_keys([*include_bytes!("../qsv-zipsign-public.key")])
                // NOTE: on the Update builder, timeout() also bounds the multi-MB binary
                // download (a total-request timeout), so use a generous cap here - NOT the
                // short listing timeout - to avoid aborting legitimate slow downloads.
                // retries() only re-attempts before any bytes are streamed to disk.
                .timeout(Duration::from_secs(600))
                .retries(2)
                .max_download_size(MAX_UPDATE_DOWNLOAD_SIZE)
                .build()
            {
                Ok(update_job) => match update_job.update() {
                    Ok(status) => {
                        updated = true;
                        let update_status = format!(
                            "Update successful for {}: `{}`!",
                            bin_name,
                            status.version()
                        );
                        winfo!("{update_status}");
                    },
                    Err(e) => werr!("Update job error: {}", describe_self_update_error(&e)),
                },
                Err(e) => werr!("Update builder error: {}", describe_self_update_error(&e)),
            }
        } else if check_only {
            winfo!("Use the --update option to upgrade {bin_name} to the latest release.");
        } else {
            // we don't want to overwrite manually curated/configured qsv installations.
            // If QSV_KIND is not "prebuilt", just inform the user of the new release, and let them
            // rebuild their qsvs the way they like it, instead of overwriting it with
            // our prebuilt binaries.
            winfo!(
                r"This qsv was {QSV_KIND}. self-update does not work for manually {QSV_KIND} binaries.
If you wish to update to the latest version of qsv, manually install/compile from source.
Self-update only works with prebuilt binaries released on GitHub https://github.com/dathere/qsv/releases/latest"
            );
        }
    } else {
        winfo!("Up to date ({curr_version})... no update required.");
    }

    if !check_only
        && let Ok(status_code) =
            send_hwsurvey(&bin_name, updated, latest_release, curr_version, false)
    {
        log::info!("HW survey sent. Status code: {status_code}");
    }

    Ok(updated)
}

/// Whether a binary's file stem names a variant shipped in the release zip: qsv, qsvlite,
/// qsvdp, qsvmcp, or a qsvpy build such as qsvpy313. Which ones a zip holds varies by
/// target, so installs also check the downloaded zip.
#[cfg(feature = "self_update")]
fn is_release_zip_variant(stem: &str) -> bool {
    match stem.strip_prefix("qsv") {
        Some("" | "lite" | "dp" | "mcp") => true,
        Some(rest) => rest
            .strip_prefix("py")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit())),
        None => false,
    }
}

/// What a qsv binary reports about itself in its `--version` line.
#[cfg(feature = "self_update")]
#[derive(Debug, PartialEq)]
struct VariantInfo {
    version: semver::Version,
    target:  String,
    kind:    String,
}

/// Parse the version, target and `QSV_KIND` out of a `--version` line, e.g.
/// `qsvlite 30.0.0-mimalloc-...-16;... (x86_64-unknown-linux-gnu compiled with Rust 1.100;...)
/// prebuilt`. Feature tokens and the CPU brand can contain spaces and parentheses, so the
/// target is anchored on " compiled with Rust " and the kind on the last ')'.
#[cfg(feature = "self_update")]
fn parse_version_line(line: &str) -> Option<VariantInfo> {
    let line = line.trim();
    let mut tokens = line.split_whitespace();
    tokens.next()?; // binary name
    let version = semver::Version::parse(tokens.next()?.split('-').next()?).ok()?;
    let (before_compiled, _) = line.split_once(" compiled with Rust ")?;
    let target = before_compiled
        .rsplit(char::is_whitespace)
        .next()?
        .trim_start_matches('(');
    let (_, kind) = line.rsplit_once(')')?;
    let kind = kind.trim();
    if target.is_empty() || kind.is_empty() {
        return None;
    }
    Some(VariantInfo {
        version,
        target: target.to_string(),
        kind: kind.to_string(),
    })
}

#[cfg(feature = "self_update")]
fn probe_variant(path: &std::path::Path) -> Option<VariantInfo> {
    let output = std::process::Command::new(path)
        .arg("--version")
        .env("QSV_NO_UPDATE", "1")
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_version_line(String::from_utf8_lossy(&output.stdout).lines().next()?)
}

#[cfg(feature = "self_update")]
fn same_file(a: &std::path::Path, b: &std::path::Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => a == b,
    }
}

/// A binary in the install directory that --update-all will replace.
#[cfg(feature = "self_update")]
#[derive(Debug)]
struct StaleVariant {
    path:      std::path::PathBuf,
    file_name: String,
    is_self:   bool,
    version:   semver::Version,
}

/// Find the release-zip variants in `dir` that are prebuilt for `target` and older than
/// `latest`. The running binary is described by `self_info` instead of being probed.
/// Returns the binaries to update and a note for each one skipped.
#[cfg(feature = "self_update")]
fn find_stale_variants(
    dir: &std::path::Path,
    current_exe: &std::path::Path,
    self_info: &VariantInfo,
    latest: &semver::Version,
    target: &str,
    probe: impl Fn(&std::path::Path) -> Option<VariantInfo>,
) -> (Vec<StaleVariant>, Vec<String>) {
    let mut stale = Vec::new();
    let mut notes = Vec::new();
    let mut file_names: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| {
            name.strip_suffix(env::consts::EXE_SUFFIX)
                .is_some_and(is_release_zip_variant)
        })
        .collect();
    file_names.sort_unstable();
    for file_name in file_names {
        let path = dir.join(&file_name);
        // only regular files: a symlink is typically a package manager's, so leave it alone
        match fs::symlink_metadata(&path) {
            Ok(md) if md.is_file() => {},
            Ok(_) => {
                notes.push(format!("{file_name}: skipped, not a regular file"));
                continue;
            },
            Err(_) => continue,
        }
        let is_self = same_file(&path, current_exe);
        let probed;
        let info = if is_self {
            self_info
        } else if let Some(info) = probe(&path) {
            probed = info;
            &probed
        } else {
            notes.push(format!("{file_name}: skipped, couldn't read its --version"));
            continue;
        };
        if !info.kind.starts_with("prebuilt") {
            notes.push(format!(
                "{file_name}: skipped, it was {} (only prebuilt binaries are updated)",
                info.kind
            ));
        } else if info.target != target {
            notes.push(format!(
                "{file_name}: skipped, it was built for {}, not {target}",
                info.target
            ));
        } else if info.version >= *latest {
            notes.push(format!("{file_name}: already {}", info.version));
        } else {
            stale.push(StaleVariant {
                path,
                file_name,
                is_self,
                version: info.version.clone(),
            });
        }
    }
    (stale, notes)
}

#[cfg(feature = "self_update")]
#[derive(Debug, Default)]
struct InstallOutcome {
    updated:      usize,
    self_updated: bool,
    skipped:      Vec<String>,
    failures:     Vec<String>,
}

/// Replace each stale variant with its copy from the downloaded, signature-verified release
/// zip. A variant the zip doesn't include is skipped. Siblings are installed before the
/// running binary, and one failure doesn't stop the rest.
#[cfg(feature = "self_update")]
fn install_variants(
    archive: &std::path::Path,
    staging: &std::path::Path,
    stale: &[StaleVariant],
) -> InstallOutcome {
    let mut outcome = InstallOutcome::default();
    let in_archive: std::collections::HashSet<String> = match fs::File::open(archive)
        .map_err(|e| e.to_string())
        .and_then(|f| zip::ZipArchive::new(f).map_err(|e| e.to_string()))
    {
        Ok(zip) => zip
            .file_names()
            .filter_map(|name| name.ok().map(std::borrow::Cow::into_owned))
            .collect(),
        Err(e) => {
            outcome
                .failures
                .push(format!("can't read {}: {e}", archive.display()));
            return outcome;
        },
    };
    let ordered = stale
        .iter()
        .filter(|v| !v.is_self)
        .chain(stale.iter().filter(|v| v.is_self));
    for variant in ordered {
        if !in_archive.contains(&variant.file_name) {
            outcome.skipped.push(format!(
                "{}: skipped, this release's zip doesn't include it",
                variant.file_name
            ));
            continue;
        }
        let new_exe = staging.join(&variant.file_name);
        let result = self_update::Extract::from_source(archive)
            .archive(self_update::ArchiveKind::Zip)
            .extract_file(staging, &variant.file_name)
            .map_err(|e| e.to_string())
            .and_then(|()| {
                if variant.is_self {
                    self_replace::self_replace(&new_exe).map_err(|e| e.to_string())
                } else {
                    // extract_file applies the zip entry's mode (or the umask default if it
                    // has none), so carry over the installed binary's permissions, as
                    // self_replace does for the running binary.
                    fs::metadata(&variant.path)
                        .and_then(|meta| fs::set_permissions(&new_exe, meta.permissions()))
                        .map_err(|e| e.to_string())?;
                    self_update::Move::from_source(&new_exe)
                        .to_dest(&variant.path)
                        .map_err(|e| e.to_string())
                }
            });
        match result {
            Ok(()) => {
                outcome.updated += 1;
                outcome.self_updated |= variant.is_self;
            },
            Err(e) => outcome
                .failures
                .push(format!("{}: {e}", variant.path.display())),
        }
    }
    outcome
}

#[cfg(feature = "self_update")]
fn confirm_update_all() -> bool {
    use std::io::Write;
    eprint!("Do you want to continue? [Y/n] ");
    _ = std::io::stderr().flush();
    let mut answer = String::new();
    // a closed stdin (0 bytes read) is not a yes
    if !matches!(std::io::stdin().read_line(&mut answer), Ok(n) if n > 0) {
        return false;
    }
    matches!(answer.trim().to_lowercase().as_str(), "" | "y" | "yes")
}

/// --update-all: update the running binary and the other release-zip variants in its
/// directory from a single download of the release zip. Returns whether the running binary
/// itself was updated.
#[cfg(feature = "self_update")]
fn update_all_variants(
    release: &self_update::update::Release,
    latest: &semver::Version,
    curr_version: &semver::Version,
    no_confirm: bool,
) -> Result<bool, String> {
    let exe = current_exe().map_err(|e| format!("Can't get the exec path: {e}"))?;
    // resolve a symlinked invocation to the real binary and the directory it lives in
    let current_exe = fs::canonicalize(&exe).unwrap_or(exe);
    let Some(dir) = current_exe.parent() else {
        return fail!("Can't get the directory of the qsv binary");
    };
    let self_info = VariantInfo {
        version: curr_version.clone(),
        target:  TARGET.to_string(),
        kind:    QSV_KIND.to_string(),
    };
    let (stale, notes) =
        find_stale_variants(dir, &current_exe, &self_info, latest, TARGET, probe_variant);
    for note in &notes {
        winfo!("  {note}");
    }
    if stale.is_empty() {
        winfo!(
            "No qsv binaries in {} need updating to {latest}.",
            dir.display()
        );
        return Ok(false);
    }

    let asset_name = format!("qsv-{latest}-{TARGET}.zip");
    let Some(asset) = release.assets().iter().find(|a| a.name() == asset_name) else {
        return fail_format!("Release {latest} has no {asset_name} download.");
    };

    eprintln!(
        "\nThese binaries in {} will be updated to {latest}:",
        dir.display()
    );
    for variant in &stale {
        eprintln!("  * {} ({})", variant.file_name, variant.version);
    }
    eprintln!("from one download of {asset_name}.");
    if !no_confirm && !confirm_update_all() {
        winfo!("Update cancelled.");
        return Ok(false);
    }

    // extract in the install directory so the final renames stay on one filesystem; this
    // also fails early, before the download, if the directory isn't writable
    let staging = tempfile::Builder::new()
        .prefix(".qsv-update-all")
        .tempdir_in(dir)
        .map_err(|e| format!("Can't write to {}: {e}", dir.display()))?;
    // the archive goes in the system temp dir, so an interrupted download doesn't leave
    // hundreds of MB beside the binaries
    let download_dir =
        tempfile::tempdir().map_err(|e| format!("Can't create a temp directory: {e}"))?;
    // zipsign binds the signature to the file name, so keep the asset's name
    let archive_path = download_dir.path().join(&asset_name);
    let archive_file = fs::File::create(&archive_path)
        .map_err(|e| format!("Can't create {}: {e}", archive_path.display()))?;
    self_update::Download::from_url(asset.download_url())
        .request_header("Accept", "application/octet-stream")
        .show_download_progress(true)
        .timeout(Duration::from_secs(600))
        .max_download_size(MAX_UPDATE_DOWNLOAD_SIZE)
        .download_to(&archive_file)
        .map_err(|e| format!("Download failed: {}", describe_self_update_error(&e)))?;
    drop(archive_file);
    self_update::verify_signature(
        &archive_path,
        &[*include_bytes!("../qsv-zipsign-public.key")],
    )
    .map_err(|e| format!("Signature verification failed: {e}"))?;

    let outcome = install_variants(&archive_path, staging.path(), &stale);
    for note in &outcome.skipped {
        winfo!("  {note}");
    }
    if outcome.updated > 0 {
        winfo!(
            "Updated {} qsv {} to {latest}.",
            outcome.updated,
            if outcome.updated == 1 {
                "binary"
            } else {
                "binaries"
            }
        );
    }
    if outcome.failures.is_empty() {
        Ok(outcome.self_updated)
    } else {
        fail_format!("Failed to update:\n  {}", outcome.failures.join("\n  "))
    }
}

#[cfg(not(feature = "self_update"))]
pub fn qsv_check_for_update(
    _check_only: bool,
    _no_confirm: bool,
    _update_all: bool,
) -> Result<bool, String> {
    Err("Self-update is disabled in this build.".to_string())
}

/// Background update check, throttled to at most twice a month via a persisted stamp file.
///
/// Used by the no-command screen and the `help` command so they don't hit GitHub on every
/// invocation. The explicit `--update`/`--updatenow` flags bypass this and call
/// `qsv_check_for_update` directly. Best-effort: all errors are swallowed.
#[cfg(feature = "self_update")]
pub fn qsv_check_for_update_throttled() {
    // honor the opt-out BEFORE touching the filesystem
    if get_envvar_flag("QSV_NO_UPDATE") {
        return;
    }

    // stamp lives in the qsv cache dir: QSV_CACHE_DIR override, else ~/.qsv-cache
    let raw = std::env::var("QSV_CACHE_DIR")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "~/.qsv-cache".to_string());
    let Some(cache_dir) = expand_tilde(&raw) else {
        return; // can't resolve home; skip silently
    };

    // create the parent dir so record_check() can persist. If it can't, should_check()
    // would return Ok(true) forever => a check on EVERY startup (worse than no throttle).
    if fs::create_dir_all(&cache_dir).is_err() {
        return;
    }

    let stamp_path = cache_dir.join(".last_update_check");
    let guard =
        self_update::check_interval::UpdateCheckGuard::new(stamp_path, UPDATE_CHECK_INTERVAL);

    // on a genuine IO error reading the stamp, DON'T check (avoid hammering GitHub);
    // a missing/corrupt stamp already yields Ok(true), so first run still checks.
    if guard.should_check().unwrap_or(false) {
        _ = qsv_check_for_update(true, false, false); // best-effort; ignore network errors
        _ = guard.record_check(); // record regardless of outcome => real throttle
    }
}

#[cfg(not(feature = "self_update"))]
pub fn qsv_check_for_update_throttled() {}

// the qsv hwsurvey allows us to keep a better
// track of qsv's usage in the wild, so we can do a
// better job of prioritizing platforms/features we support
// no personally identifiable information is collected
#[cfg(feature = "self_update")]
fn send_hwsurvey(
    bin_name: &str,
    updated: bool,
    latest_release: &str,
    curr_version: &str,
    dry_run: bool,
) -> Result<reqwest::StatusCode, String> {
    use serde_json::json;

    static HW_SURVEY_URL: &str =
        "https://4dhmneehnl.execute-api.us-east-1.amazonaws.com/dev/qsv-hwsurvey";

    let mut sys = System::new();
    sys.refresh_all();
    let total_mem = sys.total_memory();
    let kernel_version =
        sysinfo::System::kernel_version().unwrap_or_else(|| "Unknown kernel".to_string());
    let long_os_version =
        sysinfo::System::long_os_version().unwrap_or_else(|| "Unknown OS version".to_string());
    let cpu_count = sys.cpus().len();
    let physical_cpu_count = sysinfo::System::physical_core_count().unwrap_or_default();
    let cpu_vendor_id = sys.cpus()[0].vendor_id();
    let cpu_brand = sys.cpus()[0].brand().trim();
    let cpu_freq = sys.cpus()[0].frequency();
    let long_id: u128 = std::time::SystemTime::now()
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    // the id doubles as a timestamp
    // we first get number of milliseconds since UNIX EPOCH
    // and then cast to u64 as serde_json cannot serialize u128
    let id: u64 = long_id.try_into().unwrap_or_default();
    let hwsurvey_json = json!(
        {
            "id": id,
            "variant": bin_name,
            "kind": QSV_KIND,
            "ver": if updated { latest_release } else { curr_version },
            "updated": updated,
            "prev_ver": curr_version,
            "cpu_phy_cores": physical_cpu_count,
            "cpu_log_cores": cpu_count,
            "cpu_vendor": cpu_vendor_id,
            "cpu_brand": cpu_brand,
            "cpu_freq": cpu_freq,
            "mem": total_mem,
            "kernel": kernel_version,
            "os": long_os_version,
            "target": TARGET,
        }
    );
    log::debug!("hwsurvey: {hwsurvey_json}");

    let mut survey_done = false;
    let mut status = reqwest::StatusCode::OK;
    if dry_run {
        log::info!("Survey dry run. hw survey compiled successfully, but not sent.");
    } else {
        let client = match create_reqwest_blocking_client(
            Some(default_user_agent()),
            30, // default timeout for hw survey
            None,
        ) {
            Ok(c) => c,
            Err(e) => return fail_format!("Cannot build hw_survey reqwest client: {e}"),
        };

        match client
            .post(HW_SURVEY_URL)
            .body(hwsurvey_json.to_string())
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .header(reqwest::header::HOST, "qsv.rs")
            .send()
        {
            Ok(resp) => {
                log::debug!("hw_survey response sent: {resp:?}");
                status = resp.status();
                survey_done = status.is_success();
            },
            Err(e) => {
                log::warn!("Cannot send hw survey: {e}");
                status = reqwest::StatusCode::BAD_REQUEST;
            },
        }
    }
    if survey_done || dry_run {
        Ok(status)
    } else {
        fail!("hw survey failed.")
    }
}

#[test]
#[cfg(feature = "self_update")]
fn test_hw_survey() {
    // we have this test primarily to exercise the sysinfo module
    assert!(send_hwsurvey("qsv", false, "0.0.2", "0.0.1", true).is_ok());
}

#[test]
#[cfg(feature = "self_update")]
fn test_describe_rate_limited() {
    use self_update::{errors::Error, http_client::HeaderMap};

    let url = "https://api.github.com/repos/dathere/qsv/releases";

    // self_update classifies every 429 as RateLimited, headers or not
    let e = Error::http_status_error(429, url);
    assert!(
        describe_self_update_error(&e)
            .starts_with("GitHub is rate-limiting self-update checks (HTTP 429)")
    );

    // a 403 with an exhausted primary quota is RateLimited too
    let mut headers = HeaderMap::new();
    headers.insert("x-ratelimit-remaining", "0".parse().unwrap());
    let e = Error::http_status_error_with_headers(403, url, &headers);
    assert!(
        describe_self_update_error(&e)
            .starts_with("GitHub is rate-limiting self-update checks (HTTP 403)")
    );

    // a bare 403 stays Unauthorized
    let e = Error::http_status_error(403, url);
    assert!(describe_self_update_error(&e).starts_with("GitHub returned HTTP 403"));
}

#[test]
#[cfg(feature = "self_update")]
fn test_parse_version_line() {
    // a real 30.0.0 line: feature tokens contain a space ("Luau 0.748")
    let line = "qsv 30.0.0-jemalloc-apply;fetch;Luau \
                0.748;polars-0.55.1:py-2.2.0:a7162da;self_update-16-16;51.20 GiB-0 B-42.06 \
                GiB-64.00 GiB (aarch64-apple-darwin compiled with Rust 1.100;macOS 27.3-Darwin \
                27.3.0;Apple M4 Max-16) compiled";
    assert_eq!(
        parse_version_line(line),
        Some(VariantInfo {
            version: semver::Version::new(30, 0, 0),
            target:  "aarch64-apple-darwin".to_string(),
            kind:    "compiled".to_string(),
        })
    );

    // parentheses in the CPU brand must not move the target or kind
    let line = "qsvlite 29.0.0-mimalloc--16-8;1 GiB-0 B-8 GiB-16 GiB (x86_64-pc-windows-msvc \
                compiled with Rust 1.99;Windows 11-26100;Intel(R) Core(TM) i7-8) prebuilt";
    assert_eq!(
        parse_version_line(line),
        Some(VariantInfo {
            version: semver::Version::new(29, 0, 0),
            target:  "x86_64-pc-windows-msvc".to_string(),
            kind:    "prebuilt".to_string(),
        })
    );

    assert_eq!(parse_version_line(""), None);
    assert_eq!(
        parse_version_line("qsv not-a-version (x compiled with Rust 1) prebuilt"),
        None
    );
    assert_eq!(
        parse_version_line("qsv 30.0.0-jemalloc no target here"),
        None
    );
}

#[test]
#[cfg(feature = "self_update")]
fn test_find_stale_variants() {
    let dir = tempfile::tempdir().unwrap();
    let exe = |name: &str| {
        dir.path()
            .join(format!("{name}{}", env::consts::EXE_SUFFIX))
    };
    for name in [
        "qsv",
        "qsvlite",
        "qsvdp",
        "qsvmcp",
        "qsvpy313",
        "qsv_nightly",
    ] {
        fs::write(exe(name), "old").unwrap();
    }
    // not a variant, even though the probe would call it stale
    fs::write(dir.path().join("qsvlite.txt"), "notes").unwrap();
    let target = "x86_64-unknown-linux-gnu";
    let info = |version: &str, target: &str, kind: &str| VariantInfo {
        version: semver::Version::parse(version).unwrap(),
        target:  target.to_string(),
        kind:    kind.to_string(),
    };
    let self_info = info("29.0.0", target, "prebuilt");
    let latest = semver::Version::new(30, 0, 0);
    let probe = |path: &std::path::Path| match path.file_stem().unwrap().to_str().unwrap() {
        "qsvlite" => Some(info("29.0.0", target, "prebuilt")),
        "qsvdp" => Some(info("29.0.0", target, "compiled")),
        "qsvmcp" => Some(info("30.0.0", target, "prebuilt")),
        // everything else (qsvpy313, and qsv_nightly / qsvlite.txt if they were wrongly
        // picked up) reports as stale
        _ => Some(info("29.0.0", target, "prebuilt")),
    };

    let (stale, notes) =
        find_stale_variants(dir.path(), &exe("qsv"), &self_info, &latest, target, probe);
    let names: Vec<_> = stale
        .iter()
        .map(|v| (v.file_name.clone(), v.is_self))
        .collect();
    let suffixed = |name: &str| format!("{name}{}", env::consts::EXE_SUFFIX);
    assert_eq!(
        names,
        [
            (suffixed("qsv"), true),
            (suffixed("qsvlite"), false),
            (suffixed("qsvpy313"), false),
        ]
    );
    assert!(
        notes
            .iter()
            .any(|n| n.contains("qsvdp") && n.contains("compiled"))
    );
    assert!(
        notes
            .iter()
            .any(|n| n.contains("qsvmcp") && n.contains("already 30.0.0"))
    );

    // a binary built for another target is skipped
    let other = "aarch64-unknown-linux-gnu";
    let (stale, notes) =
        find_stale_variants(dir.path(), &exe("qsv"), &self_info, &latest, other, probe);
    assert!(stale.is_empty());
    assert!(
        notes
            .iter()
            .any(|n| n.contains("built for x86_64-unknown-linux-gnu"))
    );
}

#[test]
#[cfg(all(feature = "self_update", unix))]
fn test_find_stale_variants_skips_symlinks() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("real-qsvlite");
    fs::write(&real, "old").unwrap();
    std::os::unix::fs::symlink(&real, dir.path().join("qsvlite")).unwrap();
    let self_info = VariantInfo {
        version: semver::Version::new(30, 0, 0),
        target:  "t".to_string(),
        kind:    "prebuilt".to_string(),
    };
    let probe = |_: &std::path::Path| {
        Some(VariantInfo {
            version: semver::Version::new(29, 0, 0),
            target:  "t".to_string(),
            kind:    "prebuilt".to_string(),
        })
    };
    let (stale, notes) = find_stale_variants(
        dir.path(),
        &dir.path().join("qsv"),
        &self_info,
        &semver::Version::new(30, 0, 0),
        "t",
        probe,
    );
    assert!(stale.is_empty());
    assert!(
        notes
            .iter()
            .any(|n| n.contains("qsvlite") && n.contains("not a regular file"))
    );
}

#[test]
#[cfg(feature = "self_update")]
fn test_install_variants_from_one_zip() {
    use std::io::Write;

    let dir = tempfile::tempdir().unwrap();
    let staging = tempfile::tempdir_in(dir.path()).unwrap();
    let archive = staging.path().join("qsv-30.0.0-test.zip");
    let mut zw = zip::ZipWriter::new(fs::File::create(&archive).unwrap());
    for name in ["qsvlite", "qsvmcp"] {
        // a non-executable mode in the zip must not replace the installed binary's mode
        zw.start_file(
            name,
            zip::write::SimpleFileOptions::default().unix_permissions(0o644),
        )
        .unwrap();
        zw.write_all(format!("new {name}").as_bytes()).unwrap();
    }
    zw.finish().unwrap();

    let variant = |name: &str| StaleVariant {
        path:      dir.path().join(name),
        file_name: name.to_string(),
        is_self:   false,
        version:   semver::Version::new(29, 0, 0),
    };
    fs::write(dir.path().join("qsvlite"), "old").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(
            dir.path().join("qsvlite"),
            fs::Permissions::from_mode(0o750),
        )
        .unwrap();
    }
    fs::write(dir.path().join("qsvdp"), "old").unwrap();
    // a non-empty directory where qsvmcp should go makes its install fail
    fs::create_dir(dir.path().join("qsvmcp")).unwrap();
    fs::write(dir.path().join("qsvmcp").join("keep"), "x").unwrap();

    let outcome = install_variants(
        &archive,
        staging.path(),
        &[variant("qsvdp"), variant("qsvmcp"), variant("qsvlite")],
    );
    // qsvdp isn't in the zip: skipped, not a failure
    assert_eq!(outcome.skipped.len(), 1);
    assert!(outcome.skipped[0].contains("qsvdp"));
    // qsvmcp's failure must not stop qsvlite's update
    assert_eq!(outcome.failures.len(), 1);
    assert!(outcome.failures[0].contains("qsvmcp"));
    assert_eq!(outcome.updated, 1);
    assert!(!outcome.self_updated);
    assert_eq!(
        fs::read_to_string(dir.path().join("qsvlite")).unwrap(),
        "new qsvlite"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(dir.path().join("qsvlite"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o750);
    }
    assert_eq!(fs::read_to_string(dir.path().join("qsvdp")).unwrap(), "old");
}

#[test]
#[cfg(feature = "self_update")]
fn test_is_release_zip_variant() {
    for stem in [
        "qsv", "qsvlite", "qsvdp", "qsvmcp", "qsvpy311", "qsvpy314", "qsvpy4",
    ] {
        assert!(is_release_zip_variant(stem), "{stem}");
    }
    for stem in [
        "qsvpy",
        "qsvpy3a",
        "qsv_nightly",
        "qsvlite_nightly",
        "qsv.pdb",
        "qsvx",
        "xqsv",
        "",
    ] {
        assert!(!is_release_zip_variant(stem), "{stem}");
    }
}
