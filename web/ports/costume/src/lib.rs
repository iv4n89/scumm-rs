#![forbid(unsafe_code)]
//! Disfraces (costumes) de SCUMM v2 — Maniac Mansion V2 (DOS/EGA).
//!
//! Crate hoja, sin dependencias, pensado para compilar a wasm32-unknown-unknown.
//! Cubre la carga del recurso de disfraz y su dibujado, es decir lo que el
//! Actor de la v2 necesita de costume.cpp / base-costume.cpp:
//! loadCostume, costumeDecodeData, increaseAnims, drawLimb y
//! paintCelByleRLE + byleRLEDecode.
//!
//! # Referencia
//!
//! ScummVM (GPL-2.0-or-later), engines/scumm/:
//!
//! * costume.cpp — ClassicCostumeLoader::loadCostume, costumeDecodeData,
//!   increaseAnims/increaseAnim, ClassicCostumeRenderer::drawLimb,
//!   setPalette, setFacing.
//! * base-costume.cpp — drawCostume, paintCelByleRLECommon,
//!   byleRLEDecode, skipCelLines.
//! * base-costume.h — struct CostumeInfo, struct ByleRLEData.
//! * actor.cpp — Actor::setDirection, Actor::startAnimActor,
//!   Actor::animateActor, Actor_v2::prepareDrawActorCostume, setActorCostume.
//! * util.cpp — newDirToOldDir / oldDirToNewDir.
//!
//! Maniac Mansion V2 es version == 2 con GF_OLD_BUNDLE (ver
//! detection_internal.h): el bloque de recurso **incluye** la palabra de
//! longitud y el disfraz **no tiene paleta**, solo un byte de color.
//!
//! # Formato del recurso
//!
//! 'res' es el bloque completo, con la palabra de longitud. Desplazamientos
//! contados desde el inicio del bloque (baseptr = res):
//!
//! | offset | contenido |
//! |---|---|
//! | 0x00 | u16 longitud total (incluye estos 2 bytes) |
//! | 0x02 | 2 bytes sin usar |
//! | 0x04 | u8 numAnim |
//! | 0x05 | u8 formato (0x58 = 16 colores, 0x59 = 32) | bit 7 = mirror |
//! | 0x06 | u8 indice de color del disfraz (unica "paleta" en OLD_BUNDLE) |
//! | 0x07 | u16 desplazamiento de animCmds |
//! | 0x09 | 16 x u16 desplazamiento de la tabla de frames de cada extremidad |
//! | 0x29 | (numAnim + 1) x u16 desplazamiento de la tabla de cada animacion |
//!
//! # Direccion del actor -> indice de animacion
//!
//! La direccion del actor es un angulo en grados (_facing, 0..359). ScummVM
//! la convierte a "direccion antigua" de 2 bits con newDirToOldDir
//! (util.cpp) y el indice de animacion es
//!
//! ```text
//! anim = newDirToOldDir(facing) + chore * 4
//! ```
//!
//! | angulo (_facing) | newDirToOldDir | significado |
//! |---|---|---|
//! | 251..=289 (270) | 0 | izquierda |
//! | 71..=109 (90)   | 1 | derecha |
//! | 109..=251 (180) | 2 | hacia camara (abajo) |
//! | resto (0)       | 3 | de espaldas (arriba) |
//!
//! oldDirToNewDir es la inversa: [270, 90, 180, 0].
//!
//! **Los bits de direccion no se leen del recurso**: el indice de animacion ya
//! los lleva incorporados. Lo que si se lee del recurso es un unico bit, el
//! mirror (bit 7 del byte de formato).
//!
//! # Espejado (flip)
//!
//! Las celdas se decodifican **por columnas** y cada columna avanza en X. El
//! sentido lo fija ClassicCostumeRenderer::setFacing:
//!
//! ```text
//! dibujar_hacia_la_derecha = newDirToOldDir(facing) != 0 || mirror_del_disfraz
//! ```
//!
//! * Si es true, las columnas van de izquierda a derecha empezando en x y la
//!   caja de la celda es [x, x + ancho].
//! * Si es false (actor mirando a la izquierda y disfraz sin mirror), las
//!   columnas van de derecha a izquierda y la caja es [x - ancho, x].
//!
//! Es decir: **los datos del recurso estan almacenados mirando a la izquierda**
//! y el resto de direcciones reutilizan las mismas celdas espejadas. Por eso
//! xMoveCur se invierte (if (!_drawActorToRight) xMoveCur = -xMoveCur;).
//!
//! # Remapeo de paleta
//!
//! La celda codifica un indice de color de 4 bits; el 0 es **transparente**
//! (if (color && !masked)). El indice se traduce con una tabla de 16 entradas
//! que en ScummVM es _palette[] del renderizador, construida por
//! ClassicCostumeRenderer::setPalette a partir de Actor::_palette.
//!
//! Para GF_OLD_BUNDLE y version == 2 (render EGA) eso es:
//!
//! 1. _palette[i] = actor_palette[i] para i en 0..16;
//! 2. _palette[12] = 0x0C;
//! 3. _palette[color_del_disfraz] = _palette[0].
//!
//! El paso 3 es el que hace que el "color propio" del disfraz se pinte con el
//! color 0 del actor (negro en la paleta por defecto). Actor::setActorCostume
//! inicializa actor_palette[i] = i (identidad) y el opcode
//! actorOps SO_PALETTE la modifica con Actor::setPalette(idx, val).
//!
//! Costume::remap implementa exactamente esa transformacion y
//! default_actor_palette devuelve la identidad inicial.
//!
//! # Posicion del actor
//!
//! El dibujado recibe la posicion **en coordenadas de pantalla** (los pies del
//! actor). ScummVM la obtiene en Actor_v2::prepareDrawActorCostume:
//!
//! ```text
//! x = pos.x * 8 - xstart + (facing == 270 ? 16 : 8)
//! y = (pos.y - elevation) * 2
//! ```
//!
//! (V12_X_MULTIPLIER = 8, V12_Y_MULTIPLIER = 2; el +8/+16 es un ajuste de una
//! o dos tiras de 8 pixeles que ScummVM documenta como HACK).
//! actor_screen_pos lo encapsula.
//!
//! # Estado por extremidad
//!
//! Un disfraz tiene 16 extremidades. Cada animacion trae una mascara de 16 bits
//! y, para cada extremidad presente, un rango [start, end] de indices en
//! animCmds. costumeDecodeData **solo actualiza las extremidades cuyo bit esta
//! en la mascara**: las demas conservan su curpos anterior.
//!
//! Esto es esencial en Maniac Mansion: los disfraces de personaje tienen el
//! cuerpo (extremidades 1, 2, 5, 6) en unas animaciones y la cabeza
//! (extremidad 3) en otras. El juego lanza primero la animacion de la cabeza
//! y luego la del cuerpo, y la cabeza **se sigue dibujando** porque su
//! extremidad no aparece en la mascara del cuerpo. Por eso la API publica
//! incluye ActorCostume, que acumula ese estado, ademas de
//! Costume::draw_frame (sin estado) para consultas puntuales.
//!
//! # Que NO se porta
//!
//! * Escalado de actores (smallCostumeScaleTable, _scaleX/_scaleY): en la v2
//!   Actor_v3::setupActorScale fija 0xFF, es decir nunca escala.
//! * Z-buffer / mascara de profundidad (maskPtr), sombras (_shadowMode,
//!   _shadowTable) y xmap: no existen en la v2.
//! * skipCelLines y el recorte por boundsRect de paintCelByleRLECommon: aqui
//!   se decodifica la celda entera y se descarta pixel a pixel lo que cae
//!   fuera de la superficie. El resultado es el mismo y se evita la
//!   aritmetica de repLen/repColor.
//! * Formatos 0x57 (v1/C64), 0x60 y 0x61 (v6+): parse devuelve None.
//! * hitTest de byleRLEDecode (solo se usa en v7/8).
//! * El drawFlag 2 de paintCelByleRLECommon se expone como
//!   DrawOutcome::clipped (invertido).

