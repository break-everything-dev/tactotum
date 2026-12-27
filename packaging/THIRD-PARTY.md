# What this package contains besides Tactotum

Tactotum itself is under the MIT licence, see `LICENSE.txt`. The package also holds these parts, each under its own
licence.

| Part | By | Licence | Where |
|---|---|---|---|
| Qt @QT@ | The Qt Company and others | LGPL-3.0, `LGPL-3.0.txt` and `GPL-3.0.txt`; the code of others inside it: `qt.txt` | the folder `qt` |
| ICU @ICU@ | Unicode, Inc., IBM and others | Unicode License, `icu.txt` | `qt/lib/libicu…` |
| The small libraries of XCB | the authors of XCB | MIT, `xcb.txt` | `qt/lib/libxcb-…` |
| The server of scrcpy @SCRCPY@ | Genymobile, Romain Vimont | Apache-2.0, `scrcpy.txt` | inside `tactotum`, unchanged; it runs on the phone |
| Rust crates | many people | `crates.txt` | inside the programs |
| Letters and symbols of the window: Proza Libre, Lucide | see `window.txt` | OFL-1.1 and ISC, `window.txt` | inside `tactotum-window` |

**Qt** is linked dynamically and has not been changed. You may replace its libraries by your own build of the same
version. Its source is at <https://download.qt.io/official_releases/qt/>, in the folder of version @QT@, and at
<https://github.com/qt> under the tag `v@QT@`: the modules `qtbase`, `qtdeclarative`, `qtsvg` and `qtwayland`. If neither has it
any more, say so at <https://github.com/break-everything-dev/tactotum/issues>.
