# Home Design Studio – User guide

Home Design Studio lets you draw a floor plan and get an editable 3D house:
walls, doors and windows, floors, stairs, roofs, balconies, a garden,
furniture, and 3D models you import yourself. Everything works offline.

> Designs made with Home Design Studio are concepts. They are not certified
> architectural or structural construction documents; have plans checked by
> a qualified professional before building.

## The window

- **Toolbar** (top): project (New, Open, Save, Save as, Export), undo and
  redo, the current floor, and the view switch **2D / Split / 3D**
  (keys `1`, `2`, `3`).
- **Left panel**: drawing tools, the furniture library and your imported
  models, and materials.
- **Centre**: the floor plan (or an elevation) and the 3D view.
- **Right panel**: properties of whatever is selected.
- **Status bar** (bottom): cursor position and live measurements.

Every change can be undone (`Ctrl/⌘+Z`) and redone (`Ctrl/⌘+Shift+Z`).
The project is saved automatically for crash recovery; if the app closes
unexpectedly, it offers to restore your work the next time it starts.

## Drawing the plan

| Tool | Key | How |
|---|---|---|
| Select | `V` | Click to select; drag walls, corners and items. `Delete` removes. |
| Wall | `W` | Click points; click the first point to close, double-click or `Esc` to finish. |
| Room | `R` | Drag a rectangle: four walls; shared walls are merged. |
| Door / Window / Opening / Garage | `D` / `N` / `O` / `G` | Click on a wall. |
| Column | `C` | Click to place. |
| Stair | `S` | Drag in the walking-up direction; steps follow the floor height. |
| Roof | `F` | Drag a rectangle, or press **Auto roof** to fit the exterior walls. |
| Balcony / Terrace | `B` | Drag outside the walls; railings appear on free edges. |
| Fence | `E` | Click points; double-click or `Enter` to finish. |
| Canopy / Pergola | `K` / `P` | Drag a rectangle. |
| Dimension / Text | `M` / `T` | Click two points / click and type. |
| Pan | `H` | Drag (or hold `Space`, or use the middle mouse button). |

Points snap to the grid, to wall ends and middles, to walls and to 15°
angles; walls of the floor below are shown faintly and can be snapped to.
Type exact lengths, thicknesses and positions in the properties panel
(`350 cm`, `3.5 m` and `3500 mm` all work).

Rooms are found automatically from closed walls. Select a room to name it,
choose its type and its floor finish; its area and size are shown.

**Floors.** Add a floor (empty, or a copy of the current one) next to the
floor selector. Stairs cut their opening into the floor above.

**Elevations.** In 2D, switch the drawing to Front, Back, Left or Right to
see the facade; drag doors and windows there, or click a wall with a door or
window tool to insert one.

## Furniture and your own 3D models

The **Furniture** tab has built-in items in seven categories. Drag one onto
the plan or the 3D view, or click it and then click where it goes. Items
turn their back to a nearby wall (hold `Alt` to place freely). `[` and `]`
turn the selected item by 90° (`Alt` for 15°), `Ctrl/⌘+D` duplicates.
Items that run into walls or each other are drawn red.

**My models** holds 3D models you import (GLB, glTF, DAE/Collada, OBJ, STL,
or ZIP downloads; FBX and others when Blender is installed). Drop files on
the window or use **Import model…**.

From **SketchUp 3D Warehouse**: press *Open SketchUp 3D Warehouse*, find a
model in your browser, download it as **Collada File (.dae)** (a ZIP), and
drop the ZIP on the app. SketchUp `.skp` files cannot be read directly;
in SketchUp, use *File › Export › 3D Model* (Collada or OBJ). Check each
model's licence (shown in its details) before using it in client work.

## Lighting the 3D view

The chips at the top of the 3D view switch camera directions, ceilings,
*Cut above* (hide the floors above) and **Night**. **Lighting** opens:

- **Quality**: *Draft* (fast, no shadows), *Standard* (sun shadows and sky
  light), *High* (soft shadows, ambient occlusion), *Presentation*
  (finest; for pictures). Choose Draft on slow computers.
- **Time and date** and **Place** (a city or latitude, longitude and time
  zone): the sun stands where it really would. After sunset the lamps
  light the house.
- **North**: which way north points on your plan.
- **Exposure**: brighter or darker.

Lamps have a brightness, colour and reach in their properties; recessed
spotlights also have a beam angle.

**Views** saves camera positions (with an optional time of day) to come back
to, and to use for pictures and presentations.

## Exporting (`Ctrl/⌘+E`)

| Page | What you get |
|---|---|
| Floor plans | PDF (to scale, title block), SVG (layers), DXF for CAD (millimetres, one set of layers per floor) or PNG. Choose floors, paper, scale and what to show. |
| Elevations | All four sides as a PDF at one scale, or one side as PNG. |
| 3D model | GLB or glTF (Blender, SketchUp's glTF importer, game engines), OBJ with textures, or STL for 3D printing at 1:50, 1:100, … |
| Picture | A high-resolution render (up to 4K) from the current view or a saved view. |
| Schedules | Room list, quantities, material list and floor summary: preview them, save a table as CSV (opens in Excel, LibreOffice) or the whole report as PDF. Quantities are estimates for planning. |
| Presentation | One PDF with a cover, plans, elevations, pictures and the room schedule. |

## Files

Projects are single `.hds` files containing the design and any imported
models. Double-clicking a `.hds` file opens it. Backups: saving keeps the
previous version as `.hds.bak` next to the file.

## When something goes wrong

If part of the window shows *“… stopped working”*, press **Try again**;
your project is not affected. If the 3D view reports a lost graphics
connection (after sleep or a driver update), press **Restart 3D view**.
Problems are written to a log file in the app's data folder
(`logs/home-design-studio.log`) that you can attach to a report.
