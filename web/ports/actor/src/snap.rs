//! Puente hacia el subsistema de disfraces y de dibujado.
//!
//! El Actor de la v2 no dibuja nada por si mismo: en ScummVM el dibujo vive en
//! costume.cpp / base-costume.cpp y el repintado del fondo en gfx.cpp. Este
//! trait es la unica dependencia que el crate de actor tiene con ese mundo, de
//! forma que el crate de disfraces se pueda portar aparte.

/// Lo que el actor necesita del exterior mientras anda.
///
/// * walk_step: avanza un paso de la animacion de caminar y devuelve si la
///   animacion ha terminado. En la v2 el movimiento NO depende de la
///   animacion (Actor_v2::actorWalkStep mueve al actor un paso por fotograma
///   haya o no fotograma de disfraz disponible), asi que el valor devuelto solo
///   se guarda en Actor::anim_finished.
/// * repaint: repintar el fondo bajo el actor. ScummVM marca _needRedraw en
///   cada paso de camino (actor.cpp:685) y dibuja en processActors
///   (actor.cpp:2407) solo si esa marca esta puesta.
/// * speak: mostrar el texto de un actor. Los valores x e y son los
///   desplazamientos _talkPosX/_talkPosY (por defecto 0 y -80), que en
///   ScummVM se suman a la posicion del actor (string.cpp:1074); el integrador
///   es quien hace esa suma.
pub trait WalkSnap {
    fn walk_step(&mut self, actor_id: usize, direction: u8) -> bool;
    fn repaint(&mut self, actor_id: usize);
    fn speak(&mut self, actor_id: usize, x: i32, y: i32, color: u8, text: &[u8]);

    /// startAnimActor: el actor cambia de coreografia (0 = andar, 1 = parado,
    /// 2 = inicio, 4/5 = hablar). Es el equivalente de costumeDecodeData.
    fn anim_start(&mut self, _actor_id: usize, _frame: u8) {}

    /// setDirection: el actor cambia de direccion y hay que elegir la
    /// animacion correspondiente. direction es la direccion v2 (0..3).
    fn facing_changed(&mut self, _actor_id: usize, _direction: u8) {}
}
