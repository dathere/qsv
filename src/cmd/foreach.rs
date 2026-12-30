pub(crate) static USAGE: &str = r#"
Execute a shell command once per record in a given CSV file.

NOTE: Windows users are recommended to use Git Bash as their terminal when
running this command. Download it from https://git-scm.com/downloads. When installing,
be sure to select "Use Git from the Windows Command Prompt" to ensure that the
necessary Unix tools are available in the terminal.

WARNING: This command can be dangerous. Be careful when using it with
untrusted input.

Or per @thadguidry: 😉
Please ensure when using foreach to use trusted arguments, variables, scripts, etc.
If you don't do due diligence and blindly use untrusted parts... foreach can indeed
become a footgun and possibly fry your computer, eat your lunch, and expose an entire
datacenter to a cancerous virus in your unvetted batch file you grabbed from some
stranger on the internet that runs...FOR EACH LINE in your CSV file. GASP!"

Examples:

Delete all files whose filenames are listed in the filename column:

  $ qsv foreach filename 'rm {}' assets.csv

Execute a command that outputs CSV once per record without repeating headers:

  $ qsv foreach query --unify 'search --year 2020 {}' queries.csv > results.csv

Same as above but with an additional column containing the current value:

  $ qsv foreach query -u -c from_query 'search {}' queries.csv > results.csv

For more examples, see https://github.com/dathere/qsv/blob/master/tests/test_foreach.rs.
See also https://github.com/dathere/qsv/wiki/Scripting-Luau-Python#foreach

If any child command exits with a non-zero status, foreach finishes processing
all rows but then exits with a non-zero status of its own.

Usage:
    qsv foreach [options] <column> <command> [<input>]
    qsv foreach --help

foreach arguments:
    column      The column whose value is substituted into the command.
                Only a single column is accepted.
    command     The command to execute. Use "{}" to substitute the value
                of the current input file line. The command must be
                non-empty after whitespace trimming.
                The command is split into arguments before the value is
                substituted, so a value stays in one argument, even if it has
                spaces, quotes or other special characters. If the command is
                just "{}", the value itself is the command line, and is split.
                If you need to execute multiple commands, use a shell
                script. See foreach_multiple_commands_with_shell_script()
                in tests/test_foreach.rs for an example.
    input       The CSV file to read. If not provided, will read from stdin.

foreach options:
    -u, --unify                If the output of the executed command is a CSV,
                               unify the result by skipping headers on each
                               subsequent command. Does not work when --dry-run is true.
                               The first child's CSV header row becomes canonical;
                               later children are expected to produce the same schema.
    -c, --new-column <name>    If unifying, add a new column with given name
                               and copying the value of the current input file line.
    --dry-run <file|boolean>   If set to true (the default for safety reasons), the commands are
                               sent to stdout instead of executing them.
                               If set to a file, the commands will be written to the specified
                               text file instead of executing them. The file is only created
                               after all flag validation succeeds, so a conflicting flag
                               combination will not truncate an existing file.
                               Arguments with spaces or other special characters are quoted
                               for a POSIX shell (sh), so the file can be run as a script.
                               On Windows, Git's sh may rewrite arguments that look like
                               Unix paths. See the wiki link above.
                               Only if set to false will the commands be actually executed.
                               [default: true]

Common options:
    -h, --help             Display this message
    -n, --no-headers       When set, the file will be considered to have no
                           headers.
    -d, --delimiter <arg>  The field delimiter for reading CSV data.
                           Must be a single character. (default: ,)
    -p, --progressbar      Show progress bars. Not valid for stdin.
"#;

#[cfg(target_family = "unix")]
use std::os::unix::ffi::OsStringExt;
use std::{
    borrow::Cow,
    ffi::OsString,
    io::{self, BufReader, BufWriter, Write},
    process::{Command, Stdio},
};

#[cfg(feature = "feature_capable")]
use indicatif::{ProgressBar, ProgressDrawTarget};
use regex::bytes::{NoExpand, Regex};
use serde::Deserialize;

use crate::{
    CliResult,
    config::{Config, Delimiter},
    select::SelectColumns,
    util,
};

#[derive(Deserialize)]
struct Args {
    arg_column:       SelectColumns,
    arg_command:      String,
    arg_input:        Option<String>,
    flag_unify:       bool,
    flag_new_column:  Option<String>,
    flag_dry_run:     String,
    flag_no_headers:  bool,
    flag_delimiter:   Option<Delimiter>,
    flag_progressbar: bool,
}

/// Quote an argument for a POSIX shell, so dry-run output shows where each argument ends and
/// can be run as a script. Arguments that need no quotes are returned as they are.
fn sh_quote(arg: &[u8], is_program: bool) -> Cow<'_, [u8]> {
    let is_plain = |b: &u8| {
        b.is_ascii_alphanumeric()
            || b"_-./:@%+,".contains(b)
            // `A=b` in place of the program would be a variable assignment
            || (*b == b'=' && !is_program)
    };
    if !arg.is_empty() && arg.iter().all(is_plain) {
        return Cow::Borrowed(arg);
    }
    let mut quoted = Vec::with_capacity(arg.len() + 2);
    quoted.push(b'\'');
    for &b in arg {
        if b == b'\'' {
            quoted.extend_from_slice(br"'\''");
        } else {
            quoted.push(b);
        }
    }
    quoted.push(b'\'');
    Cow::Owned(quoted)
}

