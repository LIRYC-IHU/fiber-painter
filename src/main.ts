import { Viewer, MeshPayload } from "./viewer";
import { invoke } from "@tauri-apps/api/core";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { check as checkUpdate } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import * as THREE from "three";

// === DOM ===
const canvas = document.getElementById("gl") as HTMLCanvasElement;
const meshInfoEl = document.getElementById("mesh-info")!;
const statusEl = document.getElementById("status")!;
const overlayEl = document.getElementById("overlay")!;

const btnOpen = document.getElementById("btn-open") as HTMLButtonElement;
const btnClear = document.getElementById("btn-clear") as HTMLButtonElement;
const btnInterp = document.getElementById("btn-interpolate") as HTMLButtonElement;
const btnResetInterp = document.getElementById("btn-reset-interp") as HTMLButtonElement;
const btnExpVtk = document.getElementById("btn-export-vtk") as HTMLButtonElement;
const btnExpJson = document.getElementById("btn-export-json") as HTMLButtonElement;
const btnUpdate = document.getElementById("btn-update") as HTMLButtonElement;
const itersIn = document.getElementById("iters") as HTMLInputElement;
const showEdges = document.getElementById("show-edges") as HTMLInputElement;
const showField = document.getElementById("show-field") as HTMLInputElement;
const lineScale = document.getElementById("line-scale") as HTMLInputElement;

// === State ===
const viewer = new Viewer(canvas);
let constraints = new Map<number, [number, number, number]>(); // face -> [txx, txy, tyy] in face tangent basis
let interpolated: Float32Array | null = null;   // 3*Nf

let pendingFace: number | null = null;          // first-click face

type Mode = "paint" | "orbit";
let mode: Mode = "paint";

function setStatus(s: string) { statusEl.textContent = s; }
function setOverlay(s: string) { overlayEl.textContent = s; }

// === Helpers ===
function projectToTangent(face: number, p: THREE.Vector3): [number, number] {
  const m = viewer.payload!;
  const cx = m.face_centers[3 * face + 0];
  const cy = m.face_centers[3 * face + 1];
  const cz = m.face_centers[3 * face + 2];
  const dx = p.x - cx, dy = p.y - cy, dz = p.z - cz;
  const e1x = m.face_e1[3 * face + 0], e1y = m.face_e1[3 * face + 1], e1z = m.face_e1[3 * face + 2];
  const e2x = m.face_e2[3 * face + 0], e2y = m.face_e2[3 * face + 1], e2z = m.face_e2[3 * face + 2];
  const u = dx * e1x + dy * e1y + dz * e1z;
  const v = dx * e2x + dy * e2y + dz * e2z;
  const n = Math.hypot(u, v);
  if (n < 1e-10) return [1, 0];
  return [u / n, v / n];
}

function setFaceConstraint(face: number, dir2: [number, number]) {
  const [vx, vy] = dir2;
  const t: [number, number, number] = [vx * vx, vx * vy, vy * vy];
  constraints.set(face, t);
  viewer.setFaceColor(face, 1.0, 0.55, 0.20);
}

function clearFaceConstraint(face: number) {
  if (constraints.delete(face)) {
    viewer.setFaceColor(face, 0.78, 0.80, 0.84);
  }
}

function rebuildField() {
  if (!viewer.payload) return;
  const nf = viewer.payload.face_centers.length / 3;
  let arr = interpolated;
  if (!arr) {
    arr = new Float32Array(nf * 3);
    for (const [f, t] of constraints) {
      arr[3 * f + 0] = t[0]; arr[3 * f + 1] = t[1]; arr[3 * f + 2] = t[2];
    }
  }
  viewer.setFiberField(arr, parseFloat(lineScale.value));
  viewer.setFiberFieldVisible(showField.checked);
}

// === Mouse handling ===
let dragging: null | { kind: "orbit" | "pan"; x: number; y: number } = null;

canvas.addEventListener("contextmenu", (e) => e.preventDefault());

