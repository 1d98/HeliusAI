import { useEffect, useState } from 'react';

import { currentPath } from './navigation';

import IndexRoute from '@/routes/index';
import ModelsRoute from '@/routes/models';
import SettingsRoute from '@/routes/settings';


type RouteDef = {
  match: (path: string) => boolean;
  render: () => React.ReactNode;
};

const ROUTES: RouteDef[] = [
  { match: (p) => p === '/models', render: () => <ModelsRoute /> },
  { match: (p) => p === '/settings', render: () => <SettingsRoute /> },
  { match: (p) => p === '/' || p === '', render: () => <IndexRoute /> },
];

export function Router() {
  const [path, setPath] = useState<string>(() => currentPath());

  useEffect(() => {
    const onPop = () => setPath(currentPath());
    window.addEventListener('popstate', onPop);
    return () => window.removeEventListener('popstate', onPop);
  }, []);

  const route = ROUTES.find((r) => r.match(path)) ?? ROUTES[0];
  if (!route) return null;
  return <>{route.render()}</>;
}