use std::fmt;

/// Indice de paleta que significa "sin pixel".
pub const TRANSPARENT: u8 = 0xFF;

/// Numero de extremidades de un disfraz de SCUMM v2.
pub const NUM_LIMBS: usize = 16;

/// _xMove/_yMove iniciales de BaseCostumeRenderer::drawCostume para
/// GF_OLD_BUNDLE con version >= 2.
pub const INITIAL_X_MOVE: i32 = -72;
pub const INITIAL_Y_MOVE: i32 = -100;

// ---------------------------------------------------------------------------
// Superficie
// ---------------------------------------------------------------------------

/// Superficie indexada (indices de paleta), por filas.
///
/// data tiene w * h bytes; TRANSPARENT (0xFF) marca "sin pixel".
#[derive(Clone, PartialEq, Eq)]
pub struct Surface {
    pub w: i32,
    pub h: i32,
    pub data: Vec<u8>,
}

impl Surface {
    /// Crea una superficie w x h rellena de TRANSPARENT.
    pub fn new(w: i32, h: i32) -> Surface {
        let w = w.max(0);
        let h = h.max(0);
        Surface { w, h, data: vec![TRANSPARENT; (w as usize) * (h as usize)] }
    }

    /// Envuelve un Vec ya existente (data.len() debe ser w * h).
    pub fn from_data(w: i32, h: i32, data: Vec<u8>) -> Surface {
        Surface { w, h, data }
    }

    /// Rellena toda la superficie con un indice de paleta.
    pub fn clear(&mut self, c: u8) {
        for b in self.data.iter_mut() {
            *b = c;
        }
    }

