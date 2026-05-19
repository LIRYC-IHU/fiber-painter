<div align="center">
  <img src="logo.png" alt="Fiber Painter" width="128" />
  <h1>Fiber Painter</h1>
  <p>Surface mesh fiber orientation painter.</p>
</div>

A lightweight desktop tool to paint, interpolate, and export non-oriented fiber
direction fields on triangular surface meshes. Built with **Rust + Tauri 2** for
the native backend and **WebGL (Three.js)** for the viewer.

---

## Features

- Load surface meshes in **PLY** (binary or ASCII), **OBJ**, or legacy **VTK** (ASCII).
- Interactive 3D viewer with orbit / pan / pinch-zoom.
- Two-click face painting workflow to set a fiber **direction** per face.
- Smooth interpolation of the resulting tensor field over the whole mesh.
- Export to **VTK** (with per-cell direction, anisotropy, and full 3×3 tensor) or
  **JSON** (custom format with vertices, faces, per-face tangent basis, tensors,
  and constraints).

---

## Install

Pre-built installers for each release are attached to the GitHub Releases page.

| OS | Download |
|---|---|
| **macOS** (Apple Silicon + Intel) | `Fiber_Painter_<version>_universal.dmg` |
| **Windows 10/11** | `Fiber_Painter_<version>_x64-setup.exe` or `.msi` |
| **Linux** | `Fiber_Painter_<version>_amd64.AppImage` / `.deb` / `.rpm` |

### macOS

Until the app is signed with an Apple Developer ID and notarized, Gatekeeper
will warn the first time you open it:

```
"Fiber Painter" cannot be opened because the developer cannot be verified.
```

Workaround: right-click the app → **Open** → confirm. Or:

```bash
xattr -dr com.apple.quarantine "/Applications/Fiber Painter.app"
```

### Linux

```bash
chmod +x Fiber_Painter_<version>_amd64.AppImage
./Fiber_Painter_<version>_amd64.AppImage
```

