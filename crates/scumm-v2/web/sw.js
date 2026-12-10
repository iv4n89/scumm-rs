// Modo sin conexion: guarda en la cache del navegador lo que la pagina pide.
// - Datos y musica (data/, music/): de la cache si estan; no cambian.
// - El resto (pagina, scripts, WASM): de la red si hay, para recibir
//   actualizaciones; de la cache si no hay conexion.
// Cada juego tiene su cache (el alcance del service worker es su carpeta).
'use strict';

const CACHE = 'scumm-' + self.registration.scope;

self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', (e) => e.waitUntil(self.clients.claim()));

self.addEventListener('fetch', (e) => {
  const req = e.request;
  if (req.method !== 'GET' || req.headers.has('range')) return;
  const url = new URL(req.url);
  if (url.origin !== self.location.origin) return;
  const fixed = /\/(data|music)\//.test(url.pathname);
  e.respondWith(fixed ? cacheFirst(req) : networkFirst(req));
});

async function cacheFirst(req) {
  const cache = await caches.open(CACHE);
  const hit = await cache.match(req);
  if (hit) return hit;
  const res = await fetch(req);
  if (res.ok) cache.put(req, res.clone());
  return res;
}

async function networkFirst(req) {
  const cache = await caches.open(CACHE);
  try {
    const res = await fetch(req);
    if (res.ok) cache.put(req, res.clone());
    return res;
  } catch (err) {
    const hit = await cache.match(req, { ignoreSearch: true });
    if (hit) return hit;
    throw err;
  }
}
