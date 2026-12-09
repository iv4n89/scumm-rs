//! Invariantes de la fuente v2: anchos, recorte y coherencia de `string_width`.

use scumm_charset::{Font, Surface, FIRST_CHAR, GLYPH_HEIGHT, GLYPH_WIDTH, LAST_CHAR, SKIPPED_CHAR, TRANSPARENT};

/// Cadenas reales del juego (extraídas de los LFL decodificados).
const GAME_STRINGS: &[&[u8]] = &[
    b"puerta delantera",
    b"llave radiante",
    b"boton rojo",
    b"sillon de piscina",
    b"viscosidad radioactiva",
    b"experimentos.",
    b"Rascacielos.",
    b"matasellar!",
    b"radioactivo",
    b"!AAAAAAAAAAYYYYY!",
];

fn all_codes() -> Vec<u8> {
    (0u8..=255u8).collect()
}

#[test]
fn line_height_and_width_are_8() {
    let f = Font::v2();
    assert_eq!(f.line_height(), 8);
    assert_eq!(f.line_height(), GLYPH_HEIGHT);
    assert_eq!(GLYPH_WIDTH, 8);
}

#[test]
fn font_is_fixed_width() {
    let f = Font::v2();
    for c in all_codes() {
        let expected = if c == SKIPPED_CHAR { 0 } else { 8 };
        assert_eq!(f.char_width(c), expected, "código {c}");
    }
}

#[test]
fn every_valid_char_stays_inside_its_declared_box() {
    let f = Font::v2();
    for c in FIRST_CHAR..=LAST_CHAR {
        let w = f.char_width(c);
        let h = f.line_height();
        if w == 0 {
            // '@': no debe dibujar nada.
            let mut s = Surface::new(16, 16);
            f.draw_char(&mut s, 0, 0, c, 1);
            assert!(
                s.data.iter().all(|&p| p == TRANSPARENT),
                "el código {c} no debe dibujar nada"
            );
            continue;
        }
        // Superficie con margen: nada debe caer fuera de la caja declarada.
        let mut s = Surface::new(w + 4, h + 4);
        f.draw_char(&mut s, 0, 0, c, 1);
        for y in 0..s.h {
            for x in 0..s.w {
                let inside = x < w && y < h;
                if !inside {
                    assert_eq!(
                        s.get(x, y),
                        TRANSPARENT,
                        "código {c}: píxel fuera de la caja declarada en ({x},{y})"
                    );
                }
            }
        }
        // Y al menos algún glifo visible debe caber en la caja.
        let drawn = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .filter(|&(x, y)| s.get(x, y) == 1)
            .count();
        let blank = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .all(|(x, y)| s.get(x, y) == TRANSPARENT);
        assert!(drawn > 0 || blank, "código {c}: dibujo inconsistente");
    }
}

#[test]
fn every_valid_char_uses_only_its_declared_width() {
    // El glifo nunca debe tocar la columna `char_width` ni la fila `line_height`.
    let f = Font::v2();
    for c in FIRST_CHAR..=LAST_CHAR {
        let w = f.char_width(c);
        if w == 0 {
            continue;
        }
        let mut s = Surface::new(w + 1, f.line_height() + 1);
        f.draw_char(&mut s, 0, 0, c, 7);
        assert_eq!(s.get(w, 0), TRANSPARENT, "código {c}: columna {w} usada");
        assert_eq!(
            s.get(0, f.line_height()),
            TRANSPARENT,
            "código {c}: fila {} usada",
            f.line_height()
        );
    }
}

#[test]
fn clipping_matches_the_full_glyph() {
    let f = Font::v2();
    let (dx, dy) = (-3, -2);
    for c in FIRST_CHAR..=LAST_CHAR {
        if f.char_width(c) == 0 {
            continue;
        }
        let mut full = Surface::new(GLYPH_WIDTH, GLYPH_HEIGHT);
        f.draw_char(&mut full, 0, 0, c, 3);

        let mut clipped = Surface::new(GLYPH_WIDTH, GLYPH_HEIGHT);
        f.draw_char(&mut clipped, dx, dy, c, 3);

        for y in 0..GLYPH_HEIGHT {
            for x in 0..GLYPH_WIDTH {
                let expected = if x - dx >= 0 && x - dx < GLYPH_WIDTH && y - dy >= 0 && y - dy < GLYPH_HEIGHT {
                    full.get(x - dx, y - dy)
                } else {
                    TRANSPARENT
                };
                assert_eq!(clipped.get(x, y), expected, "código {c} en ({x},{y})");
            }
        }
    }
}

#[test]
fn out_of_range_codes_draw_nothing() {
    let f = Font::v2();
    for c in 128u8..=255u8 {
        assert!(!f.has_glyph(c), "código {c} no debe tener glifo");
        assert_eq!(f.char_width(c), 8, "el ancho sigue siendo fijo");
        let mut s = Surface::new(16, 16);
        f.draw_char(&mut s, 0, 0, c, 5);
        assert!(
            s.data.iter().all(|&p| p == TRANSPARENT),
            "el código {c} no debe dibujar nada"
        );
    }
}