    /// Escribe un pixel; ignora lo que cae fuera de la superficie.
    pub fn put(&mut self, x: i32, y: i32, c: u8) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let at = (y as usize) * (self.w as usize) + (x as usize);
        if let Some(b) = self.data.get_mut(at) {
            *b = c;
        }
    }

    /// Lee un pixel; devuelve TRANSPARENT fuera de rango.
    pub fn get(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return TRANSPARENT;
        }
        let at = (y as usize) * (self.w as usize) + (x as usize);
        self.data.get(at).copied().unwrap_or(TRANSPARENT)
    }

    /// Numero de pixeles no transparentes.
    pub fn opaque_pixels(&self) -> usize {
        self.data.iter().filter(|&&b| b != TRANSPARENT).count()
    }
}

impl fmt::Debug for Surface {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Surface {{ w: {}, h: {}, data: {} bytes }}", self.w, self.h, self.data.len())
    }
}

// ---------------------------------------------------------------------------
// Rectangulo
// ---------------------------------------------------------------------------

/// Caja con right/bottom **excluyentes**.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect { left, top, right, bottom }
    }

    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }

    pub fn is_empty(&self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    /// Union de dos cajas (la caja vacia es el neutro).
    pub fn union(&self, other: &Rect) -> Rect {
        if self.is_empty() {
            return *other;
        }
        if other.is_empty() {
            return *self;
        }
        Rect {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    /// Interseccion con otra caja.
    pub fn intersect(&self, other: &Rect) -> Rect {
        Rect {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }

    /// Caja de la superficie completa.
    pub fn surface(s: &Surface) -> Rect {
        Rect::new(0, 0, s.w, s.h)
    }
}

// ---------------------------------------------------------------------------
// Direccion
// ---------------------------------------------------------------------------

/// newDirToOldDir de util.cpp: angulo (0..359) -> direccion antigua (0..3).
///
/// 0 = izquierda, 1 = derecha, 2 = hacia camara, 3 = de espaldas.
pub fn new_dir_to_old_dir(dir: i32) -> usize {
    if (71..=109).contains(&dir) {
        1
    } else if (109..=251).contains(&dir) {
        2
    } else if (251..=289).contains(&dir) {
        0
    } else {
        3
    }
}

/// oldDirToNewDir de util.cpp: direccion antigua (0..3) -> angulo.
pub fn old_dir_to_new_dir(dir: usize) -> i32 {
    const TABLE: [i32; 4] = [270, 90, 180, 0];
    TABLE[dir & 3]
}

/// Indice de animacion de un actor: newDirToOldDir(facing) + chore * 4.
pub fn anim_index(chore: usize, facing: i32) -> usize {
    new_dir_to_old_dir(facing) + chore * 4
}

/// Convierte la posicion del actor (coordenadas de script) a coordenadas de
/// pantalla, segun Actor_v2::prepareDrawActorCostume.
///
/// xstart es el desplazamiento de camara del virt-screen; con la camara sin
/// desplazar es 0.
pub fn actor_screen_pos(x: i32, y: i32, elevation: i32, facing: i32, xstart: i32) -> (i32, i32) {
    let mut sx = x * 8 - xstart;
    let sy = (y - elevation) * 2;
    // HACK de ScummVM: una tira (8 px) en v2, dos si mira a la izquierda.
    sx += if facing == 270 { 16 } else { 8 };
    (sx, sy)
}

/// Actor::_palette recien inicializado por setActorCostume en GF_OLD_BUNDLE:
/// la identidad 0..15.
pub fn default_actor_palette() -> [u8; 16] {
    let mut p = [0u8; 16];
    for (i, b) in p.iter_mut().enumerate() {
        *b = i as u8;
    }
    p
}

// ---------------------------------------------------------------------------
// Animaciones y extremidades
// ---------------------------------------------------------------------------

/// Rango de comandos de animacion de una extremidad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LimbRange {
    /// Primer indice en animCmds.
    pub start: u16,
    /// Ultimo indice en animCmds (inclusive).
    pub end: u16,
    /// Bit 7 del byte extra: la extremidad avanza pero se queda en end en vez
    /// de volver a start (highflag en increaseAnim).
    pub hold: bool,
}

impl LimbRange {
    /// Numero de pasos del ciclo.
    pub fn len(&self) -> usize {
        (self.end as usize).saturating_sub(self.start as usize) + 1
    }

    pub fn is_empty(&self) -> bool {
        false
    }
}

/// Lo que una animacion dice de una extremidad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimbState {
    /// El bit de la mascara esta a cero: la extremidad **conserva** su estado
    /// anterior (esto es lo que hace que la cabeza siga dibujandose).
    Untouched,
    /// La tabla trae 0xFF: la extremidad se desactiva (curpos = 0xFFFF).
    Disabled,
    /// Rango de comandos a animar.
    Active(LimbRange),
    /// animCmds[start] == 0x79: marca la extremidad como parada.
    Stop,
    /// animCmds[start] == 0x7A: quita la marca de parada.
    Resume,
}

/// Tabla de una animacion ya decodificada.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Animation {
    /// Mascara de 16 bits; el bit (0x8000 >> i) corresponde a la extremidad i.
    pub mask: u16,
    pub limbs: [LimbState; NUM_LIMBS],
}

