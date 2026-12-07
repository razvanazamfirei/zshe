# Install Zshe

## From GitHub

Install the current `main` branch with Cargo and Rust 1.89 or later.

```sh
cargo install --locked --git https://github.com/razvanazamfirei/zshe --branch main zshe
zshe --version
```

Cargo installs the executable in `~/.cargo/bin` by default. If `zshe --version` reports that the command is missing, add Cargo’s bin directory to the shell’s `PATH`.

## From a local checkout

Run the following in the repository root. Rustup uses the toolchain in `rust-toolchain.toml`.

```sh
cargo install --locked --path .
```

## From crates.io

To install a published release, run `cargo install --locked zshe`. If Cargo cannot find the crate in the registry, [install from GitHub](#from-github).

## Switching from Xshe

Rename `xshe.toml` to `zshe.toml` in your configuration directory. If you use `XSHE_CONFIG`, set `ZSHE_CONFIG` to the same path. Update your shell’s startup command to use `zshe`.

Next, [define your variables](config_file.md) and [load them in your shell](cli.md).
