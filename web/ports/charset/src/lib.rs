//! Fuente de texto (charset) de SCUMM v2 — Maniac Mansion (DOS/EGA).
//!
//! Crate hoja, sin dependencias, pensado para compilar a `wasm32-unknown-unknown`.
//! Solo ofrece **glifos, anchos y dibujado**: no implementa el maquetado de
//! párrafos ni el opcode `print` (eso lo hace el integrador).
//!
//! # Origen de los datos
//!
//! En SCUMM v2 las fuentes van incrustadas en el motor: `ScummEngine_v2::loadCharset`
//! es un stub (`resource_v2.cpp`) y el renderizador es `CharsetRendererV2`
//! (`charset.h` / `charset-fontdata.cpp`), que hereda de `CharsetRendererV3`.
//! Los glifos salen de `englishCharsetDataV2` y el dibujado de
//! `CharsetRendererPC::drawBits1` (`charset.cpp`).
//!
//! # Rango de caracteres
//!
//! * Códigos válidos: **0..=127** (128 glifos de 8 bytes, 1 bit por píxel).
//!   32..=126 coinciden con el ASCII imprimible; 0..=31 y 127 son símbolos
//!   gráficos (flechas, bloques, líneas de recuadro…).
//! * **Fuera de rango (128..=255)**: `char_width` sigue devolviendo 8 —igual que
//!   `CharsetRendererV2::getCharWidth`, que devuelve 8 para cualquier código—,
//!   pero `draw_char` **no dibuja nada** (`glyph` devuelve `None`). ScummVM
//!   leería fuera del array; aquí se evita el acceso fuera de límites.
//! * `'@'` (0x40): ScummVM lo salta tanto al imprimir
//!   (`CharsetRendererV3::printChar`) como al medir
//!   (`CharsetRenderer::getStringWidth`), así que aquí tiene **ancho 0 y no se
//!   dibuja**.
//!
//! # Ancho
//!
//! **Ancho fijo**: todos los glifos son de 8×8 píxeles. No hay tabla de anchos
//! en v2 (`CharsetRendererV2::getCharWidth` devuelve 8 y `setCurID` es un
//! no-op), por lo que `string_width` es 8 × (nº de bytes, sin contar `'@'`).
//!
//! # Códigos de control no interpretados
//!
//! `string_width` y `draw_string` **no** interpretan los códigos de control
//! del opcode `print` (0xFF/0xFE y sus secuencias de escape, 0x0A/0x0D). Se
//! tratan como bytes normales: el integrador debe trocear la cadena antes.
//!
//! # Color
//!
//! El color es un índice de paleta y se escribe tal cual. En v2 con
//! `GF_16COLOR`, `CharsetRendererV3::setColor` hace `color & 0x0f` y activa
//! sombra si `color & 0x80`; ese enmascarado lo decide el integrador. Para la
//! sombra está `draw_char_shadowed`.
//!
//! # Fuentes disponibles
//!
//! En v2 solo existe **una** fuente: `CharsetRendererV2::setCurID` es un no-op
//! y `loadCharset` es un stub, así que no hay charset 1 ni variantes por
//! id. `Font::v2()` es la fuente por defecto (charset 0), la que usan el área
//! de verbos y los textos del juego. Las variantes por idioma de ScummVM
//! (alemán, francés, italiano, catalán, ruso y hebreo, que parchean glifos
//! sobre esta misma tabla) no están portadas; la española sí:
//! `Font::v2_spanish()`.

#![forbid(unsafe_code)]

mod fontdata;

/// Valor centinela de «sin píxel» en una `Surface`.
pub const TRANSPARENT: u8 = 0xFF;

/// Número de glifos de la fuente v2 (códigos 0..=127).
pub const NUM_CHARS: usize = 128;

/// Primer código de carácter válido.
pub const FIRST_CHAR: u8 = 0;

/// Último código de carácter válido.
pub const LAST_CHAR: u8 = 127;

/// Anchura en píxeles de cualquier glifo de la fuente v2.
pub const GLYPH_WIDTH: i32 = 8;

/// Altura en píxeles de cualquier glifo de la fuente v2.
pub const GLYPH_HEIGHT: i32 = 8;

/// Carácter que ScummVM salta al imprimir y al medir: ancho 0, no se dibuja.
pub const SKIPPED_CHAR: u8 = b'@';

/// Superficie indexada (índices de paleta), por filas.
///
/// `new` rellena todo con `TRANSPARENT`. `put` ignora lo que cae fuera y
/// `get` devuelve `TRANSPARENT` fuera de rango.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Surface {
    pub w: i32,
    pub h: i32,
    pub data: Vec<u8>,
}

impl Surface {
    /// Crea una superficie `w`×`h` rellena de `TRANSPARENT`.
    ///
    /// Las dimensiones negativas se tratan como 0 (no se reserva memoria).
    pub fn new(w: i32, h: i32) -> Surface {
        let (w, h) = (w.max(0), h.max(0));
        Surface {
            w,
            h,
            data: vec![TRANSPARENT; (w as usize) * (h as usize)],
        }
    }

