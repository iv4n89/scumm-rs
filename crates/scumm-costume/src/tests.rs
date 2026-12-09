//! Tests unitarios sin datos del juego.

use super::*;

/// Disfraz sintetico minimo: 1 animacion, 1 extremidad, 1 celda de 2x2.
///
/// Disposicion: cabecera 0x00..0x29, dataOffsets[0] en 0x29, tabla de la
/// animacion en 0x2B, animCmds en 0x2F, tabla de frames de la extremidad 0 en
/// 0x30 y celda en 0x32.
fn mini_costume() -> Vec<u8> {
    let mut b = vec![0u8; 0x2B];
    b[4] = 0; // numAnim = 0 -> 1 animacion
    b[5] = 0x58; // formato 16 colores, sin mirror
    b[6] = 1; // color propio
    b[7..9].copy_from_slice(&0x2Fu16.to_le_bytes()); // animCmds
    b[9..11].copy_from_slice(&0x30u16.to_le_bytes()); // frameOffsets[0]
    b[0x29..0x2B].copy_from_slice(&0x2Bu16.to_le_bytes()); // dataOffsets[0]

    // Tabla de la animacion 0: mascara 0x8000 (solo extremidad 0), j = 0,
    // extra = 0 -> rango [0, 0].
    b.extend_from_slice(&[0x00, 0x80, 0x00, 0x00]);
    assert_eq!(b.len(), 0x2F);
    // animCmds[0] = 0x00 -> code 0
    b.push(0x00);
    assert_eq!(b.len(), 0x30);
    // Tabla de frames de la extremidad 0: code 0 -> celda en 0x32
    b.extend_from_slice(&0x32u16.to_le_bytes());
    assert_eq!(b.len(), 0x32);
    // CostumeInfo: 2 x 2, rel (0, 0), move (0, 0).
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&0i16.to_le_bytes());
    b.extend_from_slice(&0i16.to_le_bytes());
    b.extend_from_slice(&0i16.to_le_bytes());
    b.extend_from_slice(&0i16.to_le_bytes());
    // RLE: columna 0 = 2 pixeles de color 3; columna 1 = 2 pixeles de color 0
    // (transparente).
    b.push(0x32);
    b.push(0x02);
    b
}

#[test]
fn surface_put_get_recorta() {
    let mut s = Surface::new(4, 3);
    assert_eq!(s.data.len(), 12);
    assert_eq!(s.get(0, 0), TRANSPARENT);

    s.put(1, 2, 7);
    assert_eq!(s.get(1, 2), 7);
    assert_eq!(s.opaque_pixels(), 1);

    // Fuera de rango: put se ignora, get devuelve TRANSPARENT.
    s.put(-1, 0, 3);
    s.put(0, -1, 3);
    s.put(4, 0, 3);
    s.put(0, 3, 3);
    assert_eq!(s.opaque_pixels(), 1);
    assert_eq!(s.get(-1, 0), TRANSPARENT);
    assert_eq!(s.get(4, 0), TRANSPARENT);
    assert_eq!(s.get(0, 3), TRANSPARENT);
}

#[test]
fn surface_new_negativa_no_revienta() {
    let s = Surface::new(-5, -5);
    assert_eq!(s.w, 0);
    assert_eq!(s.h, 0);
    assert!(s.data.is_empty());
}

#[test]
fn rect_union_intersect() {
    let a = Rect::new(0, 0, 10, 10);
    let b = Rect::new(5, 5, 20, 20);
    assert_eq!(a.union(&b), Rect::new(0, 0, 20, 20));
    assert_eq!(a.intersect(&b), Rect::new(5, 5, 10, 10));
    assert_eq!(Rect::default().union(&a), a);
    assert!(a.intersect(&Rect::new(50, 50, 60, 60)).is_empty());
}

#[test]
fn direcciones() {
    // newDirToOldDir de util.cpp
    assert_eq!(new_dir_to_old_dir(270), 0);
    assert_eq!(new_dir_to_old_dir(90), 1);
    assert_eq!(new_dir_to_old_dir(180), 2);
    assert_eq!(new_dir_to_old_dir(0), 3);
    assert_eq!(new_dir_to_old_dir(360), 3);

    // oldDirToNewDir es la inversa
    for d in 0..4 {
        assert_eq!(new_dir_to_old_dir(old_dir_to_new_dir(d)), d);
    }

    // anim = dir + chore * 4
    assert_eq!(anim_index(0, 270), 0);
    assert_eq!(anim_index(0, 90), 1);
    assert_eq!(anim_index(0, 180), 2);
    assert_eq!(anim_index(0, 0), 3);
    assert_eq!(anim_index(2, 270), 8);
    assert_eq!(anim_index(2, 90), 9);
}

#[test]
fn posicion_de_pantalla() {
    // Actor_v2::prepareDrawActorCostume: x * 8 + 8 (o +16 mirando a la izq.),
    // y * 2.
    assert_eq!(actor_screen_pos(20, 80, 0, 180, 0), (168, 160));
    assert_eq!(actor_screen_pos(20, 80, 0, 270, 0), (176, 160));
    assert_eq!(actor_screen_pos(20, 80, 4, 180, 0), (168, 152));
    assert_eq!(actor_screen_pos(20, 80, 0, 180, 16), (152, 160));
}

