# Bundled desktop operation playbooks

The five Markdown guides are bundled with the executable. The agent selects a small guide locally and appends it to its existing screen request. They are advisory only; neither the guides nor their app classifier dispatch input.

Default shortcuts are based on the official manuals; keyboard mappings, editions and localized menus vary. Verify the live UI rather than assuming a version or remapping. Relevant references:

- [Microsoft Windows shortcuts](https://support.microsoft.com/en-au/accessibility/windows/keyboard-shortcuts-in-windows)
- [Microsoft File Explorer navigation](https://support.microsoft.com/en-us/accessibility/windows/use-a-screen-reader-to-explore-and-navigate-file-explorer-in-windows)
- [Blender mesh selection and modes](https://docs.blender.org/manual/en/5.1/modeling/meshes/selecting/introduction.html)
- [Blender extrude faces](https://docs.blender.org/manual/en/latest/modeling/meshes/editing/face/extrude_faces.html)
- [KiCad PCB editor](https://docs.kicad.org/10.0/en/pcbnew/pcbnew.html)
- [KiCad schematic editor](https://docs.kicad.org/10.0/en/eeschema/eeschema.html)

The same current-screen checks and configured confirmations still apply. A recognized engineering foreground also pins subsequent batched keystrokes to the original window; if a different native dialog/window gets focus, the executor refuses that step and requests fresh evidence. No automation scripts, old pointer coordinates or remembered permissions are used. A native dialog that remains within the same window may still change focus internally, so the model must stop at that boundary.

## Reproducible checks

- `cargo test --locked --bin sayhand operation_profiles` verifies selection, focus pinning, no stale specialist on switch, no duplication in a stateful model request, and config compatibility.
- Real task acceptance: compare playbooks on/off using identical model/effort/resolution, same starting state and fresh artifacts; do at least three independent repetitions with the same UI-only rules. Record steps, model requests, wait time, total time, wrong inputs, recoveries and actual artifact checks.
  - Windows: create a disposable folder, rename files, navigate and verify final names without affecting existing files.
  - Blender: a fresh, ordinary bracket with exact outer dimensions and a through-hole; verify native dimensions, connected geometry and non-manifold check before saving.
  - KiCad: a fresh low-voltage LED board with connector, resistor and LED; verify actual pin/net mapping, board outline, ERC, DRC, unconnected count and native project save.
  
These are planned acceptance tasks, not benchmarks already performed.
