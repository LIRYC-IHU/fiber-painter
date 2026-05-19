use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

use byteorder::{BigEndian, LittleEndian, ReadBytesExt};

use crate::mesh::Mesh;

#[derive(Debug)]
pub enum IoError {
    Io(std::io::Error),
    Parse(String),
    Unsupported(String),
}

impl std::fmt::Display for IoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IoError::Io(e) => write!(f, "io error: {}", e),
            IoError::Parse(s) => write!(f, "parse error: {}", s),
            IoError::Unsupported(s) => write!(f, "unsupported: {}", s),
        }
    }
}

impl std::error::Error for IoError {}
impl From<std::io::Error> for IoError {
    fn from(e: std::io::Error) -> Self { IoError::Io(e) }
}

pub fn load_any(path: &str) -> Result<Mesh, IoError> {
    let p = Path::new(path);
    let ext = p
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "ply" => load_ply(path),
        "obj" => load_obj(path),
        "vtk" => load_vtk(path),
        other => Err(IoError::Unsupported(format!("extension .{}", other))),
    }
}

// ===== PLY =====
// Supports binary little/big endian and ASCII PLY with at minimum
// vertex { x, y, z, ... } and face { list ... vertex_indices }.
#[derive(Clone, Copy, PartialEq)]
enum PlyFmt { Ascii, BinLe, BinBe }

#[derive(Clone)]
enum ElProp {
    Scalar(String, String),               // (type, name)
    List(String, String, String),         // (count_type, item_type, name)
}

#[derive(Clone)]
struct Element { name: String, count: usize, props: Vec<ElProp> }

struct AsciiToks {
    buf: String,
    cursor: usize,
}

impl AsciiToks {
    fn refill<R: BufRead>(&mut self, r: &mut R) -> Result<(), IoError> {
        self.buf.clear();
        self.cursor = 0;
        let n = r.read_line(&mut self.buf)?;
        if n == 0 { return Err(IoError::Parse("unexpected EOF (ascii)".into())); }
        Ok(())
    }
    fn next_token(&mut self) -> Option<&str> {
        let bytes = self.buf.as_bytes();
        while self.cursor < bytes.len() && bytes[self.cursor].is_ascii_whitespace() {
            self.cursor += 1;
        }
        if self.cursor >= bytes.len() { return None; }
        let start = self.cursor;
        while self.cursor < bytes.len() && !bytes[self.cursor].is_ascii_whitespace() {
            self.cursor += 1;
        }
        Some(&self.buf[start..self.cursor])
    }
}

fn read_scalar_bin<R: Read>(r: &mut R, ty: &str, le: bool) -> Result<f64, IoError> {
    macro_rules! rd {
        ($e:expr, $be:expr) => { if le { $e } else { $be } };
    }
    Ok(match ty {
        "char" | "int8" => r.read_i8()? as f64,
        "uchar" | "uint8" => r.read_u8()? as f64,
        "short" | "int16" => rd!(r.read_i16::<LittleEndian>()?, r.read_i16::<BigEndian>()?) as f64,
        "ushort" | "uint16" => rd!(r.read_u16::<LittleEndian>()?, r.read_u16::<BigEndian>()?) as f64,
        "int" | "int32" => rd!(r.read_i32::<LittleEndian>()?, r.read_i32::<BigEndian>()?) as f64,
        "uint" | "uint32" => rd!(r.read_u32::<LittleEndian>()?, r.read_u32::<BigEndian>()?) as f64,
        "float" | "float32" => rd!(r.read_f32::<LittleEndian>()?, r.read_f32::<BigEndian>()?) as f64,
        "double" | "float64" => rd!(r.read_f64::<LittleEndian>()?, r.read_f64::<BigEndian>()?) as f64,
        other => return Err(IoError::Parse(format!("unknown ply type {}", other))),
    })
}

fn read_scalar_ascii(toks: &mut AsciiToks) -> Result<f64, IoError> {
    let t = toks.next_token().ok_or_else(|| IoError::Parse("missing ascii token".into()))?;
    t.parse::<f64>().map_err(|_| IoError::Parse(format!("bad number '{}'", t)))
}

