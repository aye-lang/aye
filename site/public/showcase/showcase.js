// Runs the Aye programs of the showcase page. Their sources are in
// site/demos; site/demos/build.sh compiles them to the .wasm files here.

const $ = (id) => document.getElementById(id);
const count = (n) => Math.round(n).toLocaleString('en-US');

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

// Calls `then` once, when `element` is about to be seen.
function whenNear(element, then) {
  const near = new IntersectionObserver((seen) => {
    if (seen.some((s) => s.isIntersecting)) { near.disconnect(); then(); }
  }, { rootMargin: '500px' });
  near.observe(element);
}

// ---- the painter

{
  const SIDE = 96, DOTS = SIDE * SIDE, BRUSH = 3.4, ROWS = 24;
  const calm = matchMedia('(prefers-reduced-motion: reduce)');
  const drawing = $('drawing'), painting = $('painting');
  const swatches = [...document.querySelectorAll('.swatches i')];
  const dots = new Uint8Array(DOTS);
  let colors, net, seen = true, asked = false;
  let steps, goal, row, stale, spent;

  // The drawings, as a color number for each place from 0 to 1.
  const near = (x, y, cx, cy, r) => (x - cx) ** 2 + (y - cy) ** 2 < r * r;
  const slope = (x, cx, top, fall) => top + Math.abs(x - cx) * fall;
  function harbour(x, y) {
    if (y > 0.66) {
      if (y > 0.70 && y < 0.745 && Math.abs(x - 0.36) < 0.13 - (y - 0.70) * 0.9) return 4;
      return Math.abs(((y - 0.66) * 11) % 1 - 0.5) < 0.16 && Math.sin(x * 21 + y * 60) > 0.35 ? 1 : 0;
    }
    const down = (y - 0.40) / 0.29;
    if (down > 0 && ((x > 0.365 && x < 0.365 + 0.13 * down) || (y > 0.45 && x < 0.35 && x > 0.35 - 0.085 * down))) return 2;
    if (y > Math.min(slope(x, 0.86, 0.42, 0.95), slope(x, 1.08, 0.36, 0.8), slope(x, 0.03, 0.47, 0.8))) return 5;
    if (near(x, y, 0.66, 0.33, 0.17)) return 3;
    return near(x, y, 0.20, 0.20, 0.07) || near(x, y, 0.29, 0.17, 0.085) || near(x, y, 0.38, 0.21, 0.06) ? 2 : 1;
  }
  function letter(x, y) {
    const r = Math.hypot(x - 0.45, y - 0.55);
    return (r > 0.15 && r < 0.27) || (x > 0.60 && x < 0.72 && y > 0.28 && y < 0.82) ? 2 : 0;
  }

  function show(canvas, rgba) {
    canvas.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(rgba), SIDE, SIDE), 0, 0);
  }

  function showDrawing() {
    const rgba = new Uint8Array(DOTS * 4).fill(255);
    dots.forEach((c, i) => rgba.set(colors[c], i * 4));
    show(drawing, rgba);
    if (!net) show(painting, new Uint8Array(DOTS * 4).map((_, i) => (i % 4 < 3 ? colors[1][i % 4] : 255)));
  }

  function takeColors() {
    colors = swatches.map((s) => getComputedStyle(s).backgroundColor.match(/[\d.]+/g).slice(0, 3).map(Number));
    if (net) { net.bytes(net.palette(), 18).set(colors.flat()); stale = SIDE; }
    showDrawing();
    tick();
  }

  function changed(more) {
    showDrawing();
    if (!net) return;
    net.bytes(net.drawing(), DOTS).set(dots);
    goal = Math.max(goal, steps + more);
    tick();
  }

  function draw(what) {
    for (let i = 0; i < DOTS; i++) dots[i] = what((i % SIDE + 0.5) / SIDE, (Math.floor(i / SIDE) + 0.5) / SIDE);
  }

  function begin() {
    if (!net.start(Math.floor(Math.random() * 2 ** 31))) throw new Error('out of memory');
    [steps, goal, row, stale, spent] = [0, 3000, 0, SIDE, 0];
    net.bytes(net.palette(), 18).set(colors.flat());
    changed(0);
  }

  function tick() {
    if (net && seen && !asked && !document.hidden && (steps < goal || stale > 0)) {
      asked = true;
      requestAnimationFrame(frame);
    }
  }

  function frame() {
    asked = false;
    // One step a frame at first, so that you can watch it learn.
    const most = calm.matches ? 60 : 1 + (steps >> 6);
    const from = performance.now();
    let done = 0;
    while (done < most && steps + done < goal && performance.now() - from < 9) { net.train(1); done++; }
    if (done) { spent += performance.now() - from; steps += done; stale = SIDE; }
    // With reduced motion the picture changes a few times, and all at once.
    const rows = calm.matches ? SIDE : ROWS;
    if (!calm.matches || steps >= goal || steps % 1000 < done) {
      net.paint(row, rows);
      row = (row + rows) % SIDE;
      stale -= rows;
      show(painting, net.bytes(net.picture(), DOTS * 4));
      $('share').textContent = `${Math.floor(net.right() / DOTS * 100)}%`;
    }
    $('steps').textContent = count(steps);
    $('speed').textContent = `${(spent / Math.max(steps, 1)).toFixed(1)} ms`;
    tick();
  }

  // Draws a line of round dabs from the last place of the pointer.
  let last = null;
  function dab(x, y) {
    const color = Number(document.querySelector('[name=color]:checked').value);
    for (let j = Math.max(0, Math.floor(y - BRUSH)); j < Math.min(SIDE, y + BRUSH); j++) {
      for (let i = Math.max(0, Math.floor(x - BRUSH)); i < Math.min(SIDE, x + BRUSH); i++) {
        if (near(i + 0.5, j + 0.5, x, y, BRUSH)) dots[j * SIDE + i] = color;
      }
    }
  }
  function stroke(event) {
    const box = event.currentTarget.getBoundingClientRect();
    const x = (event.clientX - box.left) / box.width * SIDE, y = (event.clientY - box.top) / box.height * SIDE;
    const [px, py] = last ?? [x, y];
    const parts = Math.ceil(Math.hypot(x - px, y - py) / 1.5) || 1;
    for (let p = 1; p <= parts; p++) dab(px + (x - px) * p / parts, py + (y - py) * p / parts);
    last = [x, y];
    changed(1500);
  }
  for (const canvas of [drawing, painting]) {
    // A finger on the large picture scrolls the page; a mouse draws on it.
    canvas.addEventListener('pointerdown', (event) => {
      if (event.button || (canvas === painting && event.pointerType === 'touch')) return;
      canvas.setPointerCapture(event.pointerId);
      last = null;
      stroke(event);
    });
    canvas.addEventListener('pointermove', (event) => { if (last) stroke(event); });
    for (const end of ['pointerup', 'pointercancel']) canvas.addEventListener(end, () => { last = null; });
  }
  painting.style.cursor = 'crosshair';

  $('harbour').onclick = () => { draw(harbour); changed(2500); };
  $('letter').onclick = () => { draw(letter); changed(2500); };
  $('clear').onclick = () => { dots.fill(1); changed(1500); };
  $('again').onclick = () => { if (net) begin(); };

  draw(harbour);
  takeColors();
  matchMedia('(prefers-color-scheme: dark)').addEventListener('change', takeColors);
  const theme = new MutationObserver(takeColors);
  theme.observe(document.documentElement, { attributeFilter: ['data-theme'] });
  const sight = new IntersectionObserver(([entry]) => { seen = entry.isIntersecting; tick(); });
  sight.observe(painting);
  document.addEventListener('visibilitychange', tick);

  start('learn.wasm').then((program) => { net = program; begin(); }).catch((error) => {
    console.error(error);
    painting.getContext('2d').drawImage(drawing, 0, 0);
    document.querySelector('.painting figcaption').textContent = 'This browser cannot run the painter, so you see the drawing it learns from.';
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
    result.textContent = `${count(w)} × ${count(h)} pixels to ${count(sw)} × ${count(sh)} in ${count(Math.max(took, 1))} ms`;
  }

  function failed(error) {
    console.error(error);
    result.textContent = 'This browser cannot run the photo shrinker.';
  }

  async function take(file) {
    if (!file) return;
    photo = new Uint8Array(await file.arrayBuffer());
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
      const sample = new Uint8Array(await (await fetch('sample.jpg')).arrayBuffer());
      if (photo) return;
      photo = sample;
      await shrink();
      result.textContent += '. The sample was drawn by a script.';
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
  const lines = document.querySelectorAll('.listing .line');
  const notes = ['used here', 'allocated here', 'freed here'];
  [...message.matchAll(/main\.aye:(\d+)/g)].slice(0, 3).forEach(([, n], i) => {
    lines[n - 1].dataset.note = notes[i];
    lines[n - 1].classList.toggle('wrong', i === 0);
  });
});

