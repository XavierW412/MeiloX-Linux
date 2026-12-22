# Contributing to MeiloX-Linux

Thank you for your interest in contributing to **MeiloX-Linux**!

## Development Workflow

1. Read [AGENTS.md](AGENTS.md) and the relevant specification under `docs/`.
2. Fork the repository and create a topic branch from `main` (e.g. `feat/mpris-seek`, `fix/ttml-duet-alignment`).
3. Keep business logic in `crates/*` and UI presentation in `apps/desktop/src`.
4. Add unit or conformance tests covering your change.
5. Run the full verification suite before opening a PR:
   ```bash
   ./scripts/verify-all.sh
   ```

## Commit Convention

We use [Conventional Commits](https://www.conventionalcommits.org/):
- `feat(scope): ...`
- `fix(scope): ...`
- `refactor(scope): ...`
- `perf(scope): ...`
- `test(scope): ...`
- `docs(scope): ...`
- `ci(scope): ...`

## Licensing & Legal Rules

- All original contributions are licensed under **GPL-3.0**.
- Do **not** submit proprietary binaries, decrypted copyrighted audio, hardcoded account credentials, or commercial fonts.
