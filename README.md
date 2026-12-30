# Home Design Studio

An offline desktop application for designing a house: draw a 2D floor plan
and get an editable 3D model with floors, stairs, roofs, facades, a garden,
furniture and imported 3D models; light it by the real sun; and export
plans, elevations, 3D models, pictures, schedules and presentations.

Runs on Windows 10/11, macOS 11+ and Linux. No account or internet
connection is needed, except for the optional Claude design agent.

> Designs are concepts, not certified architectural or structural
> construction documents.

## Download

Installers for macOS, Windows and Linux are on the
[releases page](https://github.com/ianoit/homedesignstudio/releases/latest).
They are not signed with a paid certificate, so the system warns before the
first start; the release notes say how to go on. There is also an
[illustrated guide in Indonesian (PDF)](docs/Panduan-Home-Design-Studio.pdf).

## Features

- **Floor plans**: walls with exact mitred joints, rooms found
  automatically with net and gross areas, doors, windows, openings, garage
  doors, columns, stairs, dimensions and notes, snapping and exact numeric
  input. Multi-storey buildings with stairwells.
- **Two ways to work**: a beginner mode that guides you from the house size to
  the finished pictures, and an advanced mode with every tool.
- **Claude design agent** (optional): describe the house or a change in your
  own words; Claude draws it with the same tools, looks at the result and
  corrects it, and you can undo it. Runs your own Claude Code in
  a panel (with your Claude account), or uses an Anthropic API key.
- **3D**: generated live from the plan and always in sync; roofs (flat,
  shed, gable, hip, pyramid, mansard, L/T/U and free outlines), balconies, terraces,
  canopies, pergolas, fences, facade styles and decoration, an elevation editor. Walk through
  the house at eye level, cut it open, or view it without perspective.
- **Interior**: 54 parametric furniture, lighting and facade items with collision
  checks, and your own models (GLB, glTF, Collada/SketchUp 3D Warehouse,
  OBJ, STL, ZIP; FBX and more through Blender) in a local library.
- **Materials**: built-in finishes with procedural patterns, and your own
  pictures as textures.
- **Light**: sun from date, time and place, a physical sky, four quality
  presets, ambient occlusion, lamps, spotlights and LED panels, day and night,
  saved views.
- **Export**: plans as PDF, SVG, DXF and PNG; elevations; 3D models as GLB,
  glTF, OBJ and STL; high-resolution pictures; room schedules, quantities
  and material lists (CSV, PDF); presentation PDFs.

See the [user guide](docs/USER_GUIDE.md).

## Building from source

```sh
cd apps/desktop
npm ci
npm run tauri dev      # run
npx tauri build        # installers in target/release/bundle/
```

Prerequisites, tests and the code layout are in
[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md); installers and signing in
[docs/RELEASING.md](docs/RELEASING.md); the design in
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md); progress in
[docs/ROADMAP.md](docs/ROADMAP.md).

## Technology

A Rust core (geometry, model, commands with undo, room detection, mesh
generation, import, export) behind a Tauri 2 desktop shell, with a React,
TypeScript and three.js (React Three Fiber) interface. The Rust side is the
single source of truth; the interface sends commands and draws the result.

## Licence

Copyright 2026 Yulian Safarudin, the original author of Home Design Studio.

Home Design Studio is licensed under the
[PolyForm Noncommercial License 1.0.0](LICENSE.md). In short:

- **Free to use** for any non-commercial purpose: personal use, study,
  research, hobby projects, and use by charities, schools, public research
  bodies and government institutions.
- **Free to change and share**, including modified versions and new works
  based on it, for non-commercial purposes.
- **Credit stays**: every copy and every work based on it must carry the
  licence (or its URL) and the `Required Notice:` line naming the original
  author.
- **No commercial use** (selling it, using it to make money, paid services
  built on it) without the author's written permission.

The full text in [LICENSE.md](LICENSE.md) is what counts; this summary is
only a guide. Contributions are accepted under the same licence.

Third-party components keep their own (permissive) licences; they are
listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
