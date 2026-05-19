// Symmetric 2x2 tensor utilities. We store as [txx, txy, tyy] in face tangent
// basis (e1, e2). A "fiber direction" is a unit vector v in this 2D basis;
// its rank-1 tensor is [v.x*v.x, v.x*v.y, v.y*v.y].

export type Tensor2 = [number, number, number]; // txx, txy, tyy

export function rank1(vx: number, vy: number): Tensor2 {
  return [vx * vx, vx * vy, vy * vy];
}

// Principal direction (largest eigenvalue) + eigenvalues of a symmetric 2x2.
// Returns { dir: [cx, sy], lambda1, lambda2 } where dir is unit vector.
export function eig2(t: Tensor2): { dir: [number, number]; l1: number; l2: number } {
  const a = t[0], b = t[1], c = t[2];
  const tr = a + c;
  const diff = a - c;
  const r = Math.sqrt(diff * diff + 4 * b * b);
  const l1 = 0.5 * (tr + r);
  const l2 = 0.5 * (tr - r);
  // Eigenvector for l1: solves (a - l1) x + b y = 0
  let vx = b;
  let vy = l1 - a;
  const n = Math.hypot(vx, vy);
  if (n < 1e-12) {
    vx = 1; vy = 0;
  } else {
    vx /= n; vy /= n;
  }
  return { dir: [vx, vy], l1, l2 };
}
