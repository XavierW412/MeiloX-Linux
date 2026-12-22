# MeiloX `.meisource` Plugin Host Specification (API 1 & API 2 Parity)

> 本文定义兼容目标。实际支持状态须按[网易云发布包清单](netease-inventory.md)、[登录契约](netease-session.md)及[验收矩阵](../roadmap/verification-matrix.md)逐项验证。

MeiloX-Linux implements the upstream [MeiloX Source Plugin Specification](https://github.com/MeiloX/MeiloX/blob/main/docs/source-plugin-spec.md) so community packages from `MeiloX-Source-Registry` work seamlessly on desktop.

## Archive & Manifest Validation Rules

- Accepted ZIP paths: `manifest.json`, `index.js`, optional `LICENSE`, optional `NOTICE`, and audio files directly under `assets/` (no nested subdirectories, no `..`, no absolute paths, no duplicate entries).
- Hard size budgets:
  - `index.js` ≤ 256 KiB
  - `manifest.json` / `LICENSE` / `NOTICE` ≤ 64 KiB each
  - Individual asset ≤ 4 MiB
  - Total extracted archive ≤ 8 MiB
  - Maximum archive entries: 64
- Identifiers (`id`, `providerId`): `^[a-z][a-z0-9._-]{2,79}$`.
  - `local` is reserved by the host.
  - `netease` provider namespace is reserved exclusively for package `org.meilox.source.netease`.
- Supported API versions: `1` and `2`.
  - API 1 allows only: `catalog.search`, `catalog.track`, `playback.resolve`, `lyrics.get`.

## Network Sandbox Policy

- Maximum 32 network grants per manifest.
- Concrete hostnames (e.g. `api.example.com`) or single-leading-wildcard subtree grants (`*.music.126.net`).
- Subtree grants match one or more descendant labels at a dot boundary and **exclude the apex domain** (`music.126.net`).
- Public suffixes (e.g. `*.com`, `*.co.uk`, `*.github.io`), IP literals, `localhost`/`.local`, non-HTTPS schemes, non-443 ports, userinfo, and fragments are strictly rejected.

## Runtime & Concurrency Limits

- Fresh QuickJS runtime per operation: 32 MiB heap, 1 MiB stack, 3s per evaluation, 20s total operation deadline, maximum 4 HTTP hops per operation.
- CSPRNG: 256 fresh random bytes passed as Base64 in `context.secureRandomBase64` on every evaluation and `onResponse`.
- Unsupported Android-only vendor SDKs (e.g. `netease.securityHeaders`) return `{ ok: false, code: "UNSUPPORTED" }` so plugins gracefully use QR login, `web.auth`, or cookie import.
- Conformance test fixture: `fixtures/plugins/offline-mock.meisource`.
