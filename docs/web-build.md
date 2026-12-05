# Web build and run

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
prefers WebGPU and falls back to WebGL2 if the browser has no usable WebGPU
adapter. Choose a Doom IWAD in the file picker. The browser reads it locally;
Redlink does not send it to a server. Click the game canvas to capture the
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

