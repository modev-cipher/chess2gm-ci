// Builds the textured board surfaces (assets/boards/*.svg). Each square is its own inlay: a base tone, a grain
// field from feTurbulence with its own offset, and a faint seam, so neighbouring squares never share a grain.
// Run: node prototype/scripts/boards/build.mjs
import { writeFileSync, mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const OUT = join(dirname(fileURLToPath(import.meta.url)), '../../assets/boards');
mkdirSync(OUT, { recursive: true });
const S = 100;
function rng(seed) { let s = seed; return () => ((s = (s * 1664525 + 1013904223) % 4294967296) / 4294967296); }

const TYPES = {
  wood: {
    light: { base: ['#e2c596', '#dcbd8b', '#e6cb9f'], grain: [0.5, 0.31, 0.13], freq: '0.004 0.12', strength: 0.42 },
    dark: { base: ['#9b6a3f', '#94643a', '#a07045'], grain: [0.26, 0.13, 0.05], freq: '0.004 0.14', strength: 0.55 },
  },
  ebony: {
    light: { base: ['#b99b79', '#b49572', '#bea07f'], grain: [0.36, 0.24, 0.14], freq: '0.004 0.12', strength: 0.4 },
    dark: { base: ['#5a3e2c', '#543a29', '#5f4230'], grain: [0.17, 0.1, 0.06], freq: '0.004 0.14', strength: 0.55 },
  },
};

function grainFilter(id, t, seed) {
  const [r, g, b] = t.grain;
  return `<filter id="${id}" x="0" y="0" width="100%" height="100%" color-interpolation-filters="sRGB">
    <feTurbulence type="fractalNoise" baseFrequency="${t.freq}" numOctaves="4" seed="${seed}" result="n"/>
    <feColorMatrix in="n" type="matrix" values="0 0 0 0 ${r}  0 0 0 0 ${g}  0 0 0 0 ${b}  ${(t.strength * 2.4).toFixed(2)} 0 0 0 ${(-t.strength * 0.95).toFixed(2)}"/>
  </filter>`;
}

for (const [name, T] of Object.entries(TYPES)) {
  const r = rng(name.length * 97 + 11);
  let defs = '', body = '';
  for (let y = 0; y < 8; y++) for (let x = 0; x < 8; x++) {
    const light = (x + y) % 2 === 0;
    const t = light ? T.light : T.dark;
    const id = `g${x}${y}`;
    defs += grainFilter(id, t, Math.floor(r() * 900) + 1);
    const base = t.base[Math.floor(r() * t.base.length)];
    const shade = (r() - 0.5) * 0.08;
    body += `<g transform="translate(${x * S} ${y * S})"><rect width="${S}" height="${S}" fill="${base}"/>`
      + `<rect width="${S}" height="${S}" filter="url(#${id})" transform="rotate(90 ${S / 2} ${S / 2})"/>`
      + `<rect width="${S}" height="${S}" fill="${shade > 0 ? '#fff' : '#000'}" opacity="${Math.abs(shade).toFixed(3)}"/>`
      + `<rect x=".5" y=".5" width="${S - 1}" height="${S - 1}" fill="none" stroke="#000" stroke-opacity=".12"/></g>`;
  }
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${S * 8} ${S * 8}" width="${S * 8}" height="${S * 8}"><defs>${defs}</defs>${body}</svg>\n`;
  writeFileSync(join(OUT, `${name}.svg`), svg);
}
console.log('Wrote board textures to', OUT);
