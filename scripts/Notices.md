# SunShift third-party notices

This file identifies the city data, tools and Rust packages used in SunShift. It includes build dependencies. The MIT license for SunShift covers its own code. Component authors retain their rights.

- [GeoNames](https://www.geonames.org/) cities15000, licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). See GeoNames.txt for the source and modifications. The offline database groups some districts, selects aliases and adds romanization. [pypinyin](https://github.com/mozillazg/python-pinyin) was used during data preparation.
- Time zones derive from the [IANA time zone database](https://www.iana.org/time-zones) through chrono-tz. Solar calculations follow [NOAA's solar equations](https://gml.noaa.gov/grad/solcalc/calcdetails.html).
- Windows and Segoe fonts are provided by the operating system. The installer uses [Inno Setup](https://jrsoftware.org/), copyright Jordan Russell and Martijn Laan.
- Rust packages below are identified from Cargo.lock for x86_64-pc-windows-msvc. The selected terms are MIT, plus the Unicode terms where applicable. The original license texts follow.

## Rust standard library

[The Rust Project](https://www.rust-lang.org/policies/licenses) · MIT OR Apache-2.0

~~~~~text
MIT License

Copyright (c) The Rust Project Developers

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
~~~~~