impl Animation {
    /// Numero de frames del ciclo: el rango mas largo de sus extremidades.
    ///
    /// ScummVM avanza **todas** las extremidades a la vez, cada una con su
    /// propio wrap, asi que las extremidades con rangos mas cortos se repiten
    /// dentro del ciclo.
    pub fn frame_count(&self) -> usize {
        self.limbs
            .iter()
            .map(|l| match l {
                LimbState::Active(r) => r.len(),
                _ => 0,
            })
            .max()
            .unwrap_or(0)
    }

    /// Extremidades con rango activo.
    pub fn active_limbs(&self) -> impl Iterator<Item = (usize, LimbRange)> + '_ {
        self.limbs.iter().enumerate().filter_map(|(i, l)| match l {
            LimbState::Active(r) => Some((i, *r)),
            _ => None,
        })
    }
}

// ---------------------------------------------------------------------------
// Resultado del dibujado
// ---------------------------------------------------------------------------

/// Resultado de dibujar un conjunto de extremidades.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawOutcome {
    /// Caja envolvente de lo dibujado, recortada a la superficie.
    /// right/bottom son excluyentes.
    pub bounds: Rect,
    /// Pixeles no transparentes escritos.
    pub pixels: u32,
    /// true si alguna celda quedo cortada por los bordes de la superficie
    /// (en ScummVM, drawCostume() & 1 -> _needRedraw = true).
    pub clipped: bool,
}

/// Resultado de dibujar una sola extremidad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LimbDraw {
    /// _xMove/_yMove acumulados tras esta extremidad.
    pub x_move: i32,
    pub y_move: i32,
    /// Caja de la celda recortada a la superficie, o None si no se dibujo.
    pub bounds: Option<Rect>,
    pub pixels: u32,
    pub clipped: bool,
}

// ---------------------------------------------------------------------------
// Costume
// ---------------------------------------------------------------------------

/// Disfraz de SCUMM v2 ya parseado. Guarda una copia del bloque de recurso.
#[derive(Clone, PartialEq, Eq)]
pub struct Costume {
    data: Vec<u8>,
    num_anim: usize,
    format: u8,
    mirror: bool,
    color: u8,
    anim_cmds: usize,
    frame_offsets: [usize; NUM_LIMBS],
    data_offsets: Vec<usize>,
}

impl fmt::Debug for Costume {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Costume {{ numAnim: {}, format: 0x{:02X}, mirror: {}, color: {}, bytes: {} }}",
            self.num_anim,
            self.format,
            self.mirror,
            self.color,
            self.data.len()
        )
    }
}

impl Costume {
    /// Parsea un bloque de recurso de disfraz.
    ///
    /// res debe **incluir** la palabra de longitud de 2 bytes. Devuelve None si
    /// el bloque es demasiado corto, si el formato no es de v2 (0x58 / 0x59) o
    /// si las tablas del encabezado no caben.
    pub fn parse(res: &[u8]) -> Option<Costume> {
        // 0x00 u16 len, 0x02 2 bytes, 0x04 numAnim, 0x05 formato, 0x06 color,
        // 0x07 u16 animCmds, 0x09 16 x u16 frameOffsets, 0x29 dataOffsets.
        const HEADER: usize = 0x29;
        if res.len() < HEADER {
            return None;
        }
        let num_anim = res[4] as usize;
        let format = res[5] & 0x7F;
        let mirror = res[5] & 0x80 != 0;
        if format != 0x58 && format != 0x59 {
            return None;
        }
        let color = res[6];
        let anim_cmds = u16le(res, 7)? as usize;

        let mut frame_offsets = [0usize; NUM_LIMBS];
        for (i, slot) in frame_offsets.iter_mut().enumerate() {
            *slot = u16le(res, 9 + i * 2)? as usize;
        }

        let mut data_offsets = Vec::with_capacity(num_anim + 1);
        for anim in 0..=num_anim {
            data_offsets.push(u16le(res, HEADER + anim * 2)? as usize);
        }

        Some(Costume {
            data: res.to_vec(),
            num_anim,
            format,
            mirror,
            color,
            anim_cmds,
            frame_offsets,
            data_offsets,
        })
    }

    /// Bytes crudos del recurso.
    pub fn bytes(&self) -> &[u8] {
        &self.data
    }

    /// numAnim del recurso.
    pub fn num_anim(&self) -> usize {
        self.num_anim
    }

    /// Numero de indices de animacion validos: numAnim + 1 (0..=numAnim).
    ///
    /// ScummVM descarta anim > _numAnim, asi que numAnim **es** un indice
    /// valido.
    pub fn num_animations(&self) -> usize {
        self.num_anim + 1
    }

    /// Byte de formato (0x58 = 16 colores, 0x59 = 32).
    pub fn format(&self) -> u8 {
        self.format
    }

    /// Bit de mirror del byte de formato.
    pub fn mirror(&self) -> bool {
        self.mirror
    }

    /// Byte de color propio del disfraz (res[6]), el unico dato de paleta en
    /// GF_OLD_BUNDLE.
    pub fn color_index(&self) -> u8 {
        self.color
    }

