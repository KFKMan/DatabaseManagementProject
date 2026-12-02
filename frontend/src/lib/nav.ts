import type { RouteId } from '$app/types';
import type { TranslationKey } from './i18n.svelte';

/**
 * The paths the sidebar can point at, kept as a closed union so `resolve()`
 * accepts them and a renamed route becomes a compile error.
 */
export type NavHref = Extract<
	RouteId,
	'/' | '/catalog' | '/currencies' | '/customers' | '/orders' | '/products' | '/reports'
>;

export interface NavItem {
	href: NavHref;
	label: TranslationKey;
	icon: string;
}

export interface NavGroup {
	label: TranslationKey;
	items: NavItem[];
}

export const navGroups: NavGroup[] = [
	{
		label: 'nav.section.store',
		items: [
			{ href: '/', label: 'nav.dashboard', icon: 'dashboard' },
			{ href: '/products', label: 'nav.catalogue', icon: 'box' },
			{ href: '/customers', label: 'nav.customers', icon: 'users' },
			{ href: '/orders', label: 'nav.orders', icon: 'cart' }
		]
	},
	{
		label: 'nav.section.insights',
		items: [{ href: '/reports', label: 'nav.reports', icon: 'chart' }]
	},
	{
		label: 'nav.section.setup',
		items: [
			{ href: '/catalog', label: 'nav.catalog', icon: 'tag' },
			{ href: '/currencies', label: 'nav.currencies', icon: 'coins' }
		]
	}
];

export function findNavItem(pathname: string): NavItem | undefined {
	return navGroups
		.flatMap((group) => group.items)
		.find((item) =>
			item.href === '/'
				? pathname === '/'
				: pathname === item.href || pathname.startsWith(`${item.href}/`)
		);
}
