import * as THREE from 'three';

const SEV_COLORS = { 1: '#19e3ff', 2: '#2ee6a8', 3: '#ffd23c', 4: '#ff8a1f', 5: '#ff2b3a' };
const ADVISORIES = [
  'SENTINEL ADVISORY: Elevated APT activity against energy and utilities infrastructure',
  'SOC WATCH: Credential stuffing wave observed across financial services portals',
  'INTERCEPT GRID: 46 global sensor nodes reporting nominal telemetry',
  'HUMINT: Ransomware-as-a-service kit pricing down 18% quarter-over-quarter',
  'SIGINT: New C2 infrastructure cluster identified in Eastern Europe',
  'ADVISORY: Patch Tuesday zero-day being actively weaponized within 72 hours of disclosure',
  'WATCH: DDoS-for-hire botnet renting at record capacity for Q4',
  'COUNTER-INTEL: Spear-phishing lures impersonating government e-filing portals',
];

const $ = (id) => document.getElementById(id);

const state = {
  ws: null,
  events: [],
  feedPaused: false,
  filter: 'all',
  stats: null,
  audio: false,
  arcsOn: true,
  autoRotate: true,
  lockEvent: null,
  lockUntil: 0,
  history: [],
};

/* =========================================================
   THREE.JS SCENE
   ========================================================= */
const canvas = $('globe');
const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, powerPreference: 'high-performance' });
renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
renderer.setSize(window.innerWidth, window.innerHeight);
renderer.setClearColor(0x02060b, 1);

const scene = new THREE.Scene();
const camera = new THREE.PerspectiveCamera(38, window.innerWidth / window.innerHeight, 0.1, 300);

const world = new THREE.Group();
scene.add(world);

const cam = { theta: 1.75, phi: 1.18, radius: 3.15, tTheta: 1.75, tPhi: 1.18, tRadius: 3.15 };
let dragging = false;

function latLonToVec3(lat, lon, r) {
  const phi = ((90 - lat) * Math.PI) / 180;
  const theta = ((lon + 180) * Math.PI) / 180;
  return new THREE.Vector3(-r * Math.sin(phi) * Math.cos(theta), r * Math.cos(phi), r * Math.sin(phi) * Math.sin(theta));
}

/* --- lights --- */
scene.add(new THREE.AmbientLight(0x4a8aa6, 1.25));
const sun = new THREE.DirectionalLight(0xaad9ff, 2.0);
sun.position.set(4, 2.2, 3.5);
scene.add(sun);
const rim = new THREE.DirectionalLight(0x1fb6ff, 0.9);
rim.position.set(-4, -1, -3);
scene.add(rim);

/* --- textures --- */
const texLoader = new THREE.TextureLoader();
const earthTex = texLoader.load('/textures/earth_atmos_2048.jpg', (t) => {
  t.colorSpace = THREE.SRGBColorSpace;
  t.anisotropy = renderer.capabilities.getMaxAnisotropy();
});
const lightsTex = texLoader.load('/textures/earth_lights_2048.png', (t) => {
  t.colorSpace = THREE.SRGBColorSpace;
});

/* --- earth --- */
const earthMat = new THREE.MeshPhongMaterial({
  map: earthTex,
  color: 0x6ea5bf,
  emissive: 0xffd9a6,
  emissiveMap: lightsTex,
  emissiveIntensity: 1.45,
  specular: 0x1d6f8c,
  shininess: 12,
});
const earth = new THREE.Mesh(new THREE.SphereGeometry(1, 96, 64), earthMat);
world.add(earth);

/* --- atmosphere glow --- */
const atmoMat = new THREE.ShaderMaterial({
  vertexShader: `
    varying vec3 vNormal;
    varying vec3 vView;
    void main() {
      vec4 mv = modelViewMatrix * vec4(position, 1.0);
      vNormal = normalize(normalMatrix * normal);
      vView = normalize(-mv.xyz);
      gl_Position = projectionMatrix * mv;
    }`,
  fragmentShader: `
    varying vec3 vNormal;
    varying vec3 vView;
    void main() {
      float rim = 1.0 - max(dot(normalize(vNormal), normalize(vView)), 0.0);
      float g = clamp((rim - 0.40) / 0.60, 0.0, 1.0);
      float i = pow(sin(g * 3.14159265), 1.8) * 1.15;
      gl_FragColor = vec4(0.05, 0.46, 1.0, 1.0) * i;
    }`,
  blending: THREE.AdditiveBlending,
  side: THREE.BackSide,
  transparent: true,
  depthWrite: false,
});
world.add(new THREE.Mesh(new THREE.SphereGeometry(1.21, 64, 48), atmoMat));

