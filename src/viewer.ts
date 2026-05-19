import * as THREE from "three";

export interface MeshPayload {
  positions: Float32Array;       // 3*Nv
  indices: Uint32Array;          // 3*Nf
  face_normals: Float32Array;    // 3*Nf
  face_centers: Float32Array;    // 3*Nf
  face_e1: Float32Array;         // 3*Nf
  face_e2: Float32Array;         // 3*Nf
  face_area: Float32Array;       // Nf
  bbox_min: [number, number, number];
  bbox_max: [number, number, number];
}

export class Viewer {
  readonly scene = new THREE.Scene();
  readonly camera: THREE.PerspectiveCamera;
  readonly renderer: THREE.WebGLRenderer;
  private canvas: HTMLCanvasElement;
  private raycaster = new THREE.Raycaster();

  // mesh objects
  private mesh: THREE.Mesh | null = null;
  private wire: THREE.LineSegments | null = null;
  private faceColors: Float32Array | null = null;
  private geom: THREE.BufferGeometry | null = null;

  // fiber field lines (instanced as line segments)
  private fiberLines: THREE.LineSegments | null = null;

  // hover/select highlight
  private highlight: THREE.Mesh | null = null;
  private pendingFaceArrow: THREE.ArrowHelper | null = null;

  // camera orbit state
  private target = new THREE.Vector3();
  private spherical = new THREE.Spherical(5, Math.PI / 3, Math.PI / 4);

  // public mesh payload
  payload: MeshPayload | null = null;

  constructor(canvas: HTMLCanvasElement) {
    this.canvas = canvas;
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
    this.renderer.setPixelRatio(window.devicePixelRatio);
    this.renderer.setClearColor(0x0f1115, 1);

    this.camera = new THREE.PerspectiveCamera(45, 1, 0.01, 1000);
    this.updateCamera();

    const hemi = new THREE.HemisphereLight(0xffffff, 0x404060, 0.7);
    this.scene.add(hemi);
    const dir1 = new THREE.DirectionalLight(0xffffff, 0.8);
    dir1.position.set(2, 3, 2);
    this.scene.add(dir1);
    const dir2 = new THREE.DirectionalLight(0x99bbff, 0.35);
    dir2.position.set(-3, -1, -2);
    this.scene.add(dir2);

    this.resize();
    window.addEventListener("resize", () => this.resize());
    this.animate();
  }

  resize() {
    const w = this.canvas.clientWidth;
    const h = this.canvas.clientHeight;
    this.renderer.setSize(w, h, false);
    this.camera.aspect = w / Math.max(1, h);
    this.camera.updateProjectionMatrix();
  }

  private updateCamera() {
    const off = new THREE.Vector3().setFromSpherical(this.spherical);
    this.camera.position.copy(this.target).add(off);
    this.camera.lookAt(this.target);
  }

  setMesh(p: MeshPayload) {
    this.payload = p;
    if (this.mesh) {
      this.scene.remove(this.mesh);
      this.mesh.geometry.dispose();
      (this.mesh.material as THREE.Material).dispose();
      this.mesh = null;
    }
    if (this.wire) {
      this.scene.remove(this.wire);
      this.wire.geometry.dispose();
      (this.wire.material as THREE.Material).dispose();
      this.wire = null;
    }
    if (this.fiberLines) {
      this.scene.remove(this.fiberLines);
      this.fiberLines.geometry.dispose();
      (this.fiberLines.material as THREE.Material).dispose();
      this.fiberLines = null;
    }

    const geom = new THREE.BufferGeometry();
    geom.setAttribute("position", new THREE.BufferAttribute(p.positions, 3));
    geom.setIndex(new THREE.BufferAttribute(p.indices, 1));
    geom.computeVertexNormals();

    // per-face color: convert to per-vertex via non-indexed? We'll use vertex
    // colors mapped per-face by duplicating attributes. Simpler approach:
    // use a face-id attribute and lookup. We go simple — non-indexed geom.
    const nf = p.indices.length / 3;
    const pos = new Float32Array(nf * 9);
    const cols = new Float32Array(nf * 9);
    const fid = new Float32Array(nf * 3);
    for (let f = 0; f < nf; f++) {
      for (let k = 0; k < 3; k++) {
        const vi = p.indices[3 * f + k];
        pos[9 * f + 3 * k + 0] = p.positions[3 * vi + 0];
        pos[9 * f + 3 * k + 1] = p.positions[3 * vi + 1];
        pos[9 * f + 3 * k + 2] = p.positions[3 * vi + 2];
        cols[9 * f + 3 * k + 0] = 0.78;
        cols[9 * f + 3 * k + 1] = 0.80;
        cols[9 * f + 3 * k + 2] = 0.84;
        fid[3 * f + k] = f;
      }
    }
    const ng = new THREE.BufferGeometry();
    ng.setAttribute("position", new THREE.BufferAttribute(pos, 3));
    ng.setAttribute("color", new THREE.BufferAttribute(cols, 3));
    ng.setAttribute("faceId", new THREE.BufferAttribute(fid, 1));
    ng.computeVertexNormals();
    this.geom = ng;
    this.faceColors = cols;

    const mat = new THREE.MeshPhongMaterial({
      vertexColors: true,
      flatShading: true,
      side: THREE.DoubleSide,
      shininess: 12,
    });
    this.mesh = new THREE.Mesh(ng, mat);
    this.scene.add(this.mesh);

    // wireframe
    const wg = new THREE.WireframeGeometry(ng);
    const wmat = new THREE.LineBasicMaterial({ color: 0x000000, transparent: true, opacity: 0.25 });
    this.wire = new THREE.LineSegments(wg, wmat);
    this.wire.visible = false;
    this.scene.add(this.wire);

    // frame camera
    const cx = 0.5 * (p.bbox_min[0] + p.bbox_max[0]);
    const cy = 0.5 * (p.bbox_min[1] + p.bbox_max[1]);
    const cz = 0.5 * (p.bbox_min[2] + p.bbox_max[2]);
    const sx = p.bbox_max[0] - p.bbox_min[0];
    const sy = p.bbox_max[1] - p.bbox_min[1];
    const sz = p.bbox_max[2] - p.bbox_min[2];
    const diag = Math.sqrt(sx * sx + sy * sy + sz * sz);
    this.target.set(cx, cy, cz);
    this.spherical.radius = diag * 1.6;
    this.spherical.phi = Math.PI / 3;
    this.spherical.theta = Math.PI / 4;
    this.updateCamera();
  }

