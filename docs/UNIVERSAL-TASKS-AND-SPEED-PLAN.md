# Project Glide — 360° Universal Task & Speed Plan

> **Goal:** Make Project Glide genuinely fast, reliable, and creative across **every** desktop workload — **PowerPoint, Word, Excel (formulas & financial sheets), Blender, video editors, audio editors, Paint, browsers, and custom business software** — not just simple Paint demos.

---

## 1. Core Architectural Principle: Structured First, Pixels Last

Clicking buttons one pixel at a time across menus and dialogs is the #1 reason desktop agents feel **slow (30–60+ seconds)** and **fragile** compared to OpenAI Skydive.

Every task should automatically route through the **fastest reliable tier** inside Glide's single Safety Gate:

| Tier | Method | Latency | Best For |
| --- | --- | --- | --- |
| **1. Direct App API / Script / File Engine** | Generate & run structured artifacts or app scripts in one shot | **1–5 sec** | Excel formulas/sheets, Word docs, PowerPoint decks, Blender 3D scenes, SVG/raster artwork, FFmpeg/audio edits |
| **2. Built-in App MCP / Plugin** | Typed semantic tool calls behind Glide's unified Safety Gate | **0.5–3 sec** | Browsers, code editors, databases, enterprise APIs |
| **3. Windows UI Automation (UIA)** | Semantic control tree invoke/toggle/select/set-value + verification | **1–4 sec** | Dialogs, filters, exports, Settings, company ERP/desktop forms |
| **4. Visual Mouse/Keyboard Fallback** | Batched coordinates + low-latency delta capture + cursor/highlights | **3–10 sec** | Custom canvas apps, legacy software, visual checks |

---

## 2. Concrete Adapters by Workload ("1,000 Types of Work")

### A. Excel & Complex Financial Sheets
- **Do NOT** click cell A1, type, press Tab, click Formula Bar 80 times.
- **Adapter:** Read/write `.xlsx` directly (Rust `calamine` / `rust_xlsxwriter` or Excel **COM automation** when the workbook is already open live) with real formulas (`XLOOKUP`, `SUMIFS`, `IRR`, `NPV`, pivot-ready tables, conditional formatting, charts, frozen headers, column widths).
- **Verify:** Re-open/recalculate in Excel, assert zero `#REF!`, `#DIV/0!`, `#VALUE!`, `#NAME?` errors, and visually inspect the rendered sheet snapshot.

### B. PowerPoint (PPT) & Presentations
- **Do NOT** drag rectangles and text boxes around manually with the mouse.
- **Adapter:** Structured slide-deck builder (template theme, typography scale, visual hierarchy, charts, speaker notes, vector icons, crisp alignment) outputting `.pptx` directly or driving live PowerPoint via COM.
- **Verify:** Render slide thumbnails, check text overflow/overlap, open straight in PowerPoint for live user edits.

### C. Word Documents & Reports
- **Adapter:** Structured document generator / live Word COM (heading styles, TOC, styled tables, margins, headers/footers, page breaks, tracked edits, formatting cleanup).
- **Verify:** Check pagination and export preview before finishing.

### D. Blender (3D Modeling, Lighting, Animation)
- **Adapter:** Execute guarded **`bpy` Python scripts** via a local Blender bridge (zero blind viewport clicking!), plus **WGC/DXGI** capture fallback (since GDI `BitBlt` can miss OpenGL/Vulkan viewports) to visually verify the rendered angle and iterate on lighting/materials.

### E. Video Editing & Audio Editing
- **Adapter:** Use **FFmpeg** / structured timeline recipes for deterministic cuts, silence removal, captions, loudness normalization (`loudnorm`), format conversion, B-roll overlays, and audio cleanup — and open/import the result straight into DaVinci Resolve / Premiere / CapCut / Audacity when interactive fine-tuning is needed.

### F. Paint & Creative Drawing (Why a Drawing Took 58 Seconds!)
- Even on the newer native engine tested by Astra, **58 seconds** happens when:
  1. The LLM generates huge sequential coordinate JSON arrays before execution starts (~15–30s wait).
  2. Dragging dozens of manual mouse strokes with slow animation/sleep pacing + per-step UI waits eats another 20–30s.
  3. Paint tool selection (colors, fill bucket, shapes, brushes) is done via slow UI round-trips instead of batched primitives.
