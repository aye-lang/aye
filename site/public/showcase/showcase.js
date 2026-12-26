// Runs the Aye programs of the showcase page. Their sources are in
// site/demos; site/demos/build.sh compiles them to the .wasm files here.

const $ = (id) => document.getElementById(id);
const count = (n) => Math.round(n).toLocaleString('en-US');
const INK = '#eceeed', HOT = '#ff7a4a', COOL = '#7cc7f5';
const calm = matchMedia('(prefers-reduced-motion: reduce)');

const compiled = new Map();
function compile(file) {
  if (!compiled.has(file)) {
    compiled.set(file, fetch(file).then((r) => {
      if (!r.ok) throw new Error(`${file}: ${r.status}`);
      return r.arrayBuffer();
    }).then((bytes) => WebAssembly.compile(bytes)));
  }
  return compiled.get(file);
}

// Starts a program with memory of its own. It can write text, stop, and call
// the functions of Math; it reaches nothing else.
async function start(file, write = () => {}) {
  const module = await compile(file);
  const text = new TextDecoder();
  let memory;
  const env = {
    aye_write: (_, at, length) => write(text.decode(new Uint8Array(memory.buffer, at, length).slice(), { stream: true })),
    aye_abort: () => { throw new Error('the program stopped'); },
    aye_clock: () => performance.now(),
  };
  for (const { name } of WebAssembly.Module.imports(module)) env[name] ??= Math[name];
  const { exports } = await WebAssembly.instantiate(module, { env });
  memory = exports.memory;
  return { ...exports, bytes: (at, length) => new Uint8Array(memory.buffer, at, length) };
}

// Calls `then` once, when `element` comes this close to the window.
function whenNear(element, then, rootMargin = '500px') {
  const near = new IntersectionObserver((seen) => {
    if (seen.some((s) => s.isIntersecting)) { near.disconnect(); then(); }
  }, { rootMargin });
  near.observe(element);
}

// Fits a canvas to its box, for the dots of this screen; its size in CSS
// pixels, or null when it has none yet.
function fit(canvas, height = canvas.clientHeight) {
  const width = canvas.clientWidth, dots = Math.min(devicePixelRatio || 1, 2);
  if (!width || !height) return null;
  canvas.width = Math.round(width * dots);
  canvas.height = Math.round(height * dots);
  const to = canvas.getContext('2d');
  to.setTransform(canvas.width / width, 0, 0, canvas.height / height, 0, 0);
  return { to, width, height };
}

// Follows a pointer that draws on `canvas`. `add` gets each place, from 0 to
// 1 both ways, and whether a line starts there.
function draws(canvas, add, end = () => {}) {
  let id = null;
  const place = (event, starts) => {
    const box = canvas.getBoundingClientRect();
    add((event.clientX - box.left) / box.width, (event.clientY - box.top) / box.height, starts);
  };
  canvas.addEventListener('pointerdown', (event) => {
    if (event.button || id !== null) return;
    id = event.pointerId;
    canvas.setPointerCapture(id);
    place(event, true);
  });
  canvas.addEventListener('pointermove', (event) => {
    if (event.pointerId !== id) return;
    for (const e of event.getCoalescedEvents?.() ?? [event]) place(e, false);
  });
  for (const kind of ['pointerup', 'pointercancel']) {
    canvas.addEventListener(kind, (event) => {
      if (event.pointerId === id) { id = null; end(kind === 'pointercancel'); }
    });
  }
}

// Adds a line through places from 0 to 1 to the path of `to`.
function trace(to, line, width, height) {
  line.forEach(([x, y], i) => to[i ? 'lineTo' : 'moveTo'](x * width, y * height));
  if (line.length === 1) to.lineTo(line[0][0] * width + 0.01, line[0][1] * height);
}

// ---- the wind tunnel