/* --- graticule (lat/lon grid) --- */
(function buildGraticule() {
  const pts = [];
  const R = 1.003;
  for (let lat = -75; lat <= 75; lat += 15) {
    const p = (lat * Math.PI) / 180;
    const r = Math.cos(p) * R;
    const y = Math.sin(p) * R;
    const segs = 96;
    for (let i = 0; i < segs; i++) {
      const a0 = (i / segs) * Math.PI * 2;
      const a1 = ((i + 1) / segs) * Math.PI * 2;
      pts.push(r * Math.cos(a0), y, r * Math.sin(a0), r * Math.cos(a1), y, r * Math.sin(a1));
    }
  }
  for (let lon = 0; lon < 360; lon += 15) {
    const l = (lon * Math.PI) / 180;
    const segs = 64;
    for (let i = 0; i < segs; i++) {
      const a0 = -Math.PI / 2 + (i / segs) * Math.PI;
      const a1 = -Math.PI / 2 + ((i + 1) / segs) * Math.PI;
      pts.push(R * Math.cos(a0) * Math.cos(l), R * Math.sin(a0), R * Math.cos(a0) * Math.sin(l));
      pts.push(R * Math.cos(a1) * Math.cos(l), R * Math.sin(a1), R * Math.cos(a1) * Math.sin(l));
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.Float32BufferAttribute(pts, 3));
  const m = new THREE.LineBasicMaterial({ color: 0x19e3ff, transparent: true, opacity: 0.07, depthWrite: false });
  world.add(new THREE.LineSegments(g, m));
})();

/* --- starfield --- */
let starField = null;
(function buildStars() {
  const N = 1500;
  const pos = new Float32Array(N * 3);
  const col = new Float32Array(N * 3);
  let seed = 1337;
  const rnd = () => {
    seed = (seed * 1664525 + 1013904223) >>> 0;
    return seed / 4294967296;
  };
  for (let i = 0; i < N; i++) {
    const r = 20 + rnd() * 45;
    const th = rnd() * Math.PI * 2;
    const ph = Math.acos(2 * rnd() - 1);
    pos[i * 3] = r * Math.sin(ph) * Math.cos(th);
    pos[i * 3 + 1] = r * Math.cos(ph);
    pos[i * 3 + 2] = r * Math.sin(ph) * Math.sin(th);
    const b = 0.35 + rnd() * 0.65;
    col[i * 3] = 0.55 * b;
    col[i * 3 + 1] = 0.8 * b;
    col[i * 3 + 2] = 1.0 * b;
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.BufferAttribute(pos, 3));
  g.setAttribute('color', new THREE.BufferAttribute(col, 3));
  const m = new THREE.PointsMaterial({ size: 0.09, vertexColors: true, transparent: true, opacity: 0.8, depthWrite: false, sizeAttenuation: true });
  const stars = new THREE.Points(g, m);
  stars.rotation.z = 0.4;
  scene.add(stars);
  starField = stars;
})();

/* --- orbital rings --- */
const ringMat1 = new THREE.MeshBasicMaterial({ color: 0x19e3ff, transparent: true, opacity: 0.22, blending: THREE.AdditiveBlending, depthWrite: false });
const ringMat2 = new THREE.MeshBasicMaterial({ color: 0x19e3ff, transparent: true, opacity: 0.11, blending: THREE.AdditiveBlending, depthWrite: false });
const orbit1 = new THREE.Mesh(new THREE.TorusGeometry(1.42, 0.0016, 6, 240), ringMat1);
orbit1.rotation.set(1.12, 0.25, 0);
scene.add(orbit1);
const orbit2 = new THREE.Mesh(new THREE.TorusGeometry(1.72, 0.0014, 6, 240), ringMat2);
orbit2.rotation.set(-1.28, 0.5, 0.3);
scene.add(orbit2);

/* --- sprites for packets & pings --- */
function makeGlowTexture() {
  const c = document.createElement('canvas');
  c.width = c.height = 128;
  const ctx = c.getContext('2d');
  const g = ctx.createRadialGradient(64, 64, 0, 64, 64, 64);
  g.addColorStop(0, 'rgba(255,255,255,1)');
  g.addColorStop(0.16, 'rgba(255,255,255,0.9)');
  g.addColorStop(0.42, 'rgba(255,255,255,0.32)');
  g.addColorStop(1, 'rgba(255,255,255,0)');
  ctx.fillStyle = g;
  ctx.fillRect(0, 0, 128, 128);
  const t = new THREE.CanvasTexture(c);
  t.colorSpace = THREE.SRGBColorSpace;
  return t;
}
function makeRingTexture() {
  const c = document.createElement('canvas');
  c.width = c.height = 128;
  const ctx = c.getContext('2d');
  ctx.strokeStyle = 'rgba(255,255,255,0.95)';
  ctx.lineWidth = 5;
  ctx.shadowColor = 'rgba(255,255,255,0.9)';
  ctx.shadowBlur = 8;
  ctx.beginPath();
  ctx.arc(64, 64, 50, 0, Math.PI * 2);
  ctx.stroke();
  const t = new THREE.CanvasTexture(c);
  t.colorSpace = THREE.SRGBColorSpace;
  return t;
}
const glowTex = makeGlowTexture();
const ringTex = makeRingTexture();

/* --- attack arcs --- */
const arcs = [];
const MAX_ARCS = 72;

function spawnArc(ev) {
  if (!state.arcsOn) return;
  const sev = ev.sev;
  const colorHex = SEV_COLORS[sev] || SEV_COLORS[3];
  const color = new THREE.Color(colorHex);

  const s = latLonToVec3(ev.source.lat, ev.source.lon, 1.004);
  const d = latLonToVec3(ev.target.lat, ev.target.lon, 1.004);
  const angle = s.angleTo(d);
  const alt = 0.14 + 0.44 * (angle / Math.PI);
  const mid = s.clone().add(d).normalize().multiplyScalar(1 + alt);
  const curve = new THREE.QuadraticBezierCurve3(s, mid, d);

  const radius = sev >= 5 ? 0.0036 : sev === 4 ? 0.0027 : sev === 3 ? 0.002 : 0.0015;
  const segs = 46;
  const geo = new THREE.TubeGeometry(curve, segs, radius, 5, false);
  const mat = new THREE.MeshBasicMaterial({
    color,
    transparent: true,
    opacity: 0,
    blending: THREE.AdditiveBlending,
    depthWrite: false,
  });
  const mesh = new THREE.Mesh(geo, mat);
  world.add(mesh);

  const head = new THREE.Sprite(
    new THREE.SpriteMaterial({ map: glowTex, color, transparent: true, opacity: 1, blending: THREE.AdditiveBlending, depthWrite: false })
  );
  const hs = sev >= 4 ? 0.1 : 0.065;
  head.scale.setScalar(hs);
  head.position.copy(s);
  world.add(head);

  const ping = new THREE.Sprite(
    new THREE.SpriteMaterial({ map: ringTex, color, transparent: true, opacity: 0.9, blending: THREE.AdditiveBlending, depthWrite: false })
  );
  ping.position.copy(s).multiplyScalar(1.002);
  ping.scale.setScalar(0.03);
  world.add(ping);

  const now = performance.now() / 1000;
  arcs.push({
    mesh,
    mat,
    geo,
    head,
    ping,
    impact: null,
    curve,
    s,
    d,
    color,
    sev,
    t0: now,
    travel: 0.85 + (angle / Math.PI) * 0.75,
    life: sev >= 5 ? 8.5 : sev >= 4 ? 7.2 : 6.2,
  });

  while (arcs.length > MAX_ARCS) disposeArc(arcs.shift());
}

function disposeArc(a) {
  if (!a) return;
  world.remove(a.mesh, a.head, a.ping);
  if (a.impact) world.remove(a.impact);
  a.geo.dispose();
  a.mat.dispose();
  a.head.material.dispose();
  a.ping.material.dispose();
  if (a.impact) a.impact.material.dispose();
}

function spawnImpact(a) {
  const s = new THREE.Sprite(
    new THREE.SpriteMaterial({ map: ringTex, color: a.color, transparent: true, opacity: 1, blending: THREE.AdditiveBlending, depthWrite: false })
  );
  s.position.copy(a.d).multiplyScalar(1.008);
  s.scale.setScalar(0.04);
  world.add(s);
  a.impact = s;
  a.impactAt = performance.now() / 1000;
}

function updateArcs(now) {
  for (let i = arcs.length - 1; i >= 0; i--) {
    const a = arcs[i];
    const age = now - a.t0;
    if (age > a.life + 0.2) {
      disposeArc(a);
      arcs.splice(i, 1);
      continue;
    }
    const p = Math.min(age / a.travel, 1);
    a.head.position.copy(a.curve.getPoint(p));
    a.head.material.opacity = age < a.travel ? 1 : Math.max(0, 1 - (age - a.travel) / 0.3);

    let op = age < 0.22 ? age / 0.22 : 1;
    const fadeStart = a.life - 2.2;
    if (age > fadeStart) op *= Math.max(0, 1 - (age - fadeStart) / 2.2);
    a.mat.opacity = op * (0.62 + 0.2 * Math.sin(age * 5 + a.sev));

    const pa = age / 1.4;
    if (pa < 1) {
      a.ping.scale.setScalar(0.03 + pa * 0.16);
      a.ping.material.opacity = 0.9 * (1 - pa);
    } else {
      a.ping.material.opacity = 0;
    }

    if (p >= 1 && !a.impact) spawnImpact(a);
    if (a.impact) {
      const ia = (now - a.impactAt) / 1.5;
      if (ia < 1) {
        a.impact.scale.setScalar(0.04 + ia * (a.sev >= 4 ? 0.26 : 0.17));
        a.impact.material.opacity = (1 - ia) * 0.95;
      } else {
        a.impact.material.opacity = 0;
      }
    }
  }
}

/* --- camera controls --- */
function updateCamera(dt) {
  if (state.autoRotate && !dragging) cam.tTheta += dt * 0.075;

  cam.theta += (cam.tTheta - cam.theta) * (1 - Math.pow(0.0015, dt));
  cam.phi += (cam.tPhi - cam.phi) * (1 - Math.pow(0.0015, dt));
  cam.radius += (cam.tRadius - cam.radius) * (1 - Math.pow(0.002, dt));

  if (cam.theta > Math.PI * 4) {
    cam.theta -= Math.PI * 2;
    cam.tTheta -= Math.PI * 2;
  }

  const sp = Math.sin(cam.phi);
  camera.position.set(
    cam.radius * sp * Math.sin(cam.theta),
    cam.radius * Math.cos(cam.phi),
    cam.radius * sp * Math.cos(cam.theta)
  );
  camera.lookAt(0, 0, 0);
}

let lastPointer = { x: 0, y: 0 };
canvas.addEventListener('pointerdown', (e) => {
  dragging = true;
  lastPointer = { x: e.clientX, y: e.clientY };
  try {
    canvas.setPointerCapture(e.pointerId);
  } catch (_) {}
});
canvas.addEventListener('pointermove', (e) => {
  if (!dragging) return;
  const dx = e.clientX - lastPointer.x;
  const dy = e.clientY - lastPointer.y;
  lastPointer = { x: e.clientX, y: e.clientY };
  cam.tTheta -= dx * 0.005;
  cam.tPhi = Math.max(0.18, Math.min(Math.PI - 0.18, cam.tPhi - dy * 0.0045));
});
const endDrag = () => {
  dragging = false;
};
canvas.addEventListener('pointerup', endDrag);
canvas.addEventListener('pointercancel', endDrag);
canvas.addEventListener(
  'wheel',
  (e) => {
    e.preventDefault();
    cam.tRadius = Math.max(1.65, Math.min(4.6, cam.tRadius * (1 + e.deltaY * 0.001)));
  },
  { passive: false }
);

function focusLatLon(lat, lon) {
  const phi = ((90 - lat) * Math.PI) / 180;
  let theta = (lon * Math.PI) / 180 + Math.PI / 2;
  const k = Math.round((cam.tTheta - theta) / (Math.PI * 2));
  theta += k * Math.PI * 2;
  cam.tTheta = theta;
  cam.tPhi = Math.max(0.25, Math.min(Math.PI - 0.25, phi));
  setAutoRotate(false);
}

window.addEventListener('resize', () => {
  camera.aspect = window.innerWidth / window.innerHeight;
  camera.updateProjectionMatrix();
  renderer.setSize(window.innerWidth, window.innerHeight);
});

/* =========================================================
   RENDER LOOP
   ========================================================= */
const lockEl = $('lockLabel');
const lockTmp = new THREE.Vector3();
let prevT = performance.now() / 1000;

function frame() {
  requestAnimationFrame(frame);
  const now = performance.now() / 1000;
  const dt = Math.min(now - prevT, 0.05);
  prevT = now;

  updateCamera(dt);
  updateArcs(now);

  if (orbit1) orbit1.rotation.z += dt * 0.12;
  if (orbit2) orbit2.rotation.z -= dt * 0.08;
  if (starField) starField.rotation.y += dt * 0.004;
  earthMat.emissiveIntensity = 1.35 + 0.15 * Math.sin(now * 1.3);

  updateLockLabel(now);
  renderer.render(scene, camera);
}

function updateLockLabel(now) {
  const le = state.lockEvent;
  if (!le || now > state.lockUntil) {
    lockEl.classList.remove('show');
    return;
  }
  lockTmp.copy(latLonToVec3(le.target.lat, le.target.lon, 1.012)).project(camera);
  if (lockTmp.z > 1) {
    lockEl.classList.remove('show');
    return;
  }
  const x = (lockTmp.x * 0.5 + 0.5) * window.innerWidth;
  const y = (-lockTmp.y * 0.5 + 0.5) * window.innerHeight;
  const onScreen = x > 20 && x < window.innerWidth - 20 && y > 70 && y < window.innerHeight - 40;
  if (!onScreen) {
    lockEl.classList.remove('show');
    return;
  }
  lockEl.style.transform = `translate(${Math.round(x + 14)}px, ${Math.round(y - 34)}px)`;
  lockEl.classList.add('show');
}

/* =========================================================
   AUDIO ALERTS
   ========================================================= */
let audioCtx = null;
function beep(sev) {
  if (!state.audio) return;
  try {
    if (!audioCtx) audioCtx = new (window.AudioContext || window.webkitAudioContext)();
    const t = audioCtx.currentTime;
    const tones = sev >= 5 ? [[880, 0], [660, 0.12]] : [[560, 0]];
    for (const [freq, off] of tones) {
      const o = audioCtx.createOscillator();
      const g = audioCtx.createGain();
      o.type = 'triangle';
      o.frequency.value = freq;
      g.gain.setValueAtTime(0.0001, t + off);
      g.gain.exponentialRampToValueAtTime(0.06, t + off + 0.015);
      g.gain.exponentialRampToValueAtTime(0.0001, t + off + 0.14);
      o.connect(g).connect(audioCtx.destination);
      o.start(t + off);
      o.stop(t + off + 0.16);
    }
  } catch (_) {}
}

/* =========================================================
   DATA HANDLING
   ========================================================= */
function handleMessage(msg) {
  if (msg.type === 'hello' || msg.type === 'stats') {
    state.stats = msg.stats;
    renderStats();
  } else if (msg.type === 'event') {
    onEvent(msg.event);
  }
}

function onEvent(ev) {
  state.events.unshift(ev);
  if (state.events.length > 200) state.events.length = 200;

  spawnArc(ev);
  if (ev.sev >= 4) {
    state.lockEvent = ev;
    state.lockUntil = performance.now() / 1000 + 7.5;
    $('lkSev').textContent = `SEV-${ev.sev}`;
    $('lkMain').textContent = `${ev.source.city.toUpperCase()} → ${ev.target.city.toUpperCase()}`;
    $('lkSub').textContent = `${ev.vector.toUpperCase()} // ${ev.sector.toUpperCase()} // ${ev.status}`;
  }
  beep(ev.sev);

  if (!state.feedPaused && matchesFilter(ev)) {
    const feed = $('feed');
    const empty = feed.querySelector('.feed-empty');
    if (empty) empty.remove();
    const row = buildFeedRow(ev, true);
    feed.insertBefore(row, feed.firstChild);
    while (feed.children.length > 60) feed.removeChild(feed.lastChild);
  }
}

function matchesFilter(ev) {
  switch (state.filter) {
    case 'crit':
      return ev.sev >= 4;
    case 'med':
      return ev.sev === 3;
    case 'low':
      return ev.sev <= 2;
    default:
      return true;
  }
}

function utcTime(ts) {
  const d = new Date(ts);
  return d.toISOString().slice(11, 19);
}

function buildFeedRow(ev, animate) {
  const row = document.createElement('div');
  row.className = `feed-row sev${ev.sev}`;
  row.style.setProperty('--sev', SEV_COLORS[ev.sev]);
  row.title = `${ev.mitre} // ${ev.proto}/${ev.port} // ${ev.sip} → ${ev.dip} // confidence ${ev.conf}%${ev.note ? ' // ' + ev.note : ''}${ev.feed ? ' // feed: ' + ev.feed : ''}`;
  if (!animate) row.style.animation = 'none';
  row.innerHTML = `
    <div class="fr-time">${utcTime(ev.ts)}</div>
    <div class="fr-body">
      <div class="fr-line1">
        <span class="fr-sev">S${ev.sev}</span>
        <span class="fr-route">${ev.source.cc} ${esc(ev.source.city)}<span class="arrow">▸</span>${ev.target.cc} ${esc(ev.target.city)}</span>
      </div>
      <div class="fr-line2">
        <span class="fr-vec">${esc(ev.vector)} · ${esc(ev.proto)}/${ev.port}${ev.note ? ' · ' + esc(ev.note) : ev.mb ? ' · ' + (ev.mb >= 1024 ? (ev.mb / 1024).toFixed(1) + ' GB' : ev.mb + ' MB') : ''}</span>
        <span class="fr-status st-${ev.status}">${ev.status}</span>
      </div>
    </div>`;
  row.addEventListener('click', () => {
    focusLatLon(ev.target.lat, ev.target.lon);
    state.lockEvent = ev;
    state.lockUntil = performance.now() / 1000 + 9;
    $('lkSev').textContent = `SEV-${ev.sev}`;
    $('lkMain').textContent = `${ev.source.city.toUpperCase()} → ${ev.target.city.toUpperCase()}`;
    $('lkSub').textContent = `${ev.vector.toUpperCase()} // ${ev.sector.toUpperCase()} // ${ev.status}`;
  });
  return row;
}

function esc(s) {
  return String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
}

function rerenderFeed() {
  const feed = $('feed');
  feed.innerHTML = '';
  const list = state.events.filter(matchesFilter).slice(0, 60);
  if (!list.length) {
    feed.innerHTML = '<div class="feed-empty">NO INTERCEPTS MATCH FILTER</div>';
    return;
  }
  for (const ev of list) feed.appendChild(buildFeedRow(ev, false));
}

/* =========================================================
   STATS UI
   ========================================================= */
function renderStats() {
  const s = state.stats;
  if (!s) return;

  $('stTotal').textContent = Number(s.total).toLocaleString('en-US');
  $('stPerMin').textContent = s.perMin;
  $('stBlocked').textContent = `${Number(s.blockedPct).toFixed(1)}%`;
  $('stActive').textContent = s.active;
  $('feedRate').textContent = `${Number(s.rate).toFixed(1)} ev/s`;

  const box = $('defconBox');
  box.className = `defcon l${s.defcon}`;
  $('defconNum').textContent = s.defcon;
  $('threatTxt').textContent = s.threat;

  drawSpark(s.history || []);

  updateBars($('vectorBars'), (s.vectors || []).map((v) => ({ key: v.n, name: v.n, count: v.c })));
  updateBars($('sectorBars'), (s.sectors || []).map((v) => ({ key: v.n, name: v.n, count: v.c })));
  updateBars($('targetBars'), (s.targets || []).map((v) => ({ key: v.cc, name: v.name, badge: v.cc, count: v.c })));
  updateBars($('sourceBars'), (s.sources || []).map((v) => ({ key: v.cc, name: v.name, badge: v.cc, count: v.c })));
  updateSourceUi();
}

function updateBars(container, items) {
  const max = Math.max(1, ...items.map((i) => i.count));
  const existing = new Map();
  for (const el of Array.from(container.children)) existing.set(el.dataset.key, el);

  const frag = document.createDocumentFragment();
  const keep = new Set();
  for (const it of items) {
    keep.add(it.key);
    let row = existing.get(it.key);
    if (!row) {
      row = document.createElement('div');
      row.className = 'bar-row';
      row.dataset.key = it.key;
      row.innerHTML = `<div class="bar-top"><span class="bar-name"></span><span class="bar-count"></span></div><div class="bar-track"><div class="bar-fill"></div></div>`;
    }
    const nm = row.querySelector('.bar-name');
    const cc = it.badge ? `<span class="cc">${esc(it.badge)}</span>` : '';
    nm.innerHTML = `${cc}${esc(it.name)}`;
    row.querySelector('.bar-count').textContent = Number(it.count).toLocaleString('en-US');
    const pct = Math.max(3, Math.round((it.count / max) * 100));
    const fill = row.querySelector('.bar-fill');
    if (fill.dataset.pct !== String(pct)) {
      fill.dataset.pct = String(pct);
      requestAnimationFrame(() => {
        fill.style.width = pct + '%';
      });
    } else {
      fill.style.width = pct + '%';
    }
    frag.appendChild(row);
  }
  for (const [k, el] of existing) {
    if (!keep.has(k)) el.remove();
  }
  container.appendChild(frag);
}

function drawSpark(history) {
  const cv = $('spark');
  const ctx = cv.getContext('2d');
  const W = cv.width;
  const H = cv.height;
  ctx.clearRect(0, 0, W, H);
  const data = history.slice(-60);
  const peak = Math.max(1, ...data);
  $('sparkPeak').textContent = peak;
  $('sparkNow').textContent = data.length ? data[data.length - 1] : 0;

  ctx.strokeStyle = 'rgba(25,227,255,0.12)';
  ctx.lineWidth = 1;
  for (let y = 1; y < 4; y++) {
    const yy = (H / 4) * y + 0.5;
    ctx.beginPath();
    ctx.moveTo(0, yy);
    ctx.lineTo(W, yy);
    ctx.stroke();
  }
  if (data.length < 2) return;
  const pad = 10;
  const step = W / (data.length - 1);
  const yOf = (v) => H - pad - (v / peak) * (H - pad * 2);

  const grad = ctx.createLinearGradient(0, 0, 0, H);
  grad.addColorStop(0, 'rgba(25,227,255,0.42)');
  grad.addColorStop(1, 'rgba(25,227,255,0.02)');
  ctx.beginPath();
  ctx.moveTo(0, H);
  for (let i = 0; i < data.length; i++) ctx.lineTo(i * step, yOf(data[i]));
  ctx.lineTo(W, H);
  ctx.closePath();
  ctx.fillStyle = grad;
  ctx.fill();

  ctx.beginPath();
  for (let i = 0; i < data.length; i++) {
    const x = i * step;
    const y = yOf(data[i]);
    if (i === 0) ctx.moveTo(x, y);
    else ctx.lineTo(x, y);
  }
  ctx.strokeStyle = '#19e3ff';
  ctx.lineWidth = 2.5;
  ctx.shadowColor = 'rgba(25,227,255,0.8)';
  ctx.shadowBlur = 10;
  ctx.stroke();
  ctx.shadowBlur = 0;

  const lastX = (data.length - 1) * step;
  const lastY = yOf(data[data.length - 1]);
  ctx.beginPath();
  ctx.arc(lastX - 3, lastY, 4.5, 0, Math.PI * 2);
  ctx.fillStyle = '#eafcff';
  ctx.shadowColor = '#19e3ff';
  ctx.shadowBlur = 14;
  ctx.fill();
  ctx.shadowBlur = 0;
}

/* =========================================================
   TICKER
   ========================================================= */
function buildTicker() {
  const parts = [];
  const criticals = state.events.filter((e) => e.sev >= 4).slice(0, 4);
  for (const ev of criticals) {
    const cls = ev.sev >= 5 ? 'hot' : 'warn';
    parts.push(
      `<span class="${cls}">${ev.sev >= 5 ? '!!' : '!'} ${ev.status}</span> ${esc(ev.vector)} — ${esc(ev.source.name)} → ${esc(ev.target.name)} (${esc(ev.sector)})`
    );
  }
  const adv = ADVISORIES[(Math.floor(Date.now() / 6000) + criticals.length) % ADVISORIES.length];
  parts.push(adv);
  parts.push('SENTINEL GRID: ALL COLLECTION CHANNELS OPERATIONAL — BUILT BY ASSYAREF.DEV');
  const el = $('tickerMove');
  el.innerHTML = parts.map((p) => `<span>${p}</span>`).join('<span class="sep">//</span>');
  el.classList.remove('run');
  void el.offsetWidth;
  el.classList.add('run');
}

/* =========================================================
   CLOCK
   ========================================================= */
function updateClock() {
  const d = new Date();
  $('clock').textContent = d.toISOString().slice(11, 19);
  const months = ['JAN', 'FEB', 'MAR', 'APR', 'MAY', 'JUN', 'JUL', 'AUG', 'SEP', 'OCT', 'NOV', 'DEC'];
  $('clockDate').textContent = `${String(d.getUTCDate()).padStart(2, '0')} ${months[d.getUTCMonth()]} ${d.getUTCFullYear()}`;
}

/* =========================================================
   CONTROLS
   ========================================================= */
function setAutoRotate(on) {
  state.autoRotate = on;
  $('btnRotate').classList.toggle('active', on);
}

function bindControls() {
  document.querySelectorAll('.chip[data-sev]').forEach((b) => {
    b.addEventListener('click', () => {
      document.querySelectorAll('.chip[data-sev]').forEach((x) => x.classList.remove('active'));
      b.classList.add('active');
      state.filter = b.dataset.sev;
      rerenderFeed();
    });
  });

  $('btnPause').addEventListener('click', () => {
    state.feedPaused = !state.feedPaused;
    $('btnPause').classList.toggle('active', state.feedPaused);
    $('btnPause').textContent = state.feedPaused ? 'RESUME' : 'PAUSE';
    $('feed').classList.toggle('paused', state.feedPaused);
    if (!state.feedPaused) rerenderFeed();
  });

  $('btnRotate').addEventListener('click', () => setAutoRotate(!state.autoRotate));

  $('btnArcs').addEventListener('click', () => {
    state.arcsOn = !state.arcsOn;
    $('btnArcs').classList.toggle('active', state.arcsOn);
    if (!state.arcsOn) {
      while (arcs.length) disposeArc(arcs.pop());
    }
  });

  $('btnReset').addEventListener('click', () => {
    cam.tTheta = 1.75 + Math.round((cam.theta - 1.75) / (Math.PI * 2)) * Math.PI * 2;
    cam.tPhi = 1.18;
    cam.tRadius = 3.15;
    setAutoRotate(true);
  });

  $('btnAudio').addEventListener('click', () => {
    state.audio = !state.audio;
    const b = $('btnAudio');
    b.classList.toggle('on', state.audio);
    b.textContent = state.audio ? 'AUDIO ON' : 'AUDIO OFF';
    if (state.audio) beep(3);
  });

  $('btnHistory').addEventListener('click', openHistoryModal);
  $('histClose').addEventListener('click', closeHistoryModal);
  $('historyModal').addEventListener('click', (e) => {
    if (e.target === $('historyModal')) closeHistoryModal();
  });
  window.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && $('historyModal').classList.contains('open')) closeHistoryModal();
  });
  $('histSearch').addEventListener('click', runHistorySearch);
  $('histExport').addEventListener('click', exportHistory);
  $('histClear').addEventListener('click', clearHistory);
}

