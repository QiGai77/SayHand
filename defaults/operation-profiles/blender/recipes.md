# Native accelerated workflow packs

## mechanical-base
Plan units/coordinate datum first. For a rectangular plate start with centered cube and read exact X/Y/Z from N Item/Dimensions; explicit mm suffix in property fields if appropriate. If using numeric Edit mesh scaling, default cube is 2 Blender units wide, so half the desired dimensions in configured units. Keep scale 1 for predictable geometry, or Ctrl+A > Scale on the intended object before operations sensitive to scale. Round only the vertical corner edges in edge mode if the brief requires planar corner radii; Ctrl+B then exact offset/profile/segments via tool or F9. Do not bevel every edge just because corners need R.

## holes-boolean
Use known cutter center and radius = diameter/2; set cylinder height beyond both faces, correct axis, adequate vertices. Select original solid and assign Boolean Difference modifier target; use Exact if available. Inspect first cut from opposite orthographic views before duplicating. Duplicate cutter with Shift+D then axis + exact offset. Group multiple verified closed cutters via collection or one cutter mesh only when appropriate, and validate boolean before applying. A tiny overlap when unioning pieces avoids merely tangent solids; never shrink or move a required outer dimension. No deleting cutters until their modifier result is applied and checked.

## symmetric-flange
Set datum at flange center; Shift+S Cursor to World Origin if datum is zero, verify pivot 3D Cursor in period pie. Create first cutter at bolt circle radius; duplicate (Shift+D, Esc to end duplicate's move), then R Z exact angle Enter about the datum. For N evenly spaced holes use 360/N. Repeat duplicate+rotate, NOT Shift+R after a rotation (it would merely rotate). Verify center, distance, count and hole axes from top. For many copies, use native Array with object offset only after setting suitable origin, empty axis, count and no unwanted relative offset.

## bracket
Build first ear from a measured rectangular section and cap matching given radius; ensure its axial bore and base overlap preserve external dimensions. Validate ear height, thickness, hole centre/diameter and closed geometry before Shift+D exact axis offset or Mirror. Union checked with base, not Ctrl+J. Avoid modeling left and right separately. Use orthographic and local inspection; check net gap between ears not centre spacing. Preserve required overall height.

## gear
Do not fake teeth with a smooth cylinder. Verify tooth count, pitch/outer/root radii, thickness, bore and symmetry definition; if no actual involute profile is specified, label approximation, don't claim precision gearing. Use one verified tooth/profile and native rotational duplication/Array with proper datum; avoid clicking each tooth. Check pitch geometry, teeth count, bore and watertight union. Do not assume add-ons or external assets exist.

## topology-qa
Before destructive repairs save separate version. Select target object only; in Edit Mesh start deselected, edge/vertex mode, F3 Select Non-Manifold; read selected count and mesh statistics. Check normals via overlays/Shift+N where appropriate, connected components using linked selection; if repair needed Merge by Distance at a deliberate tolerance, inspect affected areas. Non-manifold zero alone does not prove no intersecting/internal faces. Check sections, modifier results, dimensions, unwanted loose parts and save/reopen native .blend if required.

## uv
Check edit mesh and face selection. Mark seams (F3 Mark Seam), select intended geometry, U unwrap menu. UV Editor G/R/S, A and Alt+A, numpad_decimal frame selected, Home frame all; use F3 Pack Islands/Minimize Stretch only in correct editor. Verify island overlap, texel density and seam quality as applicable, no accidental changes to other meshes.

## nodes-material
Keep focus in Shader/Geometry/Compositor editor, not 3D view. Shift+A or F3 search named node, G move, Shift+D duplicate, M mute in node editor, Ctrl+G group if supported and asked, Tab enter/exit group context, Home/frame selected navigation. Connect correct socket types; verify active material/object, graph output and rendered preview. Build one working chain before duplicating. Do not conflate Node M with Mesh merge.

## animation
Object/pose context: I insert keyframe per current keying set; verify frame and channels. Timeline Shift+Left/Right jump ends when supported; Left/Right frames; Space playback (factory). Graph/Dope Sheet A, Alt+A, B, G, S, Shift+D; confirm editor, channel selection, curve interpolation via F3 or menus. Use exact frame numbers in focused fields; do not accidentally render a whole animation. Verify start/end, keyframes and preview.

## sculpt-curve-render
For sculpt verify scale and selected mesh before Sculpt Mode, brush size/strength and symmetry; avoid guessed brush shortcuts if keymap changed, F3/toolbar and stroke test. For curves select points/handles, G/R/S, E when context allows, explicit bevel depth/geometry in properties. For camera/render numpad0 checks camera framing; Ctrl+Alt+numpad0 align active camera to view only if requested and correct camera selected; F12 render image only with user-requested output; inspect settings, lighting, output location. Do not change unrelated objects or scenes.
