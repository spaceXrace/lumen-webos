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
		`<rect x="57" y="12" width="35" height="116" rx="17.5" fill="#FG"/><rect x="108" y="12" width="35" height="116" rx="17.5" fill="#FG"/>`,
		`<circle cx="74.5" cy="44" r="7.5" fill="#000"/><circle cx="125.5" cy="96" r="7.5" fill="#000"/><rect x="68" y="92" width="13" height="4.5" rx="2.25" fill="#000"/><rect x="119" y="39" width="13" height="4.5" rx="2.25" fill="#000"/>`
	),
	gamepad: cut(
		`<path d="M50 32h100c15 0 25 8 32 23 6 12 11 26 11 40 0 15-8 25-21 25-11 0-18-6-24-17l-7-13H59l-7 13c-6 11-13 17-24 17-13 0-21-10-21-25 0-14 5-28 11-40 7-15 17-23 32-23z" fill="#FG"/>`,
		`<path d="M69 55h13v12h12v13H82v12H69V80H57V67h12z" fill="#000"/><circle cx="130" cy="63" r="5.5" fill="#000"/><circle cx="143" cy="77" r="5.5" fill="#000"/><circle cx="117" cy="77" r="5.5" fill="#000"/><circle cx="130" cy="91" r="5.5" fill="#000"/>`
	),
	remote: cut(
		`<rect x="82" y="10" width="36" height="120" rx="18" fill="#FG"/>`,
		`<circle cx="100" cy="42" r="11" fill="#000"/><circle cx="100" cy="76" r="4.5" fill="#000"/><rect x="91" y="94" width="18" height="14" rx="4" fill="#000"/>`
	),
	gamepadWide: cut(
		`<path d="M48 31h104c14 0 25 9 32 25 6 13 10 26 10 39 0 13-8 23-20 23-10 0-17-6-23-16l-7-13H56l-7 13c-6 10-13 16-23 16-12 0-20-10-20-23 0-13 4-26 10-39 7-16 18-25 32-25z" fill="#FG"/>`,
		`<rect x="58" y="50" width="84" height="40" rx="9" fill="#000"/><circle cx="42" cy="47" r="8" fill="#000"/><circle cx="158" cy="47" r="8" fill="#000"/>`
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
		`<rect x="72" y="14" width="56" height="12" rx="5" fill="#FG"/><rect x="24" y="34" width="76" height="46" rx="8" fill="#FG"/><rect x="116" y="26" width="18" height="50" rx="6" fill="#FG"/><rect x="140" y="26" width="18" height="50" rx="6" fill="#FG"/><rect x="164" y="26" width="12" height="50" rx="5" fill="#FG"/><rect x="50" y="92" width="100" height="26" rx="8" fill="#FG"/><rect x="158" y="92" width="22" height="26" rx="6" fill="#FG"/>`,
		`<rect x="31" y="41" width="62" height="32" rx="4" fill="#000"/><circle cx="64" cy="105" r="4.5" fill="#000"/><circle cx="100" cy="105" r="4.5" fill="#000"/><circle cx="136" cy="105" r="4.5" fill="#000"/><circle cx="169" cy="105" r="5" fill="#000"/>`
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
		`<rect x="30" y="42" width="140" height="58" rx="13" fill="#FG"/>`,
		`<circle cx="56" cy="71" r="6" fill="#000"/><rect x="80" y="61" width="64" height="7" rx="3.5" fill="#000"/><rect x="80" y="75" width="40" height="7" rx="3.5" fill="#000"/>`,
		`<path d="M132 114h38M151 114v-10" fill="none" stroke="#FG" stroke-width="7" stroke-linecap="round"/>`
	),
	camera: cut(
		`<path d="M52 34l11-15h46l11 15h28c9 0 16 7 16 16v48c0 9-7 16-16 16H52c-9 0-16-7-16-16V50c0-9 7-16 16-16z" fill="#FG"/>`,
		`<circle cx="100" cy="72" r="23" fill="#000"/>`,
		`<circle cx="100" cy="72" r="10" fill="#FG"/><path d="M66 120h68" fill="none" stroke="#FG" stroke-width="7" stroke-linecap="round"/>`
	),
	usb: cut(
		`<rect x="82" y="10" width="36" height="40" rx="8" fill="#FG"/><path d="M72 48h56c6 0 10 4 10 10v30c0 10-8 18-18 18H80c-10 0-18-8-18-18V58c0-6 4-10 10-10z" fill="#FG"/><rect x="90" y="102" width="20" height="30" rx="10" fill="#FG"/>`,
		`<rect x="90" y="20" width="8" height="10" rx="2" fill="#000"/><rect x="102" y="20" width="8" height="10" rx="2" fill="#000"/><circle cx="100" cy="74" r="8" fill="#000"/>`
	),
	cast: cut(
		`<rect x="36" y="24" width="128" height="80" rx="13" fill="#FG"/>`,
		`<rect x="47" y="35" width="106" height="58" rx="6" fill="#000"/>`,
		`<path d="M52 116a30 30 0 0 1 30 30M52 98a48 48 0 0 1 48 48M52 122a6 6 0 0 1 6 6" fill="none" stroke="#FG" stroke-width="8" stroke-linecap="round"/>`
	),
	server: cut(
		`<rect x="52" y="10" width="96" height="32" rx="7" fill="#FG"/><rect x="52" y="54" width="96" height="32" rx="7" fill="#FG"/><rect x="52" y="98" width="96" height="32" rx="7" fill="#FG"/>`,
		`<circle cx="68" cy="26" r="4" fill="#000"/><circle cx="68" cy="70" r="4" fill="#000"/><circle cx="68" cy="114" r="4" fill="#000"/><rect x="86" y="22" width="46" height="8" rx="4" fill="#000"/><rect x="86" y="66" width="46" height="8" rx="4" fill="#000"/><rect x="86" y="110" width="46" height="8" rx="4" fill="#000"/>`
	),
	hdmi: cut(
		`<path d="M42 50h116l20 22-20 22H42L22 72z" fill="#FG"/>`,
		`<rect x="54" y="58" width="92" height="6" rx="3" fill="#000"/><rect x="54" y="69" width="92" height="6" rx="3" fill="#000"/><rect x="54" y="80" width="92" height="6" rx="3" fill="#000"/>`
	),
	antenna: `<path d="M100 54V16M100 54L61 16M100 54l39-38" fill="none" stroke="#FG" stroke-width="10" stroke-linecap="round"/><path d="M70 106c0-22 13-36 30-36s30 14 30 36z" fill="#FG"/><path d="M86 112v12M114 112v12" fill="none" stroke="#FG" stroke-width="8" stroke-linecap="round"/>`,
};

