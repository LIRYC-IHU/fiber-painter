mod mesh;
mod io;
mod interp;
mod export;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_example_ply() {
        let m = io::load_ply("../assets/la_body.ply").expect("load");
        assert_eq!(m.vertices.len(), 3374);
        assert_eq!(m.faces.len(), 6587);
        // every face has at least one adjacent face for this manifold mesh
        let isolated = m.adjacency.iter().filter(|n| n.is_empty()).count();
        assert!(isolated < m.faces.len() / 10, "too many isolated faces: {}", isolated);
    }

    #[test]
    fn interpolation_runs() {
        let m = io::load_ply("../assets/la_body.ply").expect("load");
        // Constrain face 0 with a tensor [1, 0, 0] (rank-1 along e1)
        let constraints = vec![(0u32, [1.0f32, 0.0, 0.0])];
        let out = interp::interpolate(&m, &constraints, 50);
        assert_eq!(out.len(), m.faces.len() * 3);
        // Face 0 must keep its constraint exactly
        assert!((out[0] - 1.0).abs() < 1e-3, "fixed face changed: {}", out[0]);
        // No NaNs
        assert!(out.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn exports_vtk_and_json() {
        let m = io::load_ply("../assets/la_body.ply").expect("load");
        let cs = vec![(0u32, [1.0f32, 0.0, 0.0])];
        let field = interp::interpolate(&m, &cs, 20);
        let tmp_vtk = std::env::temp_dir().join("_fp_test.vtk");
        let tmp_json = std::env::temp_dir().join("_fp_test.json");
        export::write_vtk(tmp_vtk.to_str().unwrap(), &m, &field).expect("vtk");
        export::write_json(tmp_json.to_str().unwrap(), &m, &field, &cs).expect("json");
        let s = std::fs::read_to_string(&tmp_vtk).unwrap();
        assert!(s.contains("POINTS 3374"));
        assert!(s.contains("POLYGONS 6587"));
        assert!(s.contains("fiber_dir_3d"));
        let s2 = std::fs::read_to_string(&tmp_json).unwrap();
        assert!(s2.starts_with("{"));
        assert!(s2.contains("\"num_faces\":6587"));
    }
}

use std::sync::Mutex;

use serde::Serialize;
use tauri::State;

use mesh::Mesh;

#[derive(Default)]
struct AppState {
    mesh: Mutex<Option<Mesh>>,
}

#[derive(Serialize)]
struct MeshPayload {
    positions: Vec<f32>,
    indices: Vec<u32>,
    face_normals: Vec<f32>,
    face_centers: Vec<f32>,
    face_e1: Vec<f32>,
    face_e2: Vec<f32>,
    face_area: Vec<f32>,
    bbox_min: [f32; 3],
    bbox_max: [f32; 3],
}

#[tauri::command]
fn load_mesh(path: String, state: State<'_, AppState>) -> Result<MeshPayload, String> {
    let mesh = io::load_any(&path).map_err(|e| e.to_string())?;
    let payload = MeshPayload {
        positions: mesh.flat_positions(),
        indices: mesh.flat_indices(),
        face_normals: mesh.flat_face_normals(),
        face_centers: mesh.flat_face_centers(),
        face_e1: mesh.flat_face_e1(),
        face_e2: mesh.flat_face_e2(),
        face_area: mesh.face_areas.clone(),
        bbox_min: mesh.bbox_min,
        bbox_max: mesh.bbox_max,
    };
    *state.mesh.lock().unwrap() = Some(mesh);
    Ok(payload)
}

#[tauri::command]
fn interpolate(
    constraints: Vec<(u32, [f32; 3])>,
    iters: u32,
    state: State<'_, AppState>,
) -> Result<Vec<f32>, String> {
    let guard = state.mesh.lock().unwrap();
    let mesh = guard.as_ref().ok_or("no mesh loaded")?;
    Ok(interp::interpolate(mesh, &constraints, iters as usize))
}

#[tauri::command]
fn export_vtk(
    path: String,
    tensors: Option<Vec<f32>>,
    constraints: Vec<(u32, [f32; 3])>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let guard = state.mesh.lock().unwrap();
    let mesh = guard.as_ref().ok_or("no mesh loaded")?;
    let n = mesh.num_faces();
    let field = build_field(n, tensors, &constraints);
    export::write_vtk(&path, mesh, &field).map_err(|e| e.to_string())
}

#[tauri::command]
fn export_json(
    path: String,
    tensors: Option<Vec<f32>>,
    constraints: Vec<(u32, [f32; 3])>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let guard = state.mesh.lock().unwrap();
    let mesh = guard.as_ref().ok_or("no mesh loaded")?;
    let n = mesh.num_faces();
    let field = build_field(n, tensors, &constraints);
    export::write_json(&path, mesh, &field, &constraints).map_err(|e| e.to_string())
}

fn build_field(nf: usize, tensors: Option<Vec<f32>>, constraints: &[(u32, [f32; 3])]) -> Vec<f32> {
    match tensors {
        Some(t) if t.len() == nf * 3 => t,
        _ => {
            let mut v = vec![0.0f32; nf * 3];
            for &(f, t) in constraints {
                let i = f as usize;
                if i < nf {
                    v[3 * i] = t[0];
                    v[3 * i + 1] = t[1];
                    v[3 * i + 2] = t[2];
                }
            }
            v
        }
    }
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            load_mesh,
            interpolate,
            export_vtk,
            export_json,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
