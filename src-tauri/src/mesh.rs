use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct Mesh {
    pub vertices: Vec<[f32; 3]>,
    pub faces: Vec<[u32; 3]>,
    pub face_normals: Vec<[f32; 3]>,
    pub face_centers: Vec<[f32; 3]>,
    pub face_e1: Vec<[f32; 3]>,
    pub face_e2: Vec<[f32; 3]>,
    pub face_areas: Vec<f32>,
    pub bbox_min: [f32; 3],
    pub bbox_max: [f32; 3],
    pub adjacency: Vec<Vec<u32>>,
}

impl Mesh {
    pub fn from_raw(vertices: Vec<[f32; 3]>, faces: Vec<[u32; 3]>) -> Self {
        let mut m = Mesh {
            vertices,
            faces,
            face_normals: Vec::new(),
            face_centers: Vec::new(),
            face_e1: Vec::new(),
            face_e2: Vec::new(),
            face_areas: Vec::new(),
            bbox_min: [f32::INFINITY; 3],
            bbox_max: [f32::NEG_INFINITY; 3],
            adjacency: Vec::new(),
        };
        m.recompute();
        m
    }

    pub fn num_faces(&self) -> usize { self.faces.len() }

    fn recompute(&mut self) {
        let nf = self.faces.len();
        self.face_normals = vec![[0.0; 3]; nf];
        self.face_centers = vec![[0.0; 3]; nf];
        self.face_e1 = vec![[0.0; 3]; nf];
        self.face_e2 = vec![[0.0; 3]; nf];
        self.face_areas = vec![0.0; nf];

        let mut bmin = [f32::INFINITY; 3];
        let mut bmax = [f32::NEG_INFINITY; 3];
        for v in &self.vertices {
            for k in 0..3 {
                if v[k] < bmin[k] { bmin[k] = v[k]; }
                if v[k] > bmax[k] { bmax[k] = v[k]; }
            }
        }
        if !bmin[0].is_finite() {
            bmin = [0.0; 3];
            bmax = [0.0; 3];
        }
        self.bbox_min = bmin;
        self.bbox_max = bmax;

        for (f, tri) in self.faces.iter().enumerate() {
            let a = self.vertices[tri[0] as usize];
            let b = self.vertices[tri[1] as usize];
            let c = self.vertices[tri[2] as usize];
            let ab = sub(b, a);
            let ac = sub(c, a);
            let n = cross(ab, ac);
            let len = norm(n);
            let area = 0.5 * len;
            let nrm = if len > 1e-20 { scale(n, 1.0 / len) } else { [0.0, 0.0, 1.0] };
            let center = [
                (a[0] + b[0] + c[0]) / 3.0,
                (a[1] + b[1] + c[1]) / 3.0,
                (a[2] + b[2] + c[2]) / 3.0,
            ];
            // e1 = normalized(ab projected to plane) = normalized ab (already in plane).
            let e1 = normalize_or_default(ab, [1.0, 0.0, 0.0]);
            // e2 = nrm x e1
            let e2 = cross(nrm, e1);
            self.face_normals[f] = nrm;
            self.face_centers[f] = center;
            self.face_e1[f] = e1;
            self.face_e2[f] = e2;
            self.face_areas[f] = area;
        }

        // Edge -> faces map for adjacency
        let mut edge_map: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
        for (fi, tri) in self.faces.iter().enumerate() {
            let fi = fi as u32;
            let e = [
                edge_key(tri[0], tri[1]),
                edge_key(tri[1], tri[2]),
                edge_key(tri[2], tri[0]),
            ];
            for k in 0..3 {
                edge_map.entry(e[k]).or_default().push(fi);
            }
        }
        let mut adj: Vec<Vec<u32>> = vec![Vec::with_capacity(3); self.faces.len()];
        for faces in edge_map.values() {
            if faces.len() < 2 { continue; }
            for i in 0..faces.len() {
                for j in (i + 1)..faces.len() {
                    let a = faces[i] as usize;
                    let b = faces[j];
                    let aa = faces[j] as usize;
                    let bb = faces[i];
                    if !adj[a].contains(&b) {
                        adj[a].push(b);
                    }
                    if !adj[aa].contains(&bb) {
                        adj[aa].push(bb);
                    }
                }
            }
        }
        self.adjacency = adj;
    }

    pub fn flat_positions(&self) -> Vec<f32> {
        let mut o = Vec::with_capacity(self.vertices.len() * 3);
        for v in &self.vertices { o.extend_from_slice(v); }
        o
    }
    pub fn flat_indices(&self) -> Vec<u32> {
        let mut o = Vec::with_capacity(self.faces.len() * 3);
        for f in &self.faces { o.extend_from_slice(f); }
        o
    }
    pub fn flat_face_normals(&self) -> Vec<f32> {
        let mut o = Vec::with_capacity(self.face_normals.len() * 3);
        for v in &self.face_normals { o.extend_from_slice(v); }
        o
    }
    pub fn flat_face_centers(&self) -> Vec<f32> {
        let mut o = Vec::with_capacity(self.face_centers.len() * 3);
        for v in &self.face_centers { o.extend_from_slice(v); }
        o
    }
    pub fn flat_face_e1(&self) -> Vec<f32> {
        let mut o = Vec::with_capacity(self.face_e1.len() * 3);
        for v in &self.face_e1 { o.extend_from_slice(v); }
        o
    }
    pub fn flat_face_e2(&self) -> Vec<f32> {
        let mut o = Vec::with_capacity(self.face_e2.len() * 3);
        for v in &self.face_e2 { o.extend_from_slice(v); }
        o
    }
}

#[inline] fn edge_key(a: u32, b: u32) -> (u32, u32) { if a < b { (a, b) } else { (b, a) } }
#[inline] pub fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { [a[0]-b[0], a[1]-b[1], a[2]-b[2]] }
#[inline] pub fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]]
}
#[inline] pub fn norm(a: [f32; 3]) -> f32 { (a[0]*a[0]+a[1]*a[1]+a[2]*a[2]).sqrt() }
#[inline] pub fn scale(a: [f32; 3], s: f32) -> [f32; 3] { [a[0]*s, a[1]*s, a[2]*s] }
#[inline] pub fn normalize_or_default(a: [f32; 3], def: [f32; 3]) -> [f32; 3] {
    let n = norm(a);
    if n > 1e-20 { scale(a, 1.0/n) } else { def }
}
