#!/usr/bin/env node
// Generates the 5:3 input tile pictures (400x240 PNG, drawn as 800x480 SVG first) in app/public/icons/inputs/logos/.
// Each tile uses the tvOS app-icon style: a deep Lumen-navy gradient with soft teal, violet and brand glows,
// a centred bold mark and a bold Geist wordmark.
// Glyph paths come from tools/input_logos_glyphs.json: Simple Icons (CC0) and Font Awesome Free (CC BY 4.0).
// Everything else (console silhouettes, soundbar, home cinema, generic boxes) is original artwork drawn here.
// Run: node tools/gen_input_logos.mjs   (needs rsvg-convert from librsvg, woff2_decompress and Python fontTools)

import {copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, renameSync, unlinkSync, writeFileSync} from 'node:fs';
import {spawnSync} from 'node:child_process';
import {dirname, join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {tmpdir} from 'node:os';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const OUT = join(ROOT, 'app/public/icons/inputs/logos');
const GLYPHS = JSON.parse(readFileSync(join(ROOT, 'tools/input_logos_glyphs.json'), 'utf8'));
const W = 800, H = 480;

function esc (s) {
	return String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
}

function mix (hex, target, amount) {
	const h = hex.replace('#', '');
	const rgb = [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16));
	const to = target === 'white' ? [255, 255, 255] : [0, 0, 0];
	const out = rgb.map((v, i) => Math.round(v + (to[i] - v) * amount));
	return '#' + out.map((v) => v.toString(16).padStart(2, '0')).join('');
}

