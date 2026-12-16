import {useLayoutEffect, useRef} from 'preact/hooks';
import {gridWindow} from '../lib/windowedList';

export interface InputLogoEntry {
	key: string;
	title: string;
	thumb?: string;          // a logo tile, or a custom URL's picture
	kind?: 'default' | 'url';
}

export interface InputLogoSource {
	key: string;
	label: string;
	iconUrl?: string;        // LG's own icon, shown for the default tile
	current: string;         // stored choice (logo id, url:..., or '')
}

interface Props {
	sources: InputLogoSource[];
	sourceIndex: number;
	categories: string[];
	categoryIndex: number;
	entries: InputLogoEntry[];
	selected: number;
	sourceFocused: boolean;
	categoryFocused: boolean;
	gridFocused: boolean;
	onSource: (index: number) => void;
	onCategory: (index: number) => void;
	onSelect: (index: number) => void;
	onActivate: (index: number) => void;
}

export const INPUT_LOGO_COLUMNS = 4;
const VIEWPORT_HEIGHT = 620;          // .ilp__viewport in theme/settings.css
const ROW_STEP = 286;                 // thumbnail 216 + title 14 + line 26 + gap 30
const COL_STEP = 360 + 66.67;
const PILL_MIDDLE = 100;
const ROWS_BEFORE = 1;
const ROWS_AFTER = 3;

interface ChipBarProps {
	labels: string[];
	index: number;
	focused: boolean;
	onChange: (index: number) => void;
}

/** A sliding glass bar of categories, laid out like the wallpaper picker's category bar. */
function ChipBar ({labels, index, focused, onChange}: ChipBarProps) {
	const bar = useRef<HTMLDivElement>(null);
	const pill = useRef<HTMLDivElement>(null);
	useLayoutEffect(() => {
		const chip = bar.current && bar.current.children[index + 1] as HTMLElement | undefined;
		const p = pill.current;
		if (!chip || !p) return;
		const x = chip.offsetLeft, w = chip.offsetWidth, h = chip.offsetHeight;
		const [left, middle, right] = Array.prototype.slice.call(p.children) as HTMLElement[];
		left.style.width = right.style.width = `${h}px`;
		left.style.transform = `translateX(${x}px)`;
		right.style.transform = `translateX(${x + w - h}px)`;
		middle.style.transform = `translateX(${x + h / 2}px) scaleX(${(w - h) / PILL_MIDDLE})`;
		if (!p.classList.contains('ilp__pill--placed')) { void p.offsetWidth; p.classList.add('ilp__pill--placed'); }
	}, [index, labels.length]);
	return (
		<div class={`ilp__chips${focused ? ' ilp__chips--focused' : ''}`} ref={bar}>
			<div class="ilp__pill" ref={pill}><i /><i /><i /></div>
			{labels.map((c, i) => (
				<div
					key={c}
					class={`ilp__chip${i === index ? ' ilp__chip--on' : ''}`}
					data-label={c}
					onMouseEnter={() => onChange(i)}
				>{c}</div>
			))}
		</div>
	);
}

/** Settings > Home Screen > Input pictures: pick an input, a folder and a 5:3 picture for it. */
export function InputLogoPicker ({sources, sourceIndex, categories, categoryIndex, entries, selected, sourceFocused, categoryFocused, gridFocused, onSource, onCategory, onSelect, onActivate}: Props) {
	const source = sources[sourceIndex];
	const {total, offset, from, to} = gridWindow({count: entries.length, columns: INPUT_LOGO_COLUMNS, selected, step: ROW_STEP, gap: 30, viewport: VIEWPORT_HEIGHT, endRoom: 30, before: ROWS_BEFORE, after: ROWS_AFTER});

	if (sources.length === 0) {
		return <p class="ilp__empty">No HDMI inputs are available on this TV.</p>;
	}

	return (
		<div class="ilp">
			<ChipBar labels={sources.map((s) => s.label)} index={sourceIndex} focused={sourceFocused} onChange={onSource} />
			<ChipBar labels={categories} index={categoryIndex} focused={categoryFocused} onChange={onCategory} />
			<div class="ilp__viewport">
				<div class="ilp__track" style={{transform: `translateY(${-offset}px)`, height: `${total}px`}}>
					{entries.map((e, i) => ({e, i})).slice(from, to).map(({e, i}) => {
						const current = source ? (e.kind === 'default' ? !source.current : e.kind === 'url' ? source.current.indexOf('url:') === 0 : source.current === e.key) : false;
						return (
							<div
								key={e.key}
								style={{left: `${(i % INPUT_LOGO_COLUMNS) * COL_STEP}px`, top: `${Math.floor(i / INPUT_LOGO_COLUMNS) * ROW_STEP}px`}}
								class={['ilp__item', gridFocused && i === selected && 'ilp__item--focused', current && 'ilp__item--current'].filter(Boolean).join(' ')}
								onMouseEnter={() => onSelect(i)}
								onClick={() => onActivate(i)}
							>
								<div
									class={`ilp__thumb${e.kind === 'default' ? ' ilp__thumb--default' : ''}${e.kind === 'url' && !e.thumb ? ' ilp__thumb--url' : ''}`}
									style={e.thumb ? {backgroundImage: `url("${e.thumb.replace(/"/g, '%22')}")`} : undefined}
								>
									{e.kind === 'default' && source && source.iconUrl
										? <img class="ilp__defaulticon" src={source.iconUrl} alt="" decoding="async" />
										: !e.thumb && <span class="ilp__alias">{e.kind === 'url' ? 'URL' : e.title.charAt(0)}</span>}
									{current && <span class="ilp__tick">{'\u2713'}</span>}
								</div>
								<div class="ilp__title">{e.title}</div>
							</div>
						);
					})}
				</div>
			</div>
		</div>
	);
}