/* =========================================================
   DATA SOURCE CONFIGURATION
   ========================================================= */
const srcState = { providers: [], countries: [], cfg: null, mode: 'sim', provider: 'feodo', testMsg: null };

function modeHintText() {
  return srcState.mode === 'live'
    ? 'Mode LIVE: event di globe berasal dari feed data nyata penyedia yang dipilih.'
    : 'Mode SIMULATION: event dihasilkan simulator internal (bukan data nyata). Pilih LIVE FEED untuk data nyata.';
}

function selectProvider(id) {
  srcState.provider = id;
  document.querySelectorAll('#provList .prov-card').forEach((el) => el.classList.toggle('selected', el.dataset.provider === id));
  const prov = srcState.providers.find((p) => p.id === id);
  $('keyField').style.display = prov && prov.needsKey ? '' : 'none';
}

function populateSourceModal() {
  const cfg = srcState.cfg || {};
  document.querySelectorAll('#modeSeg button').forEach((b) => b.classList.toggle('active', b.dataset.mode === srcState.mode));
  $('modeHint').textContent = modeHintText();

  const list = $('provList');
  list.innerHTML = '';
  for (const p of srcState.providers) {
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'prov-card' + (p.id === srcState.provider ? ' selected' : '');
    btn.dataset.provider = p.id;
    btn.innerHTML = `<div class="prov-top"><span class="prov-name">${esc(p.name)}</span><span class="prov-org">${esc(p.org)}</span><span class="prov-badge${p.needsKey ? ' key' : ''}">${p.needsKey ? 'API KEY' : 'NO KEY'}</span></div><div class="prov-desc">${esc(p.desc)}</div>`;
    btn.addEventListener('click', () => selectProvider(p.id));
    list.appendChild(btn);
  }
  selectProvider(srcState.provider);

  $('keyHint').textContent = cfg.apiKeySet ? '— tersimpan; kosongkan untuk mempertahankan' : '— daftar gratis di abuseipdb.com';
  $('inpKey').placeholder = cfg.apiKeySet ? '•••••••• (tersimpan — kosongkan untuk mempertahankan)' : 'tempel API key di sini';
  $('inpAbuseKey').placeholder = cfg.abuseKeySet ? '•••••••• (tersimpan — kosongkan untuk mempertahankan)' : 'tempel Auth-Key abuse.ch (opsional)';

  const sel = $('inpTarget');
  if (sel.dataset.built !== String(srcState.countries.length)) {
    sel.innerHTML =
      '<option value="GLOBAL">GLOBAL — target acak seluruh dunia</option>' +
      srcState.countries.map((c) => `<option value="${esc(c.cc)}">${esc(c.cc)} — ${esc(c.name)}</option>`).join('');
    sel.dataset.built = String(srcState.countries.length);
  }
  sel.value = cfg.target || 'GLOBAL';
  $('inpPoll').value = cfg.pollSecs || 30;
  $('inpRate').value = cfg.rate || 1.2;
  $('rateVal').textContent = Number($('inpRate').value).toFixed(1);
  updateSourceStatus();
}