function luminance (hex) {
	const h = hex.replace('#', '');
	const [r, g, b] = [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);
	return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

// Bold, filled pictograms drawn in a 200x140 box. #FG is replaced by the tile's ink colour; #000 inside a mask cuts holes.
const cut = (body, holes, extra = '') => `<defs><mask id="m"><rect width="200" height="140" fill="#fff"/>${holes}</mask></defs><g mask="url(#m)">${body}</g>${extra}`;
const CUSTOM = {
	joycon: cut(
		`<path d="M92 14H68c-15 0-26 11-26 26v60c0 15 11 26 26 26h24V14z" fill="#FG"/><path d="M108 14h24c15 0 26 11 26 26v60c0 15-11 26-26 26h-24V14z" fill="#FG"/>`,
		`<circle cx="67" cy="48" r="10.5" fill="#000"/><path d="M117 23h15c10 0 17 7 17 17v60c0 10-7 17-17 17h-15V23z" fill="#000"/>`,
		`<circle cx="133" cy="84" r="10.5" fill="#FG"/>`
	),
	gamepad: cut(
		`<path d="M50 32h100c15 0 25 8 32 23 6 12 11 26 11 40 0 15-8 25-21 25-11 0-18-6-24-17l-7-13H59l-7 13c-6 11-13 17-24 17-13 0-21-10-21-25 0-14 5-28 11-40 7-15 17-23 32-23z" fill="#FG"/>`,
		`<path d="M69 55h13v12h12v13H82v12H69V80H57V67h12z" fill="#000"/><circle cx="130" cy="63" r="5.5" fill="#000"/><circle cx="143" cy="77" r="5.5" fill="#000"/><circle cx="117" cy="77" r="5.5" fill="#000"/><circle cx="130" cy="91" r="5.5" fill="#000"/>`
	),
	remote: cut(
		`<rect x="82" y="10" width="36" height="120" rx="18" fill="#FG"/>`,
		`<circle cx="100" cy="42" r="11" fill="#000"/><circle cx="100" cy="76" r="4.5" fill="#000"/><rect x="91" y="94" width="18" height="14" rx="4" fill="#000"/>`
	),
	wiiuGamepad: cut(
		`<rect x="14" y="24" width="172" height="92" rx="22" fill="#FG"/>`,
		`<rect x="56" y="36" width="88" height="54" rx="5" fill="#000"/><circle cx="35" cy="48" r="8" fill="#000"/><circle cx="165" cy="48" r="8" fill="#000"/><path d="M31 68h8v7h7v8h-7v7h-8v-7h-7v-8h7z" fill="#000"/><circle cx="165" cy="69" r="3.5" fill="#000"/><circle cx="174" cy="78" r="3.5" fill="#000"/><circle cx="156" cy="78" r="3.5" fill="#000"/><circle cx="165" cy="87" r="3.5" fill="#000"/><circle cx="100" cy="103" r="5" fill="#000"/>`
	),
	snesController: cut(
		`<circle cx="52" cy="74" r="36" fill="#FG"/><circle cx="148" cy="74" r="36" fill="#FG"/><rect x="52" y="38" width="96" height="56" fill="#FG"/>`,
		`<path d="M46 58h12v10h10v12H58v10H46V80H36V68h10z" fill="#000"/><rect x="83" y="71" width="13" height="5" rx="2.5" transform="rotate(-28 89.5 73.5)" fill="#000"/><rect x="103" y="71" width="13" height="5" rx="2.5" transform="rotate(-28 109.5 73.5)" fill="#000"/><circle cx="148" cy="59" r="5.5" fill="#000"/><circle cx="162" cy="73" r="5.5" fill="#000"/><circle cx="134" cy="73" r="5.5" fill="#000"/><circle cx="148" cy="87" r="5.5" fill="#000"/>`
	),
	nesController: cut(
		`<rect x="20" y="34" width="160" height="72" rx="6" fill="#FG"/>`,
		`<path d="M46 56h12v10h10v12H58v10H46V78H36V66h10z" fill="#000"/><rect x="78" y="38" width="44" height="16" rx="2" fill="#000"/><rect x="78" y="64" width="44" height="16" rx="2" fill="#000"/><rect x="78" y="88" width="44" height="14" rx="2" fill="#000"/><circle cx="136" cy="78" r="8" fill="#000"/><circle cx="160" cy="78" r="8" fill="#000"/>`,
		`<rect x="84" y="69" width="13" height="6" rx="3" fill="#FG"/><rect x="103" y="69" width="13" height="6" rx="3" fill="#FG"/>`
	),
	cube: cut(
		`<path d="M50 30h100c14 0 24 10 24 24v44c0 14-10 24-24 24H50c-14 0-24-10-24-24V54c0-14 10-24 24-24z" fill="#FG"/>`,
		`<rect x="70" y="43" width="60" height="12" rx="5" fill="#000"/><circle cx="100" cy="84" r="19" fill="#000"/>`,
		`<circle cx="100" cy="84" r="6" fill="#FG"/><path d="M24 62c-12 2-17 10-14 22 3 12 13 17 25 14M176 62c12 2 17 10 14 22-3 12-13 17-25 14" fill="none" stroke="#FG" stroke-width="7" stroke-linecap="round"/>`
	),
	controller64: cut(
		`<path d="M74 22h52c11 0 18 6 20 16l4 17c9 3 15 10 20 21l7 17c6 14-2 27-15 27-10 0-17-5-22-15l-9-17H69l-9 17c-5 10-12 15-22 15-13 0-21-13-15-27l7-17c5-11 11-18 20-21l4-17c2-10 9-16 20-16z" fill="#FG"/>`,
		`<circle cx="100" cy="59" r="11" fill="#000"/><circle cx="52" cy="79" r="7" fill="#000"/><circle cx="148" cy="79" r="7" fill="#000"/><path d="M87 111h26" stroke="#000" stroke-width="7" stroke-linecap="round"/>`
	),
	win11: `<rect x="44" y="14" width="52" height="52" rx="3" fill="#FG"/><rect x="104" y="14" width="52" height="52" rx="3" fill="#FG"/><rect x="44" y="74" width="52" height="52" rx="3" fill="#FG"/><rect x="104" y="74" width="52" height="52" rx="3" fill="#FG"/>`,
	nesConsole: cut(
		`<rect x="30" y="36" width="140" height="68" rx="6" fill="#FG"/>`,
		`<rect x="30" y="48" width="140" height="10" fill="#000"/><rect x="44" y="64" width="58" height="14" rx="2" fill="#000"/><rect x="44" y="88" width="14" height="7" rx="2" fill="#000"/><rect x="64" y="88" width="14" height="7" rx="2" fill="#000"/><rect x="122" y="72" width="14" height="20" rx="3" fill="#000"/><rect x="142" y="72" width="14" height="20" rx="3" fill="#000"/>`
	),
	console: cut(
		`<rect x="38" y="40" width="124" height="60" rx="12" fill="#FG"/>`,
		`<rect x="60" y="54" width="80" height="11" rx="5" fill="#000"/><circle cx="48" cy="88" r="4" fill="#000"/><circle cx="62" cy="88" r="4" fill="#000"/><rect x="122" y="83" width="20" height="9" rx="4.5" fill="#000"/>`
	),
	handheld: cut(
		`<rect x="73" y="8" width="54" height="124" rx="12" fill="#FG"/>`,
		`<rect x="84" y="22" width="32" height="34" rx="4" fill="#000"/><path d="M86 84h8M96 84h8M86 95h8M96 95h8" stroke="#000" stroke-width="5" stroke-linecap="round"/><circle cx="114" cy="111" r="5" fill="#000"/>`
	),
	dualscreen: cut(
		`<rect x="49" y="12" width="102" height="50" rx="9" fill="#FG"/><rect x="49" y="68" width="102" height="60" rx="9" fill="#FG"/>`,
		`<rect x="58" y="20" width="84" height="34" rx="4" fill="#000"/><rect x="58" y="77" width="84" height="42" rx="4" fill="#000"/><circle cx="72" cy="101" r="5" fill="#000"/><circle cx="128" cy="101" r="5" fill="#000"/>`
	),
	ds: cut(
		`<rect x="49" y="16" width="102" height="48" rx="9" fill="#FG"/><rect x="49" y="72" width="102" height="52" rx="9" fill="#FG"/>`,
		`<rect x="58" y="24" width="84" height="32" rx="4" fill="#000"/><rect x="58" y="81" width="84" height="34" rx="4" fill="#000"/><path d="M90 104h20" stroke="#000" stroke-width="5" stroke-linecap="round"/>`
	),
	soundbar: cut(
		`<rect x="16" y="48" width="168" height="46" rx="15" fill="#FG"/>`,
		`<circle cx="48" cy="71" r="7" fill="#000"/><circle cx="74" cy="71" r="7" fill="#000"/><circle cx="100" cy="71" r="7" fill="#000"/><circle cx="126" cy="71" r="7" fill="#000"/><circle cx="152" cy="71" r="7" fill="#000"/>`,
		`<path d="M38 34c7-8 7-14 0-22M162 34c-7-8-7-14 0-22" fill="none" stroke="#FG" stroke-width="6" stroke-linecap="round"/>`
	),
	theater: cut(
		`<rect x="44" y="24" width="112" height="68" rx="8" fill="#FG"/><rect x="14" y="20" width="20" height="96" rx="6" fill="#FG"/><rect x="166" y="20" width="20" height="96" rx="6" fill="#FG"/><rect x="52" y="102" width="96" height="14" rx="6" fill="#FG"/>`,
		`<rect x="53" y="33" width="94" height="50" rx="3" fill="#000"/><circle cx="24" cy="40" r="4.5" fill="#000"/><circle cx="24" cy="64" r="6" fill="#000"/><circle cx="176" cy="40" r="4.5" fill="#000"/><circle cx="176" cy="64" r="6" fill="#000"/>`
	),
	receiver: cut(
		`<rect x="24" y="36" width="152" height="68" rx="13" fill="#FG"/>`,
		`<circle cx="64" cy="70" r="18" fill="#000"/><rect x="98" y="52" width="56" height="15" rx="4" fill="#000"/><path d="M98 84h56M98 96h36" stroke="#000" stroke-width="6" stroke-linecap="round"/>`,
		`<circle cx="64" cy="70" r="4.5" fill="#FG"/>`
	),
	speaker: cut(
		`<rect x="72" y="10" width="56" height="52" rx="9" fill="#FG"/><rect x="66" y="70" width="68" height="60" rx="12" fill="#FG"/>`,
		`<circle cx="100" cy="35" r="11" fill="#000"/><circle cx="100" cy="98" r="15" fill="#000"/>`,
		`<circle cx="100" cy="98" r="5" fill="#FG"/><path d="M44 48c-9 12-9 36 0 48M156 48c9 12 9 36 0 48" fill="none" stroke="#FG" stroke-width="7" stroke-linecap="round"/>`
	),
	headphones: `<path d="M45 78V61c0-29 22-46 55-46s55 17 55 46v17" fill="none" stroke="#FG" stroke-width="11" stroke-linecap="round"/><rect x="28" y="64" width="34" height="58" rx="16" fill="#FG"/><rect x="138" y="64" width="34" height="58" rx="16" fill="#FG"/>`,
	tower: cut(
		`<rect x="64" y="8" width="72" height="124" rx="11" fill="#FG"/>`,
		`<rect x="78" y="24" width="44" height="16" rx="4" fill="#000"/><circle cx="100" cy="62" r="8" fill="#000"/><rect x="80" y="84" width="40" height="6" rx="3" fill="#000"/><rect x="80" y="98" width="40" height="6" rx="3" fill="#000"/><rect x="80" y="112" width="24" height="6" rx="3" fill="#000"/>`
	),
	streamingbox: cut(
		`<rect x="32" y="44" width="136" height="48" rx="15" fill="#FG"/>`,
		`<circle cx="58" cy="68" r="5.5" fill="#000"/><rect x="82" y="64" width="64" height="8" rx="4" fill="#000"/>`,
		`<rect x="66" y="102" width="68" height="8" rx="4" fill="#FG"/><path d="M92 30l-8-10M108 30l8-10" fill="none" stroke="#FG" stroke-width="6" stroke-linecap="round"/>`
	),
	disc: cut(
		`<circle cx="100" cy="70" r="52" fill="#FG"/>`,
		`<circle cx="100" cy="70" r="15" fill="#000"/><circle cx="100" cy="70" r="34" fill="none" stroke="#000" stroke-width="4"/>`,
		`<circle cx="100" cy="70" r="5" fill="#FG"/>`
	),
	settop: cut(
		`<rect x="26" y="42" width="148" height="56" rx="18" fill="#FG"/>`,
		`<circle cx="54" cy="70" r="7" fill="#000"/><rect x="78" y="64" width="70" height="12" rx="6" fill="#000"/>`,
		`<rect x="52" y="104" width="22" height="7" rx="3.5" fill="#FG"/><rect x="126" y="104" width="22" height="7" rx="3.5" fill="#FG"/>`
	),
	satelliteDish: `<path d="M54 32a58 58 0 0 0 84 84c3-3 3-7 0-10L64 32c-3-3-7-3-10 0z" fill="#FG"/><path d="M96 74l26-26" stroke="#FG" stroke-width="9.5" stroke-linecap="round"/><circle cx="126" cy="44" r="9" fill="#FG"/><path d="M134 22a28 28 0 0 1 24 24M146 10a44 44 0 0 1 34 34" fill="none" stroke="#FG" stroke-width="8" stroke-linecap="round"/><path d="M72 106l-10 20h38l-8-14" fill="none" stroke="#FG" stroke-width="9" stroke-linecap="round" stroke-linejoin="round"/>`,
	cableTv: cut(
		`<rect x="32" y="18" width="136" height="82" rx="18" fill="#FG"/>`,
		`<rect x="44" y="30" width="112" height="58" rx="9" fill="#000"/>`,
		`<path d="M100 100v22M72 122h56" fill="none" stroke="#FG" stroke-width="9.5" stroke-linecap="round"/><path d="M68 59h64" stroke="#FG" stroke-width="8.5" stroke-linecap="round"/><circle cx="100" cy="59" r="11.5" fill="#FG"/>`
	),
	bluray: `<path d="M22 44c42-22 114-22 156 0-44-12-112-12-156 0z" fill="#FG"/><text x="100" y="92" text-anchor="middle" font-family="Geist" font-weight="700" font-size="44" letter-spacing="-0.5" fill="#FG">Blu-ray</text><text x="100" y="118" text-anchor="middle" font-family="Geist" font-weight="700" font-size="16" letter-spacing="6" fill="#FG">DISC</text>`,
	dvd: cut(
		`<text x="100" y="78" text-anchor="middle" font-family="Geist" font-weight="700" font-style="italic" font-size="58" letter-spacing="2" fill="#FG">DVD</text><ellipse cx="100" cy="102" rx="68" ry="16" fill="#FG"/>`,
		`<ellipse cx="100" cy="102" rx="22" ry="5" fill="#000"/>`
	),
	camera: cut(
		`<rect x="32" y="34" width="136" height="84" rx="20" fill="#FG"/><rect x="72" y="20" width="56" height="22" rx="9" fill="#FG"/>`,
		`<circle cx="100" cy="76" r="24" fill="#000"/>`,
		`<circle cx="100" cy="76" r="11.5" fill="#FG"/>`
	),
	usb: `<circle cx="100" cy="114" r="12.5" fill="#FG"/><path d="M100 108V28" stroke="#FG" stroke-width="10" stroke-linecap="round"/><path d="M100 11L85 32h30z" fill="#FG" stroke="#FG" stroke-width="4" stroke-linejoin="round"/><path d="M100 84L64 64V48M100 72l36-20V38" fill="none" stroke="#FG" stroke-width="9.5" stroke-linecap="round" stroke-linejoin="round"/><rect x="54" y="32" width="20" height="20" rx="5" fill="#FG"/><circle cx="136" cy="34" r="10" fill="#FG"/>`,
	cast: cut(
		`<rect x="34" y="18" width="132" height="82" rx="18" fill="#FG"/>`,
		`<rect x="46" y="30" width="108" height="58" rx="9" fill="#000"/><rect x="76" y="86" width="48" height="20" fill="#000"/>`,
		`<path d="M100 122V64M81 83l19-20 19 20" fill="none" stroke="#FG" stroke-width="10.5" stroke-linecap="round" stroke-linejoin="round"/>`
	),
	server: cut(
		`<rect x="46" y="12" width="108" height="32" rx="11" fill="#FG"/><rect x="46" y="54" width="108" height="32" rx="11" fill="#FG"/><rect x="46" y="96" width="108" height="32" rx="11" fill="#FG"/>`,
		`<circle cx="66" cy="28" r="5" fill="#000"/><circle cx="66" cy="70" r="5" fill="#000"/><circle cx="66" cy="112" r="5" fill="#000"/><rect x="86" y="23" width="48" height="10" rx="5" fill="#000"/><rect x="86" y="65" width="48" height="10" rx="5" fill="#000"/><rect x="86" y="107" width="48" height="10" rx="5" fill="#000"/>`
	),
	hdmi: cut(
		`<path d="M32 40h136c6 0 10 4 10 10v20c0 4-2 8-5 11l-12 13c-3 3-7 5-11 5H50c-4 0-8-2-11-5L27 81c-3-3-5-7-5-11V50c0-6 4-10 10-10z" fill="#FG"/>`,
		`<path d="M38 52h124v16l-12 14H50L38 68z" fill="#000"/>`,
		`<rect x="52" y="62" width="96" height="10" rx="5" fill="#FG"/>`
	),
	antenna: cut(
		`<rect x="34" y="42" width="132" height="74" rx="18" fill="#FG"/>`,
		`<rect x="46" y="54" width="108" height="50" rx="9" fill="#000"/>`,
		`<path d="M100 42L74 16M100 42l26-26" fill="none" stroke="#FG" stroke-width="9" stroke-linecap="round"/><circle cx="74" cy="16" r="5" fill="#FG"/><circle cx="126" cy="16" r="5" fill="#FG"/><rect x="74" y="121" width="52" height="8" rx="4" fill="#FG"/>`
	),
};

function customSvg (key, fg, withText) {
	if (!CUSTOM[key]) throw new Error('Unknown custom picture: ' + key);
	if (!withText) {
		return `<svg x="200" y="100" width="400" height="280" viewBox="0 0 200 140">${CUSTOM[key].replace(/#FG/g, fg)}</svg>`;
	}
	return `<svg x="260" y="98" width="280" height="196" viewBox="0 0 200 140">${CUSTOM[key].replace(/#FG/g, fg)}</svg>`;
}

function glyphSvg (key, fg, withText, iconScale = 1) {
	const g = GLYPHS[key];
	if (!g) throw new Error('Unknown glyph: ' + key);
	const [bx0, by0, bx1, by1] = g.bbox || [0, 0, g.w, g.h];
	const bw = bx1 - bx0, bh = by1 - by0;
	const maxW = (withText ? 440 : 490) * iconScale;
	const maxH = (withText ? 190 : 236) * iconScale;
	const boxTop = withText ? 100 : (H - maxH) / 2;
	const scale = Math.min(maxW / bw, maxH / bh);
	const dw = bw * scale, dh = bh * scale;
	const x = (W - dw) / 2;
	const y = withText ? boxTop + (190 - dh) * (dh < 130 ? 0.65 : 0.5) : (H - dh) / 2;
	return `<svg x="${x.toFixed(1)}" y="${y.toFixed(1)}" width="${dw.toFixed(1)}" height="${dh.toFixed(1)}" viewBox="${bx0} ${by0} ${bw} ${bh}"><path fill="${fg}" d="${g.d}"/></svg>`;
}

function textSvg (text, fg, size) {
	const px = size || (text.length > 18 ? 27 : text.length > 14 ? 30 : text.length > 10 ? 33 : 35);
	return `<text x="${W / 2}" y="370" text-anchor="middle" font-family="Geist" font-weight="700" font-size="${px}" letter-spacing="${text.length > 14 ? 1.2 : 2}" fill="${fg}">${esc(text)}</text>`;
}

const TILES = [
	// ---------- Game Consoles ----------
	['ps5', 'Game Consoles', 'PlayStation 5', '#0052B4', 'playstation5', null],
	['ps4', 'Game Consoles', 'PlayStation 4', '#0052B4', 'playstation4', null],
	['ps3', 'Game Consoles', 'PlayStation 3', '#0052B4', 'playstation3', null],
	['ps2', 'Game Consoles', 'PlayStation 2', '#0052B4', 'playstation2', null],
	['ps1', 'Game Consoles', 'PlayStation', '#0052B4', 'playstation', null],
	['psp', 'Game Consoles', 'PlayStation Portable', '#0052B4', 'playstationportable', null],
	['xbox-series', 'Game Consoles', 'Xbox Series X|S', '#107C10', 'fa-xbox', 'XBOX SERIES X|S'],
	['xbox-one', 'Game Consoles', 'Xbox One', '#107C10', 'fa-xbox', 'XBOX ONE'],
	['xbox-360', 'Game Consoles', 'Xbox 360', '#107C10', 'fa-xbox', 'XBOX 360'],
	['xbox', 'Game Consoles', 'Xbox', '#107C10', 'fa-xbox', null],
	['switch2', 'Game Consoles', 'Nintendo Switch 2', '#E60012', 'custom:joycon', 'SWITCH 2'],
	['switch-text', 'Game Consoles', 'Nintendo Switch (Label)', '#E60012', 'custom:joycon', 'NINTENDO SWITCH', '#fff', 30],
	['switch', 'Game Consoles', 'Nintendo Switch', '#E60012', 'custom:joycon', null],
	['wiiu', 'Game Consoles', 'Nintendo Wii U', '#009ac7', 'custom:wiiuGamepad', 'WII U'],
	['wii', 'Game Consoles', 'Nintendo Wii', '#5f6672', 'custom:remote', 'WII'],
	['snes', 'Game Consoles', 'Super Nintendo', '#6a4ba3', 'custom:snesController', 'SUPER NINTENDO'],
	['nes', 'Game Consoles', 'Nintendo NES', '#555961', 'custom:nesController', 'NINTENDO NES'],
	['steam-machine', 'Game Consoles', 'Steam Machine', '#171a21', 'steam', 'STEAM MACHINE'],
	['steam-deck', 'Game Consoles', 'Steam Deck', '#1A9FFF', 'steamdeck', null],
	['steam', 'Game Consoles', 'Steam', '#1b2838', 'steam', null],
	['retropie', 'Game Consoles', 'RetroPie', '#cc0000', 'retropie', null],
	['retroarch', 'Game Consoles', 'RetroArch', '#2b2d42', 'retroarch', null, '#F5F8FF', undefined, 0.85],
	['stadia', 'Game Consoles', 'Stadia', '#cd2640', 'stadia', null, '#F5F8FF', undefined, 0.88],
	['quest', 'Game Consoles', 'Meta Quest', '#1c3f94', 'quest', null],
	['sega', 'Game Consoles', 'Sega', '#1c4fa1', 'sega', null],
	['atari', 'Game Consoles', 'Atari', '#9b1c1c', 'atari', null],

	// ---------- Streaming Boxes ----------
	['shield', 'Streaming Boxes', 'NVIDIA Shield', '#3f7d00', 'nvidia', null],
	['fire-tv', 'Streaming Boxes', 'Fire TV', '#0f79af', 'fa-amazon', null],
	['apple-tv', 'Streaming Boxes', 'Apple TV', '#2b2b33', 'appletv', null, '#F5F8FF', undefined, 0.78],
	['google-tv', 'Streaming Boxes', 'Google TV Streamer', '#3b6fd4', 'googletv', null],
	['chromecast', 'Streaming Boxes', 'Chromecast', '#4285F4', 'googlecast', null],
	['roku', 'Streaming Boxes', 'Roku', '#662D91', 'roku', null],
	['mi-box', 'Streaming Boxes', 'Xiaomi TV Box', '#e2570a', 'xiaomi', null],
	['raspberry-pi', 'Streaming Boxes', 'Raspberry Pi', '#a22846', 'raspberrypi', null],
	['kodi', 'Streaming Boxes', 'Kodi', '#1287ad', 'kodi', null],
	['plex', 'Streaming Boxes', 'Plex', '#25272b', 'plex', null],
	['jellyfin', 'Streaming Boxes', 'Jellyfin', '#00a4dc', 'jellyfin', null],
	['emby', 'Streaming Boxes', 'Emby', '#3d8c38', 'emby', null],
	['home-assistant', 'Streaming Boxes', 'Home Assistant', '#18BCF2', 'homeassistant', null],
	['homebridge', 'Streaming Boxes', 'Homebridge', '#491F59', 'homebridge', null],
	['streaming-box', 'Streaming Boxes', 'Streaming Box', '#3a4256', 'custom:streamingbox', 'STREAMING BOX'],

	// ---------- Computers ----------
	['windows-11', 'Computers', 'Windows 11', '#0067b8', 'custom:win11', 'WINDOWS 11'],
	['windows-10', 'Computers', 'Windows 10', '#0078d4', 'fa-windows', 'WINDOWS 10'],
	['windows', 'Computers', 'Windows', '#0b5cad', 'custom:win11', null],
	['macos', 'Computers', 'macOS', '#3a3a44', 'macos', null],
	['linux', 'Computers', 'Linux', '#2d3138', 'linux', null],
	['omarchy', 'Computers', 'Omarchy', '#1a1b26', 'omarchy', null, '#9ECE6A'],
	['arch', 'Computers', 'Arch Linux', '#1793D1', 'archlinux', null],
	['ubuntu', 'Computers', 'Ubuntu', '#E95420', 'ubuntu', null],
	['linux-mint', 'Computers', 'Linux Mint', '#78a832', 'linuxmint', null],
	['fedora', 'Computers', 'Fedora', '#3f8fc4', 'fedora', null],
	['debian', 'Computers', 'Debian', '#A81D33', 'debian', null],
	['steamos', 'Computers', 'SteamOS', '#1b2838', 'steam', 'STEAMOS'],
	['cachyos', 'Computers', 'CachyOS', '#008f73', 'cachyos', null],
	['endeavouros', 'Computers', 'EndeavourOS', '#5b5bd6', 'endeavouros', null],
	['popos', 'Computers', 'Pop!_OS', '#3b9eb5', 'popos', null],
	['nixos', 'Computers', 'NixOS', '#4469b0', 'nixos', null],
	['manjaro', 'Computers', 'Manjaro', '#2f9e87', 'manjaro', null],
	['zorin', 'Computers', 'Zorin OS', '#1c8dd1', 'zorin', null],
	['android', 'Computers', 'Android', '#2f9e5b', 'android', null, '#F5F8FF', undefined, 0.86],
	['pc', 'Computers', 'PC', '#3b4256', 'custom:tower', 'PC'],

	// ---------- Audio & Home Cinema ----------
	['soundbar', 'Audio & Home Cinema', 'Soundbar', '#39404f', 'custom:soundbar', 'SOUNDBAR'],
	['home-theater', 'Audio & Home Cinema', 'Home Theater', '#3b2a56', 'custom:theater', 'HOME THEATER'],
	['av-receiver', 'Audio & Home Cinema', 'AV Receiver', '#2d3640', 'custom:receiver', 'AV RECEIVER'],
	['sonos', 'Audio & Home Cinema', 'Sonos', '#222222', 'sonos', null],
	['bose', 'Audio & Home Cinema', 'Bose', '#1e1e22', 'bose', null],
	['denon', 'Audio & Home Cinema', 'Denon', '#0b131a', 'denon', null],
	['yamaha', 'Audio & Home Cinema', 'Yamaha', '#3e1a63', 'yamahacorporation', null],

	// ---------- Other ----------
	['blu-ray', 'Other', 'Blu-ray Player', '#0066CC', 'custom:bluray', null],
	['dvd', 'Other', 'DVD Player', '#6D28D9', 'custom:dvd', null],
	['set-top-box', 'Other', 'Set-top Box', '#0284C7', 'custom:settop', 'SET-TOP BOX'],
	['satellite', 'Other', 'Satellite TV', '#2563EB', 'custom:satelliteDish', 'SATELLITE TV'],
	['cable-tv', 'Other', 'Cable TV', '#4F46E5', 'custom:cableTv', 'CABLE TV'],
	['camera', 'Other', 'Camera', '#0D9488', 'custom:camera', 'CAMERA'],
	['usb', 'Other', 'USB Media', '#7C3AED', 'custom:usb', 'USB MEDIA'],
	['airplay', 'Other', 'AirPlay', '#007AFF', 'airplayvideo', null],
	['screen-share', 'Other', 'Screen Share', '#0891B2', 'custom:cast', 'SCREEN SHARE'],
	['media-server', 'Other', 'Media Server', '#4338CA', 'custom:server', 'MEDIA SERVER'],
	['hdmi', 'Other', 'HDMI', '#1D4ED8', 'custom:hdmi', 'HDMI'],
	['live-tv', 'Other', 'Live TV', '#059669', 'custom:antenna', 'LIVE TV']
];

// Make a bold Geist instance from Lumen's bundled font so the tiles use the same typeface as Lumen.
function geistBold () {
	const work = join(tmpdir(), 'lumen-geist-input-logos');
	const out = join(work, 'out');
	const ttFont = join(out, 'Geist-Bold.ttf');
	if (!existsSync(ttFont)) {
		mkdirSync(out, {recursive: true});
		const src = join(work, 'geist-wght.woff2');
		copyFileSync(join(ROOT, 'app/src/assets/geist-wght.woff2'), src);
		const made = spawnSync('woff2_decompress', [src], {cwd: work, stdio: 'inherit'});
		if (made.status !== 0) throw new Error('woff2_decompress failed');
		renameSync(join(work, 'geist-wght.ttf'), join(work, 'GeistVariable.ttf'));
		const py = `from fontTools.ttLib import TTFont\nfrom fontTools.varLib import instancer\nf=TTFont(${JSON.stringify(join(work, 'GeistVariable.ttf'))})\ni=instancer.instantiateVariableFont(f, {'wght': 700})\nfor r in i['name'].names:\n    if r.nameID in (1,16): r.string='Geist'\n    if r.nameID in (2,17): r.string='Bold'\n    if r.nameID == 4: r.string='Geist Bold'\n    if r.nameID == 6: r.string='Geist-Bold'\ni['OS/2'].usWeightClass=700\ni.save(${JSON.stringify(ttFont)})`;
		const inst = spawnSync('python3', ['-c', py], {stdio: 'inherit'});
		if (inst.status !== 0) throw new Error('fontTools Geist instancing failed');
	}
	const conf = join(work, 'fonts.conf');
	writeFileSync(conf, `<?xml version="1.0"?>\n<!DOCTYPE fontconfig SYSTEM "fonts.dtd">\n<fontconfig><dir>${out}</dir><cachedir>${join(work, 'cache')}</cachedir></fontconfig>\n`);
	return conf;
}

mkdirSync(OUT, {recursive: true});
for (const old of readdirSync(OUT)) if (old.endsWith('.svg') || old.endsWith('.png')) unlinkSync(join(OUT, old));
const fontConf = geistBold();

for (const [id, group, title, bg, glyph, text, fg = '#F5F8FF', textSize, iconScale = 1] of TILES) {
	const fillBg = Array.isArray(bg) ? bg[0] : bg;
	let body = '';
	if (glyph.startsWith('custom:')) body += customSvg(glyph.slice(7), fg, !!text);
	else body += glyphSvg(glyph, fg, !!text, iconScale);
	if (text) body += textSvg(text, fg, textSize);
	const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}">
<rect width="${W}" height="${H}" fill="${fillBg}"/>
<g style="filter:drop-shadow(0 8px 14px rgba(0,0,0,0.28))">${body}</g>
</svg>\n`;
	const svgPath = join(tmpdir(), `lumen-input-${id}.svg`);
	writeFileSync(svgPath, svg);
	const pngPath = join(OUT, id + '.png');
	const made = spawnSync('rsvg-convert', ['-w', '400', '-h', '240', svgPath, '-o', pngPath], {stdio: 'inherit', env: {...process.env, FONTCONFIG_FILE: fontConf}});
	unlinkSync(svgPath);
	if (made.status !== 0) throw new Error(`rsvg-convert failed for ${id}`);
}

const groups = [...new Set(TILES.map((t) => t[1]))];
const logos = TILES.map(([id, group, title, , , , ,]) => ({id, group, title, file: id + '.png'}));
writeFileSync(join(OUT, 'catalog.json'), JSON.stringify({groups, logos}, null, 1) + '\n');

// Keep the app's catalogue in step with the generated tiles.
const configTs = `// Generated by tools/gen_input_logos.mjs. Pictures live in app/public/icons/inputs/logos/.
export interface InputLogo {
	id: string;
	group: string;
	title: string;
	file: string;
}

export const INPUT_LOGO_GROUPS: string[] = ${JSON.stringify(groups)};

export const INPUT_LOGOS: InputLogo[] = ${JSON.stringify(logos, null, '\t').replace(/\n/g, '\n')};
`;
writeFileSync(join(ROOT, 'app/src/config/inputLogos.ts'), configTs);
console.log(`Wrote ${TILES.length} input logo tiles to ${OUT} and app/src/config/inputLogos.ts`);
