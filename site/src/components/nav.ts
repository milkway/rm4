// Sidebar structure. Keep paths stable.
export interface NavItem {
  title: string;
  href: string;
}
export interface NavSection {
  label: string;
  items: NavItem[];
}

export const nav: NavSection[] = [
  {
    label: 'Getting started',
    items: [
      { title: 'Installation', href: '/docs/installation' },
      { title: 'Your first macros', href: '/docs/first-macros' },
    ],
  },
  {
    label: 'The language',
    items: [
      { title: 'Quoting & rescanning', href: '/docs/quoting' },
      { title: 'Conditionals & loops', href: '/docs/control' },
      { title: 'Text & numbers', href: '/docs/text' },
      { title: 'Files & diversions', href: '/docs/files' },
    ],
  },
  {
    label: 'Using rm4',
    items: [
      { title: 'Command line', href: '/docs/cli' },
      { title: 'Rust library', href: '/docs/library' },
      { title: 'JavaScript & WebAssembly', href: '/docs/javascript' },
      { title: 'circuit_macros & rpic', href: '/docs/circuit-macros' },
    ],
  },
  {
    label: 'Reference',
    items: [
      { title: 'Builtins', href: '/docs/builtins' },
      { title: 'GNU m4 compatibility', href: '/docs/compatibility' },
      { title: 'Performance', href: '/docs/performance' },
      { title: 'Philosophy', href: '/docs/philosophy' },
    ],
  },
];
