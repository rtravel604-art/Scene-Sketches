# Scene Sketches - numbers that shape how it works

Sources: "request" = the person's brief; "picture-2" = reference/picture-2.png; "tool list" = the tool list the person added during the build. Everything else is estimated (chosen for this first version).

## Project
| Value | Setting | Source |
|---|---|---|
| Default frame size | 1280 x 720 (1920 x 1080 also offered) | estimated |
| Default frame rate | 24 fps (12/25/30 selectable) | picture-2 shows "(24 frames)" for a 1 s panel |
| New panel duration | 24 frames = 1 s | picture-2 ("0:00:01:00 (24 frames)") |
| Layers in a new panel | "A" and "BG" | picture-2 layer list |
| Structure | project > sequences (optional act label) > scenes > panels > layers | request |
| Layer kinds | Vector, Bitmap (with pixel density), Group; 3D reserved | request + person's note |

## Drawing
| Value | Setting | Source |
|---|---|---|
| Brush size / hardness | 8 px / 75 % | estimated |
| Pencil size | 3 px, textured edge | estimated |
| Eraser size | 24 px | estimated |
| Stencil brush size | 24 px, paints only over existing artwork | tool list |
| Stamp tool | removed at the person's request (older stamp lines in saved files still draw) | person's request |
| Shape line width | 4 px | estimated |
| Text size | 48 px | estimated |
| Smoothing | 35 % | estimated |
| Pressure to width | brush 12-100 %, pencil 55-100 % | estimated |
| Pen pressure range | Windows pen 0-1024 mapped to 0-1 | Windows pointer API |
| Fill tolerance | 32 of 255; close gaps None/2/4/8 px | estimated |
| Zoom range | 5 % - 1600 %, wheel step x1.15 | estimated |
| Undo depth | 60 steps | estimated |
| Onion skin | toggle: Onion Skin toolbar button, Alt+O, View > Onion Skin > Show Onion Skin; previous panels washed-out red, next green (Preferences > Colours) | person's request |
| Onion skin panels | Show Previous / Show Next lists: none, 1, 2 or 3 panels, each side on its own; default 1 and 1; capped by Preferences > Camera > Maximum panels (1-3, default 3) | person's request |
| Onion skin strength | nearest panel 45 % tint at full strength, 2 away 60 % of that, 3 away 35 % | estimated |
| Onion skin style | Preferences > Camera: washed-out colour (default), actual colours (45 % opacity) or outlines only | person's request; amounts estimated |
| Background layers | left out of the Onion Skin; the BG layer of a new panel is one; Toggle Background Layer button on each layer row while the Onion Skin is on, Layer > Toggle Background Layers; Alt+click keeps only that layer (again to put all back) | person's request |
| Selected layers only | Onion Skin toolbar / View menu: only layers named like the selected layer (background layers still left out) | person's request |
| Flip | flip slider: left = previous panels, right = next, springs back on release; Flip Forward (hold): 8 drawings a second through all included panels | person's request; pace estimated |
| Expand Onion Skin | movable window, buttons 3 2 1 (previous) and 1 2 3 (next); only picked panels show; closing returns to the normal settings | person's request |
| Onion Skin toolbar | Windows > Toolbars > Onion Skin; shown by default | estimated |
| Toolbar list (right-click any toolbar or its empty space) | Alignment Guides, Camera, Clips and Tracks, Coordinate, Edit, File, Keyframes and Control Points, Layer, Navigation, Onion Skin, Pen Settings, Playback, Scripting, Storyboard, Tool Presets, Tools, View, Workspace, then Customize...; a tick shows each toolbar that is shown; clicking one shows / hides it. Shown at first: File, Edit, Storyboard, Playback, Clips and Tracks, Camera, Onion Skin, Tools (as before); the others start hidden. Toolbars that don't fit the row are left out (Alignment Guides then sits above the stage) | person's request (attachment picture-197); defaults and contents of the new toolbars estimated |
| New toolbars | Coordinate: X / Y of the pointer (or the selection's centre); Keyframes and Control Points: camera keys at begin / current / end, delete key, Function Editor; Navigation: first / previous / next / last panel, reset view; Pen Settings: smaller / bigger tip, Brush, Pencil, Eraser; Scripting: Search Captions, Keyboard Shortcuts (this app runs no scripts); Tool Presets: Brush presets 1-4; View: zoom in / out, fit, reset, rotate, light table, safe areas; Workspace: Drawing, Timeline, Overview, Horizontal, Vertical, Pitch Mode | estimated |
| Light Table | View > Light Table (Shift+L), yellow light bulb in the main toolbar, the layer toolbar and the Stage view bar; every layer except the selected one (and the selected group's layers) shows washed out in the Stage and Camera views; off during playback, never in exports | person's request |
| Light Table wash | colours mixed 70 % toward white, shown at 80 % opacity | estimated |
| Safe areas | 90 % and 80 % of the frame | picture-2 dashed rectangles |

## Contour Editor
| Value | Setting | Source |
|---|---|---|
| Position | tools bar, right below Select; key A | person's request |
| Selection method | Lasso (default) or Marquee; the lasso shows only the freehand path while drawn and picks the points inside its shape (not its box), and selects every line it takes in or crosses; Alt = the other mode for that selection; Shift adds; Shift+Alt takes points out | person's request (attachments picture-164) |
| Snapping | on by default (button toggles all kinds, the kinds stay remembered); Snap to Contour (on): a dragged point snaps to another control point first, else onto the nearest place on another line; Snap and Align (off): lines the point up with other points' x / y and shows temporary orange rulers; Snap to Grid (off): snaps to a 40 px grid that shows while it is on; snap distance 10 screen px; a green ring marks the snap | person's request (attachments picture-165..171); distances, grid size and defaults estimated |
| Smooth Selection | removes extra points (tolerance 1.2 px + 4 % of line width) and gives smooth curve handles | person's request; tolerance estimated |
| Tip Style | Round (default) or Flat where a removed part splits a line | person's request |
| Pick distance | 7 screen px (or half the line width) | estimated |
| Point editing | drag points; drag handles (Alt breaks the pair); drag the line to bend; double-click or Ctrl+click adds a point; Del removes points (a lone point reconnects the line, a run of points cuts it) | person's request |
| Editable lines | brush, pencil, eraser, stencil, line, rectangle, ellipse and polyline; Paint, Text and selection tools flatten a layer's lines first | estimated |

## Colour tools and layer types
| Value | Setting | Source |
|---|---|---|
| Colour tools in the Tools toolbar | Edit Gradient/Texture, Paint, Paint Unpainted, Unpaint, Close Gap, Dropper | person's request |
| Vector layer | every tool; lines, paint and gap lines stay editable (paint follows reshaped lines) | person's request |
| Bitmap layer | no Pencil, Contour Editor, Edit Gradient/Texture or Close Gap (dimmed in the toolbar, "vector layers only"); everything is flattened as you draw | person's request |
| New layers | A and BG are vector; the New Layer buttons (and Layer > New Layer..., Ctrl+Shift+L) open a window to pick Vector or Bitmap; Ctrl+L adds a vector layer straight away | person's request |
| Vector layer drawing | every stroke is its own editable line (select, move, transform, reshape); redrawn sharp when zoomed in (2x-3x the project size, up to 4096 px wide) | person's request; scale steps estimated |
| Bitmap layer drawing | strokes merge into one flat picture; can only be painted or erased on | person's request |
| Bitmap pixel density | 100 % (default), 150 %, 200 %, 300 %, 400 %; picked in the New Layer window; 100 % = project size; above 100 % a full-size copy keeps strokes sharp up to that zoom | person's request (100 % default); choices estimated |
| Density bookkeeping | brush/pencil/eraser/shape strokes are drawn at full density; other changes (paint, move, merge) are copied in, enlarged smoothly; saved with the project | estimated |
| Paint | fills a closed zone, painted or not; Paint Unpainted only empty zones; Unpaint removes paint (on vector layers it never removes lines) | person's request |
| Close Gap | invisible line, ends snap to drawn pixels within 14 screen px; shown dashed while painting | person's request; snap distance estimated |
| Colour tab | separate tab: Solid / Linear Gradient / Radial Gradient swatch, start/end colours, RGB, palette | person's request |
| Gradient default | spans the painted zone's width (linear) or centre-to-edge (radial) | estimated |
| Flat Tools Toolbar | View menu: tools as a horizontal row under the toolbars | person's request |

## Paint tool
| Value | Setting | Source |
|---|---|---|
| Shortcut | Alt+I (also F); Tools > Paint | person's request |
| Paint Mode | Paint / Paint Unpainted / Unpaint (buttons in Tool Properties and the options bar) | person's request |
| Selection Mode | Lasso (default) or Marquee: drag to paint every closed zone fully inside; hold Alt for the other mode | person's request |
| Close Gap setting | 0-10 px; presets No 0, Small 2, Medium 4, Large 8 | person's request |
| Default Close Gap | 0 | person's request ("by default ... will not be able to fill") |
| Pop-up menu | right-click a Paint button: Paint, Paint Unpainted, Unpaint, Close Gap | person's request |
| Colour Picker | double-click the current swatch; saturation/value square + hue bar; HSV sliders in the Colour tab | person's request |

## Camera
| Value | Setting | Source |
|---|---|---|
| Camera toolbar | Add Keyframe at Beginning of Panel, at Current Frame (playhead), at End of Current Panel; Copy Camera from Selected Panels; Paste and Fit on Selected Panels | person's request |
| Show / hide | Windows > Toolbars > Camera; shown by default | person's request |
| End-of-panel keyframe | last frame of the panel (duration - 1) | estimated |
| Paste and Fit | keyframe times scaled to the target panel's length | person's request ("fit"); scaling rule estimated |
| New keyframe value | the camera as it currently looks at that frame (adding a key never moves the shot) | estimated |
| Between keyframes | straight (linear) move, zoom, rotation and focal length, slowed by the panel's Ease In / Ease Out; held before the first / after the last | person's request; curve estimated |
| Ease In / Ease Out | frames at the start / end of each move that speed up / slow down (0 = constant speed); stored per panel | person's request |
| Reset Camera | deletes every camera keyframe in the selected scene | person's request |
| Keyframe list | Tool Properties lists the panel's keys by frame; the picked key (or the one under the playhead) is edited | estimated |
| Reset / Delete / Go to Keyframe | starting camera at that frame / remove key / move playhead to it | person's request |
| Align Camera Key with Stage View Position | key takes the Stage view's centre, zoom and rotation (focal length kept) | person's request; rule estimated |
| Offset X, Y | pixels from the frame centre (Y up) | estimated |
| Offset Z | fields towards the drawing (12-field camera, Z 3 = 4/3 zoom), -120 to 10.8 | estimated |
| Focal Length | 36 mm default; framing scales by focal / 36; 5-300 mm | person's request (36 mm); range estimated |
| Rotation | X and Y greyed out (2D project); Z in degrees | person's request |
| Static Attributes | Pivot 0,0,0 / Near Plane 0.1 / Far Plane 1000, shown read-only (3D only) | estimated |
| Scene / Panel Duration | timecode HH:MM:SS:FF; a new panel is 1 s | person's request |
| Function Editor | Offset X/Y/Z, Rotation, Focal Length curves over the panel's frames; picked curve bright, others faint; drag keys up/down = value, sideways = frame | person's request; look estimated |
| Camera tool | drag inside the red frame = move, corner = zoom (10 %-1000 %), top dot = rotate (Shift snaps 15°); editing keys the playhead frame | estimated |
| Playback / MP4 | show what the camera sees; outside the frame is dark | estimated |

## Workspace docking
| Value | Setting | Source |
|---|---|---|
| Dockable views | Tools, Layers, Panel, Storyboard, Tool Properties, Colour, Timeline, Thumbnails (Find view removed at the person's request) | person's request |
| Dock zones | top, left, beside the stage, right, bottom, or a floating window | person's request; zone set estimated |
| Moving a view | drag its tab (or grip) onto a dock or a window edge (28 px); drop on the stage to float it | estimated |
| Floating window | drag the title bar to move (drop on a dock edge or header to dock it), corner to resize, "Dock" button returns it home | estimated |
| Resizing | drag a dock's inner edge; limits: left 40-600, beside stage 120-600, right 200-800, bottom 100-700, top 30-240 px | estimated |
| Saved | layout kept between sessions; Windows > Reset Workspace Layout restores the default (matches the reference pictures) | estimated |
| Windows menu | Workspace submenu (workspaces, current ticked; Save Workspace As; Delete Current Workspace), Toolbars submenu (each toolbar ticked when shown, Tools, Flat Tools, Toolbar Manager), then views A-Z: 3D Graph, Camera View, Colour, Effect Stack, Function Editor, Guides, Layers, Library, Message Log, Model, Panel, Panel PDF Options, PDF Export, Pitch Mode View, Project Management, Script Editor, Side View, Stage View, Storyboard, Thumbnails, Timeline, Tool Properties, Top View; Restore Default Workspace | attachments/picture-6.png |
| Not yet built | 3D Graph, Effect Stack, Guides, Library, Model, Script Editor are listed greyed out ("not available yet") | estimated |
| New views | Side View (camera seen from the side, drag to move up/down or zoom), Message Log (every status message, newest first, Clear), Project Management (file, state, size, fps, length, counts; Save / Save As / Open / Preferences) | estimated |
| Submenus | any menu entry "Name > item" opens as a submenu (also View > Onion Skin) | estimated |
| Tab area | tabs right-aligned before the Add View (+) and Close (x) buttons at the top right of each view area | attachments/picture-7.png, picture-8.png |
| Add View (+) menu | Rename Tab..., Close, Close All, then 3D Graph, Audio Levels, Camera View, Colour, Effect Stack, Function Editor, Guides, Layers, Library, Message Log, Panel, Panel PDF Options, PDF Export, Project Management, Reference View, Script Editor, Side View, Stage View, Storyboard, Thumbnails, Timeline, Tool Properties, Top View (picked view joins this area as a new tab; 3D Graph, Audio Levels, Effect Stack, Guides, Library, Reference View, Script Editor greyed: not built yet) | attachments/picture-8.png |
| Windows menu views | a view that isn't open appears as a new floating window; an open one comes to the front | person's request |
| Dropping a dragged view | over a tab: joins that set of tabs at that place; over an area: added to its tabs; cyan rectangle shows where; areas are fixed (no new splits beside a view) | person's request; fixed areas estimated |
| Stage view bar | Thumbnail mode, Grid (24 columns), Action Safe (90%), Title Safe (80%), 4:3 Safe Area, 4:3 Area, Camera Mask, Proportion Grid (thirds), Show Alignment Guides and Show Overlays (greyed, not built), Camera Label, Complete Camera Path, Reset View, Reset Rotation, Look at Selected, Point of View Mode (greyed, 3D), Light Table, Onion Skin, zoom, current layer, selected tool, colour picker swatch | attachments/picture-10.png |
| Layers panel | Show / Hide panel (folds to a 30 px strip), Opacity of the selected layer at the top right; each row: show/hide, lock/unlock (locked layers only allow Hand, Zoom, Rotate View, Camera, Dropper), thumbnail, name, enable/disable layer animation; bottom: Add Vector Layer, Add Bitmap Layer, Duplicate, Group, Delete (move / merge in the Layer menu) | attachments/picture-11.png |
| Layer animation switch | stored per layer; keyframed layer motion itself is not built yet | estimated |
| Closing a view | x on the active tab, x on a floating window, or right-click > Close | person's request |
| Adding a view | + at the end of a tab bar: Add X as a Tab (here) or Open X as a Window; Windows > Show X opens it in its usual place | person's request |
| View right-click menu | Open as Window, Dock to Top / Left / Beside the Stage / Right / Bottom, Swap Places with (any view on screen), Close | person's request |
| Toolbars | File, Edit, Storyboard, Playback, Sound, Camera, Onion Skin; all shown by default | person's request; split estimated |
| Adding / removing toolbars | Windows > Toolbars > X, or right-click the toolbar row: Show / Hide X Toolbar | person's request |
| Customize from empty space | right-click empty space in the toolbar row > Customize... (Toolbar Manager on the toolbar there, or the nearest one to the left); right-click empty space in the Tools toolbar > Customize... (Toolbar Manager on the Tools toolbar: add, remove and reorder tools; grouped tools share a button only with the group members still listed) | person's request |
| Toolbar Manager | right-click any toolbar button > Customize (or Windows > Toolbars > Toolbar Manager...); pick the toolbar at the top; Available Tools (every toolbar button, plus Export PDF, Export MP4, New Layer, Preferences) on the left, the toolbar's buttons on the right; > adds after the selected button, < removes, Up / Down reorder, double-click adds / removes; Default restores the toolbar's own buttons; OK applies (saved with the layout and workspaces), Cancel drops the changes | person's request; extra buttons estimated |
| Moving toolbars | drag a toolbar's dotted grip along the row; a marker shows where it lands; order saved with the layout and workspaces; toolbars that don't fit the row are left out | person's request; rules estimated |

## Workspaces
| Value | Setting | Source |
|---|---|---|
| Ready-made workspaces | Drawing (default), Timeline, Overview, Horizontal, Vertical, Pitch Mode, PDF View, 3D View | person's request |
| Workspace toolbar | right side of the menu bar: one button per ready-made workspace, a list (with your own), Save | person's request (placement estimated) |
| Horizontal board | 3 panels per page, information below each | person's request |
| Vertical board | 2 panels per page, information at the side | person's request |
| Pitch Mode | whole window, no menu or toolbars; Esc returns to the previous workspace | person's request |
| PDF View | page preview + PDF Settings (2/3/4 panels per page, captions to print) | person's request; settings estimated |
| 3D View | Camera view on the stage, Top view (camera seen from above), Timeline, Layers; no 3D models yet (phase 4) | person's request |
| Saved workspaces | Windows > Save Workspace As / Workspace toolbar Save; kept between sessions | person's request |

## Preferences (Edit > Preferences, Ctrl+U)
| Value | Setting | Source |
|---|---|---|
| Tabs | General, Project Settings, Naming, Colours, Interface, Camera and Stage, Tools, Import/Export, Playback, Advanced | person's request |
| Preference sets | Basic (default), Standard, Animatic, 3D, Pitch | person's request (five sets, Basic default); "Pitch" set and Basic values estimated |
| Preserve project length when adding transitions | Standard Off, Animatic On, 3D On (stored; transitions not built yet) | person's request |
| Terminology style | Standard/Animatic Animation, 3D Live Action (Scene -> "Shot") | person's request |
| Disable project name length limitation (30 chars) | Off, Off, On | person's request; 30-character limit estimated |
| Scene name increment | 1, 1, 10 | person's request |
| Scene name leading zeros (digits) | 2, 2, 3; Basic 1 (keeps "1" as in the reference pictures) | person's request; Basic estimated |
| Compact information style | Off, On, On | person's request |
| Zoom slider | Off, On, On | person's request |
| Use optimized drawings | Off, On, On (96 px thumbnails instead of 192) | person's request; effect estimated |
| Frames to preload | 120, 200, 200 | person's request |
| Panels to preload | 2, 4, 4 | person's request |
| Manual changes | saved as overrides for every set; switching sets keeps them | person's request |
| Restore All Defaults | bottom-left button, asks Yes/No, clears overrides and returns to Basic | person's request |

## Preferences window layout (from the person's picture)
| Value | Setting | Source |
|---|---|---|
| Layout | Preference Set drop-down + Load... / Save... at the top; 11 tabs across (General, Project Settings, Naming, Colours, Global UI, Camera, Tools, Import/Export, Pitch Mode, Playback, Advanced); framed groups; Restore all Defaults, OK, Cancel | attachments/picture-1.png |
| OK / Cancel | OK keeps the changes; Cancel (or Esc, or X) puts back the preferences from when the window opened | attachments/picture-1.png; behaviour estimated |
| Advanced > Memory | Levels of Undo 50, Panels in Cache 20, Auto-save (minutes) slider: 0 = Never, default 1 | picture (Undo 50, Cache 20); autosave default estimated (picture shows Never) |
| Advanced > Drawing | Delay Before Updating Thumbnails 2000 ms | picture |
| Advanced > OpenGL | Realistic Preview off, Smooth Textures on Vector Layers off, Mipmapping on, Premultiply alpha on | picture |
| Advanced > Full Scene Antialiasing | on, 4 samples (applied at the next start) | picture |
| Advanced > Optimized Playback | Optimized Drawings off, Asynchronous Loading on (3 new drawings per frame), Preload Drawings on, threads 2 (used for export), 120 frames, 2 panels | picture; async limit estimated |
| GPU group | not included (no layer effects yet) | - |
| Pitch Mode tab | controls bar on, dialogue on, background Black / Dark grey / White | estimated |

## Preferences > Display (from the person's second picture)
| Value | Setting | Source |
|---|---|---|
| Rendering | Auto (default): heavy line redraws (2+ paint fills, 4000+ points) go to a worker thread with an outline preview; Immediate: everything redraws in the frame, all thumbnails at once; Background: always on a worker thread, thumbnails too | attachments/picture-2.png; thresholds estimated |
| Renderer | Graphics card (default) or CPU reference (the processor composites the panel, as exports do); shows the graphics card's name | attachments/picture-2.png |
| Selection | "The marquee takes objects it touches" on by default: a box touching an editable line takes the whole line; off: only lines wholly inside; other drawing is cut at the box edges | attachments/picture-2.png |
| Window graphics | Automatic (default) and OpenGL work; DirectX 12 and Vulkan shown greyed "not available yet"; if a start doesn't finish, the next start uses safe OpenGL (no antialiasing); start-up log in %APPDATA%/Scene Sketches/startup.log with a Copy path button | attachments/picture-2.png; fallback estimated |

## Tool Properties
| Value | Setting | Source |
|---|---|---|
| Tool options | shown in the Tool Properties view (right dock) for the tool picked in the Tools toolbar; the old options bar under the menu is removed | person's request (attachments/picture-3.png) |
| Selection tools button | Select, Cutter and Select by Colour share one toolbar button (shows the last one used, corner mark); a click picks it and opens a list of the three; the choice shows its options in Tool Properties; V / C / W still pick them directly | person's request |
| Select tool | V or Alt+S. Vector layers: click a line to select it; lasso (default) or marquee around lines; Alt = the other mode for that selection; Ctrl+click adds (Ctrl+click on a selected line takes it out); Shift+Alt lasso/marquee takes lines out; Ctrl+A all lines; click on empty space clears. Selected lines stay editable lines (transforms move their points) | person's request |
| Select tool on bitmap layers | lasso / marquee cut out pixels (as before); a click clears the selection | estimated |
| Easy Drag | off by default: only the selected artwork (within 4 screen px) drags the selection; on: anywhere inside the box | person's request |
| Scale Pencil Line Thickness | off by default: scaling keeps pencil lines and shape outlines at their width; brush lines always scale (by the square root of the area change) | person's request; brush rule estimated |
| Select by Colour | option in Select's properties (= the Select by Colour tool); on vector layers it takes every line and paint area of the clicked colour (within the tolerance, at least 8) | person's request; matching estimated |
| Select All in Scene | button: selects the whole layer; the transform also applies to the layer of the same name in every panel of the scene | person's request; same-name rule estimated |
| Operations | Flip Horizontal, Flip Vertical, Rotate 90 CW, Rotate 90 CCW (around the selection centre), Smooth (selected lines), Flatten (selected lines and everything under them become the layer's flat drawing, so the look doesn't change) | person's request; Flatten rule estimated |
| Width / Height / Angle / Offset X / Offset Y | size of the selection in pixels; angle in degrees, positive = counter-clockwise; offset of its centre from the middle of the frame, Y up | person's request |
| Selected lines | Line Width and Use Current Colour for the selected lines | person's request |
| Selection kept | the last selection of lines comes back when you return to its panel, until a new selection is made | person's request |
| Cutter | lasso (default) or marquee cut out artwork to move, copy or delete; on vector layers the lines are split where the lasso/box edge crosses them and the pieces inside are lifted as editable lines (the layer is not flattened, so gestures keep working); a cut put back without being moved, flipped or rotated rejoins the split lines (each line stays one line); while dragging, the lasso shows only the freehand path to the pointer (no straight closing line); bitmap layers and flattened artwork are cut as pixels; Alt = the other mode for that cut; Shift+Alt lasso/box takes an area back out of the cut (while it hasn't been moved); Easy Drag shared with the Select tool | person's request |
| Use Mouse Gesture | on by default; Lasso mode, vector layers only: a quick (under 1.5 s), roughly straight (sideways drift within 12 screen px or 15% of its length, never doubling back), at least 10 px stroke deletes the part of the line it crosses between the nearest places where that line meets other lines (or the line's ends); Single Line: the first line crossed; Multiple Lines: every line crossed | person's request; thresholds and default estimated |
| Tip Style | ends left by a gesture cut: Bevel (default, cut at the gesture's angle), Flat, Round | person's request |
| Antialiasing | bitmap layers only, off by default: soft edges on lasso cuts (off: hard edges) | person's request; default estimated |
| Cutter modifiers | Alt+T (or C) picks the Cutter; Shift + lasso/box adds another part to the cut (while it hasn't moved); Ctrl cuts from every visible, unlocked layer of the panel (the current layer leads, the others move with it); Del deletes the cut; the freehand lasso (or box) outline stays on screen around the cut in green and moves with it; box handles: corners/sides scale (Shift keeps proportions), Ctrl+side skews, dragging 9-24 px outside a corner rotates (no circle handle, as in the original's pictures) | person's request (attachments picture-144..160) |
| Cutter operations | Flip Horizontal, Flip Vertical, Rotate 90 CW, Rotate 90 CCW (around the pivot point); Apply, Cancel, Delete | person's request |
| Transforming a selection (Select, Select by Colour, Cutter) | drag the artwork to move (Easy Drag: anywhere in the box); corner / side-middle squares scale (Shift keeps proportions, Alt scales from the pivot); drag 9-24 px outside a corner to rotate (Shift: 15° steps); drag a side away from its middle square to skew; the pivot point (centre by default) can be dragged and stays until the selection changes; arrows nudge 1 px (Shift 10 px); Tools > Transform: Rotate 90 CW / CCW / 180, Flip Horizontal (Alt+H) / Vertical (Alt+V) | person's request (attachments picture-172..178) |
| Several panels | Shift+click (Thumbnails) or Shift / Ctrl+Shift+click (Timeline) selects every panel from the current one to the clicked one (orange outline); pick the layer first. With the Select tool, a move / scale / rotate / delete of artwork applies to the artwork inside the same starting box on the same-named layer of the other selected panels | person's request (attachments picture-179..185) |
| Copy Layers / Paste Layer Special | Layer > Copy Layers copies the current layer (by name) from each selected panel; Layer > Paste Layer Special... (several panels selected) shows Layer Sources → Panel Destination, Cycle Once / Once Hold (default) / Loop / Ping-Pong, Overwrite existing layers with same name (on), Place layers at bottom (off) | person's request (attachments picture-181..183); defaults estimated |
| Flatten | Tool Properties button, Alt+Shift+F, Tools > Flatten: the selected lines; with nothing selected, the whole current layer. (No multi-layer selection in this app, so several layers are not flattened at once.) | person's request (attachment picture-186) |
| Group / Convert | Edit > Group Drawing Selection / Ungroup Drawings (vector layers only; grouped lines select together); right-click or Tools > Convert > Pencil Lines to Brush Strokes / Brush Strokes to Pencil Lines (thickness changes are lost) | person's request (attachments picture-187..189) |
| Alignment guides | per panel; View > Alignment Guides and the Alignment Guides toolbar (Windows > Toolbars, hidden at first): Show, Lock, Clear (this panel only), New Horizontal, New Vertical (added in the centre; adding shows guides); moved with Select or Layer Transform when unlocked; Snap to Alignment Guides (one setting for every tool, in Tool Properties / snapping menus): Layer Transform, Select, Cutter, Contour Editor, Brush, Pencil, Stamp, Eraser, Rectangle, Ellipse, Line; hidden guides don't snap. No Perspective tool exists in this app | person's request (attachments picture-190..196); snap distances estimated |
| Paint tools button | Paint, Paint Unpainted, Unpaint and Close Gap share one toolbar button (shows the last one used, corner mark); a click picks it and opens a list of the four; the choice shows its options in Tool Properties; Alt+I / F, N, U, Q still pick them directly | person's request |
| Brush button | Brush and Stencil Brush share one toolbar button (shows the last one used, corner mark); a click picks it and opens a list of the two; the choice shows its options in Tool Properties; B and J still pick them directly | person's request |
| Shapes button | Rectangle, Ellipse, Line and Polyline share one toolbar button (shows the last one used, Rectangle at first, corner mark); a click picks it and opens a list of the four; the choice shows its options in Tool Properties; R, O, L and Y still pick them directly | person's request |
| Picking a tool | clicking a tool in the toolbar brings Tool Properties to the front (keyboard shortcuts don't, so the Panel notes stay put) | estimated |

## Timeline and sound
| Value | Setting | Source |
|---|---|---|
| Timeline zoom | 4 px per frame (0.3-40) | estimated |
| Sound format | stereo 44.1 kHz; WAV/OGG/FLAC direct, MP3/M4A via FFmpeg | estimated |
| Clip volume | 0-200 %, 100 % default | estimated |
| Clip snapping | to whole frames, panel edges and playhead (Alt for free); Snapping toggle in bottom bar | attachments/picture-13.png; snap distance estimated |
| Linked clips | follow their panel when retimed or reordered | person's note |
| Video track (V1) | holds imported PNG pictures full frame; eye (show/hide) and lock toggles | attachments/picture-13.png |
| Transitions | Dissolve, Wipe, Slide between panels (default half a second) | attachments/picture-13.png; default duration estimated |
| Layer animation track | per-layer X/Y, scale, rotation, opacity keyframes (< + > buttons); interpolated linearly | attachments/picture-13.png |
| Audio track controls | Mute, Solo and Lock per track | attachments/picture-13.png |
| Timeline bottom bar | Audio Scrubbing, Snapping, Overwrite Clips, Animatic Editing Mode, Timeline menu, Reset Zoom, Zoom Slider | attachments/picture-13.png |
| Thumbnails view | grouped by sequence (blue band) and scene (expand/collapse [-] / [+]); Expand All / Collapse All on top-right; drag handle; per-panel layer strip with vertical names, lock and eye | attachments/picture-12.png |

## Saving and export
| Value | Setting | Source |
|---|---|---|
| Autosave | 3 s after a change, at most every 20 s, and on quit | estimated |
| Backup | previous file kept as .inkreel.bak on every save | estimated |
| PDF | US Letter landscape, 3 panels per page with dialogue/action/slugging/notes | estimated |
| MP4 | H.264 + AAC 192 kb/s via FFmpeg; built-in H.264 writer (sound as WAV beside it) without FFmpeg | request |

## Controls
Tool keys: V Select, A Contour Editor, G Edit Gradient/Texture, N Paint Unpainted, U Unpaint, Q Close Gap, C Cutter, W Select by Colour, B Brush, J Stencil, P Pencil, T Text, E Eraser, F Paint, L Line, R Rectangle, O Ellipse, Y Polyline, I Dropper, H Hand, Z Zoom, M Layer Transform. Space plays/pauses (hold + drag pans Stage, Timeline and Function Editor; hold + middle-mouse drag zooms Stage). Ctrl+Alt+drag rotates Stage; Alt+Shift+V / Alt+Shift+C (and View menu) rotate 30° CW / CCW (V and C remain Select / Cutter). 2 / 1 zoom in / out; Shift+N Reset Pan, Shift+M Reset View, Shift+X Reset Rotation, Shift+Z Reset Zoom, Ctrl+Alt+Shift+F Toggle Full Screen (from the person's navigation table). Left/Right change panel. Ctrl+P new panel, Ctrl+D duplicate, Ctrl+Z/Y undo/redo, Ctrl+S save, Ctrl+F Find in Captions, F1 Keyboard Shortcuts.

## Top Menu and Toolbars
| Value | Setting | Source |
|---|---|---|
| Top menus | File, Edit, View, Play, Storyboard, Layer, Camera, Clips, Caption, Tools, Windows, Help | person's request (Top Menu table) |
| Navigation tool group | Hand, Zoom and Rotate View share one button in the Tools toolbar (with 3D Navigation entries greyed out) | attachments/picture-14.png |
| Storyboard & Playback toolbar extras | New Sequence, Smart Add Panel, New/Delete Transition, First Frame of Selection, Play Selection, Sound, Camera View available in Toolbar Manager | attachments/picture-15.png |

## Brushes, Pencils & Colour View
| Value | Setting | Source |
|---|---|---|
| Brush / Pencil shortcuts | B / Alt+B (Brush), P / Alt+9 (Pencil), Alt+I (Paint) | attachments/picture-16.png, picture-17.png |
| Tool Properties (Brush / Pencil) | Presets selector, Maximum Size slider/number, and `>` arrow opening Brush/Pencil Properties dialog | person's request, attachments/picture-16..18.png |
| Procedural textures | Solid, Paper Grain, Charcoal, Chalk, Stipple (Brush samples canvas bitmap space; Pencil samples arc-length stroke space and updates on reshape; different-colour textured brush strokes do not flatten together) | attachments/picture-19.png, picture-20.png |
| Drawing stroke modifiers | Hold O + click-drag to resize tool (tap O switches to Ellipse); Shift straight line; Shift+Alt horizontal/vertical line; Ctrl close shape; Alt before/during stroke snaps start/end to nearby artwork (Alt+click without drag picks colour) | person's request (Brush / Pencil TIPS) |
| Colour view | Current colour swatch, Opacity percentage, Solid/Gradient mode, RGB & Hue/Sat/Value gradient sliders, `+` / `-` Swatches | attachments/picture-16..18.png |


## Layer toolbar
- Buttons, top to bottom: New Vector Layer, New Bitmap Layer, Delete Layers, Lock/Unlock Layers, Auto Light Table, Spread Layer Motion (attachments picture-21/22).
- Sits on the left under the Tools toolbar; Windows > Toolbars > Layer shows/hides it (picture-22).
- Preferences > Global UI > "Display the Layer toolbar horizontally" moves it into the top toolbar row, after Edit, on the next start (person's text: restart needed).
- Lock/Unlock Layers: toggles the selected layer (and a group's layers).
- Auto Light Table: turns the light table on/off (same state as Shift+L).
- Spread Layer Motion: within the scene, all panels after the current one or a given number (default 1, estimated). A panel without a layer of the same name gets a new layer with the drawing duplicated (picture-22). The move continues at the speed of the last two keys (estimated); opacity is copied.


## Pencil tool (attachments picture-23..34)
- Tool Properties: preview (tip + stroke + arrow to the Pencil Properties dialog), Maximum Size, Centerline Smoothing, Start/End (Round/Flat) and Join (Round/Mitre/Bevel), Presets (Pencil 1 = 5, Pencil 2 = 10, Pencil 3 = 20, Fixed Thickness = 2 and 10) with New/Delete/menu (Rename, Import/Export .xml, Small/Large Thumbnail, Stroke View), drawing options (Draw Behind, Auto Fill, Trim Extra Lines, Align Handles After Trim, Auto Flatten, Auto-Close Gap, Snapping).
- Dialog: Size and Smoothness (Max/Min Size, Centerline/Contour Smoothing, Max/Min Opacity, Shape) with Size/Opacity Properties pop-ups (Pressure/Tilt/Speed + Invert, Speed Sensitivity, Taper by distance/percentage, Start/End Taper, Fade Distance); Texture tab (palette, New/Delete/Rename, Use as Default).
- Estimated: mitre limit 4, corners kept above 50 deg turns, gaps closed up to size + 6 px, speed reaching the minimum at 4000-300 px/s by sensitivity. Pen tilt isn't read (treated as upright).
- Auto Flatten on pencil lines cuts the new line and the lines it crosses into separate lines at the crossings.

## Brush tool (attachments picture-35..65)
- Tool Properties: preview + arrow, Maximum Size (Flow and Opacity on bitmap layers), 20 presets, options Draw Behind, Auto Fill (stroke colour), Stencil Brush (Overlay / Repaint), Auto-Flatten (vector layers; merges into the artwork), Snapping.
- Dialog tabs: Tip (Solid/Textured type, tip library + import/export/delete, Max/Min Size + Size Properties, Roundness & Angle, Pen Tilt Sensitivity, Angle Function, Hardness, Spacing, Count, Randomness: size, angle, spacing, count, offset X/Y 0-300 %), Smoothing (vector only), Transparency (Antialiasing, Max/Min Flow + Flow Properties, Max/Min Opacity + Opacity Properties, Random Flow/Opacity), Dual Tip (tick to enable; Multiply / Colour Dodge / Combine), Paper Texture (tick to enable; texture grid + import; Scale, Additive, Aligned).
- Flow builds up stamp by stamp; opacity caps the stroke. Random marks are seeded per line so it redraws the same.
- Estimated: Colour Dodge mix, Repaint strength, textured tip pictures (own designs). Azimuth/Twist and tilt need pen data that isn't read yet.

## Layer Transform tool (attachments picture-66..71)
- Tool Properties groups: Layer Transform, Animated Layer Operations, Keyframes, Scene/Panel Duration.
- Layer Transform: Easy Drag (off by default: drag only on artwork; on: anywhere inside box), Show Translate / Rotate / Scale Controls (all on by default), Show 3D Bone Controls (greyed, phase 4), Snapping (toggle on click; right-click or double-click for Snap to Contour, Snap to Alignment Guides [phase 3], Snap and Align), Snap to 3D Surface (greyed, phase 4).
- Snap distance: 8 screen px (estimated).
- Animated Layer Operations: Flip Vertical, Flip Horizontal, Rotate 90 CW / CCW, Reset Pivot (camera frame centre; also Layer > Pivot > Reset Pivot), Center Pivot on Selection (artwork bounds centre; also Layer > Pivot > Center Pivot on Selection), Snap to Ground (greyed, phase 4), Offset X / Y, Width / Height (%) with ratio Lock (on by default), Angle (counter-clockwise).
- Keyframes: Add Keyframe, Reset Keyframe, Delete Keyframe, Previous / Next Keyframe, Function Editor, Ease In / Ease Out (frames per layer), Offset X / Y (Z greyed), Scale X / Y (Z greyed), Rotation Z (X / Y greyed).
- Scene / Panel Duration: HH:MM:SS:FF timecode read-out for the selected scene and panel.

## Paint tool Bitmap Options (attachments picture-73..77)
- Paint Tool Options group: Selection Mode (Lasso / Marquee), Paint Mode (Paint / Paint Unpainted / Unpaint), Apply to All Visible Layers, Close Gap (0-10 px and None/Small/Medium/Large presets).
- Bitmap Options group: Source -> Alpha threshold (0-255, default 255), Colour Tolerance (0-255, default 0), Maximum Overlap (0-50 px, default 0), Antialiasing (default on).
- Alpha separates transparent (< Alpha) and opaque (>= Alpha) zones: transparent zones paint behind semi-transparent pixels (making them opaque); opaque zones recolour semi-transparent pixels without altering alpha.
- Maximum Overlap expands past the fillable zone into borders (behind outlines) and fills into any other fillable zone reached within the overlap distance.
- Antialiasing smooths fill edges against empty background without bleeding over existing antialiased outlines.

## Exporting a Movie (attachments picture-78..92)
- File > Export > Movie... opens the Export to Movie dialog (plus File > Export > PDF Storyboard... and File > Export > MP4 Animatic...).
- Destination Path (folder browser + File Pattern), Movie Format (QuickTime Movie .mov, Windows Media Video .wmv, H.264/MPEG-4 .mov, MP4 Video .mp4, Flash .swf, Jpeg .jpg, Targa .tga, PNG .png, Scripted Movie).
- Transparent Background (for PNG, TGA, and alpha QuickTime codecs), Movie Options (WMV Variable Bit Rate Quality 1-100 and Sound + Profile; Flash Protect From Import, Compress, JPEG Quality; QuickTime Codec & Sound; Scripted post-render command).
- Resolution (Full / Half / Quarter Size), Colour Space (Project Working Colour Space / sRGB / Rec. 709), One Clip (per Project / per Sequence / per Scene), Include Transitions.
- Export Range tab: All, Selected Scenes (Scenes Picker with Sequence/Scene filters, click, Ctrl+click, Shift+click, sequence select), Current Scene, Current Panel, Tracked Panels (panels marked via Storyboard > Track Changes).
- Burn-In tab: Print Time Code, Print Scene Names and Panel Numbers, Print Additional Duration (Units: Time Code or Frames; Repeat: per Panel / per Scene / per Sequence).
- Camera Grids tab: Title Safe Area (80%), Action Safe Area (90%), 4:3 Safe Area, 4:3 Reference.
- Captions tab: Print Captions (None, Dialog, Action Notes, Slugging, Notes), Font, Height % (default 3%), Position (6 anchors, default Bottom Centre), Max Lines (default 2, ellipsis truncation), Text Colour, Bg Colour toggle + swatch.
- Open document/folder after export checkbox (skipped in automated tests).
- Estimated: Scripted Movie runs an optional shell command after writing PNGs; without FFmpeg, WMV export reports that FFmpeg is required, while MOV/MP4 use the built-in H.264 writer and PNG/TGA/JPEG/SWF use pure-Rust encoders.

## PDF Profiles, Panel PDF Options, and PDF Export Analysis (attachments picture-93..101)
- Panel PDF Options (`Panel PDF Options` / `PDF Settings` view): per-panel overrides for Export to PDF, Force new page, Full Page, Maximum height for fullpage (%), Expand, Zoom Level (%), Export All Captions, Caption List (`...` dialog), Spread Captions, Caption Font Scale (%), Shrink Text to Fit, Export Sketch, plus Preview... and Restore All From Profile.
- Export to PDF dialog (`File > Export > PDF...`): Destination Path + Browse, PDF Export Parameters list with 9 built-in profiles (`3 Panels Horizontal`, `3 Panels Vertical`, `Full page`, `Overview 2x4 panels`, `Overview 4x3`, `Overview 8x10`, `Typical Japanese Format`, `Alternate Vertical Layout`, `Alternate Japanese Layout`), New/Delete/Duplicate/Edit Profile + `.sbpdf` Export/Import menu (saved in `pdfoptions.xml`), Export Range (`All`, `Selected Scenes` with Scenes Picker, `Current Scene`, `Current Panel`, `Tracked Panels`), Document Security tab (open password + print/copy/change permissions), Open document after export.
- PDF Export view (`Window > PDF Export` / `PDF View` workspace): Profile selector + `Edit...`, collapsible Export Range, Analysis (`Analyse` checking Text Overflow, Text Overlap, Camera Pan; `Filters` menu with Show Ignored; `Select All`, `Restore Ignored`, `Ignore`), `Preview...`, `Export...`.

## Export Bitmap, Audio, Layout, and Current Image (attachments picture-102..117)
- Export Bitmap (`File > Export > Bitmap...`): `.jpg`, `.tga`, `.psd` (Preserve Layers with separate drawable layers + camera move layer), `.png`; Resolution (`Full`, `Half`, `Quarter`, `Double`, proportional `Custom`), Image Zoom Level (0-400%, default 85%), Colour Space, Transparent Background, Camera Frame / All Camera Frames / Rectify Static Camera / Include Camera Path / Camera Scaling / Maintain Size / Expand Render Area / Snapshots, Export Range, Burn-In, Captions.
- Export Audio (`File > Export > Audio...`): `.wav` export with Track Mode (`Individually`, `Merged`, `Individually and Merged`), Break Mode (`Don't Break`, `Per Scene`, `Per Sequence`, `Per Act`), Sample Rate (`8000`–`48000` Hz), Bit Depth (`8` / `16` bit), Channels (`Mono` / `Stereo`), Export Range.
- Export Layout (`File > Export > Layout...`): `.tga`, `.jpg`, `.psd` (layers preserved with optional Transparent Background and separate `"Camera Frames"` layer), `.png`; Base Image Size (`Full`/`Half`/`Quarter`), Colour Space, Expand Render Area %, Scale Image Up to Smallest Camera Frame + Limit Image Size (4096 px), Export One Image Per Layer + Apply Layer Motion to Camera, Print Camera Frames / Each Keyframe / Camera Labels (`A`, `B`, ...), Export Range.
- Export Current Image (`File > Export > Export Current Image...`): exports the current visible frame to `.png`, `.tga`, `.jpg`, or layered `.psd` without captions or camera frame.

## Welcome Screen (attachment picture-123)
- Opens on application launch in normal mode and via `Help > Show Welcome Screen`.
- Left pane (`Create a New Project`): Project Name, Project Directory + Browse, Project Format, Project Title/Subtitle, Colour Space, Camera Size presets (`HDTV_1080p24`, `HDTV_720p24`, etc.) with `+` / `-` custom preset management saved in `resolution-presets.json`, Width, Height, Frame Rate, Field of View, and `Use compact file structure`.
- Right pane (`Recent Projects` + `Open Project...`): lists recently opened/created projects from `recent-projects.json` for one-click loading, plus file browser open.
- Bottom bar: `Close`.

## Importing Images & Audio (attachments picture-132..143)
- `File > Import > Images as Scenes...`: multi-file picker (`.png`, `.jpg`, `.bmp`, `.tga`, `.psd`) creating one new scene at the end of the project per image in alphanumerical order.
- `File > Import > Images as Layers...`: multi-file picker inserting imported images as bitmap layers on top of the current panel's layers in alphanumerical order; multi-layer `.psd` files prompt `Yes` (split each PSD layer into its own layer) / `No` (flatten into a single layer).
- Drag & drop images from Explorer/Finder: dropping onto Stage View, Camera View, or Layers view adds layers to the current panel; dropping onto a Thumbnails card or Timeline panel adds layers to that target panel.
- Audio Playback toggle: Sound button in Playback toolbar and `Play > Audio Playback` menu item.
- `File > Import > Sound Clip...` / Timeline right-click > `Import Sound Clips...`: opens `Import Sound Clips` dialog with `Source Sound Clips` (+ Browse multi-file picker), `Target Audio Track` (`New Audio Track` / `Current Audio Track`), `Target Frame` (`First Frame` / `Current Frame`), `Import Rule` (`Overwrite Existing Sound Clips` / `Fill Next Available Frames`), and `Set as default and don't show dialog again`.
- Drag & drop sound files onto a Timeline audio track: places clips sequentially onto that track starting at the dropped timeline position.
- New Audio Track: `Storyboard > New > New Audio Track`, Timeline header `New Audio Track`, or right-click audio track / empty track space > `New Audio Track` (adds `A{n}` and selects it).