    /// Byte animCmds[pos] (o None si esta fuera del recurso).
    pub fn anim_cmd(&self, pos: usize) -> Option<u8> {
        self.data.get(self.anim_cmds.checked_add(pos)?).copied()
    }

    /// Tabla de una animacion, o None si anim > numAnim o su desplazamiento
    /// es 0.
    pub fn animation(&self, anim: usize) -> Option<Animation> {
        if anim > self.num_anim {
            return None;
        }
        let mut r = *self.data_offsets.get(anim)?;
        if r == 0 {
            return None;
        }
        let mask = u16le(&self.data, r)?;
        r += 2;

        let mut limbs = [LimbState::Untouched; NUM_LIMBS];
        let mut m: u32 = mask as u32;
        let mut i = 0usize;
        // do { ... } while (mask & 0xFFFF): recorre los 16 bits, parando en
        // cuanto los 16 bits bajos quedan a cero.
        loop {
            if m & 0x8000 != 0 {
                let j = *self.data.get(r)? as usize;
                r += 1;
                if j == 0xFF {
                    limbs[i] = LimbState::Disabled;
                } else {
                    let extra = *self.data.get(r)? as usize;
                    r += 1;
                    let cmd = self.anim_cmd(j)?;
                    if cmd == 0x7A {
                        limbs[i] = LimbState::Resume;
                    } else if cmd == 0x79 {
                        limbs[i] = LimbState::Stop;
                    } else {
                        limbs[i] = LimbState::Active(LimbRange {
                            start: j as u16,
                            end: (j + (extra & 0x7F)) as u16,
                            hold: extra & 0x80 != 0,
                        });
                    }
                }
            }
            i += 1;
            m <<= 1;
            if m & 0xFFFF == 0 || i >= NUM_LIMBS {
                break;
            }
        }
        Some(Animation { mask, limbs })
    }

    /// Numero de frames del ciclo de una animacion (0 si no tiene
    /// extremidades activas o la animacion no existe).
    pub fn anim_frame_count(&self, anim: usize) -> usize {
        self.animation(anim).map(|a| a.frame_count()).unwrap_or(0)
    }

    /// Construye la tabla de remapeo de 16 entradas que usa el renderizador
    /// (ClassicCostumeRenderer::setPalette, rama GF_OLD_BUNDLE + version == 2
    /// en EGA) a partir de Actor::_palette.
    /// ClassicCostumeRenderer::setPalette con las luces de la sala: si no
    /// incluyen LIGHTMODE_actor_use_colors (sala a oscuras), el actor se
    /// dibuja como silueta: todo color 8 y el 12 a negro.
    pub fn remap_lights(&self, actor_palette: &[u8; 16], use_colors: bool) -> [u8; 16] {
        if use_colors {
            return self.remap(actor_palette);
        }
        let mut p = [8u8; 16];
        p[12] = 0;
        let base = p[0];
        p[(self.color & 0x0F) as usize] = base;
        p
    }

    pub fn remap(&self, actor_palette: &[u8; 16]) -> [u8; 16] {
        let mut p = *actor_palette;
        // if (_vm->_game.version == 2) _palette[12] = 0x0C;
        p[12] = 0x0C;
        // _palette[_loaded._palette[0]] = _palette[0];
        // ScummVM indexa sin mascara; aqui se recorta a 0..15 para no salir
        // del array si el byte de color viniera corrupto.
        let base = p[0];
        p[(self.color & 0x0F) as usize] = base;
        p
    }

