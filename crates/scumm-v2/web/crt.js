// Presentacion del fotograma de 320x200 (pixeles cuadrados, lo mas grande
// que quepa) con efecto CRT opcional en WebGL. Sin WebGL se dibuja con
// canvas 2D y sin CRT.
//
// El alto del fotograma puede pasar de 200 (pantalla alta, layout.rs del
// motor); el ancho siempre es 320.
//
// createView(canvas) devuelve:
//   draw(rgba, h)         sube y pinta un fotograma RGBA de 320xh
//   toLogical(cx, cy)     coordenadas de cliente -> pixel logico (o null)
//   setOptions({crt, pixel})
//   hasCrt                si hay WebGL (si no, crt no hace nada)
'use strict';

const VIEW_W = 320;
const VIEW_H_BASE = 200;
let VIEW_H = VIEW_H_BASE;

// Curvatura del tubo: desplaza hacia fuera segun la distancia al centro.
// La misma funcion en el shader y para el raton.
const CURVE_X = 6.0;
const CURVE_Y = 5.0;
function crtCurve(u, v) {
  let x = u * 2 - 1;
  let y = v * 2 - 1;
  const ox = Math.abs(y) / CURVE_X;
  const oy = Math.abs(x) / CURVE_Y;
  x += x * ox * ox;
  y += y * oy * oy;
  return [x * 0.5 + 0.5, y * 0.5 + 0.5];
}

const VERT_SRC = `
attribute vec2 pos;
varying vec2 uv;
void main() {
  uv = vec2(pos.x * 0.5 + 0.5, 0.5 - pos.y * 0.5);
  gl_Position = vec4(pos, 0.0, 1.0);
}`;

const FRAG_SRC = `
precision mediump float;
uniform sampler2D tex;
uniform float crt;
uniform float linePx;   // pixeles de pantalla por linea del juego
uniform float lines;    // lineas del fotograma
varying vec2 uv;

vec2 curve(vec2 p) {
  p = p * 2.0 - 1.0;
  vec2 o = abs(p.yx) / vec2(${CURVE_X.toFixed(1)}, ${CURVE_Y.toFixed(1)});
  p += p * o * o;
  return p * 0.5 + 0.5;
}

void main() {
  if (crt < 0.5) {
    gl_FragColor = vec4(texture2D(tex, uv).rgb, 1.0);
    return;
  }
  vec2 q = curve(uv);
  if (q.x < 0.0 || q.x > 1.0 || q.y < 0.0 || q.y > 1.0) {
    gl_FragColor = vec4(0.0, 0.0, 0.0, 1.0);
    return;
  }
  // Sangrado horizontal leve, como la senal compuesta de un monitor.
  vec2 px = vec2(1.0 / ${VIEW_W}.0, 0.0);
  vec3 col = texture2D(tex, q).rgb * 0.7
           + texture2D(tex, q - px * 0.6).rgb * 0.15
           + texture2D(tex, q + px * 0.6).rgb * 0.15;
  // Lineas de barrido: solo si hay sitio para verlas sin moire.
  float scan = clamp((linePx - 1.5) / 2.0, 0.0, 1.0) * 0.4;
  float line = sin(fract(q.y * lines) * 3.14159);
  col *= 1.0 - scan + scan * line;
  // Mascara de fosforo por columna de pantalla.
  float m = mod(gl_FragCoord.x, 3.0);
  vec3 mask = m < 1.0 ? vec3(1.0, 0.85, 0.85) : m < 2.0 ? vec3(0.85, 1.0, 0.85) : vec3(0.85, 0.85, 1.0);
  col *= mask;
  // Vineta en los bordes del tubo y compensacion de brillo.
  vec2 v = q * (1.0 - q.yx);
  col *= pow(clamp(v.x * v.y * 18.0, 0.0, 1.0), 0.22) * 1.3;
  gl_FragColor = vec4(col, 1.0);
}`;

