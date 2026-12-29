# Home Design Studio – User guide

Home Design Studio lets you draw a floor plan and get an editable 3D house:
walls, doors and windows, floors, stairs, roofs, balconies, a garden,
furniture, and 3D models you import yourself. Everything works offline,
except the optional [design agent](#designing-with-claude).

> Designs made with Home Design Studio are concepts. They are not certified
> architectural or structural construction documents; have plans checked by
> a qualified professional before building.

## Starting

With nothing open yet, the start screen offers **Step by step** (beginner
mode), **Empty plan**, **Describe it to Claude**, **Open file…** and your
recent projects. Recent
projects are also under **Recent** in the toolbar.

**Beginner mode** replaces the left panel with eight steps: house size,
rooms, doors and windows, roof and 3D view, facade style, furniture,
materials, save and export. A tick shows what your design already has. You
can do the steps in any order and switch to **Advanced** (top right) and back
at any time; both work on the same design.

## The window

- **Toolbar** (top): project (New, Open, Recent, Save, Save as, Export), undo and
  redo, the current floor, Beginner / Advanced, and the view switch **2D / Split / 3D**
  (keys `1`, `2`, `3`).
- **Left panel**: drawing tools, the furniture library and your imported
  models, and materials.
- **Centre**: the floor plan (or an elevation) and the 3D view.
- **Right panel**: properties of whatever is selected, or the chat with Claude.
- **Status bar** (bottom): cursor position and live measurements.

Every change can be undone (`Ctrl/⌘+Z`) and redone (`Ctrl/⌘+Shift+Z`).
The project is saved automatically for crash recovery; if the app closes
unexpectedly, it offers to restore your work the next time it starts.

## Designing with Claude

Press **Claude** in the toolbar and write what you want: *“A house of
8 × 12 m with three bedrooms and a carport”*, *“Furnish the living room”*,
*“Make this window wider”* (with the window selected), *“What could be better
here?”*. You can write in any language. Claude draws in your project while you
watch, looks at pictures of the result, corrects what does not fit and tells
you what it did.

- **Undo** takes back everything Claude did for one message in one step.
- You can stop the work at any time; what is already drawn stays.
- You can keep working in the project meanwhile.
- In the chat with an API key, **New chat** forgets the conversation, not the
  design. These chats are not saved: opening another project or closing the app
  ends them. Below the message you choose the model: Opus for the best designs,
  Sonnet and Haiku at lower cost.
- Claude cannot save, export or place models from your own library.

**Connecting.** The agent needs the internet. There are two ways:

- **With your Claude account** (Pro, Max and so on): **Open Claude Code** runs
  the Claude Code installed on this computer inside the panel. If it is
  missing, the panel links to
  [how to install it](https://code.claude.com/docs/en/setup). The first time,
  Claude Code asks for a few settings in the panel, for you to sign in (in
  your browser, with Anthropic) and whether you trust its folder, an empty one
  made for it. This app never sees your sign-in. The use counts towards the
  limits of your plan.
- **With an API key** from the
  [Claude Console](https://platform.claude.com/settings/keys): a chat made for
  this app. Anthropic bills the use to that API account; a subscription does
  not cover it. The panel shows how many tokens the chat has used. The key is
  kept in your computer's password store, never in a project; **Disconnect**
  deletes it. If this computer has an Anthropic sign-in for developers, the
  panel also offers that one.

**Claude Code in the panel** is a terminal: type your message and press
**Enter** (**Shift+Enter** begins a new line), **Esc** stops the work,
`/model` changes the model, `/clear` begins a new conversation. It may change
your design without asking, because you can undo that; it cannot run
programs or change files here. Whether it asks before it reads other files or
web pages depends on the permission mode at the bottom of the terminal;
**Shift+Tab** changes it. It keeps running while you look at the properties. **Restart** ends the
conversation, **Close** goes back to the choice above. Claude Code keeps its
own history of conversations on this computer.

**What is sent to Anthropic:** your messages, the design (including project
and room names) and pictures of it, and only when you write a message. In the
chat with an API key, requests that Opus or Sonnet decline by mistake are
answered by another Claude model automatically.

Claude can make mistakes. Check sizes and positions before you use a design.

## Drawing the plan

| Tool | Key | How |
|---|---|---|
| Select | `V` | Click to select; drag walls, corners and items. `Delete` removes. |
| Wall | `W` | Click points; click the first point to close, double-click or `Esc` to finish. |
| Room | `R` | Drag a rectangle: four walls; shared walls are merged. |
| Door / Window / Opening / Garage | `D` / `N` / `O` / `G` | Click on a wall. |
| Column | `C` | Click to place. |
| Stair | `S` | Drag in the walking-up direction; steps follow the floor height. |
| Roof | `F` | Press **Auto roof** to fit the exterior walls, drag a rectangle, or choose **Any shape** and click the corners. |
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

**Several objects at once.** `Shift`-click adds or removes an object; dragging
a box over empty floor or a room selects everything completely inside it.
Drag any of them to move all; delete, duplicate, move to another floor, hide
or isolate them in the right panel. Doors and windows move with their wall.

**Roofs of any shape.** Flat, shed and hip roofs can have any outline without
crossing lines and with up to six inner corners. Every roof has its own
covering and, if you like, its own colour.

**Floors.** Add a floor (empty, or a copy of the current one) next to the
floor selector. Stairs cut their opening into the floor above.

**Elevations.** In 2D, switch the drawing to Front, Back, Left or Right to
see the facade; drag doors and windows there, or click a wall with a door or
window tool to insert one.

## Furniture and your own 3D models

The **Furniture** tab has built-in items in eight categories, including facade
decoration (panels, slats, cornices, window surrounds, shutters, planters,
columns). Drag one onto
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

## Materials and your own textures

Select a wall, room, roof or other object to choose its finish. In the
**Materials** tab, click a material to change its colour, gloss, pattern,
tile size, rotation and shift (to line tiles up with a corner or window).
**Import texture…** turns a PNG or JPEG picture into a material: choose its
category (this decides where it is offered) and set the size of one repeat
to the real size of what the picture shows. The picture is stored in the
project. For a pool, draw a terrace and give it the finish *Pool water*.

## Looking at the house

- **Ortho** shows the house without perspective, so parallel lines stay
  parallel.
- **Walk** puts you in the house at eye level. `W` `A` `S` `D` or the arrow
  keys move, dragging looks around, `Shift` hurries, `Esc` leaves. Walls stop
  you, doors open as you come near, and stairs take you up. Select a room
  first to start there, or choose **Outside**.
- **Section** cuts the model across, along its length or at a height. The cut
  only changes the view, not the design.
- **Hide** and **Isolate** act on the selected objects in the 3D view;
  **Show all** brings everything back. They are not saved with the project.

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
