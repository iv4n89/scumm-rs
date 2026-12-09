//! Renderiza sonidos reales a WAV y comprueba que la señal tiene estructura:
//! notas audibles, no ruido ni silencio.

mod common;

use common::*;
use scumm_sound::{Player, SoundResource, Timbre};

const RATE: u32 = 44_100;
/// Sub-trama con la que se muestrea la frecuencia de los canales.
const SUB: usize = 256;
/// Sub-tramas por trama de análisis (256 * 16 = 4096 muestras).
const SUBS_PER_FRAME: usize = 16;

/// Frecuencia fundamental esperada (Hz) de un canal, según el timbre.
fn fundamental_hz(freq: u16, timbre: Timbre) -> f64 {
    match timbre {
        Timbre::Speaker => 1_193_000.0 / freq.max(1) as f64,
        Timbre::Pcjr => 111_860.0 / ((freq >> 6).max(1)) as f64,
    }
}

/// Parciales esperados de una onda cuadrada (impares).
fn partials(f0: f64) -> Vec<f64> {
    vec![f0, 3.0 * f0, 5.0 * f0, 7.0 * f0]
}

fn near_any(hz: f64, candidates: &[f64], tol: f64) -> bool {
    candidates.iter().any(|c| (hz - c).abs() <= c * tol)
}

struct Report {
    file: String,
    samples: usize,
    secs: f64,
    peak: i32,
    rms: f64,
    /// Peor (más alta) planitud espectral de las tramas sonoras.
    flatness: f64,
    /// Peor (más baja) cresta espectral de las tramas sonoras.
    crest: f64,
    dominant: f64,
    /// Fracción de tramas sonoras cuyo pico dominante cae en un parcial
    /// esperado según las frecuencias de canal que dicta el intérprete.
    pitch_match: f64,
    frames: usize,
    /// Duración que anuncia el recurso para este timbre, en segundos.
    expected_secs: f64,
}

/// Renderiza un sonido real, escribe el WAV y lo vuelve a leer para analizarlo.
fn render_and_check(id: usize, timbre: Timbre, tag: &str) -> Report {
    let s = real_sound(id);
    let res = SoundResource::parse(&s.block).expect("parse");
    assert!(res.has_timbre(timbre), "sonido {id} sin pista {timbre:?}");

    let mut p = Player::with_timbre(&res, RATE, timbre);
    let path = out_dir().join(format!("sound_{id}_{tag}.wav"));
    let pcm = p.render_all();
    write_wav(&path, &pcm, RATE);

    // Se relee del disco: lo que se valida es el fichero entregado.
    let (disk, rate) = read_wav(&path);
    assert_eq!(rate, RATE);
    assert_eq!(disk.len(), pcm.len(), "el WAV no conserva el número de muestras");
    let st = stats(&disk);

    // Segunda pasada: se muestrea la frecuencia de los canales en cada
    // frontera de sub-trama y se compara con el pico dominante de la trama.
    let mut p2 = Player::with_timbre(&res, RATE, timbre);
    let mut frame: Vec<f64> = Vec::new();
    let mut cands: Vec<f64> = Vec::new();
    let mut subs = 0usize;
    let mut f_before = p2.channel_freqs();
    let mut matched = 0usize;
    let mut loud = 0usize;
    let mut worst_flat = 0.0f64;
    let mut worst_crest = f64::MAX;
    let mut sum_dom = 0.0f64;

    loop {
        let chunk = p2.read_samples(SUB);
        if chunk.is_empty() {
            break;
        }
        let f_after = p2.channel_freqs();
        for f in f_before.iter().chain(f_after.iter()) {
            cands.extend(partials(fundamental_hz(*f, timbre)));
        }
        f_before = f_after;
        frame.extend(chunk.iter().map(|&v| v as f64));
        subs += 1;

        let last = p2.is_finished();
        if subs == SUBS_PER_FRAME || (last && frame.len() >= 1024) {
            let fst = stats(
                &frame
                    .iter()
                    .map(|&v| v as i16)
                    .collect::<Vec<i16>>(),
            );
            if fst.rms >= 200.0 {
                loud += 1;
                let sp = analyse(&frame, RATE);
                worst_flat = worst_flat.max(sp.flatness);
                worst_crest = worst_crest.min(sp.crest);
                sum_dom += sp.dominant_hz;
                if near_any(sp.dominant_hz, &cands, 0.06) {
                    matched += 1;
                }
            }
            frame.clear();
            cands.clear();
            subs = 0;
        }
        if last {
            break;
        }
    }

    Report {
        file: path.display().to_string(),
        samples: disk.len(),
        secs: disk.len() as f64 / RATE as f64,
        peak: st.peak,
        rms: st.rms,
        flatness: worst_flat,
        crest: if worst_crest == f64::MAX { 0.0 } else { worst_crest },
        dominant: if loud > 0 { sum_dom / loud as f64 } else { 0.0 },
        pitch_match: if loud > 0 { matched as f64 / loud as f64 } else { 0.0 },
        frames: loud,
        expected_secs: res.duration_ms_for(timbre) as f64 / 1000.0,
    }
}

#[test]
fn wav_has_audible_notes() {
    let cases = [
        (55usize, Timbre::Speaker, "speaker"),
        (55, Timbre::Pcjr, "pcjr"),
        (50, Timbre::Speaker, "speaker"),
        (6, Timbre::Speaker, "speaker"),
    ];
    for (id, timbre, tag) in cases {
        let r = render_and_check(id, timbre, tag);
        println!(
            "{}
  muestras {} ({:.2} s)  pico {}  rms {:.1}
  planitud {:.4}  cresta {:.1}  dominante medio {:.1} Hz
  tramas sonoras {}  coincidencia de tono {:.1}%",
            r.file,
            r.samples,
            r.secs,
            r.peak,
            r.rms,
            r.flatness,
            r.crest,
            r.dominant,
            r.frames,
            r.pitch_match * 100.0
        );

        // La duración del WAV es la que anuncia el recurso.
        assert!(
            (r.secs - r.expected_secs).abs() < 0.5,
            "sonido {id} {timbre:?}: el WAV dura {:.2} s y el recurso dice {:.2} s",
            r.secs,
            r.expected_secs
        );
        // No es silencio.
        assert!(r.peak > 1000, "sonido {id} {timbre:?}: pico {}", r.peak);
        assert!(r.rms > 100.0, "sonido {id} {timbre:?}: rms {:.1}", r.rms);
        // No es ruido blanco: planitud baja y cresta alta.
        assert!(
            r.flatness < 0.35,
            "sonido {id} {timbre:?}: planitud espectral {:.4} (¿ruido?)",
            r.flatness
        );
        assert!(
            r.crest > 10.0,
            "sonido {id} {timbre:?}: cresta espectral {:.1} (¿ruido?)",
            r.crest
        );
        // Las notas son audibles y están en el rango del altavoz / PCjr.
        assert!(
            r.dominant > 20.0 && r.dominant < 12_000.0,
            "sonido {id} {timbre:?}: dominante medio {:.1} Hz",
            r.dominant
        );
        // El tono medido coincide con el que dicta el intérprete.
        assert!(
            r.pitch_match > 0.5,
            "sonido {id} {timbre:?}: solo {:.1}% de las tramas coinciden con el tono esperado",
            r.pitch_match * 100.0
        );
    }
}

