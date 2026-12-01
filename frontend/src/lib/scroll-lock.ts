/**
 * Shared body-scroll lock.
 *
 * The mobile drawer and a modal can be mounted at the same time, so a plain
 * `body.style.overflow = 'hidden'` / `''` pair would let whichever closes last
 * unlock the page while the other is still open. Reference counting keeps the
 * page frozen until the final overlay is gone, and each release is idempotent.
 */
let locks = 0;
let previousOverflow = '';

export function lockScroll(): () => void {
	if (typeof document === 'undefined') return () => {};

	if (locks === 0) {
		previousOverflow = document.body.style.overflow;
		document.body.style.overflow = 'hidden';
	}
	locks += 1;

	let released = false;
	return () => {
		if (released) return;
		released = true;
		locks -= 1;
		if (locks === 0) document.body.style.overflow = previousOverflow;
	};
}