{
  const RATE = 600; // steps a second
  const MOST = 7; // ms that the steps of one frame may take
  const canvas = $('tunnel'), word = $('word'), pause = $('pause'), numbers = $('tunnel-numbers');
  const EDGE = 3; // cells at the edge of the tunnel that are out of view
  const small = document.createElement('canvas'), mask = document.createElement('canvas');
  const face = (size) => `700 ${size}px "Martian Mono", ui-monospace, monospace`;
  let lines = [], program, view, w = 0, h = 0, type;
  let paused = calm.matches, seen = true, asked = false, moved = false;
  let last = 0, owed = 0, cost = 1, done = 0, since = 0, laid = 0;

  // How large the word is and where it stands: a short one leaves the right
  // half to its eddies.
  function place() {
    const { to, width, height } = view, text = word.value;
    to.font = face(100);
    const size = to.measureText(text), up = size.actualBoundingBoxAscent, down = size.actualBoundingBoxDescent;
    const share = text.length > 4 ? 0.8 : width > 2 * height ? 0.5 : 0.62;
    const scale = Math.min(width * share / Math.max(size.width, 1), height * 0.6 / Math.max(up + down, 60));
    const x = Math.min(width * 0.07, (width - size.width * scale) / 2);
    type = { text, font: face(100 * scale), x, y: (height + (up - down) * scale) / 2 };
  }

  // Everything the wind has to go around.
  function solids(to) {
    to.fillStyle = to.strokeStyle = INK;
    to.font = type.font;
    to.fillText(type.text, type.x, type.y);
    to.lineWidth = Math.max(9, view.width / 110);
    to.lineCap = to.lineJoin = 'round';
    to.beginPath();
    for (const line of lines) trace(to, line, view.width, view.height);
    to.stroke();
  }

  function raise() {
    const to = mask.getContext('2d', { willReadFrequently: true });
    to.setTransform(1, 0, 0, 1, 0, 0);
    to.clearRect(0, 0, w, h);
    to.setTransform((w - 2 * EDGE) / view.width, 0, 0, (h - 2 * EDGE) / view.height, EDGE, EDGE);
    solids(to);
    const dots = to.getImageData(0, 0, w, h).data, walls = program.bytes(program.mask(), w * h);
    for (let i = 0; i < w * h; i++) walls[i] = dots[i * 4 + 3];
    program.raise();
  }

  function show() {
    program.paint();
    small.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(program.bytes(program.picture(), w * h * 4)), w, h), 0, 0);
    view.to.imageSmoothingQuality = 'high';
    view.to.drawImage(small, EDGE, EDGE, w - 2 * EDGE, h - 2 * EDGE, 0, 0, view.width, view.height);
    solids(view.to);
  }

  function tick() {
    if (program && !asked && seen && !document.hidden && (moved || !paused)) {
      asked = true;
      requestAnimationFrame(frame);
    }
  }

  function frame(now) {
    asked = false;
    if (moved) { moved = false; raise(); }
    if (!paused) {
      owed = Math.min(owed + Math.min(now - last, 60) * RATE / 1000, 60);
      const steps = Math.max(1, Math.min(Math.floor(owed), Math.floor(MOST / cost)));
      owed = Math.min(owed - steps, 2);
      const from = performance.now();
      program.blow(steps);
      cost += ((performance.now() - from) / steps - cost) * 0.08;
      done += steps;
      if (now - since > 500) {
        if (since) numbers.textContent = `${w} × ${h} cells, ${count(done / (now - since) * 1000)} steps/s, ${(cost * 1e6 / w / h).toFixed(1)} ns/cell`;
        [since, done] = [now, 0];
      }
    }
    last = now;
    show();
    tick();
  }

  // A new window is a new tunnel. Cells are about as many on every screen
  // that is wide enough, so that it runs as fast on a large one.
  async function lay() {
    view = fit(canvas);
    if (!view) return;
    place();
    const cells = Math.min(Math.max(view.width / 2.7, 230), 560);
    const wide = Math.round(cells / 4) * 4 + 2, high = Math.round(view.height * wide / view.width);
    if (program && wide === w && high === h) { moved = true; tick(); return; }
    const mine = ++laid, next = await start('tunnel.wasm');
    if (mine !== laid) return;
    if (!next.start(wide, high)) throw new Error('out of memory');
    [program, w, h, cost, since] = [next, wide, high, 1, 0];
    [small.width, small.height, mask.width, mask.height] = [w, h, w, h];
    raise();
    if (paused) for (let i = 0; i < 30 && mine === laid; i++) { program.blow(100); await new Promise((then) => { setTimeout(then); }); }
    moved = true;
    tick();
  }

  function changed() {
    $('walls').hidden = !lines.length;
    moved = true;
    tick();
  }
  draws(canvas, (x, y, starts) => {
    if (starts) lines.push([]);
    lines.at(-1).push([x, y]);
    changed();
  }, (stopped) => {
    // The finger scrolled the page after all.
    if (stopped && lines.at(-1).length < 6) { lines.pop(); changed(); }
  });
  $('walls').onclick = () => { lines = []; changed(); };
  word.oninput = () => { if (view) { place(); changed(); } };
  word.onkeydown = (event) => { if (event.key === 'Enter') word.blur(); };
  const label = () => { pause.textContent = paused ? 'Play' : 'Pause'; };
  pause.onclick = () => { paused = !paused; [owed, since] = [0, 0]; label(); tick(); };
  label();

  function failed(error) {
    console.error(error);
    numbers.textContent = 'This browser cannot run the wind tunnel.';
    pause.hidden = true;
    if (view) solids(view.to);
  }
  new IntersectionObserver(([entry]) => { seen = entry.isIntersecting; since = 0; tick(); }).observe(canvas);
  document.addEventListener('visibilitychange', () => { since = 0; tick(); });
  document.fonts.load(face(100), 'aye').catch(() => {}).then(() => {
    let wait;
    new ResizeObserver(() => { clearTimeout(wait); wait = setTimeout(() => lay().catch(failed), view ? 150 : 0); }).observe(canvas);
  });
}

