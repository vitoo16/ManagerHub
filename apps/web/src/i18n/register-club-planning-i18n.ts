import { i18n } from './index';
import clubPlanningVi from './club-planning-vi';

let registered = false;
export function registerClubPlanningI18n(): void {
  if (registered) return;
  registered = true;
  i18n.addResourceBundle('vi', 'translation', clubPlanningVi, true, false);
  i18n.addResourceBundle('en', 'translation', Object.fromEntries(Object.keys(clubPlanningVi).map(key => [key, key])), true, false);
}
