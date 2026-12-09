//! Panel de los chavales (no esta en el original): donde esta cada uno y
//! que lleva, para no tener que ir cambiando de chaval para mirarlo.
//!
//! `kids_report` devuelve texto que la pagina pinta: una linea por chaval
//! con campos separados por tabuladores:
//! `actor  nombre  sala  1-si-es-el-actual  objeto|objeto|...`.

use crate::engine::Engine;
use crate::vars;

/// Actores de los chavales (VAR_EGO toma estos valores).
const KIDS: std::ops::RangeInclusive<usize> = 1..=7;

/// Nombres de las salas que se conocen con seguridad; el resto se muestra
/// como "sala N".
fn room_name(room: i32) -> Option<&'static str> {
    Some(match room {
        1 => "delante de la casa",
        7 => "cocina",
        8 => "sotano",
        10 => "vestibulo",
        14 => "estudio de pintura",
        16 => "garaje",
        17 => "sala de musica",
        18 => "sala de juegos",
        20 => "cuarto del Tentaculo Verde",
        23 => "cuarto oscuro",
        27 => "planta come-personas",
        28 => "observatorio",
        36 => "despensa",
        37 => "comedor",
        44 => "calle",
        _ => return None,
    })
}

impl Engine {
    pub fn kids_report(&self) -> Vec<u8> {
        let ego = self.vars.read(vars::VAR_EGO);
        let mut out = Vec::new();
        for id in KIDS {
            let Some(a) = self.actors.get(id) else { continue };
            // Los chavales que no se eligieron no estan en ninguna sala.
            if a.room <= 0 {
                continue;
            }
            let name = self.convert_message_to_string(&self.get_obj_or_actor_name(id as i32));
            out.extend_from_slice(id.to_string().as_bytes());
            out.push(b'\t');
            out.extend_from_slice(&name);
            out.push(b'\t');
            match room_name(a.room) {
                Some(n) => out.extend_from_slice(n.as_bytes()),
                None => out.extend_from_slice(format!("sala {}", a.room).as_bytes()),
            }
            out.push(b'\t');
            out.push(if id as i32 == ego { b'1' } else { b'0' });
            out.push(b'\t');
            let mut first = true;
            for &obj in &self.objs.inventory {
                if obj <= 0 || self.objs.get_owner(obj) as usize != id {
                    continue;
                }
                if !first {
                    out.push(b'|');
                }
                first = false;
                let n = self.convert_message_to_string(&self.get_obj_or_actor_name(obj));
                out.extend(n.into_iter().filter(|&c| c != b'@'));
            }
            out.push(b'\n');
        }
        out
    }
}