#[test]
fn paleta_por_defecto_es_identidad() {
    let p = default_actor_palette();
    for (i, c) in p.iter().enumerate() {
        assert_eq!(*c as usize, i);
    }
}

#[test]
fn parse_minimo() {
    let b = mini_costume();
    let c = Costume::parse(&b).expect("debe parsear");
    assert_eq!(c.num_anim(), 0);
    assert_eq!(c.num_animations(), 1);
    assert_eq!(c.format(), 0x58);
    assert!(!c.mirror());
    assert_eq!(c.color_index(), 1);

    let a = c.animation(0).expect("animacion 0");
    assert_eq!(a.mask, 0x8000);
    assert_eq!(a.frame_count(), 1);
    match a.limbs[0] {
        LimbState::Active(r) => {
            assert_eq!(r.start, 0);
            assert_eq!(r.end, 0);
            assert!(!r.hold);
        }
        other => panic!("esperaba Active, obtuve {:?}", other),
    }
    assert_eq!(a.limbs[1], LimbState::Untouched);
    assert!(c.animation(1).is_none());
}

#[test]
fn parse_rechaza_formatos_no_v2() {
    let mut b = mini_costume();
    b[5] = 0x57;
    assert!(Costume::parse(&b).is_none());
    b[5] = 0x60;
    assert!(Costume::parse(&b).is_none());
    // 0x58 con el bit de mirror puesto si vale.
    b[5] = 0xD8;
    let c = Costume::parse(&b).unwrap();
    assert!(c.mirror());
    assert_eq!(c.format(), 0x58);
}

#[test]
fn parse_rechaza_bloque_corto() {
    assert!(Costume::parse(&[]).is_none());
    assert!(Costume::parse(&[0u8; 0x28]).is_none());
}

#[test]
fn dibuja_celda_minima() {
    let b = mini_costume();
    let c = Costume::parse(&b).unwrap();
    let remap = c.remap(&default_actor_palette());
    // remap[1] = 0 (el color propio se pinta con el color 0 del actor).
    assert_eq!(remap[1], 0);
    assert_eq!(remap[12], 0x0C);

    let mut s = Surface::new(20, 20);
    // facing 90 -> direccion antigua 1 -> con espejo: la columna 0 cae en
    // x + (-72 + 0) = 8 y la columna 1 en 9. y + (-100 + 0) = 5.
    let out = c.draw_frame(&mut s, 0, 0, 80, 105, 90, &remap).expect("dibuja");
    assert_eq!(out.pixels, 2);
    assert_eq!(out.bounds, Rect::new(8, 5, 10, 7));
    assert!(!out.clipped);
    assert_eq!(s.get(8, 5), 3);
    assert_eq!(s.get(8, 6), 3);
    // La segunda columna es de color 0: transparente.
    assert_eq!(s.get(9, 5), TRANSPARENT);
    assert_eq!(s.opaque_pixels(), 2);
}

#[test]
fn sin_animacion_no_dibuja() {
    let b = mini_costume();
    let c = Costume::parse(&b).unwrap();
    let remap = c.remap(&default_actor_palette());
    let mut s = Surface::new(20, 20);
    assert!(c.draw_frame(&mut s, 1, 0, 80, 105, 90, &remap).is_none());
    assert_eq!(s.opaque_pixels(), 0);
}

#[test]
fn recorte_por_bordes() {
    let b = mini_costume();
    let c = Costume::parse(&b).unwrap();
    let remap = c.remap(&default_actor_palette());

    // Actor en x = 0: la celda cae en x = -72..-70, fuera de la superficie.
    let mut s = Surface::new(20, 20);
    assert!(c.draw_frame(&mut s, 0, 0, 0, 105, 90, &remap).is_none());

    // Actor en x = 73: la celda cae en x = 1..3 pero solo la columna 1 es
    // visible... en realidad con espejo la columna 0 va a x = 1 y la 1 a x = 2.
    let mut s = Surface::new(20, 20);
    let out = c.draw_frame(&mut s, 0, 0, 73, 105, 90, &remap).expect("dibuja");
    assert_eq!(out.pixels, 2);
    assert_eq!(s.get(1, 5), 3);
    assert_eq!(s.get(2, 5), TRANSPARENT);
}

#[test]
fn estado_acumulativo_por_extremidad() {
    let b = mini_costume();
    let c = Costume::parse(&b).unwrap();
    let mut st = ActorCostume::new();
    assert!(st.limb(0).is_none());
    st.start_anim(&c, 0);
    assert!(st.limb(0).is_some());
    // La extremidad 1 nunca aparece en la mascara: sigue sin dibujar.
    assert!(st.limb(1).is_none());
}

#[test]
fn png_cabecera_valida() {
    let rgb = vec![0xAAu8; 3 * 2 * 2];
    let png = png::encode_rgb8(2, 2, &rgb);
    assert_eq!(&png[0..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    assert_eq!(&png[12..16], b"IHDR");
    assert_eq!(&png[16..20], &2u32.to_be_bytes());
    assert_eq!(&png[20..24], &2u32.to_be_bytes());
    assert_eq!(png[24], 8); // profundidad
    assert_eq!(png[25], 2); // RGB
    assert!(png.ends_with(b"IEND\xAE\x42\x60\x82"));
}
