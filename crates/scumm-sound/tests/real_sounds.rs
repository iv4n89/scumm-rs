//! Tests sobre los recursos de sonido reales de Maniac Mansion V2.

mod common;

use common::*;
use scumm_sound::{Player, SoundResource, Timbre};

const RATE: u32 = 44_100;
/// Tope de seguridad para renderizar un sonido completo con `read_samples`.
const CAP: usize = 60 * RATE as usize;

/// Renderiza con `read_samples` hasta que termina (o hasta el tope).
fn render_full(res: &SoundResource, timbre: Timbre, rate: u32) -> Vec<i16> {
    let mut p = Player::with_timbre(res, rate, timbre);
    let mut out = Vec::new();
    let cap = (rate as usize).saturating_mul(180);
    while !p.is_finished() && out.len() < cap {
        let chunk = p.read_samples(4096);
        if chunk.is_empty() {
            break;
        }
        out.extend_from_slice(&chunk);
    }
    out
}

#[test]
fn all_real_sounds_parse() {
    let sounds = real_sounds();
    assert_eq!(sounds.len(), 59, "el índice debería dar 59 sonidos utilizables");
    for s in &sounds {
        let r = SoundResource::parse(&s.block)
            .unwrap_or_else(|| panic!("el sonido {} no se parsea", s.id));
        assert_eq!(r.len(), s.block.len(), "sonido {}: longitud", s.id);
        assert!(!r.is_empty());
        assert!(
            r.has_timbre(Timbre::Speaker) || r.has_timbre(Timbre::Pcjr),
            "sonido {}: sin ningún timbre",
            s.id
        );
        // La cabecera del recurso: los 22 bytes son fijos.
        assert_eq!(u16::from_le_bytes([s.block[0], s.block[1]]) as usize, s.block.len());
        // Los offsets de canal caen dentro del recurso.
        for t in [Timbre::Speaker, Timbre::Pcjr] {
            for off in r.channel_offsets(t) {
                assert!(
                    off == 0 || (off as usize) >= 22 && (off as usize) < r.len(),
                    "sonido {}: offset de canal {} fuera de rango",
                    s.id,
                    off
                );
            }
        }
        // `duration_ms` y `duration_ms_for` son coherentes con el timbre por defecto.
        assert_eq!(r.duration_ms(), r.duration_ms_for(Timbre::Speaker));
    }
}

#[test]
fn render_length_matches_duration() {
    for s in real_sounds() {
        let r = SoundResource::parse(&s.block).unwrap();
        for timbre in [Timbre::Speaker, Timbre::Pcjr] {
            if !r.has_timbre(timbre) || r.loops_forever_for(timbre) {
                continue;
            }
            let pcm = render_full(&r, timbre, RATE);
            let expected = r.duration_ms_for(timbre) as f64 * RATE as f64 / 1000.0;
            // El PCM es algo más largo que el script por la cola del filtro paso bajo.
            assert!(
                pcm.len() as f64 >= expected * 0.98 && pcm.len() as f64 <= expected * 1.05 + 4096.0,
                "sonido {} ({:?}): {} muestras, esperado ~{:.0}",
                s.id,
                timbre,
                pcm.len(),
                expected
            );
        }
    }
}

#[test]
fn signal_is_not_silence() {
    for s in real_sounds() {
        let r = SoundResource::parse(&s.block).unwrap();
        for timbre in [Timbre::Speaker, Timbre::Pcjr] {
            if !r.has_timbre(timbre) || r.active_channels(timbre) == 0 {
                continue;
            }
            let pcm = render_full(&r, timbre, RATE);
            let st = stats(&pcm);
            // Umbral bajo a propósito: hay pistas de PCjr muy suaves (la del
            // sonido 20 apenas llega a 217 de pico), pero ninguna es silencio.
            assert!(
                st.peak > 100,
                "sonido {} ({:?}): pico {} demasiado bajo (¿silencio?)",
                s.id,
                timbre,
                st.peak
            );
            assert!(st.rms > 10.0, "sonido {} ({:?}): rms {:.1}", s.id, timbre, st.rms);
        }
    }
}

#[test]
fn samples_stay_in_range_without_saturation() {
    for s in real_sounds() {
        let r = SoundResource::parse(&s.block).unwrap();
        for timbre in [Timbre::Speaker, Timbre::Pcjr] {
            if !r.has_timbre(timbre) {
                continue;
            }
            let pcm = render_full(&r, timbre, RATE);
            // i16 ya no puede desbordar, pero el generador satura a los rails:
            // si casi todas las muestras estuvieran saturadas, habría desbordamiento.
            let rails = pcm
                .iter()
                .filter(|&&v| v == i16::MAX || v == i16::MIN)
                .count();
            let frac = rails as f64 / pcm.len().max(1) as f64;
            assert!(
                frac < 0.01,
                "sonido {} ({:?}): {:.2}% de muestras saturadas",
                s.id,
                timbre,
                frac * 100.0
            );
        }
    }
}