// ---- the reader of digits

{
  const DIGITS = 960, STEPS = 2000, LIFT = 255;
  const wall = $('wall'), pad = $('pad'), odds = $('odds');
  let program, digits, asked = false, seen = true, steps = 0, spent = 0, right = 0, guesses = new Uint8Array(DIGITS);
  let written = [], lifted = 0, chosen = null, frames = 0;

  odds.innerHTML = Array.from({ length: 10 }, (_, d) => `<div><i style="height:0"></i>${d}</div>`).join('');

  // The digits as lines in a box from 0 to 1, each in the middle of its box.
  function unpack(bytes) {
    const all = [];
    for (let at = 0; all.length < DIGITS;) {
      const label = bytes[at], pairs = bytes[at + 1], lines = [[]];
      let wide = 0, high = 0;
      for (let i = 0; i < pairs; i++) {
        const x = bytes[at + 2 + 2 * i], y = bytes[at + 3 + 2 * i];
        if (x === LIFT) { lines.push([]); continue; }
        lines.at(-1).push([x / 200, y / 200]);
        wide = Math.max(wide, x / 200);
        high = Math.max(high, y / 200);
      }
      for (const line of lines) for (const p of line) { p[0] += (1 - wide) / 2; p[1] += (1 - high) / 2; }
      all.push({ label, lines });
      at += 2 + 2 * pairs;
    }
    return all;
  }

  function showWall() {
    const across = [60, 48, 40, 32, 30, 24, 20].find((n) => wall.clientWidth / n >= (wall.clientWidth < 480 ? 11 : 14.5)) ?? 20;
    const down = DIGITS / across, side = wall.clientWidth / across;
    wall.style.height = `${side * down}px`;
    const view = fit(wall, side * down);
    if (!view || !digits) return;
    // Grey where it is right and orange where it is wrong; once you have
    // written a digit, all that it reads as that one stand out.
    const paint = new Map();
    digits.forEach(({ label, lines }, i) => {
      const wrong = steps && guesses[i] !== label;
      const color = chosen === null ? (wrong ? HOT : '#8b9295') : guesses[i] !== chosen ? '#363b3e' : wrong ? HOT : COOL;
      if (!paint.has(color)) paint.set(color, []);
      paint.get(color).push([i % across, Math.floor(i / across), lines]);
    });
    view.to.lineWidth = Math.max(side * 0.062, 0.8);
    view.to.lineCap = view.to.lineJoin = 'round';
    for (const [color, some] of paint) {
      view.to.strokeStyle = color;
      view.to.beginPath();
      for (const [column, row, lines] of some) {
        for (const line of lines) trace(view.to, line.map(([x, y]) => [column + 0.17 + x * 0.66, row + 0.17 + y * 0.66]), side, side);
      }
      view.to.stroke();
    }
  }

  function look() {
    right = program.examine();
    guesses = program.bytes(program.guesses(), DIGITS).slice();
    $('right').textContent = `${(right / DIGITS * 100).toFixed(1)}%`;
    $('steps').textContent = count(steps);
    $('step-time').textContent = `${(spent / Math.max(steps, 1)).toFixed(1)} ms`;
    showWall();
  }

  function tick() {
    if (program && !asked && seen && !document.hidden && steps < STEPS) {
      asked = true;
      requestAnimationFrame(frame);
    }
  }

  function frame() {
    asked = false;
    // Slow at first, so that you can watch it learn.
    const most = calm.matches ? 40 : 1 + (steps >> 5), from = performance.now();
    const before = steps;
    while (steps < STEPS && steps - before < most && performance.now() - from < 9) steps = program.learn(1);
    spent += performance.now() - from;
    if (steps >= STEPS || (!calm.matches && ++frames % 3 === 0)) { look(); if (written.length) read(); }
    tick();
  }

  // The visitor's lines as pairs of bytes, the way the program knows digits.
  function read() {
    const pairs = [];
    for (const line of written) {
      if (pairs.length) pairs.push([LIFT, LIFT]);
      let from = null;
      line.forEach(([x, y], i) => {
        const p = [x, y].map((v) => Math.round(Math.min(Math.max(v, 0), 1) * 200));
        if (from && i < line.length - 1 && Math.hypot(p[0] - from[0], p[1] - from[1]) < 5) return;
        pairs.push(p);
        from = p;
      });
    }
    pairs.length = Math.min(pairs.length, 2048);
    program.bytes(program.pad(), pairs.length * 2).set(pairs.flat());
    const guess = program.read(pairs.length);
    const likely = new Float32Array(program.bytes(program.odds(), 40).slice().buffer);
    [...odds.children].forEach((column, d) => {
      column.firstChild.style.height = `${(likely[d] * 100).toFixed(1)}%`;
      column.classList.toggle('top-guess', d === guess);
    });
    if (chosen !== guess) { chosen = guess; showWall(); }
    const sure = Math.floor(likely[guess] * 100), like = guesses.reduce((n, g) => n + (g === guess), 0);
    $('guess').textContent = `It reads a ${guess}${sure < 60 ? ', but it is not sure' : ''}. The wall lights up the ${like} digits that it reads as a ${guess}.`;
  }

  function showPad() {
    const view = fit(pad);
    if (!view) return;
    $('pad-hint').hidden = written.length > 0;
    view.to.strokeStyle = INK;
    view.to.lineWidth = view.width * 0.075;
    view.to.lineCap = view.to.lineJoin = 'round';
    view.to.beginPath();
    for (const line of written) trace(view.to, line, view.width, view.height);
    view.to.stroke();
  }

  draws(pad, (x, y, starts) => {
    if (starts) {
      // After a pause it is a new digit.
      if (performance.now() - lifted > 1300) written = [];
      written.push([]);
    }
    written.at(-1).push([x, y]);
    showPad();
  }, () => { lifted = performance.now(); if (program) read(); });

  function begin() {
    if (!program.start(Math.floor(Math.random() * 2 ** 31))) throw new Error('out of memory');
    [steps, spent, written, chosen] = [0, 0, [], null];
    for (const column of odds.children) { column.firstChild.style.height = 0; column.classList.remove('top-guess'); }
    showPad();
    look();
    tick();
  }
  $('again').onclick = () => { if (program) begin(); };

  let across = 0;
  new ResizeObserver(() => { if (wall.clientWidth !== across) { across = wall.clientWidth; showWall(); showPad(); } }).observe(wall);
  new IntersectionObserver(([entry]) => { seen = entry.isIntersecting; tick(); }).observe($('digits'));
  document.addEventListener('visibilitychange', tick);

  function failed(error) {
    console.error(error);
    $('guess').textContent = 'This browser cannot run the reader.';
  }
  whenNear(wall, () => {
    start('digits.wasm').then((next) => {
      if (!next.start(1)) throw new Error('out of memory');
      program = next;
      digits = unpack(new Uint8Array(program.memory.buffer, program.wall()));
      showWall();
      // It starts to learn when you can see the wall.
      program = null;
      whenNear(wall, () => { program = next; begin(); }, '-120px');
    }).catch(failed);
  });
}