async function loadSourceConfig() {
  try {
    const r = await fetch('/api/config', { cache: 'no-store' });
    const d = await r.json();
    srcState.providers = d.providers || [];
    srcState.countries = d.countries || [];
    srcState.cfg = d.config;
    srcState.mode = d.config.mode;
    srcState.provider = d.config.provider;
    if ($('srcModal').classList.contains('open')) populateSourceModal();
    updateSourceUi();
  } catch (_) {}
}

function openSourceModal() {
  srcState.testMsg = null;
  if (srcState.cfg) {
    srcState.mode = srcState.cfg.mode;
    srcState.provider = srcState.cfg.provider;
  }
  populateSourceModal();
  $('srcModal').classList.add('open');
  $('srcModal').setAttribute('aria-hidden', 'false');
  $('inpKey').value = '';
  $('inpAbuseKey').value = '';
}

function closeSourceModal() {
  $('srcModal').classList.remove('open');
  $('srcModal').setAttribute('aria-hidden', 'true');
}

function showTestMsg(msg, cls) {
  srcState.testMsg = { msg, cls };
  updateSourceStatus();
}

function updateSourceStatus() {
  const el = $('srcStatus');
  if (!el) return;
  if (srcState.testMsg) {
    el.className = `src-status ${srcState.testMsg.cls}`;
    el.textContent = srcState.testMsg.msg;
    return;
  }
  const live = state.stats && state.stats.live;
  if (!live) {
    el.className = 'src-status';
    el.textContent = 'STATUS: menunggu telemetri…';
    return;
  }
  const prov = srcState.providers.find((p) => p.id === live.provider);
  const pname = prov ? prov.name : live.provider || '—';
  if (live.mode !== 'live') {
    el.className = 'src-status';
    el.textContent = 'STATUS AKTIF: SIMULATION — event dihasilkan simulator internal, bukan data nyata. Pilih LIVE FEED lalu APPLY untuk data nyata.';
    return;
  }
  if (live.error) {
    el.className = 'src-status err';
    el.textContent = `STATUS LIVE: ${pname.toUpperCase()} — GAGAL\n${live.error}\nSistem akan mencoba ulang otomatis setiap ${live.poll}s.`;
    return;
  }
  if (live.ok) {
    const t = live.lastFetch ? new Date(live.lastFetch * 1000).toISOString().slice(11, 19) : '—';
    el.className = 'src-status ok';
    el.textContent = `STATUS LIVE: ${pname.toUpperCase()} — OK\n${live.iocs} indikator aktif · ${live.seen} diambil dari feed · sinkron terakhir ${t} UTC · poll ${live.poll}s · ${Number(state.stats.rate).toFixed(1)} ev/s`;
    return;
  }
  if (live.fetching) {
    el.className = 'src-status warn';
    el.textContent = `STATUS LIVE: menghubungi ${pname.toUpperCase()}…`;
    return;
  }
  el.className = 'src-status warn';
  el.textContent = 'STATUS LIVE: menunggu pengambilan data pertama…';
}

