import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import '@managerhub/ui/styles.css';
import { applyPreferences, loadPreferences } from './preferences';
import App from './App';

const root = document.getElementById('root');
if (!root) throw new Error('ManagerHub root element missing');
const appRoot = createRoot(root);
void loadPreferences().then(async startup => {
  await applyPreferences(startup.value);
  appRoot.render(<StrictMode><App preferenceStartup={startup}/></StrictMode>);
});