// ---- the photo shrinker

{
  const result = $('photo-result'), drop = $('drop'), thumb = $('thumb');
  const WRONG = {
    1: 'This photo needs more memory than the browser gives.',
    2: 'This file is damaged, and the decoder stopped at the bad part.',
    3: 'This is not a PNG, JPEG or GIF file.',
  };
  const megabytes = (n) => `${n < 9.5e6 ? (n / 1e6).toFixed(1) : count(n / 1e6)} MB`;
  let photo = null;

  async function shrink() {
    if (!photo) return;
    const bytes = photo;
    // A fresh program each time, so that its memory is what this photo took.
    const program = await start('photo.wasm');
    const at = program.room(bytes.length);
    if (!at) { result.textContent = WRONG[1]; return; }
    program.bytes(at, bytes.length).set(bytes);
    const from = performance.now();
    const status = program.shrink(Number(document.querySelector('[name=side]:checked').value));
    const took = performance.now() - from;
    if (status) { result.textContent = WRONG[status]; return; }
    const [w, h, sw, sh] = [0, 1, 2, 3].map((i) => program.size(i));
    thumb.width = sw;
    thumb.height = sh;
    thumb.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(program.bytes(program.result(), sw * sh * 4)), sw, sh), 0, 0);
    const whole = w * h * 4, used = program.memory.buffer.byteLength, most = Math.max(whole, used);
    $('whole').textContent = megabytes(whole);
    $('used').textContent = megabytes(used);
    $('whole-bar').style.width = `${whole / most * 100}%`;
    $('used-bar').style.width = `${used / most * 100}%`;
    result.textContent = `${count(w)} × ${count(h)} to ${count(sw)} × ${count(sh)} in ${count(Math.max(took, 1))} ms`;
  }

  function failed(error) {
    console.error(error);
    result.textContent = 'This browser cannot run the photo shrinker.';
  }

  async function take(file) {
    if (!file) return;
    photo = new Uint8Array(await file.arrayBuffer());
    $('photo-credit').hidden = true;
    await shrink();
  }

  $('file').onchange = (event) => take(event.target.files[0]).catch(failed);
  for (const side of document.querySelectorAll('[name=side]')) side.onchange = () => shrink().catch(failed);
  for (const kind of ['dragenter', 'dragover', 'dragleave', 'drop']) {
    drop.addEventListener(kind, (event) => {
      event.preventDefault();
      drop.classList.toggle('over', kind === 'dragenter' || kind === 'dragover');
      if (kind === 'drop') take(event.dataTransfer.files[0]).catch(failed);
    });
  }
  whenNear(drop, async () => {
    try {
      const sample = new Uint8Array(await (await fetch('photo.jpg')).arrayBuffer());
      if (photo) return;
      photo = sample;
      await shrink();
    } catch (error) { failed(error); }
  });
}

