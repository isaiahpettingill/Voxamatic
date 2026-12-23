// Publish one complete version of the engine, game and compiler at a time.
const version="4f63763fc13f08f9", key="voxamatic-"+version;
const assets=["./","./index.html","./projects.js?v="+version,"./app.webmanifest","./icon.svg",
  "./voxamatic.js?v="+version,"./voxamatic_bg.wasm?v="+version,"./compiler.js?v="+version];
self.addEventListener("install",e=>e.waitUntil(caches.open(key).then(c=>c.addAll(assets))));
self.addEventListener("activate",e=>e.waitUntil(caches.keys().then(keys=>Promise.all(
  keys.filter(k=>k.startsWith("voxamatic-")&&k!==key).map(k=>caches.delete(k))))));
self.addEventListener("fetch",e=>{
  if(e.request.method!=="GET"||!e.request.url.startsWith(self.registration.scope))return;
  e.respondWith(caches.open(key).then(async c=>(await c.match(e.request))||fetch(e.request)));
});
