//! Conversiones de direccion de SCUMM v2.
//!
//! Port de engines/scumm/util.cpp (newDirToOldDir / oldDirToNewDir) y de las
//! tablas de Actor_v2::remapDirection y Actor::updateActorDirection
//! (actor.cpp:1511 y 1544).
//!
//! La v2 maneja dos representaciones a la vez:
//!
//! * "direccion antigua" de 2 bits (0..3), que es la que usan los scripts, las
//!   cajas y el indice de animacion del disfraz;
//! * angulo en grados (0/90/180/270), que es lo que guarda Actor::_facing.

/// oldDirToNewDir (util.cpp): 0..3 -> angulo.
pub fn old_dir_to_new_dir(dir: u8) -> u16 {
    const TABLE: [u16; 4] = [270, 90, 180, 0];
    TABLE[(dir & 3) as usize]
}

/// newDirToOldDir (util.cpp): angulo -> 0..3.
///
/// Los rangos se solapan en 109 y 251; se devuelve el primero que encaja, que
/// es lo que hace el original con su cadena de if.
pub fn new_dir_to_old_dir(dir: u16) -> u8 {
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

/// Actor::updateActorDirection (actor.cpp:1544): un paso de giro hacia
/// _targetFacing. El indice son 2 bits de destino y 2 bits de origen.
pub fn actor_turn_interpolate(target_old_dir: u8, current_old_dir: u8) -> u8 {
    const TABLE: [u8; 16] = [0, 2, 2, 3, 2, 1, 2, 3, 0, 1, 2, 1, 0, 1, 0, 3];
    TABLE[((target_old_dir & 3) | ((current_old_dir & 3) << 2)) as usize]
}

/// Actor_v2::remapDirection (actor.cpp:1511).
///
/// Devuelve el angulo objetivo ya remapeado segun la direccion de la pierna
/// actual (_walkdata.facing) y los 3 bits bajos de las flags de la caja en la
/// que esta el actor (en v2 esos bits son una restriccion de direccion).
///
/// * walking = true usa remapTable2 (el actor esta andando).
/// * walking = false usa remapTable3 (el actor solo gira).
///
/// El original devuelve ademas el bit 0x400, que updateActorDirection usa para
/// saber que tiene que interpolar; aqui se devuelve solo el angulo y el
/// llamante decide.
pub fn remap_direction_v2(
    dir: u16,
    walking: bool,
    leg_facing: u8,
    box_flags: u8,
) -> u16 {
    const REMAP1: [u8; 32] = [
        0x04, 0x01, 0x02, 0x00, 0x01, 0x02, 0x03, 0x00, 0x06, 0x01, 0x03, 0x00, 0x01, 0x02, 0x03,
        0x00, 0x07, 0x00, 0x03, 0x00, 0x01, 0x02, 0x03, 0x00, 0x05, 0x00, 0x02, 0x00, 0x01, 0x02,
        0x03, 0x00,
    ];
    const REMAP2: [u8; 32] = [
        0x00, 0x01, 0x03, 0x02, 0x03, 0x00, 0x02, 0x00, 0x00, 0x01, 0x03, 0x02, 0x01, 0x03, 0x01,
        0x02, 0x00, 0x01, 0x03, 0x02, 0x01, 0x00, 0x02, 0x02, 0x00, 0x01, 0x03, 0x02, 0x03, 0x03,
        0x01, 0x01,
    ];
    const REMAP3: [u8; 32] = [
        0x00, 0x00, 0x02, 0x00, 0x01, 0x03, 0x02, 0x00, 0x01, 0x01, 0x02, 0x00, 0x01, 0x03, 0x02,
        0x00, 0x02, 0x01, 0x02, 0x00, 0x01, 0x03, 0x02, 0x00, 0x03, 0x00, 0x03, 0x00, 0x01, 0x03,
        0x02, 0x00,
    ];

    let old = new_dir_to_old_dir(dir) as usize;
    let flags = (box_flags & 7) as usize;

    if walking {
        let idx1 = (leg_facing as usize & 3) * 8 + flags;
        let idx2 = old * 8 + REMAP1[idx1] as usize;
        old_dir_to_new_dir(REMAP2[idx2])
    } else {
        let idx = old * 8 + flags;
        old_dir_to_new_dir(REMAP3[idx])
    }
}
