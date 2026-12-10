//! Motor SCUMM v2 (Maniac Mansion, Zak McKracken) en Rust/WASM.
//!
//! Cada juego es un port: un crate cdylib que depende de este, registra su
//! perfil con [`game!`] (ver profile.rs) y publica la plantilla web de web/.
//!
//! Derivado del motor de ScummVM (GPL-2.0-or-later); este proyecto mantiene
//! esa licencia.
//!
//! La interfaz con JavaScript es minima y sin wasm-bindgen: el modulo exporta
//! funciones C, y JS escribe los ficheros .LFL directamente en la memoria
//! lineal del modulo y lee de vuelta el framebuffer RGBA.

pub mod actors;
pub mod audio;
pub mod deadends;
pub mod engine;
pub mod kids;
pub mod layout;
pub mod menu;
pub mod hotspots;
pub mod rewind;
pub mod gfx;
pub mod input;
pub mod lfl;
pub mod object;
pub mod opcodes;
pub mod profile;
pub mod render;
pub mod room;
pub mod save;
pub mod script;
pub mod support;
pub mod text;
pub mod vars;

pub use engine::Engine;
pub use profile::{DeadEnd, GameProfile, Language};

// Los tests del propio motor no tienen port que registre un perfil.
#[cfg(test)]
game!(GameProfile::DEFAULT);

use std::cell::RefCell;

use gfx::SCREEN_W;

thread_local! {
    static ENGINE: RefCell<Engine> = RefCell::new(Engine::new());
    /// Buffer temporal donde JS deposita un fichero antes de registrarlo.
    static PENDING: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    /// Ultima cola de eventos de sonido entregada a JS.
    static SOUND_EVENTS: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Reserva len bytes en la memoria del modulo y devuelve su puntero.
/// JS debe escribir ahi el fichero y llamar despues a mm_load_lfl.
#[no_mangle]
pub extern "C" fn mm_alloc(len: usize) -> *mut u8 {
    let mut v = vec![0u8; len];
    let ptr = v.as_mut_ptr();
    PENDING.with(|p| *p.borrow_mut() = v);
    ptr
}

/// Registra el fichero depositado por mm_alloc como num (0 = indice).
#[no_mangle]
pub extern "C" fn mm_load_lfl(num: usize) -> i32 {
    let raw = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
    if raw.is_empty() {
        return -1;
    }
    ENGINE.with(|e| {
        e.borrow_mut().game.set_file(num, lfl::decode(&raw));
    });
    0
}

/// Parsea el indice y las cadenas de recursos. Devuelve 0 si todo cuadra.
#[no_mangle]
pub extern "C" fn mm_init() -> i32 {
    ENGINE.with(|e| if e.borrow_mut().init() { 0 } else { -1 })
}

/// Carga la sala room como sala actual. Devuelve 0 si se pudo.
#[no_mangle]
pub extern "C" fn mm_start_room(room: usize) -> i32 {
    ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        e.camera_x = 0;
        if e.start_room(room) { 0 } else { -1 }
    })
}

/// Avanza un frame del motor (guiones, actores).
#[no_mangle]
pub extern "C" fn mm_tick() {
    ENGINE.with(|e| e.borrow_mut().tick());
}

/// Dibuja el frame y devuelve el puntero al framebuffer RGBA (320x200x4).
#[no_mangle]
pub extern "C" fn mm_render() -> *const u8 {
    ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        e.render_full();
        e.fb.rgba.as_ptr()
    })
}

#[no_mangle]
pub extern "C" fn mm_screen_width() -> usize {
    SCREEN_W
}

#[no_mangle]
pub extern "C" fn mm_screen_height() -> usize {
    ENGINE.with(|e| e.borrow().layout.height as usize)
}

/// Alto de pantalla deseado (200 = 16:10; mas para pantallas altas, ver
/// layout.rs). Devuelve el alto que se usara.
#[no_mangle]
pub extern "C" fn mm_set_screen_height(h: i32) -> i32 {
    ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        if e.layout.height != h {
            e.layout = layout::Layout::new(h);
            let my = e.mouse_y;
            let mx = e.mouse_x;
            e.mouse_move(mx, my);
        }
        e.layout.height
    })
}

/// Anchura de la sala actual (para desplazar la camara).
#[no_mangle]
pub extern "C" fn mm_room_width() -> usize {
    ENGINE.with(|e| e.borrow().room_w)
}