canvas.addEventListener("mousedown", (e) => {
  if (mode === "orbit" || e.button === 1 || (mode === "paint" && e.shiftKey)) {
    dragging = { kind: e.button === 2 || e.altKey ? "pan" : "orbit", x: e.clientX, y: e.clientY };
    return;
  }
  if (mode === "paint" && e.button === 2) {
    // right-click in paint mode: clear constraint on face
    const hit = viewer.pickFace(e.clientX, e.clientY);
    if (hit) {
      clearFaceConstraint(hit.faceId);
      pendingFace = null;
      viewer.showPendingArrow(0, null);
      interpolated = null;
      rebuildField();
      setStatus(`Cleared constraint on face ${hit.faceId}.`);
    }
    return;
  }
  if (mode === "paint" && e.button === 0) {
    const hit = viewer.pickFace(e.clientX, e.clientY);
    if (!hit) {
      pendingFace = null;
      viewer.showPendingArrow(0, null);
      return;
    }
    if (pendingFace === null) {
      pendingFace = hit.faceId;
      // show a default arrow toward e1
      viewer.showPendingArrow(pendingFace, [1, 0]);
      setStatus(`Face ${pendingFace} selected — click again to define direction.`);
    } else {
      // direction = project second click onto pending face's tangent plane
      const dir2 = projectToTangent(pendingFace, hit.point);
      setFaceConstraint(pendingFace, dir2);
      setStatus(`Constraint set on face ${pendingFace}. (${constraints.size} total)`);
      pendingFace = null;
      viewer.showPendingArrow(0, null);
      // clear previous interpolation since constraints changed
      interpolated = null;
      rebuildField();
    }
  }
});

canvas.addEventListener("mousemove", (e) => {
  if (dragging) {
    const dx = e.clientX - dragging.x;
    const dy = e.clientY - dragging.y;
    dragging.x = e.clientX; dragging.y = e.clientY;
    if (dragging.kind === "orbit") viewer.orbit(dx, dy);
    else viewer.pan(dx, dy);
    return;
  }
  if (mode === "paint" && pendingFace !== null) {
    const hit = viewer.pickFace(e.clientX, e.clientY);
    if (hit && hit.faceId !== pendingFace) {
      const dir2 = projectToTangent(pendingFace, hit.point);
      viewer.showPendingArrow(pendingFace, dir2);
    }
  }
  const hit = viewer.pickFace(e.clientX, e.clientY);
  if (hit) setOverlay(`face #${hit.faceId}`);
  else setOverlay("");
});

canvas.addEventListener("mouseup", () => { dragging = null; });

// Trackpad two-finger drag -> orbit; trackpad pinch (sent as wheel + ctrlKey)
// or modifier-held mouse wheel -> zoom; plain mouse wheel also zooms.
canvas.addEventListener(
  "wheel",
  (e) => {
    e.preventDefault();
    if (e.ctrlKey || e.metaKey) {
      // Pinch on macOS trackpad arrives as wheel + ctrlKey; cmd+wheel for mouse.
      viewer.zoom(e.deltaY * 4);
      return;
    }
    // Heuristic: trackpad events have fractional deltas and / or non-zero
    // deltaX. A plain mouse wheel typically has only integer deltaY.
    const isTrackpad =
      e.deltaMode === 0 &&
      (Math.abs(e.deltaX) > 0 || !Number.isInteger(e.deltaY) || Math.abs(e.deltaY) < 40);
    if (isTrackpad) {
      viewer.orbit(e.deltaX, e.deltaY);
    } else {
      viewer.zoom(e.deltaY);
    }
  },
  { passive: false }
);

// === UI events ===
document.querySelectorAll<HTMLInputElement>("input[name=mode]").forEach((r) => {
  r.addEventListener("change", () => {
    mode = (document.querySelector<HTMLInputElement>("input[name=mode]:checked")!.value as Mode);
    pendingFace = null;
    viewer.showPendingArrow(0, null);
    setStatus(`Mode: ${mode}`);
  });
});

btnOpen.addEventListener("click", async () => {
  try {
    const selected = await openDialog({
      multiple: false,
      filters: [{ name: "Mesh", extensions: ["ply", "obj", "vtk"] }],
    });
    if (!selected || Array.isArray(selected)) return;
    setStatus("Loading mesh…");
    const payload = await invoke<MeshPayload>("load_mesh", { path: selected });
    // arrays come back as plain JS arrays — convert
    const m: MeshPayload = {
      positions: new Float32Array((payload as any).positions),
      indices: new Uint32Array((payload as any).indices),
      face_normals: new Float32Array((payload as any).face_normals),
      face_centers: new Float32Array((payload as any).face_centers),
      face_e1: new Float32Array((payload as any).face_e1),
      face_e2: new Float32Array((payload as any).face_e2),
      face_area: new Float32Array((payload as any).face_area),
      bbox_min: (payload as any).bbox_min,
      bbox_max: (payload as any).bbox_max,
    };
    viewer.setMesh(m);
    constraints.clear();
    interpolated = null;
    rebuildField();
    const nv = m.positions.length / 3;
    const nf = m.indices.length / 3;
    meshInfoEl.textContent = `${nv.toLocaleString()} vertices · ${nf.toLocaleString()} faces`;
    setStatus(`Loaded: ${selected}`);
  } catch (err) {
    setStatus(`Open failed: ${err}`);
  }
});

