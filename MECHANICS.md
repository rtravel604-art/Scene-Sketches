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
| Layer kinds | Bitmap, Group (now); Vector, 3D reserved | request + person's note |

## Drawing
| Value | Setting | Source |
|---|---|---|
| Brush size / hardness | 8 px / 75 % | estimated |
| Pencil size | 3 px, textured edge | estimated |
| Eraser size | 24 px | estimated |
| Stencil brush size | 24 px, paints only over existing artwork | tool list |
| Stamp size / spacing | 28 px / 140 % of size; shapes Star, Leaf, Grass, Square, Ring | estimated |
| Shape line width | 4 px | estimated |
| Text size | 48 px | estimated |
| Smoothing | 35 % | estimated |
| Pressure to width | brush 12-100 %, pencil 55-100 %, stamp 60-100 % | estimated |
| Pen pressure range | Windows pen 0-1024 mapped to 0-1 | Windows pointer API |
| Fill tolerance | 32 of 255; close gaps None/2/4/8 px | estimated |
| Zoom range | 5 % - 1600 %, wheel step x1.15 | estimated |
| Undo depth | 60 steps | estimated |
| Onion skin | 1-3 panels each side, previous red, next green, 45 % | estimated |
| Safe areas | 90 % and 80 % of the frame | picture-2 dashed rectangles |

## Contour Editor
| Value | Setting | Source |
|---|---|---|
| Position | tools bar, right below Select; key A | person's request |
| Selection method | Lasso (default) or Marquee | person's request |
| Smooth Selection | removes extra points (tolerance 1.2 px + 4 % of line width) and gives smooth curve handles | person's request; tolerance estimated |
| Tip Style | Round (default) or Flat where a removed part splits a line | person's request |
| Pick distance | 7 screen px (or half the line width) | estimated |
| Point editing | drag points; drag handles (Alt breaks the pair); drag the line to bend; double-click or Ctrl+click adds a point; Del removes points (a lone point reconnects the line, a run of points cuts it) | person's request |
| Editable lines | brush, pencil, eraser, stencil, stamp, line, rectangle, ellipse and polyline; Paint, Text and selection tools flatten a layer's lines first | estimated |

## Colour tools and layer types
| Value | Setting | Source |
|---|---|---|
| Colour tools in the Tools toolbar | Edit Gradient/Texture, Paint, Paint Unpainted, Unpaint, Close Gap, Dropper | person's request |
| Vector layer | every tool; lines, paint and gap lines stay editable (paint follows reshaped lines) | person's request |
| Bitmap layer | no Contour Editor or Close Gap (dimmed in the toolbar); everything is flattened as you draw | person's request |
| New layers | A and BG and "New Layer" are vector; "New Bitmap Layer" in the Layer menu | estimated |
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
| Between keyframes | eased (smoothstep) move, zoom and rotation; held before the first / after the last | estimated |
| Camera tool | drag inside the red frame = move, corner = zoom (10 %-1000 %), top dot = rotate (Shift snaps 15°); editing keys the playhead frame | estimated |
| Playback / MP4 | show what the camera sees; outside the frame is dark | estimated |

## Workspace docking
| Value | Setting | Source |
|---|---|---|
| Dockable views | Tools, Layers, Panel, Storyboard, Tool Properties, Colour, Find, Timeline, Thumbnails | person's request |
| Dock zones | top, left, beside the stage, right, bottom, or a floating window | person's request; zone set estimated |
| Moving a view | drag its tab (or grip) onto a dock or a window edge (28 px); drop on the stage to float it | estimated |
| Floating window | drag the title bar to move (drop on a dock edge or header to dock it), corner to resize, "Dock" button returns it home | estimated |
| Resizing | drag a dock's inner edge; limits: left 40-600, beside stage 120-600, right 200-800, bottom 100-700, top 30-240 px | estimated |
| Saved | layout kept between sessions; Windows > Reset Workspace Layout restores the default (matches the reference pictures) | estimated |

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

## Timeline and sound
| Value | Setting | Source |
|---|---|---|
| Timeline zoom | 4 px per frame (0.3-40) | estimated |
| Sound format | stereo 44.1 kHz; WAV/OGG/FLAC direct, MP3/M4A via FFmpeg | estimated |
| Clip volume | 0-200 %, 100 % default | estimated |
| Clip snapping | to whole frames (Alt for free) | estimated |
| Linked clips | follow their panel when retimed or reordered | person's note |

## Saving and export
| Value | Setting | Source |
|---|---|---|
| Autosave | 3 s after a change, at most every 20 s, and on quit | estimated |
| Backup | previous file kept as .inkreel.bak on every save | estimated |
| PDF | US Letter landscape, 3 panels per page with dialogue/action/slugging/notes | estimated |
| MP4 | H.264 + AAC 192 kb/s via FFmpeg; built-in H.264 writer (sound as WAV beside it) without FFmpeg | request |

## Controls
Tool keys: V Select, A Contour Editor, G Edit Gradient/Texture, N Paint Unpainted, U Unpaint, Q Close Gap, C Cutter, W Select by Colour, B Brush, J Stencil, K Stamp, P Pencil, T Text, E Eraser, F Paint, L Line, R Rectangle, O Ellipse, Y Polyline, I Dropper, H Hand, Z Zoom, M Layer Transform. Space plays/pauses (hold + drag pans). Left/Right change panel. Ctrl+P new panel, Ctrl+D duplicate, Ctrl+Z/Y undo/redo, Ctrl+S save. All estimated (the original's bindings were not available).