/// Strip outer matching quotes if present. The splitter regex guarantees that
/// quoted tokens have the same opening and closing quote character, so a
/// one-byte check on each end is enough — no second regex pass.
fn strip_outer_quotes(bytes: &[u8]) -> &[u8] {
    if bytes.len() >= 2 {
        let first = bytes[0];
        if matches!(first, b'"' | b'\'' | b'`') && bytes[bytes.len() - 1] == first {
            return &bytes[1..bytes.len() - 1];
        }
    }
    bytes
}

enum DryRun {
    /// dry-run output goes to stdout (the default).
    Stdout,
    /// dry-run output is written to the given file.
    File(String),
    /// not a dry run; child commands are actually executed.
    Disabled,
}

pub fn run(argv: &[&str]) -> CliResult<()> {
    let args: Args = util::get_args(USAGE, argv)?;

    if args.arg_command.trim().is_empty() {
        return fail_incorrectusage_clierror!("foreach: <command> cannot be empty");
    }

    let dry_run = match args.flag_dry_run.as_str() {
        s if s.eq_ignore_ascii_case("true") => DryRun::Stdout,
        s if s.eq_ignore_ascii_case("false") => DryRun::Disabled,
        file_str => DryRun::File(file_str.to_string()),
    };
    let is_dry_run = !matches!(dry_run, DryRun::Disabled);

    // Validate flag combinations BEFORE any side effects (file creation, etc.)
    // so a conflicting --dry-run=file --unify never truncates the user's file.
    if is_dry_run && args.flag_unify {
        return fail_incorrectusage_clierror!("Cannot use --unify with --dry-run");
    }
    if args.flag_new_column.is_some() && !args.flag_unify {
        return fail_incorrectusage_clierror!("Cannot use --new-column without --unify");
    }

    let rconfig = Config::new(args.arg_input.as_ref())
        .delimiter(args.flag_delimiter)
        .no_headers_flag(args.flag_no_headers)
        .select(args.arg_column);

    let mut rdr = rconfig.reader()?;
    let mut wtr = Config::new(None).writer()?;

    let headers = rdr.byte_headers()?.clone();
    let sel = rconfig.selection(&headers)?;
    if sel.len() > 1 {
        return fail_incorrectusage_clierror!(
            "foreach accepts a single column; got {} columns",
            sel.len()
        );
    }
    let Some(&column_index) = sel.iter().next() else {
        return fail_incorrectusage_clierror!("foreach: no input column selected");
    };

    // template_pattern matches `{}` substitution markers in the user's command.
    #[allow(clippy::trivial_regex)]
    let template_pattern = Regex::new(r"\{\}")?;

    // splitter_pattern tokenises the command. It matches either:
    //   - a sequence of word-like characters (a-z, A-Z, 0-9, _, ., +, /, -) and `{}` markers, or
    //   - a double-quoted, single-quoted, or backtick-quoted string.
    // It does not handle escaped quotes — for anything fancier, users should
    // wrap the command in a shell script.
    let splitter_pattern = Regex::new(r#"(?:(?:\{\}|[a-zA-Z0-9_.+/-])+|"[^"]*"|'[^']*'|`[^`]*`)"#)?;

    // Split the command BEFORE substituting the value. Splitting afterwards broke values up at
    // spaces and dropped characters the splitter doesn't know: `rm {}` on "my file.txt" ran
    // `rm my file.txt`, deleting two other files.
    // The one exception is a command that is only `{}`: there, the value is the command line.
    let value_is_command = args.arg_command.trim() == "{}";
    let command_tokens: Vec<Vec<u8>> = if value_is_command {
        Vec::new()
    } else {
        splitter_pattern
            .find_iter(args.arg_command.as_bytes())
            .map(|token| strip_outer_quotes(token.as_bytes()).to_vec())
            .collect()
    };

    // Open the dry-run sink only AFTER all flag validation has run, so a
    // user-supplied dry-run file is never truncated for a command that was
    // about to error out anyway.
    let mut dry_run_file: Box<dyn Write> = match &dry_run {
        DryRun::Stdout => Box::new(BufWriter::new(io::stdout())),
        DryRun::File(path) => match std::fs::File::create(path) {
            Ok(f) => Box::new(BufWriter::new(f)),
            Err(e) => {
                return fail_incorrectusage_clierror!("Error creating dry-run file '{path}': {e}");
            },
        },
        DryRun::Disabled => Box::new(io::sink()),
    };

    let mut record = csv::ByteRecord::new();
    let mut output_headers_written = false;

    // prep progress bar
    #[cfg(feature = "feature_capable")]
    let show_progress =
        (args.flag_progressbar || util::get_envvar_flag("QSV_PROGRESSBAR")) && !rconfig.is_stdin();
    #[cfg(feature = "feature_capable")]
    let progress = ProgressBar::with_draw_target(None, ProgressDrawTarget::stderr_with_hz(5));
    #[cfg(feature = "feature_capable")]
    if show_progress {
        util::prep_progress(&progress, util::count_rows(&rconfig)?);
    } else {
        progress.set_draw_target(ProgressDrawTarget::hidden());
    }

    let mut row_idx: u64 = 0;
    let mut any_child_failed = false;

    while rdr.read_byte_record(&mut record)? {
        row_idx += 1;
        #[cfg(feature = "feature_capable")]
        if show_progress {
            progress.inc(1);
        }
        let current_value = &record[column_index];

        let command_pieces: Vec<Vec<u8>> = if value_is_command {
            splitter_pattern
                .find_iter(current_value)
                .map(|token| strip_outer_quotes(token.as_bytes()).to_vec())
                .collect()
        } else {
            command_tokens
                .iter()
                .map(|token| {
                    // NoExpand makes the replacement byte-for-byte literal — without it,
                    // a CSV value containing `$1`, `$$`, etc. would be interpreted as a
                    // capture-group reference and mangled.
                    // An empty value gives an empty argument, so the next one doesn't take
                    // its place.
                    template_pattern
                        .replace_all(token, NoExpand(current_value))
                        .into_owned()
                })
                .collect()
        };

        if command_pieces.first().is_none_or(Vec::is_empty) {
            // Empty post-substitution command — treat the same as a non-zero
            // child exit so we honour the "finish all rows, then exit non-zero"
            // contract instead of bailing mid-stream.
            eprintln!("foreach: row {row_idx} command is empty after substitution; skipping");
            any_child_failed = true;
            continue;
        }

        if is_dry_run {
            let quoted: Vec<Cow<[u8]>> = command_pieces
                .iter()
                .enumerate()
                .map(|(i, piece)| sh_quote(piece, i == 0))
                .collect();
            dry_run_file.write_all(&quoted.join(&b' '))?;
            dry_run_file.write_all(b"\n")?;
            continue;
        }

        let mut cmd_args: Vec<OsString> = Vec::with_capacity(command_pieces.len());
        for piece in command_pieces {
            cmd_args.push(cfg_select! {
                target_family = "unix" => OsString::from_vec(piece),
                target_family = "windows" => match String::from_utf8(piece) {
                    Ok(s) => OsString::from(s),
                    Err(_) => {
                        return fail_clierror!(
                            "foreach: row {row_idx} command contains invalid UTF-8"
                        );
                    },
                },
            });
        }
        let prog = cmd_args.remove(0);

        let status = if args.flag_unify {
            let mut cmd = Command::new(prog)
                .args(cmd_args)
                .stdout(Stdio::piped())
                .stderr(Stdio::inherit())
                .spawn()?;

            {
                let stdout = cmd.stdout.as_mut().unwrap();
                let stdout_reader = BufReader::new(stdout);

                let mut stdout_rdr = csv::ReaderBuilder::new()
                    .delimiter(match &args.flag_delimiter {
                        Some(delimiter) => delimiter.as_byte(),
                        None => b',',
                    })
                    .has_headers(true)
                    .from_reader(stdout_reader);

                let mut output_record = csv::ByteRecord::new();

                if !output_headers_written {
                    // Headers from the first child command's CSV output become
                    // canonical for the unified stream — subsequent commands
                    // are expected to produce CSVs with the same schema.
                    let mut headers = stdout_rdr.byte_headers()?.clone();

                    if let Some(name) = &args.flag_new_column {
                        headers.push_field(name.as_bytes());
                    }

                    wtr.write_byte_record(&headers)?;
                    output_headers_written = true;
                }

                while stdout_rdr.read_byte_record(&mut output_record)? {
                    if args.flag_new_column.is_some() {
                        output_record.push_field(current_value);
                    }

                    wtr.write_byte_record(&output_record)?;
                }
            }

            cmd.wait()?
        } else {
            let mut cmd = Command::new(prog)
                .args(cmd_args)
                .stdout(Stdio::inherit())
                .stderr(Stdio::inherit())
                .spawn()?;

            cmd.wait()?
        };

        if !status.success() {
            eprintln!(
                "foreach: row {row_idx} command failed (exit {})",
                status
                    .code()
                    .map_or_else(|| "signal".to_string(), |c| c.to_string())
            );
            any_child_failed = true;
        }
    }
    #[cfg(feature = "feature_capable")]
    if show_progress {
        util::finish_progress(&progress);
    }
    dry_run_file.flush()?;
    wtr.flush()?;

    if any_child_failed {
        return fail_clierror!("foreach: one or more child commands exited with non-zero status");
    }
    Ok(())
}
