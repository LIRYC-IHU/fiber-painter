<div align="center">
  <img src="logo.png" alt="Fiber Painter" width="128" />
  <h1>Fiber Painter</h1>
  <p>Surface mesh fiber orientation painter.</p>
</div>

A lightweight desktop tool to paint, interpolate, and export non-oriented fiber
direction fields on triangular surface meshes. Built with **Rust + Tauri 2** for
the native backend and **WebGL (Three.js)** for the viewer.

Josselin Duchateau @ IHU Liryc 2026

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

Apache 2.0