function updateSourceUi() {
  const live = state.stats && state.stats.live;
  const isLive = !!(live && live.mode === 'live');
  const prov = live && srcState.providers.find((p) => p.id === live.provider);
  const btn = $('btnSource');
  if (btn) {
    btn.textContent = isLive ? (live.error ? 'SOURCE: LIVE !' : 'SOURCE: LIVE') : 'SOURCE: SIM';
    btn.classList.toggle('on', isLive && !live.error);
    btn.style.color = isLive && live.error ? '#ff8e98' : '';
    btn.title = isLive ? `Live feed: ${prov ? prov.name : live.provider}${live.error ? ' — error: ' + live.error : ''}` : 'Data source: simulation (klik untuk mengatur data nyata)';
  }
  const st = $('srcTxt');
  if (st) {
    st.textContent = isLive ? `LIVE/${(live.provider || '').toUpperCase()}` : 'SIM';
    st.style.color = isLive ? (live.error ? '#ff8e98' : 'var(--amber)') : '';
  }
  if ($('srcModal') && $('srcModal').classList.contains('open')) updateSourceStatus();
}

async function testSourceConnection() {
  const btn = $('btnTest');
  btn.disabled = true;
  btn.textContent = 'TESTING…';
  const prov = srcState.providers.find((p) => p.id === srcState.provider);
  const payload = { provider: srcState.provider };
  const k = $('inpKey').value.trim();
  if (k) payload.apiKey = k;
  try {
    const r = await fetch('/api/test', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(payload) });
    const d = await r.json();
    if (d.ok) {
      const lines = (d.sample || []).map((s) => `  • ${s.ip}:${s.port} [${s.cc}] ${s.vector} — ${s.note}`);
      showTestMsg(`KONEKSI BERHASIL — ${d.count} indikator dari ${prov ? prov.name : d.provider}\n${lines.join('\n')}`, 'ok');
    } else {
      showTestMsg(`KONEKSI GAGAL — ${d.error || 'unknown error'}`, 'err');
    }
  } catch (_) {
    showTestMsg('KONEKSI GAGAL — tidak dapat menghubungi server', 'err');
  } finally {
    btn.disabled = false;
    btn.textContent = 'TEST CONNECTION';
  }
}

