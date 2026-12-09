//! Tests contra los disfraces reales de Maniac Mansion V2.
//!
//! Los ficheros .LFL ya decodificados (XOR 0xFF quitado) se leen de
//! MANIAC_LFL_DIR, o por defecto de
//! /home/ibetanzos/Projects/maniac/decomp/lfl/decoded.
//!
//! Si el directorio no existe los tests se saltan con un aviso en lugar de
//! fallar, para que el crate siga siendo comprobable sin el juego.

use std::fs;
use std::path::{Path, PathBuf};

use scumm_costume::{
    default_actor_palette, ActorCostume, Costume, LimbState, Surface, TRANSPARENT,
};

const DEFAULT_DIR: &str = "/home/ibetanzos/Projects/maniac/decomp/lfl/decoded";

/// Paleta EGA de 16 colores (la misma que web/src/gfx.rs).
const EGA: [(u8, u8, u8); 16] = [
    (0x00, 0x00, 0x00),
    (0x00, 0x00, 0xAA),
    (0x00, 0xAA, 0x00),
    (0x00, 0xAA, 0xAA),
    (0xAA, 0x00, 0x00),
    (0xAA, 0x00, 0xAA),
    (0xAA, 0x55, 0x00),
    (0xAA, 0xAA, 0xAA),
    (0x55, 0x55, 0x55),
    (0x55, 0x55, 0xFF),
    (0x55, 0xFF, 0x55),
    (0x55, 0xFF, 0xFF),
    (0xFF, 0x55, 0x55),
    (0xFF, 0x55, 0xFF),
    (0xFF, 0xFF, 0x55),
    (0xFF, 0xFF, 0xFF),
];

fn data_dir() -> Option<PathBuf> {
    let dir = std::env::var("MANIAC_LFL_DIR").unwrap_or_else(|_| DEFAULT_DIR.to_string());
    let p = PathBuf::from(dir);
    if p.join("00.LFL").is_file() {
        Some(p)
    } else {
        eprintln!("AVISO: no encuentro {}; test saltado", p.display());
        None
    }
}

/// Tabla de disfraces del indice "enhanced": (numero de fichero, desplazamiento).
fn costume_table(dir: &Path) -> Vec<(u8, u16)> {
    let d = fs::read(dir.join("00.LFL")).expect("00.LFL");
    let num_global_objects = u16::from_le_bytes([d[2], d[3]]) as usize;
    let mut p = 4 + num_global_objects;
    let mut out = Vec::new();
    for kind in 0..4 {
        let num = d[p] as usize;
        p += 1;
        let rooms_at = p;
        p += num;
        let mut entries = Vec::with_capacity(num);
        for i in 0..num {
            let room = if kind == 0 { i as u8 } else { d[rooms_at + i] };
            let off = u16::from_le_bytes([d[p + i * 2], d[p + i * 2 + 1]]);
            entries.push((room, off));
        }
        p += num * 2;
        if kind == 1 {
            out = entries;
        }
    }
    out
}

/// Bloque de recurso (incluye la palabra de longitud).
fn resource(dir: &Path, file: u8, offset: u16) -> Option<Vec<u8>> {
    if offset == 0xFFFF || file == 255 {
        return None;
    }
    let d = fs::read(dir.join(format!("{:02}.LFL", file))).ok()?;
    let at = offset as usize;
    let len = u16::from_le_bytes([*d.get(at)?, *d.get(at + 1)?]) as usize;
    if len < 2 || at + len > d.len() {
        return None;
    }
    Some(d[at..at + len].to_vec())
}

/// Todos los disfraces que existen en el indice, con su id.
fn load_costumes(dir: &Path) -> Vec<(usize, Costume)> {
    costume_table(dir)
        .iter()
        .enumerate()
        .filter_map(|(id, &(file, off))| {
            let blk = resource(dir, file, off)?;
            Some((id, Costume::parse(&blk).unwrap_or_else(|| panic!("disfraz {id} no parsea"))))
        })
        .collect()
}

/// Vuelca una superficie a PNG RGB, escalando por 'scale'.
/// Los pixeles TRANSPARENT se pintan de negro.
fn write_png(path: &Path, s: &Surface, scale: u32) {
    let w = s.w as u32;
    let h = s.h as u32;
    let mut rgb = vec![0u8; (w * scale) as usize * (h * scale) as usize * 3];
    let stride = (w * scale) as usize * 3;
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let v = s.get(x, y);
            let (r, g, b) = if v == TRANSPARENT { (0, 0, 0) } else { EGA[(v & 0x0F) as usize] };
            for dy in 0..scale as usize {
                for dx in 0..scale as usize {
                    let at = (y as usize * scale as usize + dy) * stride
                        + (x as usize * scale as usize + dx) * 3;
                    rgb[at] = r;
                    rgb[at + 1] = g;
                    rgb[at + 2] = b;
                }
            }
        }
    }
    let png = scumm_costume::png::encode_rgb8(w * scale, h * scale, &rgb);
    fs::write(path, png).unwrap_or_else(|e| panic!("no puedo escribir {}: {e}", path.display()));
}

