#![forbid(unsafe_code)]
//! Cajas de colision (walk boxes) y actor de SCUMM v2 — Maniac Mansion V2
//! (DOS/EGA).
//!
//! Crate hoja, sin dependencias, pensado para compilar a wasm32-unknown-unknown
//! y para integrarse en el motor Rust/WASM del port.
//!
//! # Que porta
//!
//! * boxes.rs — la tabla de cajas y la matriz de caminos de una sala v2, con
//!   getBoxCoordinates, getNextBox, getClosestPtOnBox y el
//!   checkXYInBoxBounds de 4 argumentos que usa la v2.
//! * actor.rs — el actor de la v2: startWalkActor, walkActor,
//!   calcMovementFactor, actorWalkStep, adjustActorPos, putActor y las
//!   conversiones de direccion.
//! * dirs.rs — oldDirToNewDir / newDirToOldDir y las tablas de
//!   remapDirection y de interpolacion de giro.
//! * snap.rs — el trait que aísla el dibujo del disfraz y el repintado.
//!
//! # Que NO porta
//!
//! Todo lo que dibuja: el disfraz (costume.cpp, base-costume.cpp), el
//! repintado del fondo (gfx.cpp), la ordenacion de actores de processActors y
//! los scripts de andar/hablar. Tampoco toca los objetos de sala ni los
//! scripts: de eso se ocupan otros crates.
//!
//! # Unidades
//!
//! Todo en unidades virtuales V12: x en bloques de 8 pixeles, y en bloques de
//! 2 pixeles. Es el espacio en el que ScummVM v2 guarda las cajas y la
//! posicion del actor. Para pasar a pixeles de pantalla, multiplicar por
//! V12_X_MULTIPLIER y V12_Y_MULTIPLIER (o usar WalkBox::to_pixels).

pub mod actor;
pub mod boxes;
pub mod dirs;
pub mod snap;

pub use actor::{Actor, MF_FROZEN, MF_IN_LEG, MF_LAST_LEG, MF_NEW_LEG, MF_TURN, NUM_ACTORS, NUM_LOCAL_OBJECTS};
pub use boxes::{
    AdjustBoxResult, BoxCoords, BoxError, Point, WalkBox, WalkBoxes, K_BOX_IGNORE_SCALE,
    K_BOX_INVISIBLE, K_BOX_LOCKED, K_BOX_PLAYER_ONLY, K_BOX_XFLIP, K_BOX_YFLIP, K_INVALID_BOX,
    SIZEOF_BOX_V2,
};
pub use dirs::{new_dir_to_old_dir, old_dir_to_new_dir};
pub use snap::WalkSnap;

/// V12_X_SHIFT (actor.h:45): la x del actor va en bloques de 8 pixeles.
pub const V12_X_SHIFT: u32 = 3;
/// V12_Y_SHIFT (actor.h:46): la y del actor va en bloques de 2 pixeles.
pub const V12_Y_SHIFT: u32 = 1;
/// V12_X_MULTIPLIER (actor.h:43).
pub const V12_X_MULTIPLIER: i32 = 8;
/// V12_Y_MULTIPLIER (actor.h:44).
pub const V12_Y_MULTIPLIER: i32 = 2;

/// Posicion de un objeto de la v2 en unidades virtuales, que es lo que devuelve
/// ScummEngine::getObjectXYPos para version <= 2 (object.cpp:451-509).
///
/// od.walk_x y od.walk_y vienen en pixeles y se desplazan a la derecha; la
/// direccion del objeto (od.actordir & 3) se convierte a angulo.
pub fn v2_object_pos(walk_x: i32, walk_y: i32, actordir: u8) -> (i32, i32, u16) {
    (walk_x >> V12_X_SHIFT, walk_y >> V12_Y_SHIFT, old_dir_to_new_dir(actordir & 3))
}
