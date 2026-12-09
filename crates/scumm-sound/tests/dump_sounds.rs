//! Vuelca la tabla de sonidos reales del juego: parseo, duración, bucles y
//! canales activos. Es un test informativo (sus asserts son laxos) que sirve
//! para revisar el comportamiento del intérprete sobre los datos reales.

mod common;

use common::*;
use scumm_sound::{SoundResource, Timbre};

#[test]
fn dump_all_sounds() {
    let sounds = real_sounds();
    assert!(!sounds.is_empty(), "no se encontró ningún sonido real");

    println!(
        "{:>3} {:>5} {:>4} {:>3} | {:>6} {:>6} {:>4} {:>5} | {:>6} {:>6} {:>4} {:>5} | {:>5}",
        "id", "len", "prio", "rst", "spkT", "spkms", "loop", "chans", "pcjT", "pcjms", "loop", "chans", "music"
    );
    for s in &sounds {
        let r = SoundResource::parse(&s.block)
            .unwrap_or_else(|| panic!("el sonido {} no se parsea", s.id));
        println!(
            "{:>3} {:>5} {:>4} {:>3} | {:>6} {:>6} {:>4} {:>5} | {:>6} {:>6} {:>4} {:>5} | {:>5}",
            s.id,
            r.len(),
            r.priority(),
            r.is_restartable() as u8,
            r.duration_ms_for(Timbre::Speaker),
            r.duration_ms_for(Timbre::Speaker),
            r.loops_forever_for(Timbre::Speaker) as u8,
            format!("{:04b}", r.active_channels(Timbre::Speaker)),
            r.duration_ms_for(Timbre::Pcjr),
            r.duration_ms_for(Timbre::Pcjr),
            r.loops_forever_for(Timbre::Pcjr) as u8,
            format!("{:04b}", r.active_channels(Timbre::Pcjr)),
            r.is_music() as u8,
        );
        assert!(r.has_timbre(Timbre::Speaker) || r.has_timbre(Timbre::Pcjr));
    }
    println!("total sonidos reales: {}", sounds.len());
}