function createView(canvas) {
  const opts = { crt: false, pixel: false };
  let rect = { x: 0, y: 0, w: VIEW_W, h: VIEW_H };   // area de dibujo en px del lienzo
  let dpr = 1;

  // Ajusta el lienzo al tamano en pantalla y calcula el area de dibujo.
  function layout() {
    dpr = window.devicePixelRatio || 1;
    const cw = Math.max(1, Math.round(canvas.clientWidth * dpr));
    const ch = Math.max(1, Math.round(canvas.clientHeight * dpr));
    if (canvas.width !== cw || canvas.height !== ch) {
      canvas.width = cw;
      canvas.height = ch;
    }
    const aspect = VIEW_W / VIEW_H;
    let w = cw;
    let h = Math.round(w / aspect);
    if (h > ch) {
      h = ch;
      w = Math.round(h * aspect);
    }
    // Pixel exacto: escala entera, todos los pixeles del mismo tamano.
    if (opts.pixel) {
      const k = Math.max(1, Math.floor(Math.min(cw / VIEW_W, ch / VIEW_H)));
      w = VIEW_W * k;
      h = VIEW_H * k;
    }
    rect = { x: Math.floor((cw - w) / 2), y: Math.floor((ch - h) / 2), w, h };
  }

  function toLogical(clientX, clientY) {
    const r = canvas.getBoundingClientRect();
    let u = ((clientX - r.left) * dpr - rect.x) / rect.w;
    let v = ((clientY - r.top) * dpr - rect.y) / rect.h;
    if (opts.crt && gl !== null) [u, v] = crtCurve(u, v);
    const x = Math.floor(u * VIEW_W);
    const y = Math.floor(v * VIEW_H);
    return [Math.max(0, Math.min(VIEW_W - 1, x)), Math.max(0, Math.min(VIEW_H - 1, y))];
  }

  // --- WebGL ---
  const gl = canvas.getContext('webgl', { antialias: false, alpha: false })
    || canvas.getContext('experimental-webgl');
  let uCrt = null;
  let uLinePx = null;
  let uLines = null;
  let texH = 0;
  if (gl !== null) {
    const shader = (type, src) => {
      const s = gl.createShader(type);
      gl.shaderSource(s, src);
      gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s));
      return s;
    };
    const prog = gl.createProgram();
    gl.attachShader(prog, shader(gl.VERTEX_SHADER, VERT_SRC));
    gl.attachShader(prog, shader(gl.FRAGMENT_SHADER, FRAG_SRC));
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(prog));
    gl.useProgram(prog);
    const buf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
    const aPos = gl.getAttribLocation(prog, 'pos');
    gl.enableVertexAttribArray(aPos);
    gl.vertexAttribPointer(aPos, 2, gl.FLOAT, false, 0, 0);
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    uLines = gl.getUniformLocation(prog, 'lines');
    uCrt = gl.getUniformLocation(prog, 'crt');
    uLinePx = gl.getUniformLocation(prog, 'linePx');
  }

  // --- canvas 2D (sin WebGL) ---
  let ctx = null;
  let small = null;
  let smallCtx = null;
  let image = null;
  if (gl === null) {
    ctx = canvas.getContext('2d');
    small = document.createElement('canvas');
    small.width = VIEW_W;
    small.height = VIEW_H;
    smallCtx = small.getContext('2d');
    image = smallCtx.createImageData(VIEW_W, VIEW_H);
  }

  // Alto que tendria el fotograma para llenar el lienzo a todo lo ancho
  // (200 si la pantalla es 16:10 o mas ancha).
  function wantedHeight() {
    const cw = canvas.clientWidth || 1;
    const ch = canvas.clientHeight || 1;
    return Math.max(VIEW_H_BASE, Math.floor(VIEW_W * ch / cw));
  }

  function draw(rgba, h) {
    VIEW_H = h;
    layout();
    if (gl !== null) {
      if (texH !== h) {
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, VIEW_W, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
        texH = h;
      }
      gl.uniform1f(uLines, h);
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.clearColor(0, 0, 0, 1);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.viewport(rect.x, canvas.height - rect.y - rect.h, rect.w, rect.h);
      gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, VIEW_W, VIEW_H, gl.RGBA, gl.UNSIGNED_BYTE, rgba);
      gl.uniform1f(uCrt, opts.crt ? 1 : 0);
      gl.uniform1f(uLinePx, rect.h / VIEW_H);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
      return;
    }
    if (image.height !== h) {
      small.height = h;
      image = smallCtx.createImageData(VIEW_W, h);
    }
    image.data.set(rgba);
    smallCtx.putImageData(image, 0, 0);
    ctx.fillStyle = '#000';
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(small, rect.x, rect.y, rect.w, rect.h);
  }

  function setOptions(o) {
    Object.assign(opts, o);
  }

  return { draw, toLogical, setOptions, wantedHeight, hasCrt: gl !== null };
}