#[test]
fn anchor_glyphs_match_scummvm_data() {
    // Filas literales de englishCharsetDataV2 (charset-fontdata.cpp).
    let f = Font::v2();
    assert_eq!(f.glyph(b' '), Some(&[0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00][..]));
    assert_eq!(f.glyph(b'0'), Some(&[0x3C, 0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x00][..]));
    assert_eq!(f.glyph(b'A'), Some(&[0x18, 0x3C, 0x66, 0x7E, 0x66, 0x66, 0x66, 0x00][..]));
    assert_eq!(f.glyph(b'a'), Some(&[0x00, 0x00, 0x3C, 0x06, 0x3E, 0x66, 0x3E, 0x00][..]));
    assert_eq!(f.glyph(b'Z'), Some(&[0x7E, 0x06, 0x0C, 0x18, 0x30, 0x60, 0x7E, 0x00][..]));
    assert_eq!(f.glyph(b'@'), None);
}

#[test]
fn string_width_is_the_sum_of_char_widths() {
    let f = Font::v2();
    let mut cases: Vec<Vec<u8>> = vec![all_codes(), Vec::new()];
    for s in GAME_STRINGS {
        cases.push(s.to_vec());
    }
    for s in &cases {
        let sum: i32 = s.iter().map(|&c| f.char_width(c)).sum();
        assert_eq!(f.string_width(s), sum);
    }
    // Ancho fijo: 8 por carácter, salvo '@'.
    for s in GAME_STRINGS {
        let expected = 8 * s.iter().filter(|&&c| c != SKIPPED_CHAR).count() as i32;
        assert_eq!(f.string_width(s), expected);
    }
}

#[test]
fn draw_string_matches_per_char_drawing() {
    let f = Font::v2();
    for s in GAME_STRINGS {
        let w = f.string_width(s).max(1);
        let mut a = Surface::new(w + 8, 16);
        f.draw_string(&mut a, 2, 3, s, 9);

        let mut b = Surface::new(w + 8, 16);
        let mut x = 2;
        for &c in s.iter() {
            f.draw_char(&mut b, x, 3, c, 9);
            x += f.char_width(c);
        }
        assert_eq!(a, b, "cadena {:?}", String::from_utf8_lossy(s));
        assert_eq!(x, 2 + f.string_width(s));
    }
}

#[test]
fn shadow_never_covers_glyph_pixels() {
    let f = Font::v2();
    let mut plain = Surface::new(12, 12);
    let mut shadowed = Surface::new(12, 12);
    f.draw_char(&mut plain, 1, 1, b'A', 15);
    f.draw_char_shadowed(&mut shadowed, 1, 1, b'A', 15, 0);

    // Borde real del glifo dibujado (la 'A' no ocupa toda la celda de 8 px).
    let mut max_x = i32::MIN;
    let mut max_y = i32::MIN;
    for y in 0..12 {
        for x in 0..12 {
            if plain.get(x, y) == 15 {
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    assert!(max_x >= 1 && max_y >= 1);

    let mut shadows = 0;
    let mut shadow_right = false;
    let mut shadow_bottom = false;
    for y in 0..12 {
        for x in 0..12 {
            if plain.get(x, y) == 15 {
                assert_eq!(shadowed.get(x, y), 15, "la sombra tapa el glifo en ({x},{y})");
            } else if shadowed.get(x, y) == 0 {
                shadows += 1;
                if x > max_x {
                    shadow_right = true;
                }
                if y > max_y {
                    shadow_bottom = true;
                }
            }
        }
    }
    assert!(shadows > 0, "no se ha pintado ninguna sombra");
    // La sombra se sale del glifo por la derecha y por abajo.
    assert!(shadow_right, "no hay sombra a la derecha del glifo");
    assert!(shadow_bottom, "no hay sombra debajo del glifo");
}

#[test]
fn surface_ignores_out_of_bounds() {
    let mut s = Surface::new(4, 3);
    assert!(s.data.iter().all(|&p| p == TRANSPARENT));
    s.put(-1, 0, 1);
    s.put(0, -1, 1);
    s.put(4, 0, 1);
    s.put(0, 3, 1);
    assert!(
        s.data.iter().all(|&p| p == TRANSPARENT),
        "las escrituras fuera de rango no deben pintar"
    );
    s.put(3, 2, 6);
    assert_eq!(s.get(3, 2), 6);
    assert_eq!(s.get(4, 0), TRANSPARENT);
    assert_eq!(s.get(-1, 0), TRANSPARENT);
    assert_eq!(s.get(0, 3), TRANSPARENT);

    let empty = Surface::new(0, 0);
    assert!(empty.data.is_empty());
    let neg = Surface::new(-4, 2);
    assert!(neg.data.is_empty());
}

#[test]
fn spanish_font_patches_only_the_mapped_codes() {
    // spanishCharsetDataV2 de ScummVM: $ % ' = [ \ ] { | } ~
    let mapped: &[u8] = b"$%'=[\\]{|}~";
    let (en, es) = (Font::v2(), Font::v2_spanish());
    for c in 0u8..128 {
        let same = en.glyph(c) == es.glyph(c);
        assert_eq!(same, !mapped.contains(&c), "codigo {c}");
    }
}