`libwebkit2gtk-4.1` must be installed (it's a default on most distros).

---

## Usage

1. **Open mesh** — choose a `.ply`, `.obj`, or `.vtk` file.
2. **Paint** mode (default):
   - **Click** a face → it becomes selected (orange).
   - **Click again** anywhere → the vector from the face center to the second
     click is projected onto the face's tangent plane and stored as the fiber
     direction.
   - **Right-click** a face to clear its constraint.
3. **Interpolate** — fills in the field on unconstrained faces.
4. **Export** — VTK or JSON.

### Camera

- **Trackpad two-finger drag** — orbit.
- **Pinch** (trackpad) or **⌘ / Ctrl + wheel** — zoom.
- **Middle-mouse drag** or **Shift + drag** — orbit (mouse fallback).
- **Alt + drag** — pan.

---

## Output formats

### VTK (legacy ASCII)

Polydata with the mesh and per-cell fields:

| Field | Type | Meaning |
|---|---|---|
| `fiber_dir_3d` | 3-vector | Principal eigenvector of the per-face tensor (the fiber direction in world frame). |
| `fiber_anisotropy` | scalar | `λ₁ − max(0, λ₂)` — how strongly the field is "directional" on that face. |
| `fiber_tensor_2d` | 3 floats | `(txx, txy, tyy)` in the face's local tangent basis. |
| `fiber_tensor_3d` | 3×3 tensor | Full symmetric tensor embedded in world frame. |

### JSON (custom)

```jsonc
{
  "format": "fiber-painter/1",
  "num_vertices": 3374,
  "num_faces": 6587,
  "vertices": [[x, y, z], ...],
  "faces": [[i, j, k], ...],
  "face_tangent_basis": [{"e1": [...], "e2": [...]}, ...],
  "fiber_tensor_2d": [[txx, txy, tyy], ...],
  "constraints": [{"face": 12, "tensor_2d": [1, 0, 0]}, ...]
}
```

---

## Build from source

### Prerequisites

- Rust stable (≥ 1.77) and Cargo
- Node.js ≥ 18
- macOS: Xcode Command Line Tools
- Linux: `libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libssl-dev`, `patchelf`, `build-essential`
- Windows: MSVC build tools + WebView2 (pre-installed on Windows 11 / recent Windows 10)

### Dev mode (hot reload)

```bash
npm install
npm run tauri dev
```

### Release build (current platform)

```bash
npm run tauri build
```

Artifacts land in `src-tauri/target/release/bundle/`.

### macOS universal binary

```bash
rustup target add x86_64-apple-darwin aarch64-apple-darwin
npm run tauri build -- --target universal-apple-darwin
```

### Tests

```bash
cd src-tauri && cargo test --release
```

Three integration tests load the example mesh in `assets/la_body.ply`,
run the interpolation, and validate the exporters.

---

## Releasing (CI)

A GitHub Actions workflow (`.github/workflows/release.yml`) builds installers
for macOS (universal), Windows, and Linux on every `v*` tag.

```bash
git tag v0.1.0
git push origin v0.1.0
```

A *draft* GitHub Release is created with all artifacts attached — review then
publish manually.

### Code signing (optional, recommended for distribution)

| Secret | Purpose |
|---|---|
| `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | macOS Developer ID signing + notarization |
| `WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD` | Windows Authenticode signing |

Add these in **Settings → Secrets and variables → Actions**. The workflow
references them automatically; if absent, builds still run, they just produce
unsigned artifacts.

---

## Auto-update

The app embeds the Tauri updater plugin. To activate it for a release:

### One-time setup

1. **Generate a signing key pair** (the private key stays secret; the public key
   is embedded in the app):

   ```bash
   npx tauri signer generate -w ~/.tauri/fiber-painter.key
   ```

   This prints a base64 public key.

2. **Paste the public key** into `src-tauri/tauri.conf.json`:

   ```json
   "plugins": {
     "updater": {
       "endpoints": [
         "https://github.com/<OWNER>/<REPO>/releases/latest/download/latest.json"
       ],
       "pubkey": "<PASTE_PUBLIC_KEY_HERE>"
     }
   }
   ```

3. **Enable updater artifacts** in the same file:

   ```json
   "bundle": { ..., "createUpdaterArtifacts": true }
   ```

4. **Replace `<OWNER>/<REPO>`** in the endpoint with your GitHub repo path.

5. **Set CI secrets**:
   - `TAURI_SIGNING_PRIVATE_KEY` — the contents of `~/.tauri/fiber-painter.key`.
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` — the passphrase you chose.

### Per-release

`tauri-action` will generate a `latest.json` manifest alongside the installers.
Upload it to the release (the action does this automatically when secrets are
set). On next launch, users who click **Check for updates…** will fetch
`latest.json`, download the signed update, verify it with the embedded public
key, install it, and relaunch.

---

## Architecture

```
fiber_painter/
├── src/                    # Frontend (TypeScript + Three.js)
│   ├── main.ts             # UI wiring, mesh ops, IPC
│   ├── viewer.ts           # WebGL viewer, picking, fiber rendering
│   └── tensor.ts           # Tensor utilities
├── src-tauri/              # Backend (Rust)
│   └── src/
│       ├── lib.rs          # Tauri commands
│       ├── mesh.rs         # Mesh data structure
│       ├── io.rs           # PLY / OBJ / VTK loaders
│       ├── interp.rs       # Tensor interpolation
│       └── export.rs       # VTK / JSON writers
└── assets/
    └── la_body.ply         # Example mesh (left atrium body)
```

### Interpolation method

Each fiber direction is internally represented as a rank-1 symmetric 2×2 tensor
`T = v ⊗ v` in the face's local tangent basis. To interpolate across faces with
different tangent planes, the 2×2 tensor is lifted to a 3×3 symmetric tensor in
the ambient world frame, the 6 unique components are smoothed by area-weighted
Gauss-Seidel relaxation on the face-adjacency graph (Dirichlet boundary on
constrained faces), and the result is projected back into each face's tangent
plane. The principal eigenvector of the projected 2×2 tensor is the per-face
fiber direction.

---

## License

TBD.