function customSvg (key, fg) {
	if (!CUSTOM[key]) throw new Error('Unknown custom picture: ' + key);
	return `<svg x="230" y="42" width="340" height="238" viewBox="0 0 200 140">${CUSTOM[key].replace(/#FG/g, fg)}</svg>`;
}

function glyphSvg (key, fg, withText) {
	const g = GLYPHS[key];
	if (!g) throw new Error('Unknown glyph: ' + key);
	const [bx0, by0, bx1, by1] = g.bbox || [0, 0, g.w, g.h];
	const bw = bx1 - bx0, bh = by1 - by0;
	const maxW = withText ? 540 : 670;
	const maxH = withText ? 230 : 300;
	const boxTop = withText ? 30 : (H - maxH) / 2;
	const scale = Math.min(maxW / bw, maxH / bh);
	const dw = bw * scale, dh = bh * scale;
	const x = (W - dw) / 2;
	const y = boxTop + (maxH - dh) / 2;
	return `<svg x="${x.toFixed(1)}" y="${y.toFixed(1)}" width="${dw.toFixed(1)}" height="${dh.toFixed(1)}" viewBox="${bx0} ${by0} ${bw} ${bh}"><path fill="${fg}" d="${g.d}"/></svg>`;
}

function textSvg (text, fg, size) {
	const px = size || (text.length > 18 ? 31 : text.length > 14 ? 35 : text.length > 10 ? 40 : 44);
	return `<text x="${W / 2}" y="410" text-anchor="middle" font-family="Geist" font-weight="700" font-size="${px}" letter-spacing="${text.length > 14 ? 1.2 : 2}" fill="${fg}">${esc(text)}</text>`;
}

