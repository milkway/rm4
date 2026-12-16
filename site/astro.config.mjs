// Astro config for the rm4 documentation site. Same stack as rpic.dev:
// Astro + compiled Tailwind + MDX, highlighting from tools/highlight.
import { defineConfig } from 'astro/config';
import mdx from '@astrojs/mdx';
import tailwindcss from '@tailwindcss/vite';
import { readFileSync } from 'node:fs';

const read = (p) => JSON.parse(readFileSync(new URL(p, import.meta.url), 'utf8'));
const grammar = read('../tools/highlight/m4.tmLanguage.json');
const forestLight = read('../tools/highlight/themes/rm4-forest-light.json');
const forestDark = read('../tools/highlight/themes/rm4-forest-dark.json');

export default defineConfig({
  // The address is not decided yet; SITE and BASE set it at build time.
  site: process.env.SITE || 'https://example.invalid',
  base: process.env.BASE || '/',
  integrations: [mdx()],
  vite: { plugins: [tailwindcss()] },
  markdown: {
    shikiConfig: {
      langs: [grammar],
      themes: { light: forestLight, dark: forestDark },
    },
  },
});