fn out_dir() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("out");
    fs::create_dir_all(&dir).expect("crear out/");
    dir
}

#[test]
fn todos_los_disfraces_parsean() {
    let Some(dir) = data_dir() else { return };
    let table = costume_table(&dir);
    let costumes = load_costumes(&dir);

    // En Maniac Mansion V2 hay 24 disfraces (ids 1..=24); el 0 y 25.. no
    // existen.
    assert_eq!(costumes.len(), 24, "esperaba 24 disfraces");
    assert_eq!(costumes[0].0, 1);

    for (id, c) in &costumes {
        println!(
            "disfraz {id:2}: numAnim={:2} animaciones={:2} formato=0x{:02X} mirror={} color={}",
            c.num_anim(),
            c.num_animations(),
            c.format(),
            c.mirror(),
            c.color_index()
        );
        assert!(c.num_animations() >= 1);
        assert!(c.format() == 0x58 || c.format() == 0x59);
        // El desplazamiento de animCmds debe caer dentro del recurso.
        assert!(c.anim_cmd(0).is_some(), "disfraz {id}: animCmds fuera de rango");
    }

    // El id 0 del indice marca un recurso inexistente.
    assert!(resource(&dir, table[0].0, table[0].1).is_none());
}

#[test]
fn dibujar_frames_reales_da_pixeles_razonables() {
    let Some(dir) = data_dir() else { return };
    for (id, c) in load_costumes(&dir) {
        let remap = c.remap(&default_actor_palette());
        let mut best = 0u32;
        let mut best_anim = usize::MAX;
        for anim in 0..c.num_animations() {
            let mut s = Surface::new(320, 200);
            if let Some(out) = c.draw_frame(&mut s, anim, 0, 160, 150, 270, &remap) {
                if out.pixels > best {
                    best = out.pixels;
                    best_anim = anim;
                }
            }
        }
        println!("disfraz {id:2}: mejor animacion {best_anim:2} con {best} pixeles");
        assert!(
            best >= 100,
            "disfraz {id}: ninguna animacion dibuja al menos 100 pixeles (mejor: {best})"
        );
        assert!(best <= 320 * 200, "disfraz {id}: demasiado grande ({best})");
    }
}

#[test]
fn cabeza_y_cuerpo_se_componen() {
    let Some(dir) = data_dir() else { return };
    let costumes = load_costumes(&dir);
    let (_, c) = costumes.iter().find(|(id, _)| *id == 3).expect("disfraz 3");
    let remap = c.remap(&default_actor_palette());

    // Solo el cuerpo (animacion 0 = chore 0, direccion izquierda).
    let mut solo_cuerpo = Surface::new(320, 200);
    let cuerpo = c.draw_frame(&mut solo_cuerpo, 0, 0, 160, 150, 270, &remap).expect("cuerpo");

    // Cabeza (animacion 8) + cuerpo (animacion 0), como hace el juego.
    let mut st = ActorCostume::new();
    st.start_anim(c, 8);
    st.start_anim(c, 0);
    let mut completo = Surface::new(320, 200);
    let todo = st.draw(c, &mut completo, 160, 150, 270, &remap).expect("completo");

    println!(
        "cuerpo: {} px, caja {:?}; completo: {} px, caja {:?}",
        cuerpo.pixels, cuerpo.bounds, todo.pixels, todo.bounds
    );
    assert!(todo.pixels > cuerpo.pixels, "la cabeza no aporta pixeles");
    // La cabeza esta por encima del cuerpo.
    assert!(todo.bounds.top < cuerpo.bounds.top);
    // La extremidad 3 (cabeza) sigue activa tras decodificar el cuerpo.
    assert!(st.limb(3).is_some());
}