const TILES = [
	// ---------- Game Consoles ----------
	['ps5', 'Game Consoles', 'PlayStation 5', '#0070D1', 'playstation5', null],
	['ps4', 'Game Consoles', 'PlayStation 4', '#003791', 'playstation4', null],
	['ps3', 'Game Consoles', 'PlayStation 3', '#1f6fb2', 'playstation3', null],
	['ps2', 'Game Consoles', 'PlayStation 2', '#1b2a6b', 'playstation2', null],
	['ps1', 'Game Consoles', 'PlayStation', '#3b4d7a', 'playstation', null],
	['psp', 'Game Consoles', 'PlayStation Portable', '#253a63', 'playstationportable', null],
	['psvita', 'Game Consoles', 'PlayStation Vita', '#174a8b', 'playstationvita', null],
	['xbox-series', 'Game Consoles', 'Xbox Series X|S', '#107C10', 'fa-xbox', 'XBOX SERIES X|S'],
	['xbox-one', 'Game Consoles', 'Xbox One', '#0e6b0e', 'fa-xbox', 'XBOX ONE'],
	['xbox-360', 'Game Consoles', 'Xbox 360', '#1b7a1b', 'fa-xbox', 'XBOX 360'],
	['xbox', 'Game Consoles', 'Xbox', '#2d7d2d', 'fa-xbox', 'XBOX'],
	['switch2', 'Game Consoles', 'Nintendo Switch 2', '#d32f2f', 'custom:joycon', 'SWITCH 2'],
	['switch', 'Game Consoles', 'Nintendo Switch', '#e60012', 'custom:joycon', 'NINTENDO SWITCH', '#fff', 34],
	['wiiu', 'Game Consoles', 'Nintendo Wii U', '#1e88e5', 'custom:gamepadWide', 'WII U'],
	['wii', 'Game Consoles', 'Nintendo Wii', '#9e9e9e', 'custom:remote', 'NINTENDO WII', '#fff', 38],
	['gamecube', 'Game Consoles', 'Nintendo GameCube', '#4f3a8f', 'custom:cube', 'GAMECUBE'],
	['n64', 'Game Consoles', 'Nintendo 64', '#2e7d32', 'custom:controller64', 'NINTENDO 64'],
	['snes', 'Game Consoles', 'Super Nintendo', '#6a4ba3', 'custom:console', 'SUPER NINTENDO'],
	['nes', 'Game Consoles', 'Nintendo NES', '#8c8c8c', 'custom:console', 'NINTENDO NES'],
	['3ds', 'Game Consoles', 'Nintendo 3DS', '#c62828', 'custom:dualscreen', 'NINTENDO 3DS'],
	['ds', 'Game Consoles', 'Nintendo DS', '#455a64', 'custom:ds', 'NINTENDO DS'],
	['gameboy', 'Game Consoles', 'Game Boy', '#7b6b43', 'custom:handheld', 'GAME BOY'],
	['steam-machine', 'Game Consoles', 'Steam Machine', '#171a21', 'steam', 'STEAM MACHINE'],
	['steam-deck', 'Game Consoles', 'Steam Deck', '#1A9FFF', 'steamdeck', null],
	['steam', 'Game Consoles', 'Steam', '#1b2838', 'steam', null],
	['retropie', 'Game Consoles', 'RetroPie', '#cc0000', 'retropie', null],
	['retroarch', 'Game Consoles', 'RetroArch', '#2b2d42', 'retroarch', 'RETROARCH'],
	['stadia', 'Game Consoles', 'Stadia', '#cd2640', 'stadia', null],
	['quest', 'Game Consoles', 'Meta Quest', '#1c3f94', 'quest', 'META QUEST'],
	['sega', 'Game Consoles', 'Sega', '#1c4fa1', 'sega', null],
	['atari', 'Game Consoles', 'Atari', '#9b1c1c', 'atari', null],

	// ---------- Streaming Boxes ----------
	['shield', 'Streaming Boxes', 'NVIDIA Shield', '#3f7d00', 'nvidia', 'NVIDIA SHIELD'],
	['fire-tv-stick', 'Streaming Boxes', 'Fire TV Stick', '#0f79af', 'fa-amazon', 'FIRE TV STICK'],
	['fire-tv-cube', 'Streaming Boxes', 'Fire TV Cube', '#165d8a', 'fa-amazon', 'FIRE TV CUBE'],
	['apple-tv', 'Streaming Boxes', 'Apple TV', '#2b2b33', 'appletv', null],
	['google-tv', 'Streaming Boxes', 'Google TV Streamer', '#3b6fd4', 'googletv', null],
	['chromecast', 'Streaming Boxes', 'Chromecast', '#4285F4', 'googlecast', 'CHROMECAST'],
	['roku', 'Streaming Boxes', 'Roku', '#662D91', 'roku', null],
	['mi-box', 'Streaming Boxes', 'Xiaomi TV Box', '#e2570a', 'xiaomi', 'XIAOMI TV BOX'],
	['raspberry-pi', 'Streaming Boxes', 'Raspberry Pi', '#a22846', 'raspberrypi', null],
	['kodi', 'Streaming Boxes', 'Kodi', '#1287ad', 'kodi', null],
	['plex', 'Streaming Boxes', 'Plex', '#25272b', 'plex', null],
	['jellyfin', 'Streaming Boxes', 'Jellyfin', '#00a4dc', 'jellyfin', 'JELLYFIN'],
	['emby', 'Streaming Boxes', 'Emby', '#3d8c38', 'emby', 'EMBY'],
	['home-assistant', 'Streaming Boxes', 'Home Assistant', '#18BCF2', 'homeassistant', 'HOME ASSISTANT'],
	['homebridge', 'Streaming Boxes', 'Homebridge', '#491F59', 'homebridge', 'HOMEBRIDGE'],
	['streaming-box', 'Streaming Boxes', 'Streaming Box', '#3a4256', 'custom:streamingbox', 'STREAMING BOX'],

	// ---------- Computers ----------
	['windows-11', 'Computers', 'Windows 11', '#0067b8', 'fa-windows', 'WINDOWS 11'],
	['windows-10', 'Computers', 'Windows 10', '#0078d4', 'fa-windows', 'WINDOWS 10'],
	['windows', 'Computers', 'Windows', '#0b5cad', 'fa-windows', 'WINDOWS'],
	['macos', 'Computers', 'macOS', '#3a3a44', 'macos', null],
	['linux', 'Computers', 'Linux', '#2d3138', 'linux', 'LINUX'],
	['omarchy', 'Computers', 'Omarchy', '#9ECE6A', 'omarchy', 'OMARCHY', '#9ECE6A'],
	['arch', 'Computers', 'Arch Linux', '#1793D1', 'archlinux', 'ARCH LINUX'],
	['ubuntu', 'Computers', 'Ubuntu', '#E95420', 'ubuntu', 'UBUNTU'],
	['linux-mint', 'Computers', 'Linux Mint', '#78a832', 'linuxmint', 'LINUX MINT'],
	['fedora', 'Computers', 'Fedora', '#3f8fc4', 'fedora', 'FEDORA'],
	['debian', 'Computers', 'Debian', '#A81D33', 'debian', 'DEBIAN'],
	['steamos', 'Computers', 'SteamOS', '#1b2838', 'steam', 'STEAMOS'],
	['cachyos', 'Computers', 'CachyOS', '#008f73', 'cachyos', 'CACHYOS'],
	['endeavouros', 'Computers', 'EndeavourOS', '#5b5bd6', 'endeavouros', 'ENDEAVOUROS'],
	['popos', 'Computers', 'Pop!_OS', '#3b9eb5', 'popos', 'POP!_OS'],
	['nixos', 'Computers', 'NixOS', '#4469b0', 'nixos', 'NIXOS'],
	['manjaro', 'Computers', 'Manjaro', '#2f9e87', 'manjaro', 'MANJARO'],
	['zorin', 'Computers', 'Zorin OS', '#1c8dd1', 'zorin', 'ZORIN OS'],
	['android', 'Computers', 'Android', '#2f9e5b', 'android', 'ANDROID'],
	['pc', 'Computers', 'PC', '#3b4256', 'custom:tower', 'PC'],

	// ---------- Audio & Home Cinema ----------
	['soundbar', 'Audio & Home Cinema', 'Soundbar', '#39404f', 'custom:soundbar', 'SOUNDBAR'],
	['home-theater', 'Audio & Home Cinema', 'Home Theater', '#3b2a56', 'custom:theater', 'HOME THEATER'],
	['av-receiver', 'Audio & Home Cinema', 'AV Receiver', '#2d3640', 'custom:receiver', 'AV RECEIVER'],
	['sonos', 'Audio & Home Cinema', 'Sonos', '#222222', 'sonos', null],
	['bose', 'Audio & Home Cinema', 'Bose', '#1e1e22', 'bose', null],
	['dolby-atmos', 'Audio & Home Cinema', 'Dolby Atmos', '#2b2d35', 'dolby', 'DOLBY ATMOS'],
	['speakers', 'Audio & Home Cinema', 'Speakers', '#704a2e', 'custom:speaker', 'SPEAKERS'],
	['headphones', 'Audio & Home Cinema', 'Headphones', '#4a355e', 'custom:headphones', 'HEADPHONES'],
	['denon', 'Audio & Home Cinema', 'Denon', '#0b131a', 'denon', null],
	['yamaha', 'Audio & Home Cinema', 'Yamaha', '#3e1a63', 'yamahacorporation', 'YAMAHA'],

	// ---------- Other ----------
	['blu-ray', 'Other', 'Blu-ray Player', '#1c4fa1', 'custom:disc', 'BLU-RAY'],
	['dvd', 'Other', 'DVD Player', '#5b3a8c', 'custom:disc', 'DVD'],
	['set-top-box', 'Other', 'Set-top Box', '#3f4a5e', 'custom:settop', 'SET-TOP BOX'],
	['satellite', 'Other', 'Satellite TV', '#2d4a6b', 'satellite', 'SATELLITE TV'],
	['cable-tv', 'Other', 'Cable TV', '#4c566a', 'custom:settop', 'CABLE TV'],
	['camera', 'Other', 'Camera', '#3d5a52', 'custom:camera', 'CAMERA'],
	['usb', 'Other', 'USB Media', '#4a5268', 'custom:usb', 'USB MEDIA'],
	['airplay', 'Other', 'AirPlay', '#2c3440', 'airplayvideo', 'AIRPLAY'],
	['screen-share', 'Other', 'Screen Share', '#384d6b', 'custom:cast', 'SCREEN SHARE'],
	['media-server', 'Other', 'Media Server', '#45506b', 'custom:server', 'MEDIA SERVER'],
	['hdmi', 'Other', 'HDMI', '#3b4256', 'custom:hdmi', 'HDMI'],
	['live-tv', 'Other', 'Live TV', '#35665f', 'custom:antenna', 'LIVE TV'],
	['lg-tv', 'Other', 'LG TV', '#8a1730', 'lg', 'LG TV'],
	['samsung-tv', 'Other', 'Samsung TV', '#1c3f8a', 'samsung', 'TV'],
	['sony-tv', 'Other', 'Sony TV', '#2b303a', 'sony', 'TV'],
	['retro-console', 'Other', 'Retro Console', '#5a3b74', 'custom:gamepad', 'RETRO CONSOLE']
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

for (const [id, group, title, bg, glyph, text, fg = '#F5F8FF', textSize] of TILES) {
	const accentRaw = (Array.isArray(bg) ? bg[0] : bg);
	const accent = luminance(accentRaw) < 0.16 ? '#4f7cff' : accentRaw;
	const top = mix('#111c32', accent, 0.16);
	const mid = mix('#0b1324', accent, 0.06);
	const bottom = mix('#060a13', accent, 0.03);
	let body = '';
	if (glyph.startsWith('custom:')) body += customSvg(glyph.slice(7), fg);
	else body += glyphSvg(glyph, fg, !!text);
	if (text) body += textSvg(text, fg, textSize);
	const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}">
<defs>
<linearGradient id="bg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${top}"/><stop offset="0.55" stop-color="${mid}"/><stop offset="1" stop-color="${bottom}"/></linearGradient>
<radialGradient id="accent" cx="78%" cy="8%" r="92%"><stop offset="0" stop-color="${accent}" stop-opacity="0.50"/><stop offset="0.48" stop-color="${accent}" stop-opacity="0.14"/><stop offset="1" stop-color="${accent}" stop-opacity="0"/></radialGradient>
<radialGradient id="teal" cx="10%" cy="98%" r="82%"><stop offset="0" stop-color="#34c8d8" stop-opacity="0.22"/><stop offset="1" stop-color="#34c8d8" stop-opacity="0"/></radialGradient>
<radialGradient id="violet" cx="98%" cy="92%" r="72%"><stop offset="0" stop-color="#8b5cf6" stop-opacity="0.22"/><stop offset="1" stop-color="#8b5cf6" stop-opacity="0"/></radialGradient>
<linearGradient id="sheen" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity="0.16"/><stop offset="0.42" stop-color="#fff" stop-opacity="0"/></linearGradient>
</defs>
<rect width="${W}" height="${H}" fill="url(#bg)"/>
<rect width="${W}" height="${H}" fill="url(#accent)"/>
<rect width="${W}" height="${H}" fill="url(#teal)"/>
<rect width="${W}" height="${H}" fill="url(#violet)"/>
<g style="filter:drop-shadow(0 10px 18px rgba(0,0,0,0.38))">${body}</g>
<rect width="${W}" height="${H}" fill="url(#sheen)"/>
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
