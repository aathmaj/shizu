---
name: browser-layout-audit
description: Visually inspect Shizu UI screenshots, measure pixel spacing/alignment/margins against standard desktop browser layout proportions, and iterate fixes before presenting results.
---

# Browser Layout Audit Skill

Use this skill whenever modifying toolbar, tab strip, sidebar, omnibox, window controls, or dropdown menu layout.

## Workflow (Up to 4 Iterations)
1. **Build & Capture:**
   Run `cargo xtask build` and `cargo xtask visual` to generate fresh screenshots in `/tmp/browser-shots/` (`horizontal.png`, `vertical.png`, `menu_open.png`, `settings.png`).
2. **Inspect Pixels Directly & Measure via Python/PIL:**
   Open the generated PNGs AND run a Python/PIL script to measure exact pixel positions:
   - Row heights (`tab_strip`, `nav_toolbar`, `bookmarks_bar`).
   - Vertical center (`y_center`) of every icon, tab label, `+` button, close `×`, omnibox text, and window control relative to its parent row center (`±1px`).
   - Horizontal gaps between adjacent toolbar buttons and between Reload → omnibox → right action icons.
   - Dropdown anchor position relative to the 3-dot trigger button (`menu_top >= trigger_bottom + 4px`, trigger icon uncovered above the menu).
3. **Compare Layout Proportions (Geometry Only, Not Colors):**
   - **Tab strip height:** `34–38px`; active tab flush to bottom edge of strip; `+` centered vertically (`±1px`).
   - **Nav toolbar height:** `40–44px`; omnibox height `28–32px` centered vertically (`±1px`).
   - **Icon buttons:** consistent `28×28px` hit targets, `16×16px` glyph size, flat transparent idle state (no mismatched heavy background circle on one icon only).
   - **Margins:** consistent `8–12px` horizontal gaps; balanced left/right edge padding.
   - **Dropdown menus:** anchor cleanly **below** the trigger button (`4–6px` gap), never overlapping or obscuring the trigger icon.
4. **Fix & Re-Verify:**
   List every FAIL with its measured pixel offset, patch the exact `egui` rect/spacing math, rebuild, re-capture, and re-grade. Do NOT finish or push until every check scores PASS, then run `cargo xtask verify` and `cargo xtask smoke`.
