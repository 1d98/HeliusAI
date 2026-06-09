export function navigate(to: string): void {
  if (typeof window === 'undefined') return;
  if (window.location.pathname === to) return;
  window.history.pushState({}, '', to);
  window.dispatchEvent(new PopStateEvent('popstate'));
}

export function currentPath(): string {
  if (typeof window === 'undefined') return '/';
  return window.location.pathname;
}
