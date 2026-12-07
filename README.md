# metacalc

A Metamath proof verifier and interactive proof editor for the monochrome TI-84 Plus Silver Edition.

On the calculator you browse a library of theorems, read how each one is proved, check every proof with the app's own kernel, and prove theorems yourself step by step. The libraries are parts of [set.mm](https://github.com/metamath/set.mm): propositional calculus, predicate calculus and ring theory. `mcpack`, a desktop tool, extracts them with everything they depend on.

metacalc is in early development.

## Install

You need a TI-84 Plus Silver Edition, its USB cable, and macOS or Linux. There is no Windows version. [Installing](https://sean-reid.github.io/metacalc/guide/install.html) has the one command to run, and [Getting started](https://sean-reid.github.io/metacalc/guide/getting-started.html) goes on from there.

## Build

You need a Rust toolchain.

```sh
cargo build --release
cargo test
```

## Usage

```sh
cargo run --release -p mcpack -- verify "$(sh scripts/fetch-setmm.sh)"
```

## Licence

MIT. Library data extracted from set.mm stays under set.mm's CC0 dedication.

metacalc is not affiliated with or endorsed by Texas Instruments.
