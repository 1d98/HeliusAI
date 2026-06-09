import { AppLayout } from '@/components/layout/AppLayout';
import { OnboardingTour } from '@/components/OnboardingTour';
import { Router } from '@/lib/router';

function App() {
  return (
    <AppLayout>
      <Router />
      <OnboardingTour />
    </AppLayout>
  );
}

export default App;