  setWireframe(on: boolean) {
    if (this.wire) this.wire.visible = on;
  }

  setFiberFieldVisible(on: boolean) {
    if (this.fiberLines) this.fiberLines.visible = on;
  }

  // Update per-face base color tint (used to color constrained faces).
  setFaceColor(face: number, r: number, g: number, b: number) {
    if (!this.faceColors || !this.geom) return;
    const off = 9 * face;
    for (let k = 0; k < 3; k++) {
      this.faceColors[off + 3 * k + 0] = r;
      this.faceColors[off + 3 * k + 1] = g;
      this.faceColors[off + 3 * k + 2] = b;
    }
    (this.geom.attributes.color as THREE.BufferAttribute).needsUpdate = true;
  }

  resetFaceColors() {
    if (!this.faceColors || !this.geom) return;
    for (let i = 0; i < this.faceColors.length; i += 3) {
      this.faceColors[i + 0] = 0.78;
      this.faceColors[i + 1] = 0.80;
      this.faceColors[i + 2] = 0.84;
    }
    (this.geom.attributes.color as THREE.BufferAttribute).needsUpdate = true;
  }

  // Build a single THREE.LineSegments object that draws each face's fiber
  // direction as a short segment centered on the face center.
  setFiberField(tensors: Float32Array, scale: number) {
    if (!this.payload) return;
    const p = this.payload;
    const nf = p.face_centers.length / 3;
    const positions = new Float32Array(nf * 6);
    const colors = new Float32Array(nf * 6);
    const CR = 1.0, CG = 0.35, CB = 0.15; // uniform fiber color (no anisotropy encoding)
    for (let f = 0; f < nf; f++) {
      const a = tensors[3 * f + 0];
      const b = tensors[3 * f + 1];
      const c = tensors[3 * f + 2];
      // Principal eigenvector — the tensor is only a vehicle for interpolating
      // non-oriented directions; we discard magnitude / anisotropy here.
      const diff = a - c;
      const r = Math.sqrt(diff * diff + 4 * b * b);
      const l1 = 0.5 * ((a + c) + r);
      let vx = b, vy = l1 - a;
      const n = Math.hypot(vx, vy);
      if (n < 1e-12) {
        // Degenerate (zero) tensor: face has no defined direction yet. Skip
        // (collapse the segment to a point so it's invisible).
        const cxp = p.face_centers[3 * f + 0];
        const cyp = p.face_centers[3 * f + 1];
        const czp = p.face_centers[3 * f + 2];
        positions[6 * f + 0] = cxp; positions[6 * f + 1] = cyp; positions[6 * f + 2] = czp;
        positions[6 * f + 3] = cxp; positions[6 * f + 4] = cyp; positions[6 * f + 5] = czp;
        colors[6 * f + 0] = CR; colors[6 * f + 1] = CG; colors[6 * f + 2] = CB;
        colors[6 * f + 3] = CR; colors[6 * f + 4] = CG; colors[6 * f + 5] = CB;
        continue;
      }
      vx /= n; vy /= n;
      const len = Math.sqrt(p.face_area[f]) * 0.9 * scale;
      const cxp = p.face_centers[3 * f + 0];
      const cyp = p.face_centers[3 * f + 1];
      const czp = p.face_centers[3 * f + 2];
      const e1x = p.face_e1[3 * f + 0];
      const e1y = p.face_e1[3 * f + 1];
      const e1z = p.face_e1[3 * f + 2];
      const e2x = p.face_e2[3 * f + 0];
      const e2y = p.face_e2[3 * f + 1];
      const e2z = p.face_e2[3 * f + 2];
      const dx = vx * e1x + vy * e2x;
      const dy = vx * e1y + vy * e2y;
      const dz = vx * e1z + vy * e2z;
      const nx = p.face_normals[3 * f + 0];
      const ny = p.face_normals[3 * f + 1];
      const nz = p.face_normals[3 * f + 2];
      const lift = len * 0.05;
      positions[6 * f + 0] = cxp - 0.5 * len * dx + nx * lift;
      positions[6 * f + 1] = cyp - 0.5 * len * dy + ny * lift;
      positions[6 * f + 2] = czp - 0.5 * len * dz + nz * lift;
      positions[6 * f + 3] = cxp + 0.5 * len * dx + nx * lift;
      positions[6 * f + 4] = cyp + 0.5 * len * dy + ny * lift;
      positions[6 * f + 5] = czp + 0.5 * len * dz + nz * lift;
      colors[6 * f + 0] = CR; colors[6 * f + 1] = CG; colors[6 * f + 2] = CB;
      colors[6 * f + 3] = CR; colors[6 * f + 4] = CG; colors[6 * f + 5] = CB;
    }
    if (this.fiberLines) {
      this.scene.remove(this.fiberLines);
      this.fiberLines.geometry.dispose();
      (this.fiberLines.material as THREE.Material).dispose();
    }
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.BufferAttribute(positions, 3));
    g.setAttribute("color", new THREE.BufferAttribute(colors, 3));
    const m = new THREE.LineBasicMaterial({ vertexColors: true });
    this.fiberLines = new THREE.LineSegments(g, m);
    this.scene.add(this.fiberLines);
  }

  // Show an arrow over a face at center indicating a 2D tangent direction.
  showPendingArrow(face: number, dir2: [number, number] | null) {
    if (this.pendingFaceArrow) {
      this.scene.remove(this.pendingFaceArrow);
      this.pendingFaceArrow.dispose();
      this.pendingFaceArrow = null;
    }
    if (dir2 === null || !this.payload) return;
    const p = this.payload;
    const cx = p.face_centers[3 * face + 0];
    const cy = p.face_centers[3 * face + 1];
    const cz = p.face_centers[3 * face + 2];
    const e1 = new THREE.Vector3(p.face_e1[3 * face + 0], p.face_e1[3 * face + 1], p.face_e1[3 * face + 2]);
    const e2 = new THREE.Vector3(p.face_e2[3 * face + 0], p.face_e2[3 * face + 1], p.face_e2[3 * face + 2]);
    const d = new THREE.Vector3().copy(e1).multiplyScalar(dir2[0]).add(e2.multiplyScalar(dir2[1])).normalize();
    const len = Math.sqrt(p.face_area[face]) * 1.3;
    const a = new THREE.ArrowHelper(d, new THREE.Vector3(cx, cy, cz), len, 0x6cb4ff, len * 0.3, len * 0.25);
    this.scene.add(a);
    this.pendingFaceArrow = a;
  }

  // Returns face index hit by mouse, or -1.
  pickFace(clientX: number, clientY: number): { faceId: number; point: THREE.Vector3 } | null {
    if (!this.mesh) return null;
    const rect = this.canvas.getBoundingClientRect();
    const mx = ((clientX - rect.left) / rect.width) * 2 - 1;
    const my = -((clientY - rect.top) / rect.height) * 2 + 1;
    this.raycaster.setFromCamera(new THREE.Vector2(mx, my), this.camera);
    const hits = this.raycaster.intersectObject(this.mesh, false);
    if (hits.length === 0) return null;
    const h = hits[0];
    // We built a non-indexed mesh: face index is h.faceIndex.
    if (h.faceIndex == null) return null;
    return { faceId: h.faceIndex, point: h.point.clone() };
  }

  // === Camera orbit ===
  orbit(dx: number, dy: number) {
    this.spherical.theta -= dx * 0.005;
    this.spherical.phi = Math.max(0.01, Math.min(Math.PI - 0.01, this.spherical.phi - dy * 0.005));
    this.updateCamera();
  }
  pan(dx: number, dy: number) {
    const right = new THREE.Vector3();
    const up = new THREE.Vector3();
    this.camera.getWorldDirection(right);
    right.cross(this.camera.up).normalize();
    up.copy(this.camera.up).normalize();
    const k = this.spherical.radius * 0.0015;
    this.target.addScaledVector(right, -dx * k);
    this.target.addScaledVector(up, dy * k);
    this.updateCamera();
  }
  zoom(d: number) {
    this.spherical.radius *= Math.exp(d * 0.001);
    this.spherical.radius = Math.max(0.001, this.spherical.radius);
    this.updateCamera();
  }

  private animate = () => {
    requestAnimationFrame(this.animate);
    this.renderer.render(this.scene, this.camera);
  };
}