#[test]
fn streaming_matches_render_all() {
    let s = real_sound(19);
    let r = SoundResource::parse(&s.block).unwrap();
    let mut a = Player::new(&r, RATE);
    let all = a.render_all();
    assert!(!all.is_empty());

    let mut b = Player::new(&r, RATE);
    let mut streamed = Vec::new();
    while !b.is_finished() && streamed.len() < CAP {
        let chunk = b.read_samples(777);
        if chunk.is_empty() {
            break;
        }
        streamed.extend_from_slice(&chunk);
    }
    assert_eq!(all, streamed, "leer a trozos debe dar el mismo PCM que render_all");
}

#[test]
fn finished_player_returns_empty() {
    let s = real_sound(6);
    let r = SoundResource::parse(&s.block).unwrap();
    let mut p = Player::new(&r, RATE);
    let pcm = p.render_all();
    assert!(!pcm.is_empty());
    assert!(p.is_finished());
    assert!(p.read_samples(1024).is_empty());
    assert!(p.read_samples(0).is_empty());
}

#[test]
fn stop_ends_a_looping_sound() {
    // El sonido 15 se queda en bucle infinito en la pista del altavoz.
    let s = real_sound(15);
    let r = SoundResource::parse(&s.block).unwrap();
    assert!(r.loops_forever_for(Timbre::Speaker));
    assert!(r.is_music());

    let mut p = Player::new(&r, RATE);
    let head = p.read_samples(4096);
    assert_eq!(head.len(), 4096);
    assert!(!p.is_finished());
    p.stop();
    // Queda la cola del filtro paso bajo y luego silencio.
    let tail = p.read_samples(1 << 20);
    assert!(tail.len() < 8192, "la cola tras stop() fue de {} muestras", tail.len());
    assert!(p.is_finished());
    assert!(p.read_samples(64).is_empty());
}

#[test]
fn pcjr_and_speaker_differ() {
    // El mismo recurso con los dos timbres no puede dar el mismo PCM.
    let s = real_sound(44);
    let r = SoundResource::parse(&s.block).unwrap();
    assert!(r.has_timbre(Timbre::Speaker));
    assert!(r.has_timbre(Timbre::Pcjr));
    let a = render_full(&r, Timbre::Speaker, RATE);
    let b = render_full(&r, Timbre::Pcjr, RATE);
    assert_ne!(a, b);
}

#[test]
fn parse_rejects_malformed_blocks() {
    assert!(SoundResource::parse(&[]).is_none());
    assert!(SoundResource::parse(&[0u8; 21]).is_none());
    // Longitud declarada mayor que el bloque.
    let mut bad = vec![0u8; 64];
    bad[0] = 0xFF;
    bad[1] = 0x00;
    assert!(SoundResource::parse(&bad).is_none());
    // Relleno 0xFFFF.
    let mut pad = vec![0u8; 64];
    pad[0] = 0xFF;
    pad[1] = 0xFF;
    assert!(SoundResource::parse(&pad).is_none());
    // Cabecera válida pero sin ningún canal.
    let mut none = vec![0u8; 64];
    none[0] = 64;
    none[1] = 0;
    assert!(SoundResource::parse(&none).is_none());
    // Offset de canal dentro de la cabecera.
    let mut inside = vec![0u8; 64];
    inside[0] = 64;
    inside[1] = 0;
    inside[6] = 10;
    assert!(SoundResource::parse(&inside).is_none());
    // Offset de canal fuera del recurso.
    let mut outside = vec![0u8; 64];
    outside[0] = 64;
    outside[1] = 0;
    outside[6] = 200;
    assert!(SoundResource::parse(&outside).is_none());
}

#[test]
fn music_and_effect_classification() {
    // El sonido 55 es la música larga (≈62 s, 4 canales); el 6 es un efecto corto.
    let music = SoundResource::parse(&real_sound(55).block).unwrap();
    assert!(music.is_music());
    assert!(!music.loops_forever_for(Timbre::Speaker));
    assert!(music.duration_ms() > 30_000);

    let effect = SoundResource::parse(&real_sound(6).block).unwrap();
    assert!(!effect.is_music());
    assert!(effect.duration_ms() < 1_000);
}

#[test]
fn sample_rate_does_not_change_duration() {
    let r = SoundResource::parse(&real_sound(50).block).unwrap();
    let d = r.duration_ms();
    for rate in [8_000u32, 22_050, 44_100, 48_000] {
        let mut p = Player::new(&r, rate);
        assert_eq!(p.sample_rate(), rate);
        let pcm = p.render_all();
        let secs = pcm.len() as f64 / rate as f64;
        assert!(
            (secs - d as f64 / 1000.0).abs() < 0.5,
            "a {} Hz: {:.2} s, esperado {:.2} s",
            rate,
            secs,
            d as f64 / 1000.0
        );
    }
}
