import type { PageId } from "./pages";

const icons: Record<PageId,string> = {
  dashboard:'<path d="m3 10 9-7 9 7v10h-6v-6H9v6H3z"/>',
  search:'<circle cx="10.5" cy="10.5" r="6.5"/><path d="m16 16 5 5"/>',
  downloads:'<path d="M12 3v13m-5-5 5 5 5-5M4 19v2h16v-2"/>',
  history:'<circle cx="12" cy="12" r="9"/><path d="M12 7v5l4 2"/>',
  library:'<path d="M4 5h16M4 10h16M4 15h16M4 20h16"/>',
  settings:'<path d="m9.6 3-.6 2.2-1.7 1-2.1-.8-2.4 4.1 1.7 1.5v2l-1.7 1.5 2.4 4.1 2.1-.8 1.7 1 .6 2.2h4.8l.6-2.2 1.7-1 2.1.8 2.4-4.1-1.7-1.5v-2l1.7-1.5-2.4-4.1-2.1.8-1.7-1-.6-2.2z"/><circle cx="12" cy="12" r="3"/>',
};
export function sidebarIcon(page:PageId) {
  return `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${icons[page]}</svg>`;
}
export function sidebarToggleIcon() {
  return '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="4" width="18" height="16" rx="3"/><path d="M9 4v16"/></svg>';
}
