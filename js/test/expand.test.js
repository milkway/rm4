import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync, existsSync } from 'node:fs';
import { ready, expand, expandAsync } from '../index.js';

await ready();

test('expands a macro', () => {
  const r = expand("define(`hi', `Hello, $1!')hi(`world')\n");
  assert.deepEqual([r.output, r.diagnostics, r.status], ['Hello, world!\n', '', 0]);
});

test('options mirror the command line', () => {
  const r = expand('m4_len(NAME) define\n', { define: { NAME: 'Ada' }, prefixBuiltins: true });
  assert.equal(r.output, '3 define\n');
  const s = expand('a\nb\n', { synclines: true, name: 'page.m4' });
  assert.equal(s.output, '#line 1 "page.m4"\na\nb\n');
});

test('include reads only the files it was given', () => {
  const files = { 'lib/colors.m4': "define(`sky', `blue')dnl\n" };
  const r = expand("include(`colors.m4')sky\n", { files, include: ['lib'] });
  assert.equal(r.output, 'blue\n');
  const missing = expand("include(`/etc/passwd')\n");
  assert.equal(missing.status, 1);
  assert.match(missing.diagnostics, /cannot open `\/etc\/passwd'/);
});

test('inputs are processed before the source', () => {
  const r = expand('twice(ab)\n', {
    files: { 'lib.m4': "define(`twice', `$1$1')dnl\n" },
    inputs: ['lib.m4'],
  });
  assert.equal(r.output, 'abab\n');
});

test('nothing can be run', () => {
  const r = expand("esyscmd(`echo hi')sysval\n");
  assert.equal(r.output, '127\n');
});

test('diagnostics and traces come back', () => {
  const r = expand("define(`d', `eval($1 * 2)')d(3)\neval(1 +)\n", { trace: ['d'], debug: 'aeq' });
  assert.equal(r.status, 0);
  assert.match(r.diagnostics, /m4trace: -1- d\(`3'\) -> `eval\(3 \* 2\)'/);
  assert.match(r.diagnostics, /m4:stdin:2: bad expression in eval/);
  assert.equal(r.output.split('\n')[0], '6');
});

test('a loop is stopped by callLimit', () => {
  const r = expand("define(`f', `f')f\n", { callLimit: 10000 });
  assert.notEqual(r.status, 0);
  assert.notEqual(r.diagnostics, '');
});

test('runaway recursion is an error, and the next run works', () => {
  // an m4 error, not an exception: the guard must fire before the
  // JavaScript stack does
  for (const src of ["define(`f', `f(f($1))')f(x)\n", "define(`h', `eval(1 + h)')h\n"]) {
    const r = expand(src);
    assert.equal(r.status, 1);
    assert.match(r.diagnostics, /stack overflow/);
  }
  // a chain 60 deep passes by default and fails under a guard of 40
  const deep = "define(`d', `ifelse($1, 0, `ok', `len(d(decr($1)))')')d(60)\n";
  assert.equal(expand(deep).status, 0);
  assert.equal(expand(deep, { stackDepth: 40 }).status, 1);
  assert.equal(expand('ok\n').output, 'ok\n');
});

test('bytes pass through untouched', () => {
  const src = new Uint8Array([0xff, 0x41, 0x0a]);
  assert.deepEqual([...expand(src).bytes], [0xff, 0x41, 0x0a]);
});

test('expandAsync loads the module by itself', async () => {
  assert.equal((await expandAsync('len(abc)\n')).output, '3\n');
});

// The cases the native binary is checked with, minus the ones that need a
// shell, a temporary file or a command-line option the test does not map.
test('the oracle cases give GNU m4\'s output', () => {
  const dir = new URL('../../tests/cases/', import.meta.url);
  const all = readdirSync(dir).filter((f) => f.endsWith('.m4')).map((f) => f.slice(0, -3));
  const files = {};
  for (const f of readdirSync(dir)) {
    if (/\.(m4|inc|txt)$/.test(f)) files[f] = readFileSync(new URL(f, dir));
  }
  let ran = 0;
  const failures = [];
  for (const name of all) {
    const read = (ext) => readFileSync(new URL(`${name}.${ext}`, dir));
    if (existsSync(new URL(`${name}.args`, dir))) continue;
    const src = read('m4');
    if (/syscmd|mkstemp|maketemp|__program__/.test(src.toString('latin1'))) continue;
    ran++;
    let r;
    try {
      r = expand(null, { files, inputs: [`${name}.m4`] });
    } catch (e) {
      failures.push(`${name}: ${e.message}`);
      continue;
    }
    const want = { out: read('out'), err: read('err'), status: Number(read('status').toString().trim()) };
    if (Buffer.compare(Buffer.from(r.bytes), want.out) !== 0) failures.push(`${name}: stdout`);
    else if (r.diagnostics !== want.err.toString()) failures.push(`${name}: stderr`);
    else if (r.status !== want.status) failures.push(`${name}: status ${r.status} vs ${want.status}`);
  }
  assert.ok(ran >= 60, `only ${ran} cases ran`);
  assert.deepEqual(failures, []);
});
