//! Entrada de raton y tactil: verbos, objetos, frase y doSentence.

use crate::engine::Engine;

impl Engine {
    /// Mueve el cursor virtual (coordenadas de pantalla 320x200).
    pub fn mouse_move(&mut self, _x: i32, _y: i32) {}

    /// Boton pulsado (1 = izquierdo, 2 = derecho).
    pub fn mouse_down(&mut self, _x: i32, _y: i32, _button: u32) {}

    /// Boton soltado.
    pub fn mouse_up(&mut self, _x: i32, _y: i32, _button: u32) {}
}
