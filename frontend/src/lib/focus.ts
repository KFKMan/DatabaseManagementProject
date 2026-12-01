/**
 * Focus helpers shared by the modal dialog and the mobile navigation drawer.
 *
 * Both overlays are `aria-modal` surfaces: while they are open, Tab must stay
 * inside them and the first control should receive focus automatically.
 */
const FOCUSABLE_SELECTOR = [
	'a[href]',
	'button:not([disabled])',
	'input:not([disabled])',
	'select:not([disabled])',
	'textarea:not([disabled])',
	'[tabindex]:not([tabindex="-1"])'
].join(', ');

/** Visible, tabbable controls inside `container`, in DOM order. */
export function focusableWithin(container: HTMLElement): HTMLElement[] {
	return [...container.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)].filter(
		(element) => element.tabIndex !== -1 && element.getClientRects().length > 0
	);
}

/**
 * Move focus to the first control. An explicit `data-autofocus` target wins,
 * then the first form field (so a modal opens on "Name", not "Close"), and
 * finally any focusable control for confirmation dialogs.
 */
export function focusFirst(container: HTMLElement | null): void {
	if (!container) return;
	const target =
		container.querySelector<HTMLElement>(
			'[data-autofocus], input:not([disabled]), select:not([disabled]), textarea:not([disabled])'
		) ?? focusableWithin(container)[0];
	target?.focus();
}

/**
 * Keep Tab and Shift+Tab inside `container`. Call from a `keydown` listener on
 * the overlay so the event bubbles from whichever control has focus.
 */
export function trapTabKey(event: KeyboardEvent, container: HTMLElement | null): void {
	if (event.key !== 'Tab' || !container) return;

	const items = focusableWithin(container);
	const first = items[0];
	const last = items[items.length - 1];
	if (!first || !last) return;

	if (event.shiftKey && document.activeElement === first) {
		event.preventDefault();
		last.focus();
	} else if (!event.shiftKey && document.activeElement === last) {
		event.preventDefault();
		first.focus();
	}
}