pub fn load_ply(path: &str) -> Result<Mesh, IoError> {
    let mut f = BufReader::new(File::open(path)?);

    let mut header = Vec::<String>::new();
    loop {
        let mut line = String::new();
        let n = f.read_line(&mut line)?;
        if n == 0 { return Err(IoError::Parse("unexpected EOF in PLY header".into())); }
        let t = line.trim_end_matches(&['\r', '\n'][..]).to_string();
        if t == "end_header" { break; }
        header.push(t);
    }
    if header.first().map(|s| s.as_str()) != Some("ply") {
        return Err(IoError::Parse("not a PLY file".into()));
    }

    let mut fmt = PlyFmt::Ascii;
    let mut elements: Vec<Element> = Vec::new();

    for line in header.iter().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        match parts.as_slice() {
            ["format", f0, _] => {
                fmt = match *f0 {
                    "ascii" => PlyFmt::Ascii,
                    "binary_little_endian" => PlyFmt::BinLe,
                    "binary_big_endian" => PlyFmt::BinBe,
                    other => return Err(IoError::Parse(format!("unknown ply format {}", other))),
                };
            }
            ["element", name, count] => {
                let c: usize = count.parse().map_err(|_| IoError::Parse("bad element count".into()))?;
                elements.push(Element { name: name.to_string(), count: c, props: vec![] });
            }
            ["property", "list", ct, it, name] => {
                if let Some(e) = elements.last_mut() {
                    e.props.push(ElProp::List(ct.to_string(), it.to_string(), name.to_string()));
                }
            }
            ["property", ty, name] => {
                if let Some(e) = elements.last_mut() {
                    e.props.push(ElProp::Scalar(ty.to_string(), name.to_string()));
                }
            }
            _ => { /* comments etc */ }
        }
    }

    let mut vertices: Vec<[f32; 3]> = Vec::new();
    let mut faces: Vec<[u32; 3]> = Vec::new();
    let mut toks = AsciiToks { buf: String::new(), cursor: 0 };

    for el in &elements {
        if el.name == "vertex" { vertices.reserve(el.count); }

        for _ in 0..el.count {
            if fmt == PlyFmt::Ascii { toks.refill(&mut f)?; }

            let mut x = 0.0f64; let mut y = 0.0f64; let mut z = 0.0f64;
            let mut idx: Vec<u32> = Vec::new();

            for prop in &el.props {
                match prop {
                    ElProp::Scalar(ty, name) => {
                        let val = if fmt == PlyFmt::Ascii {
                            read_scalar_ascii(&mut toks)?
                        } else {
                            read_scalar_bin(&mut f, ty, fmt == PlyFmt::BinLe)?
                        };
                        match name.as_str() {
                            "x" => x = val,
                            "y" => y = val,
                            "z" => z = val,
                            _ => {}
                        }
                    }
                    ElProp::List(ct, it, name) => {
                        let n = if fmt == PlyFmt::Ascii {
                            read_scalar_ascii(&mut toks)? as usize
                        } else {
                            read_scalar_bin(&mut f, ct, fmt == PlyFmt::BinLe)? as usize
                        };
                        if name == "vertex_indices" || name == "vertex_index" {
                            idx.clear();
                            for _ in 0..n {
                                let v = if fmt == PlyFmt::Ascii {
                                    read_scalar_ascii(&mut toks)?
                                } else {
                                    read_scalar_bin(&mut f, it, fmt == PlyFmt::BinLe)?
                                };
                                idx.push(v as u32);
                            }
                        } else {
                            for _ in 0..n {
                                if fmt == PlyFmt::Ascii {
                                    read_scalar_ascii(&mut toks)?;
                                } else {
                                    read_scalar_bin(&mut f, it, fmt == PlyFmt::BinLe)?;
                                };
                            }
                        }
                    }
                }
            }
            if el.name == "vertex" {
                vertices.push([x as f32, y as f32, z as f32]);
            } else if el.name == "face" {
                triangulate(&idx, &mut faces);
            }
        }
    }

    if vertices.is_empty() || faces.is_empty() {
        return Err(IoError::Parse("empty mesh".into()));
    }

    Ok(Mesh::from_raw(vertices, faces))
}

fn triangulate(indices: &[u32], faces: &mut Vec<[u32; 3]>) {
    if indices.len() < 3 { return; }
    for i in 1..(indices.len() - 1) {
        faces.push([indices[0], indices[i], indices[i + 1]]);
    }
}

// ===== OBJ =====
pub fn load_obj(path: &str) -> Result<Mesh, IoError> {
    let f = BufReader::new(File::open(path)?);
    let mut vertices: Vec<[f32; 3]> = Vec::new();
    let mut faces: Vec<[u32; 3]> = Vec::new();
    for line in f.lines() {
        let line = line?;
        let s = line.trim();
        if s.is_empty() || s.starts_with('#') { continue; }
        let mut it = s.split_whitespace();
        match it.next() {
            Some("v") => {
                let x: f32 = it.next().and_then(|t| t.parse().ok()).ok_or_else(|| IoError::Parse("bad v".into()))?;
                let y: f32 = it.next().and_then(|t| t.parse().ok()).ok_or_else(|| IoError::Parse("bad v".into()))?;
                let z: f32 = it.next().and_then(|t| t.parse().ok()).ok_or_else(|| IoError::Parse("bad v".into()))?;
                vertices.push([x, y, z]);
            }
            Some("f") => {
                let mut idx = Vec::new();
                for tok in it {
                    let v: i64 = tok.split('/').next().unwrap_or("0").parse().unwrap_or(0);
                    if v == 0 { continue; }
                    let resolved = if v > 0 { (v - 1) as i64 } else { vertices.len() as i64 + v };
                    if resolved < 0 { continue; }
                    idx.push(resolved as u32);
                }
                triangulate(&idx, &mut faces);
            }
            _ => {}
        }
    }
    if vertices.is_empty() || faces.is_empty() {
        return Err(IoError::Parse("empty mesh".into()));
    }
    Ok(Mesh::from_raw(vertices, faces))
}