async function applySourceConfig() {
  const btn = $('btnApply');
  btn.disabled = true;
  btn.textContent = 'APPLYING…';
  const payload = {
    mode: srcState.mode,
    provider: srcState.provider,
    pollSecs: Number($('inpPoll').value) || 30,
    target: $('inpTarget').value || 'GLOBAL',
    rate: Number($('inpRate').value) || 1.2,
  };
  const k = $('inpKey').value.trim();
  if (k) payload.apiKey = k;
  const ak = $('inpAbuseKey').value.trim();
  if (ak) payload.abuseKey = ak;
  try {
    const r = await fetch('/api/config', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(payload) });
    const d = await r.json();
    if (!d.ok) {
      showTestMsg(`GAGAL: ${d.error || 'unknown error'}`, 'err');
      return;
    }
    srcState.cfg = d.config;
    srcState.mode = d.config.mode;
    srcState.provider = d.config.provider;
    srcState.testMsg = null;
    closeSourceModal();
    highlightSourceUi();
  } catch (_) {
    showTestMsg('GAGAL: tidak dapat menghubungi server', 'err');
  } finally {
    btn.disabled = false;
    btn.textContent = 'APPLY & ACTIVATE';
  }
}

function highlightSourceUi() {
  updateSourceUi();
  const btn = $('btnSource');
  btn.classList.add('flash');
  setTimeout(() => btn.classList.remove('flash'), 1200);
}

function bindSourceControls() {
  $('btnSource').addEventListener('click', openSourceModal);
  $('srcClose').addEventListener('click', closeSourceModal);
  $('srcModal').addEventListener('click', (e) => {
    if (e.target === $('srcModal')) closeSourceModal();
  });
  window.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && $('srcModal').classList.contains('open')) closeSourceModal();
  });
  document.querySelectorAll('#modeSeg button').forEach((b) => {
    b.addEventListener('click', () => {
      srcState.mode = b.dataset.mode;
      document.querySelectorAll('#modeSeg button').forEach((x) => x.classList.toggle('active', x === b));
      $('modeHint').textContent = modeHintText();
      srcState.testMsg = null;
      updateSourceStatus();
    });
  });
  $('inpRate').addEventListener('input', () => {
    $('rateVal').textContent = Number($('inpRate').value).toFixed(1);
  });
  $('btnTest').addEventListener('click', testSourceConnection);
  $('btnApply').addEventListener('click', applySourceConfig);
}

/* =========================================================
   TRACE / IOC LOOKUP
   ========================================================= */
const traceState = { busy: false };

function showTrace(html, show) {
  const el = $('traceResult');
  if (html != null) el.innerHTML = html;
  el.classList.toggle('show', !!show);
}

function closeTrace() {
  showTrace(null, false);
}

function bindTraceControls() {
  $('traceBar').addEventListener('submit', (e) => {
    e.preventDefault();
    runTrace($('traceInput').value);
  });
}

async function runTrace(input) {
  const q = String(input || '').trim();
  if (!q || traceState.busy) return;
  traceState.busy = true;
  const btn = $('traceBtn');
  btn.disabled = true;
  btn.textContent = '…';
  showTrace(`<div class="tr-loading">ANALYZING ${esc(q.toUpperCase())} — querying threat intelligence sources…</div>`, true);
  try {
    const r = await fetch('/api/lookup', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ input: q }) });
    const d = await r.json();
    renderTrace(d);
    if (d.ok && d.plot) plotLookup(d);
  } catch (_) {
    showTrace('<div class="tr-error">Lookup gagal: tidak dapat menghubungi server SENTINEL.</div><div class="tr-foot">Pastikan server masih berjalan lalu coba lagi.</div>', true);
  } finally {
    traceState.busy = false;
    btn.disabled = false;
    btn.textContent = 'ANALYZE';
  }
}

