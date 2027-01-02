# Security Policy

qsv is designed to be secure by default. It is built with security in mind, and it is continuously tested for security vulnerabilities.

It uses a lot of third-party libraries, all of which are inspected for security vulnerabilities with `cargo-audit`. The libraries are updated regularly to ensure that the latest security patches are applied.

qsv allows `unwrap`,`expect` and `unsafe` in the codebase for performance reasons, but they are always accompanied by a neighboring `// safety:` comment with the justification (typically, to skip redundant bounds checking in performance-sensitive, "hot" loops).

## Supported Versions

Only the [latest release](https://github.com/dathere/qsv/releases/latest) is supported. Security fixes ship in a new release and are not backported to older versions. This also applies to the qsv MCP server / Claude plugin.

Prebuilt qsv binaries can upgrade themselves with `qsv --update`. If you installed qsv with a package manager, upgrade with that instead.

## Reporting a Vulnerability

Please report vulnerabilities privately through GitHub's [private vulnerability reporting](https://github.com/dathere/qsv/security/advisories/new) (Security tab → "Report a vulnerability"). This applies to the qsv binaries and to the qsv MCP server / Claude plugin in `.claude/skills`.

Please do **not** open a public issue for a vulnerability. Public [issues](https://github.com/dathere/qsv/issues/new/choose) are for ordinary bugs.

We aim to respond to a report within one business day. The fix ships in a new release and is noted in the changelog. If there is a workaround, we include it in the security advisory. Details of a vulnerability are published only once a fix is available.
