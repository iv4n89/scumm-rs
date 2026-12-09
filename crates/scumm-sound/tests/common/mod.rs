//! Utilidades compartidas por los tests de integración: carga del índice
//! 00.LFL y de los LFL de Maniac Mansion V2, escritura/lectura de WAV y
//! análisis espectral (FFT radix-2 propia, sin dependencias).

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

/// Datos del juego ya decodificados (sin XOR).
/// Directorio de los .LFL decodificados (SCUMM_LFL_DIR, ver tools/lfl_decode.py).
pub fn data_dir() -> PathBuf {
    std::env::var("SCUMM_LFL_DIR")
        .map(PathBuf::from)
        .expect("define SCUMM_LFL_DIR con los .LFL decodificados (tools/lfl_decode.py)")
}

/// Directorio de salida de los WAV, dentro del propio crate.
pub fn out_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("out")
}

pub fn lfl_path(n: u8) -> PathBuf {
    data_dir().join(format!("{n:02}.LFL"))
}

pub fn read_lfl(n: u8) -> Vec<u8> {
    fs::read(lfl_path(n)).unwrap_or_else(|e| panic!("no se pudo leer {}: {e}", lfl_path(n).display()))
}

/// Entrada de la tabla de sonidos del índice: (id, fichero, offset).
pub fn sound_table() -> Vec<(usize, u8, u16)> {
    let d = read_lfl(0);
    assert_eq!(
        u16::from_le_bytes([d[0], d[1]]),
        0x0100,
        "00.LFL debería ser un índice v2 enhanced (magic 0x0100)"
    );
    let num_global = u16::from_le_bytes([d[2], d[3]]) as usize;
    let mut p = 4 + num_global;
    let mut tables: Vec<(Vec<u8>, Vec<u16>)> = Vec::new();
    for _ in 0..4 {
        let cnt = d[p] as usize;
        p += 1;
        let files = d[p..p + cnt].to_vec();
        p += cnt;
        let mut offs = Vec::with_capacity(cnt);
        for i in 0..cnt {
            offs.push(u16::from_le_bytes([d[p + 2 * i], d[p + 2 * i + 1]]));
        }
        p += 2 * cnt;
        tables.push((files, offs));
    }
    // rooms, costumes, scripts, sounds -> la cuarta es la de sonidos
    let (files, offs) = tables.pop().expect("tabla de sonidos");
    (0..files.len()).map(|i| (i, files[i], offs[i])).collect()
}

/// Offsets de los recursos de un LFL: concatenación de [u16 LE longitud][cuerpo].
pub fn chain_offsets(data: &[u8]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + 2 <= data.len() {
        let len = u16::from_le_bytes([data[i], data[i + 1]]) as usize;
        if len == 0xFFFF || len < 2 || i + len > data.len() {
            break;
        }
        out.push(i);
        i += len;
    }
    out
}

/// Recurso de sonido real: id, fichero, offset y bloque completo
/// (incluyendo la palabra de longitud).
#[derive(Clone, Debug)]
pub struct RealSound {
    pub id: usize,
    pub file: u8,
    pub offset: u16,
    pub block: Vec<u8>,
}

/// Carga todos los recursos de sonido del índice que caen en un límite de
/// recurso de su LFL. El índice de Maniac Mansion V2 tiene entradas colgantes
/// (ids 0, 1, 2, 47, 48, 49 y 53) que apuntan en mitad de otros recursos o
/// fuera del fichero; ScummVM no puede cargarlas, así que aquí se descartan.
pub fn real_sounds() -> Vec<RealSound> {
    let mut cache: std::collections::HashMap<u8, Vec<u8>> = std::collections::HashMap::new();
    let mut out = Vec::new();
    for (id, file, offset) in sound_table() {
        if offset == 0xFFFF {
            continue;
        }
        let data = cache.entry(file).or_insert_with(|| read_lfl(file));
        let off = offset as usize;
        if !chain_offsets(data).contains(&off) {
            continue;
        }
        let len = u16::from_le_bytes([data[off], data[off + 1]]) as usize;
        out.push(RealSound {
            id,
            file,
            offset,
            block: data[off..off + len].to_vec(),
        });
    }
    out
}

