import { describe, expect, it } from 'vitest';
import { findNavItem, navGroups, type NavHref } from './nav';

describe('nav', () => {
	it('exposes the closed set of sections and items', () => {
		expect(navGroups).toHaveLength(3);
		const hrefs = navGroups.flatMap((g) => g.items.map((i) => i.href));
		expect(hrefs).toEqual([
			'/',
			'/products',
			'/customers',
			'/orders',
			'/reports',
			'/catalog',
			'/currencies'
		]);
	});

	it('matches the exact root only for the dashboard href', () => {
		expect(findNavItem('/')).toMatchObject({ href: '/' });
		expect(findNavItem('/products')).not.toMatchObject({ href: '/' });
	});

	it('matches a route and any of its child paths', () => {
		expect(findNavItem('/orders/7')).toMatchObject({ href: '/orders' });
		expect(findNavItem('/orders/7/lines')).toMatchObject({ href: '/orders' });
		expect(findNavItem('/ordering')).toBeUndefined();
	});

	it('returns undefined for unknown paths', () => {
		expect(findNavItem('/settings')).toBeUndefined();
		expect(findNavItem('')).toBeUndefined();
	});

	it('types every href as a known route', () => {
		const check = (href: NavHref) => href;
		expect(check('/reports')).toBe('/reports');
		expect(check('/currencies')).toBe('/currencies');
	});
});