// ---- the stale pointer

whenNear($('stale'), async () => {
  async function run(mode) {
    let text = '';
    const program = await start(`stale-${mode}.wasm`, (more) => { text += more; });
    try { program.aye_main(); } catch { /* a panic has written its message */ }
    $(`${mode}-out`).textContent = text.trim();
    return text;
  }
  let message = $('debug-out').textContent;
  try {
    message = await run('debug');
    await run('fast');
    $('stale-ran').textContent = 'Both programs ran in this page just now.';
  } catch (error) { console.error(error); }
  const lines = document.querySelectorAll('#stale .line');
  const notes = ['used here', 'allocated here', 'freed here'];
  [...message.matchAll(/main\.aye:(\d+)/g)].slice(0, 3).forEach(([, n], i) => {
    lines[n - 1].dataset.note = notes[i];
    lines[n - 1].classList.toggle('wrong', i === 0);
  });
});

// ---- the numbers of Dweller, and of the service (docs/aye-compare.md, the
// references of P3.S4)

{
  const row = (name, share, text, ours, more) => `<tr${ours ? ' class="ours"' : ''}${more ? ` title="${more}"` : ''}><th scope="row">${name}</th><td><i style="width:${(share * 100).toFixed(1)}%"></i></td><td>${text}</td></tr>`;

  // browser/ of aye-lang/dweller at b3f80e4 (30 November 2026), its lines in
  // .aye files that are not tests: 230,757.
  const PARTS = [['page engine', 46045], ['JavaScript', 42777], ['CSS', 25484], ['windows', 21160], ['layout', 12515], ['network', 11138], ['for agents', 7301],
    ['painting', 6490], ['renderer process', 6351], ['pictures', 5967], ['HTML', 4365], ['DOM', 4087], ['SVG', 3326], ['animation', 3156], ['fonts', 2817],
    ['text encodings', 2686], ['audio', 2009], ['IndexedDB', 1848], ['WebAssembly', 1156], ['the rest', 20079]];
  $('parts').innerHTML = PARTS.map(([name, lines]) => row(name, lines / PARTS[0][1], count(lines))).join('');

  const LANGUAGES = ['Aye', 'Zig', 'Rust', 'Go'];
  const runs = (all) => all.map((three) => `Runs: ${three.map(count).join(', ')}`);
  const bytes = (all) => all.map((n) => `${count(n)} bytes`);
  const size = (n) => (n < 1e6 ? `${count(n / 1e3)} KB` : `${(n / 1e6).toFixed(1)} MB`);
  const CHARTS = [
    { title: 'Requests a second', note: 'one item', show: count, values: [299086, 190551, 169248, 134859],
      more: runs([[299086, 317817, 253231], [188217, 211379, 190551], [180268, 167885, 169248], [134859, 133480, 144956]]) },
    { title: 'Requests a second', note: '1,000 items', show: count, values: [17043, 10609, 9297, 19872],
      more: runs([[20843, 17043, 16899], [10609, 10823, 10290], [9306, 9297, 9079], [19961, 19872, 18416]]) },
    { title: 'Size of the program', note: 'less is better', show: size, values: [88704, 634248, 1451496, 5860576],
      more: bytes([88704, 634248, 1451496, 5860576]) },
    { title: 'Most memory in use', note: 'less is better', show: size, values: [8836, 20476, 10944, 18568].map((k) => k * 1024),
      more: bytes([8836, 20476, 10944, 18568].map((k) => k * 1024)) },
  ];
  $('charts').innerHTML = CHARTS.map(({ title, note, show, values, more }) => `<table class="bars"><caption>${title}<span>, ${note}</span></caption><tbody>${
    values.map((v, i) => row(LANGUAGES[i], v / Math.max(...values), show(v), i === 0, more[i])).join('')}</tbody></table>`).join('');
}

// ---- the files: a long one opens to its full length

for (const file of document.querySelectorAll('.file:not(.whole)')) {
  const button = document.createElement('button');
  const label = () => { button.textContent = file.classList.contains('open') ? 'Show less' : `Show all ${file.querySelectorAll('.line').length} lines`; };
  file.classList.add('long');
  button.type = 'button';
  button.className = 'more';
  button.onclick = () => {
    const open = file.classList.toggle('open');
    label();
    if (!open) file.parentElement.scrollIntoView({ block: 'start' });
  };
  label();
  file.append(button);
}

// ---- copying

for (const button of document.querySelectorAll('.copy button')) {
  button.onclick = async () => {
    const text = button.previousElementSibling;
    try {
      await navigator.clipboard.writeText(text.textContent);
      button.textContent = 'Copied';
      setTimeout(() => { button.textContent = 'Copy'; }, 2000);
    } catch { getSelection().selectAllChildren(text); }
  };
}
