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

WebGL2 does not support Redlink's compute-based visible-surface sampling, so
that optional renderer feature is unavailable on the fallback backend. The
fallback stores scene heights and sector lights in fixed uniform tables; a
scene with more than 4096 values in either table is rejected with a status
error. The renderer otherwise uses the same scene and input paths on either
backend.

The compiled wasm and generated JavaScript are static files. They need no
Trunk-specific server or runtime. WebGPU requires a secure browser context;
localhost is accepted for local testing, and deployed pages should use HTTPS.

