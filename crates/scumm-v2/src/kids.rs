//! Panel de personajes (no esta en el original): donde esta cada uno y
//! que lleva, para no tener que ir cambiando de personaje para mirarlo.
//! Los personajes y los nombres de sala salen del perfil del juego.
//!
//! `kids_report` devuelve texto que la pagina pinta: una linea por personaje
//! con campos separados por tabuladores:
//! `actor  nombre  sala  1-si-es-el-actual  objeto|objeto|...`.

use crate::engine::Engine;
use crate::vars;

impl Engine {
    pub fn kids_report(&self) -> Vec<u8> {
        let ego = self.vars.read(vars::VAR_EGO);
        let mut out = Vec::new();
        for &id in self.profile.party {
            let id = id as usize;
            let Some(a) = self.actors.get(id) else { continue };
            // Los personajes que no se eligieron no estan en ninguna sala.
            if a.room <= 0 {
                continue;
            }
            let name = self.convert_message_to_string(&self.get_obj_or_actor_name(id as i32));
            out.extend_from_slice(id.to_string().as_bytes());
            out.push(b'\t');
            out.extend_from_slice(&name);
            out.push(b'\t');
            match (self.profile.room_name)(a.room) {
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