#[no_mangle]
pub extern "C" fn mm_room_height() -> usize {
    ENGINE.with(|e| e.borrow().room_h)
}

/// Longitud del bloque de recurso de una tabla del indice (0 = no existe).
#[no_mangle]
pub extern "C" fn mm_resource_len(kind: usize, id: usize) -> usize {
    ENGINE.with(|e| e.borrow().game.indexed(kind, id).map(|b| b.len()).unwrap_or(0))
}

/// Activa o desactiva el trazado de opcodes (depuracion).
#[no_mangle]
pub extern "C" fn mm_set_trace(on: bool) {
    ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        e.trace_on = on;
        e.trace.clear();
    });
}

/// Puntero al buffer de trazado y numero de bytes.
#[no_mangle]
pub extern "C" fn mm_trace_ptr() -> *const u8 {
    ENGINE.with(|e| e.borrow().trace.as_ptr())
}

#[no_mangle]
pub extern "C" fn mm_trace_len() -> usize {
    ENGINE.with(|e| e.borrow().trace.len())
}

/// Arranca una partida nueva: reinicia el estado y ejecuta el bootscript.
#[no_mangle]
pub extern "C" fn mm_start_game() {
    ENGINE.with(|e| e.borrow_mut().start_game());
}

/// Valor de una variable del motor (depuracion).
#[no_mangle]
pub extern "C" fn mm_var(i: usize) -> i32 {
    ENGINE.with(|e| e.borrow().vars.read(i))
}

// --- depuracion y pruebas (tools/play.mjs) -------------------------------

/// Escribe una variable del juego.
#[no_mangle]
pub extern "C" fn mm_set_var(i: usize, value: i32) {
    ENGINE.with(|e| e.borrow_mut().vars.write(i, value));
}

/// Dueño de un objeto (15 = la sala; actor = en su inventario).
#[no_mangle]
pub extern "C" fn mm_obj_owner(obj: i32) -> i32 {
    ENGINE.with(|e| e.borrow().objs.get_owner(obj) as i32)
}

/// Estado de un objeto (bits: 1 cogible, 2 intocable, 4 cerrado, 8 intrinseco).
#[no_mangle]
pub extern "C" fn mm_obj_state(obj: i32) -> i32 {
    ENGINE.with(|e| e.borrow().objs.get_state(obj) as i32)
}

/// Cambia el estado de un objeto.
#[no_mangle]
pub extern "C" fn mm_set_obj_state(obj: i32, state: i32) {
    ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        e.objs.put_state(obj, state as u8);
    });
}

/// Mete en el inventario del actor un objeto de la sala actual, como el
/// opcode pickupObject. Devuelve 0 si se pudo.
#[no_mangle]
pub extern "C" fn mm_give(obj: i32, actor: i32) -> i32 {
    ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        if !e.add_object_to_inventory(obj) {
            return -1;
        }
        e.objs.put_owner(obj, actor as u8);
        let st = e.objs.get_state(obj)
            | object::K_OBJECT_STATE_INTRINSIC
            | object::K_OBJECT_STATE_UNTOUCHABLE;
        e.objs.put_state(obj, st);
        e.objs.clear_draw_object_queue();
        e.redraw_inventory();
        0
    })
}

/// Depuracion: lleva al ego a la sala `room` en (x, y) y la camara con el,
/// como hace actorFollowCamera tras un putActor. Devuelve 0 si se pudo.
#[no_mangle]
pub extern "C" fn mm_put_ego(room: i32, x: i32, y: i32) -> i32 {
    ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        let ego = e.vars.read(vars::VAR_EGO);
        if ego <= 0 {
            return -1;
        }
        e.put_actor(ego, x, y, room);
        e.actor_follow_camera(ego);
        0
    })
}

/// Sala actual (numero de recurso).
#[no_mangle]
pub extern "C" fn mm_current_room() -> usize {
    ENGINE.with(|e| e.borrow().room)
}

/// Numero de ranuras de guion vivas.
#[no_mangle]
pub extern "C" fn mm_live_scripts() -> usize {
    ENGINE.with(|e| {
        e.borrow()
            .vm
            .slots
            .iter()
            .filter(|s| s.status != crate::script::SS_DEAD)
            .count()
    })
}

