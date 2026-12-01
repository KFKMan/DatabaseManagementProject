import { describe, expect, it } from 'vitest';
import { ApiProblem } from './api';
import { i18n } from './i18n.svelte';
import { describeProblem, fieldProblem, problemKey } from './problems';

/** Build the same shape `openapi-fetch` hands to `ApiProblem`. */
function problem(status: number, type: string | undefined, detail?: string, field?: string) {
	return new ApiProblem(status, { type, detail, field });
}

describe('problemKey', () => {
	it('maps every RFC 9457 type slug to a translation key', () => {
		expect(problemKey(problem(422, 'https://techmart.example/problems/validation'))).toBe(
			'error.validation'
		);
		expect(problemKey(problem(409, 'https://techmart.example/problems/conflict'))).toBe(
			'error.conflict'
		);
		expect(problemKey(problem(404, 'https://techmart.example/problems/not-found'))).toBe(
			'error.notFound'
		);
		expect(problemKey(problem(500, 'https://techmart.example/problems/internal'))).toBe(
			'error.server'
		);
	});

	it('prefers the transport signal for status 0', () => {
		expect(problemKey(problem(0, undefined, 'Network error'))).toBe('error.network');
	});

	it('treats timeouts and a cold backend as timeouts', () => {
		expect(problemKey(problem(408, undefined))).toBe('error.timeout');
		expect(problemKey(problem(503, undefined))).toBe('error.timeout');
		expect(problemKey(problem(504, undefined))).toBe('error.timeout');
	});

	it('maps the body-contract problems', () => {
		expect(problemKey(problem(413, undefined))).toBe('error.tooLarge');
		expect(problemKey(problem(415, undefined))).toBe('error.mediaType');
		expect(problemKey(problem(413, 'https://techmart.example/problems/payload-too-large'))).toBe(
			'error.tooLarge'
		);
	});

	it('falls back to server/unknown for unmapped statuses', () => {
		expect(problemKey(problem(502, 'https://techmart.example/problems/gateway'))).toBe(
			'error.server'
		);
		expect(problemKey(problem(418, undefined))).toBe('error.unknown');
		expect(problemKey(new Error('boom'))).toBe('error.unknown');
		expect(problemKey('nope')).toBe('error.unknown');
	});
});

describe('describeProblem', () => {
	it('returns the localised summary plus the server detail in Turkish', () => {
		i18n.setLocale('tr');
		const message = describeProblem(
			problem(422, 'https://techmart.example/problems/validation', 'E-mail is not valid', 'email')
		);
		expect(message).toBe('Lütfen girdiğiniz değerleri kontrol edin. — E-mail is not valid');
	});

	it('uses the server sentence verbatim in English', () => {
		i18n.setLocale('en');
		expect(
			describeProblem(
				problem(422, 'https://techmart.example/problems/validation', 'E-mail is not valid')
			)
		).toBe('E-mail is not valid');
	});

	it('never renders an empty message for a network failure', () => {
		i18n.setLocale('en');
		expect(describeProblem(problem(0, undefined, 'Network error'))).toBe(
			'Could not reach the store. Check your connection and try again.'
		);
	});
});

describe('fieldProblem', () => {
	it('exposes the offending field and its message', () => {
		i18n.setLocale('en');
		const field = fieldProblem(
			problem(
				422,
				'https://techmart.example/problems/validation',
				'Barcode must be 6–32 digits',
				'barcode'
			)
		);
		expect(field).toEqual({ field: 'barcode', message: 'Barcode must be 6–32 digits' });
	});

	it('returns null when the failure is not tied to one input', () => {
		expect(fieldProblem(problem(500, 'https://techmart.example/problems/internal'))).toBeNull();
		expect(fieldProblem(new Error('boom'))).toBeNull();
	});
});