    /// Dibuja el frame 'frame' de la animacion 'anim' (sin estado previo).
    ///
    /// * anim: indice de animacion, es decir newDirToOldDir(facing) + chore * 4
    ///   (ver anim_index).
    /// * frame: numero de pasos de increaseAnims aplicados desde el estado
    ///   recien decodificado de anim.
    /// * x, y: pies del actor **en coordenadas de pantalla**
    ///   (ver actor_screen_pos).
    /// * facing: angulo del actor; solo afecta al espejado.
    /// * remap: tabla de 16 entradas de Costume::remap.
    ///
    /// Devuelve None si la animacion no existe o no se dibujo nada.
    ///
    /// Ojo: como el estado por extremidad es acumulativo (ver la doc del
    /// modulo), un personaje completo suele necesitar **dos** animaciones
    /// (cabeza + cuerpo). Para eso esta ActorCostume.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_frame(
        &self,
        dst: &mut Surface,
        anim: usize,
        frame: usize,
        x: i32,
        y: i32,
        facing: i32,
        remap: &[u8; 16],
    ) -> Option<DrawOutcome> {
        let mut state = ActorCostume::new();
        state.start_anim(self, anim);
        for _ in 0..frame {
            state.advance(self);
        }
        state.draw(self, dst, x, y, facing, remap)
    }

    /// Dibuja una sola extremidad en la posicion 'pos' de animCmds.
    ///
    /// x_move/y_move son los acumulados que drawCostume inicializa a
    /// INITIAL_X_MOVE / INITIAL_Y_MOVE; el resultado los devuelve
    /// actualizados para encadenar extremidades.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_limb(
        &self,
        dst: &mut Surface,
        limb: usize,
        pos: usize,
        x: i32,
        y: i32,
        facing: i32,
        remap: &[u8; 16],
        x_move: i32,
        y_move: i32,
    ) -> LimbDraw {
        let idle = LimbDraw { x_move, y_move, bounds: None, pixels: 0, clipped: false };

        let Some(cmd) = self.anim_cmd(pos) else { return idle };
        let code = (cmd & 0x7F) as usize;
        // 0x7B: extremidad sin nada que dibujar.
        if code == 0x7B {
            return idle;
        }
        let Some(frame_ptr) = self.frame_offsets.get(limb).copied() else { return idle };
        let Some(src) = u16le(&self.data, frame_ptr + code * 2).map(|v| v as usize) else {
            return idle;
        };
        // struct CostumeInfo { u16 width, height; i16 relX, relY, moveX, moveY; }
        let Some(width) = u16le(&self.data, src).map(|v| v as i32) else { return idle };
        let Some(height) = u16le(&self.data, src + 2).map(|v| v as i32) else { return idle };
        let Some(rel_x) = i16le(&self.data, src + 4).map(|v| v as i32) else { return idle };
        let Some(rel_y) = i16le(&self.data, src + 6).map(|v| v as i32) else { return idle };
        let Some(move_x) = i16le(&self.data, src + 8).map(|v| v as i32) else { return idle };
        let Some(move_y) = i16le(&self.data, src + 10).map(|v| v as i32) else { return idle };
        let data_at = src + 12;

        let out_x_move = x_move + move_x;
        let out_y_move = y_move - move_y;

        let to_right = new_dir_to_old_dir(facing) != 0 || self.mirror;

        // paintCelByleRLECommon, rama sin escalado.
        let mut x_move_cur = x_move + rel_x;
        let y_move_cur = y_move + rel_y;
        if !to_right {
            x_move_cur = -x_move_cur;
        }
        let cx0 = x + x_move_cur;
        let cy0 = y + y_move_cur;
        let (left, right) = if to_right { (cx0, cx0 + width) } else { (cx0 - width, cx0) };
        let top = cy0;
        let bottom = cy0 + height;

        let bounds = Rect::new(left, top, right, bottom);
        let surface = Rect::surface(dst);

        // if (rect.top >= bounds.bottom || rect.bottom <= bounds.top) return 0;
        if top >= surface.bottom || bottom <= surface.top {
            return LimbDraw { x_move: out_x_move, y_move: out_y_move, ..idle };
        }
        // if (rect.left >= bounds.right || rect.right <= bounds.left) return 0;
        if left >= surface.right || right <= surface.left {
            return LimbDraw { x_move: out_x_move, y_move: out_y_move, ..idle };
        }
        // if (compData.skipWidth <= 0) return 0;
        if width <= 0 || height <= 0 {
            return LimbDraw { x_move: out_x_move, y_move: out_y_move, ..idle };
        }

        // drawFlag de paintCelByleRLECommon: 1 = recortado, 2 = entero.
        let clipped = if to_right {
            if surface.left - cx0 > 0 {
                true
            } else {
                right - surface.right > 0
            }
        } else if right - surface.right > 0 {
            true
        } else {
            (surface.left - 1) - left > 0
        };

        let pixels = self.decode_cel(dst, data_at, cx0, cy0, width, height, to_right, remap);

        let drawn = bounds.intersect(&surface);
        LimbDraw {
            x_move: out_x_move,
            y_move: out_y_move,
            bounds: if drawn.is_empty() { None } else { Some(drawn) },
            pixels,
            clipped,
        }
    }

    /// byleRLEDecode sin z-buffer ni sombras: la celda esta codificada por
    /// columnas; cada byte es (color << 4) | run, y si run queda a cero se lee
    /// un byte extra con la longitud. El indice de color 0 es transparente.
    #[allow(clippy::too_many_arguments)]
    fn decode_cel(
        &self,
        dst: &mut Surface,
        mut p: usize,
        cx0: i32,
        cy0: i32,
        width: i32,
        height: i32,
        to_right: bool,
        remap: &[u8; 16],
    ) -> u32 {
        let step = if to_right { 1 } else { -1 };
        let mut cx = cx0;
        let mut cy = cy0;
        let mut col_height = height;
        let mut skip_width = width;
        let mut pixels = 0u32;

        loop {
            let Some(&b0) = self.data.get(p) else { return pixels };
            p += 1;
            let color = (b0 >> 4) as usize;
            // len es un byte en C: si el byte extra es 0, --len da 255.
            let mut len: u8 = b0 & 0x0F;
            if len == 0 {
                let Some(&b1) = self.data.get(p) else { return pixels };
                p += 1;
                len = b1;
            }

            loop {
                if color != 0 && cy >= 0 && cy < dst.h && cx >= 0 && cx < dst.w {
                    dst.put(cx, cy, remap[color]);
                    pixels += 1;
                }
                cy += 1;
                col_height -= 1;
                if col_height == 0 {
                    skip_width -= 1;
                    if skip_width == 0 {
                        return pixels;
                    }
                    col_height = height;
                    cy = cy0;
                    cx += step;
                    if cx < 0 || cx >= dst.w {
                        return pixels;
                    }
                }
                len = len.wrapping_sub(1);
                if len == 0 {
                    break;
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Estado de actor
// ---------------------------------------------------------------------------

/// Estado de disfraz de un actor: el CostumeData de actor.h.
///
/// Es **acumulativo por extremidad**: start_anim solo toca las extremidades
/// que aparecen en la mascara de la animacion, y draw dibuja las 16.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActorCostume {
    curpos: [u16; NUM_LIMBS],
    start: [u16; NUM_LIMBS],
    end: [u16; NUM_LIMBS],
    /// Indice de animacion con el que se decodifico cada extremidad
    /// (CostumeData::frame).
    frame: [u16; NUM_LIMBS],
    /// Bits de extremidades paradas (comando 0x79 / 0x7A).
    stopped: u16,
    /// Actor::_frame: coreografia actual.
    chore: u16,
    /// CostumeData::animCounter (comando 0x7C).
    pub anim_counter: u16,
    /// CostumeData::soundCounter (comando 0x78 y bit 7 de animCmds).
    pub sound_counter: u8,
}

impl Default for ActorCostume {
    fn default() -> Self {
        ActorCostume::new()
    }
}

impl ActorCostume {
    /// Estado vacio: ninguna extremidad dibuja.
    pub fn new() -> ActorCostume {
        ActorCostume {
            curpos: [0xFFFF; NUM_LIMBS],
            start: [0xFFFF; NUM_LIMBS],
            end: [0xFFFF; NUM_LIMBS],
            frame: [0xFFFF; NUM_LIMBS],
            stopped: 0,
            chore: 0,
            anim_counter: 0,
            sound_counter: 0,
        }
    }

    /// CostumeData::reset() (lo que hace Actor::setActorCostume).
    pub fn reset(&mut self) {
        *self = ActorCostume::new();
    }

    /// Serializa el estado (para partidas guardadas).
    pub fn to_words(&self) -> Vec<u16> {
        let mut v = Vec::with_capacity(4 * NUM_LIMBS + 4);
        v.extend_from_slice(&self.curpos);
        v.extend_from_slice(&self.start);
        v.extend_from_slice(&self.end);
        v.extend_from_slice(&self.frame);
        v.push(self.stopped);
        v.push(self.chore);
        v.push(self.anim_counter);
        v.push(self.sound_counter as u16);
        v
    }

    /// Inverso de to_words. Devuelve false si el tamano no cuadra.
    pub fn from_words(&mut self, v: &[u16]) -> bool {
        if v.len() != 4 * NUM_LIMBS + 4 {
            return false;
        }
        self.curpos.copy_from_slice(&v[0..NUM_LIMBS]);
        self.start.copy_from_slice(&v[NUM_LIMBS..2 * NUM_LIMBS]);
        self.end.copy_from_slice(&v[2 * NUM_LIMBS..3 * NUM_LIMBS]);
        self.frame.copy_from_slice(&v[3 * NUM_LIMBS..4 * NUM_LIMBS]);
        let t = &v[4 * NUM_LIMBS..];
        self.stopped = t[0];
        self.chore = t[1];
        self.anim_counter = t[2];
        self.sound_counter = t[3] as u8;
        true
    }

    /// Coreografia actual (Actor::_frame).
    pub fn chore(&self) -> u16 {
        self.chore
    }

    /// Rango actual de una extremidad, o None si no dibuja.
    pub fn limb(&self, limb: usize) -> Option<LimbRange> {
        let cur = *self.curpos.get(limb)?;
        if cur == 0xFFFF || (self.stopped >> limb) & 1 != 0 {
            return None;
        }
        Some(LimbRange {
            start: *self.start.get(limb)?,
            end: *self.end.get(limb)?,
            hold: cur & 0x8000 != 0,
        })
    }

    /// costumeDecodeData con usemask completo (todas las extremidades).
    ///
    /// Solo se actualizan las extremidades cuyo bit esta en la mascara de la
    /// animacion; las demas conservan su curpos (y por tanto se siguen
    /// dibujando).
    pub fn start_anim(&mut self, cost: &Costume, anim: usize) {
        let Some(animation) = cost.animation(anim) else { return };
        for (i, state) in animation.limbs.iter().enumerate() {
            match state {
                LimbState::Untouched => {}
                LimbState::Disabled => {
                    self.curpos[i] = 0xFFFF;
                    self.start[i] = 0;
                    self.frame[i] = anim as u16;
                }
                LimbState::Stop => {
                    self.stopped |= 1 << i;
                }
                LimbState::Resume => {
                    self.stopped &= !(1 << i);
                }
                LimbState::Active(range) => {
                    self.curpos[i] = range.start | if range.hold { 0x8000 } else { 0 };
                    self.start[i] = range.start;
                    self.end[i] = range.end;
                    self.frame[i] = anim as u16;
                }
            }
        }
    }

    /// Actor::startAnimActor(chore): decodifica 'chore' con la direccion
    /// actual y la guarda como coreografia.
    pub fn start_chore(&mut self, cost: &Costume, chore: usize, facing: i32) {
        self.start_anim(cost, anim_index(chore, facing));
        self.chore = chore as u16;
    }

    /// Actor::setDirection para version <= 2.
    ///
    /// Recorre las extremidades ya decodificadas y vuelve a decodificar su
    /// coreografia con la direccion nueva. En la v2 el usemask es siempre
    /// 0xFFFF, asi que cada llamada afecta a todas las extremidades de la
    /// animacion elegida.
    pub fn set_direction(&mut self, cost: &Costume, facing: i32) {
        let old_dir = new_dir_to_old_dir(facing) as u16;
        for i in 0..NUM_LIMBS {
            let vald = self.frame[i];
            if vald == 0xFFFF {
                continue;
            }
            // v1/2 solo saltan la extremidad si coincide direccion **y**
            // coreografia.
            if (vald & 3) == old_dir && (vald >> 2) == self.chore {
                continue;
            }
            let chore = (vald >> 2) as usize;
            self.chore = chore as u16;
            self.start_anim(cost, anim_index(chore, facing));
        }
    }

    /// increaseAnims: avanza un paso todas las extremidades activas.
    ///
    /// Devuelve true si alguna extremidad cambio de frame (lo que en ScummVM
    /// pone _needRedraw).
    pub fn advance(&mut self, cost: &Costume) -> bool {
        let mut changed = false;
        for i in 0..NUM_LIMBS {
            if self.curpos[i] != 0xFFFF {
                changed |= self.advance_limb(cost, i);
            }
        }
        changed
    }

    /// ClassicCostumeLoader::increaseAnim.
    fn advance_limb(&mut self, cost: &Costume, slot: usize) -> bool {
        let cur = self.curpos[slot];
        if cur == 0xFFFF {
            return false;
        }
        let highflag = cur & 0x8000;
        let mut i = (cur & 0x7FFF) as usize;
        let end = self.end[slot] as usize;
        let start = self.start[slot] as usize;

        let Some(cmd0) = cost.anim_cmd(i) else { return false };
        let code = cmd0 & 0x7F;
        if cmd0 & 0x80 != 0 {
            self.sound_counter = self.sound_counter.wrapping_add(1);
        }

        // Tope de iteraciones: continue puede saltar los comandos 0x7C/0x78,
        // y si todos lo fueran el bucle de ScummVM no terminaria.
        let mut guard = end.saturating_sub(start) + 2;
        loop {
            if highflag == 0 {
                let old = i;
                i += 1;
                if old >= end {
                    i = start;
                }
            } else if i != end {
                i += 1;
            }

            let Some(nc) = cost.anim_cmd(i) else { return false };
            if nc == 0x7C {
                self.anim_counter = self.anim_counter.wrapping_add(1);
                if start != end && guard > 0 {
                    guard -= 1;
                    continue;
                }
            } else if nc == 0x78 {
                self.sound_counter = self.sound_counter.wrapping_add(1);
                if start != end && guard > 0 {
                    guard -= 1;
                    continue;
                }
            }

            self.curpos[slot] = (i as u16) | highflag;
            return (nc & 0x7F) != code;
        }
    }

    /// BaseCostumeRenderer::drawCostume: dibuja las 16 extremidades en orden.
    ///
    /// Devuelve None si no se dibujo ningun pixel.
    pub fn draw(
        &self,
        cost: &Costume,
        dst: &mut Surface,
        x: i32,
        y: i32,
        facing: i32,
        remap: &[u8; 16],
    ) -> Option<DrawOutcome> {
        let mut x_move = INITIAL_X_MOVE;
        let mut y_move = INITIAL_Y_MOVE;
        let mut bounds = Rect::default();
        let mut pixels = 0u32;
        let mut clipped = false;
        let mut any = false;

        for limb in 0..NUM_LIMBS {
            let cur = self.curpos[limb];
            if cur == 0xFFFF || (self.stopped >> limb) & 1 != 0 {
                continue;
            }
            let pos = (cur & 0x7FFF) as usize;
            let d = cost.draw_limb(dst, limb, pos, x, y, facing, remap, x_move, y_move);
            x_move = d.x_move;
            y_move = d.y_move;
            pixels += d.pixels;
            clipped |= d.clipped;
            if let Some(b) = d.bounds {
                bounds = bounds.union(&b);
                any = true;
            }
        }

        if !any {
            return None;
        }
        Some(DrawOutcome { bounds, pixels, clipped })
    }
}

// ---------------------------------------------------------------------------
// Utilidades de lectura
// ---------------------------------------------------------------------------

fn u16le(d: &[u8], at: usize) -> Option<u16> {
    let b = d.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

fn i16le(d: &[u8], at: usize) -> Option<i16> {
    u16le(d, at).map(|v| v as i16)
}

pub mod png;

#[cfg(test)]
mod tests;
