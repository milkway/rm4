/** Options of a run; each mirrors an option of the m4 command. */
export interface ExpandOptions {
  /** Files `include` and `inputs` can read, by name. Nothing else is readable. */
  files?: Record<string, string | Uint8Array>;
  /** Files (from `files`) to process, in order, before the source. */
  inputs?: string[];
  /** `-D`: macros defined before anything is read. `true` defines an empty one. */
  define?: Record<string, string | number | true>;
  /** `-U`: builtins to remove. */
  undefine?: string[];
  /** `-I`: directories `include` searches, as prefixes of the names in `files`. */
  include?: string[];
  /** `-P`: every builtin is named `m4_…`. */
  prefixBuiltins?: boolean;
  /** `-G`: no GNU extensions. */
  traditional?: boolean;
  /** `-s`: `#line` lines in the output. */
  synclines?: boolean;
  /** `-Q`: no warnings about the number of arguments. */
  quiet?: boolean;
  /** `-E`: `true` or 1 fails a run that reported anything; 2 stops at the first report. */
  fatalWarnings?: boolean | 1 | 2;
  /** `-L`: how deep macro calls may nest. */
  nestingLimit?: number;
  /**
   * How many macro calls the run may make. m4 can loop for ever, and a
   * synchronous call that loops blocks its thread: set this for input you
   * did not write.
   */
  callLimit?: number;
  /**
   * How deep macro calls may nest before the run fails with m4's
   * "stack overflow" error (default 500). The calls use the JavaScript
   * stack: raise it only where that stack is known to be large.
   */
  stackDepth?: number;
  /** `-d`: trace flags, e.g. `"aeq"` or `"V"`. */
  debug?: string;
  /** `-t`: macros to trace. */
  trace?: string[];
  /** `-l`: how much of each argument a trace shows. */
  traceLength?: number;
  /** What diagnostics and `__file__` call the source. Default `"stdin"`. */
  name?: string;
  /** The program name in diagnostics and `__program__`. Default `"m4"`. */
  program?: string;
}

export interface Expansion {
  /** Standard output, decoded as UTF-8. */
  output: string;
  /** Standard error: warnings, errors, traces. */
  diagnostics: string;
  /** The exit status: 0 when nothing went wrong. */
  status: number;
  /** Standard output as bytes, for input that is not UTF-8. */
  bytes: Uint8Array;
}

/**
 * Load and compile the WebAssembly module. Idempotent. `source` overrides
 * where it comes from.
 */
export function ready(
  source?: string | URL | Response | BufferSource | WebAssembly.Module,
): Promise<void>;

/** Expand `source`. Synchronous; `ready()` must have resolved. */
export function expand(source: string | Uint8Array | null, options?: ExpandOptions): Expansion;

/** `ready()` and `expand()` in one call. */
export function expandAsync(
  source: string | Uint8Array | null,
  options?: ExpandOptions,
): Promise<Expansion>;

declare const rm4: {
  ready: typeof ready;
  expand: typeof expand;
  expandAsync: typeof expandAsync;
};
export default rm4;
