# Third-party notice — suite apps in Chess OS

The `chess-suite-*` packages are built from the
CrabbyFiles / Crabby suite source code:

- Project: Crabby (crabbyfiles)
- Repository: https://github.com/crabbyfiles/crabbyfiles
- Upstream version: 0.2.0 (pre-release)
- Built from commit: 55ec3a748d42e2f4292539f36ac9ec4f80790d15
  (2026-12-20, the checkout in `chess-os/upstream/crabby`)
- License: MIT

Heitik gave permission to use the crabbyfiles code in Chess OS.
The MIT license itself also permits use, copying, modification and
redistribution, provided the copyright and permission notices are
kept — they are, in every package, at
`/usr/share/doc/chess-suite-<app>/copyright` and in this notice.

Changes made for Chess OS (v21, `scripts/rename-to-chess.py`):
user-visible names rebranded Crabby -> Chess (window titles, desktop
entries, About/help text), dark theme by default following the
shared Chess OS theme file, Heitik's own icons, Debian packaging as
`chess-suite-*` (version suffix `+chess2`). Internal identifiers
(crate/binary source names, config dirs, env vars, file formats)
are unchanged. This notice and the MIT copyright in every package
are the credit for the upstream project, as the MIT license requires.

## MIT License (upstream LICENSE, verbatim)

MIT License

Copyright (c) 2026 Roshan Kumar Singh

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
