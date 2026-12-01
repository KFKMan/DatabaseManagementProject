import { beforeEach, describe, expect, it } from 'vitest';
import { focusFirst, focusableWithin, trapTabKey } from './focus';

/** happy-dom has no layout, so mark only the elements that should be visible. */
function visible<T extends HTMLElement>(element: T): T {
	Object.defineProperty(element, 'getClientRects', {
		configurable: true,
		value: () => [{ width: 10, height: 10 }]
	});
	return element;
}

function container(html: string): HTMLElement {
	const host = document.createElement('div');
	host.innerHTML = html;
	document.body.append(host);
	return host;
}

beforeEach(() => {
	document.body.innerHTML = '';
});

describe('focusableWithin', () => {
	it('returns enabled, visible controls in DOM order', () => {
		const host = container(`
			<a id="link" href="#target">Link</a>
			<button id="disabled" disabled>Disabled</button>
			<input id="name" />
			<select id="select"><option>One</option></select>
			<textarea id="notes"></textarea>
			<div id="skipped" tabindex="-1">Skipped</div>
			<div id="custom" tabindex="0">Custom</div>
			<button id="hidden">Hidden</button>
		`);
		host.querySelectorAll<HTMLElement>('*').forEach(visible);
		Object.defineProperty(host.querySelector('#hidden')!, 'getClientRects', {
			configurable: true,
			value: () => []
		});

		expect(focusableWithin(host).map((element) => element.id)).toEqual([
			'link',
			'name',
			'select',
			'notes',
			'custom'
		]);
	});

	it('returns nothing for an empty container', () => {
		expect(focusableWithin(container('<p>No controls</p>'))).toEqual([]);
	});
});

describe('focusFirst', () => {
	it('prefers an explicit data-autofocus target', () => {
		const host = container(`
			<input id="first" />
			<button id="chosen" data-autofocus>Delete</button>
		`);
		host.querySelectorAll<HTMLElement>('*').forEach(visible);

		focusFirst(host);
		expect(document.activeElement?.id).toBe('chosen');
	});

	it('opens a form on its first field rather than the close button', () => {
		const host = container(`
			<button id="close">Close</button>
			<input id="name" />
		`);
		host.querySelectorAll<HTMLElement>('*').forEach(visible);

		focusFirst(host);
		expect(document.activeElement?.id).toBe('name');
	});

	it('falls back to the first control in a confirmation dialog', () => {
		const host = container(`
			<button id="cancel">Cancel</button>
			<button id="confirm">Delete</button>
		`);
		host.querySelectorAll<HTMLElement>('*').forEach(visible);

		focusFirst(host);
		expect(document.activeElement?.id).toBe('cancel');
	});

	it('does nothing when the overlay is missing', () => {
		expect(() => focusFirst(null)).not.toThrow();
	});

	it('does nothing when the overlay has no focusable control', () => {
		focusFirst(container('<p>Nothing to focus</p>'));
		expect(document.activeElement).toBe(document.body);
	});
});

describe('trapTabKey', () => {
	function setup() {
		const host = container(`
			<button id="first">First</button>
			<button id="middle">Middle</button>
			<button id="last">Last</button>
		`);
		host.querySelectorAll<HTMLElement>('button').forEach(visible);
		return {
			host,
			first: host.querySelector<HTMLElement>('#first')!,
			middle: host.querySelector<HTMLElement>('#middle')!,
			last: host.querySelector<HTMLElement>('#last')!
		};
	}

	it('wraps Tab from the last control to the first', () => {
		const { host, first, last } = setup();
		last.focus();
		const event = new KeyboardEvent('keydown', { key: 'Tab', cancelable: true });

		trapTabKey(event, host);

		expect(event.defaultPrevented).toBe(true);
		expect(document.activeElement).toBe(first);
	});

	it('wraps Shift+Tab from the first control to the last', () => {
		const { host, first, last } = setup();
		first.focus();
		const event = new KeyboardEvent('keydown', {
			key: 'Tab',
			shiftKey: true,
			cancelable: true
		});

		trapTabKey(event, host);

		expect(event.defaultPrevented).toBe(true);
		expect(document.activeElement).toBe(last);
	});

	it('leaves Tab in the middle of the dialog to the browser', () => {
		const { host, middle } = setup();
		middle.focus();
		const forward = new KeyboardEvent('keydown', { key: 'Tab', cancelable: true });
		const backward = new KeyboardEvent('keydown', {
			key: 'Tab',
			shiftKey: true,
			cancelable: true
		});

		trapTabKey(forward, host);
		trapTabKey(backward, host);

		expect(forward.defaultPrevented).toBe(false);
		expect(backward.defaultPrevented).toBe(false);
		expect(document.activeElement).toBe(middle);
	});

	it('ignores other keys and missing or empty overlays', () => {
		const { host } = setup();
		const enter = new KeyboardEvent('keydown', { key: 'Enter', cancelable: true });
		trapTabKey(enter, host);
		expect(enter.defaultPrevented).toBe(false);

		const tab = new KeyboardEvent('keydown', { key: 'Tab', cancelable: true });
		trapTabKey(tab, null);
		trapTabKey(tab, container('<p>No controls</p>'));
		expect(tab.defaultPrevented).toBe(false);
	});
});