#[test]
fn espejado_izquierda_derecha() {
    let Some(dir) = data_dir() else { return };
    let costumes = load_costumes(&dir);
    let (_, c) = costumes.iter().find(|(id, _)| *id == 3).expect("disfraz 3");
    let remap = c.remap(&default_actor_palette());

    // Las animaciones 8 (izquierda) y 9 (derecha) comparten tabla de datos,
    // asi que el dibujado debe ser el espejo exacto respecto a la x del actor.
    let x = 160;
    let mut izq = Surface::new(320, 200);
    let mut der = Surface::new(320, 200);
    let a = c.draw_frame(&mut izq, 8, 0, x, 150, 270, &remap).expect("izquierda");
    let b = c.draw_frame(&mut der, 9, 0, x, 150, 90, &remap).expect("derecha");

    assert_eq!(a.pixels, b.pixels, "mismo numero de pixeles");
    assert!(a.pixels > 0);

    let mut comprobados = 0u32;
    for y in 0..200 {
        for px in 0..320 {
            let va = izq.get(px, y);
            if va == TRANSPARENT {
                continue;
            }
            let espejo = 2 * x - px;
            assert_eq!(
                der.get(espejo, y),
                va,
                "pixel ({px},{y}) no tiene espejo en ({espejo},{y})"
            );
            comprobados += 1;
        }
    }
    assert_eq!(comprobados, a.pixels);
}

#[test]
fn avance_de_animacion_cambia_el_frame() {
    let Some(dir) = data_dir() else { return };
    let costumes = load_costumes(&dir);
    let (_, c) = costumes.iter().find(|(id, _)| *id == 3).expect("disfraz 3");
    let remap = c.remap(&default_actor_palette());

    // La animacion 0 del disfraz 3 tiene extremidades con rangos de 4 y 2
    // pasos, asi que el ciclo dura 4 frames.
    assert_eq!(c.anim_frame_count(0), 4);
    let a0 = c.animation(0).unwrap();
    let rangos: Vec<_> = a0.active_limbs().collect();
    println!("animacion 0: mask 0x{:04X}, rangos {:?}", a0.mask, rangos);
    assert!(rangos.iter().all(|(_, r)| matches!(r, scumm_costume::LimbRange { .. })));
    assert!(a0
        .limbs
        .iter()
        .any(|l| matches!(l, LimbState::Untouched)));

    let mut st = ActorCostume::new();
    st.start_anim(c, 0);
    let mut vistos = Vec::new();
    for _ in 0..4 {
        let mut s = Surface::new(320, 200);
        let out = st.draw(c, &mut s, 160, 150, 270, &remap).unwrap();
        vistos.push(out.pixels);
        st.advance(c);
    }
    println!("pixeles por frame: {vistos:?}");
    // Los frames 0 y 1 (andando) no son iguales entre si.
    assert_ne!(vistos[0], vistos[1], "la animacion no avanza");
}

#[test]
fn vuelca_pngs() {
    let Some(dir) = data_dir() else { return };
    let out = out_dir();
    let costumes = load_costumes(&dir);
    let by_id = |id: usize| -> &Costume {
        &costumes.iter().find(|(i, _)| *i == id).expect("disfraz").1
    };

    // 1) Personaje completo (cabeza + cuerpo) mirando a izquierda y a derecha.
    for (nombre, anim_cabeza, anim_cuerpo, facing) in [
        ("personaje3_izquierda.png", 8usize, 0usize, 270i32),
        ("personaje3_derecha.png", 9, 1, 90),
    ] {
        let c = by_id(3);
        let remap = c.remap(&default_actor_palette());
        let mut st = ActorCostume::new();
        st.start_anim(c, anim_cabeza);
        st.start_anim(c, anim_cuerpo);
        let mut s = Surface::new(320, 200);
        let o = st.draw(c, &mut s, 160, 150, facing, &remap).expect("dibuja");
        println!("{nombre}: {} pixeles, caja {:?}", o.pixels, o.bounds);
        write_png(&out.join(nombre), &s, 3);
    }

    // 2) Wendy (disfraz 23), que ya trae la cabeza en la animacion 0.
    {
        let c = by_id(23);
        let remap = c.remap(&default_actor_palette());
        let mut s = Surface::new(320, 200);
        let o = c.draw_frame(&mut s, 0, 0, 160, 150, 270, &remap).expect("dibuja");
        println!("wendy.png: {} pixeles, caja {:?}", o.pixels, o.bounds);
        write_png(&out.join("wendy.png"), &s, 3);
    }

    // 3) Tienda de contacto: los 24 disfraces, animacion 0, 8 por fila.
    {
        let mut hoja = Surface::new(320, 200);
        for (id, c) in &costumes {
            let remap = c.remap(&default_actor_palette());
            let col = (*id - 1) % 8;
            let row = (*id - 1) / 8;
            let mut st = ActorCostume::new();
            // Cabeza primero (si existe) y luego el cuerpo, como el juego.
            st.start_anim(c, 8);
            st.start_anim(c, 0);
            let x = col as i32 * 40 + 24;
            let y = row as i32 * 66 + 64;
            st.draw(c, &mut hoja, x, y, 270, &remap);
        }
        write_png(&out.join("todos.png"), &hoja, 3);
        println!("todos.png: {} pixeles opacos", hoja.opaque_pixels());
        assert!(hoja.opaque_pixels() > 5000);
    }
}