btnClear.addEventListener("click", () => {
  for (const f of constraints.keys()) {
    viewer.setFaceColor(f, 0.78, 0.80, 0.84);
  }
  constraints.clear();
  pendingFace = null;
  interpolated = null;
  viewer.showPendingArrow(0, null);
  rebuildField();
  setStatus("All constraints cleared.");
});

btnInterp.addEventListener("click", async () => {
  if (!viewer.payload) return;
  if (constraints.size === 0) {
    setStatus("Set at least one constraint before interpolating.");
    return;
  }
  setStatus(`Interpolating (${constraints.size} constraint${constraints.size === 1 ? "" : "s"})…`);
  const constraintList: Array<[number, [number, number, number]]> = [];
  for (const [f, t] of constraints) constraintList.push([f, t]);
  const iters = parseInt(itersIn.value, 10);
  try {
    const result = await invoke<number[]>("interpolate", {
      constraints: constraintList,
      iters: iters,
    });
    interpolated = new Float32Array(result);
    rebuildField();
    setStatus(`Interpolation done (${iters} iter).`);
  } catch (err) {
    setStatus(`Interp failed: ${err}`);
  }
});

btnResetInterp.addEventListener("click", () => {
  interpolated = null;
  rebuildField();
  setStatus("Field reset to constraints only.");
});

btnExpVtk.addEventListener("click", async () => {
  if (!viewer.payload) return;
  const path = await saveDialog({
    filters: [{ name: "VTK", extensions: ["vtk"] }],
    defaultPath: "fibers.vtk",
  });
  if (!path) return;
  const tensors = interpolated ? Array.from(interpolated) : null;
  const cList: Array<[number, [number, number, number]]> = [];
  for (const [f, t] of constraints) cList.push([f, t]);
  try {
    await invoke("export_vtk", { path, tensors, constraints: cList });
    setStatus(`Exported VTK: ${path}`);
  } catch (err) { setStatus(`Export failed: ${err}`); }
});

btnExpJson.addEventListener("click", async () => {
  if (!viewer.payload) return;
  const path = await saveDialog({
    filters: [{ name: "JSON", extensions: ["json"] }],
    defaultPath: "fibers.json",
  });
  if (!path) return;
  const tensors = interpolated ? Array.from(interpolated) : null;
  const cList: Array<[number, [number, number, number]]> = [];
  for (const [f, t] of constraints) cList.push([f, t]);
  try {
    await invoke("export_json", { path, tensors, constraints: cList });
    setStatus(`Exported JSON: ${path}`);
  } catch (err) { setStatus(`Export failed: ${err}`); }
});

showEdges.addEventListener("change", () => viewer.setWireframe(showEdges.checked));
showField.addEventListener("change", () => viewer.setFiberFieldVisible(showField.checked));
lineScale.addEventListener("input", () => rebuildField());

btnUpdate.addEventListener("click", async () => {
  setStatus("Checking for updates…");
  try {
    const upd = await checkUpdate();
    if (!upd) {
      setStatus("You're up to date.");
      return;
    }
    setStatus(`Update available: ${upd.version}. Downloading…`);
    let downloaded = 0;
    let total = 0;
    await upd.downloadAndInstall((evt) => {
      switch (evt.event) {
        case "Started":
          total = evt.data.contentLength ?? 0;
          break;
        case "Progress":
          downloaded += evt.data.chunkLength;
          if (total > 0) {
            const pct = Math.round((downloaded / total) * 100);
            setStatus(`Downloading update… ${pct}%`);
          }
          break;
        case "Finished":
          setStatus("Update installed. Relaunching…");
          break;
      }
    });
    await relaunch();
  } catch (err) {
    // Common case: no signing key configured locally. Fail soft.
    setStatus(`Update check failed: ${err}`);
  }
});

setStatus("Ready. Open a mesh to begin.");