/// Busca un recurso real por id.
pub fn real_sound(id: usize) -> RealSound {
    real_sounds()
        .into_iter()
        .find(|s| s.id == id)
        .unwrap_or_else(|| panic!("no hay recurso de sonido real con id {id}"))
}

// ---------------------------------------------------------------------------
// WAV
// ---------------------------------------------------------------------------

/// Escribe un WAV PCM mono de 16 bits.
pub fn write_wav(path: &Path, samples: &[i16], rate: u32) {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).expect("no se pudo crear el directorio de salida");
    }
    let data_len = (samples.len() * 2) as u32;
    let mut b: Vec<u8> = Vec::with_capacity(44 + samples.len() * 2);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVE");
    b.extend_from_slice(b"fmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes()); // PCM
    b.extend_from_slice(&1u16.to_le_bytes()); // mono
    b.extend_from_slice(&rate.to_le_bytes());
    b.extend_from_slice(&(rate * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        b.extend_from_slice(&s.to_le_bytes());
    }
    fs::write(path, &b).unwrap_or_else(|e| panic!("no se pudo escribir {}: {e}", path.display()));
}

/// Lee un WAV PCM mono de 16 bits escrito por `write_wav`.
pub fn read_wav(path: &Path) -> (Vec<i16>, u32) {
    let b = fs::read(path).unwrap_or_else(|e| panic!("no se pudo leer {}: {e}", path.display()));
    assert_eq!(&b[0..4], b"RIFF");
    assert_eq!(&b[8..12], b"WAVE");
    assert_eq!(&b[12..16], b"fmt ");
    let channels = u16::from_le_bytes([b[22], b[23]]);
    let bits = u16::from_le_bytes([b[34], b[35]]);
    assert_eq!(channels, 1, "el WAV debe ser mono");
    assert_eq!(bits, 16, "el WAV debe ser de 16 bits");
    let rate = u32::from_le_bytes([b[24], b[25], b[26], b[27]]);
    assert_eq!(&b[36..40], b"data");
    let len = u32::from_le_bytes([b[40], b[41], b[42], b[43]]) as usize;
    let body = &b[44..44 + len];
    let samples = body
        .chunks_exact(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]]))
        .collect();
    (samples, rate)
}

// ---------------------------------------------------------------------------
// Análisis
// ---------------------------------------------------------------------------

pub struct Stats {
    pub n: usize,
    pub peak: i32,
    pub rms: f64,
    /// Muestras consecutivas exactamente a cero al principio.
    pub lead_silence: usize,
}

/// Pico, RMS y silencio inicial de una señal.
pub fn stats(samples: &[i16]) -> Stats {
    let mut peak = 0i32;
    let mut acc = 0f64;
    for &s in samples {
        let a = (s as i32).abs();
        if a > peak {
            peak = a;
        }
        acc += (s as f64) * (s as f64);
    }
    let rms = if samples.is_empty() {
        0.0
    } else {
        (acc / samples.len() as f64).sqrt()
    };
    let lead_silence = samples.iter().take_while(|&&s| s == 0).count();
    Stats {
        n: samples.len(),
        peak,
        rms,
        lead_silence,
    }
}

