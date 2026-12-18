// The worker the example app had before 2026-12-18, when it moved from /demo/shop/ to /demo/shop
// (its new worker is /demo/shop-sw.js): a phone that kept the old one is given this, which takes
// itself away, so the old copy it holds no longer answers for the app.
self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (e) => e.waitUntil(self.registration.unregister()));
