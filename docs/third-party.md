# Third-party notices for the Rust workspace

Meridian's source is distributed under the [MIT license](../LICENSE). The table covers the 12 external packages resolved by the [main Cargo lockfile](../Cargo.lock), including compile-time dependencies. Every package permits redistribution under MIT. The generated Unicode tables have an additional notice requirement.

| Locked crates.io packages | Declared terms | Choice for distribution |
| --- | --- | --- |
| itoa 1.0.19, proc-macro2 1.0.107, quote 1.0.47, syn 3.0.10 | MIT OR Apache-2.0 | MIT |
| serde 1.0.230, serde_core 1.0.230, serde_derive 1.0.230, serde_json 1.0.157, serde_path_to_error 0.1.20 | MIT OR Apache-2.0 | MIT |
| memchr 2.8.4 | Unlicense OR MIT | MIT |
| zmij 1.0.23 | MIT | MIT |
| unicode-ident 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | MIT and Unicode-3.0 |

Preserve the copyright and permission notices. [unicode-ident](https://docs.rs/crate/unicode-ident/1.0.27/source/README.md) derives tables from the Unicode Character Database. Include its full [Unicode License V3](https://docs.rs/crate/unicode-ident/1.0.27/source/LICENSE-UNICODE) with the distribution or associated documentation. The generator also includes the copyright from [serde_json's lexical module](https://docs.rs/crate/serde_json/1.0.157/source/src/lexical/mod.rs) and credits the upstream implementation identified in [zmij's README](https://docs.rs/crate/zmij/1.0.23/source/README.md).

## Binary packaging

Run these commands from the repository root. A fresh build host needs `cargo fetch --locked` once to populate the package cache. The checks and generation then run offline.

```sh
python3 tools/notices.py --check
mkdir -p target
python3 tools/notices.py > target/THIRD-PARTY-NOTICES.txt
```

On success, ship both `LICENSE` and `THIRD-PARTY-NOTICES.txt` in the bundle. The generated file is UTF-8 in package name order and contains the original selected license texts. With the versions above its SHA-256 is `1e1cfbe501bab02f590fab41626f3b733fcacf18c10e12876ee9eb9ef1ea2ffd`. The output stays outside version control.

[tools/notices.py](../tools/notices.py) uses locked Cargo metadata for all features and targets. It checks package source, version, declared license expression and SHA-256 of each selected license file. Before updating the review list, inspect the new sources for nested licenses, copyright notices, generated data and bundled assets. Record the choices here and regenerate the file. A successful check only covers the reviewed Cargo graph.

The standalone desktop prototype has its own dependency graph. Review it separately before distribution. The release audit must also cover bundled runtime libraries, platform components, fonts, optical data and other assets outside this graph.
