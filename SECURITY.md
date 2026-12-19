# Security Policy

## Supported versions

Voltaris is currently in early development (`0.x`).

| Version | Supported |
| --- | --- |
| `0.1.x` | Yes (best effort) |
| `< 0.1.0` | No |

## Reporting a vulnerability

Please **do not open a public GitHub issue** for security vulnerabilities.

Preferred private channel: **https://t.me/desialsi?direct** (direct messages).

If GitHub Private Vulnerability Reporting / Security Advisories are enabled for this repository, you may also use that instead.

When reporting, include:

- affected version/commit and OS;
- clear reproduction steps or proof of concept;
- impact assessment (what an attacker can do);
- whether the issue involves MCP/local HTTP server, file access, or command execution;
- any suggested fix/mitigation (optional).

## Scope notes (important for this project)

Voltaris is a desktop application and includes an optional local MCP server for agent tooling.
Please pay special attention when reporting issues related to:

- MCP authentication/token handling;
- localhost/origin/host checks and cross-origin access;
- file read/write restrictions (`project_dir`) and path traversal;
- unsafe project parsing/loading behavior;
- command execution / worker process behavior;
- accidental exposure of local logs or sensitive project data.

## Disclosure

After a report is received, the maintainer will try to:

1. confirm the issue,
2. assess severity/impact,
3. prepare a fix and release notes,
4. coordinate disclosure timing when appropriate.

