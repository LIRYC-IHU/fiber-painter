use crate::mesh::Mesh;

/// Interpolate face-tangent symmetric 2x2 tensors over the mesh.
///
/// Inputs:
///  - constraints: list of (face_id, [txx, txy, tyy]) in the face's local
///    tangent basis (e1, e2).
///  - iters: number of Gauss-Seidel iterations.
///
/// Strategy: lift each tensor into a 3x3 symmetric tensor in the ambient
/// world frame, smooth the 6 unique components by Gauss-Seidel relaxation
/// on the face-adjacency graph (Dirichlet on constrained faces), then
/// project each smoothed 3x3 tensor back onto the face's tangent plane.
pub fn interpolate(
    mesh: &Mesh,
    constraints: &[(u32, [f32; 3])],
    iters: usize,
) -> Vec<f32> {
    let nf = mesh.num_faces();
    // 6 components per face: xx, xy, xz, yy, yz, zz
    let mut fld = vec![0.0f32; nf * 6];
    let mut is_fixed = vec![false; nf];

    // Lift constraints to 3x3.
    for &(f, t) in constraints {
        let i = f as usize;
        if i >= nf { continue; }
        let e1 = mesh.face_e1[i];
        let e2 = mesh.face_e2[i];
        let a = t[0]; let b = t[1]; let c = t[2];
        // T = a*e1*e1^T + b*(e1*e2^T + e2*e1^T) + c*e2*e2^T
        let (xx, xy, xz, yy, yz, zz) = outer_sym(e1, e2, a, b, c);
        let off = 6 * i;
        fld[off + 0] = xx;
        fld[off + 1] = xy;
        fld[off + 2] = xz;
        fld[off + 3] = yy;
        fld[off + 4] = yz;
        fld[off + 5] = zz;
        is_fixed[i] = true;
    }

    if constraints.is_empty() {
        return vec![0.0f32; nf * 3];
    }

    // Initialize unconstrained faces by BFS-flooding nearest constraint values
    // (improves convergence of relaxation).
    bfs_init(mesh, &mut fld, &is_fixed);

    // Gauss-Seidel relaxation. For each unconstrained face, replace its 6-vector
    // by the area-weighted average of its neighbors.
    let adj = &mesh.adjacency;
    for _ in 0..iters {
        for f in 0..nf {
            if is_fixed[f] { continue; }
            let neigh = &adj[f];
            if neigh.is_empty() { continue; }
            let mut sum = [0.0f32; 6];
            let mut w_sum = 0.0f32;
            for &nb in neigh {
                let w = mesh.face_areas[nb as usize].max(1e-12);
                let off = 6 * nb as usize;
                for k in 0..6 { sum[k] += w * fld[off + k]; }
                w_sum += w;
            }
            if w_sum > 0.0 {
                let off = 6 * f;
                for k in 0..6 { fld[off + k] = sum[k] / w_sum; }
            }
        }
    }

    // Project 3x3 -> 2x2 tangent for each face.
    let mut out = vec![0.0f32; nf * 3];
    for f in 0..nf {
        let off = 6 * f;
        let m3 = [
            [fld[off + 0], fld[off + 1], fld[off + 2]],
            [fld[off + 1], fld[off + 3], fld[off + 4]],
            [fld[off + 2], fld[off + 4], fld[off + 5]],
        ];
        let e1 = mesh.face_e1[f];
        let e2 = mesh.face_e2[f];
        let (a, b, c) = project_to_tangent(&m3, e1, e2);
        out[3 * f + 0] = a;
        out[3 * f + 1] = b;
        out[3 * f + 2] = c;
    }
    out
}

#[inline]
fn outer_sym(e1: [f32; 3], e2: [f32; 3], a: f32, b: f32, c: f32) -> (f32, f32, f32, f32, f32, f32) {
    // Returns components of T = a*e1*e1^T + b*(e1*e2^T + e2*e1^T) + c*e2*e2^T
    // as (xx, xy, xz, yy, yz, zz).
    let xx = a * e1[0] * e1[0] + 2.0 * b * e1[0] * e2[0] + c * e2[0] * e2[0];
    let yy = a * e1[1] * e1[1] + 2.0 * b * e1[1] * e2[1] + c * e2[1] * e2[1];
    let zz = a * e1[2] * e1[2] + 2.0 * b * e1[2] * e2[2] + c * e2[2] * e2[2];
    let xy = a * e1[0] * e1[1] + b * (e1[0] * e2[1] + e2[0] * e1[1]) + c * e2[0] * e2[1];
    let xz = a * e1[0] * e1[2] + b * (e1[0] * e2[2] + e2[0] * e1[2]) + c * e2[0] * e2[2];
    let yz = a * e1[1] * e1[2] + b * (e1[1] * e2[2] + e2[1] * e1[2]) + c * e2[1] * e2[2];
    (xx, xy, xz, yy, yz, zz)
}

#[inline]
fn project_to_tangent(m: &[[f32; 3]; 3], e1: [f32; 3], e2: [f32; 3]) -> (f32, f32, f32) {
    // a = e1^T M e1, b = e1^T M e2, c = e2^T M e2.
    let me1 = mv(m, e1);
    let me2 = mv(m, e2);
    let a = dot(e1, me1);
    let b = dot(e1, me2);
    let c = dot(e2, me2);
    (a, b, c)
}

#[inline]
fn mv(m: &[[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

#[inline]
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 { a[0]*b[0] + a[1]*b[1] + a[2]*b[2] }

// BFS-init: for each face, find the nearest constrained face (by edge hops)
// and copy its 3x3 tensor as initial value.
fn bfs_init(mesh: &Mesh, fld: &mut Vec<f32>, fixed: &[bool]) {
    let nf = mesh.num_faces();
    let mut visited = vec![false; nf];
    let mut queue: std::collections::VecDeque<u32> = std::collections::VecDeque::new();
    for (i, &b) in fixed.iter().enumerate() {
        if b { visited[i] = true; queue.push_back(i as u32); }
    }
    while let Some(f) = queue.pop_front() {
        let off_src = 6 * f as usize;
        for &nb in &mesh.adjacency[f as usize] {
            let ni = nb as usize;
            if visited[ni] { continue; }
            visited[ni] = true;
            let off_dst = 6 * ni;
            for k in 0..6 { fld[off_dst + k] = fld[off_src + k]; }
            queue.push_back(nb);
        }
    }
}
