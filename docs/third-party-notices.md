# Third-party data notices

## room4doom gameplay message text

The Boom key-lock messages in `crates/definitions/src/game_messages.rs`
(`PD_BLUEC` and its colour and skull variants, `PD_ANY`, `PD_ALL3` and
`PD_ALL6`) are reproduced from Luke Jones's `room4doom` reference
implementation, `gameplay/src/lang/english.rs`
(<https://gitlab.com/flukejones/room4doom/-/blob/master/gameplay/src/lang/english.rs>).
The other messages come from the original strings; see
`docs/licensing/original-strings.md`.
The reference project is distributed under the MIT License.

Copyright (c) 2020 Luke Jones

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

## Helion IWAD checksums

The MD5 checksums of the known IWAD releases in `crates/resources/src/iwad/`
were cross-checked against the Helion team's table in
`Core/Resources/IWad/IWadInfo.cs`
(<https://github.com/Helion-Engine/Helion>, GPL-3.0). Checksums identify
files and carry no code; the Doom 1.9 shareware entry was verified against a
local copy.