function renderTrace(d) {
  if (!d || !d.ok) {
    const err = (d && d.error) || 'Input tidak valid.';
    showTrace(
      `<div class="tr-head"><span class="tr-kind">TRACE</span><span class="tr-target">${esc(d && d.input ? d.input : 'ERROR')}</span><button type="button" class="tr-close" id="trClose" title="Close">✕</button></div><div class="tr-error">${esc(err)}</div>`,
      true
    );
    const c = $('trClose');
    if (c) c.addEventListener('click', closeTrace);
    return;
  }
  const sev = d.sev || 3;
  const score = Math.max(0, Math.min(100, Number(d.score) || 0));
  const color = SEV_COLORS[sev] || SEV_COLORS[3];
  const srcRows = (d.sources || [])
    .map((s) => {
      const cls = s.error ? 'err' : s.skip ? 'skip' : s.hit ? 'hit' : 'miss';
      const tag = s.error ? 'ERROR' : s.skip ? 'SKIP' : s.hit ? 'HIT' : 'MISS';
      return `<div class="tr-src-row ${cls}"><span class="st">${tag}</span><span class="nm">${esc(s.name)}</span><span class="dt">${esc(s.detail)}</span></div>`;
    })
    .join('');
  const meta = [];
  if (d.ip) meta.push(['IP ADDRESS', d.ip]);
  if (d.host && d.kind !== 'IP') meta.push(['HOST', d.host]);
  if (d.port) meta.push(['PORT', String(d.port)]);
  if (d.country) meta.push(['COUNTRY', `${d.country}${d.cc ? ' (' + d.cc + ')' : ''}${d.city ? ' · ' + d.city : ''}`]);
  if (d.org) meta.push(['NETWORK / ASN', `${d.org}${d.asn ? ' · AS' + d.asn : ''}`]);
  if (d.lat != null && d.lon != null) meta.push(['GEO COORD', `${Number(d.lat).toFixed(3)}, ${Number(d.lon).toFixed(3)}`]);
  const metaHtml = meta.map(([k, v]) => `<div><span>${esc(k)}</span><b>${esc(v)}</b></div>`).join('');
  const recos = (d.recommendations || [])
    .map((r) => {
      const pri = String(r.priority || 'MEDIUM').toLowerCase();
      return `<div class="tr-reco-row p-${pri}"><span class="tr-reco-pri">${esc(r.priority || 'MEDIUM')}</span><span class="tr-reco-txt"><b>${esc(r.title)}</b> <span>— ${esc(r.detail)}</span></span></div>`;
    })
    .join('');
  const recoHtml = recos ? `<div class="tr-reco"><div class="tr-reco-head">REKOMENDASI TINDAK LANJUT</div>${recos}</div>` : '';
  const checked = new Date(((d.checkedAt || Date.now() / 1000) * 1000)).toISOString().slice(11, 19);
  const html = `
    <div class="tr-head"><span class="tr-kind">${esc(d.kind)}</span><span class="tr-target">${esc(d.input)}</span><button type="button" class="tr-close" id="trClose" title="Close">✕</button></div>
    <div class="tr-verdict">
      <span class="tr-badge v${sev}">${esc(d.verdict)}</span>
      <span class="tr-score"><span>THREAT SCORE</span><span class="tr-score-track"><i style="width:${score}%;color:${color}"></i></span><b style="color:${color}">${score}/100</b></span>
    </div>
    ${metaHtml ? `<div class="tr-meta">${metaHtml}</div>` : ''}
    <div class="tr-src">${srcRows}</div>
    ${recoHtml}
    <div class="tr-foot">DNS · ipwho.is (geo) · Feodo Tracker · AbuseIPDB${d.intelChecked ? '' : ' · belum ada sumber reputasi yang menjawab — tambahkan API key / Auth-Key di DATA SOURCE untuk hasil lebih lengkap'} · dicek ${checked} UTC${d.plot ? ' · lokasi dipetakan di globe' : ''}</div>`;
  showTrace(html, true);
  const c = $('trClose');
  if (c) c.addEventListener('click', closeTrace);
}

function plotLookup(d) {
  const pl = d.plot;
  if (!pl) return;
  const sev = d.sev || 3;
  const targets = [
    ['US', 38.9, -77.04, 'United States', 'Washington D.C.'],
    ['GB', 51.51, -0.13, 'United Kingdom', 'London'],
    ['DE', 52.52, 13.4, 'Germany', 'Berlin'],
    ['SG', 1.35, 103.82, 'Singapore', 'Singapore'],
    ['JP', 35.68, 139.69, 'Japan', 'Tokyo'],
    ['ID', -6.21, 106.85, 'Indonesia', 'Jakarta'],
    ['AU', -33.87, 151.21, 'Australia', 'Sydney'],
    ['BR', -15.79, -47.88, 'Brazil', 'Brasilia'],
  ].filter((t) => t[0] !== (pl.cc || ''));
  const t = targets[Math.floor(Math.random() * targets.length)];
  const src = {
    name: pl.country || pl.cc || 'UNKNOWN',
    city: pl.city || pl.country || pl.cc || 'UNKNOWN',
    cc: pl.cc || '??',
    lat: Number(pl.lat),
    lon: Number(pl.lon),
  };
  const dst = { name: t[3], city: t[4], cc: t[0], lat: t[1], lon: t[2] };
  const status = d.verdict === 'MALICIOUS' ? 'ACTIVE' : d.verdict === 'SUSPICIOUS' ? 'MITIGATED' : 'BLOCKED';
  const ev = { sev, status, vector: `TRACE ${d.kind}`, source: src, target: dst };
  spawnArc(ev);
  focusLatLon(src.lat, src.lon);
  state.lockEvent = ev;
  state.lockUntil = performance.now() / 1000 + 10;
  $('lkSev').textContent = `SEV-${sev}`;
  $('lkMain').textContent = `${String(src.city).toUpperCase()} → ${dst.city.toUpperCase()}`;
  $('lkSub').textContent = `TRACE ${d.kind} // ${d.verdict} // ${d.input.length > 46 ? d.input.slice(0, 46) + '…' : d.input}`;
}

/* =========================================================
   MITIGATION RECOMMENDATIONS
   ========================================================= */
const recoState = { items: [], posture: null };

async function loadRecommendations() {
  try {
    const r = await fetch('/api/recommendations', { cache: 'no-store' });
    const d = await r.json();
    recoState.items = d.items || [];
    recoState.posture = d.posture || null;
    renderReco();
    if ($('recoModal').classList.contains('open')) fillRecoModal();
  } catch (_) {}
}

function renderReco() {
  const list = $('recoList');
  if (!list) return;
  const items = recoState.items || [];
  if (!items.length) {
    list.innerHTML = '<div class="reco-empty">MENUNGGU DATA…</div>';
    return;
  }
  list.innerHTML = items
    .slice(0, 4)
    .map((r) => {
      const pri = String(r.priority || 'MEDIUM').toLowerCase();
      return `<div class="reco-row p-${pri}" title="${esc(r.detail)}"><span class="reco-pri">${esc(r.priority || 'MEDIUM')}</span><div class="reco-txt"><div class="reco-title">${esc(r.title)}</div><div class="reco-hint">${esc(r.detail)}</div></div></div>`;
    })
    .join('');
}

function fillRecoModal() {
  const p = recoState.posture;
  $('recoPosture').innerHTML = p
    ? `POSTUR SAAT INI: <b>DEFCON ${esc(String(p.defcon))} — ${esc(String(p.threat))}</b> · ACTIVE ${esc(String(p.active))} · BREACH ${esc(String(p.breaches))} · ${recoState.items.length} rekomendasi`
    : '—';
  $('recoModalBody').innerHTML = (recoState.items || [])
    .map((r) => {
      const pri = String(r.priority || 'MEDIUM').toLowerCase();
      const src = r.source === 'vector' ? 'VEKTOR' : r.source === 'sector' ? 'SEKTOR' : 'POSTUR';
      const meta = [src, r.mitre || '', r.hits ? `${r.hits} hit` : ''].filter(Boolean).join(' · ');
      return `<div class="reco-item p-${pri}"><div class="reco-item-top"><span class="reco-pri">${esc(r.priority || 'MEDIUM')}</span><span class="reco-title">${esc(r.title)}</span><span class="reco-meta">${esc(meta)}</span></div><div class="reco-detail">${esc(r.detail)}</div></div>`;
    })
    .join('');
}

function openRecoModal() {
  fillRecoModal();
  $('recoModal').classList.add('open');
  $('recoModal').setAttribute('aria-hidden', 'false');
}

function closeRecoModal() {
  $('recoModal').classList.remove('open');
  $('recoModal').setAttribute('aria-hidden', 'true');
}

function bindRecoControls() {
  $('btnRecoAll').addEventListener('click', openRecoModal);
  $('recoClose').addEventListener('click', closeRecoModal);
  $('recoModal').addEventListener('click', (e) => {
    if (e.target === $('recoModal')) closeRecoModal();
  });
  window.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && $('recoModal').classList.contains('open')) closeRecoModal();
  });
}

/* =========================================================
   HISTORY SERANGAN (Berdasarkan tanggal & target)
   ========================================================= */
function openHistoryModal() {
  loadHistoryTargets();
  $('historyModal').classList.add('open');
  $('historyModal').setAttribute('aria-hidden', 'false');
  $('histStatus').textContent = '—';
  $('hstWrap').innerHTML = '<div class="hst-empty">PILIH TARGET DAN TANGGAL, LALU KLIK CARI HISTORY</div>';
}

function closeHistoryModal() {
  $('historyModal').classList.remove('open');
  $('historyModal').setAttribute('aria-hidden', 'true');
}