/// Posicion X de un actor en unidades gruesas (depuracion).
#[no_mangle]
pub extern "C" fn mm_actor_x(id: usize) -> i32 {
    ENGINE.with(|e| e.borrow().actors.get(id).map(|a| a.x).unwrap_or(0))
}

/// Posicion Y de un actor en unidades gruesas (depuracion).
#[no_mangle]
pub extern "C" fn mm_actor_y(id: usize) -> i32 {
    ENGINE.with(|e| e.borrow().actors.get(id).map(|a| a.y).unwrap_or(0))
}

/// Caja actual de un actor (depuracion).
#[no_mangle]
pub extern "C" fn mm_actor_box(id: usize) -> i32 {
    ENGINE.with(|e| e.borrow().actors.get(id).map(|a| a.walkbox as i32).unwrap_or(-1))
}

/// Sala en la que esta un actor.
#[no_mangle]
pub extern "C" fn mm_actor_room(id: usize) -> i32 {
    ENGINE.with(|e| e.borrow().actors.get(id).map(|a| a.room).unwrap_or(-1))
}

/// Mueve la camara horizontal de la sala actual.
#[no_mangle]
pub extern "C" fn mm_set_camera_x(x: usize) {
    ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        let max = e.room_w.saturating_sub(SCREEN_W);
        e.camera_x = x.min(max);
    });
}

#[no_mangle]
pub extern "C" fn mm_camera_x() -> usize {
    ENGINE.with(|e| e.borrow().camera_x)
}

// --- entrada de raton / tactil ------------------------------------------

/// Mueve el cursor virtual (coordenadas logicas 320x200).
#[no_mangle]
pub extern "C" fn mm_mouse_move(x: i32, y: i32) {
    ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        if e.ui_open() {
            e.ui_mouse_move(x, y);
            return;
        }
        let Some((x, y)) = e.to_virtual(x, y) else { return };
        // Un movimiento real del raton anula el objetivo elegido con Tab.
        e.hotspot = None;
        e.mouse_move(x, y);
    });
}

/// Boton pulsado: 1 = izquierdo, 2 = derecho.
#[no_mangle]
pub extern "C" fn mm_mouse_down(x: i32, y: i32, button: u32) {
    ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        if e.ui_mouse_down(x, y) {
            return;
        }
        if let Some((x, y)) = e.to_virtual(x, y) {
            e.mouse_down(x, y, button);
        }
    });
}

/// Boton soltado.
#[no_mangle]
pub extern "C" fn mm_mouse_up(x: i32, y: i32, button: u32) {
    ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        if e.ui_open() {
            e.ui_mouse_up();
            return;
        }
        // Soltar siempre llega (en un hueco del panel grande, donde estaba).
        let (mx, my) = (e.mouse_x, e.mouse_y);
        let (x, y) = e.to_virtual(x, y).unwrap_or((mx, my));
        e.mouse_up(x, y, button);
    });
}

/// 1 si el juego esta en pausa (barra espaciadora).
#[no_mangle]
pub extern "C" fn mm_paused() -> u32 {
    ENGINE.with(|e| {
        let e = e.borrow();
        (e.paused || e.ui_open()) as u32
    })
}

/// Tecla pulsada: codigo ASCII (27 = ESC) o codigo SCUMM < 0x200.
#[no_mangle]
pub extern "C" fn mm_key(code: u32) {
    ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        if !e.ui_key(code as u16) {
            e.key_down(code as u16);
        }
    });
}

// --- guardar / cargar --------------------------------------------------

/// Guarda el estado actual en el hueco `slot` (0..99). Devuelve 0 si se pudo.
#[no_mangle]
pub extern "C" fn mm_save_state(slot: usize) -> i32 {
    ENGINE.with(|e| if e.borrow_mut().save_state(slot, false) { 0 } else { -1 })
}

/// Carga el hueco `slot`. Devuelve 0 si se pudo.
#[no_mangle]
pub extern "C" fn mm_load_state(slot: usize) -> i32 {
    ENGINE.with(|e| if e.borrow_mut().load_state(slot, false) { 0 } else { -1 })
}

/// Longitud del blob guardado en el hueco `slot` (0 = vacio).
#[no_mangle]
pub extern "C" fn mm_slot_len(slot: usize) -> usize {
    ENGINE.with(|e| {
        e.borrow()
            .save_slots
            .get(slot)
            .and_then(|s| s.as_ref())
            .map(|b| b.len())
            .unwrap_or(0)
    })
}

