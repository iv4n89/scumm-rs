//! Decodificacion de los ficheros .LFL de Maniac Mansion V2 (SCUMM v2, DOS).
//!
//! Formato, verificado sobre los 54 ficheros de gamedata/:
//!
//! * Todo el contenido va XOR 0xFF byte a byte.
//! * Cada NN.LFL (01..53) es una concatenacion de recursos
//!   [u16 LE longitud][longitud-2 bytes de datos]. La longitud INCLUYE los
//!   2 bytes del campo; un valor 0xFFFF es relleno y solo consume el campo.
//!   El recorrido encaja exactamente hasta EOF en los 53 ficheros.
//! * 00.LFL es el indice "enhanced" de SCUMM v2 (magic 0x0100):
//!
//!     u16 magic = 0x0100
//!     u16 numGlobalObjects
//!     numGlobalObjects bytes   flags de objeto (nibble alto = estado,
//!                                             nibble bajo = propietario)
//!     u8  numRooms    + numRooms    bytes + numRooms    x u16 offset
//!     u8  numCostumes + numCostumes bytes + numCostumes x u16 offset
//!     u8  numScripts  + numScripts  bytes + numScripts  x u16 offset
//!     u8  numSounds   + numSounds   bytes + numSounds   x u16 offset
//!
//! En la tabla de salas el numero de sala es implicito (el indice), por lo que
//! sus numRooms bytes se ignoran. Un offset 0xFFFF marca un recurso
//! inexistente; sala == 0 significa "en la sala actual".
//!
//! Referencia: ScummVM engines/scumm/resource_v2.cpp (readEnhancedIndexFile)
//! y engines/scumm/resource_v3.cpp (readResTypeList).

pub const ENC: u8 = 0xFF;
pub const MAGIC_ENHANCED: u16 = 0x0100;
/// Offset que marca un recurso inexistente en el indice.
pub const RES_INVALID: u16 = 0xFFFF;

#[derive(Debug, Default, Clone)]
pub struct Index {
    pub num_global_objects: usize,
    pub object_flags: Vec<u8>,
    /// (sala, desplazamiento). En la tabla de salas, sala == indice.
    pub rooms: Vec<(u8, u16)>,
    pub costumes: Vec<(u8, u16)>,
    pub scripts: Vec<(u8, u16)>,
    pub sounds: Vec<(u8, u16)>,
}

impl Index {
    /// Estado de un objeto global (nibble alto del byte de flags).
    pub fn object_state(&self, id: usize) -> Option<u8> {
        self.object_flags.get(id).map(|b| b >> 4)
    }
    /// Propietario de un objeto global (nibble bajo); 0x0F = sin propietario.
    pub fn object_owner(&self, id: usize) -> Option<u8> {
        self.object_flags.get(id).map(|b| b & 0x0F)
    }
}

