// rm4 in JavaScript: the m4 macro processor, compiled to WebAssembly.
// Browser and Node, no dependencies. The module has no imports: a macro can
// read only the files handed to `expand`, and can run nothing.

const WASM_URL = new URL('./rm4.wasm', import.meta.url);
const encoder = new TextEncoder();
const decoder = new TextDecoder();

let module_; // the compiled module
let instance; // one instance, replaced after a trap
let loading;

/**
 * Load and compile the module. Call once (it is idempotent) before `expand`;
 * `expandAsync` does it for you. `source` overrides where the .wasm comes
 * from: a URL, a Response, bytes, or a compiled WebAssembly.Module.
 */
export function ready(source) {
  if (!loading) loading = load(source).catch((e) => ((loading = undefined), Promise.reject(e)));
  return loading;
}

async function load(source) {
  if (source instanceof WebAssembly.Module) {
    module_ = source;
  } else if (source instanceof ArrayBuffer || ArrayBuffer.isView(source)) {
    module_ = await WebAssembly.compile(source);
  } else if (typeof Response !== 'undefined' && source instanceof Response) {
    module_ = await compileResponse(source);
  } else {
    const url = source ? new URL(source, import.meta.url) : WASM_URL;
    if (url.protocol === 'file:') {
      const { readFile } = await import('node:fs/promises');
      module_ = await WebAssembly.compile(await readFile(url));
    } else {
      module_ = await compileResponse(await fetch(url));
    }
  }
  instance = new WebAssembly.Instance(module_);
}

async function compileResponse(response) {
  if (!response.ok) throw new Error(`rm4: cannot load the module: HTTP ${response.status}`);
  return WebAssembly.compile(await response.arrayBuffer());
}

function bytes(value) {
  return typeof value === 'string' ? encoder.encode(value) : value;
}

/** The request, as wasm/src/lib.rs reads it. */
function encode(source, o) {
  const parts = [];
  let size = 0;
  const push = (tag, ...fields) => {
    const fs = fields.map(bytes);
    parts.push([tag.charCodeAt(0), fs]);
    size += 1 + fs.reduce((n, f) => n + 4 + f.length, 0);
  };
  for (const [name, content] of Object.entries(o.files ?? {})) push('F', name, content);
  const flag = (key, on) => on && push('O', key, '1');
  const number = (key, n) => n != null && push('O', key, String(Math.trunc(n)));
  flag('prefix_builtins', o.prefixBuiltins);
  flag('traditional', o.traditional);
  flag('quiet', o.quiet);
  flag('sync_lines', o.synclines);
  number('fatal_warnings', o.fatalWarnings === true ? 1 : o.fatalWarnings || null);
  number('nesting_limit', o.nestingLimit);
  number('trace_length', o.traceLength);
  number('call_limit', o.callLimit);
  number('stack_depth', o.stackDepth);
  for (const dir of o.include ?? []) push('O', 'include', dir);
  if (o.debug != null) push('O', 'debug', o.debug);
  push('O', 'program', o.program ?? 'm4');
  for (const [name, value] of Object.entries(o.define ?? {})) {
    push('D', name, value === true ? '' : String(value));
  }
  for (const name of o.undefine ?? []) push('U', name);
  for (const name of o.trace ?? []) push('T', name);
  for (const name of o.inputs ?? []) push('P', name);
  if (source != null) push('S', o.name ?? 'stdin', source);

  const buf = new Uint8Array(size);
  const view = new DataView(buf.buffer);
  let at = 0;
  for (const [tag, fs] of parts) {
    buf[at++] = tag;
    for (const f of fs) {
      view.setUint32(at, f.length, true);
      buf.set(f, at + 4);
      at += 4 + f.length;
    }
  }
  return buf;
}

/**
 * Expand `source` (a string or bytes). Synchronous; `ready()` must have
 * resolved. Returns `{ output, diagnostics, status, bytes }`: what m4 wrote
 * to standard output and to standard error, and its exit status. A status
 * other than 0 is not thrown: the output up to that point is still there.
 */
export function expand(source, options = {}) {
  if (!instance) throw new Error('rm4: call `await ready()` before expand()');
  const request = encode(source, options);
  const { memory, rm4_alloc, rm4_free, rm4_run } = instance.exports;
  let out;
  try {
    const ptr = rm4_alloc(request.length);
    new Uint8Array(memory.buffer, ptr, request.length).set(request);
    const res = rm4_run(ptr, request.length);
    rm4_free(ptr, request.length);
    const view = new DataView(memory.buffer);
    const total = view.getUint32(res, true);
    out = new Uint8Array(memory.buffer, res + 4, total).slice();
    rm4_free(res, total + 4);
  } catch (e) {
    // a trap leaves the instance unusable: start from a clean one
    instance = new WebAssembly.Instance(module_);
    throw new Error(`rm4: the run was aborted (${e.message})`, { cause: e });
  }
  const view = new DataView(out.buffer);
  const status = view.getInt32(0, true);
  const n = view.getUint32(4, true);
  const stdout = out.subarray(8, 8 + n);
  const m = view.getUint32(8 + n, true);
  const stderr = out.subarray(12 + n, 12 + n + m);
  return {
    output: decoder.decode(stdout),
    diagnostics: decoder.decode(stderr),
    status,
    bytes: stdout,
  };
}

/** `ready()` and `expand()` in one call. */
export async function expandAsync(source, options = {}) {
  await ready();
  return expand(source, options);
}

export default { ready, expand, expandAsync };
