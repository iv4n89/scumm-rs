# Prompt: portar un juego SCUMM v2 a scumm-rs

Antes, ten a mano los `.LFL` del juego (qué ficheros y dónde: README de
scumm-rs, «Qué hace falta del juego»).

Rellena los campos entre `<...>`, borra las opciones que no apliquen y
manda el bloque de abajo al agente (Claude Code), lanzado desde un clon de
scumm-rs para que encuentre la skill `scumm-port`
(`.claude/skills/scumm-port/`).

Los valores del bloque autorizan de antemano lo que el agente hará solo:
crear repositorios, publicar y hacer push. Revísalos antes de mandarlo.

---

```text
Porta un juego SCUMM v2 al navegador sobre el motor scumm-rs, de principio
a fin y sin preguntarme nada. Usa la skill scumm-port (si no la tienes
cargada, lee .claude/skills/scumm-port/SKILL.md y sus referencias) y sigue
sus fases y reglas.

Juego
- Juego: <Zak McKracken and the Alien Mindbenders>
- Versión que creo que es: <DOS, EGA, v2 "enhanced">   (compruébalo tú)
- Idioma de los datos: <inglés>
- Datos originales (solo lectura, no los modifiques): <ruta a la carpeta
  con 00.LFL … NN.LFL de la versión de DOS, por ejemplo <port>/gamedata/>
- Música opcional: <ninguna | ruta a mp3 y notas de qué suena dónde>

Repositorios
- scumm-rs: <ruta del clon local>. Cambios del motor en una rama
  <port-zak>; <sí | no> puedes hacer merge y push a main cuando todo esté en
  verde (cargo test --workspace y compilación wasm32).
- Port: repositorio nuevo <iv4n89/zak> en <ruta local>.
- ¿Crear el repositorio en GitHub y publicar en Pages? <sí, público | no,
  solo local>
- ¿Publicar los .LFL del juego en el repositorio del port? <sí, asumo los
  derechos | no: va en .gitignore y el README explica cómo ponerlos>

Commits
- Identidad: <nombre> <email>
- Conventional Commits, mensajes en <español>, commits pequeños.
- Coautoría: <sin Co-Authored-By | con la línea de coautor habitual>

Directorio de trabajo temporal (ScummVM de referencia, datos copiados,
capturas): <ruta>. No escribas fuera de ese directorio, de los clones y del
repositorio del port.

Hecho significa:
1. El juego arranca y se juega en Node (tools/play.mjs) al menos hasta
   completar las primeras escenas de un recorrido conocido, y el barrido
   de salas (tools/rooms.mjs) no tiene caídas.
2. Guardar/cargar, saltar escenas con ESC, el menú propio y «Volver atrás»
   funcionan.
3. El port de Maniac Mansion sigue compilando con la versión nueva del
   motor (todo cambio de comportamiento va detrás de GameProfile).
4. Si se autorizó publicar: la web responde en GitHub Pages.

Si los datos no son SCUMM v2 de DOS, no fuerces el port: termina con el
informe de la fase 2 de la skill.

Al acabar, dame el informe final de la skill: URLs, cambios al motor, tabla
de pruebas con su resultado y lo que queda pendiente. No digas que algo
funciona si no lo has comprobado.
```
