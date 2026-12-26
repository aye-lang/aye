// Runs the compiled programs of the showcase page as the page does, and
// checks their answers: node site/demos/check.mjs
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const page = new URL('../public/showcase/', import.meta.url);
const file = (name) => readFileSync(new URL(name, page));
const html = file('index.html').toString();

async function start(name, write = () => {}) {
  const module = await WebAssembly.compile(file(name));
  let memory;
  const env = {
    aye_write: (_, at, length) => write(Buffer.from(memory.buffer, at, length).toString()),
    aye_abort: () => { throw new Error('the program stopped'); },
    aye_clock: () => performance.now(),
  };
  for (const { name: n } of WebAssembly.Module.imports(module)) assert(env[n] ??= Math[n], `${name} imports ${n}`);
  const { exports } = await WebAssembly.instantiate(module, { env });
  memory = exports.memory;
  return { ...exports, bytes: (at, length) => new Uint8Array(memory.buffer, at, length) };
}

// The painter learns a drawing of three stripes, and starting again and
// again takes no more memory than starting twice.
{
  const DOTS = 96 * 96;
  const size = `${Math.round(file('learn.wasm').length / 1000)} KB WebAssembly file`;
  assert(html.includes(size), `the page must say "${size}"`);
  const net = await start('learn.wasm');
  let twice = 0;
  for (let time = 0; time < 12; time++) {
    assert(net.start(time));
    net.bytes(net.palette(), 18).set([10, 20, 30, 200, 90, 40, 30, 200, 120, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    net.bytes(net.drawing(), DOTS).set(Uint8Array.from({ length: DOTS }, (_, i) => Math.floor(i % 96 / 32)));
    for (let i = 0; i < 40; i++) { net.train(1); net.paint(i * 24 % 96, 24); }
    if (time === 1) twice = net.memory.buffer.byteLength;
  }
  assert.equal(net.memory.buffer.byteLength, twice);
  net.train(260);
  net.paint(0, 96);
  assert(net.right() > DOTS * 0.95, `${net.right()} of ${DOTS} dots right`);
  const [r, g, b, a] = net.bytes(net.picture() + (48 * 96 + 48) * 4, 4);
  assert(Math.hypot(r - 200, g - 90, b - 40) < 12 && a === 255, `the middle is ${[r, g, b, a]}`);
  console.log(`learn: ${(net.right() / DOTS * 100).toFixed(1)}% right after 300 steps, ${(twice / 1e6).toFixed(1)} MB`);
}

// The photo shrinker reads the sample, and says what is wrong with a file.
{
  const sample = file('sample.jpg');
  const shrink = async (data, side) => {
    const program = await start('photo.wasm');
    program.bytes(program.room(data.length), data.length).set(data);
    return [program.shrink(side), program];
  };
  const [status, program] = await shrink(sample, 640);
  assert.deepEqual([status, ...[0, 1, 2, 3].map((i) => program.size(i))], [0, 4000, 3000, 640, 480]);
  const used = program.memory.buffer.byteLength;
  assert(used < 4000 * 3000 * 4, `${used} bytes of memory`);
  const sky = program.bytes(program.result() + (10 * 640 + 320) * 4, 4);
  assert(sky[2] > sky[0] + 60 && sky[3] === 255, `the sky is ${[...sky]}`);
  assert.equal((await shrink(sample.subarray(0, 100000), 640))[0], 2);
  assert.equal((await shrink(Buffer.from('not a picture'), 640))[0], 3);
  console.log(`photo: 4000 x 3000 to 640 x 480, ${(used / 1e6).toFixed(1)} MB`);
}

// Debug mode stops the stale read and names its three lines; fast mode
// prints a wrong score.
{
  const run = async (mode) => {
    let text = '', stopped = false;
    const program = await start(`stale-${mode}.wasm`, (more) => { text += more; });
    try { program.aye_main(); } catch { stopped = true; }
    return [text.trim(), stopped];
  };
  const [message, stopped] = await run('debug');
  assert(stopped);
  assert.deepEqual([...message.matchAll(/main\.aye:(\d+)/g)].map((m) => Number(m[1])), [19, 13, 16]);
  assert(html.includes(`id="debug-out">${message}<`), `the page records another message than:\n${message}`);
  const [score, quiet] = await run('fast');
  assert(!quiet && /^best score: -?\d+$/.test(score) && score !== 'best score: 9000', score);
  console.log(`stale: ${message}\n       ${score}`);
}
