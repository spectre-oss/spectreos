# Attribution and reuse

Bhoo's Metro reference is an independently written design proposal. Microsoft created Windows Phone and Windows design guidance. The [source notes](SOURCES.md) credit the authors and identify public historical references. Metro here describes a visual language; no endorsement is implied.

## Repository contents and exclusions

This directory contains only original Bhoo prose, design tokens, and Rust usage guides.

- **Excluded items:** Upstream Microsoft PDFs, extracted figures/screenshots, videos, design templates, proprietary fonts (`Segoe UI`, `Segoe WP`, `Segoe UI Symbol`), glyph outlines, logos, and third-party toolkit code are strictly excluded and must **not** be committed or published here.

- **Fonts & symbol glyphs:** `Segoe UI`, `Segoe WP`, and `Segoe UI Symbol` are proprietary Microsoft fonts and must **not** be bundled or redistributed. Resolve available system fonts at runtime (`foundations/typography.md`), supply original or separately licensed symbols (`foundations/theme.md`), and note `Selawik` (`OFL-1.1`, Reserved Font Name `Selawik`) where referenced by external Flutter/Web kits.
- **Porting policy:** Before importing any external asset or code sample into Bhoo, record its author, exact commit/revision, file scope, redistribution terms, and required notices in the [library attribution record](../licenses-and-attribution.md). Keep links only when rights are unclear or incompatible.

## Audited external toolkit licenses

Verified directly against upstream `LICENSE` files and repository metadata on `2026-12-15`:

| ID | Project | Verified revision | License / terms | Bhoo reuse constraint |
| --- | --- | --- | --- | --- |
| `152` | `winjs/winjs` | `b9e0b33f76` (`v4.4.5`) | `MIT` (`License.txt`) | Permissive with attribution; `v4.4.5` mixes Win8.1 & Win10 controls. |
| `153` | `winjs/winstrap` | `342cf99031` (`0.5.13`) | `MIT` (`LICENSE.md`) + `OFL-1.1` Selawik | Win10 MDL2 styling; retain MIT + OFL-1.1 notices if referenced. |
| `147` / `148` | `olton/metroui` & `Metro-UI-CSS-4` | `32eb608d16` / `4212a2fce1` | `MIT` (`LICENSE`) | Permissive with attribution (`CLA.txt` for PRs). |
| `149` | `olton/metroui-docs-old` | `5dfb8750c4` (`1.0.0`) | `CC-BY-3.0` (`LICENSE`) | Docs only; requires CC-BY-3.0 attribution if quoting/reusing. |
| `150` | `aozora/bootmetro` | `7bb57c9e62` (`1.0.0`) | `Apache-2.0 OR GPL-2.0` (`LICENSE`) | Elect Apache-2.0 or GPL-2.0; retain copyright notice. |
| `65` | `MahApps/MahApps.Metro` | `f01de7036b` (`3.0.0`) | `MIT` (`LICENSE`) | Permissive; keep Metro vs `Win10/`/`WinUI/` styles distinct. |
| `66` | `lperezperez/ModernUI` | `161ba3e9f9` | `MS-PL` (`LICENSE.md`) | Source distributions require full `MS-PL`; sample icons are `CC-BY-ND-3.0`. |
| `67` | `huaxing-yuan/hummingbird.ui` | `56b5770312` | `MIT` (`LICENSE`) | Permissive with attribution. |
| `155`–`157` | `winforms-modernui` & `MetroFramework` forks | `1720e42425` / `2850767cb4` / `fb0d0c3cc9` | `MIT` (`LICENSE` / `LICENSE.md`) | Permissive; `157` bundles `Open Sans` font resources (check font license). |
| `159` | `soukoku/ModernWPF` | `261d30ced0` (`v1.4.5`) | `MIT` + `CC-BY-ND-3.0` icons | Library code is `MIT`, **but sample icons are `CC-BY-ND-3.0` (No Derivatives)** — do not copy icons. |
| `160` | `Kinnara/ModernWpf` | `23555a6c00` (`v0.9.6`) | `MIT` (`LICENSE`) | Strictly Win10/11 Fluent/WinUI (unrelated to `159`). |
| `70` / `71` | `GT-610/metro_ui` & `wp_pivot_flutter` | `7fbe1af88d` / `694967ce9c` | `MIT` (`70`) / `BSD-3-Clause` (`71`) + `OFL-1.1` | Permissive code (BSD non-endorsement for `71`); bundled Selawik requires `OFL-1.1`. |
| `76` | `cenfun/open-icons` | `0957dba91e` | `MIT` wrapper, **mixed upstream packs** | Packs vary (`MIT`, `CC-BY-4.0`, `CC-BY-SA-4.0`, `GPL`, `undefined`); verify per pack. |
| `77` | `punker76/strong-named-version-hell` | `e9b716febe` | `MIT` wrapper + `CC-BY-ND-3.0` icons | `PackIconModernKind.cs` enumerates `Templarian/WindowsIcons` (`CC-BY-ND-3.0`). |
| `161` | `SniperGER/MetroUI` | `b3c92fe3d6` (`2.1.2`) | `GPL-2.0` (`package.json`, no `LICENSE` file) | Copyleft; **reference only** — do not copy into incompatible trees. |
| `163` | `HeyGeeks/windows-phone-experience` | `d2b758f67f` | `MIT` claimed in README/package (no root `LICENSE`) | Reference-only until root `LICENSE` & holder are clarified. |
| `68`, `69`, `74`, `162`, `164` | `Modern-UI-Metro-Charts-WPF`, `FlutterWindowsUI`, `microsoft/fonts`, `4rnv/metro`, `square-home` | `79dfc3d0d3`, `f108003beb`, `01812f2d29`, `3c85c8bead`, `6f13333e4c` | **No repository `LICENSE` file** | **Do not import** (`68` also bundles `seguisym.ttf`; `164` lacks `lib/`/`android/` code). |
