# SPURL

**S**imple cross-**P**latform **U**niversal **R**ational **L**ibrary

Rust crate for creating cross-platform applications.

## Getting Started

Spurl provides a CLI tool that simplifies building, running, and serving your cross-platform apps without the hassle of setting up web servers, bundlers, or complex build configurations.

## Install `spurl-cli`

To install the CLI tool locally from this repository, run:

```sh
cargo install --path crates/spurl-cli
```

## CLI Usage

Navigate to your application directory (or `examples/window` to test the built-in example):

```sh
cd examples/window
```

### Desktop

To build or run as a native desktop app:

```sh
spurl build --desktop
spurl run --desktop
```

### Web (WebAssembly)

Spurl handles the entire web compilation and serving process out-of-the-box. It compiles your code to `wasm32-unknown-unknown`, generates the JavaScript bindings via `wasm-bindgen`, and provisions an `index.html` host in a `dist/` folder.

```sh
spurl build --web
spurl run --web --open
```

You can also explicitly use the `serve` command to start the built-in development server (this does the same as `spurl run --web`):

```sh
spurl serve --port 8080 --addr 127.0.0.1 --open
```

*(Note: By default, the server runs on `127.0.0.1:6942`. Customizing `--port` and `--addr` is exclusive to web targets.)*
