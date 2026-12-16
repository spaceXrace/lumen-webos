// Pictures for the Sources row and the Inputs panel: the generated brand tiles in
// config/inputLogos.ts, or a picture from a URL the user pasted.
// Stored per input appId in config.inputLogos as a logo id or `url:<address>`; missing or ''
// keeps LG's own input icon.

import {INPUT_LOGOS} from '../config/inputLogos';

export const INPUT_LOGO_DIR = 'icons/inputs/logos/';
export const INPUT_LOGO_URL_PREFIX = 'url:';
export const INPUT_LOGO_CUSTOM = 'Custom';
export const INPUT_LOGO_DEFAULT = 'default';
export const INPUT_LOGO_URL = 'url';

const BY_ID: Record<string, string> = {};
for (const logo of INPUT_LOGOS) BY_ID[logo.id] = logo.file;

/** The image address for a stored choice (a logo id or url:...), or null when it is not valid. */
export function inputLogoUrl (value: string | undefined): string | null {
	if (!value) return null;
	if (value.indexOf(INPUT_LOGO_URL_PREFIX) === 0) {
		const url = value.slice(INPUT_LOGO_URL_PREFIX.length);
		return validInputImageUrl(url) ? url : null;
	}
	const file = BY_ID[value];
	return file ? INPUT_LOGO_DIR + file : null;
}

/** A full http(s) image address or a data:image address; anything else is refused. */
export function validInputImageUrl (raw: string): boolean {
	const url = raw.trim();
	if (!url || url.length > 1048576) return false;
	if (/^data:image\/[a-z0-9.+-]+(;base64)?,/i.test(url)) return true;
	return /^https?:\/\/[^\s]+$/i.test(url);
}

export function cleanInputLogos (raw: unknown): Record<string, string> {
	const out: Record<string, string> = {};
	if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return out;
	for (const key of Object.keys(raw as Record<string, unknown>)) {
		const value = (raw as Record<string, unknown>)[key];
		if (typeof value !== 'string' || !key || key.length > 160) continue;
		if (value.indexOf(INPUT_LOGO_URL_PREFIX) === 0) {
			const url = value.slice(INPUT_LOGO_URL_PREFIX.length).trim();
			if (validInputImageUrl(url)) out[key] = INPUT_LOGO_URL_PREFIX + url;
		} else if (BY_ID[value]) {
			out[key] = value;
		}
	}
	return out;
}