    /// Escribe el índice de paleta `c` en (x, y). Ignora lo que cae fuera.
    pub fn put(&mut self, x: i32, y: i32, c: u8) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let i = (y as usize) * (self.w as usize) + (x as usize);
        if let Some(p) = self.data.get_mut(i) {
            *p = c;
        }
    }

    /// Lee el índice de paleta de (x, y); `TRANSPARENT` fuera de rango.
    pub fn get(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return TRANSPARENT;
        }
        let i = (y as usize) * (self.w as usize) + (x as usize);
        self.data.get(i).copied().unwrap_or(TRANSPARENT)
    }
}

/// Fuente de texto de SCUMM v2.
///
/// Solo existe la fuente por defecto (charset 0); ver la documentación del
/// módulo para el rango de caracteres y el ancho fijo de 8 píxeles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Font {
    data: &'static [u8],
    height: i32,
    width: i32,
}

impl Font {
    /// La fuente por defecto de Maniac Mansion V2 (charset 0), la que usa el
    /// área de verbos y los textos del juego.
    pub fn v2() -> Font {
        Font {
            data: &fontdata::V2_FONT_DATA,
            height: GLYPH_HEIGHT,
            width: GLYPH_WIDTH,
        }
    }

    /// La fuente v2 de la versión española (ScummVM `spanishCharsetDataV2`).
    ///
    /// Sustituye `$ % ' = [ \\ ] { | } ~` con los mismos glifos que la tabla
    /// alemana de ScummVM (diéresis, ß, ©...). El texto de Maniac Mansion V2 en
    /// español no usa acentos ni ñ, así que en la práctica solo cambia el
    /// apóstrofo.
    pub fn v2_spanish() -> Font {
        Font {
            data: &fontdata::V2_FONT_DATA_ES,
            height: GLYPH_HEIGHT,
            width: GLYPH_WIDTH,
        }
    }

    /// Altura en píxeles de una línea (8 en v2).
    pub fn line_height(&self) -> i32 {
        self.height
    }

    /// Anchura en píxeles del carácter `c` (código del juego, no ASCII).
    ///
    /// Ancho fijo de 8 para todo código, incluidos los fuera de rango
    /// (128..=255), igual que `CharsetRendererV2::getCharWidth`. `'@'`
    /// devuelve 0 porque ScummVM lo salta.
    pub fn char_width(&self, c: u8) -> i32 {
        if c == SKIPPED_CHAR {
            0
        } else {
            self.width
        }
    }

    /// Filas del glifo `c` (8 bytes, MSB = columna 0), o `None` si el código
    /// no tiene glifo dibujable (fuera de rango o `'@'`).
    pub fn glyph(&self, c: u8) -> Option<&'static [u8]> {
        if c == SKIPPED_CHAR {
            return None;
        }
        let i = c as usize;
        if i >= NUM_CHARS {
            return None;
        }
        let start = i * GLYPH_HEIGHT as usize;
        self.data.get(start..start + GLYPH_HEIGHT as usize)
    }

    /// ¿Tiene `c` un glifo dibujable?
    pub fn has_glyph(&self, c: u8) -> bool {
        self.glyph(c).is_some()
    }

    /// Dibuja el carácter `c` en (x, y) = esquina superior izquierda, con el
    /// color de paleta indicado; respeta el recorte y la transparencia (solo se
    /// escriben los píxeles a 1 del glifo).
    pub fn draw_char(&self, surf: &mut Surface, x: i32, y: i32, c: u8, color: u8) {
        let Some(rows) = self.glyph(c) else { return };
        for (ry, bits) in rows.iter().enumerate() {
            for rx in 0..GLYPH_WIDTH {
                if bits & (0x80 >> rx) != 0 {
                    surf.put(x + rx, y + ry as i32, color);
                }
            }
        }
    }

    /// Igual que `draw_char`, pero con la sombra normal de v2
    /// (`kNormalShadowType` en `CharsetRendererPC::drawBits1`): por cada píxel
    /// a 1 se pinta `shadow` en (x+1, y), (x, y+1) y (x+1, y+1).
    ///
    /// Los píxeles del glifo siempre ganan a la sombra, igual que en ScummVM.
    pub fn draw_char_shadowed(
        &self,
        surf: &mut Surface,
        x: i32,
        y: i32,
        c: u8,
        color: u8,
        shadow: u8,
    ) {
        let Some(rows) = self.glyph(c) else { return };
        for (ry, bits) in rows.iter().enumerate() {
            for rx in 0..GLYPH_WIDTH {
                if bits & (0x80 >> rx) != 0 {
                    let (px, py) = (x + rx, y + ry as i32);
                    surf.put(px + 1, py, shadow);
                    surf.put(px, py + 1, shadow);
                    surf.put(px + 1, py + 1, shadow);
                }
            }
        }
        self.draw_char(surf, x, y, c, color);
    }

    /// Anchura total de una cadena de bytes del juego: suma de `char_width`.
    ///
    /// No interpreta códigos de control (ver la documentación del módulo).
    pub fn string_width(&self, s: &[u8]) -> i32 {
        s.iter().map(|&c| self.char_width(c)).sum()
    }

    /// Dibuja una cadena completa avanzando en x `char_width` por carácter.
    ///
    /// No interpreta códigos de control (ver la documentación del módulo).
    pub fn draw_string(&self, surf: &mut Surface, x: i32, y: i32, s: &[u8], color: u8) {
        let mut cx = x;
        for &c in s {
            self.draw_char(surf, cx, y, c, color);
            cx += self.char_width(c);
        }
    }
}
