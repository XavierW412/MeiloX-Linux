# Third-Party Notices

MeiloX-Linux is distributed under the GNU General Public License, version 3.0 (see [LICENSE](LICENSE)). The upstream references, fixtures, and open-source components below remain under their respective licenses.

## Upstream Project Inspiration & Conformance Fixtures

### MeiloX
- Repository: https://github.com/MeiloX/MeiloX
- License: GNU General Public License v3.0
- Scope: Multi-source `.meisource` API 1/2 specification, product UX direction, and the offline test fixture (`fixtures/plugins/offline-mock.meisource`, `fixtures/plugins/source-plugin.d.ts`) used strictly for plugin host conformance testing.

### Mei & MeloX
- Mei: https://github.com/ljyh223/Mei (Apache License 2.0)
- MeloX: https://github.com/youshen2/MeloX (GPL-3.0)

### Glasmio
- Repository: https://github.com/NEORUAA/Glasmio (Apache License 2.0)
- Scope: Design inspiration for Apple Music Liquid Glass layout geometry and spring motion timings. MeiloX-Linux implements its own independent CSS/WebGL2/React desktop rendering layer.

### amll-ttml-db
- Repository: https://github.com/Steve-xmh/amll-ttml-db
- Scope: TTML word-by-word lyric format interoperability.

## Core Open-Source Dependencies

- **Tauri v2** (MIT / Apache-2.0) — https://github.com/tauri-apps/tauri
- **QuickJS / rquickjs** (MIT) — https://bellard.org/quickjs/
- **Symphonia** (MPL-2.0) — https://github.com/pdeljanov/Symphonia
- **SQLite / rusqlite** (Public Domain / MIT)
- **React / Vite / Tailwind CSS / Lucide Icons** (MIT / ISC)

## Clean-Room & Asset Policy

MeiloX-Linux does **not** redistribute any proprietary vendor native libraries (`.so`/`.dll`), vendor login key blobs, or Apple's copyrighted `SF Pro` font binaries.