async function loadHistoryTargets() {
  try {
    const r = await fetch('/api/config', { cache: 'no-store' });
    const d = await r.json();
    const countries = d.countries || [];
    const sel = $('histTarget');
    sel.innerHTML = '<option value="GLOBAL">SEMUA NEGARA</option>' +
      countries.map((c) => `<option value="${esc(c.cc)}">${esc(c.cc)} — ${esc(c.name)}</option>`).join('');
  } catch (_) {}
}

async function runHistorySearch() {
  const btn = $('histSearch');
  btn.disabled = true;
  btn.textContent = 'MENCARI…';
  const target = $('histTarget').value === 'GLOBAL' ? '' : $('histTarget').value;
  const date = $('histDate').value;
  const input = $('histInput').value.trim();
  showHistStatus('Mengambil history dari server…', null);
  try {
    const r = await fetch('/api/history', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ target: target || null, date: date || null, input: input || null }),
    });
    const d = await r.json();
    if (!d.ok) {
      showHistStatus('GAGAL: ' + (d.error || 'unknown error'), 'err');
      return;
    }
    state.history = d.events || [];
    renderHistory();
    let info = `DITEMUKAN ${d.count} EVENT`;
    if (date) info += ` PADA ${date}`;
    if (target) info += ` TARGET ${target}`;
    if (input) info += ` COCOK "${esc(input)}"`;
    showHistStatus(info, 'ok');
  } catch (_) {
    showHistStatus('GAGAL: tidak dapat menghubungi server SENTINEL', 'err');
  } finally {
    btn.disabled = false;
    btn.textContent = 'CARI HISTORY';
  }
}

function showHistStatus(msg, cls) {
  const el = $('histStatus');
  el.className = 'src-status' + (cls ? ' ' + cls : '');
  el.textContent = msg;
}

function renderHistory() {
  const wrap = $('hstWrap');
  wrap.innerHTML = '';
  if (!state.history.length) {
    wrap.innerHTML = '<div class="hst-empty">TIDAK ADA EVENT YANG COCOK DENGAN FILTER</div>';
    return;
  }
  for (const ev of state.history) {
    const row = document.createElement('div');
    row.className = `hst-row sev${ev.sev}`;
    row.style.setProperty('--sev', SEV_COLORS[ev.sev] || SEV_COLORS[3]);
    const d = new Date(ev.ts);
    const timeStr = d.toISOString().slice(11, 19);
    const route = `${esc(ev.source.cc)} ${esc(ev.source_city)} ▸ ${esc(ev.target.cc)} ${esc(ev.target_city)}`;
    const ipLine = `${esc(ev.sip)} → ${esc(ev.dip)}`;
    row.innerHTML = `
      <div class="hst-sev">S${ev.sev}</div>
      <div class="hst-time">${timeStr} UTC</div>
      <div class="hst-target" title="${esc(ev.target_name)}">${esc(ev.target_city)} (${esc(ev.target_cc)})</div>
      <div class="hst-route" title="${route}">${route}</div>
      <div class="hst-status">${esc(ev.status)}</div>
      <div class="hst-ip" title="${ipLine}">${ipLine}</div>
      <div class="hst-vector">${esc(ev.vector)}</div>
    `;
    row.title = `${ev.mitre} // ${ev.proto}/${ev.port} // ${ipLine} // ${ev.sector} // confidence ${ev.conf}%`;
    row.addEventListener('click', () => {
      focusLatLon(ev.target_lat, ev.target_lon);
      state.lockEvent = ev;
      state.lockUntil = performance.now() / 1000 + 9;
      $('lkSev').textContent = `SEV-${ev.sev}`;
      $('lkMain').textContent = `${esc(ev.source_city).toUpperCase()} → ${esc(ev.target_city).toUpperCase()}`;
      $('lkSub').textContent = `${esc(ev.vector).toUpperCase()} // ${esc(ev.sector)} // ${esc(ev.status)}`;
    });
    wrap.appendChild(row);
  }
}

function exportHistory() {
  if (!state.history.length) {
    showHistStatus('Tidak ada data untuk diekspor', 'warn');
    return;
  }
  const blob = new Blob([JSON.stringify(state.history, null, 2)], { type: 'application/json' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = `sentinel-history-${new Date().toISOString().slice(0, 10)}.json`;
  a.click();
  URL.revokeObjectURL(url);
  showHistStatus('HISTORY DIEKSPOR KE JSON', 'ok');
}

function clearHistory() {
  state.history = [];
  $('hstWrap').innerHTML = '<div class="hst-empty">HISTORY DIBERSIHKAN</div>';
  showHistStatus('HISTORY DIBERSIHKAN', null);
}

/* =========================================================
   WEBSOCKET
   ========================================================= */
function setLink(on) {
  const el = $('linkState');
  el.classList.toggle('on', on);
  $('linkTxt').textContent = on ? 'UPLINK LIVE' : 'RECONNECTING';
  $('uplinkTxt').textContent = on ? 'LIVE' : 'LOST';
}

function connect() {
  const proto = location.protocol === 'https:' ? 'wss' : 'ws';
  let ws;
  try {
    ws = new WebSocket(`${proto}://${location.host}/ws`);
  } catch (_) {
    setTimeout(connect, 1500);
    return;
  }
  state.ws = ws;
  ws.onopen = () => setLink(true);
  ws.onmessage = (m) => {
    try {
      handleMessage(JSON.parse(m.data));
    } catch (err) {
      console.error('bad message', err);
    }
  };
  ws.onclose = () => {
    setLink(false);
    setTimeout(connect, 1300);
  };
  ws.onerror = () => {
    try {
      ws.close();
    } catch (_) {}
  };
}

/* =========================================================
   BOOT SEQUENCE
   ========================================================= */
async function runBoot() {
  const lines = [
    ['SENTINEL CORE v2.4.1 — BOOT SEQUENCE INITIATED', ''],
    ['LOADING CRYPTOGRAPHIC MODULES ............. [OK]', 'ok'],
    ['ESTABLISHING ENCRYPTED UPLINK ............. [OK]', 'ok'],
    ['AUTHENTICATING OPERATOR // CLEARANCE TS/SCI [OK]', 'ok'],
    ['SYNCING GLOBAL SENSOR GRID (46 NODES) ...... [OK]', 'ok'],
    ['SIGNATURE VERIFIED: ASSYAREF.DEV .......... [OK]', 'ok'],
    ['ACCESS GRANTED — WELCOME, ANALYST', 'accent'],
  ];
  const box = $('bootLines');
  const bar = $('bootBar');
  for (let i = 0; i < lines.length; i++) {
    const div = document.createElement('div');
    div.textContent = lines[i][0];
    if (lines[i][1]) div.className = lines[i][1];
    box.appendChild(div);
    bar.style.width = `${Math.round(((i + 1) / lines.length) * 100)}%`;
    await new Promise((r) => setTimeout(r, i === 0 ? 260 : 300));
  }
  await new Promise((r) => setTimeout(r, 320));
  $('boot').classList.add('done');
}

/* =========================================================
   INIT
   ========================================================= */
bindControls();
bindSourceControls();
bindTraceControls();
bindRecoControls();
loadSourceConfig();
loadRecommendations();
setInterval(loadRecommendations, 6000);
(function handleHash() {
  try {
    const h = new URLSearchParams(location.hash.slice(1));
    if (h.has('source')) setTimeout(() => loadSourceConfig().then(openSourceModal), 2400);
    if (h.has('reco')) setTimeout(() => loadRecommendations().then(openRecoModal), 2400);
    const q = h.get('trace');
    if (q) setTimeout(() => { $('traceInput').value = q; runTrace(q); }, 2600);
  } catch (_) {}
})();
updateClock();
setInterval(updateClock, 250);
setInterval(buildTicker, 6000);
buildTicker();
connect();
requestAnimationFrame(frame);
runBoot();
