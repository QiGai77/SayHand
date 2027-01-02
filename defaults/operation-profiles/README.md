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

### Screen-change hot path

The frame-difference and motion-history hot paths use exact-equivalent kernels. On x86-64 with AVX2, four sampled BGRA pixels are compared per 32-byte load; non-AVX2 machines and partial edge blocks use scalar comparison. Masked 8×8 cells, every-other-pixel sampling, RGB difference threshold (>24), alpha exclusion, tile/cell counts and all existing settle/drift thresholds stay unchanged. Identical immutable pixel buffers skip scanning. Motion history uses one bounded first/last/count accumulator per tile instead of a dynamic vector of times per tile, with unchanged display-switch, time-span and recency rules. No extra inference, requests or changes to target safety.

Offline CPU benchmark (Rust 1.101.0, optimized build, Linux Intel Xeon Platinum 8573C, AVX2, synthetic data, serial run; median over seven rounds):

| Hot path | Previous | Optimized | Speedup |
| --- | ---: | ---: | ---: |
| Masked 2560×1600 frame tile counts, 32 frames/round | 6.074 ms/frame | 1.201 ms/frame | 5.06× |
| Motion history, 1,000 tiles and 24 observations, 500 calls/round | 228.55 µs/call | 71.47 µs/call | 3.20× |

All benchmark count arrays and motion flags are identical to the reference implementations. This measures CPU stages, not full Windows task latency, model reasoning, or network throughput. Reproduce without an account or GUI:

```bash
rustc --edition=2024 --test -O src/frame_diff.rs -o frame-diff-test
./frame-diff-test --test-threads=1
./frame-diff-test --ignored --nocapture --test-threads=1
```

Windows regression also runs the existing frame-settle/drift tests. Keep the real-task A/B acceptance gates above; model selection, gateway latency, display timing and target verification still affect end-to-end speed.

The full frame module and new kernels also passed 24 host regression tests (21 existing frame tests plus 3 parity/boundary tests), with two optional benchmark tests run separately.
