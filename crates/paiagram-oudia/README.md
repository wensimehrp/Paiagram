# Paiagram-OuDia

[OuDia] and [OuDiaSecond] r/w implementation in Rust.

This crate helps parsing `.oud`/`.oud2` formats used by timetabling tools OuDia and OuDiaSecond.
This crate does not support parsing [WINDIA] files.

The crate's main goal is to parse `.oud`/`.oud2` strings into human readable intermediate
representation in plain, comprehensible English (as in the [`ir`] module), and to provide a friendly
interface for interacting with those formats. The crate also provides serialization support from AST
to `.oud`/`.oud2` strings.

[OuDia]: https://web.archive.org/web/20240909024820/https://take-okm.a.la9.jp/oudia/index.html
[OuDiaSecond]: http://oudiasecond.seesaa.net/
[WINDIA]: https://www.vector.co.jp/soft/win31/home/se021682.html

## Licensing

The tests are GPL-licensed material scraped from the original OuDiaSecond and OuDia source code. See
`./test` in the code repo for more details.

The source code of this crate is available under the MPL-2.0 license.
