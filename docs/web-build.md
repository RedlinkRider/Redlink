# Web build and run

> **Experimental and not working:** The WebAssembly target does not compile at
> present, and its browser runtime has never been verified. The errors are >
listed in the [working TODO](TODO.md#later-platform-support). This build is >
not required for the `v1.0.0` release. The current threading model must be >
reconsidered before the browser build can work. Native builds remain the >
supported release targets. The steps below are for whoever restores it.

Install the wasm target and wasm-bindgen CLI once. Keep the CLI version in
sync with the `wasm-bindgen` crate version in `Cargo.lock`:

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.130
```

Cargo installs the command in `~/.cargo/bin`; make sure that directory is on
`PATH`. Check the installed version with `wasm-bindgen --version`.

Build and package the browser app from the repository root:

```sh
cargo build --release -p redlink --target wasm32-unknown-unknown
mkdir -p dist
wasm-bindgen --target web --out-dir dist --out-name redlink target/wasm32-unknown-unknown/release/redlink.wasm
cp crates/app/index.html dist/index.html
```

Serve `dist/` with any static HTTP server. For example, from the repository
root:

```sh
python3 -m http.server 8000 --directory dist
```

Open `http://127.0.0.1:8000` in a browser with WebGPU or WebGL2 support. Redlink
tries WebGPU first and retries with WebGL2 if surface, adapter, or device
creation returns an error. Choose a Doom IWAD in the file picker. The browser
reads it locally. Click the game canvas to capture the
mouse. WASD moves, the mouse looks, and Escape opens the menu.

On WebGL2, normal exploration does not reveal new automap lines because
visible-surface sampling requires compute shaders. The fallback stores scene
heights and sector lights in fixed uniform tables. Scenes with more than
4096 values in either table are rejected with a status error.

The canvas keeps its display size if it exceeds the graphics device's
texture limit. Redlink scales down its rendered frame to fit.

To exercise the fallback directly, open
`http://127.0.0.1:8000/?backend=webgl2`. Select an IWAD, check that the status
reports the GL backend, and confirm the level draws. Resize the window and
check that the scene and menu still draw and the menu responds to clicks.
Repeat on the URL without the query to exercise automatic selection.

The compiled wasm and generated JavaScript are static files. They need no
Trunk-specific server or runtime. WebGPU requires a secure browser context;
localhost is accepted for local testing, and deployed pages should use HTTPS.

## Browser threading

The experimental browser target is `wasm32-unknown-unknown`. On this target,
`std::thread::spawn` panics, so browser startup and new-game loading use local
asynchronous tasks. The new-game flow yields two animation frames so the
loading screen can be presented, then decodes and builds the selected map
synchronously on the browser main thread. Large IWADs or maps can therefore
still pause input and rendering while they load. Picture decoding also uses
the sequential WebAssembly implementation.

If scene/resource loading becomes too expensive for the browser main thread,
it will need an explicit Web Worker backend. That requires worker-aware wasm
initialization and shared memory; in browsers shared memory requires
`SharedArrayBuffer` and cross-origin isolation headers (`COOP` and `COEP`). The
current static-server instructions do not configure those headers, so native
threaded loading must not be assumed to provide parallelism in WebAssembly.

