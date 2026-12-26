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

// The tunnel blows eddies behind a wall and none without one, and walls that
// nearly close it do not break it.
{
  const size = `A wind tunnel in ${Math.round(file('tunnel.wasm').length / 1000)}&nbsp;KB`;
  assert(html.includes(size), `the page must say "${size}"`);
  const [W, H] = [322, 140];
  const tunnel = async (wall, steps, more = () => {}) => {
    const wind = await start('tunnel.wasm');
    assert(wind.start(W, H));
    const put = (is) => { wind.bytes(wind.mask(), W * H).set(Uint8Array.from({ length: W * H }, (_, i) => (is(i % W, Math.floor(i / W)) ? 255 : 0))); wind.raise(); };
    put(wall);
    wind.blow(steps);
    more(put, wind);
    wind.paint();
    const dots = wind.bytes(wind.picture(), W * H * 4);
    let [blue, orange, still] = [0, 0, 0];
    for (let y = 3; y < H - 3; y++) {
      for (let x = 3; x < W - 3; x++) {
        const [r, , b] = dots.subarray((y * W + x) * 4);
        if (b > r + 60) blue++; else if (r > b + 60) orange++; else if (r + b < 60) still++;
      }
    }
    return [blue, orange, still].map((n) => n / (W - 6) / (H - 6));
  };
  assert.deepEqual(await tunnel(() => false, 500), [0, 0, 1]);
  const [blue, orange, still] = await tunnel((x, y) => (x - 60) ** 2 + (y - 66) ** 2 < 400, 4000);
  assert(blue > 0.01 && orange > 0.01 && still > 0.3, `${[blue, orange, still]}`);
  const [, , left] = await tunnel((x, y) => x > 100 && x < 108 && Math.abs(y - 90) > 2, 2000, (put, wind) => {
    for (let i = 0; i < 12; i++) { put((x, y) => (x + i * 23) % 61 < 4 && (y + i * 17) % 140 > 4 + i); wind.blow(250); }
  });
  assert(left > 0.02, 'the walls broke the tunnel');
  console.log(`tunnel: ${(blue * 100).toFixed(1)}% blue, ${(orange * 100).toFixed(1)}% orange behind a post`);
}

// The reader learns to read the digits of people it does not know, and
// learning again takes no more memory.
{
  const DIGITS = 960;
  const reader = await start('digits.wasm');
  let twice = 0, right = 0;
  for (let time = 0; time < 6; time++) {
    assert(reader.start(time));
    reader.learn(20);
    right = reader.examine();
    if (time === 1) twice = reader.memory.buffer.byteLength;
  }
  assert.equal(reader.memory.buffer.byteLength, twice);
  assert(right < DIGITS * 0.9, `${right} right after 20 steps`);
  assert.equal(reader.learn(1980), 2000);
  right = reader.examine();
  assert(right > DIGITS * 0.94, `${right} of ${DIGITS} right`);
  // A digit of the wall, written by the visitor, is read the same way.
  const guesses = reader.bytes(reader.guesses(), DIGITS).slice(), wall = new Uint8Array(reader.memory.buffer, reader.wall());
  for (let i = 0, at = 0; i < DIGITS; i++) {
    const pairs = wall[at + 1];
    reader.bytes(reader.pad(), pairs * 2).set(wall.subarray(at + 2, at + 2 + pairs * 2));
    assert.equal(reader.read(pairs), guesses[i]);
    at += 2 + pairs * 2;
  }
  const odds = new Float32Array(reader.bytes(reader.odds(), 40).slice().buffer);
  assert(Math.abs(odds.reduce((a, b) => a + b) - 1) < 0.001);
  console.log(`digits: ${(right / DIGITS * 100).toFixed(1)}% right after 2,000 steps, ${(twice / 1e6).toFixed(1)} MB`);
}

// The photo shrinker reads the sample, and says what is wrong with a file.
{
  const sample = file('photo.jpg');
  const shrink = async (data, side) => {
    const program = await start('photo.wasm');
    program.bytes(program.room(data.length), data.length).set(data);
    return [program.shrink(side), program];
  };
  const [status, program] = await shrink(sample, 640);
  assert.deepEqual([status, ...[0, 1, 2, 3].map((i) => program.size(i))], [0, 3000, 1993, 640, 425]);
  const used = program.memory.buffer.byteLength;
  assert(used < 3000 * 1993 * 4, `${used} bytes of memory`);
  const sea = program.bytes(program.result() + (250 * 640 + 180) * 4, 4), sand = program.bytes(program.result() + (400 * 640 + 60) * 4, 4);
  assert(sea[2] > sea[0] + 40 && sand[0] > sand[2] && sea[3] === 255, `the sea is ${[...sea]}, the sand ${[...sand]}`);
  assert.equal((await shrink(sample.subarray(0, 100000), 640))[0], 2);
  assert.equal((await shrink(Buffer.from('not a picture'), 640))[0], 3);
  console.log(`photo: 3000 x 1993 to 640 x 425, ${(used / 1e6).toFixed(1)} MB`);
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
