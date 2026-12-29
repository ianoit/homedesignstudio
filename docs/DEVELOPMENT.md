# Development

## Prerequisites

- Rust 1.94.1 (pinned in `rust-toolchain.toml`; `rustup` installs it).
- Node.js 24 and npm.
- Platform libraries for Tauri 2: on Linux
  `libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf libgtk-3-dev`;
  on Windows the WebView2 runtime (preinstalled on Windows 10/11) and the
  MSVC build tools; on macOS the Xcode command line tools.
- Optional: Blender (enables FBX/3DS/PLY/USD/… import and its tests).

## Run

```sh
cd apps/desktop
npm ci
npm run tauri dev        # the desktop app with hot reload
```

## Checks (what CI runs, `.github/workflows/ci.yml`)

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace            # includes binding and UI-fixture checks
cd apps/desktop && npm run typecheck && npm test && npm run build
```

## Layout

| Path | What |
|---|---|
| `crates/hds-geometry` | Polygons, meshes, walls, roofs, furniture and exterior builders |
| `crates/hds-core` | Document model, typed commands, undo/redo |
| `crates/hds-floorplan` | Room detection from wall graphs |
| `crates/hds-building` | Engine session, rooms, scene specs and meshes, sun, plan symbols |
| `crates/hds-agent` | Claude design agent: tools, prompt, conversation loop |
| `crates/hds-assets` | 3D model import, thumbnails, asset library |
| `crates/hds-export` | Drawings (PDF/SVG/DXF), reports, presentation, 3D export |
| `crates/hds-project` | `.hds` files, autosave, recovery |
| `apps/desktop/src-tauri` | Tauri shell: IPC commands, logging, autosave |
| `apps/desktop/src` | React UI (2D editor, 3D view, panels, dialogs) |
| `docs/` | Architecture, roadmap, user guide, releasing |

See `docs/ARCHITECTURE.md` for how the parts fit together.

## Protocol types

Rust types are the single source of truth. After changing a type that the
UI sees, regenerate the TypeScript bindings and the UI test fixture:

```sh
HDS_UPDATE_BINDINGS=1 cargo test -p hds-building --test bindings --test ui_fixture
```

The same tests fail in CI when the committed files are stale.

## Tests

- Rust unit and integration tests next to the code (`cargo test`), e.g.
  geometry, commands, room detection, sun position, importers, exports
  (every 3D format is read back with the app's own importers).
- UI tests in `apps/desktop/src/test` (Vitest + jsdom + Testing Library)
  run the real React components against a real engine snapshot
  (`fixture-snapshot.json`) with the backend mocked, and check the commands
  sent.
- WebGL rendering cannot run in jsdom. Visual checks are done in headless
  Chrome with SwiftShader: dump an engine `Update` with a small example
  program, load it into a temporary page that renders `Viewport3D`, and
  screenshot with
  `chrome --headless=new --use-angle=swiftshader --enable-unsafe-swiftshader --screenshot …`.
  (These pages are temporary and not committed.)

The agent's tests (`crates/hds-agent/tests`) run the real loop and engine
against recorded API replies, and the local server for Claude Code over a real
connection; no test contacts Anthropic or needs a key.

## Performance

`cargo run --release -p hds-export --example perf -- 8 3` builds an
`n × n`-room house on several floors and times editing, snapshots, scene
building, exports and file I/O. On an Apple-silicon laptop an 8 × 8 × 3
house (432 walls, 192 rooms, 576 items) edits in about 6 ms per change;
a 20 × 20 × 3 house (2,520 walls, 1,200 rooms, 3,600 items) in about 40 ms.

`cargo run -p hds-export --example export_sample -- house.hds out/` writes
every drawing and report of a project for manual checks.
