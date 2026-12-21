# Ehone Browser 3.0 - S0 CSS provenance & hashes

Extraction source (read-only): D:\Code\Python\py浏览器\ProjectBrim.py (SHA-256 061697203AFAF19A5B868AC67030BE088AA62BC871C9C03185830F8857C3A88D)
Design baseline source (read-only): D:\NDM_Down\Lframe.css (SHA-256 A78F1E3D8EC137540FC1386F198809B8B2DCD734951D108D1591A91015FF7890)

| file | bytes | sha256 | provenance |
|---|---:|---|---|
| docs/LFRAME_v3.1.0.css | 19547 | A78F1E3D8EC137540FC1386F198809B8B2DCD734951D108D1591A91015FF7890 | byte-identical copy of D:\NDM_Down\Lframe.css (Lframe v3.1.0, 763 lines) - ONLY design baseline |
| docs/LFRAME_NG_v3.0.3.css | 9236 | 199BD05BB6FA7A9D05F44405B9B8B4922C935E0744E3DD7A346B5728387A7AEB | ProjectBrim.py L110-450 LFRAME_CSS literal (8909 chars) - historical only, DO NOT copy tokens |
| docs/EHONE_PAGES_v2.0.2.css | 5303 | E17C50964BD5482F2CD06209A26E4A32D9A85712782B3F1F7F6FEC314260BC23 | ProjectBrim.py L1552 EHONE_PAGE_CSS literal (5303 chars) |
| docs/EHONE_NEWTAB_v2.0.2.css | 2743 | 2F115EE9550A16D04B47B6FC9E1E3F54B76383FB2CACAF53BA97CD2FC5E45C72 | ProjectBrim.py L2612 EHONE_NEWTAB_CSS literal (2743 chars) |

Method: Python 3.14 ast.parse -> ast.Assign name == LFRAME_CSS / EHONE_PAGE_CSS / EHONE_NEWTAB_CSS -> ast.Constant str -> encode('utf-8') -> write bytes. No text editing, no newline normalization.
Cross-check: guide header hashes match: Lframe v3.1.0 A78F...7890; v3.0.3 199b...aeb; EHONE_PAGE e17c...bc23; EHONE_NEWTAB 2f11...5c72.

Read-only inputs (never modified):
| path | sha256 |
|---|---|
| D:\Documents\Playground\ehone-browser\docs\TAURI2_WEBVIEW2_REWRITE_GUIDE.md | 0A8CFC7231D08CA45D45A3BE37C0828335690064862B43318A97F2CA688CBDE4 |
| D:\Code\Python\py浏览器\ProjectBrim.py | 061697203AFAF19A5B868AC67030BE088AA62BC871C9C03185830F8857C3A88D |
| D:\NDM_Down\Lframe.css | A78F1E3D8EC137540FC1386F198809B8B2DCD734951D108D1591A91015FF7890 |