/// Cuantas veces se ha escrito el hueco `slot` (guardar o mm_slot_set).
/// Cambia aunque la partida nueva mida lo mismo que la anterior.
#[no_mangle]
pub extern "C" fn mm_slot_gen(slot: usize) -> u32 {
    ENGINE.with(|e| e.borrow().slot_writes.get(slot).copied().unwrap_or(0))
}

/// Datos del hueco para la pantalla de partidas: sala (1 byte), miniatura
/// 80x32 en colores EGA y, si la web la ha anadido, la fecha en texto.
#[no_mangle]
pub extern "C" fn mm_slot_meta_len(slot: usize) -> usize {
    ENGINE.with(|e| e.borrow().slot_meta.get(slot).map_or(0, |m| m.len()))
}

#[no_mangle]
pub extern "C" fn mm_slot_meta_ptr(slot: usize) -> *const u8 {
    ENGINE.with(|e| e.borrow().slot_meta.get(slot).map_or(std::ptr::null(), |m| m.as_ptr()))
}

/// Pone los datos del hueco con el blob depositado por mm_alloc (no cuenta
/// como escritura del hueco). Devuelve 0 si se pudo.
#[no_mangle]
pub extern "C" fn mm_slot_meta_set(slot: usize) -> i32 {
    let blob = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
    ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        match e.slot_meta.get_mut(slot) {
            Some(m) => {
                *m = blob;
                0
            }
            None => -1,
        }
    })
}

/// Velocidad del texto: 0 lento, 1 normal, 2 rapido.
#[no_mangle]
pub extern "C" fn mm_text_speed() -> u32 {
    ENGINE.with(|e| e.borrow().text_speed as u32)
}

#[no_mangle]
pub extern "C" fn mm_set_text_speed(v: u32) {
    ENGINE.with(|e| e.borrow_mut().text_speed = v.min(2) as u8);
}

/// Puntero al blob del hueco `slot` (valido hasta la siguiente escritura
/// en ese hueco). JS debe copiarlo imediatamente.
#[no_mangle]
pub extern "C" fn mm_slot_ptr(slot: usize) -> *const u8 {
    ENGINE.with(|e| {
        e.borrow()
            .save_slots
            .get(slot)
            .and_then(|s| s.as_ref())
            .map(|b| b.as_ptr())
            .unwrap_or(std::ptr::null())
    })
}

/// Registra como hueco `slot` el blob depositado por mm_alloc.
/// Devuelve 0 si se pudo.
#[no_mangle]
pub extern "C" fn mm_slot_set(slot: usize) -> i32 {
    let blob = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
    if blob.is_empty() {
        return -1;
    }
    ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        if slot >= e.save_slots.len() {
            return -1;
        }
        e.save_slots[slot] = Some(blob);
        e.slot_writes[slot] = e.slot_writes[slot].wrapping_add(1);
        0
    })
}

// --- sonido --------------------------------------------------------------

/// Cola de eventos de sonido pendientes (se vacia al leerla).
/// Formato de cada registro: [tipo u8][id u16 LE].
/// tipo 1 = empezar, 2 = parar, 3 = parar todos.
#[no_mangle]
pub extern "C" fn mm_sound_events() -> *const u8 {
    ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        let ev = e.audio_poll();
        SOUND_EVENTS.with(|s| {
            let mut s = s.borrow_mut();
            *s = ev;
            s.as_ptr()
        })
    })
}

#[no_mangle]
pub extern "C" fn mm_sound_events_len() -> usize {
    SOUND_EVENTS.with(|s| s.borrow().len())
}

/// Renderiza el sonido `id` a PCM mono i16 a `rate` Hz. Devuelve el numero
/// de muestras (0 si el recurso no existe o no es valido).
#[no_mangle]
pub extern "C" fn mm_render_sound(id: i32, rate: u32) -> usize {
    ENGINE.with(|e| e.borrow_mut().audio_render(id, rate))
}

/// Abre un flujo continuo para un sonido en bucle. Devuelve 1 si se pudo.
#[no_mangle]
pub extern "C" fn mm_sound_stream_open(id: i32, rate: u32) -> u32 {
    ENGINE.with(|e| e.borrow_mut().audio_stream_open(id, rate) as u32)
}