// ===== Legacy VTK (ASCII) =====
pub fn load_vtk(path: &str) -> Result<Mesh, IoError> {
    let mut text = String::new();
    File::open(path)?.read_to_string(&mut text)?;
    let mut it = text.split_whitespace();

    while let Some(t) = it.next() {
        if t == "ASCII" { break; }
        if t == "BINARY" { return Err(IoError::Unsupported("binary VTK not supported".into())); }
    }

    let mut vertices: Vec<[f32; 3]> = Vec::new();
    let mut faces: Vec<[u32; 3]> = Vec::new();
    let mut cell_types: Vec<u32> = Vec::new();
    let mut cells_raw: Vec<u32> = Vec::new();

    while let Some(t) = it.next() {
        match t {
            "POINTS" => {
                let n: usize = it.next().ok_or_else(|| IoError::Parse("POINTS count".into()))?
                    .parse().map_err(|_| IoError::Parse("POINTS count parse".into()))?;
                let _ty = it.next();
                vertices.reserve(n);
                for _ in 0..n {
                    let x: f32 = it.next().ok_or_else(|| IoError::Parse("xyz".into()))?.parse().map_err(|_| IoError::Parse("xyz".into()))?;
                    let y: f32 = it.next().ok_or_else(|| IoError::Parse("xyz".into()))?.parse().map_err(|_| IoError::Parse("xyz".into()))?;
                    let z: f32 = it.next().ok_or_else(|| IoError::Parse("xyz".into()))?.parse().map_err(|_| IoError::Parse("xyz".into()))?;
                    vertices.push([x, y, z]);
                }
            }
            "POLYGONS" => {
                let nf: usize = it.next().ok_or_else(|| IoError::Parse("POLYGONS count".into()))?
                    .parse().map_err(|_| IoError::Parse("POLYGONS count parse".into()))?;
                let _size: usize = it.next().ok_or_else(|| IoError::Parse("POLYGONS size".into()))?
                    .parse().map_err(|_| IoError::Parse("POLYGONS size parse".into()))?;
                for _ in 0..nf {
                    let n: usize = it.next().ok_or_else(|| IoError::Parse("poly n".into()))?.parse().map_err(|_| IoError::Parse("poly n".into()))?;
                    let mut tmp = Vec::with_capacity(n);
                    for _ in 0..n {
                        let v: u32 = it.next().ok_or_else(|| IoError::Parse("poly idx".into()))?.parse().map_err(|_| IoError::Parse("poly idx".into()))?;
                        tmp.push(v);
                    }
                    triangulate(&tmp, &mut faces);
                }
            }
            "CELLS" => {
                let nf: usize = it.next().ok_or_else(|| IoError::Parse("CELLS count".into()))?
                    .parse().map_err(|_| IoError::Parse("CELLS count parse".into()))?;
                let _size: usize = it.next().ok_or_else(|| IoError::Parse("CELLS size".into()))?
                    .parse().map_err(|_| IoError::Parse("CELLS size parse".into()))?;
                for _ in 0..nf {
                    let n: usize = it.next().ok_or_else(|| IoError::Parse("cell n".into()))?.parse().map_err(|_| IoError::Parse("cell n".into()))?;
                    cells_raw.push(n as u32);
                    for _ in 0..n {
                        let v: u32 = it.next().ok_or_else(|| IoError::Parse("cell idx".into()))?.parse().map_err(|_| IoError::Parse("cell idx".into()))?;
                        cells_raw.push(v);
                    }
                }
            }
            "CELL_TYPES" => {
                let n: usize = it.next().ok_or_else(|| IoError::Parse("cell_types n".into()))?
                    .parse().map_err(|_| IoError::Parse("cell_types n".into()))?;
                for _ in 0..n {
                    let v: u32 = it.next().ok_or_else(|| IoError::Parse("ct".into()))?.parse().map_err(|_| IoError::Parse("ct".into()))?;
                    cell_types.push(v);
                }
            }
            _ => {}
        }
    }

    if !cells_raw.is_empty() {
        let mut idx = 0usize;
        let mut ci = 0usize;
        while idx < cells_raw.len() && ci < cell_types.len() {
            let n = cells_raw[idx] as usize;
            idx += 1;
            let conn = &cells_raw[idx..idx + n];
            idx += n;
            let ct = cell_types[ci]; ci += 1;
            if ct == 5 || ct == 7 || ct == 9 {
                let v: Vec<u32> = conn.to_vec();
                triangulate(&v, &mut faces);
            }
        }
    }

    if vertices.is_empty() || faces.is_empty() {
        return Err(IoError::Parse("empty mesh".into()));
    }
    Ok(Mesh::from_raw(vertices, faces))
}