#[derive(Debug)]
pub enum LflError {
    TooShort,
    BadMagic(u16),
    Truncated(&'static str),
    /// La cadena de recursos se rompe: len en at no cabe en size.
    Chain { at: usize, len: usize, size: usize },
    /// El indice no acaba exactamente en EOF (leidos read, tamano size).
    IndexNotAtEof { read: usize, size: usize },
}

fn u16le(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

/// Quita el cifrado (XOR 0xFF) de un fichero .LFL.
pub fn decode(raw: &[u8]) -> Vec<u8> {
    raw.iter().map(|b| b ^ ENC).collect()
}

/// Parsea 00.LFL (indice "enhanced").
pub fn parse_index(d: &[u8]) -> Result<Index, LflError> {
    if d.len() < 4 {
        return Err(LflError::TooShort);
    }
    let magic = u16le(d, 0);
    if magic != MAGIC_ENHANCED {
        return Err(LflError::BadMagic(magic));
    }

    let num_global_objects = u16le(d, 2) as usize;
    let mut p = 4usize;
    if p + num_global_objects > d.len() {
        return Err(LflError::Truncated("flags de objeto"));
    }
    let object_flags = d[p..p + num_global_objects].to_vec();
    p += num_global_objects;

    let mut idx = Index { num_global_objects, object_flags, ..Default::default() };

    for kind in 0..4 {
        if p >= d.len() {
            return Err(LflError::Truncated("contador de tabla"));
        }
        let num = d[p] as usize;
        p += 1;
        let rooms_at = p;
        if rooms_at + num > d.len() {
            return Err(LflError::Truncated("numeros de sala"));
        }
        p += num;
        if p + num * 2 > d.len() {
            return Err(LflError::Truncated("desplazamientos"));
        }
        let mut entries = Vec::with_capacity(num);
        for i in 0..num {
            let room = if kind == 0 { i as u8 } else { d[rooms_at + i] };
            entries.push((room, u16le(d, p + i * 2)));
        }
        p += num * 2;
        match kind {
            0 => idx.rooms = entries,
            1 => idx.costumes = entries,
            2 => idx.scripts = entries,
            _ => idx.sounds = entries,
        }
    }

    if p != d.len() {
        return Err(LflError::IndexNotAtEof { read: p, size: d.len() });
    }
    Ok(idx)
}

/// Desplazamientos de inicio de cada recurso de un fichero de sala.
/// Devuelve la lista en orden; el recorrido debe acabar exactamente en EOF.
pub fn resource_starts(d: &[u8]) -> Result<Vec<usize>, LflError> {
    let size = d.len();
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < size {
        if pos + 2 > size {
            return Err(LflError::Chain { at: pos, len: 0, size });
        }
        let len = u16le(d, pos) as usize;
        let start = pos;
        pos += 2;
        if len == RES_INVALID as usize {
            continue; // relleno
        }
        if len < 2 || pos + (len - 2) > size {
            return Err(LflError::Chain { at: start, len, size });
        }
        out.push(start);
        pos += len - 2;
    }
    Ok(out)
}

/// Estado de todos los ficheros cargados.
#[derive(Default)]
pub struct Game {
    /// Contenido ya decodificado, indexado por numero de fichero.
    pub files: Vec<Vec<u8>>,
    /// Desplazamientos de recurso por fichero.
    pub starts: Vec<Vec<usize>>,
    pub index: Option<Index>,
}

impl Game {
    pub fn new() -> Self {
        Game { files: Vec::new(), starts: Vec::new(), index: None }
    }

    /// Registra un fichero ya decodificado (0 = indice, 1..53 = salas).
    pub fn set_file(&mut self, num: usize, decoded: Vec<u8>) {
        if self.files.len() <= num {
            self.files.resize(num + 1, Vec::new());
            self.starts.resize(num + 1, Vec::new());
        }
        self.files[num] = decoded;
    }

    /// Parsea el indice y las cadenas de recursos de todas las salas.
    pub fn build(&mut self) -> Result<(), LflError> {
        let index = parse_index(&self.files[0])?;
        self.index = Some(index);
        for num in 1..self.files.len() {
            let starts = resource_starts(&self.files[num])?;
            self.starts[num] = starts;
        }
        Ok(())
    }

    /// Bloque de recurso (incluye la palabra de longitud) de una sala.
    pub fn resource(&self, room: usize, offset: usize) -> Option<&[u8]> {
        let d = self.files.get(room)?;
        if !self.starts.get(room)?.contains(&offset) {
            return None;
        }
        let len = u16le(d, offset) as usize;
        if offset + len > d.len() {
            return None;
        }
        Some(&d[offset..offset + len])
    }

    /// Recurso de una tabla del indice (kind: 0 sala, 1 disfraz, 2 guion, 3 sonido).
    pub fn indexed(&self, kind: usize, id: usize) -> Option<&[u8]> {
        let index = self.index.as_ref()?;
        let table = match kind {
            0 => &index.rooms,
            1 => &index.costumes,
            2 => &index.scripts,
            _ => &index.sounds,
        };
        let &(room, offset) = table.get(id)?;
        if offset == RES_INVALID || room == 0 {
            return None;
        }
        self.resource(room as usize, offset as usize)
    }
}
