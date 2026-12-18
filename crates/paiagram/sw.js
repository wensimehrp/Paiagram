// Web service worker configuration. paiagram.com caches some resources when
// loading the website. See
// https://developer.mozilla.org/en-US/docs/Web/API/Service_Worker_API/Using_Service_Workers
// for details on service workers.
var cacheName = "paiagram-pwa";
var filesToCache = [
    "./",
    "./index.html",
    "./paiagram.js",
    "./paiagram_bg.wasm",
    "./SarasaUiCL-Regular.ttf",
];

/* Start the service worker and cache all of the app's content */
self.addEventListener("install", function (e) {
    e.waitUntil(
        caches.open(cacheName).then(function (cache) {
            return cache.addAll(filesToCache);
        }),
    );
});

/* Serve cached content when offline */
self.addEventListener("fetch", function (e) {
    e.respondWith(
        caches.match(e.request).then(function (response) {
            return response || fetch(e.request);
        }),
    );
});
