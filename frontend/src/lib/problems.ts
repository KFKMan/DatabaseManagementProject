/**
 * One place that turns **anything** thrown by the API into a localised,
 * human-readable sentence.
 *
 * The backend answers every failure with an RFC 9457 problem document whose
 * `type` URI ends in a stable slug (`/validation`, `/conflict`, …). Mapping
 * that slug to a translation key keeps the UI in the user's language, while
 * the server's own `detail` is still appended when it adds information.
 */
import { ApiProblem } from './api';
import { i18n, type TranslationKey } from './i18n.svelte';

const TYPE_KEYS: Record<string, TranslationKey> = {
	validation: 'error.validation',
	'not-found': 'error.notFound',
	conflict: 'error.conflict',
	'constraint-violation': 'error.constraint',
	'payload-too-large': 'error.tooLarge',
	'unsupported-media-type': 'error.mediaType',
	internal: 'error.server',
	'method-not-allowed': 'error.unknown'
};

/** The translation key that best describes a thrown value. */
export function problemKey(error: unknown): TranslationKey {
	if (error instanceof ApiProblem) {
		// Status 0 is the client's own signal for "fetch never reached the API".
		if (error.status === 0) return 'error.network';
		if (error.status === 408 || error.status === 503 || error.status === 504) {
			return 'error.timeout';
		}
		// Status-first: these two are answered by middleware, whose body may
		// still be plain text if a proxy rejects the request first.
		if (error.status === 413) return 'error.tooLarge';
		if (error.status === 415) return 'error.mediaType';
		const slug = error.type?.split('/').filter(Boolean).pop();
		const mapped = slug ? TYPE_KEYS[slug] : undefined;
		if (mapped) return mapped;
		return error.status >= 500 ? 'error.server' : 'error.unknown';
	}
	return 'error.unknown';
}

/** A sentence to show in a toast or an alert. */
export function describeProblem(error: unknown): string {
	const summary = i18n.t(problemKey(error));
	if (error instanceof ApiProblem && error.status !== 0 && error.message) {
		// English is the API's own language, so it reads naturally there;
		// Turkish keeps the localised summary and adds the specific detail.
		return i18n.locale === 'en' ? error.message : `${summary} — ${error.message}`;
	}
	return summary;
}

/**
 * Field-level message straight from the server (422), or `null` when the
 * failure is not tied to one input.
 */
export function fieldProblem(error: unknown): { field: string; message: string } | null {
	if (error instanceof ApiProblem && error.field) {
		return { field: error.field, message: describeProblem(error) };
	}
	return null;
}
