# Paiagram-OuDia

_Little copy_ [OuDia] and [OuDiaSecond] r/w implementation in Rust.

This crate helps parsing `.oud`/`.oud2` formats used by timetabling tools OuDia and OuDiaSecond.
Both OuDia and OuDiaSecond are popular railway scheduling tools used in Japan.

This crate does not support parsing [WINDIA] files.

Main features:

- Be able to parse `.oud`/`.oud2` strings into human readable intermediate representation in simple,
  comprehensible English.
- Provide a friendly interface for interacting with those IRs, including rich error report.
- Provide serialization support from AST and IR to `.oud`/`.oud2` strings, and from and to a format
  of your choice, via the `serde` feature.

In addition, each IR field has their OuDia counterpart documented as an alias. You can directly
search field names in `.oud` files to get their Rust counterpart. E.g. Searching "Ressyabangou" will
get you `Trip.call_sign`.

This crate only supports a specific set of OuDia and OuDiaSecond formats. Check out [`FileFormat`]
for details. Take a look at [`parse_utf8`] and [`Root`] to get started!

[OuDia]: https://web.archive.org/web/20240909024820/https://take-okm.a.la9.jp/oudia/index.html
[OuDiaSecond]: http://oudiasecond.seesaa.net/
[WINDIA]: https://www.vector.co.jp/soft/win31/home/se021682.html

## Specification Support

This crate currently supports most (but not all) of the OuDia and OuDiaSecond file formats:

- Decoding Shift-JIS encoded `.oud` files
- Decoding UTF-8 encoded `.oud2` files
- Deserializing and serializing from source to AST and IR, and vice versa.
- Diagrams, timetables.
  - Arrival/Departure operation trees.
- Stations.
- Service classes.
- Display settings
- Window properties
- Helper methods for better data handling.

The parser internally skips unknown fields.

**WARNING**: This crate mainly covers OuDiaSecond 1.18 and later. OuDia formats and versions newer
than OuDiaSecond 1.10 (inclusive) may still parse, but may not serialize correctly.

## Why Little Copy?

Zero copy crates are great. They avoid heap allocations and frequently outperforms their non-zero
copy counterparts. Though, there's a type of parser that walks the source and populates an
intermediate representation. The crate's consumer may sometimes populate the IR themselves. In many
cases, a zero copy crate's IR would carry a lifetime that follows the buffer they are borrowing
from, which is not that convenient to process in another thread, or in an async context.

Paiagram-OuDia therefore does "little copy". The [`parse_utf8`] method reads the input OuDia
string, generate a set of tokens, and constructs an AST out of the tokens. Up to this point, the
method does not copy any data from the original input string. Then, it generates an intermediate
representation, which does _little copies_ - most IR structs contain at least one field for a
string, and the string type used by the crate supports up to 15 bytes of inline storage. Most
strings are small, therefore they fit comfortably in the 15 byte limit. Strings longer than 15 bytes
will be spilled to the heap. Though, their impact on the parsing speed is often negligible.

A little copy fixes many lifetime related issues, at the cost of a little extra compile time, and
a teeny tiny bit of runtime.

## Alternatives

This crate is inspired by [akashiyaki01c](https://github.com/akashiyaki01c)'s
[`oudia-rs`](https://github.com/akashiyaki01c/oudia-rs). Check out their crate!

## Licensing

The tests are GPL-licensed material scraped from the original OuDiaSecond and OuDia source code. See
`./test` in the code repo for more details.

The source code of this crate is available under the MPL-2.0 license.
