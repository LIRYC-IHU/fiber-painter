use std::fs::File;
use std::io::{BufWriter, Write};

use crate::mesh::Mesh;

/// Write a legacy ASCII VTK file with the mesh + per-face cell data:
///  - "fiber_dir_3d": 3D principal-direction vector per face
///  - "fiber_tensor_2d": 3-component (txx, txy, tyy) per face
///  - "fiber_tensor_3d": symmetric tensor 9 components per face
pub fn write_vtk(path: &str, mesh: &Mesh, field: &[f32]) -> std::io::Result<()> {
    let mut w = BufWriter::new(File::create(path)?);
    writeln!(w, "# vtk DataFile Version 3.0")?;
    writeln!(w, "Fiber Painter export")?;
    writeln!(w, "ASCII")?;
    writeln!(w, "DATASET POLYDATA")?;

    let nv = mesh.vertices.len();
    let nf = mesh.faces.len();

    writeln!(w, "POINTS {} float", nv)?;
    for v in &mesh.vertices {
        writeln!(w, "{} {} {}", v[0], v[1], v[2])?;
    }
    writeln!(w, "POLYGONS {} {}", nf, nf * 4)?;
    for tri in &mesh.faces {
        writeln!(w, "3 {} {} {}", tri[0], tri[1], tri[2])?;
    }

    writeln!(w, "CELL_DATA {}", nf)?;

    // Principal fiber direction in 3D (eigenvector of largest eigenvalue).
    writeln!(w, "VECTORS fiber_dir_3d float")?;
    for f in 0..nf {
        let a = field[3 * f + 0];
        let b = field[3 * f + 1];
        let c = field[3 * f + 2];
        let (dx, dy, dz, _) = principal_3d(mesh, f, a, b, c);
        writeln!(w, "{} {} {}", dx, dy, dz)?;
    }

    // Anisotropy scalar (l1 - max(0,l2))
    writeln!(w, "SCALARS fiber_anisotropy float 1")?;
    writeln!(w, "LOOKUP_TABLE default")?;
    for f in 0..nf {
        let a = field[3 * f + 0];
        let b = field[3 * f + 1];
        let c = field[3 * f + 2];
        let (_, _, _, an) = principal_3d(mesh, f, a, b, c);
        writeln!(w, "{}", an)?;
    }

    // Tangent-basis tensor (txx, txy, tyy)
    writeln!(w, "FIELD FiberData 1")?;
    writeln!(w, "fiber_tensor_2d 3 {} float", nf)?;
    for f in 0..nf {
        writeln!(w, "{} {} {}", field[3 * f], field[3 * f + 1], field[3 * f + 2])?;
    }

    // Full 3x3 symmetric tensor
    writeln!(w, "TENSORS fiber_tensor_3d float")?;
    for f in 0..nf {
        let a = field[3 * f + 0];
        let b = field[3 * f + 1];
        let c = field[3 * f + 2];
        let e1 = mesh.face_e1[f];
        let e2 = mesh.face_e2[f];
        let m = mat_from_tangent(e1, e2, a, b, c);
        writeln!(w, "{} {} {}", m[0][0], m[0][1], m[0][2])?;
        writeln!(w, "{} {} {}", m[1][0], m[1][1], m[1][2])?;
        writeln!(w, "{} {} {}", m[2][0], m[2][1], m[2][2])?;
    }

    w.flush()?;
    Ok(())
}

pub fn write_json(
    path: &str,
    mesh: &Mesh,
    field: &[f32],
    constraints: &[(u32, [f32; 3])],
) -> std::io::Result<()> {
    let mut w = BufWriter::new(File::create(path)?);
    let nv = mesh.vertices.len();
    let nf = mesh.faces.len();

    write!(w, "{{")?;
    write!(w, "\"format\":\"fiber-painter/1\",")?;
    write!(w, "\"num_vertices\":{},", nv)?;
    write!(w, "\"num_faces\":{},", nf)?;

    write!(w, "\"vertices\":[")?;
    for (i, v) in mesh.vertices.iter().enumerate() {
        if i > 0 { write!(w, ",")?; }
        write!(w, "[{},{},{}]", v[0], v[1], v[2])?;
    }
    write!(w, "],")?;

    write!(w, "\"faces\":[")?;
    for (i, f) in mesh.faces.iter().enumerate() {
        if i > 0 { write!(w, ",")?; }
        write!(w, "[{},{},{}]", f[0], f[1], f[2])?;
    }
    write!(w, "],")?;

    write!(w, "\"face_tangent_basis\":[")?;
    for i in 0..nf {
        if i > 0 { write!(w, ",")?; }
        let e1 = mesh.face_e1[i];
        let e2 = mesh.face_e2[i];
        write!(
            w,
            "{{\"e1\":[{},{},{}],\"e2\":[{},{},{}]}}",
            e1[0], e1[1], e1[2], e2[0], e2[1], e2[2]
        )?;
    }
    write!(w, "],")?;

    write!(w, "\"fiber_tensor_2d\":[")?;
    for i in 0..nf {
        if i > 0 { write!(w, ",")?; }
        write!(
            w,
            "[{},{},{}]",
            field[3 * i + 0],
            field[3 * i + 1],
            field[3 * i + 2]
        )?;
    }
    write!(w, "],")?;

    write!(w, "\"constraints\":[")?;
    for (i, (fi, t)) in constraints.iter().enumerate() {
        if i > 0 { write!(w, ",")?; }
        write!(
            w,
            "{{\"face\":{},\"tensor_2d\":[{},{},{}]}}",
            fi, t[0], t[1], t[2]
        )?;
    }
    write!(w, "]")?;
    write!(w, "}}")?;
    w.flush()?;
    Ok(())
}

fn mat_from_tangent(e1: [f32; 3], e2: [f32; 3], a: f32, b: f32, c: f32) -> [[f32; 3]; 3] {
    let mut m = [[0.0f32; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            m[i][j] = a * e1[i] * e1[j]
                + b * (e1[i] * e2[j] + e2[i] * e1[j])
                + c * e2[i] * e2[j];
        }
    }
    m
}

fn principal_3d(mesh: &Mesh, f: usize, a: f32, b: f32, c: f32) -> (f32, f32, f32, f32) {
    // 2x2 eigendecomp in tangent basis, return 3D direction + anisotropy.
    let tr = a + c;
    let diff = a - c;
    let r = ((diff * diff) + 4.0 * b * b).sqrt();
    let l1 = 0.5 * (tr + r);
    let l2 = 0.5 * (tr - r);
    let (mut vx, mut vy) = (b, l1 - a);
    let nn = (vx * vx + vy * vy).sqrt();
    if nn < 1e-12 { vx = 1.0; vy = 0.0; } else { vx /= nn; vy /= nn; }
    let e1 = mesh.face_e1[f];
    let e2 = mesh.face_e2[f];
    let dx = vx * e1[0] + vy * e2[0];
    let dy = vx * e1[1] + vy * e2[1];
    let dz = vx * e1[2] + vy * e2[2];
    let aniso = (l1 - l2.max(0.0)).max(0.0);
    (dx, dy, dz, aniso)
}
