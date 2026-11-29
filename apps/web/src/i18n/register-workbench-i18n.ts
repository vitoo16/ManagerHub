import { i18n } from './index';
import workbenchVi from './workbench-vi';

let registered = false;
export function registerWorkbenchI18n(): void {
  if (registered) return;
  registered = true;
  i18n.addResourceBundle('vi', 'translation', workbenchVi, true, false);
  i18n.addResourceBundle('en', 'translation', Object.fromEntries(Object.keys(workbenchVi).map(key => [key, key])), true, false);
}
