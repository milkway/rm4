// Every example on the site is expanded by the rm4 binary itself at build
// time, so source and output can never drift apart. An example that fails
// in a way the page does not expect fails the build.
import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

/** $RM4_BIN, the workspace release build, a shared cargo target, or PATH. */
function rm4Bin(): string {
  if (process.env.RM4_BIN) return process.env.RM4_BIN;
  const candidates = [
    resolve(process.cwd(), '../target/release/rm4'),
    process.env.CARGO_TARGET_DIR && join(process.env.CARGO_TARGET_DIR, 'release/rm4'),
    join(homedir(), '.cargo/shared-target/release/rm4'),
  ].filter(Boolean) as string[];
  return candidates.find((c) => existsSync(c)) ?? 'rm4';
}

export interface Expansion {
  stdout: string;
  stderr: string;
  status: number;
}

export interface ExpandOptions {
  /** command-line arguments before the file, e.g. ['-D', 'N=3'] */
  args?: string[];
  /** other files the example includes, by name */
  files?: Record<string, string>;
  /** the exit status the page expects; any other fails the build */
  status?: number;
}

export function expand(source: string, opts: ExpandOptions = {}): Expansion {
  const dir = mkdtempSync(join(tmpdir(), 'rm4-site-'));
  try {
    writeFileSync(join(dir, 'example.m4'), source);
    for (const [name, text] of Object.entries(opts.files ?? {})) {
      writeFileSync(join(dir, name), text);
    }
    const r = spawnSync(rm4Bin(), [...(opts.args ?? []), 'example.m4'], {
      cwd: dir,
      encoding: 'utf8',
      argv0: 'rm4',
    });
    if (r.error) throw new Error(`cannot run rm4 (${rm4Bin()}): ${r.error.message}`);
    const want = opts.status ?? 0;
    if (r.status !== want) {
      throw new Error(
        `example exited with ${r.status}, expected ${want}\n--- source\n${source}\n--- stderr\n${r.stderr}`,
      );
    }
    return { stdout: r.stdout, stderr: r.stderr, status: r.status ?? -1 };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

export function version(): string {
  const r = spawnSync(rm4Bin(), ['--version'], { encoding: 'utf8' });
  return (r.stdout || '').trim().split('\n')[0].replace(/^rm4\s+/, '');
}
