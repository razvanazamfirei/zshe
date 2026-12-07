# Install Zshe

## With Cargo

Use Rust 1.89 or later to install a release from crates.io.

```sh
cargo install --locked zshe
```

Cargo normally places the executable in `~/.cargo/bin`. Add that directory to your `PATH` if needed, then run `zshe --version`.

## From GitHub

Install the current development version from the `main` branch.

```sh
cargo install --locked --git https://github.com/razvanazamfirei/zshe --branch main zshe
```

## Switching from Xshe

Rename your existing `xshe.toml` to `zshe.toml` in the same configuration directory. If you set `XSHE_CONFIG` to use a custom path, set `ZSHE_CONFIG` to that path instead. Update your shell startup files to call `zshe`. The TOML syntax stays the same.

## From a local checkout

From the repository root, install the code you have checked out. Rustup uses the version in `rust-toolchain.toml`.

```sh
cargo install --locked --path .
```

Next, [create your configuration](config_file.md) and [load it in your shells](cli.md).