- **Fix (2 paths):**
  - **Fast creative mode:** Generate clean vector/raster art programmatically (SVG / `tiny-skia` / high-res PNG) in **< 2s** and open/paste straight onto the Paint canvas when the user wants rich, creative artwork.
  - **Live hand-drawn mode:** Batch strokes into fast native primitives (`shapes.rs` + real Paint shapes/fill bucket/RGB picker/zero unnecessary sleeps between strokes in the same shape) + one quick 360p check frame after each layer (targeting **< 8–12s** instead of 58s!).

### G. Company Software & Repeated Business Tasks
- **Semantic Workflow Replay ("teach once"):** Expand `workflows.rs` beyond toggle/radio/tab changes to a full typed **Workflow IR** (app fingerprint, UIA selector + role/name fallback, parameterized dates/inputs, Excel/file handoff, post-step assertion, zero tokens on replay!).

---

## 3. Core Speed & Latency Improvements (Cross-Cutting)

Based on our source audit of `BUADive`'s `DIVE5.md` and current Windows engine:
1. **Enable `cli_isolation` & `steps_first()` on Windows** (currently gated Linux-only upstream) so agent replies stream immediately instead of stalling behind personal CLI hooks/skills and long `"thought"` blocks.
2. **Shrink the monolithic system prompt** (~4,500 tokens → ~380-token core kernel + lazy app-specific addenda loaded *only* when Excel, PPT, Word, Blender, Paint, or video/audio tools are actually needed).
3. **Add WGC / DXGI screen capture fallback** (for Blender OpenGL/Vulkan viewports, GPU video editors, and mixed-DPI monitors).
4. **Always-on 48-tile visual delta ring** (replace fixed sleeps with instant frame-change detection).
5. **Fast action pacing presets** (separate **Model speed** vs. **Action speed**; zero artificial glide delay during batched drawing or data entry, smooth glide when the user says *"Show me"*).
6. **Hard safety invariants for all 360° adapters:**
   - Every script/COM/API/UIA/mouse action passes through **ONE Safety Gate** with monotonic `generation_id` cancellation.
   - Irreversible actions (overwrite files, send emails, purchases, delete data, shell/script execution) always respect **Ask before** permissions.
   - Pre-upload `excluded_apps` privacy blackout before any screen frame leaves the PC.

---

## 4. Phased Implementation Order

1. **Now (PR #13):** Green Windows build of Project Glide's native OpenSky-style floating bar, inline typing, attached Settings popovers, Handy Parakeet reuse, Whisper Turbo/Medium, fixed Gemini Live lifecycle, multi-workflow replay, and `clippy` + full workspace tests.
2. **Next — Speed & Office/Creative Core:** Enable Windows `cli_isolation` + `steps_first()` + lazy prompt addenda + **Excel/PPT/Word structured builder adapter** + **fast batched Paint / SVG-import mode**.
3. **Creative & Media Adapters:** **Blender `bpy` bridge** + **WGC/DXGI capture** + **FFmpeg video/audio pipeline**.
4. **Full Semantic Workflow IR:** Parameterized multi-app replay (e.g., *"Export yesterday's report → build Excel summary → format PPT"*).
5. **Cross-Platform UI Parity:** See [`docs/CROSS-PLATFORM-UI.md`](CROSS-PLATFORM-UI.md) for macOS & Linux removal of the legacy `rune` window.

---

## 5. Measurable Acceptance Benchmarks

| Task | Target Time | Quality Bar |
| --- | --- | --- |
| Open/navigate & click in a desktop app | **< 4 s** | Verified UIA state, 0 stale actions after Stop |
| Paint landscape (live strokes) | **< 12 s** | Full palette + shapes/fill + 1 visual verify pass |
| Paint/art illustration (programmatic import) | **< 4 s** | Rich shaded composition straight in Paint |
| Excel financial sheet (formulas + chart) | **< 8 s** | Zero `#REF!`/`#VALUE!`/`#NAME?`, verified formulas |
| 10-slide PowerPoint deck / formatted Word doc | **< 15 s** | Opens cleanly, no clipped/overlapping text |
| Blender scene script + visual preview | **< 10 s** | WGC viewport check confirms geometry & lighting |
| Idle RAM / CPU | **< 150 MB / < 1%** | Tested on a real 4 GB RAM Windows PC |