// ---- the service: docs/aye-compare.md, the references of P3.S4

{
  const LANGUAGES = ['Aye', 'Zig', 'Rust', 'Go'];
  const runs = (all) => all.map((three) => `Runs: ${three.map(count).join(', ')}`);
  const bytes = (all) => all.map((n) => `${count(n)} bytes`);
  const size = (n) => (n < 1e6 ? `${count(n / 1e3)} KB` : `${(n / 1e6).toFixed(1)} MB`);
  const CHARTS = [
    { title: 'Requests a second', note: 'one item', show: count, values: [299086, 190551, 169248, 134859],
      more: runs([[299086, 317817, 253231], [188217, 211379, 190551], [180268, 167885, 169248], [134859, 133480, 144956]]) },
    { title: 'Requests a second', note: 'a list of 1,000 items', show: count, values: [17043, 10609, 9297, 19872],
      more: runs([[20843, 17043, 16899], [10609, 10823, 10290], [9306, 9297, 9079], [19961, 19872, 18416]]) },
    { title: 'Size of the program', note: 'less is better', show: size, values: [88704, 634248, 1451496, 5860576],
      more: bytes([88704, 634248, 1451496, 5860576]) },
    { title: 'Most memory in use', note: 'less is better', show: size, values: [8836, 20476, 10944, 18568].map((k) => k * 1024),
      more: bytes([8836, 20476, 10944, 18568].map((k) => k * 1024)) },
  ];
  $('charts').innerHTML = CHARTS.map(({ title, note, show, values, more }) => `<table><caption>${title} <span>${note}</span></caption>${
    values.map((v, i) => `<tr${i ? '' : ' class="ours"'}><th scope="row">${LANGUAGES[i]}</th><td><div tabindex="0" data-more="${more[i]}"><i style="width:${(v / Math.max(...values) * 74).toFixed(1)}%"></i><b>${show(v)}</b></div></td></tr>`).join('')}</table>`).join('');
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