/// FFT radix-2 (Cooley-Tukey) en sitio. `re` e `im` deben tener longitud
/// potencia de 2. Devuelve la magnitud de cada bin (mitad del espectro).
pub fn fft_magnitude(re: &mut [f64], im: &mut [f64]) -> Vec<f64> {
    let n = re.len();
    assert!(n.is_power_of_two(), "la FFT necesita potencia de 2");
    assert_eq!(re.len(), im.len());

    // bit reversal
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let mut len = 2usize;
    while len <= n {
        let ang = -2.0 * std::f64::consts::PI / len as f64;
        let wr = ang.cos();
        let wi = ang.sin();
        let mut k = 0usize;
        while k < n {
            let (mut cr, mut ci) = (1.0f64, 0.0f64);
            for i in 0..len / 2 {
                let ur = re[k + i];
                let ui = im[k + i];
                let vr = re[k + i + len / 2] * cr - im[k + i + len / 2] * ci;
                let vi = re[k + i + len / 2] * ci + im[k + i + len / 2] * cr;
                re[k + i] = ur + vr;
                im[k + i] = ui + vi;
                re[k + i + len / 2] = ur - vr;
                im[k + i + len / 2] = ui - vi;
                let ncr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = ncr;
            }
            k += len;
        }
        len <<= 1;
    }

    (0..n / 2)
        .map(|i| (re[i] * re[i] + im[i] * im[i]).sqrt())
        .collect()
}

/// Espectro de potencia de un trozo de señal, con ventana de Hann y
/// zero-padding a la siguiente potencia de 2.
pub fn power_spectrum(frame: &[f64]) -> (Vec<f64>, f64) {
    let n = frame.len().next_power_of_two().max(2);
    let mut re = vec![0f64; n];
    let mut im = vec![0f64; n];
    for (i, &v) in frame.iter().enumerate() {
        let w = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / frame.len() as f64).cos();
        re[i] = v * w;
    }
    let mag = fft_magnitude(&mut re, &mut im);
    let bin_hz = 1.0; // se rellena fuera; el llamante usa n y rate
    let _ = bin_hz;
    (mag, n as f64)
}

/// Resultado del análisis espectral de un trozo de señal.
pub struct Spec {
    /// Frecuencia del bin más energético (Hz).
    pub dominant_hz: f64,
    /// Planitud espectral: media geométrica / media aritmética de la potencia.
    /// ~1 en ruido blanco, muy baja en tonos puros.
    pub flatness: f64,
    /// Fracción de la energía (sin DC) que acumulan los 5 picos más fuertes.
    pub top5_fraction: f64,
    /// Razón pico / media de la potencia (sin DC).
    pub crest: f64,
}

/// Analiza un trozo de señal con `rate` Hz de muestreo.
pub fn analyse(frame: &[f64], rate: u32) -> Spec {
    let (mag, n) = power_spectrum(frame);
    let n = n as usize;
    // Descartamos DC y el primer bin para no contar el offset del filtro.
    let body: Vec<f64> = mag[2..].iter().map(|m| m * m).collect();
    let total: f64 = body.iter().sum::<f64>().max(f64::MIN_POSITIVE);

    let mut idx: Vec<usize> = (0..body.len()).collect();
    idx.sort_by(|&a, &b| body[b].partial_cmp(&body[a]).unwrap());
    let top5: f64 = idx.iter().take(5).map(|&i| body[i]).sum();

    let mut sorted: Vec<f64> = body.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let k = sorted.len();
    let log_mean = sorted.iter().map(|v| v.max(1e-30).ln()).sum::<f64>() / k as f64;
    let arith_mean = total / k as f64;
    let flatness = (log_mean.exp() / arith_mean).min(1.0);

    let best = idx[0];
    let bin_hz = rate as f64 / n as f64;
    // Interpolación parabólica del pico para afinar la frecuencia.
    let peak_bin = best + 2;
    let delta = if peak_bin > 0 && peak_bin + 1 < mag.len() {
        let (l, c, r) = (mag[peak_bin - 1], mag[peak_bin], mag[peak_bin + 1]);
        let den = l - 2.0 * c + r;
        if den.abs() > f64::EPSILON {
            0.5 * (l - r) / den
        } else {
            0.0
        }
    } else {
        0.0
    };
    Spec {
        dominant_hz: (peak_bin as f64 + delta) * bin_hz,
        flatness,
        top5_fraction: top5 / total,
        crest: body[best] / arith_mean,
    }
}
