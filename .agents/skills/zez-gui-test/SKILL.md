---
name: zez-gui-test
description: >-
  Live smoke-test and visual verification procedure for the `zez-gui` desktop
  application on Windows using UI Automation (AccessKit), DPI-aware screenshots,
  and stderr/backtrace capture. Use after modifying `crates/zez-gui/src/`,
  adding or changing UI panels/buttons/editor/terminal views, or when debugging
  `zez-gui` runtime panics, `0xc000041d`, stack overflows, or layout bugs.
---

# `zez-gui` Live GUI Test & Visual Verification

Use this skill to verify `zez-gui` changes **at runtime**—launching the real binary, clicking controls through Windows UI Automation (AccessKit), checking stderr for panics/backtraces, and inspecting DPI-aware screenshots when visual layout matters.

## Prerequisite
Build the latest binary first:

```powershell
cargo build -p zez-gui
```

## Quick Usage: UI Automation Smoke Test

Helper script: [smoke_test.ps1](./scripts/smoke_test.ps1)

```powershell
# List all named nodes in the AccessKit tree
powershell -ExecutionPolicy Bypass -File .agents/skills/zez-gui-test/scripts/smoke_test.ps1 -ListButtons

# Click buttons in sequence (comma-separated; safe under PowerShell -File)
powershell -ExecutionPolicy Bypass -File .agents/skills/zez-gui-test/scripts/smoke_test.ps1 `
  -Clicks "minierp-restapi-go,Terminal,CMD,PowerShell,Temizle"

# Capture a full DPI-aware screenshot (inspect it with read_file afterward)
powershell -ExecutionPolicy Bypass -File .agents/skills/zez-gui-test/scripts/smoke_test.ps1 `
  -Clicks "minierp-restapi-go,Terminal" `
  -ScreenshotPath "d:\zez\target\gui_check.png"
```

## Verification Criteria
1. Every step must report `FOUND=True`, `EXITED=False`, and `ERR_LEN=0`, ending with `[RESULT] PASS`.
2. When using `-ScreenshotPath`, open the image with `read_file` and check layout, clipping, alignment, tab/panel placement, and theme contrast.
3. **Clean up temporary screenshots** (e.g., `target\gui_check.png`) when finished, and avoid mutating real user state (`%APPDATA%\zez\gui_state.json` or clicking `Kaydet` on real workspace files).

## `zez-gui` + `gpui-kit` Known Pitfalls
- **`Label::new` in loops or shared helpers:** The default element ID is `Location::caller()`, so two labels from the same call site trigger a `Duplicate a11y node id` debug panic. Always attach a unique `.id(...)`.
- **`Button` with custom `.child(div()...)`:** AccessKit may expose an empty button name. Add `.accessibility_label(...)` so screen readers and this script can locate and invoke it.
- **Horizontal `overflow_x_scrollbar()`:** `gpui-kit`'s `Scrollable` wrapper sets the scroll area to `size_full()`. Wrap horizontal strips (such as tab bars) in a fixed-height outer container (`flex_none().h(px(38.)).overflow_hidden()`).
- **Windows main-thread stack & dev PDB size:** Keep `/STACK:8388608` (8 MB) in `crates/zez-gui/build.rs` and `[profile.dev.package."*"] debug = false` in `Cargo.toml`. Removing them can cause debug `stack overflow` / `0xc000041d` crashes and `codelldb` `0xC0000005` failures.
- **Re-entrant `cx.emit`:** Do not emit shell events (e.g., `EditorShellEvent::ConfigChanged`) from a child view while `AppShell` is already inside an `update(...)` on that child; pass `persist = false`, return a snapshot, and persist from `AppShell`.
- **PowerShell 5.1 encoding & arrays:** Keep `.ps1` scripts ASCII-safe (or UTF-8 with BOM), and pass `-Clicks` as a comma-separated string rather than `@(...)` under `-File`.
