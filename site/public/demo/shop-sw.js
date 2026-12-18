const CACHE = "phai-shop-1795135098";
const FILES = ["/demo/shop", "/demo/shop/manifest.webmanifest", "/demo/shop/icon-192.png", "/demo/shop/icon-512.png", "/demo/shop/pkg/shop.js?v=1795135098", "/demo/shop/pkg/shop_bg.wasm?v=1795135098"];
self.addEventListener("install", (e) => {
  e.waitUntil(caches.open(CACHE).then((c) => c.addAll(FILES)).then(() => self.skipWaiting()));
});
self.addEventListener("activate", (e) => {
  e.waitUntil(caches.keys().then((keys) => Promise.all(keys.filter((k) => k !== CACHE).map((k) => caches.delete(k)))).then(() => self.clients.claim()));
});
self.addEventListener("fetch", (e) => {
  if (e.request.method !== "GET") return;
  // The network first, so a new version shows at once; what was kept when there is none.
  e.respondWith(fetch(e.request, { cache: "no-cache" }).then((r) => {
    const copy = r.clone();
    caches.open(CACHE).then((c) => c.put(e.request, copy));
    return r;
  }).catch(() => caches.match(e.request)));
});
