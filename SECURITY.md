# Security Policy

## Scope

MeiloX-Linux executes untrusted third-party music source plugins (`.meisource`, LX, and MusicFree scripts) inside a restricted QuickJS sandbox and stores user session cookies locally. Security vulnerabilities in the following areas are high priority:

- QuickJS sandbox escapes or resource exhaustion (heap/stack/CPU/IPC DoS)
- Network allowlist bypasses (SSRF, redirect downgrade, DNS/IP literal bypass, header injection)
- Cross-plugin credential leakage or unencrypted secret storage
- Path traversal during `.meisource` archive extraction or offline audio downloads

## Reporting a Vulnerability

Please do **not** open a public GitHub issue for security vulnerabilities. Instead, use GitHub Security Advisories ("Report a vulnerability" in the Security tab) or contact the repository maintainer privately with reproduction steps and impact assessment.
