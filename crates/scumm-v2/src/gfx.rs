//! Pantalla y paleta.

/// Resolucion logica de Maniac Mansion V2 (EGA).
pub const SCREEN_W: usize = 320;
pub const SCREEN_H: usize = 200;

/// Paleta EGA de 16 colores.
pub const EGA: [(u8, u8, u8); 16] = [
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

/// Framebuffer RGBA de 320 de ancho; 200 de alto salvo en pantalla alta
/// (layout.rs).
pub struct Framebuffer {
    pub rgba: Vec<u8>,
    pub h: usize,
}

impl Framebuffer {
    pub fn new() -> Self {
        Framebuffer { rgba: vec![0u8; SCREEN_W * SCREEN_H * 4], h: SCREEN_H }
    }

    pub fn resize(&mut self, h: usize) {
        if h != self.h {
            self.h = h;
            self.rgba = vec![0u8; SCREEN_W * h * 4];
        }
    }

    pub fn clear(&mut self, color: u8) {
        let (r, g, b) = EGA[(color & 0x0F) as usize];
        for px in self.rgba.chunks_exact_mut(4) {
            px[0] = r;
            px[1] = g;
            px[2] = b;
            px[3] = 0xFF;
        }
    }

    pub fn put(&mut self, x: usize, y: usize, color: u8) {
        if x >= SCREEN_W || y >= self.h {
            return;
        }
        let (r, g, b) = EGA[(color & 0x0F) as usize];
        let at = (y * SCREEN_W + x) * 4;
        self.rgba[at] = r;
        self.rgba[at + 1] = g;
        self.rgba[at + 2] = b;
        self.rgba[at + 3] = 0xFF;
    }
}