/// Siguientes `n` muestras del flujo en el buffer PCM (mm_sound_pcm_ptr).
#[no_mangle]
pub extern "C" fn mm_sound_stream_read(id: i32, n: usize) -> usize {
    ENGINE.with(|e| e.borrow_mut().audio_stream_read(id, n))
}

/// Cierra el flujo de un sonido.
#[no_mangle]
pub extern "C" fn mm_sound_stream_close(id: i32) {
    ENGINE.with(|e| e.borrow_mut().audio_stream_close(id));
}

/// Puntero al ultimo PCM renderizado (i16 LE mono).
#[no_mangle]
pub extern "C" fn mm_sound_pcm_ptr() -> *const i16 {
    ENGINE.with(|e| e.borrow().audio_pcm_ptr())
}

#[no_mangle]
pub extern "C" fn mm_sound_pcm_len() -> usize {
    ENGINE.with(|e| e.borrow().audio_pcm_len())
}

/// Informacion del sonido `id`: bit 0 = es musica, bit 1 = se repite en bucle,
/// bit 2 = el recurso existe y se puede renderizar.
#[no_mangle]
pub extern "C" fn mm_sound_info(id: i32) -> u32 {
    ENGINE.with(|e| e.borrow_mut().audio_info(id))
}

/// Numero de sonidos que el motor cree en curso.
#[no_mangle]
pub extern "C" fn mm_sounds_running() -> usize {
    ENGINE.with(|e| e.borrow().sounds_running.len())
}

/// Tab (dir 1) / Mayus+Tab (dir -1): siguiente objetivo en pantalla.
/// Devuelve 1 si hay alguno.
#[no_mangle]
pub extern "C" fn mm_hotspot(dir: i32) -> i32 {
    ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        if e.ui_open() {
            return 0;
        }
        e.hotspot_step(dir) as i32
    })
}

/// Enter: clic en el objetivo elegido con Tab. Devuelve 1 si lo habia.
#[no_mangle]
pub extern "C" fn mm_hotspot_click() -> i32 {
    ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        if e.ui_open() {
            return 0;
        }
        e.hotspot_click() as i32
    })
}

/// Muestra u oculta las teclas de los verbos y del inventario.
#[no_mangle]
pub extern "C" fn mm_key_hints(on: u32) {
    ENGINE.with(|e| e.borrow_mut().key_hints = on != 0);
}

/// Ultimo aviso de callejon sin salida (indice de regla), o -1. Se lee una
/// vez.
#[no_mangle]
pub extern "C" fn mm_dead_end() -> i32 {
    ENGINE.with(|e| e.borrow_mut().take_dead_end().map_or(-1, |i| i as i32))
}

thread_local! {
    static REPORT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Prepara el informe de los personajes (kids.rs) y devuelve su longitud;
/// el texto se lee en `mm_report_ptr`.
#[no_mangle]
pub extern "C" fn mm_kids_report() -> usize {
    let r = ENGINE.with(|e| e.borrow().kids_report());
    REPORT.with(|b| {
        *b.borrow_mut() = r;
        b.borrow().len()
    })
}

#[no_mangle]
pub extern "C" fn mm_report_ptr() -> *const u8 {
    REPORT.with(|b| b.borrow().as_ptr())
}

// --- interfaz propia (menu.rs) -------------------------------------------

/// 1 si hay menu, ayuda o panel abiertos (el juego esta detenido).
#[no_mangle]
pub extern "C" fn mm_ui_open() -> u32 {
    ENGINE.with(|e| e.borrow().ui_open() as u32)
}

/// Estado de una opcion de la pagina (menu::UiOption) para el menu.
#[no_mangle]
pub extern "C" fn mm_ui_set(option: usize, on: u32) {
    ENGINE.with(|e| e.borrow_mut().set_ui_option(option, on != 0));
}

/// Siguiente peticion del menu a la pagina (menu::UiAction), o 0.
#[no_mangle]
pub extern "C" fn mm_ui_action() -> i32 {
    ENGINE.with(|e| e.borrow_mut().take_ui_action().map_or(0, |a| a as i32))
}

/// Aviso breve con el texto depositado por mm_alloc (bytes de la fuente
/// del juego, sin tildes).
#[no_mangle]
pub extern "C" fn mm_toast() {
    let text = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
    ENGINE.with(|e| e.borrow_mut().toast(&text));
}
