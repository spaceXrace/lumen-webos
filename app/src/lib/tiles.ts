// Adapters from data (apps, inputs) to what the Tile component draws.

import type {AppEntry} from './apps';
import type {InputSource} from './inputs';
import type {TileModel} from '../components/Tile';
import {inputLogoUrl} from './inputLogos';

const INPUT_ICON_DIR = 'icons/inputs/';

export function appTile (app: AppEntry, inputLogos: Record<string, string> = {}): TileModel {
	const art = inputLogoUrl(inputLogos[app.id]);
	if (art) return {key: app.id, label: app.title, color: app.color, artUrl: art};
	return {key: app.id, label: app.title, imageUrl: app.iconUrl, color: app.color, plain: app.plain, glyph: app.glyph};
}

export function inputTile (input: InputSource, inputLogos: Record<string, string> = {}): TileModel {
	const art = inputLogoUrl(inputLogos[input.appId]);
	return {key: input.appId, label: input.label, glyphImageUrl: INPUT_ICON_DIR + input.icon, ...(art ? {artUrl: art} : {})};
}

/** Order `items` by an ID list, dropping IDs that no longer exist. */
export function pickInOrder<T> (items: T[], ids: string[], idOf: (item: T) => string): T[] {
	const byId: Record<string, T> = {};
	for (const item of items) byId[idOf(item)] = item;
	return ids.map((id) => byId[id]).filter((x): x is T => x !== undefined);
}
